//! Finds the styled spans, links and pictures inside one line.
//! Based on PlantUML MIT Splitter and others. Copyright 2009-2024 Arnaud Roques.
use super::{Token, Writer};
use crate::{
    RenderError,
    creole::{Atom, Change, DEEPEST, FontChange, Icon, MONOSPACED, Reference, Script, pictures},
    style::{
        Color,
        color::{self, ColorScheme},
    },
};

const LONGEST_TAG: usize = 2048;
const LONGEST_PICTURE: usize = 64 * 1024;

/// Where a span's content ends, and where reading goes on after it.
struct Region {
    end: usize,
    after: usize,
}

enum Markup {
    /// `lead` bytes of markup, then the content, then `tail` bytes.
    Span {
        change: Change,
        lead: usize,
        length: usize,
        tail: usize,
    },
    Atom(Atom, usize),
    Text(String, usize),
}

pub(super) fn write(line: &str, writer: &mut Writer<'_>) -> Result<(), RenderError> {
    let mut regions: Vec<Region> = Vec::new();
    let mut place = 0;
    let mut in_address = false;
    loop {
        while let Some(region) = regions.pop_if(|region| place >= region.end) {
            writer.push(Token::Close)?;
            place = region.after;
        }
        let end = regions.last().map_or(line.len(), |region| region.end);
        let rest = &line[place..end];
        let Some(ch) = rest.chars().next() else {
            return Ok(());
        };
        in_address = (in_address && !ch.is_whitespace()) || starts_address(rest);
        let markup = match in_address && rest.starts_with("//") {
            true => Some(Markup::Text("//".to_owned(), 2)),
            false => read(rest, writer)?,
        };
        match markup {
            Some(Markup::Span {
                change,
                lead,
                length,
                tail,
            }) if regions.len() < DEEPEST => {
                writer.push(Token::Open(change))?;
                regions.push(Region {
                    end: place + lead + length,
                    after: place + lead + length + tail,
                });
                place += lead;
            }
            Some(Markup::Atom(atom, used)) => {
                writer.push(Token::Atom(atom))?;
                place += used;
            }
            Some(Markup::Text(text, used)) => {
                writer.text(&text)?;
                place += used;
            }
            Some(Markup::Span { lead, .. }) => {
                writer.text(&rest[..lead])?;
                place += lead;
            }
            None => {
                writer.budget.charge(1)?;
                writer.text(&rest[..ch.len_utf8()])?;
                place += ch.len_utf8();
            }
        }
    }
}

fn starts_address(rest: &str) -> bool {
    ["https://", "http://", "ftp://", "file://"]
        .iter()
        .any(|scheme| rest.starts_with(scheme))
}

fn read(rest: &str, writer: &mut Writer<'_>) -> Result<Option<Markup>, RenderError> {
    let markup = match rest.as_bytes()[0] {
        b'~' | b'\\' => read_hidden(rest),
        b'&' => read_reference(rest),
        b'[' => read_link(rest),
        b'<' => {
            writer.budget.charge(rest.len().min(tag_limit(rest)))?;
            read_stereotype(rest)
                .or_else(|| read_picture(rest))
                .or_else(|| read_tag(rest, writer))
        }
        _ => None,
    };
    Ok(markup.or_else(|| read_symbol(rest)))
}

fn read_hidden(rest: &str) -> Option<Markup> {
    let next = rest[1..].chars().next()?;
    let hidden = match rest.as_bytes()[0] {
        b'\\' => next == '~',
        _ => is_hideable(next),
    };
    hidden.then(|| Markup::Text(next.to_string(), 2))
}

fn is_hideable(ch: char) -> bool {
    matches!(
        ch,
        '_' | '-' | '"' | '#' | ']' | '[' | '*' | '.' | '/' | '<'
    )
}

/// `&#8734;`
fn read_reference(rest: &str) -> Option<Markup> {
    let (digits, _) = rest.strip_prefix("&#")?.split_once(';')?;
    let code = match digits.strip_prefix(['x', 'X']) {
        Some(digits) => u32::from_str_radix(digits, 16).ok()?,
        None => digits.parse().ok()?,
    };
    Some(Markup::Text(printable(code)?.to_string(), digits.len() + 3))
}

fn printable(code: u32) -> Option<char> {
    char::from_u32(code).filter(|ch| !ch.is_control())
}

