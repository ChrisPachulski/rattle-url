//! Writes core/twin/, the Rust twin of the proved core/src/: the same text without contracts, ghost code
//! and marks. With `--check`, it says whether the twin is up to date instead.
//!   cd oracle; cargo run -q --bin twin

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Where the text in the braces at `open` ends, past the closing one.
fn past_braces(text: &[char], open: usize) -> usize {
    let mut depth = 0;
    for (i, c) in text.iter().enumerate().skip(open) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
    }
    panic!("a clause isn't closed");
}

fn starts(text: &[char], at: usize, word: &str) -> bool {
    word.chars().enumerate().all(|(i, c)| text.get(at + i) == Some(&c))
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The end of the clause or mark that starts at `at`, if one does.
fn erased(text: &[char], at: usize) -> Option<usize> {
    for mark in ["#[total]", "#[derive(Drop)]"] {
        if starts(text, at, mark) {
            return Some(at + mark.len());
        }
    }
    if at > 0 && is_word(text[at - 1]) {
        return None;
    }
    let word = ["requires", "ensures", "ghost", "prove!"].into_iter().find(|w| starts(text, at, w))?;
    let mut i = at + word.len();
    // An optional name, a colon and spaces stand before the brace.
    while text[i] == ' ' || text[i] == ':' || is_word(text[i]) {
        i += 1;
    }
    if text[i] != '{' {
        return None;
    }
    let mut end = past_braces(text, i);
    if matches!(word, "ghost" | "prove!") && matches!(text.get(end), Some(',' | ';')) {
        end += 1;
    }
    Some(end)
}

fn twin(source: &str) -> String {
    let text: Vec<char> = source.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < text.len() {
        if starts(&text, i, "//") {
            while i < text.len() && text[i] != '\n' {
                out.push(text[i]);
                i += 1;
            }
            continue;
        }
        if text[i] == '"' {
            out.push(text[i]);
            i += 1;
            while text[i] != '"' {
                if text[i] == '\\' {
                    out.push(text[i]);
                    i += 1;
                }
                out.push(text[i]);
                i += 1;
            }
            out.push('"');
            i += 1;
            continue;
        }
        // A byte literal, such as b'"' or b'{'.
        if starts(&text, i, "b'") {
            let len = if text[i + 2] == '\\' { 5 } else { 4 };
            out.extend(&text[i..i + len]);
            i += len;
            continue;
        }
        if let Some(end) = erased(&text, i) {
            i = end;
            // What stood alone on its lines takes them with it.
            if out.trim_end_matches(' ').ends_with('\n') && text.get(i) == Some(&'\n') {
                out.truncate(out.trim_end_matches(' ').len());
                i += 1;
            }
            continue;
        }
        out.push(text[i]);
        i += 1;
    }
    out
}

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rt") {
            found.push(path);
        }
    }
}

fn main() -> ExitCode {
    let check = std::env::args().any(|a| a == "--check");
    let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("../core");
    let mut found = Vec::new();
    sources(&core.join("src"), &mut found);
    let mut stale = 0;
    for path in &found {
        let text = twin(&fs::read_to_string(path).unwrap());
        let to = core.join("twin").join(path.strip_prefix(core.join("src")).unwrap()).with_extension("rs");
        if check {
            if fs::read_to_string(&to).ok().as_deref() != Some(text.as_str()) {
                println!("stale: {}", to.display());
                stale += 1;
            }
        } else {
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::write(&to, text).unwrap();
        }
    }
    println!("{} files, {stale} stale", found.len());
    if stale == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
