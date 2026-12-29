//! `skinparam` lines and blocks, turned into style rules and plain parameters.
//! The meaning of each name follows PlantUML MIT FromSkinparamToStyle.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    color::ColorScheme,
    parse::{Parsed, Problem, describe},
    setting::{self, clean},
    sheet::{Rule, Selector, clean_stereotype},
};
use std::collections::BTreeMap;

/// One parameter after its blocks were flattened: `class { Font { Size 3 } }` is `classfontsize`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub line: usize,
    pub key: String,
    pub stereotypes: Vec<String>,
    pub value: String,
}

/// Longer than the name of any parameter. Blocks lengthen names, and every line in one repeats them.
const LONGEST_KEY: usize = 200;
const MOST_STEREOTYPES: usize = 16;

/// Reads one `skinparam` command: a single line, or the lines from its header to its last `}`.
pub(crate) fn read(lines: &[(usize, &str)]) -> Vec<Entry> {
    let mut prefixes: Vec<(String, Vec<String>)> = Vec::new();
    let mut entries = Vec::new();
    for (index, (line, text)) in lines.iter().enumerate() {
        let text = text.trim();
        let text = if index == 0 { skip_word(text) } else { text };
        if text.is_empty() || text.starts_with('\'') {
            continue;
        }
        if text.starts_with('}') {
            prefixes.pop();
            continue;
        }
        let (head, opens) = match text.strip_suffix('{') {
            Some(head) => (head.trim(), true),
            None => (text, false),
        };
        let (key, mut stereotypes, value) = split_entry(head);
        let outer = prefixes.last();
        let prefix = outer.map_or("", |(prefix, _)| prefix.as_str());
        let key = prefix
            .chars()
            .chain(key.chars())
            .take(LONGEST_KEY)
            .collect();
        stereotypes.extend(outer.map_or(&[][..], |(_, names)| names).iter().cloned());
        stereotypes.truncate(MOST_STEREOTYPES);
        if opens {
            prefixes.push((key, stereotypes));
            continue;
        }
        entries.push(Entry {
            line: *line,
            key,
            stereotypes,
            value: value.trim_end_matches('}').trim().to_owned(),
        });
        if text.ends_with('}') {
            prefixes.pop();
        }
    }
    entries
}

fn skip_word(text: &str) -> &str {
    text.find(char::is_whitespace)
        .map_or("", |end| text[end..].trim_start())
}

fn split_entry(text: &str) -> (String, Vec<String>, &str) {
    if let Some(start) = text.find("<<")
        && let Some(length) = text[start..].find(">>")
    {
        let end = start + length + 2;
        let names = text[start + 2..end - 2].split('&').map(clean_stereotype);
        // The rest of the key may follow the stereotype: `class<<a>>BorderColor red`.
        let tail = &text[end..];
        let stop = tail.find(char::is_whitespace).unwrap_or(tail.len());
        let key = clean(&format!("{}{}", text[..start].trim(), &tail[..stop]));
        return (key, names.collect(), tail[stop..].trim());
    }
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    (clean(&text[..end]), Vec::new(), text[end..].trim())
}

/// What the entries of a document amount to.
#[derive(Debug, Default)]
pub(crate) struct Lowered {
    pub rules: Vec<Rule>,
    /// Parameters that are not styles, such as `linetype`, by their cleaned names.
    pub parameters: BTreeMap<String, String>,
    pub problems: Vec<Problem>,
}

