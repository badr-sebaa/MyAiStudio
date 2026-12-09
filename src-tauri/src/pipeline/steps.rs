//! Étapes 2 à 5 : voix, visuels, sous-titres, rendu final.

use super::Ctx;
use crate::bail;
use crate::error::{AppError, AppResult};
use crate::media::ffmpeg::{wav_duration, FinalRender};
use crate::media::subtitles::{self, Cue, Overlay};
use crate::models::{self, Project, Scene};
use crate::providers::elevenlabs::TtsOutput;
use crate::providers::{elevenlabs, openai, visuals, voicestudio, Word};
use crate::settings::{ProjectConfig, VoiceSettings};
use futures_util::{stream, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn scene_ok_audio(s: &Scene) -> bool {
    s.audio_path.as_ref().map(|p| Path::new(p).exists()).unwrap_or(false) && s.audio_duration.unwrap_or(0.0) > 0.0
}

fn scene_ok_visual(s: &Scene) -> bool {
    s.visual_path.as_ref().map(|p| Path::new(p).exists()).unwrap_or(false)
}

/// Nettoie le texte avant la synthèse vocale (Markdown, emojis de liste...).
fn tts_text(s: &str) -> String {
    s.replace(['*', '#', '_', '`'], "").split_whitespace().collect::<Vec<_>>().join(" ")
}

// ───────────────────────────── Voix ─────────────────────────────

/// Qui a fabriqué la voix d'une scène (pour ne jamais mélanger deux voix dans une vidéo).
fn voice_family(account: Option<&str>) -> &'static str {
    match account {
        Some(voicestudio::LABEL) => "voicestudio",
        Some("OpenAI") => "openai",
        _ => "elevenlabs",
    }
}

/// Service de voix utilisé pour cette génération.
enum Tts {
    OpenAi,
    Eleven(VoiceSettings),
    Studio { http: reqwest::Client, conn: voicestudio::Conn, language: Option<&'static str> },
}

impl Tts {
    fn family(&self) -> &'static str {
        match self {
            Tts::OpenAi => "openai",
            Tts::Eleven(_) => "elevenlabs",
            Tts::Studio { .. } => "voicestudio",
        }
    }
}

fn display_name(v: &VoiceSettings) -> String {
    if v.voice_name.trim().is_empty() {
        v.voice_id.clone()
    } else {
        v.voice_name.clone()
    }
}

/// Choisit le service. VoiceStudio fermé → voix de secours ElevenLabs, si elle est activée et qu'un compte existe.
async fn pick_tts(ctx: &Ctx, project: &Project) -> AppResult<Tts> {
    let core = ctx.core();
    let v = &project.config.voice;
    match v.provider.as_str() {
        "openai" if crate::free::active(core) => Err(AppError::Msg(
            "Mode gratuit : la voix OpenAI est facturée à l'usage. Choisis ElevenLabs (crédits de ton forfait) ou \
             VoiceStudio (gratuit) dans « Paramètres » → Voix, puis relance la vidéo."
                .into(),
        )),
        "openai" => Ok(Tts::OpenAi),
        "voicestudio" => {
            // VoiceStudio démarré pour l'occasion, ou qui charge ses modèles : on patiente un peu.
            let wait = voicestudio::connect(core, Duration::from_secs(300), |msg| ctx.step("voice", "running", 0.0, Some(msg)));
            let found = tokio::select! {
                r = wait => r,
                _ = ctx.cancel.cancelled() => return Err(AppError::Cancelled),
            };
            match found {
                Ok((http, conn)) => {
                    Ok(Tts::Studio { http, conn, language: voicestudio::language_code(&project.config.language) })
                }
                Err(st) => {
                    let why = voicestudio::unavailable_message(&st);
                    let s = core.settings().voicestudio;
                    let id = s.fallback_voice_id.trim().to_string();
                    if !s.fallback || id.is_empty() || elevenlabs::any_key(core).is_err() {
                        return Err(AppError::Msg(why));
                    }
                    let backup = VoiceSettings {
                        provider: "elevenlabs".into(),
                        voice_name: if s.fallback_voice_name.trim().is_empty() { id.clone() } else { s.fallback_voice_name.clone() },
                        voice_id: id,
                        speed: v.speed.clamp(0.7, 1.2),
                        ..VoiceSettings::default()
                    };
                    ctx.log(
                        "warn",
                        format!(
                            "{why} Voix de secours ElevenLabs « {} » utilisée pour cette vidéo. \
                             Pour reprendre ta voix VoiceStudio, refais la voix une fois VoiceStudio prêt.",
                            backup.voice_name
                        ),
                    );
                    Ok(Tts::Eleven(backup))
                }
            }
        }
        _ => Ok(Tts::Eleven(v.clone())),
    }
}

