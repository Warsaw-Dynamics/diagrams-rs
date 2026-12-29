use diagram_plantuml::{RenderOptions, RenderedDiagram, render};
use std::collections::BTreeMap;

fn draw(body: &str) -> RenderedDiagram {
    let options = RenderOptions::default();
    let source = format!("@startnwdiag\n{body}\n@endnwdiag\n");
    render(&source, &options).unwrap_or_else(|error| panic!("{source}: {error}"))
}

#[derive(Debug)]
struct Part {
    kind: String,
    name: String,
    link: (String, String),
    texts: Vec<String>,
    /// Of its first box: left, top, width and height.
    bounds: Option<[f64; 4]>,
    fill: String,
}

fn list_parts(drawing: &RenderedDiagram) -> Vec<Part> {
    let xml = roxmltree::Document::parse(&drawing.svg).unwrap();
    let parts = xml
        .descendants()
        .filter(|node| node.has_attribute("data-kind"));
    let read = |part: roxmltree::Node<'_, '_>| {
        let get = |name: &str| part.attribute(name).unwrap_or_default().to_owned();
        let outline = part.descendants().find(|node| node.has_tag_name("rect"));
        let texts = part.descendants().filter(|node| node.has_tag_name("text"));
        Part {
            kind: get("data-kind"),
            name: get("data-name"),
            link: (get("data-owner"), get("data-target")),
            texts: texts
                .filter_map(|text| text.text().map(str::to_owned))
                .collect(),
            bounds: outline.map(|outline| {
                ["x", "y", "width", "height"]
                    .map(|name| outline.attribute(name).unwrap().parse().unwrap())
            }),
            fill: outline
                .and_then(|outline| outline.attribute("fill"))
                .unwrap_or_default()
                .to_owned(),
        }
    };
    parts.map(read).collect()
}

fn boxes_of(parts: &[Part], kind: &str) -> BTreeMap<String, [f64; 4]> {
    let parts = parts.iter().filter(|part| part.kind == kind);
    parts
        .filter_map(|part| Some((part.name.clone(), part.bounds?)))
        .collect()
}

fn left_out(drawing: &RenderedDiagram) -> Vec<&str> {
    let notes = drawing.diagnostics.iter().map(String::as_str);
    notes.filter(|note| note.contains(" line ")).collect()
}

const TWO_NETWORKS: &str = "nwdiag {
  network dmz {
    address = \"210.x.x.x/24\"
    web01 [address = \"210.x.x.1\"];
    web02 [address = \"210.x.x.2\"];
  }
  network internal {
    web01 [address = \"172.x.x.1\"];
    web02;
    db01;
  }
}";

#[test]
fn should_put_every_server_once_below_its_first_network() {
    // when
    let drawing = draw(TWO_NETWORKS);
    // then
    assert_eq!(drawing.family, "nwdiag");
    assert_eq!(left_out(&drawing), Vec::<&str>::new());
    let parts = list_parts(&drawing);
    let (networks, servers) = (
        boxes_of(&parts, "nwdiag-network"),
        boxes_of(&parts, "nwdiag-server"),
    );
    assert_eq!(
        servers.keys().collect::<Vec<_>>(),
        ["db01", "web01", "web02"]
    );
    assert_eq!(servers["web01"][1], servers["web02"][1]);
    assert!(networks["dmz"][1] < servers["web01"][1]);
    assert!(servers["web01"][1] < networks["internal"][1]);
    assert!(networks["internal"][1] < servers["db01"][1]);
    let links = parts.iter().filter(|part| part.kind == "nwdiag-link");
    let texts: Vec<_> = links.flat_map(|part| part.texts.clone()).collect();
    assert_eq!(texts, ["210.x.x.1", "172.x.x.1", "210.x.x.2"]);
}

#[test]
fn should_stretch_a_wide_network_over_all_servers() {
    // given
    let body =
        "network a {\n a1\n a2\n a3\n}\nnetwork b {\n width = full\n a2\n}\nnetwork c {\n a2\n}";
    // when
    let networks = boxes_of(&list_parts(&draw(body)), "nwdiag-network");
    // then
    assert_eq!(networks["a"][2], networks["b"][2]);
    assert!(networks["c"][2] < networks["b"][2]);
}

#[test]
fn should_draw_groups_around_their_servers() {
    // given
    let body = format!(
        "{}\n group {{\n color = \"#FFAAAA\"\n description = \"Web\"\n web01;\n db01;\n }}\n}}",
        TWO_NETWORKS.trim_end_matches('}')
    );
    // when
    let parts = list_parts(&draw(&body));
    // then
    let group = parts
        .iter()
        .find(|part| part.kind == "nwdiag-group")
        .unwrap();
    assert_eq!(
        (group.fill.as_str(), group.texts.as_slice()),
        ("#ffaaaa", &["Web".to_owned()][..])
    );
    let [left, top, width, height] = group.bounds.unwrap();
    let servers = boxes_of(&parts, "nwdiag-server");
    for name in ["web01", "db01"] {
        let [x, y, w, h] = servers[name];
        assert!(
            left < x && x + w < left + width && top < y && y + h < top + height,
            "{name}"
        );
    }
    let [x, _, w, _] = servers["web02"];
    assert!(x + w < left, "{servers:?}");
}

#[test]
fn should_link_peers_without_a_network() {
    // given
    let body =
        "nwdiag {\n inet [shape = cloud];\n inet -- router;\n network lan {\n router;\n pc;\n }\n}";
    // when
    let drawing = draw(body);
    // then
    assert_eq!(left_out(&drawing), Vec::<&str>::new());
    let parts = list_parts(&drawing);
    let networks = boxes_of(&parts, "nwdiag-network");
    assert_eq!(networks.keys().collect::<Vec<_>>(), ["lan"]);
    let owners: Vec<_> = parts
        .iter()
        .filter(|part| part.kind == "nwdiag-link")
        .map(|part| part.link.0.trim_start_matches("nwdiag-server-"))
        .collect();
    assert_eq!(owners, ["inet", "router", "router", "pc"]);
}

#[test]
fn should_keep_two_peers_of_one_server_apart() {
    // given
    let body = "network n {\n a\n}\na -- b\na -- c";
    // when
    let servers = boxes_of(&list_parts(&draw(body)), "nwdiag-server");
    // then
    assert_eq!(servers["b"][1], servers["c"][1]);
    assert_ne!(servers["b"][0], servers["c"][0]);
}

#[test]
fn should_leave_out_what_it_cannot_read() {
    // given
    let body = "network a {\n one;\n two;\n this is prose\n network b {\n}";
    // when
    let drawing = draw(body);
    // then
    let [prose, nested] = left_out(&drawing)[..] else {
        panic!("{:?}", drawing.diagnostics);
    };
    assert!(
        prose.contains("line 5") && nested.contains("line 6"),
        "{prose} {nested}"
    );
}