/// Two equal characters around at least one other.
fn read_symbol(rest: &str) -> Option<Markup> {
    let (mark, change) = [
        ("**", Change::Bold),
        ("//", Change::Italic),
        ("__", Change::Underline(None)),
        ("--", Change::Strike(None)),
        ("~~", Change::Wave(None)),
        ("\"\"", Change::Mono),
    ]
    .into_iter()
    .find(|(mark, _)| rest.starts_with(mark))?;
    let content = &rest[2..];
    let first = content.chars().next()?.len_utf8();
    let length = find_visible_after(first, content, &[mark])?.0;
    Some(Markup::Span {
        change,
        lead: 2,
        length,
        tail: 2,
    })
}

/// The first of `needles` that no `~` hides, as its place and length.
fn find_visible(text: &str, needles: &[&str]) -> Option<(usize, usize)> {
    find_visible_after(0, text, needles)
}

fn find_visible_after(start: usize, text: &str, needles: &[&str]) -> Option<(usize, usize)> {
    let mut hidden = false;
    for (place, ch) in text.char_indices() {
        if std::mem::take(&mut hidden) {
            continue;
        }
        let found = needles.iter().filter(|_| place >= start).find(|needle| {
            text.as_bytes()
                .get(place..place + needle.len())
                .is_some_and(|part| part.eq_ignore_ascii_case(needle.as_bytes()))
        });
        if let Some(needle) = found {
            return Some((place, needle.len()));
        }
        hidden = ch == '~' && text[place + 1..].starts_with(is_hideable);
    }
    None
}

/// `[[address{tooltip} text]]`; the address may be quoted.
fn read_link(rest: &str) -> Option<Markup> {
    let content = rest.strip_prefix("[[")?;
    let length = content.find("]]").filter(|length| *length > 0)?;
    let content = &content[..length];
    let address_end = match content.strip_prefix('"').and_then(|text| text.find('"')) {
        Some(quoted) => quoted + 2,
        None => content.find(['{', ' ']).unwrap_or(length),
    };
    let address = content[..address_end].trim_matches('"');
    let mut label = address_end;
    if let Some(tooltip) = content[label..].trim_start().strip_prefix('{') {
        label = length - tooltip.len() + tooltip.find('}').map_or(0, |end| end + 1);
    }
    label += content[label..].len() - content[label..].trim_start().len();
    if label == length {
        let address = address.to_owned();
        return Some(Markup::Span {
            change: Change::Link(address.as_str().into()),
            lead: 2,
            length: address_end,
            tail: length - address_end + 2,
        });
    }
    Some(Markup::Span {
        change: Change::Link(address.into()),
        lead: 2 + label,
        length: length - label,
        tail: 2,
    })
}

/// `<<name>>` in guillemets.
fn read_stereotype(rest: &str) -> Option<Markup> {
    let (name, _) = rest.strip_prefix("<<")?.split_once(">>")?;
    let is_name = !name.is_empty() && !name.contains(['<', '>']);
    is_name.then(|| Markup::Text(format!("«{}»", name.trim()), name.len() + 4))
}

/// `<&icon>`, `<:emoji:>` and `<$sprite>`, with an optional colour before and size after the name.
fn read_picture(rest: &str) -> Option<Markup> {
    let content = &rest[1..find_tag_end(rest)?];
    let used = content.len() + 2;
    let kind = content.find(['&', ':', '$'])?;
    let (color, content) = content.split_at(kind);
    let is_colored = color
        .strip_prefix('#')
        .is_some_and(|name| name.bytes().all(|byte| byte.is_ascii_alphanumeric()));
    if !color.is_empty() && !is_colored {
        return None;
    }
    let (kind, content) = content.split_at(1);
    let end = content
        .find(|ch: char| !(ch.is_alphanumeric() || matches!(ch, '_' | '-' | '/' | '.')))
        .unwrap_or(content.len());
    let (name, options) = content.split_at(end);
    if name.is_empty() || (kind == "$" && has_other_words(options)) {
        return None;
    }
    let icon = Icon {
        name: name.to_owned(),
        scale: read_scale(options),
        color: read_color(color).or_else(|| read_option_color(options)),
    };
    match kind {
        ":" if options.starts_with(':') => Some(read_emoji(icon, used)),
        "&" => Some(Markup::Atom(Atom::Icon(icon), used)),
        "$" => Some(Markup::Atom(Atom::Sprite(icon), used)),
        _ => None,
    }
}

/// Whether something other than a scale or a colour follows the name of a sprite, which makes it plain text.
fn has_other_words(options: &str) -> bool {
    let is_known = options.is_empty() || options.starts_with(['{', ',', '*']);
    let is_known = is_known
        || ["scale=", "color"]
            .iter()
            .any(|word| options.starts_with(word));
    !is_known
}

