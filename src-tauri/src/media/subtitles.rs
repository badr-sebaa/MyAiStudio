//! Sous-titres : mots horodatés → groupes courts (style TikTok) → fichiers ASS (incrustés)
//! et SRT (pour les plateformes), avec surlignage du mot prononcé (karaoké).

use crate::error::AppResult;
use crate::providers::Word;
use crate::settings::SubtitleSettings;
use serde_json::Value;
use std::fmt::Write as _;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub words: Vec<Word>,
}

impl Cue {
    pub fn text(&self) -> String {
        self.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
    }
}

/// Reconstitue les mots à partir de l'horodatage par caractère d'ElevenLabs.
/// Les balises d'émotion d'eleven_v3 (« [excited] ») sont ignorées.
pub fn words_from_alignment(alignment: &Value, offset: f64) -> Vec<Word> {
    let chars = alignment["characters"].as_array().cloned().unwrap_or_default();
    let starts = alignment["character_start_times_seconds"].as_array().cloned().unwrap_or_default();
    let ends = alignment["character_end_times_seconds"].as_array().cloned().unwrap_or_default();
    let n = chars.len().min(starts.len()).min(ends.len());
    let mut words = Vec::new();
    let mut current = String::new();
    let mut w_start = 0.0;
    let mut w_end = 0.0;
    let mut in_tag = false;
    let flush = |text: &mut String, s: f64, e: f64, words: &mut Vec<Word>| {
        let t = text.trim().to_string();
        if !t.is_empty() {
            words.push(Word { text: t, start: s + offset, end: e + offset });
        }
        text.clear();
    };
    for i in 0..n {
        let c = chars[i].as_str().unwrap_or("");
        let s = starts[i].as_f64().unwrap_or(0.0);
        let e = ends[i].as_f64().unwrap_or(s);
        if c == "[" {
            in_tag = true;
        }
        if in_tag {
            if c == "]" {
                in_tag = false;
            }
            continue;
        }
        if c.chars().all(char::is_whitespace) {
            flush(&mut current, w_start, w_end, &mut words);
            continue;
        }
        if current.is_empty() {
            w_start = s;
        }
        current.push_str(c);
        w_end = e;
    }
    flush(&mut current, w_start, w_end, &mut words);
    words
}

fn ends_sentence(word: &str) -> bool {
    word.ends_with('.') || word.ends_with('!') || word.ends_with('?') || word.ends_with('…') || word.ends_with(':')
}

/// Regroupe les mots en sous-titres courts et lisibles.
pub fn group_cues(words: &[Word], max_words: usize, max_chars: usize) -> Vec<Cue> {
    let max_words = max_words.max(1);
    let mut cues: Vec<Cue> = Vec::new();
    let mut cur: Vec<Word> = Vec::new();
    let mut cur_chars = 0usize;
    for w in words {
        let len = w.text.chars().count();
        let gap = cur.last().map(|p| w.start - p.end).unwrap_or(0.0);
        let after_punct = cur.last().map(|p| ends_sentence(&p.text)).unwrap_or(false);
        let after_comma = cur.last().map(|p| p.text.ends_with(',') && cur.len() >= 2).unwrap_or(false);
        let too_long = !cur.is_empty() && cur_chars + 1 + len > max_chars;
        if !cur.is_empty() && (cur.len() >= max_words || too_long || gap > 0.5 || after_punct || after_comma) {
            let c = std::mem::take(&mut cur);
            cues.push(Cue { start: c[0].start, end: c[c.len() - 1].end, words: c });
            cur_chars = 0;
        }
        cur_chars += if cur.is_empty() { len } else { len + 1 };
        cur.push(w.clone());
    }
    if !cur.is_empty() {
        cues.push(Cue { start: cur[0].start, end: cur[cur.len() - 1].end, words: cur });
    }
    // Évite le clignotement : on prolonge jusqu'au sous-titre suivant si l'écart est court.
    for i in 0..cues.len() {
        let next_start = cues.get(i + 1).map(|c| c.start);
        let c = &mut cues[i];
        if let Some(ns) = next_start {
            if ns - c.end < 0.4 {
                c.end = ns;
            }
        } else {
            c.end += 0.3;
        }
        if c.end - c.start < 0.25 {
            c.end = c.start + 0.25;
        }
    }
    cues
}

/// "#RRGGBB" → composantes BGR pour l'ASS.
fn bgr(hex: &str) -> String {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return "FFFFFF".into();
    }
    format!("{}{}{}", &h[4..6], &h[2..4], &h[0..2]).to_uppercase()
}