pub(crate) fn lower(entries: &[Entry], scheme: ColorScheme) -> Lowered {
    let mut lowered = Lowered::default();
    for entry in entries {
        let key = canonical_key(&entry.key);
        let value = entry.value.trim_matches('"').trim();
        let targets = find_targets(&key);
        if READ_TWICE.contains(&key.as_str()) {
            lowered.parameters.insert(key.clone(), value.to_owned());
        }
        if targets.is_empty() {
            keep_parameter(&mut lowered, entry, &key, value);
            continue;
        }
        for (names, property) in targets {
            let selector = Selector {
                names: names.iter().map(ToString::to_string).collect(),
                stereotypes: entry.stereotypes.clone(),
                depth: None,
            };
            let parsed = lower_value(entry.line, property, value, scheme);
            if key != "sequencemessagealignment" {
                // The other values of this one, such as `direction`, are no style.
                lowered.problems.extend(parsed.problems);
            }
            lowered
                .rules
                .extend(parsed.rules.into_iter().map(|rule| Rule {
                    selector: selector.clone(),
                    ..rule
                }));
        }
    }
    lowered
}

fn keep_parameter(lowered: &mut Lowered, entry: &Entry, key: &str, value: &str) {
    if PARAMETERS.contains(&key) || PARAMETER_ENDINGS.iter().any(|end| key.ends_with(end)) {
        lowered.parameters.insert(key.to_owned(), value.to_owned());
        return;
    }
    lowered.problems.push(Problem {
        line: entry.line,
        message: format!("unknown skinparam {:?}", entry.key),
    });
}

/// Values such as `red;line:blue;line.dashed;text:green` set several properties at once.
fn lower_value(line: usize, property: &str, value: &str, scheme: ColorScheme) -> Parsed {
    let is_color = property.ends_with("color");
    let mut parsed = Parsed::default();
    for (index, part) in value.split(';').enumerate() {
        let part = part.trim();
        let (name, part) = match part.split_once(':') {
            Some(("text", color)) if is_color => ("fontcolor", color),
            Some(("line", color)) if is_color => ("linecolor", color),
            Some(("back", color)) if is_color => ("backgroundcolor", color),
            _ if !is_color || index == 0 => (property, part),
            _ if part.ends_with("dashed") => ("linestyle", "dashed"),
            _ if part.ends_with("dotted") => ("linestyle", "dotted"),
            _ if part.ends_with("bold") => ("linethickness", "2"),
            _ => (property, part),
        };
        if part.is_empty() {
            continue;
        }
        match setting::read(name, part, scheme) {
            Ok(settings) => parsed.rules.push(Rule {
                selector: Selector::default(),
                settings,
                after: 0,
            }),
            Err(reason) => parsed.problems.push(Problem {
                line,
                message: describe(name, part, reason),
            }),
        }
    }
    parsed
}

/// PlantUML writes several names for the same parameter.
fn canonical_key(key: &str) -> String {
    for (from, to) in [
        ("sequenceparticipant", "participant"),
        ("sequenceactor", "actor"),
        ("sequencearrow", "arrow"),
        ("activityarrow", "arrow"),
        ("classarrow", "arrow"),
        ("componentarrow", "arrow"),
        ("objectarrow", "arrow"),
        ("statearrow", "arrow"),
        ("usecasearrow", "arrow"),
    ] {
        if let Some(rest) = key.strip_prefix(from) {
            return format!("{to}{rest}");
        }
    }
    match key.strip_suffix("align") {
        Some(start) => format!("{start}alignment"),
        None => key.to_owned(),
    }
}

type Target = (Vec<&'static str>, &'static str);

fn find_targets(key: &str) -> Vec<Target> {
    let direct: Vec<_> = DIRECT
        .iter()
        .filter(|(name, _, _)| *name == key)
        .map(|(_, names, property)| (names.to_vec(), *property))
        .collect();
    if direct.is_empty() {
        return find_font_target(key)
            .or_else(|| find_element_target(key))
            .into_iter()
            .collect();
    }
    direct.into_iter().chain(find_font_target(key)).collect()
}

const FONT_PROPERTIES: [&str; 4] = ["fontsize", "fontstyle", "fontcolor", "fontname"];

fn find_font_target(key: &str) -> Option<Target> {
    let property = FONT_PROPERTIES.into_iter().find(|end| key.ends_with(end))?;
    let element = &key[..key.len() - property.len()];
    let (_, names) = FONTS.iter().find(|(name, _)| *name == element)?;
    Some((names.to_vec(), property))
}