fn read_emoji(icon: Icon, used: usize) -> Markup {
    match pictures::find_emoji(&icon.name) {
        Some(letter) => Markup::Atom(
            Atom::Emoji(Icon {
                name: letter.into(),
                ..icon
            }),
            used,
        ),
        None => Markup::Text(format!("¿{}?", icon.name), used),
    }
}

fn read_scale(options: &str) -> f64 {
    let number = ["scale=", "*"]
        .into_iter()
        .find_map(|mark| options.split_once(mark))
        .map(|(_, rest)| {
            let end = rest.find(|ch: char| !(ch.is_ascii_digit() || ch == '.'));
            &rest[..end.unwrap_or(rest.len())]
        });
    number
        .and_then(|number| number.parse::<f64>().ok())
        .filter(|scale| *scale > 0.)
        .map_or(1., |scale| scale.min(20.))
}

fn read_option_color(options: &str) -> Option<Color> {
    let (_, color) = options.split_once("color")?;
    read_color(color.trim_matches(['=', ' ', ':', '}']))
}

fn read_color(name: &str) -> Option<Color> {
    let name = name.trim().trim_matches(['"', '\'']);
    if name.is_empty() {
        return None;
    }
    color::parse_brush(name, ColorScheme::Light).map(|brush| match brush {
        crate::scene::Brush::Solid(color) => color.into(),
        crate::scene::Brush::Linear(gradient) => gradient.stops[0].color.into(),
    })
}

fn find_tag_end(rest: &str) -> Option<usize> {
    let mut bytes = rest.bytes().take(tag_limit(rest));
    bytes.position(|byte| byte == b'>')
}

/// A tag that holds a whole picture may be longer than others.
fn tag_limit(rest: &str) -> usize {
    let holds_picture =
        |start: &[u8]| start.starts_with(b"<img") && start.windows(5).any(|part| part == b"data:");
    let start = &rest.as_bytes()[..rest.len().min(20)];
    if holds_picture(start) {
        return LONGEST_PICTURE;
    }
    LONGEST_TAG
}

fn read_tag(rest: &str, writer: &mut Writer<'_>) -> Option<Markup> {
    let end = find_tag_end(rest)?;
    let tag = &rest[1..end];
    if let Some(code) = tag.strip_prefix("U+") {
        let code = u32::from_str_radix(code, 16).ok()?;
        return Some(Markup::Text(printable(code)?.to_string(), end + 1));
    }
    let name_end = tag
        .find(|ch: char| !ch.is_ascii_alphabetic())
        .unwrap_or(tag.len());
    let (name, argument) = tag.split_at(name_end);
    let name = name.to_ascii_lowercase();
    if let Some(atom) = read_atom(&name, argument, writer) {
        return Some(Markup::Atom(atom, end + 1));
    }
    if name == "math" || name == "latex" {
        return read_formula((&name, end + 1), rest, writer);
    }
    let change = read_change(&name, argument)?;
    let content = &rest[end + 1..];
    let (length, tail) = find_visible(content, closers(&name)).unwrap_or((content.len(), 0));
    Some(Markup::Span {
        change,
        lead: end + 1,
        length,
        tail,
    })
}

fn read_atom(name: &str, argument: &str, writer: &mut Writer<'_>) -> Option<Atom> {
    let value = argument.trim_start_matches([':', ' ']);
    if value.len() == argument.len() || value.is_empty() {
        return None;
    }
    match name {
        "space" => {
            let size = value.trim_end_matches('/').parse::<u16>().ok()?;
            Some(Atom::Space(size.min(2000)))
        }
        "img" => {
            let source = read_attribute(value, "src").unwrap_or(value);
            let (address, options) = source.split_once('{').unwrap_or((source, ""));
            Some(Atom::Image(Reference {
                address: address.trim().to_owned(),
                scale: read_scale(options),
            }))
        }
        "qrcode" => {
            writer.remark("a QR code is shown as a box".to_owned());
            Some(Atom::Placeholder("QR code".to_owned()))
        }
        _ => None,
    }
}

fn read_attribute<'t>(text: &'t str, name: &str) -> Option<&'t str> {
    let value = text[text.find(name)? + name.len()..].trim_start();
    let value = value.strip_prefix('=')?.trim_start();
    let quoted = value
        .chars()
        .next()
        .filter(|ch| matches!(ch, '"' | '\''))
        .and_then(|quote| value[1..].split(quote).next());
    quoted.or_else(|| value.split_whitespace().next())
}

