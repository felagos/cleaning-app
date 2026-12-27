//! Text for the user, not translated yet. The core says what happened with a key and its data; the
//! window chooses the words. The elevated process may belong to another account, so it cannot know
//! the language either: what it stores in the history is this.

use std::fmt::Display;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// Key of a translation, with the data it mentions.
    Key { key: String, args: Vec<(String, String)> },
    /// Text that is already final, such as an explanation written by Windows.
    Raw(String),
}

/// One or several sentences.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message(Vec<Part>);

/// Start of a stored message. Version 0.1.0 stored sentences in Spanish, with nothing in front.
const MARK: &str = "@1\n";

impl Message {
    pub fn new(key: &str) -> Self {
        Self(vec![Part::Key { key: key.into(), args: Vec::new() }])
    }

    pub fn raw(text: impl Into<String>) -> Self {
        let text = text.into();
        Self(if text.is_empty() { Vec::new() } else { vec![Part::Raw(text)] })
    }

    /// Adds data to the last sentence.
    pub fn with(mut self, name: &str, value: impl Display) -> Self {
        if let Some(Part::Key { args, .. }) = self.0.last_mut() {
            args.push((name.into(), value.to_string()));
        }
        self
    }

    /// Adds more sentences at the end.
    pub fn then(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        self
    }

    pub fn parts(&self) -> &[Part] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// To store it. The format is on the user's machine: it can grow, but not change.
    pub fn to_text(&self) -> String {
        if self.is_empty() {
            return String::new();
        }
        let lines: Vec<String> = self
            .0
            .iter()
            .map(|p| match p {
                Part::Raw(t) => format!("={}", escape(t)),
                Part::Key { key, args } => {
                    let args = args.iter().map(|(n, v)| format!("\t{n}={}", escape(v)));
                    std::iter::once(key.clone()).chain(args).collect()
                }
            })
            .collect();
        format!("{MARK}{}", lines.join("\n"))
    }

    pub fn from_text(text: &str) -> Self {
        let Some(lines) = text.strip_prefix(MARK) else { return Self::raw(text) };
        let part = |line: &str| match line.strip_prefix('=') {
            Some(t) => Part::Raw(unescape(t)),
            None => {
                let mut fields = line.split('\t');
                let key = fields.next().unwrap_or_default().into();
                let args = fields.filter_map(|f| f.split_once('=')).map(|(n, v)| (n.into(), unescape(v)));
                Part::Key { key, args: args.collect() }
            }
        };
        Self(lines.split('\n').map(part).collect())
    }
}

fn escape(text: &str) -> String {
    text.replace('\\', r"\\").replace('\n', r"\n").replace('\r', r"\r").replace('\t', r"\t")
}

fn unescape(text: &str) -> String {
    let (mut result, mut chars) = (String::new(), text.chars());
    while let Some(c) = chars.next() {
        result.push(match c {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some('r') => '\r',
                Some('t') => '\t',
                Some(other) => other,
                None => '\\',
            },
            c => c,
        });
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_read_back_as_written() {
        for m in [
            Message::default(),
            Message::new("errors.denied"),
            Message::raw("some\\new\ttab\r\nline = 1"),
            Message::new("a.b")
                .with("path", "some\\n\tx=1")
                .with("code", 5)
                .then(Message::raw("@1"))
                .then(Message::new("c.d")),
        ] {
            assert_eq!(Message::from_text(&m.to_text()), m);
        }
    }

    /// If this fails, notes already stored could no longer be read.
    #[test]
    fn the_stored_format_does_not_change() {
        let m = Message::new("a.b").with("code", 5).then(Message::raw("x\ny"));
        assert_eq!(m.to_text(), "@1\na.b\tcode=5\n=x\\ny");
        // A sentence stored by version 0.1.0 is shown as is.
        assert_eq!(
            Message::from_text("Se detendrá al reiniciar el equipo."),
            Message::raw("Se detendrá al reiniciar el equipo.")
        );
    }
}