/// Elements that take the whole family of parameters, such as `nodeBorderColor`.
fn find_element_target(key: &str) -> Option<Target> {
    let element = ELEMENTS
        .into_iter()
        .filter(|name| key.starts_with(name))
        .max_by_key(|name| name.len())?;
    let rest = &key[element.len()..];
    if let Some(font) = rest.strip_prefix("stereotype") {
        let property = FONT_PROPERTIES.into_iter().find(|name| *name == font)?;
        return Some((vec![element, "stereotype"], property));
    }
    let property = [
        "backgroundcolor",
        "bordercolor",
        "borderthickness",
        "roundcorner",
        "diagonalcorner",
        "shadowing",
    ]
    .into_iter()
    .chain(FONT_PROPERTIES)
    .find(|name| *name == rest);
    match rest {
        "borderstyle" => Some((vec![element], "linestyle")),
        // PlantUML ignores these.
        "roundcorner" | "diagonalcorner" if WITHOUT_CORNERS.contains(&element) => None,
        _ => Some((vec![element], property?)),
    }
}

/// Elements whose corners follow only their styles.
const WITHOUT_CORNERS: [&str; 5] = ["note", "object", "state", "process", "action"];

const ELEMENTS: [&str; 34] = [
    "participant",
    "boundary",
    "control",
    "collections",
    "actor",
    "database",
    "entity",
    "package",
    "agent",
    "artifact",
    "card",
    "interface",
    "cloud",
    "component",
    "file",
    "folder",
    "frame",
    "hexagon",
    "node",
    "person",
    "queue",
    "rectangle",
    "stack",
    "storage",
    "usecase",
    "map",
    "archimate",
    "hnote",
    "rnote",
    "note",
    "object",
    "state",
    "process",
    "action",
];

const FONTS: [(&str, &[&str]); 20] = [
    ("header", &["document", "header"]),
    ("footer", &["document", "footer"]),
    ("caption", &["document", "caption"]),
    ("title", &["document", "title"]),
    ("sequencetitle", &["document", "title"]),
    ("legend", &["legend"]),
    ("arrow", &["arrow"]),
    ("activity", &["activity"]),
    ("activitydiamond", &["diamond"]),
    ("partition", &["composite"]),
    ("swimlanetitle", &["swimlane"]),
    ("sequencestereotype", &["stereotype"]),
    ("sequencereference", &["reference"]),
    ("sequencegroup", &["group"]),
    ("sequencegroupheader", &["groupheader"]),
    ("sequencedelay", &["delay"]),
    ("sequencedivider", &["separator"]),
    ("class", &["class", "header"]),
    ("classattribute", &["class"]),
    ("classstereotype", &["class", "stereotype"]),
];

