//! Pilotage de FFmpeg : détection, téléchargement automatique, normalisation des clips,
//! effet Ken Burns, assemblage, mixage audio (ducking + normalisation -14 LUFS), sous-titres.

use crate::bail;
use crate::error::{AppError, AppResult};
use crate::state::Core;
use regex::Regex;
use serde::Serialize;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

/// Version des binaires statiques téléchargés automatiquement (projet ffmpeg-static).
pub const STATIC_RELEASE: &str = "b6.1.1";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ffmpeg {
    pub path: PathBuf,
    pub version: String,
    pub major: u32,
    pub has_ass: bool,
    pub source: String,
}

pub fn exe_name() -> &'static str {
    if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }
}

fn command(path: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(path);
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW : pas de console qui clignote sous Windows.
        c.creation_flags(0x0800_0000);
    }
    c.kill_on_drop(true);
    c
}

async fn probe_binary(path: &Path) -> Option<(String, u32, bool)> {
    let out = command(path).args(["-hide_banner", "-version"]).stdin(Stdio::null()).output().await.ok()?;
    if !out.status.success() {
        return None;
    }
    let first = String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or("").to_string();
    let major = Regex::new(r"version\s+n?(\d+)")
        .ok()
        .and_then(|re| re.captures(&first))
        .and_then(|c| c[1].parse::<u32>().ok())
        .unwrap_or(6);
    let filters = command(path).args(["-hide_banner", "-filters"]).stdin(Stdio::null()).output().await.ok()?;
    let listing = String::from_utf8_lossy(&filters.stdout);
    let has_ass = listing.lines().any(|l| l.split_whitespace().nth(1) == Some("ass"));
    Some((first, major, has_ass))
}

/// Ordre de recherche : réglage manuel → binaire embarqué → téléchargé → PATH → emplacements usuels.
pub async fn detect(core: &Core) -> AppResult<Ffmpeg> {
    let settings = core.settings();
    let mut candidates: Vec<(PathBuf, &str)> = Vec::new();
    if !settings.ffmpeg_path.trim().is_empty() {
        candidates.push((PathBuf::from(settings.ffmpeg_path.trim()), "chemin personnalisé"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push((dir.join(exe_name()), "intégré à l'application"));
        }
    }
    candidates.push((core.paths.bin.join(exe_name()), "téléchargé par MyIAStudio"));
    candidates.push((PathBuf::from("ffmpeg"), "installé sur le système"));
    for p in ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "/usr/bin/ffmpeg"] {
        candidates.push((PathBuf::from(p), "installé sur le système"));
    }
    for (path, source) in candidates {
        if path.components().count() > 1 && !path.exists() {
            continue;
        }
        if let Some((version, major, has_ass)) = probe_binary(&path).await {
            return Ok(Ffmpeg { path, version, major, has_ass, source: source.to_string() });
        }
    }
    Err(AppError::Msg(
        "FFmpeg introuvable. Va dans « Paramètres » → Plus de réglages → FFmpeg → « Télécharger ».".into(),
    ))
}

/// Télécharge un FFmpeg statique adapté à la machine dans le dossier de l'application.
pub async fn download(core: &Core) -> AppResult<Ffmpeg> {
    let (plat, arch) = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => ("win32", "x64"),
        ("windows", "x86") => ("win32", "ia32"),
        ("macos", "aarch64") => ("darwin", "arm64"),
        ("macos", "x86_64") => ("darwin", "x64"),
        ("linux", "x86_64") => ("linux", "x64"),
        ("linux", "aarch64") => ("linux", "arm64"),
        (os, a) => bail!("Pas de binaire FFmpeg automatique pour {os}/{a} : installe FFmpeg manuellement."),
    };
    let url = format!("https://github.com/eugeneware/ffmpeg-static/releases/download/{STATIC_RELEASE}/ffmpeg-{plat}-{arch}.gz");
    std::fs::create_dir_all(&core.paths.bin)?;
    let gz = core.paths.bin.join("ffmpeg.gz");
    crate::providers::download_to(&core.http, &url, &gz, &[], "Téléchargement de FFmpeg").await?;
    let dest = core.paths.bin.join(exe_name());
    let gz2 = gz.clone();
    let dest2 = dest.clone();
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let input = std::fs::File::open(&gz2)?;
        let mut decoder = flate2::read::GzDecoder::new(input);
        let mut output = std::fs::File::create(&dest2)?;
        std::io::copy(&mut decoder, &mut output)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dest2, std::fs::Permissions::from_mode(0o755))?;
        }
        Ok(())
    })
    .await
    .map_err(|e| AppError::Msg(e.to_string()))??;
    let _ = std::fs::remove_file(&gz);
    core.reset_ffmpeg_cache();
    core.ffmpeg().await
}

