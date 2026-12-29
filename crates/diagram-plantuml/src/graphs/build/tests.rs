use super::*;
use crate::{
    RenderOptions,
    graphs::{
        reader::{SourceLine, read},
        syntax::Head,
    },
};

fn build_text(text: &str) -> (Diagram, Vec<Problem>) {
    let lines: Vec<_> = text
        .lines()
        .enumerate()
        .map(|(index, text)| SourceLine {
            number: index + 1,
            text,
        })
        .collect();
    let options = RenderOptions::default();
    let mut budget = Budget::new(&options);
    let script = read(&lines, &mut budget).unwrap();
    assert_eq!(script.problems, []);
    build((&script, Labels::BesideLines), &mut budget).unwrap()
}

fn find<'d>(diagram: &'d Diagram, name: &str) -> &'d Entity {
    let found = diagram.entities.iter().find(|entity| entity.name == name);
    found.unwrap_or_else(|| {
        panic!(
            "no {name} in {:?}",
            diagram
                .entities
                .iter()
                .map(|entity| &entity.name)
                .collect::<Vec<_>>()
        )
    })
}

fn parent_name<'d>(diagram: &'d Diagram, name: &str) -> Option<&'d str> {
    find(diagram, name)
        .parent
        .map(|parent| diagram.entities[parent].name.as_str())
}

#[test]
fn should_nest_classes_by_their_qualified_names() {
    // given
    let text =
        "package net.app {\nclass Server\n}\nclass net.app.Client\nServer --> net.app.Client";
    // when
    let (diagram, problems) = build_text(text);
    // then
    assert_eq!(problems, []);
    assert_eq!(parent_name(&diagram, "net.app.Client"), Some("net.app"));
    assert_eq!(parent_name(&diagram, "net.app"), Some("net"));
    assert_eq!(
        find(&pack_groups(diagram.clone()), "net.app").title,
        "net.app"
    );
    let link = &diagram.links[0];
    assert_eq!(diagram.entities[link.tail.entity].name, "net.app.Server");
}

#[test]
fn should_guess_what_plain_names_are() {
    // given
    let cases = [
        ("A --> B", Kind::Class(Keyword::Class)),
        ("A --> (use)", Kind::Symbol(Keyword::Actor)),
        ("A --> [part]", Kind::Symbol(Keyword::Circle)),
        ("[*] --> A", Kind::State),
    ];
    for (text, expected) in cases {
        // when
        let (diagram, _) = build_text(text);
        // then
        assert_eq!(find(&diagram, "A").kind, expected, "{text}");
    }
}

#[test]
fn should_take_the_name_and_the_title_in_either_order() {
    // given
    let cases = [
        "class \"Long name\" as A",
        "class A as \"Long name\"",
        "component [Long name] as A",
        "usecase A as (Long name)",
        "state \"Long name\" as A",
        "rectangle A as \"Long name\" #red",
        "component A [\nLong name\n]",
    ];
    for text in cases {
        // when
        let (diagram, _) = build_text(text);
        // then
        assert_eq!(find(&diagram, "A").title, "Long name", "{text}");
    }
}

#[test]
fn should_read_left_and_up_arrows_backwards() {
    // given
    let text = "class A\nclass B\nclass C\nA -left-> B\nA -up-|> C";
    // when
    let (diagram, _) = build_text(text);
    // then
    let ends: Vec<_> = diagram
        .links
        .iter()
        .map(|link| (link.tail.entity, link.head.entity, link.length))
        .collect();
    assert_eq!(ends, [(1, 0, 1), (2, 0, 2)]);
    assert_eq!(diagram.links[1].tail_mark, Head::Extends);
}