/// Parameters whose name does not follow a pattern.
const DIRECT: [(&str, &[&str], &str); 88] = [
    (
        "sequencemessagealignment",
        &["arrow"],
        "horizontalalignment",
    ),
    ("sequenceboxfontcolor", &["box"], "fontcolor"),
    (
        "sequencereferencefontname",
        &["referenceheader"],
        "fontname",
    ),
    (
        "sequencereferencefontsize",
        &["referenceheader"],
        "fontsize",
    ),
    (
        "sequencereferencefontstyle",
        &["referenceheader"],
        "fontstyle",
    ),
    (
        "sequencereferencefontcolor",
        &["referenceheader"],
        "fontcolor",
    ),
    ("backgroundcolor", &["document"], "backgroundcolor"),
    ("shadowing", &[], "shadowing"),
    ("roundcorner", &[], "roundcorner"),
    ("defaultfontname", &[], "fontname"),
    ("defaultfontcolor", &[], "fontcolor"),
    ("defaultfontsize", &["element"], "fontsize"),
    ("defaulttextalignment", &[], "horizontalalignment"),
    ("hyperlinkcolor", &[], "hyperlinkcolor"),
    ("wrapwidth", &["element"], "maximumwidth"),
    ("minclasswidth", &[], "minimumwidth"),
    (
        "stereotypealignment",
        &["stereotype"],
        "horizontalalignment",
    ),
    ("noteshadowing", &["note"], "shadowing"),
    ("notetextalignment", &["note"], "horizontalalignment"),
    ("arrowthickness", &["arrow"], "linethickness"),
    ("arrowcolor", &["arrow"], "linecolor"),
    ("arrowstyle", &["arrow"], "linestyle"),
    ("arrowheadcolor", &["arrow"], "headcolor"),
    ("sequencereferencebordercolor", &["reference"], "linecolor"),
    (
        "sequencereferencebordercolor",
        &["referenceheader"],
        "linecolor",
    ),
    (
        "sequencereferencebackgroundcolor",
        &["reference"],
        "backgroundcolor",
    ),
    (
        "sequencereferenceheaderbackgroundcolor",
        &["referenceheader"],
        "backgroundcolor",
    ),
    ("sequencegroupborderthickness", &["group"], "linethickness"),
    ("sequencegroupbordercolor", &["group"], "linecolor"),
    ("sequencegroupbordercolor", &["groupheader"], "linecolor"),
    (
        "sequencegroupbackgroundcolor",
        &["groupheader"],
        "backgroundcolor",
    ),
    (
        "sequencegroupbodybackgroundcolor",
        &["group"],
        "backgroundcolor",
    ),
    ("sequenceboxbordercolor", &["box"], "linecolor"),
    ("sequenceboxbackgroundcolor", &["box"], "backgroundcolor"),
    ("sequencelifelinebordercolor", &["lifeline"], "linecolor"),
    (
        "sequencelifelinebackgroundcolor",
        &["activationbox"],
        "backgroundcolor",
    ),
    ("sequencedelaybordercolor", &["delay"], "linecolor"),
    (
        "sequencedividerbackgroundcolor",
        &["separator"],
        "backgroundcolor",
    ),
    ("sequencedividerbordercolor", &["separator"], "linecolor"),
    (
        "sequencedividerborderthickness",
        &["separator"],
        "linethickness",
    ),
    ("packagebackgroundcolor", &["group"], "backgroundcolor"),
    ("packagebackgroundcolor", &["package"], "backgroundcolor"),
    ("packagebordercolor", &["group"], "linecolor"),
    ("packagebordercolor", &["package"], "linecolor"),
    ("partitionbordercolor", &["composite"], "linecolor"),
    (
        "partitionbackgroundcolor",
        &["composite"],
        "backgroundcolor",
    ),
    ("partitionborderthickness", &["composite"], "linethickness"),
    (
        "activitystartcolor",
        &["circle", "start"],
        "backgroundcolor",
    ),
    ("activityendcolor", &["circle", "end"], "linecolor"),
    ("activitystopcolor", &["circle", "stop"], "linecolor"),
    ("activitybarcolor", &["activitybar"], "backgroundcolor"),
    ("activitybordercolor", &["activity"], "linecolor"),
    ("activityborderthickness", &["activity"], "linethickness"),
    ("activitybackgroundcolor", &["activity"], "backgroundcolor"),
    ("activityroundcorner", &["activity"], "roundcorner"),
    ("activityshadowing", &["activity"], "shadowing"),
    (
        "activitydiamondbackgroundcolor",
        &["diamond"],
        "backgroundcolor",
    ),
    ("activitydiamondbordercolor", &["diamond"], "linecolor"),
    (
        "swimlanetitlebackgroundcolor",
        &["swimlane"],
        "backgroundcolor",
    ),
    ("swimlanebordercolor", &["swimlane"], "linecolor"),
    ("swimlaneborderthickness", &["swimlane"], "linethickness"),
    ("titlebackgroundcolor", &["title"], "backgroundcolor"),
    ("titlebordercolor", &["title"], "linecolor"),
    ("titleborderthickness", &["title"], "linethickness"),
    ("titleborderroundcorner", &["title"], "roundcorner"),
    ("legendbackgroundcolor", &["legend"], "backgroundcolor"),
    ("legendbordercolor", &["legend"], "linecolor"),
    ("legendborderthickness", &["legend"], "linethickness"),
    ("legendborderroundcorner", &["legend"], "roundcorner"),
    ("classbackgroundcolor", &["class"], "backgroundcolor"),
    ("classbordercolor", &["class"], "linecolor"),
    ("classborderthickness", &["class"], "linethickness"),
    ("classroundcorner", &["class"], "roundcorner"),
    ("classshadowing", &["class"], "shadowing"),
    (
        "classheaderbackgroundcolor",
        &["class", "header"],
        "backgroundcolor",
    ),
    (
        "stereotypecbackgroundcolor",
        &["spotclass"],
        "backgroundcolor",
    ),
    ("stereotypecbordercolor", &["spotclass"], "linecolor"),
    (
        "stereotypeabackgroundcolor",
        &["spotabstractclass"],
        "backgroundcolor",
    ),
    (
        "stereotypeabordercolor",
        &["spotabstractclass"],
        "linecolor",
    ),
    (
        "stereotypeibackgroundcolor",
        &["spotinterface"],
        "backgroundcolor",
    ),
    ("stereotypeibordercolor", &["spotinterface"], "linecolor"),
    (
        "stereotypeebackgroundcolor",
        &["spotenum"],
        "backgroundcolor",
    ),
    ("stereotypeebordercolor", &["spotenum"], "linecolor"),
    (
        "stereotypenbackgroundcolor",
        &["spotannotation"],
        "backgroundcolor",
    ),
    ("stereotypenbordercolor", &["spotannotation"], "linecolor"),
    (
        "iconpubliccolor",
        &["visibilityicon", "public"],
        "linecolor",
    ),
    (
        "iconprivatecolor",
        &["visibilityicon", "private"],
        "linecolor",
    ),
    (
        "iconprotectedcolor",
        &["visibilityicon", "protected"],
        "linecolor",
    ),
];