/// Lit la durée exacte d'un WAV PCM à partir de son en-tête.
pub fn wav_duration(path: &Path) -> AppResult<f64> {
    let data = std::fs::read(path)?;
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        bail!("Fichier WAV invalide : {}", path.display());
    }
    let mut pos = 12;
    let (mut channels, mut rate, mut bits) = (0u32, 0u32, 0u32);
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let size = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]) as usize;
        let body = pos + 8;
        if id == b"fmt " && body + 16 <= data.len() {
            channels = u16::from_le_bytes([data[body + 2], data[body + 3]]) as u32;
            rate = u32::from_le_bytes([data[body + 4], data[body + 5], data[body + 6], data[body + 7]]);
            bits = u16::from_le_bytes([data[body + 14], data[body + 15]]) as u32;
        } else if id == b"data" {
            if channels == 0 || rate == 0 || bits == 0 {
                bail!("En-tête WAV incomplet");
            }
            let real = size.min(data.len() - body);
            return Ok(real as f64 / (rate as f64 * channels as f64 * (bits as f64 / 8.0)));
        }
        pos = body + size + (size % 2);
    }
    bail!("Données WAV introuvables")
}

/// Expression zoompan pour les variantes d'effet Ken Burns.
pub fn ken_burns(variant: usize, frames: u32) -> String {
    let n = frames.max(1);
    let center_x = "iw/2-(iw/zoom/2)";
    let center_y = "ih/2-(ih/zoom/2)";
    let (z, x, y) = match variant % 5 {
        0 => (format!("1+0.12*on/{n}"), center_x.to_string(), center_y.to_string()),
        1 => (format!("1.12-0.12*on/{n}"), center_x.to_string(), center_y.to_string()),
        2 => ("1.12".to_string(), format!("(iw-iw/zoom)*on/{n}"), center_y.to_string()),
        3 => ("1.12".to_string(), format!("(iw-iw/zoom)*(1-on/{n})"), center_y.to_string()),
        _ => (format!("1+0.12*on/{n}"), center_x.to_string(), "(ih-ih/zoom)*0.3".to_string()),
    };
    format!("zoompan=z='{z}':x='{x}':y='{y}':d=1")
}

fn even(v: f64) -> u32 {
    let r = v.round() as u32;
    r - (r % 2)
}

impl Ffmpeg {
    /// Lance FFmpeg ; si `total` est fourni, remonte la progression (0..1).
    pub async fn run<F: FnMut(f64) + Send>(
        &self,
        args: &[String],
        cwd: &Path,
        total: Option<f64>,
        cancel: &CancellationToken,
        mut on_progress: F,
    ) -> AppResult<()> {
        let mut cmd = command(&self.path);
        cmd.args(["-hide_banner", "-nostdin", "-y", "-loglevel", "error"]);
        if total.is_some() {
            cmd.args(["-progress", "pipe:1", "-nostats"]);
        }
        cmd.args(args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| AppError::Msg(format!("Impossible de lancer FFmpeg : {e}")))?;
        let stderr = child.stderr.take();
        let err_task = tokio::spawn(async move {
            let mut last: VecDeque<String> = VecDeque::new();
            if let Some(s) = stderr {
                let mut lines = BufReader::new(s).lines();
                while let Ok(Some(l)) = lines.next_line().await {
                    if last.len() >= 25 {
                        last.pop_front();
                    }
                    last.push_back(l);
                }
            }
            last
        });
        if let Some(out) = child.stdout.take() {
            let mut lines = BufReader::new(out).lines();
            loop {
                tokio::select! {
                    _ = cancel.cancelled() => {
                        let _ = child.kill().await;
                        return Err(AppError::Cancelled);
                    }
                    line = lines.next_line() => {
                        match line {
                            Ok(Some(l)) => {
                                if let (Some(t), Some(v)) = (total, l.strip_prefix("out_time_us=").or_else(|| l.strip_prefix("out_time_ms="))) {
                                    if let Ok(us) = v.trim().parse::<f64>() {
                                        if t > 0.0 {
                                            on_progress((us / 1_000_000.0 / t).clamp(0.0, 1.0));
                                        }
                                    }
                                }
                            }
                            _ => break,
                        }
                    }
                }
            }
        }
        let status = tokio::select! {
            s = child.wait() => s?,
            _ = cancel.cancelled() => {
                let _ = child.kill().await;
                return Err(AppError::Cancelled);
            }
        };
        let errors = err_task.await.unwrap_or_default();
        if !status.success() {
            let detail: Vec<String> = errors.into_iter().collect();
            bail!("FFmpeg a échoué : {}", crate::util::truncate(&detail.join(" | "), 900));
        }
        Ok(())
    }

