//! Reads the DOT that PlantUML writes and brings it into a form in which two graphs can be compared.
use std::collections::HashMap;

/// A statement of a graph without the numbers that only name things.
#[derive(Clone, Debug, PartialEq)]
pub struct Statement {
    /// Its words, with `#` where a size stands.
    pub text: String,
    pub sizes: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Word(String),
    Markup(String),
    Mark(char),
    Arrow,
}

/// The statements of a graph in their order, or what is wrong with the text.
pub fn read(text: &str) -> Result<Vec<Statement>, String> {
    let tokens = split_tokens(text)?;
    let mut reader = Reader::default();
    let mut rest = tokens.as_slice();
    while rest.first().is_some_and(|token| *token != Token::Mark('{')) {
        rest = &rest[1..];
    }
    while !rest.is_empty() {
        rest = reader.read_statement(rest)?;
    }
    Ok(reader.statements)
}

fn split_tokens(text: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let (token, length) = match first {
            '"' => {
                let end = rest[1..].find('"').ok_or("a string without an end")?;
                (Some(Token::Word(rest[1..=end].to_owned())), end + 2)
            }
            '<' => {
                let end = find_markup_end(rest).ok_or("markup without an end")?;
                (Some(Token::Markup(rest[1..end].to_owned())), end + 1)
            }
            '-' if rest.starts_with("->") => (Some(Token::Arrow), 2),
            '{' | '}' | '[' | ']' | ';' | ',' | '=' => (Some(Token::Mark(first)), 1),
            _ if first.is_whitespace() => (None, first.len_utf8()),
            _ => {
                let is_word = |c: char| !c.is_whitespace() && !"{}[];,=\"<".contains(c);
                let end = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
                let end = rest[..end].find("->").unwrap_or(end).max(first.len_utf8());
                (Some(Token::Word(rest[..end].to_owned())), end)
            }
        };
        tokens.extend(token);
        rest = &rest[length..];
    }
    Ok(tokens)
}

fn find_markup_end(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (at, c) in text.char_indices() {
        match c {
            '<' => depth += 1,
            '>' if depth == 1 => return Some(at),
            '>' => depth -= 1,
            _ => {}
        }
    }
    None
}

#[derive(Default)]
struct Reader {
    statements: Vec<Statement>,
    names: HashMap<String, usize>,
    depth: usize,
}