pub async fn voice(ctx: &Ctx, project: &Project) -> AppResult<()> {
    let core = ctx.core();
    let db = &core.db;
    let mut scenes = models::list_scenes(db, &ctx.project_id)?;
    if scenes.iter().all(scene_ok_audio) {
        ctx.step("voice", "done", 1.0, Some("Voix déjà générée"));
        return Ok(());
    }
    let ff = core.ffmpeg().await?;
    let dir = Path::new(&project.dir).join("scenes");
    std::fs::create_dir_all(&dir)?;
    let tts = pick_tts(ctx, project).await?;
    // Une seule voix par vidéo : des scènes faites par un autre service (voix de secours,
    // VoiceStudio revenu entre-temps...) sont refaites avec celui-ci.
    if scenes.iter().any(|s| scene_ok_audio(s) && voice_family(s.voice_account.as_deref()) != tts.family()) {
        for s in &scenes {
            models::clear_scene_audio(db, &ctx.project_id, s.idx)?;
        }
        scenes = models::list_scenes(db, &ctx.project_id)?;
        ctx.log("info", "Toute la voix est refaite pour garder la même voix dans toute la vidéo.");
    }
    let todo: Vec<&Scene> = scenes.iter().filter(|s| !scene_ok_audio(s)).collect();
    let v = &project.config.voice;
    let label = match &tts {
        Tts::OpenAi => format!("OpenAI « {} » ({})", display_name(v), v.model_id),
        Tts::Eleven(e) => format!("ElevenLabs « {} » ({})", display_name(e), e.model_id),
        Tts::Studio { conn, .. } => format!(
            "VoiceStudio « {} » ({}, {})",
            display_name(v),
            if v.model_id.trim().is_empty() { "moteur actif" } else { v.model_id.as_str() },
            conn.base
        ),
    };
    ctx.log("info", format!("Voix : {label}"));
    let total = todo.len();
    for (n, scene) in todo.into_iter().enumerate() {
        ctx.check()?;
        let i = scene.idx as usize;
        ctx.step("voice", "running", n as f64 / total as f64, Some(&format!("Scène {}/{}", i + 1, scenes.len())));
        let prev = i.checked_sub(1).and_then(|p| scenes.get(p)).map(|s| tts_text(&s.narration));
        let next = scenes.get(i + 1).map(|s| tts_text(&s.narration));
        let text = tts_text(&scene.narration);
        let speak = async {
            match &tts {
                Tts::OpenAi => {
                    let audio = openai::speech(core, &v.model_id, &v.voice_id, &text, v.speed).await?;
                    Ok(TtsOutput { audio, alignment: serde_json::Value::Null, account_label: "OpenAI".into() })
                }
                Tts::Eleven(e) => elevenlabs::pool_tts(core, e, &text, prev.as_deref(), next.as_deref()).await,
                Tts::Studio { http, conn, language } => voicestudio::tts(http, conn, v, &text, *language).await,
            }
        };
        let out = tokio::select! {
            r = speak => r,
            _ = ctx.cancel.cancelled() => return Err(AppError::Cancelled),
        };
        let out = match out {
            Ok(o) => o,
            Err(e) => {
                let _ = models::set_scene_state(db, &ctx.project_id, scene.idx, "error", Some(&e.to_string()));
                return Err(e);
            }
        };
        let mp3 = dir.join(format!("voice_{:03}.mp3", scene.idx));
        let wav = dir.join(format!("voice_{:03}.wav", scene.idx));
        tokio::fs::write(&mp3, &out.audio).await?;
        ff.to_wav(&mp3, &wav).await?;
        let duration = wav_duration(&wav)?;
        models::set_scene_voice(
            db,
            &ctx.project_id,
            scene.idx,
            &wav.to_string_lossy(),
            duration,
            &out.alignment.to_string(),
            &out.account_label,
        )?;
        let by = match out.account_label.as_str() {
            voicestudio::LABEL | "OpenAI" => out.account_label.clone(),
            other => format!("compte « {other} »"),
        };
        ctx.log("info", format!("Voix scène {} : {:.1} s ({by})", i + 1, duration));
        ctx.changed();
    }
    // Toute nouvelle voix change le minutage : sous-titres et rendu à refaire.
    models::set_step(db, &ctx.project_id, "subtitles", "pending", 0.0, None)?;
    models::set_step(db, &ctx.project_id, "render", "pending", 0.0, None)?;
    let scenes = models::list_scenes(db, &ctx.project_id)?;
    let secs: f64 = scenes.iter().filter_map(|s| s.audio_duration).sum();
    ctx.step("voice", "done", 1.0, Some(&format!("Durée totale : {}", crate::util::human_duration(secs))));
    Ok(())
}