    async fn run_simple(&self, args: Vec<String>, cwd: &Path) -> AppResult<()> {
        self.run(&args, cwd, None, &CancellationToken::new(), |_| {}).await
    }

    /// Durée d'un média (secondes), 0 si inconnue (image).
    pub async fn duration(&self, file: &Path) -> AppResult<f64> {
        let out = command(&self.path)
            .arg("-hide_banner")
            .arg("-i")
            .arg(file)
            .stdin(Stdio::null())
            .output()
            .await?;
        let text = String::from_utf8_lossy(&out.stderr);
        let re = Regex::new(r"Duration:\s*(\d+):(\d+):(\d+(?:\.\d+)?)").map_err(|e| AppError::Msg(e.to_string()))?;
        if let Some(c) = re.captures(&text) {
            let h: f64 = c[1].parse().unwrap_or(0.0);
            let m: f64 = c[2].parse().unwrap_or(0.0);
            let s: f64 = c[3].parse().unwrap_or(0.0);
            return Ok(h * 3600.0 + m * 60.0 + s);
        }
        Ok(0.0)
    }

    /// MP3 → WAV PCM (durée exacte, sans le décalage d'encodeur MP3).
    pub async fn to_wav(&self, input: &Path, output: &Path) -> AppResult<()> {
        let args = vec![
            "-i".into(),
            input.to_string_lossy().to_string(),
            "-ac".into(),
            "2".into(),
            "-ar".into(),
            "44100".into(),
            "-c:a".into(),
            "pcm_s16le".into(),
            output.to_string_lossy().to_string(),
        ];
        self.run_simple(args, output.parent().unwrap_or(Path::new("."))).await
    }

    /// Images clés d'une vidéo de référence (pour les modèles sans compréhension vidéo native).
    pub async fn extract_frames(&self, input: &Path, out_dir: &Path, max_frames: u32) -> AppResult<Vec<PathBuf>> {
        std::fs::create_dir_all(out_dir)?;
        let dur = self.duration(input).await.unwrap_or(0.0).max(1.0);
        let interval = (dur / max_frames as f64).max(0.5);
        let args = vec![
            "-i".into(),
            input.to_string_lossy().to_string(),
            "-vf".into(),
            format!("fps=1/{interval:.3},scale=512:-2"),
            "-frames:v".into(),
            max_frames.to_string(),
            "-q:v".into(),
            "4".into(),
            "frame_%02d.jpg".into(),
        ];
        self.run_simple(args, out_dir).await?;
        let mut frames: Vec<PathBuf> = std::fs::read_dir(out_dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.file_name().map(|n| n.to_string_lossy().starts_with("frame_")).unwrap_or(false))
            .collect();
        frames.sort();
        Ok(frames)
    }

    pub async fn extract_audio(&self, input: &Path, output: &Path) -> AppResult<()> {
        let args = vec![
            "-i".into(),
            input.to_string_lossy().to_string(),
            "-vn".into(),
            "-ac".into(),
            "1".into(),
            "-ar".into(),
            "16000".into(),
            "-b:a".into(),
            "48k".into(),
            output.to_string_lossy().to_string(),
        ];
        self.run_simple(args, output.parent().unwrap_or(Path::new("."))).await
    }

    /// Réduit une image (max 1024 px) en JPEG pour l'envoyer à un modèle.
    pub async fn shrink_image(&self, input: &Path, output: &Path) -> AppResult<()> {
        let args = vec![
            "-i".into(),
            input.to_string_lossy().to_string(),
            "-vf".into(),
            "scale='min(1024,iw)':-2".into(),
            "-frames:v".into(),
            "1".into(),
            "-q:v".into(),
            "4".into(),
            output.to_string_lossy().to_string(),
        ];
        self.run_simple(args, output.parent().unwrap_or(Path::new("."))).await
    }