fn read_formula(tag: (&str, usize), rest: &str, writer: &mut Writer<'_>) -> Option<Markup> {
    let (name, lead) = tag;
    let closer = format!("</{name}>");
    let length = rest[lead..].find(&closer).filter(|length| *length > 0)?;
    writer.remark(format!("a <{name}> formula is shown as its source"));
    let text = rest[lead..lead + length].to_owned();
    Some(Markup::Text(text, lead + length + closer.len()))
}

type Closers = &'static [&'static str];

fn closers(name: &str) -> Closers {
    match name {
        "b" => &["</b>"],
        "i" => &["</i>"],
        "plain" => &["</plain>"],
        "sup" => &["</sup>"],
        "sub" => &["</sub>"],
        "u" => &["</u>"],
        "w" => &["</w>"],
        "back" => &["</back>"],
        "color" => &["</color>"],
        "size" => &["</size>"],
        "font" => &["</font>"],
        "text" => &["</text>"],
        _ => &["</s>", "</strike>", "</del>"],
    }
}

fn read_change(name: &str, argument: &str) -> Option<Change> {
    let value = argument.trim_start_matches([':', ' ']);
    let is_bare = argument.is_empty();
    let is_valued = value.len() < argument.len() && !value.is_empty();
    let color = || read_color(value);
    let is_marked = is_bare || argument.strip_prefix(':').is_some_and(is_line_color);
    Some(match name {
        "b" if is_bare => Change::Bold,
        "i" if is_bare => Change::Italic,
        "plain" if is_bare => Change::Plain,
        "sup" if is_bare => Change::Script(Script::Raised),
        "sub" if is_bare => Change::Script(Script::Lowered),
        "u" if is_marked => Change::Underline(color()),
        "w" if is_marked => Change::Wave(color()),
        "s" | "strike" | "del" if is_marked => Change::Strike(color()),
        "back" if is_marked || argument.strip_prefix(':').is_some_and(is_gradient) => {
            color().map_or(Change::Nothing, Change::Highlight)
        }
        "color" if is_valued => Change::Font(FontChange {
            color: color(),
            ..FontChange::default()
        }),
        "size" if is_valued => Change::Font(FontChange {
            size: Some(read_size(value)?),
            ..FontChange::default()
        }),
        "font" if is_valued => Change::Font(read_font(value)),
        "text" if argument.starts_with(':') => Change::Nothing,
        _ => return None,
    })
}

/// Colours of lines and grounds are names or six digits; with anything else the tag is no tag.
fn is_line_color(value: &str) -> bool {
    let is_name = |name: &str| {
        !name.is_empty()
            && name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    };
    match value.strip_prefix('#') {
        Some(digits) => digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit()),
        None => is_name(value),
    }
}

/// Two colours, of which the second has no `#`.
fn is_gradient(value: &str) -> bool {
    let parts = value.split_once(['-', '\\', '|', '/']);
    parts.is_some_and(|(from, to)| {
        is_line_color(from) && (is_line_color(to) || is_line_color(&format!("#{to}")))
    })
}

fn read_size(value: &str) -> Option<u16> {
    let size = value.trim().trim_matches('"').parse::<u16>().ok()?;
    Some(size.clamp(1, 400))
}

fn read_font(value: &str) -> FontChange {
    let size = read_attribute(value, "size").and_then(read_size);
    let color = read_attribute(value, "color").and_then(read_color);
    if size.is_some() || color.is_some() {
        return FontChange {
            family: None,
            size,
            color,
        };
    }
    let family = value.trim_end_matches('/').trim().trim_matches('"');
    let family = match family.to_ascii_lowercase().as_str() {
        "monospaced" | "monospace" => Some(MONOSPACED.into()),
        // `<font name=monospace>` asks for a font that is called "name=monospace", which there is not
        name if name.contains('=') => None,
        _ => Some(family.into()),
    };
    FontChange {
        family,
        ..FontChange::default()
    }
}

#[cfg(test)]
mod emoji_tests {
    use super::*;

    #[test]
    fn should_read_an_emoji_with_its_size_and_colour() {
        // given
        let text = "<#red:smile:*2>";
        // when
        let markup = read_picture(text);
        // then
        let Some(Markup::Atom(Atom::Emoji(icon), used)) = markup else {
            panic!("no emoji")
        };
        assert_eq!(
            (icon.name.as_str(), icon.scale, used),
            ("😄", 2., text.len())
        );
        assert_eq!(icon.color, Some(Color(0xff0000)));
    }
}
