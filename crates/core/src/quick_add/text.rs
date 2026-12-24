//! Working copy of the title that tokens are cut out of, stage by stage, while
//! every remaining character still knows its place in the raw input.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TokenKind {
    Due,
    Deadline,
    Estimate,
    Priority,
    Tag,
    Project,
}

/// A consumed span of the raw input, in UTF-16 units as the UI counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Span {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Copy)]
struct Cell {
    /// As typed.
    raw: char,
    /// As matched: lower case, with Persian digits and letters unified.
    norm: char,
    at: usize,
}

pub struct Tracked {
    cells: Vec<Cell>,
}

/// What may follow a word, the Persian comma, semicolon and question mark
/// included.
pub const PUNCTUATION: &str = ".,;:!?\u{60c}\u{61b}\u{61f}";

/// One-to-one, so positions stay valid. The zero-width non-joiner becomes a
/// space, since people write compounds with either.
pub fn normalize(c: char) -> char {
    match c {
        // Persian and Arabic digits.
        '\u{6f0}'..='\u{6f9}' => (b'0' + (c as u32 - 0x6f0) as u8) as char,
        '\u{660}'..='\u{669}' => (b'0' + (c as u32 - 0x660) as u8) as char,
        // Arabic yeh, alef maksura and kaf, as other keyboards have them.
        '\u{64a}' | '\u{649}' => '\u{6cc}',
        '\u{643}' => '\u{6a9}',
        // Alef with a hamza or wasla.
        '\u{623}' | '\u{625}' | '\u{671}' => '\u{627}',
        '\u{200c}' => ' ',
        // Decimal separator.
        '\u{66b}' => '.',
        _ => {
            let mut lower = c.to_lowercase();
            match (lower.next(), lower.next()) {
                (Some(l), None) => l,
                _ => c,
            }
        }
    }
}

impl Tracked {
    pub fn new(input: &str) -> Self {
        let mut at = 0;
        let cells = input
            .chars()
            .map(|raw| {
                let cell = Cell { raw, norm: normalize(raw), at };
                at += raw.len_utf16();
                cell
            })
            .collect();
        Tracked { cells }
    }

    /// Text to match against.
    pub fn norm(&self) -> Vec<char> {
        self.cells.iter().map(|c| c.norm).collect()
    }

    pub fn raw(&self) -> Vec<char> {
        self.cells.iter().map(|c| c.raw).collect()
    }

    pub fn text(&self) -> String {
        self.cells.iter().map(|c| c.raw).collect()
    }

    /// Records where `start..end` sits in the raw input, without its outer
    /// spaces. Earlier cuts inside the span split it.
    pub fn mark(&self, kind: TokenKind, start: usize, end: usize, spans: &mut Vec<Span>) {
        let mut run: &[Cell] = &self.cells[start..end];
        while !run.is_empty() {
            let mut n = 1;
            while n < run.len() && run[n].at == run[n - 1].at + run[n - 1].raw.len_utf16() {
                n += 1;
            }
            let (part, rest) = run.split_at(n);
            let first = part.iter().position(|c| !c.raw.is_whitespace());
            let last = part.iter().rposition(|c| !c.raw.is_whitespace());
            if let (Some(a), Some(b)) = (first, last) {
                let end = part[b].at + part[b].raw.len_utf16();
                spans.push(Span { kind, start: part[a].at, end });
            }
            run = rest;
        }
    }

    pub fn remove(&mut self, start: usize, end: usize) {
        self.cells.drain(start..end);
    }

    pub fn trim(&mut self) {
        while self.cells.last().is_some_and(|c| c.raw.is_whitespace()) {
            self.cells.pop();
        }
        let lead = self.cells.iter().take_while(|c| c.raw.is_whitespace()).count();
        self.cells.drain(..lead);
    }

    /// Cuts a token and tidies up: no doubled space stays behind, and trailing
    /// punctuation joins the word before it.
    pub fn remove_tidy(&mut self, start: usize, end: usize) {
        let space = |c: Option<&Cell>| c.is_some_and(|c| c.raw.is_whitespace());
        let (mut from, mut to) = (start, end);
        match self.cells.get(end) {
            Some(c) if PUNCTUATION.contains(c.raw) => {
                while from > 0 && space(self.cells.get(from - 1)) {
                    from -= 1;
                }
            }
            next if space(next) && start > 0 && space(self.cells.get(start - 1)) => {
                while space(self.cells.get(to)) {
                    to += 1;
                }
            }
            _ => {}
        }
        self.remove(from, to);
        self.trim();
    }
}

pub fn find(text: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.is_empty() || text.len() < needle.len() {
        return None;
    }
    (from..=text.len() - needle.len()).find(|&i| text[i..].starts_with(needle))
}

pub fn rfind(text: &[char], needle: &[char]) -> Option<usize> {
    if needle.is_empty() || text.len() < needle.len() {
        return None;
    }
    (0..=text.len() - needle.len()).rev().find(|&i| text[i..].starts_with(needle))
}
