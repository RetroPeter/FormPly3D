//! Every German text the window shows has its English twin next to it: in `t!`, `tf!` or
//! `Text::new`. This test reads the sources and lists German-looking string literals outside
//! those (log lines, tests, and lines marked `// not shown` aside: names read, not shown).
#![allow(clippy::expect_used)]

use std::path::{Path, PathBuf};

/// Kept German on purpose: the kernel's thread messages are worded in German only when the
/// window speaks German (in English the kernel's own text is shown), and the German drawing
/// title block labels are only used for German drawings.
const GERMAN_ONLY: [(&str, Option<&str>); 2] = [("messages.rs", None), ("pictures.rs", Some("fn title_label_de"))];

/// Calls whose string arguments are not window texts, or already have both languages
/// (`slow` is the viewport's timing log line).
const FINE: [&str; 13] = ["t!", "tf!", "Text::new", "slow", "info!", "warn!", "error!", "debug!", "expect", "panic!", "assert!", "assert_eq!", "unreachable!"];

const WORDS: [&str; 24] = [
    "nicht", "und", "oder", "mit", "der", "die", "das", "ein", "eine", "auf", "von", "nach", "Skizze", "antippen", "wählen", "fertig", "Fertig", "Abbrechen", "Anwenden", "Kante", "Ebene", "Bohrung", "Gewinde", "gespeichert",
];

fn looks_german(s: &str) -> bool {
    s.chars().any(|c| "äöüÄÖÜß„".contains(c)) || s.split(|c: char| !c.is_alphanumeric()).any(|w| WORDS.contains(&w))
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("source folder") {
        let p = e.expect("entry").path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("i18n.rs") {
            out.push(p);
        }
    }
}

/// German-looking literals outside the fine calls: (line, text).
fn untranslated(src: &str, skip: Option<&str>) -> Vec<(usize, String)> {
    let end = src.find("#[cfg(test)]").unwrap_or(src.len());
    let skipped = skip.and_then(|f| src.find(f)).map(|a| (a, a + src[a..].find("\n}").unwrap_or(0)));
    let b = src.as_bytes();
    let mut found = Vec::new();
    // one entry per open parenthesis: does it belong to a fine call?
    let mut open: Vec<bool> = Vec::new();
    let mut i = 0;
    while i < end {
        let c = b[i];
        if src[i..].starts_with("//") {
            i += src[i..].find('\n').unwrap_or(end - i);
        } else if c == b'\'' {
            // a char literal ('x', '\n', '"'): `len` is where its closing quote is; or a lifetime
            let rest = &src[i + 1..];
            let len = if let Some(esc) = rest.strip_prefix('\\') { esc.find('\'').map(|k| k + 1) } else { rest.char_indices().nth(1).filter(|(_, ch)| *ch == '\'').map(|(k, _)| k) };
            i += len.map_or(1, |k| k + 2);
        } else if c == b'(' {
            let before = src[..i].trim_end();
            open.push(FINE.iter().any(|f| before.ends_with(f)));
            i += 1;
        } else if c == b')' {
            open.pop();
            i += 1;
        } else if c == b'"' {
            let mut j = i + 1;
            while b[j] != b'"' {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            let text = &src[i + 1..j];
            let line_end = src[i..].find('\n').map_or(src.len(), |k| i + k);
            let marked = src[i..line_end].contains("// not shown");
            let exempt = marked || open.iter().any(|f| *f) || skipped.is_some_and(|(a, z)| (a..z).contains(&i));
            if !exempt && looks_german(text) {
                found.push((src[..i].matches('\n').count() + 1, text.to_string()));
            }
            i = j + 1;
        } else {
            i += 1;
        }
    }
    found
}

#[test]
fn every_text_has_english() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let mut missing = Vec::new();
    for f in files {
        let name = f.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
        let skip = match GERMAN_ONLY.iter().find(|(n, _)| *n == name) {
            Some((_, None)) => continue,
            Some((_, Some(func))) => Some(*func),
            None => None,
        };
        let src = std::fs::read_to_string(&f).expect("source");
        for (line, text) in untranslated(&src, skip) {
            missing.push(format!("{}:{line}: {text}", f.strip_prefix(&root).unwrap_or(&f).display()));
        }
    }
    assert!(missing.is_empty(), "German texts without English:\n{}", missing.join("\n"));
}

#[test]
fn the_check_finds_a_bare_text() {
    assert_eq!(untranslated(r#"ui.label("Skizze fertig");"#, None).len(), 1);
    assert!(untranslated(r#"ui.label(t!("Skizze fertig", "Sketch done"));"#, None).is_empty());
    assert!(untranslated(r#"x(tf!("{n} Kanten wählen", "pick {n} edges", n = f(1)));"#, None).is_empty());
    assert!(untranslated(r#"log::info!("nicht gefunden");"#, None).is_empty());
    assert!(untranslated("let p = [\"Skizze\"]; // not shown: a name read\n", None).is_empty());
    assert_eq!(untranslated(r#"let q = ['\n', '"']; ui.label("Fläche");"#, None).len(), 1);
}