#[test]
fn should_put_a_junction_into_an_association() {
    // given
    let text = "class A\nclass B\nA \"0..*\" -- \"1\" B\n(A, B) .. C";
    // when
    let (diagram, problems) = build_text(text);
    // then
    assert_eq!(problems, []);
    assert_eq!(diagram.links.len(), 3);
    let junction = diagram
        .entities
        .iter()
        .position(|entity| entity.kind == Kind::Junction)
        .unwrap();
    assert!(
        diagram
            .links
            .iter()
            .all(|link| [link.tail.entity, link.head.entity].contains(&junction))
    );
}

#[test]
fn should_tell_starts_from_ends_and_keep_regions_apart() {
    // given
    let text = "state A {\n[*] --> B\nB --> [*]\n--\n[*] --> C\n}\nA --> [*]";
    // when
    let (diagram, problems) = build_text(text);
    // then
    assert_eq!(problems, []);
    let kinds: Vec<_> = diagram
        .entities
        .iter()
        .map(|entity| (entity.kind, entity.region, entity.depth))
        .collect();
    assert_eq!(
        kinds,
        [
            (Kind::State, 0, 1),
            (Kind::Start, 0, 2),
            (Kind::State, 0, 2),
            (Kind::End, 0, 2),
            (Kind::Start, 1, 2),
            (Kind::State, 1, 2),
            (Kind::End, 0, 1),
        ]
    );
}

#[test]
fn should_attach_notes_to_elements_members_and_links() {
    // given
    let text = "class A {\n run()\n}\nclass B\nA --> B : go\nnote on link: fast\nnote left of A::run\n  one\n    two\nend note\n\
                note \"free\" as N\nN .. B";
    // when
    let (diagram, problems) = build_text(text);
    // then
    assert_eq!(problems, []);
    assert_eq!(
        diagram.links[0]
            .note
            .as_ref()
            .map(|note| note.lines.clone()),
        Some(vec!["fast".to_owned()])
    );
    let tied = &diagram.links[1];
    let tip = &diagram.entities[tied.tail.entity].tips[0];
    assert_eq!((tip.member.as_str(), tied.length), ("run", 1));
    assert_eq!(tip.lines, ["one", "  two"]);
    assert_eq!(find(&diagram, "N").kind, Kind::Note);
}

#[test]
fn should_attach_a_note_without_a_name_to_the_note_before_it() {
    // given
    let text = "class A\nnote right of A : one\nnote bottom : two";
    // when
    let (diagram, _) = build_text(text);
    // then
    assert_eq!(diagram.links[1].tail.entity, diagram.links[0].head.entity);
}

#[test]
fn should_move_a_mentioned_element_into_the_group_that_declares_it() {
    // given
    let text = "[A] --> [B]\npackage P {\ncomponent A\n}";
    // when
    let (diagram, _) = build_text(text);
    // then
    assert_eq!(parent_name(&diagram, "A"), Some("P"));
    assert_eq!(diagram.entities[diagram.links[0].tail.entity].name, "A");
}

#[test]
fn should_fill_a_state_where_it_was_mentioned_first() {
    // given
    let text = "[*] --> S\nS : text\nstate P {\nstate S {\nstate Q\n}\nstate P\n}";
    // when
    let (diagram, _) = build_text(text);
    // then
    let named = |name| {
        let same = diagram
            .entities
            .iter()
            .filter(|entity| entity.title == name);
        same.count()
    };
    assert_eq!((named("S"), named("P")), (1, 2));
    assert_eq!(parent_name(&diagram, "S"), None);
    assert_eq!(find(&diagram, "S").body, ["text"]);
}

#[test]
fn should_refuse_groups_nested_without_end() {
    // given
    let text = "package p {\n".repeat(1000);
    let lines: Vec<_> = text
        .lines()
        .map(|text| SourceLine { number: 1, text })
        .collect();
    let options = RenderOptions::default();
    let mut budget = Budget::new(&options);
    let script = read(&lines, &mut budget).unwrap();
    // when
    let result = build((&script, Labels::BesideLines), &mut budget);
    // then
    assert!(result.unwrap_err().to_string().contains("nesting depth"));
}
