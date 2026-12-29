//! Damages sources in ways that a seed decides, so that every finding can be made again.

/// Longer sources would only show the limits on size.
const LONGEST: usize = 64 * 1024;
const MOST_CHANGES: usize = 4;

/// Texts that parsers and layouts have trouble with.
const HOSTILE: [&str; 40] = [
    "{",
    "}",
    "[",
    "]",
    "(",
    ")",
    "<",
    ">",
    "\"",
    "'",
    "\\",
    "|",
    "||",
    "~",
    "\\n",
    "\\N",
    "\\G",
    "<<",
    ">>",
    "[[",
    "]]",
    "<b>",
    "</size>",
    "<size:999999>",
    "<table>",
    "<td colspan='999'>",
    "!while 1",
    "!include x",
    "%json_add([], 1)",
    "$x",
    "*/",
    "/*",
    "/'",
    "\u{0}",
    "\u{202e}",
    "\u{1f469}\u{200d}\u{1f4bb}",
    "\u{e9}",
    "e\u{301}",
    "\t",
    "\r",
];

const NUMBERS: [&str; 14] = [
    "0",
    "-1",
    "1",
    "65536",
    "2147483648",
    "-2147483649",
    "9223372036854775807",
    "-9223372036854775808",
    "1e308",
    "-1e308",
    "1e-320",
    "nan",
    "inf",
    "0.0000001",
];

/// SplitMix64 of Steele, Lea and Flood, 2014.
#[derive(Clone, Debug)]
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// A number below `end`; 0 when there is none.
    fn below(&mut self, end: usize) -> usize {
        (self.next() % end.max(1) as u64) as usize
    }

    fn pick<'a>(&mut self, texts: &[&'a str]) -> &'a str {
        texts[self.below(texts.len())]
    }
}

/// A damaged copy of `source`, sometimes with lines of `donor`.
pub fn mutate(source: &str, donor: &str, random: &mut Random) -> String {
    let changes = 1 + random.below(MOST_CHANGES);
    let mutant = (0..changes).fold(source.to_owned(), |text, _| change(&text, donor, random));
    cut(&mutant, LONGEST).to_owned()
}

fn change(text: &str, donor: &str, random: &mut Random) -> String {
    match random.below(12) {
        0 => edit_lines(text, random, |_, _| String::new()),
        1 => edit_lines(text, random, |line, _| format!("{line}{line}")),
        2 => edit_lines(text, random, |line, random| {
            line.repeat(2 + random.below(300))
        }),
        3 => {
            let lines: Vec<&str> = donor.split_inclusive('\n').collect();
            let given = random
                .pick(if lines.is_empty() { &[""] } else { &lines })
                .to_owned();
            edit_lines(text, random, |line, _| format!("{given}{line}"))
        }
        4 => replace_number(text, random),
        5 => {
            let (from, to) = (place(text, random), place(text, random));
            let (from, to) = (from.min(to), from.max(to));
            format!("{}{}", &text[..from], &text[to..])
        }
        6 => text[..place(text, random)].to_owned(),
        7 => {
            let token = random.pick(&HOSTILE).repeat(1 + random.below(3_000));
            insert(text, &token, random)
        }
        8 => {
            let (from, to) = (place(text, random), place(text, random));
            let part = cut(&text[from.min(to)..from.max(to)], 200).to_owned();
            insert(text, &part.repeat(1 + random.below(40)), random)
        }
        9 => {
            let at = place(text, random);
            let rest = text[at..].chars().skip(1);
            text[..at].chars().chain(rest).collect()
        }
        _ => insert(text, random.pick(&HOSTILE), random),
    }
}

/// Replaces one line, its end included, by what `edit` makes of it.
fn edit_lines(
    text: &str,
    random: &mut Random,
    edit: impl Fn(&str, &mut Random) -> String,
) -> String {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let chosen = random.below(lines.len());
    let edited = lines
        .iter()
        .enumerate()
        .map(|(index, line)| match index == chosen {
            true => edit(line, random),
            false => (*line).to_owned(),
        });
    edited.collect()
}

fn replace_number(text: &str, random: &mut Random) -> String {
    let is_digit = |at: usize| text.as_bytes()[at].is_ascii_digit();
    let starts: Vec<usize> = (0..text.len())
        .filter(|&at| is_digit(at) && (at == 0 || !is_digit(at - 1)))
        .collect();
    let number = random.pick(&NUMBERS);
    let Some(&start) = starts.get(random.below(starts.len())) else {
        return insert(text, number, random);
    };
    let rest = text[start..].trim_start_matches(|ch: char| ch.is_ascii_digit());
    format!("{}{number}{rest}", &text[..start])
}

fn insert(text: &str, part: &str, random: &mut Random) -> String {
    let (before, after) = text.split_at(place(text, random));
    format!("{before}{part}{after}")
}

/// A place between two characters.
fn place(text: &str, random: &mut Random) -> usize {
    text.floor_char_boundary(random.below(text.len() + 1))
}

fn cut(text: &str, length: usize) -> &str {
    &text[..text.floor_char_boundary(length)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_make_the_same_mutants_from_the_same_seed() {
        // given
        let source = "@startuml\nclass Ą { 12 }\n@enduml\n";
        let make = |seed| {
            let mut random = Random::new(seed);
            (0..500)
                .map(|_| mutate(source, "note as N\n", &mut random))
                .collect::<Vec<_>>()
        };
        // when
        let mutants = make(7);
        // then
        assert_eq!(mutants, make(7));
        assert_ne!(mutants, make(8));
        assert!(mutants.iter().all(|mutant| mutant.len() <= LONGEST));
    }

    #[test]
    fn should_damage_an_empty_source() {
        // given
        let mut random = Random::new(1);
        // when
        let mutants: Vec<String> = (0..500).map(|_| mutate("", "", &mut random)).collect();
        // then
        assert!(mutants.iter().any(|mutant| mutant.contains('{')));
    }
}
