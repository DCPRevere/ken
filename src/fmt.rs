//! `ken fmt`: tidy a story's layout without touching its meaning.
//!
//! It works on lines, so comments stay where they are:
//! - trailing spaces go, runs of blank lines become one, the file ends with one newline;
//! - an action's `needs:`, `effect:` and `seen by:` line their contents up;
//! - a comma is followed by one space;
//! - trailing comments keep their column (a run that shared one keeps sharing it),
//!   at least two spaces clear of the code.
//!
//! The result must lex to exactly the same tokens as the original, or nothing is
//! written: formatting can never change what a story says.

use crate::lexer::{lex, Tok};

/// `Ada#2`: a `#` between a name and a digit marks a traveller's segment, not a comment.
pub fn segment_mark(line: &str, i: usize) -> bool {
    let b = line.as_bytes();
    i > 0
        && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_' || b[i - 1] >= 0x80)
        && b.get(i + 1).is_some_and(|c| c.is_ascii_digit())
}

/// Split a line into its code and its trailing comment (with the `#`), minding quotes.
fn split_comment(line: &str) -> (&str, Option<&str>) {
    let mut in_str = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_str = !in_str,
            '#' if !in_str && !crate::fmt::segment_mark(line, i) => {
                return (&line[..i], Some(&line[i..]))
            }
            _ => {}
        }
    }
    (line, None)
}

/// One space after each comma outside quotes; no space before one.
fn space_commas(code: &str) -> String {
    let mut out = String::with_capacity(code.len() + 8);
    let mut in_str = false;
    let chars: Vec<char> = code.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            in_str = !in_str;
        }
        if c == ',' && !in_str {
            while out.ends_with(' ') && !out.trim().is_empty() {
                out.pop();
            }
            out.push(',');
            let mut j = i + 1;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            if j < chars.len() {
                out.push(' ');
            }
            i = j;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `needs:`, `effect:`, `seen by:` with their contents in one column.
fn align_clause(code: &str) -> String {
    let t = code.trim_start();
    let ind = &code[..code.len() - t.len()];
    for kw in ["needs:", "effect:", "seen by:"] {
        if let Some(rest) = t.strip_prefix(kw) {
            let rest = rest.trim_start();
            if rest.is_empty() {
                return format!("{}{}", ind, kw);
            }
            return format!("{}{:<9}{}", ind, kw, rest);
        }
    }
    code.to_string()
}

const COMMENT_COL_MAX: usize = 88;

pub fn format(src: &str) -> String {
    let src = src.replace("\r\n", "\n");
    // code and comment per line
    let mut lines: Vec<(String, Option<String>)> = vec![];
    for raw in src.lines() {
        let raw = raw.trim_end();
        let (code, comment) = split_comment(raw);
        let code = code.trim_end();
        if code.trim().is_empty() {
            // a whole-line comment or a blank line: keep its indentation as it is
            lines.push((raw.to_string(), None));
            continue;
        }
        let code = align_clause(&space_commas(code));
        lines.push((code, comment.map(|c| c.to_string())));
    }
    // trailing comments keep the column the author gave them, at least two spaces
    // clear of the code; consecutive lines whose comments shared a column still do
    let src_cols: Vec<usize> = src
        .lines()
        .map(|l| split_comment(l.trim_end()).0.chars().count())
        .collect();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].1.is_none() {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < lines.len() && lines[j].1.is_some() && src_cols[j] == src_cols[i] {
            j += 1;
        }
        let need = lines[i..j]
            .iter()
            .map(|x| x.0.chars().count() + 2)
            .max()
            .unwrap_or(0);
        let col = need.max(src_cols[i]);
        for line in lines.iter_mut().take(j).skip(i) {
            let w = line.0.chars().count();
            let pad = if col <= COMMENT_COL_MAX {
                col.saturating_sub(w).max(2)
            } else {
                2
            };
            let c = line.1.take().unwrap();
            line.0 = format!("{}{}{}", line.0, " ".repeat(pad), c);
        }
        i = j;
    }
    // blank lines: at most one in a row, none at the start or end
    let mut out = String::new();
    let mut blank = 0;
    for (l, _) in lines {
        if l.trim().is_empty() {
            blank += 1;
            continue;
        }
        if blank > 0 && !out.is_empty() {
            out.push('\n');
        }
        blank = 0;
        out.push_str(&l);
        out.push('\n');
    }
    out
}

fn toks(src: &str) -> Result<Vec<Tok>, String> {
    lex(src)
        .map(|ts| ts.into_iter().map(|t| t.tok).collect())
        .map_err(|(l, m)| format!("line {}: {}", l, m))
}

/// The formatted text, checked to mean the same as the original.
pub fn format_checked(src: &str) -> Result<String, String> {
    let before = toks(src)?;
    let out = format(src);
    match toks(&out) {
        Ok(after) if after == before => Ok(out),
        _ => Err("formatting would change the story's tokens, so nothing was written (please report this)".into()),
    }
}