    /// Clip vidéo normalisé (taille, cadence, durée exacte en images, sans audio).
    #[allow(clippy::too_many_arguments)]
    pub async fn normalize_video(
        &self,
        cwd: &Path,
        input: &Path,
        output: &str,
        (w, h): (u32, u32),
        fps: u32,
        frames: u32,
        cancel: &CancellationToken,
    ) -> AppResult<()> {
        let needed = frames as f64 / fps as f64;
        let raw = self.duration(input).await.unwrap_or(0.0);
        let mut args: Vec<String> = Vec::new();
        let mut speed = 1.0;
        if raw <= 0.0 || raw < needed * 0.6 {
            args.extend(["-stream_loop".into(), "-1".into()]);
        } else if raw < needed {
            speed = needed / raw; // léger ralenti plutôt qu'une boucle visible
        }
        args.extend(["-i".into(), input.to_string_lossy().to_string(), "-an".into()]);
        args.push("-vf".into());
        args.push(format!(
            "setpts={speed:.5}*PTS,scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},fps={fps},format=yuv420p,setsar=1"
        ));
        args.extend([
            "-frames:v".into(),
            frames.to_string(),
            "-c:v".into(),
            "libx264".into(),
            "-preset".into(),
            "veryfast".into(),
            "-crf".into(),
            "18".into(),
            "-r".into(),
            fps.to_string(),
            output.into(),
        ]);
        self.run(&args, cwd, None, cancel, |_| {}).await
    }

    /// Image fixe → clip, avec ou sans effet Ken Burns.
    #[allow(clippy::too_many_arguments)]
    pub async fn image_clip(
        &self,
        cwd: &Path,
        input: &Path,
        output: &str,
        (w, h): (u32, u32),
        fps: u32,
        frames: u32,
        motion: Option<usize>,
        cancel: &CancellationToken,
    ) -> AppResult<()> {
        let vf = match motion {
            Some(variant) => {
                let (bw, bh) = (even(w as f64 * 1.5), even(h as f64 * 1.5));
                format!(
                    "scale={bw}:{bh}:force_original_aspect_ratio=increase,crop={bw}:{bh},{}:s={w}x{h}:fps={fps},format=yuv420p,setsar=1",
                    ken_burns(variant, frames)
                )
            }
            None => format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},format=yuv420p,setsar=1"),
        };
        let args: Vec<String> = vec![
            "-loop".into(),
            "1".into(),
            "-framerate".into(),
            fps.to_string(),
            "-i".into(),
            input.to_string_lossy().to_string(),
            "-vf".into(),
            vf,
            "-frames:v".into(),
            frames.to_string(),
            "-c:v".into(),
            "libx264".into(),
            "-preset".into(),
            "veryfast".into(),
            "-crf".into(),
            "18".into(),
            "-r".into(),
            fps.to_string(),
            output.into(),
        ];
        self.run(&args, cwd, None, cancel, |_| {}).await
    }

    /// Concatène des clips identiques sans réencodage.
    pub async fn concat_copy(&self, cwd: &Path, list_file: &str, output: &str, cancel: &CancellationToken) -> AppResult<()> {
        let args: Vec<String> = vec![
            "-f".into(),
            "concat".into(),
            "-safe".into(),
            "0".into(),
            "-i".into(),
            list_file.into(),
            "-c".into(),
            "copy".into(),
            output.into(),
        ];
        self.run(&args, cwd, None, cancel, |_| {}).await
    }

    /// Concatène des WAV (au sample près).
    pub async fn concat_audio(&self, cwd: &Path, list_file: &str, output: &str, cancel: &CancellationToken) -> AppResult<()> {
        let args: Vec<String> = vec![
            "-f".into(),
            "concat".into(),
            "-safe".into(),
            "0".into(),
            "-i".into(),
            list_file.into(),
            "-c:a".into(),
            "pcm_s16le".into(),
            output.into(),
        ];
        self.run(&args, cwd, None, cancel, |_| {}).await
    }

    /// Arguments pour charger un graphe de filtres depuis un fichier (syntaxe selon la version).
    pub fn filter_script_args(&self, file: &str) -> Vec<String> {
        if self.major >= 7 {
            vec!["-/filter_complex".into(), file.into()]
        } else {
            vec!["-filter_complex_script".into(), file.into()]
        }
    }

    pub async fn thumbnail(&self, cwd: &Path, input: &str, output: &str, at: f64) -> AppResult<()> {
        let args: Vec<String> = vec![
            "-ss".into(),
            format!("{at:.2}"),
            "-i".into(),
            input.into(),
            "-frames:v".into(),
            "1".into(),
            "-q:v".into(),
            "3".into(),
            output.into(),
        ];
        self.run_simple(args, cwd).await
    }
}

/// Paramètres du rendu final.
pub struct FinalRender<'a> {
    pub video: &'a str,
    pub voice: &'a str,
    pub music: Option<&'a Path>,
    pub music_volume: f32,
    /// Graphe vidéo (ex. `[0:v]ass=subtitles.ass:fontsdir=fonts[vout]`) ; None = pas d'incrustation.
    pub video_filter: Option<String>,
    /// Le graphe vidéo est trop long : il est passé via un fichier.
    pub filter_in_file: bool,
    pub fps: u32,
    pub total: f64,
    pub output: &'a str,
}

