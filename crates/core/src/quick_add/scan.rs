//! Tiny cursor for hand-written matching over normalized text.

#[derive(Clone, Copy)]
pub struct Scan<'a> {
    pub text: &'a [char],
    pub at: usize,
}

pub fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl<'a> Scan<'a> {
    pub fn new(text: &'a [char], at: usize) -> Self {
        Scan { text, at }
    }

    pub fn peek(&self) -> Option<char> {
        self.text.get(self.at).copied()
    }

    pub fn spaces(&mut self) -> usize {
        let from = self.at;
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
        self.at - from
    }

    pub fn eat(&mut self, c: char) -> bool {
        let hit = self.peek() == Some(c);
        self.at += hit as usize;
        hit
    }

    /// The next character does not continue a word.
    pub fn at_word_end(&self) -> bool {
        self.peek().is_none_or(|c| !is_word(c))
    }

    /// Letters only, so "3pm" splits into a number and a word.
    pub fn word(&mut self) -> String {
        let from = self.at;
        while self.peek().is_some_and(char::is_alphabetic) {
            self.at += 1;
        }
        self.text[from..self.at].iter().collect()
    }

    /// Skips a whole word when it is one of `options`.
    pub fn one_of<'b>(&mut self, options: &[&'b str]) -> Option<&'b str> {
        let mut probe = *self;
        let word = probe.word();
        let hit = options.iter().find(|&&o| o == word).copied().filter(|_| probe.at_word_end())?;
        *self = probe;
        Some(hit)
    }

    /// A number of 1 to `max` digits that no further digit follows.
    pub fn number(&mut self, max: usize) -> Option<u32> {
        let mut probe = *self;
        while probe.peek().is_some_and(|c| c.is_ascii_digit()) {
            probe.at += 1;
        }
        let digits = probe.at - self.at;
        if digits == 0 || digits > max {
            return None;
        }
        let n = self.text[self.at..probe.at].iter().collect::<String>().parse().ok()?;
        self.at = probe.at;
        Some(n)
    }

    /// A literal phrase whose spaces match any run of spaces, or none at all.
    /// Persian compounds are written all three ways.
    pub fn phrase(&mut self, phrase: &str) -> bool {
        let mut probe = *self;
        for c in phrase.chars() {
            if c == ' ' {
                probe.spaces();
            } else if !probe.eat(c) {
                return false;
            }
        }
        if !probe.at_word_end() {
            return false;
        }
        *self = probe;
        true
    }

    /// Skips the longest of `phrases` that is here.
    pub fn any(&mut self, phrases: &[String]) -> bool {
        let ends = phrases.iter().filter_map(|phrase| {
            let mut probe = *self;
            probe.phrase(phrase).then_some(probe.at)
        });
        let longest = ends.max();
        self.at = longest.unwrap_or(self.at);
        longest.is_some()
    }

    /// Longest matching phrase and its value.
    pub fn lookup<S: AsRef<str>, T: Copy>(&mut self, table: &[(S, T)]) -> Option<T> {
        let mut best: Option<(usize, T)> = None;
        for (phrase, value) in table {
            let value = *value;
            let mut probe = *self;
            if probe.phrase(phrase.as_ref()) && best.is_none_or(|(at, _)| probe.at > at) {
                best = Some((probe.at, value));
            }
        }
        let (at, value) = best?;
        self.at = at;
        Some(value)
    }
}
