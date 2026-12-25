//! Friendly error messages with the source line, a caret and a hint.

use crate::ast::Pos;

#[derive(Debug, Clone, PartialEq)]
pub struct Diag {
    pub pos: Pos,
    pub msg: String,
    pub hint: Option<String>,
}

impl Diag {
    pub fn new(pos: Pos, msg: impl Into<String>) -> Self {
        Diag { pos, msg: msg.into(), hint: None }
    }

    pub fn hint(mut self, h: impl Into<String>) -> Self {
        self.hint = Some(h.into());
        self
    }

    /// Render using the right file out of several (`files[pos.file]`).
    pub fn render_in(&self, files: &[(String, String)], color: bool) -> String {
        match files.get(self.pos.file as usize).or(files.first()) {
            Some((name, src)) => self.render(name, src, color),
            None => format!("problem: {}\n", self.msg),
        }
    }

    /// Render the message the way the `nhsp` command prints it.
    pub fn render(&self, file: &str, src: &str, color: bool) -> String {
        let (red, blue, green, bold, reset) =
            if color { ("\x1b[31;1m", "\x1b[34;1m", "\x1b[32m", "\x1b[1m", "\x1b[0m") } else { ("", "", "", "", "") };
        let line_no = self.pos.line.max(1) as usize;
        let line_text = src.lines().nth(line_no - 1).unwrap_or("");
        let gutter = line_no.to_string().len();
        let pad = " ".repeat(gutter);
        let col = self.pos.col.max(1) as usize;
        let caret_pad: String = line_text.chars().take(col - 1).map(|c| if c == '\t' { '\t' } else { ' ' }).collect();
        let mut out = format!(
            "{red}problem{reset}{bold}: {}{reset}\n{pad}{blue}-->{reset} {}:{}:{}\n{pad} {blue}|{reset}\n{blue}{line_no}{reset} {blue}|{reset} {}\n{pad} {blue}|{reset} {caret_pad}{red}^{reset}\n",
            self.msg, file, line_no, col, line_text
        );
        if let Some(h) = &self.hint {
            out.push_str(&format!("{pad} {blue}={reset} {green}fix{reset}: {h}\n"));
        }
        out
    }
}

/// Small edit distance, used to suggest names when one is misspelled.
pub fn closest<'a>(name: &str, options: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut best: Option<(usize, &str)> = None;
    for o in options {
        let d = distance(name, o);
        let limit = name.chars().count().div_ceil(3).max(1);
        if d <= limit && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, o));
        }
    }
    best.map(|(_, o)| o.to_string())
}

fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[b.len()]
}