// ───────────────────────────── Visuels ─────────────────────────────

pub async fn visuals(ctx: &Ctx, project: &Project) -> AppResult<()> {
    let core = ctx.core();
    let db = &core.db;
    let scenes = models::list_scenes(db, &ctx.project_id)?;
    let todo: Vec<Scene> = scenes.iter().filter(|s| !scene_ok_visual(s)).cloned().collect();
    if todo.is_empty() {
        ctx.step("visuals", "done", 1.0, Some("Visuels déjà générés"));
        return Ok(());
    }
    let label_of = |id: &str| visuals::PROVIDERS.iter().find(|p| p.0 == id).map(|p| p.1).unwrap_or("?");
    // Mode gratuit : un fournisseur payant (ancien projet, style) cède la place à Pexels ou au dossier de médias.
    let free_cfg = match crate::free::visuals_for(core, &project.config.visuals, label_of(&project.config.visuals.provider))? {
        Some(visuals) => {
            ctx.log(
                "warn",
                format!(
                    "Mode gratuit : « {} » est payant à l'usage, « {} » à la place.",
                    label_of(&project.config.visuals.provider),
                    label_of(&visuals.provider)
                ),
            );
            Some(ProjectConfig { visuals, ..project.config.clone() })
        }
        None => None,
    };
    let cfg = free_cfg.as_ref().unwrap_or(&project.config);
    ctx.log("info", format!("Visuels : {} {}", label_of(&cfg.visuals.provider), cfg.visuals.model));
    let dir = Path::new(&project.dir).join("scenes");
    std::fs::create_dir_all(&dir)?;
    // Évite de réutiliser deux fois le même média de banque d'images / dossier local.
    let used: tokio::sync::Mutex<HashSet<String>> = tokio::sync::Mutex::new(
        scenes.iter().filter_map(|s| s.visual_path.clone()).collect(),
    );
    let total = todo.len();
    let done = std::sync::atomic::AtomicUsize::new(0);
    ctx.step("visuals", "running", 0.0, Some(&format!("0/{total} scènes")));
    let concurrency = core.settings().scene_concurrency.clamp(1, 6) as usize;
    // Les futures sont créées d'avance (contourne une limite du compilateur sur les closures async).
    let jobs: Vec<_> = todo
        .iter()
        .map(|scene| {
            let used = &used;
            let dir = &dir;
            let done = &done;
            async move {
                let duration = scene.audio_duration.unwrap_or(5.0).max(1.0);
                let _ = models::set_scene_state(&ctx.core.db, &ctx.project_id, scene.idx, "running", None);
                ctx.changed();
                let job = visuals::VisualJob { scene, duration, cfg, dir, cancel: &ctx.cancel };
                let r = visuals::generate(ctx.core(), job, used).await;
                let n = done.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                ctx.step("visuals", "running", n as f64 / total as f64, Some(&format!("{n}/{total} scènes")));
                (scene.idx, r)
            }
        })
        .collect();
    let results: Vec<(i64, AppResult<(PathBuf, &'static str)>)> =
        stream::iter(jobs).buffer_unordered(concurrency).collect().await;
    let mut failures = Vec::new();
    for (idx, r) in results {
        match r {
            Ok((path, kind)) => {
                models::set_scene_visual(db, &ctx.project_id, idx, &path.to_string_lossy(), kind)?;
                models::set_scene_state(db, &ctx.project_id, idx, "done", None)?;
            }
            Err(AppError::Cancelled) => return Err(AppError::Cancelled),
            Err(e) => {
                let msg = e.to_string();
                models::set_scene_state(db, &ctx.project_id, idx, "error", Some(&msg))?;
                ctx.log("error", format!("Visuel scène {} : {msg}", idx + 1));
                failures.push(idx + 1);
            }
        }
    }
    ctx.changed();
    if !failures.is_empty() {
        bail!(
            "{} visuel(s) en échec (scènes {}). Corrige le prompt ou change de fournisseur, puis relance : les scènes réussies sont conservées.",
            failures.len(),
            failures.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")
        );
    }
    models::set_step(db, &ctx.project_id, "render", "pending", 0.0, None)?;
    ctx.step("visuals", "done", 1.0, Some(&format!("{total} visuel(s) générés")));
    Ok(())
}

// ───────────────────────────── Sous-titres ─────────────────────────────

#[derive(Serialize, Deserialize)]
struct CueFile {
    start: f64,
    end: f64,
    words: Vec<Word>,
}

/// Mots horodatés à partir de l'alignement ElevenLabs (repli : répartition uniforme).
fn words_for_scene(scene: &Scene, offset: f64) -> Vec<Word> {
    if let Some(al) = scene.alignment_json.as_ref().and_then(|j| serde_json::from_str::<serde_json::Value>(j).ok()) {
        let w = subtitles::words_from_alignment(&al, offset);
        if !w.is_empty() {
            return w;
        }
    }
    let tokens: Vec<&str> = scene.narration.split_whitespace().collect();
    let dur = scene.audio_duration.unwrap_or(1.0);
    let step = dur / tokens.len().max(1) as f64;
    tokens
        .iter()
        .enumerate()
        .map(|(i, t)| Word { text: t.to_string(), start: offset + i as f64 * step, end: offset + (i + 1) as f64 * step })
        .collect()
}

async fn concat_voice(ctx: &Ctx, project: &Project, scenes: &[Scene]) -> AppResult<PathBuf> {
    let ff = ctx.core().ffmpeg().await?;
    let dir = Path::new(&project.dir);
    let mut list = String::new();
    for s in scenes {
        let p = s.audio_path.as_ref().ok_or_else(|| AppError::Msg("Voix manquante".into()))?;
        let rel = Path::new(p).strip_prefix(dir).map(|r| r.to_path_buf()).unwrap_or_else(|_| PathBuf::from(p));
        list.push_str(&format!("file '{}'\n", crate::util::rel_str(&rel).replace('\'', "'\\''")));
    }
    std::fs::write(dir.join("voices.txt"), list)?;
    ff.concat_audio(dir, "voices.txt", "voice.wav", &ctx.cancel).await?;
    Ok(dir.join("voice.wav"))
}

pub async fn subtitles(ctx: &Ctx, project: &Project) -> AppResult<()> {
    let core = ctx.core();
    let db = &core.db;
    let scenes = models::list_scenes(db, &ctx.project_id)?;
    if scenes.iter().any(|s| !scene_ok_audio(s)) {
        bail!("Toutes les scènes doivent avoir leur voix avant les sous-titres.");
    }
    let cfg = &project.config.subtitles;
    let dir = Path::new(&project.dir);
    ctx.step("subtitles", "running", 0.2, Some("Synchronisation..."));
    let mut offsets = Vec::with_capacity(scenes.len());
    let mut acc = 0.0;
    for s in &scenes {
        offsets.push(acc);
        acc += s.audio_duration.unwrap_or(0.0);
    }
    // Une voix OpenAI n'a pas d'horodatage par mot : Whisper le retrouve (même clé OpenAI).
    let mut source = if cfg.source == "alignment" && project.config.voice.provider == "openai" { "whisper" } else { cfg.source.as_str() };
    if !crate::free::subtitles_ok(source) && crate::free::active(core) {
        ctx.log("warn", "Mode gratuit : sous-titres synchronisés sur la voix (gratuit) au lieu d'une transcription payante.");
        source = "alignment";
    }
    let words: Vec<Word> = match source {
        "whisper" | "scribe" | "voicestudio" => {
            let voice = concat_voice(ctx, project, &scenes).await?;
            ctx.log("info", "Transcription de la voix pour les sous-titres...");
            let t = match source {
                "whisper" => openai::transcribe(core, &voice, None).await?,
                "scribe" => elevenlabs::transcribe(core, &voice).await?,
                _ => voicestudio::transcribe(core, &voice, voicestudio::language_code(&project.config.language)).await?,
            };
            t.words
        }
        _ => scenes.iter().zip(&offsets).flat_map(|(s, off)| words_for_scene(s, *off)).collect(),
    };
    std::fs::write(dir.join("subtitles.srt"), subtitles::build_srt(&words))?;
    if !cfg.enabled {
        let _ = std::fs::remove_file(dir.join("subtitles.ass"));
        ctx.step("subtitles", "skipped", 1.0, Some("Sous-titres incrustés désactivés (SRT exporté)"));
        return Ok(());
    }
    let (w, h) = project.config.dimensions();
    let cues: Vec<Cue> = subtitles::group_cues(&words, cfg.max_words as usize, cfg.max_chars as usize);
    let overlays: Vec<Overlay> = if cfg.show_on_screen_text {
        scenes
            .iter()
            .zip(&offsets)
            .filter(|(s, _)| !s.on_screen_text.trim().is_empty())
            .map(|(s, off)| Overlay {
                start: *off,
                end: off + s.audio_duration.unwrap_or(2.0).min(3.5),
                text: s.on_screen_text.clone(),
            })
            .collect()
    } else {
        vec![]
    };
    std::fs::write(dir.join("subtitles.ass"), subtitles::build_ass(&cues, &overlays, cfg, w, h))?;
    let cue_file: Vec<CueFile> = cues.iter().map(|c| CueFile { start: c.start, end: c.end, words: c.words.clone() }).collect();
    std::fs::write(dir.join("cues.json"), serde_json::to_string(&cue_file)?)?;
    models::set_step(db, &ctx.project_id, "render", "pending", 0.0, None)?;
    ctx.step("subtitles", "done", 1.0, Some(&format!("{} sous-titres", cues.len())));
    Ok(())
}

// ───────────────────────────── Rendu ─────────────────────────────

/// Nombre d'images par scène, calculé sur la timeline cumulée pour éviter toute dérive audio/vidéo.
pub fn frame_counts(durations: &[f64], fps: u32) -> Vec<u32> {
    let mut out = Vec::with_capacity(durations.len());
    let mut cum = 0.0;
    let mut prev = 0i64;
    for d in durations {
        cum += d;
        let end = (cum * fps as f64).round() as i64;
        out.push((end - prev).max(1) as u32);
        prev = end;
    }
    out
}

fn font_file_for(name: &str, fonts_dir: &Path) -> String {
    let candidates = [
        ("poppins", "Poppins-ExtraBold.ttf"),
        ("anton", "Anton-Regular.ttf"),
    ];
    let lower = name.to_lowercase();
    for (k, f) in candidates {
        if lower.contains(k) && fonts_dir.join(f).exists() {
            return format!("fonts/{f}");
        }
    }
    "fonts/Poppins-ExtraBold.ttf".into()
}

pub async fn render(ctx: &Ctx, project: &Project) -> AppResult<()> {
    let core = ctx.core();
    let db = &core.db;
    let ff = core.ffmpeg().await?;
    let scenes = models::list_scenes(db, &ctx.project_id)?;
    if scenes.is_empty() {
        bail!("Aucune scène à assembler.");
    }
    for s in &scenes {
        if !scene_ok_audio(s) {
            bail!("La scène {} n'a pas de voix.", s.idx + 1);
        }
        if !scene_ok_visual(s) {
            bail!("La scène {} n'a pas de visuel.", s.idx + 1);
        }
    }
    let cfg = &project.config;
    let dir = PathBuf::from(&project.dir);
    let scenes_dir = dir.join("scenes");
    std::fs::create_dir_all(&scenes_dir)?;
    let dims = cfg.dimensions();
    let fps = cfg.fps;
    let durations: Vec<f64> = scenes.iter().map(|s| s.audio_duration.unwrap_or(1.0)).collect();
    let frames = frame_counts(&durations, fps);
    let total: f64 = frames.iter().map(|f| *f as f64).sum::<f64>() / fps as f64;
    ctx.step("render", "running", 0.0, Some("Préparation des clips..."));
    ctx.log("info", format!("Rendu {}x{} @ {fps} i/s, {}", dims.0, dims.1, crate::util::human_duration(total)));

    // 1. Clips normalisés (2 en parallèle).
    let count = scenes.len();
    let done = std::sync::atomic::AtomicUsize::new(0);
    let jobs: Vec<_> = scenes
        .iter()
        .zip(frames.iter())
        .map(|(scene, &nb)| {
            let ff = &ff;
            let dir = &dir;
            let done = &done;
            async move {
                let input = PathBuf::from(scene.visual_path.as_deref().unwrap_or_default());
                let out = format!("scenes/clip_{:03}.mp4", scene.idx);
                let r = if scene.visual_kind.as_deref() == Some("image") {
                    let motion = cfg.visuals.motion.then_some(scene.idx as usize);
                    ff.image_clip(dir, &input, &out, dims, fps, nb, motion, &ctx.cancel).await
                } else {
                    ff.normalize_video(dir, &input, &out, dims, fps, nb, &ctx.cancel).await
                };
                let n = done.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                ctx.step("render", "running", 0.45 * n as f64 / count as f64, Some(&format!("Clips {n}/{count}")));
                r.map_err(|e| match e {
                    AppError::Cancelled => e,
                    other => AppError::Msg(format!("Scène {} : {other}", scene.idx + 1)),
                })
            }
        })
        .collect();
    let results: Vec<AppResult<()>> = stream::iter(jobs).buffer_unordered(2).collect().await;
    for r in results {
        r?;
    }
    ctx.check()?;

    // 2. Assemblage vidéo + voix.
    let list: String = scenes.iter().map(|s| format!("file 'scenes/clip_{:03}.mp4'\n", s.idx)).collect();
    std::fs::write(dir.join("clips.txt"), list)?;
    ctx.step("render", "running", 0.5, Some("Assemblage des clips..."));
    ff.concat_copy(&dir, "clips.txt", "video.mp4", &ctx.cancel).await?;
    concat_voice(ctx, project, &scenes).await?;

    // 3. Polices pour les sous-titres.
    let fonts_dir = dir.join("fonts");
    std::fs::create_dir_all(&fonts_dir)?;
    if let Ok(entries) = std::fs::read_dir(&core.paths.fonts) {
        for e in entries.flatten() {
            let target = fonts_dir.join(e.file_name());
            if !target.exists() {
                let _ = std::fs::copy(e.path(), target);
            }
        }
    }

    // 4. Incrustation des sous-titres (libass, sinon repli drawtext).
    let ass = dir.join("subtitles.ass");
    let (video_filter, filter_in_file) = if cfg.subtitles.enabled && ass.exists() {
        if ff.has_ass {
            (Some("[0:v]ass=subtitles.ass:fontsdir=fonts[vout]".to_string()), false)
        } else {
            ctx.log("warn", "FFmpeg sans libass : sous-titres simplifiés (drawtext).");
            let raw = std::fs::read_to_string(dir.join("cues.json")).unwrap_or_else(|_| "[]".into());
            let cue_file: Vec<CueFile> = serde_json::from_str(&raw).unwrap_or_default();
            let cues: Vec<Cue> = cue_file.into_iter().map(|c| Cue { start: c.start, end: c.end, words: c.words }).collect();
            let font = font_file_for(&cfg.subtitles.font, &fonts_dir);
            (Some(subtitles::drawtext_graph(&cues, &cfg.subtitles, dims.0, dims.1, &font, &dir)?), true)
        }
    } else {
        (None, false)
    };

    // 5. Musique de fond (optionnelle) : un fichier, ou un dossier dont on tire un morceau.
    let music = pick_music(cfg.music_path.trim(), &ctx.project_id);
    if !cfg.music_path.trim().is_empty() && music.is_none() {
        ctx.log("warn", format!("Musique introuvable : {}", cfg.music_path));
    }

    ctx.step("render", "running", 0.55, Some("Rendu final..."));
    let spec = FinalRender {
        video: "video.mp4",
        voice: "voice.wav",
        music: music.as_deref(),
        music_volume: cfg.music_volume,
        video_filter,
        filter_in_file,
        fps,
        total,
        output: "final.mp4",
    };
    let mut last = 0.0;
    ff.final_render(&dir, &spec, &ctx.cancel, |p| {
        if p - last >= 0.02 {
            last = p;
            ctx.step("render", "running", 0.55 + 0.43 * p, Some(&format!("Rendu final {:.0} %", p * 100.0)));
        }
    })
    .await?;
    let _ = ff.thumbnail(&dir, "final.mp4", "thumbnail.jpg", (total / 3.0).min(1.5)).await;
    let output = dir.join("final.mp4");
    let thumb = dir.join("thumbnail.jpg");
    models::set_project_output(
        db,
        &ctx.project_id,
        Some(&output.to_string_lossy()),
        thumb.exists().then(|| thumb.to_string_lossy().to_string()).as_deref(),
        Some(total),
    )?;
    ctx.step("render", "done", 1.0, Some(&format!("final.mp4 · {}", crate::util::human_duration(total))));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_track_cumulative_time() {
        let f = frame_counts(&[1.517, 2.233, 0.9], 30);
        let total: u32 = f.iter().sum();
        assert_eq!(total, ((1.517 + 2.233 + 0.9) * 30.0f64).round() as u32);
        assert_eq!(f[0], 46);
    }

    #[test]
    fn voice_families() {
        assert_eq!(voice_family(Some(voicestudio::LABEL)), "voicestudio");
        assert_eq!(voice_family(Some("OpenAI")), "openai");
        assert_eq!(voice_family(Some("Compte perso")), "elevenlabs");
        assert_eq!(voice_family(None), "elevenlabs");
    }

    #[test]
    fn tts_cleanup() {
        assert_eq!(tts_text("**Bonjour**   à  #tous"), "Bonjour à tous");
    }
}

/// Fichier de musique à utiliser : le chemin lui-même, ou pour un dossier un morceau choisi
/// de façon stable d'après l'identifiant du projet (le même à chaque nouveau rendu).
fn pick_music(path: &str, seed: &str) -> Option<PathBuf> {
    if path.is_empty() {
        return None;
    }
    let p = PathBuf::from(path);
    if p.is_file() {
        return Some(p);
    }
    if !p.is_dir() {
        return None;
    }
    const EXT: [&str; 6] = ["mp3", "wav", "m4a", "aac", "ogg", "flac"];
    let mut files: Vec<PathBuf> = std::fs::read_dir(&p)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|f| {
            f.is_file()
                && f.extension().and_then(|e| e.to_str()).map(|e| EXT.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false)
        })
        .collect();
    if files.is_empty() {
        return None;
    }
    files.sort();
    let h = seed.bytes().fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64));
    Some(files.swap_remove((h % files.len() as u64) as usize))
}

#[cfg(test)]
mod music_tests {
    use super::pick_music;

    #[test]
    fn picks_audio_from_folder() {
        let dir = std::env::temp_dir().join(format!("myia-music-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["a.mp3", "b.WAV", "notes.txt"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        let d = dir.to_string_lossy().to_string();
        let first = pick_music(&d, "projet-1").unwrap();
        assert!(first.ends_with("a.mp3") || first.ends_with("b.WAV"));
        // Même projet → même morceau à chaque rendu.
        assert_eq!(pick_music(&d, "projet-1").unwrap(), first);
        let file = dir.join("a.mp3");
        assert_eq!(pick_music(&file.to_string_lossy(), "x").unwrap(), file);
        assert!(pick_music("", "x").is_none());
        assert!(pick_music(&dir.join("absent").to_string_lossy(), "x").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