impl Reader {
    fn read_statement<'t>(&mut self, tokens: &'t [Token]) -> Result<&'t [Token], String> {
        match tokens {
            [Token::Mark(';'), rest @ ..] => Ok(rest),
            [Token::Mark('{'), rest @ ..] => {
                self.push("{".into(), Vec::new());
                self.depth += 1;
                Ok(rest)
            }
            [Token::Mark('}'), rest @ ..] => {
                self.depth = self.depth.saturating_sub(1);
                self.push("}".into(), Vec::new());
                Ok(rest)
            }
            [Token::Word(word), Token::Word(name), Token::Mark('{'), ..] if word == "subgraph" => {
                let name = self.name(name);
                self.push(format!("subgraph {name}"), Vec::new());
                Ok(&tokens[2..])
            }
            [Token::Word(name), Token::Mark('='), value, rest @ ..] => {
                let (text, sizes) = self.describe(name, value)?;
                self.push(text, sizes);
                Ok(rest)
            }
            [Token::Word(_), ..] => self.read_element(tokens),
            _ => Err(format!("a statement that starts with {:?}", tokens.first())),
        }
    }

    /// A node or an edge with its attributes.
    fn read_element<'t>(&mut self, tokens: &'t [Token]) -> Result<&'t [Token], String> {
        let mut words = Vec::new();
        let mut rest = tokens;
        while let [Token::Word(name), after @ ..] = rest {
            words.push(self.name(name));
            rest = after.strip_prefix(&[Token::Arrow]).unwrap_or(after);
            if after.first() != Some(&Token::Arrow) {
                break;
            }
        }
        let (mut text, mut sizes) = (words.join(" -> "), Vec::new());
        let Some(after) = rest.strip_prefix(&[Token::Mark('[')]) else {
            self.push(text, sizes);
            return Ok(rest);
        };
        rest = after;
        loop {
            match rest {
                [Token::Mark(','), after @ ..] => rest = after,
                [Token::Mark(']'), after @ ..] => {
                    self.push(text, sizes);
                    return Ok(after);
                }
                [Token::Word(name), Token::Mark('='), value, after @ ..] => {
                    let (part, more) = self.describe(name, value)?;
                    text = format!("{text} {part}");
                    sizes.extend(more);
                    rest = after;
                }
                _ => {
                    return Err(format!(
                        "attributes of {text:?} that go on with {:?}",
                        rest.first()
                    ));
                }
            }
        }
    }

    /// An attribute and the sizes in it; colours say nothing about the layout.
    fn describe(&mut self, name: &str, value: &Token) -> Result<(String, Vec<f64>), String> {
        match (name, value) {
            ("color", _) => Ok((String::new(), Vec::new())),
            ("width" | "height" | "nodesep" | "ranksep", Token::Word(size)) => {
                let size = size.parse().map_err(|_| format!("{name} is {size:?}"))?;
                Ok((format!("{name}=#"), vec![size]))
            }
            ("sametail", Token::Word(word)) => {
                Ok((format!("{name}={}", self.name(word)), Vec::new()))
            }
            (_, Token::Word(word)) => Ok((format!("{name}={word}"), Vec::new())),
            (_, Token::Markup(markup)) => {
                let (text, sizes) = self.simplify(markup);
                Ok((format!("{name}=<{text}>"), sizes))
            }
            _ => Err(format!("{name} is {value:?}")),
        }
    }

    fn simplify(&mut self, markup: &str) -> (String, Vec<f64>) {
        let mut sizes = Vec::new();
        let mut words = Vec::new();
        for word in markup.replace('>', " > ").split_whitespace() {
            match word.split_once('=') {
                Some(("BGCOLOR" | "COLOR", _)) => {}
                Some((name @ ("WIDTH" | "HEIGHT"), size)) => {
                    sizes.extend(size.trim_matches('"').parse::<f64>());
                    words.push(format!("{name}=#"));
                }
                Some(("PORT", port)) => {
                    words.push(format!("PORT={}", self.name_port(port.trim_matches('"'))));
                }
                _ => words.push(word.to_owned()),
            }
        }
        (words.join(" "), sizes)
    }

    /// Ports of rows carry a digest or a number.
    fn name_port(&mut self, port: &str) -> String {
        let is_row = port.len() > 1 && port.starts_with('p');
        if is_row {
            "row".to_owned()
        } else {
            port.to_owned()
        }
    }

    /// Replaces the number in a name by the place where it is met first.
    fn name(&mut self, name: &str) -> String {
        let (name, port) = name.split_once(':').unwrap_or((name, ""));
        let ports: Vec<_> = port.split(':').map(|port| self.name_port(port)).collect();
        let ports = ports.join(":");
        let start = name
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(name.len());
        let digits = name[start..].find(|c: char| !c.is_ascii_digit());
        let end = digits.map_or(name.len(), |count| start + count);
        let word = if name.starts_with("za") {
            "za"
        } else {
            &name[..start]
        };
        if start == end {
            return format!("{name}:{ports}");
        }
        let key = match word {
            "sh" => format!("sh{}", &name[start..end]),
            "za" => name.to_owned(),
            _ => format!("cluster{}", &name[start..end]),
        };
        let next = self.names.len();
        let number = *self.names.entry(key).or_insert(next);
        format!(
            "{word}{number}{}:{ports}",
            if word == "za" { "" } else { &name[end..] }
        )
    }

    fn push(&mut self, text: String, sizes: Vec<f64>) {
        let is_colour = text.is_empty();
        if !is_colour {
            let text = format!("{:1$}{text}", "", self.depth * 2);
            self.statements.push(Statement { text, sizes });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_ignore_numbers_that_only_name_things() {
        // given
        let first = "digraph unix {\nnodesep=0.5;\nsh0006->sh0007[minlen=1,color=\"#00000A\"];\n}";
        let second = "digraph unix {\nnodesep=0.6;\nsh0016->sh0009[minlen=1,color=\"#0000AA\"];\n}";
        // when
        let graphs = [first, second].map(|text| read(text).expect("a graph"));
        // then
        let texts = |graph: &[Statement]| -> Vec<String> {
            graph
                .iter()
                .map(|statement| statement.text.clone())
                .collect()
        };
        assert_eq!(texts(&graphs[0]), texts(&graphs[1]));
        assert_eq!(graphs[0][1].sizes, [0.5]);
    }

    #[test]
    fn should_take_sizes_out_of_markup() {
        // given
        let text = r##"digraph unix {sh01 [label=<<TABLE BGCOLOR="#00000F" WIDTH="78" HEIGHT="19"><TR><TD></TD></TR></TABLE>>];}"##;
        // when
        let graph = read(text).expect("a graph");
        // then
        assert_eq!(graph[1].sizes, [78., 19.]);
        assert_eq!(
            graph[1].text.trim(),
            "sh0: label=<<TABLE WIDTH=# HEIGHT=# > <TR > <TD > </TD > </TR > </TABLE >>"
        );
    }
}