/// Parameters that change a style and are read by themselves as well.
/// The circles of classes follow the size of the font, which have no style.
const READ_TWICE: [&str; 5] = [
    "roundcorner",
    "defaultfontsize",
    "notetextalignment",
    "defaulttextalignment",
    "sequencemessagealignment",
];

/// Parameters PlantUML knows that are not part of a style.
const PARAMETERS: [&str; 70] = [
    // PlantUML draws every life line one pixel wide.
    "sequencelifelineborderthickness",
    "statediagramedgelabelstyle",
    "activityshape",
    "actorstyle",
    "backgroundimage",
    "boxpadding",
    "circledcharacterradius",
    "circledcharacterfontsize",
    "circledcharacterfontname",
    "circledcharacterfontcolor",
    "circledcharacterfontstyle",
    "classattributeiconsize",
    "colorarrowseparationspace",
    "componentstyle",
    "conditionendstyle",
    "conditionstyle",
    "defaultfontstyle",
    "defaultmonospacedfontname",
    "dpi",
    "dragdotline",
    "fixcirclelabeloverlapping",
    "forcedefaultfontname",
    "format",
    "genericdisplay",
    "groupinheritance",
    "guillemet",
    "handwritten",
    "hyperlinkunderline",
    "iconpackagecolor",
    "labeldistance",
    "labelangle",
    "lifelinestrategy",
    "linetype",
    "maxasciimessagelength",
    "maxmessagesize",
    "minlen",
    "monochrome",
    "nodesep",
    "packagestyle",
    "packagetitlealignment",
    "padding",
    "pagebordercolor",
    "pageexternalcolor",
    "pagemargin",
    "participantpadding",
    "participantbackgroundcolor",
    "pathhovercolor",
    "ranksep",
    "responsemessagebelowarrow",
    "sameclasswidth",
    "sequencebackgroundcolor",
    "sequencereferencealignment",
    "sequencereferenceheaderalignment",
    "style",
    "stereotypeposition",
    "stereotypebackgroundcolor",
    "svgdimensionstyle",
    "svglinktarget",
    "swimlanewidth",
    "swimlanewrap",
    "swimlanewraptitlewidth",
    "swimlaneseparation",
    "tabsize",
    "topurl",
    "ulttrace",
    "usebetastyle",
    "useoctagonforactivity",
    "sequenceparticipant",
    "activityendstyle",
    "arrowmessagealignment",
];