/// Construit le graphe audio : voix (+ musique en ducking) normalisées à -14 LUFS.
pub fn audio_graph(has_music: bool, music_volume: f32) -> String {
    if has_music {
        format!(
            "[1:a]aresample=44100,aformat=channel_layouts=stereo,asplit=2[voice][key];\
             [2:a]aresample=44100,aformat=channel_layouts=stereo,volume={music_volume:.3}[bgm];\
             [bgm][key]sidechaincompress=threshold=0.04:ratio=8:attack=20:release=400[duck];\
             [voice][duck]amix=inputs=2:duration=first:dropout_transition=0:normalize=0,loudnorm=I=-14:TP=-1.5:LRA=11[aout]"
        )
    } else {
        "[1:a]aresample=44100,aformat=channel_layouts=stereo,loudnorm=I=-14:TP=-1.5:LRA=11[aout]".to_string()
    }
}

impl Ffmpeg {
    pub async fn final_render<F: FnMut(f64) + Send>(
        &self,
        cwd: &Path,
        spec: &FinalRender<'_>,
        cancel: &CancellationToken,
        on_progress: F,
    ) -> AppResult<()> {
        let mut args: Vec<String> = vec!["-i".into(), spec.video.into(), "-i".into(), spec.voice.into()];
        if let Some(m) = spec.music {
            args.extend(["-stream_loop".into(), "-1".into(), "-i".into(), m.to_string_lossy().to_string()]);
        }
        let mut graph = audio_graph(spec.music.is_some(), spec.music_volume);
        if let Some(vf) = &spec.video_filter {
            graph.push(';');
            graph.push_str(vf);
        }
        if spec.filter_in_file {
            std::fs::write(cwd.join("filter_graph.txt"), &graph)?;
            args.extend(self.filter_script_args("filter_graph.txt"));
        } else {
            args.extend(["-filter_complex".into(), graph]);
        }
        if spec.video_filter.is_some() {
            args.extend([
                "-map".into(),
                "[vout]".into(),
                "-c:v".into(),
                "libx264".into(),
                "-preset".into(),
                "medium".into(),
                "-crf".into(),
                "20".into(),
                "-pix_fmt".into(),
                "yuv420p".into(),
                "-r".into(),
                spec.fps.to_string(),
            ]);
        } else {
            args.extend(["-map".into(), "0:v".into(), "-c:v".into(), "copy".into()]);
        }
        args.extend([
            "-map".into(),
            "[aout]".into(),
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            "192k".into(),
            "-ar".into(),
            "44100".into(),
            "-movflags".into(),
            "+faststart".into(),
            "-t".into(),
            format!("{:.3}", spec.total),
            spec.output.into(),
        ]);
        self.run(&args, cwd, Some(spec.total), cancel, on_progress).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ken_burns_variants_are_valid_expressions() {
        for v in 0..5 {
            let e = ken_burns(v, 150);
            assert!(e.starts_with("zoompan=z='"));
            assert!(e.contains(":d=1"));
        }
        assert!(ken_burns(0, 0).contains("on/1"));
    }

    #[test]
    fn graph_with_music() {
        let g = audio_graph(true, 0.12);
        assert!(g.contains("sidechaincompress"));
        assert!(g.contains("volume=0.120"));
        assert!(audio_graph(false, 0.0).starts_with("[1:a]"));
    }

    #[test]
    fn wav_header_parsing() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.wav");
        // 1 seconde stéréo 16 bits à 44,1 kHz.
        let data_len: u32 = 44_100 * 2 * 2;
        let mut bytes = Vec::new();
        bytes.extend(b"RIFF");
        bytes.extend((36 + data_len).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16u32.to_le_bytes());
        bytes.extend(1u16.to_le_bytes());
        bytes.extend(2u16.to_le_bytes());
        bytes.extend(44_100u32.to_le_bytes());
        bytes.extend((44_100u32 * 4).to_le_bytes());
        bytes.extend(4u16.to_le_bytes());
        bytes.extend(16u16.to_le_bytes());
        bytes.extend(b"data");
        bytes.extend(data_len.to_le_bytes());
        bytes.extend(vec![0u8; data_len as usize]);
        std::fs::write(&p, bytes).unwrap();
        assert!((wav_duration(&p).unwrap() - 1.0).abs() < 1e-9);
    }
}