fn ass_time(t: f64) -> String {
    let t = t.max(0.0);
    let cs = (t * 100.0).round() as i64;
    format!("{}:{:02}:{:02}.{:02}", cs / 360_000, (cs / 6000) % 60, (cs / 100) % 60, cs % 100)
}

fn srt_time(t: f64) -> String {
    let ms = (t.max(0.0) * 1000.0).round() as i64;
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, (ms / 60_000) % 60, (ms / 1000) % 60, ms % 1000)
}

fn ass_escape(s: &str) -> String {
    s.replace('\\', "/").replace('{', "(").replace('}', ")").replace('\n', " ")
}

fn display(word: &str, upper: bool) -> String {
    if upper {
        word.to_uppercase()
    } else {
        word.to_string()
    }
}

/// Texte affiché en haut d'une scène (accroche, chiffre clé...).
pub struct Overlay {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

pub fn build_ass(cues: &[Cue], overlays: &[Overlay], cfg: &SubtitleSettings, w: u32, h: u32) -> String {
    let scale = w.min(h) as f64 / 1080.0;
    let size = (cfg.font_size as f64 * scale).round();
    let margin_v = (h as f64 * cfg.margin_percent as f64 / 100.0).round();
    let margin_lr = (w as f64 * 0.08).round();
    let (align, mv) = match cfg.position.as_str() {
        "middle" => (5, 0.0),
        "top" => (8, margin_v),
        _ => (2, margin_v),
    };
    let primary = bgr(&cfg.primary_color);
    let hl = bgr(&cfg.highlight_color);
    let outline = bgr(&cfg.outline_color);
    let mut s = String::new();
    let _ = writeln!(s, "[Script Info]\nScriptType: v4.00+\nPlayResX: {w}\nPlayResY: {h}\nWrapStyle: 0\nScaledBorderAndShadow: yes\nYCbCr Matrix: TV.709\n");
    let _ = writeln!(s, "[V4+ Styles]");
    let _ = writeln!(s, "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding");
    let _ = writeln!(
        s,
        "Style: Default,{font},{size},&H00{primary},&H00{hl},&H00{outline},&H80000000,0,0,0,0,100,100,0,0,1,{ol:.1},{sh:.1},{align},{margin_lr},{margin_lr},{mv},1",
        font = cfg.font,
        ol = cfg.outline as f64 * scale,
        sh = cfg.shadow as f64 * scale,
    );
    let _ = writeln!(
        s,
        "Style: Overlay,{font},{osize},&H00FFFFFF,&H00FFFFFF,&H00000000,&H99000000,0,0,0,0,100,100,0,0,3,{pad:.1},0,8,{margin_lr},{margin_lr},{top},1\n",
        font = cfg.font,
        osize = (size * 0.8).round(),
        pad = 14.0 * scale,
        top = (h as f64 * 0.10).round(),
    );
    let _ = writeln!(s, "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text");
    for o in overlays {
        if o.text.trim().is_empty() {
            continue;
        }
        let _ = writeln!(
            s,
            "Dialogue: 1,{},{},Overlay,,0,0,0,,{{\\fad(150,150)}}{}",
            ass_time(o.start),
            ass_time(o.end),
            ass_escape(&display(o.text.trim(), cfg.uppercase))
        );
    }
    for cue in cues {
        let words: Vec<String> = cue.words.iter().map(|w| ass_escape(&display(&w.text, cfg.uppercase))).collect();
        if !cfg.karaoke {
            let _ = writeln!(s, "Dialogue: 0,{},{},Default,,0,0,0,,{}", ass_time(cue.start), ass_time(cue.end), words.join(" "));
            continue;
        }
        for k in 0..words.len() {
            let start = if k == 0 { cue.start } else { cue.words[k].start };
            let end = if k + 1 == words.len() { cue.end } else { cue.words[k + 1].start };
            if end - start <= 0.0 {
                continue;
            }
            let text: Vec<String> = words
                .iter()
                .enumerate()
                .map(|(i, w)| if i == k { format!("{{\\c&H{hl}&}}{w}{{\\c&H{primary}&}}") } else { w.clone() })
                .collect();
            let _ = writeln!(s, "Dialogue: 0,{},{},Default,,0,0,0,,{}", ass_time(start), ass_time(end), text.join(" "));
        }
    }
    s
}

pub fn build_srt(words: &[Word]) -> String {
    let cues = group_cues(words, 8, 42);
    let mut s = String::new();
    for (i, c) in cues.iter().enumerate() {
        let _ = writeln!(s, "{}\n{} --> {}\n{}\n", i + 1, srt_time(c.start), srt_time(c.end), c.text());
    }
    s
}

/// Solution de repli sans libass : un filtre `drawtext` par sous-titre (texte dans des fichiers
/// pour éviter tout problème d'échappement). Retourne le graphe vidéo complet.
pub fn drawtext_graph(cues: &[Cue], cfg: &SubtitleSettings, w: u32, h: u32, font_file: &str, dir: &Path) -> AppResult<String> {
    let subs = dir.join("subs");
    std::fs::create_dir_all(&subs)?;
    let scale = w.min(h) as f64 / 1080.0;
    let size = (cfg.font_size as f64 * scale).round();
    let border = (cfg.outline as f64 * scale).max(1.0).round();
    let y = match cfg.position.as_str() {
        "middle" => "(h-text_h)/2".to_string(),
        "top" => format!("{}", (h as f64 * cfg.margin_percent as f64 / 100.0).round()),
        _ => format!("h-text_h-{}", (h as f64 * cfg.margin_percent as f64 / 100.0).round()),
    };
    let color = format!("0x{}", cfg.primary_color.trim_start_matches('#'));
    let bcolor = format!("0x{}", cfg.outline_color.trim_start_matches('#'));
    let mut filters = Vec::new();
    for (i, c) in cues.iter().enumerate() {
        let name = format!("subs/cue_{i:04}.txt");
        std::fs::write(dir.join(&name), display(&c.text(), cfg.uppercase))?;
        filters.push(format!(
            "drawtext=fontfile={font_file}:textfile={name}:expansion=none:fontsize={size}:fontcolor={color}:borderw={border}:bordercolor={bcolor}:x=(w-text_w)/2:y={y}:enable='between(t,{:.3},{:.3})'",
            c.start, c.end
        ));
    }
    if filters.is_empty() {
        return Ok("[0:v]null[vout]".into());
    }
    let _ = (w, h);
    Ok(format!("[0:v]{}[vout]", filters.join(",")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn w(t: &str, s: f64, e: f64) -> Word {
        Word { text: t.into(), start: s, end: e }
    }

    #[test]
    fn alignment_to_words() {
        let text = "Salut [excited] le monde.";
        let chars: Vec<String> = text.chars().map(|c| c.to_string()).collect();
        let starts: Vec<f64> = (0..chars.len()).map(|i| i as f64 * 0.1).collect();
        let ends: Vec<f64> = (0..chars.len()).map(|i| i as f64 * 0.1 + 0.08).collect();
        let al = json!({ "characters": chars, "character_start_times_seconds": starts, "character_end_times_seconds": ends });
        let words = words_from_alignment(&al, 10.0);
        let texts: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(texts, vec!["Salut", "le", "monde."]);
        assert!((words[0].start - 10.0).abs() < 1e-9);
        assert!(words[2].end > words[2].start);
    }

    #[test]
    fn grouping_respects_limits_and_punctuation() {
        let words = vec![
            w("Le", 0.0, 0.2),
            w("chat", 0.2, 0.5),
            w("dort.", 0.5, 0.9),
            w("Il", 1.0, 1.1),
            w("rêve", 1.1, 1.4),
            w("de", 1.4, 1.5),
            w("souris", 1.5, 1.9),
        ];
        let cues = group_cues(&words, 3, 30);
        assert_eq!(cues[0].text(), "Le chat dort.");
        assert_eq!(cues[1].text(), "Il rêve de");
        assert_eq!(cues[2].text(), "souris");
        // Pas de trou entre deux sous-titres proches.
        assert!((cues[0].end - cues[1].start).abs() < 1e-9);
    }

    #[test]
    fn ass_contains_karaoke_highlight() {
        let cues = group_cues(&[w("Bonjour", 0.0, 0.5), w("à", 0.5, 0.6), w("tous", 0.6, 1.0)], 3, 30);
        let cfg = SubtitleSettings::default();
        let ass = build_ass(&cues, &[Overlay { start: 0.0, end: 1.0, text: "Accroche".into() }], &cfg, 1080, 1920);
        assert!(ass.contains("PlayResY: 1920"));
        assert!(ass.contains("{\\c&H35E1FF&}BONJOUR"));
        assert!(ass.contains("Overlay,,0,0,0,,{\\fad(150,150)}ACCROCHE"));
        assert_eq!(ass.matches("Dialogue: 0,").count(), 3);
    }

    #[test]
    fn times_format() {
        assert_eq!(ass_time(3723.456), "1:02:03.46");
        assert_eq!(srt_time(3723.456), "01:02:03,456");
    }
}
