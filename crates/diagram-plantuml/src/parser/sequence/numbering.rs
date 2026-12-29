//! `autonumber`: dotted counters and their formats.
//! Based on PlantUML MIT AutoNumber, Delay, Divider and others. Copyright 2009-2024 Arnaud Roques.
use super::syntax::Numbering;

const DEFAULT_FORMAT: &str = "<b>0</b>";

#[derive(Clone, Debug)]
pub(super) struct Counter {
    parts: Vec<u64>,
    separators: Vec<char>,
    step: u64,
    format: String,
    running: bool,
}

impl Default for Counter {
    fn default() -> Self {
        Self {
            parts: vec![1],
            separators: Vec::new(),
            step: 1,
            format: DEFAULT_FORMAT.to_owned(),
            running: false,
        }
    }
}

impl Counter {
    pub fn applied(self, command: Numbering) -> Self {
        match command {
            Numbering::Start {
                start,
                step,
                format,
            } => {
                let (parts, separators) = split_number(start.as_deref().unwrap_or("1"));
                Self {
                    parts,
                    separators,
                    step: step.map_or(1, |step| step.unsigned_abs().min(1_000_000)),
                    format: format.unwrap_or_else(|| DEFAULT_FORMAT.to_owned()),
                    running: true,
                }
            }
            Numbering::Stop => Self {
                running: false,
                ..self
            },
            Numbering::Resume { step, format } => Self {
                step: step.map_or(self.step, |step| step.unsigned_abs().min(1_000_000)),
                format: format.unwrap_or(self.format),
                running: true,
                ..self
            },
            Numbering::Raise(letter) => self.raised(letter),
        }
    }

    fn raised(mut self, letter: Option<char>) -> Self {
        let last = self.parts.len() - 1;
        let part = letter
            .filter(char::is_ascii_alphabetic)
            .map_or(last.saturating_sub(1), |letter| {
                usize::from(letter.to_ascii_uppercase() as u8 - b'A')
            });
        let part = part.min(last);
        self.parts[part] = self.parts[part].saturating_add(1);
        self.parts[part + 1..].fill(1);
        self
    }

    /// The number of the next message.
    pub fn take(&mut self) -> Option<String> {
        if !self.running {
            return None;
        }
        let number = self.print();
        if let Some(last) = self.parts.last_mut() {
            *last = last.saturating_add(self.step);
        }
        Some(number)
    }

    fn print(&self) -> String {
        let Some((start, end)) = find_digits(&self.format) else {
            return self.format.clone();
        };
        let width = self.format[start..end].matches('0').count();
        let mut number = String::new();
        for (index, part) in self.parts.iter().enumerate() {
            if index > 0 {
                number.push(self.separators.get(index - 1).copied().unwrap_or('.'));
            }
            number.push_str(&format!("{part:0width$}"));
        }
        format!("{}{number}{}", &self.format[..start], &self.format[end..])
    }
}

fn split_number(text: &str) -> (Vec<u64>, Vec<char>) {
    let digits = |ch: char| ch.is_ascii_digit();
    let parts = text.split(|ch| !digits(ch)).filter(|part| !part.is_empty());
    let parts: Vec<u64> = parts
        .map(|part| part.parse().unwrap_or(1))
        .take(16)
        .collect();
    let separators = text.chars().filter(|ch| !digits(*ch)).collect();
    match parts.is_empty() {
        true => (vec![1], Vec::new()),
        false => (parts, separators),
    }
}

/// The first run of `0` and `#` that is not inside a tag.
fn find_digits(format: &str) -> Option<(usize, usize)> {
    let mut in_tag = false;
    let start = format.char_indices().find(|(_, ch)| {
        in_tag = (in_tag || *ch == '<') && *ch != '>';
        !in_tag && matches!(ch, '0' | '#')
    })?;
    let rest = &format[start.0..];
    let length = rest.find(|ch| !matches!(ch, '0' | '#'));
    Some((start.0, start.0 + length.unwrap_or(rest.len())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(number: &str, format: Option<&str>) -> Counter {
        Counter::default().applied(Numbering::Start {
            start: Some(number.to_owned()),
            step: Some(10),
            format: format.map(str::to_owned),
        })
    }

    #[test]
    fn should_count_in_steps_and_keep_the_format_around_the_digits() {
        // given
        let mut counter = start("40", Some("<font color=#00f><b>Message 000:</b>"));
        // when
        let numbers = [counter.take(), counter.take()];
        // then
        assert_eq!(
            numbers.map(Option::unwrap),
            [
                "<font color=#00f><b>Message 040:</b>",
                "<font color=#00f><b>Message 050:</b>"
            ]
        );
    }

    #[test]
    fn should_raise_parts_of_dotted_numbers_and_resume_after_stopping() {
        // given
        let mut counter = start("1.1;1", None).applied(Numbering::Raise(Some('A')));
        // when
        let first = counter.take();
        let mut stopped = counter.applied(Numbering::Stop);
        let nothing = stopped.take();
        let resumed = stopped
            .applied(Numbering::Resume {
                step: None,
                format: Some("0".into()),
            })
            .take();
        // then
        assert_eq!(first.unwrap(), "<b>2.1;1</b>");
        assert_eq!(nothing, None);
        assert_eq!(resumed.unwrap(), "2.1;11");
    }
}