/// Colours of the parts of an element PlantUML itself no longer styles one by one.
const PARAMETER_ENDINGS: [&str; 8] = [
    "backgroundcolor",
    "bordercolor",
    "color",
    "fontname",
    "fontcolor",
    "fontsize",
    "fontstyle",
    "borderthickness",
];

#[cfg(test)]
mod tests {
    use super::{
        super::sheet::{Query, Sheet},
        *,
    };
    use crate::scene::Color;

    fn lines(source: &str) -> Vec<(usize, &str)> {
        source.lines().enumerate().collect()
    }

    fn apply(source: &str) -> (Sheet, Lowered) {
        let lowered = lower(&read(&lines(source)), ColorScheme::Light);
        (Sheet::new(lowered.rules.clone()), lowered)
    }

    #[test]
    fn should_flatten_blocks_and_stereotypes() {
        // given
        let source = "skinparam class {
  BackgroundColor<<Hot One>> red
  Border {
    Color blue
  }
}";
        // when
        let entries = read(&lines(source));
        // then
        let keys: Vec<_> = entries
            .iter()
            .map(|entry| (entry.line, entry.key.as_str(), entry.stereotypes.len()))
            .collect();
        assert_eq!(
            keys,
            [(1, "classbackgroundcolor", 1), (3, "classbordercolor", 0)]
        );
        assert_eq!(entries[0].stereotypes, ["hotone"]);
    }

    #[test]
    fn should_reach_the_styles_the_names_stand_for() {
        for (source, query, expected) in [
            (
                "skinparam sequenceParticipantBorderColor red",
                &["participant"][..],
                0xff0000,
            ),
            ("skinparam ClassArrowColor #123", &["arrow"], 0x112233),
            ("skinparam nodeBorderColor<<x>> green", &["node"], 0x008000),
            (
                "skinparam sequence {\nLifeLineBorderColor blue\n}",
                &["lifeline"],
                0x0000ff,
            ),
        ] {
            // given
            let query = Query::new(query).with_stereotypes(&["x"]);
            // when
            let (sheet, lowered) = apply(source);
            // then
            assert_eq!(lowered.problems, [], "{source}");
            let color = sheet.overrides(&query).line_color;
            assert_eq!(color, Some(Color::from_rgb(expected)), "{source}");
        }
    }

    #[test]
    fn should_split_a_value_that_sets_several_properties() {
        // given
        let source = "skinparam componentBackgroundColor red;line:blue;line.dashed;text:green";
        // when
        let (sheet, _) = apply(source);
        // then
        let style = sheet.overrides(&Query::new(&["component"]));
        assert_eq!(style.background, Some(Color::from_rgb(0xff0000).into()));
        assert_eq!(style.line_color, Some(Color::from_rgb(0x0000ff)));
        assert_eq!(style.font_color, Some(Color::from_rgb(0x008000)));
        assert_eq!(style.line_style.as_deref(), Some(&[7., 7.][..]));
    }

    #[test]
    fn should_keep_plain_parameters_and_report_unknown_ones() {
        // given
        let source = "skinparam {\n  linetype ortho\n  wobble 3\n}";
        // when
        let (_, lowered) = apply(source);
        // then
        assert_eq!(
            lowered.parameters.get("linetype").map(String::as_str),
            Some("ortho")
        );
        assert_eq!(lowered.problems.len(), 1);
        assert!(lowered.problems[0].message.contains("wobble"));
        assert_eq!(lowered.problems[0].line, 2);
    }
}
