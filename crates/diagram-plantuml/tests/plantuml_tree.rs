use diagram_plantuml::{RenderOptions, RenderedDiagram, render};

fn draw(source: &str) -> RenderedDiagram {
    let options = RenderOptions::default();
    render(source, &options).unwrap_or_else(|error| panic!("{source}: {error}"))
}

#[derive(Debug)]
struct Node {
    id: String,
    name: String,
    parent: Option<String>,
    /// Of its box: left, top, width and height.
    bounds: Option<[f64; 4]>,
    fill: Option<String>,
    text: String,
}

/// The nodes of a picture in the order they are drawn.
fn list_nodes(svg: &str) -> Vec<Node> {
    let xml = roxmltree::Document::parse(svg).unwrap();
    let kinds = ["mindmap-node", "wbs-node"].map(Some);
    let nodes = xml.descendants();
    let nodes = nodes.filter(|node| kinds.contains(&node.attribute("data-kind")));
    let read = |node: roxmltree::Node<'_, '_>| {
        let get = |name: &str| node.attribute(name).unwrap_or_default().to_owned();
        let outline = node.descendants().find(|part| part.has_tag_name("rect"));
        let bounds = outline.map(|outline| {
            ["x", "y", "width", "height"]
                .map(|name| outline.attribute(name).unwrap().parse().unwrap())
        });
        let texts = node.descendants().filter(|part| part.has_tag_name("text"));
        Node {
            id: get("id"),
            name: get("data-name"),
            parent: node.attribute("data-owner").map(str::to_owned),
            bounds,
            fill: outline.and_then(|outline| outline.attribute("fill").map(str::to_owned)),
            text: texts
                .filter_map(|text| text.text())
                .collect::<Vec<_>>()
                .join("|"),
        }
    };
    nodes.map(read).collect()
}

fn find<'n>(nodes: &'n [Node], name: &str) -> &'n Node {
    let named = nodes.iter().find(|node| node.name == name);
    named.unwrap_or_else(|| panic!("no {name} in {nodes:?}"))
}

fn parent_of<'n>(nodes: &'n [Node], name: &str) -> &'n str {
    let parent = find(nodes, name).parent.as_deref();
    let above = nodes.iter().find(|node| Some(node.id.as_str()) == parent);
    above.map_or("", |node| node.name.as_str())
}

fn left_of(nodes: &[Node], name: &str) -> f64 {
    find(nodes, name).bounds.expect(name)[0]
}

fn top_of(nodes: &[Node], name: &str) -> f64 {
    find(nodes, name).bounds.expect(name)[1]
}

#[test]
fn should_grow_both_sides_of_a_mind_map_and_put_new_roots_below() {
    // given
    let source =
        "@startmindmap\n+ Root\n-- L\n++ R\n--- LL\n+++ RR\n+ Second\n++ Child\n@endmindmap";
    // when
    let nodes = list_nodes(&draw(source).svg);
    // then
    assert_eq!(nodes.len(), 7);
    assert_eq!(parent_of(&nodes, "LL"), "L");
    assert_eq!(parent_of(&nodes, "RR"), "R");
    assert_eq!(parent_of(&nodes, "Child"), "Second");
    let across = ["LL", "L", "Root", "R", "RR"].map(|name| left_of(&nodes, name));
    assert!(across.is_sorted(), "{across:?}");
    assert!(top_of(&nodes, "Second") > top_of(&nodes, "Root"));
}

#[test]
fn should_understand_every_way_to_mark_a_level() {
    for body in [
        "* A\n** B\n*** C",
        "# A\n## B\n### C",
        "0 A\n** B\n*** C",
        "* A\n\t* B\n\t\t* C",
        "* A\n    ** B\n*** C",
        "*** A\n*** B\n***** C",
    ] {
        // when
        let nodes = list_nodes(&draw(&format!("@startmindmap\n{body}\n@endmindmap")).svg);
        // then
        assert_eq!(parent_of(&nodes, "B"), "A", "{body}");
        assert_eq!(parent_of(&nodes, "C"), "B", "{body}");
    }
}

#[test]
fn should_grow_a_mind_map_down_or_to_the_side_it_is_told() {
    // given
    let down = "@startmindmap\ntop to bottom direction\n* A\n** B\n@endmindmap";
    let left = "@startmindmap\n* A\n** B\nleft side\n** C\n@endmindmap";
    // when
    let (down, left) = (list_nodes(&draw(down).svg), list_nodes(&draw(left).svg));
    // then
    assert!(top_of(&down, "B") > top_of(&down, "A") + 20.);
    assert!(left_of(&left, "C") < left_of(&left, "A"));
    assert!(left_of(&left, "B") > left_of(&left, "A"));
}

#[test]
fn should_draw_colours_texts_of_several_lines_and_nodes_without_a_box() {
    // given
    let source =
        "@startmindmap\n* A\n**[#ff0000] Red\n**:one\ntwo; still\nthree;\n**_ Bare\n@endmindmap";
    // when
    let nodes = list_nodes(&draw(source).svg);
    // then
    assert_eq!(find(&nodes, "Red").fill.as_deref(), Some("#ff0000"));
    assert_eq!(
        find(&nodes, "one two; still three").text,
        "one|two; still|three"
    );
    assert_eq!(find(&nodes, "Bare").bounds, None);
}

#[test]
fn should_apply_styles_by_level_and_stereotype_also_below() {
    // given
    let source = "@startmindmap
<style>
mindmapDiagram {
  :depth(1) { BackGroundColor #00ff00 }
  .warm * { BackGroundColor #ff8800 }
  node { MaximumWidth 60 }
}
</style>
* Root
** One
** Two <<warm>>
*** Below
** Several words that do not fit
@endmindmap";
    // when
    let nodes = list_nodes(&draw(source).svg);
    // then
    assert_eq!(find(&nodes, "One").fill.as_deref(), Some("#00ff00"));
    assert_eq!(find(&nodes, "Two").fill.as_deref(), Some("#ff8800"));
    assert_eq!(find(&nodes, "Below").fill.as_deref(), Some("#ff8800"));
    let wrapped = find(&nodes, "Several words that do not fit");
    assert!(wrapped.text.contains('|') && wrapped.bounds.unwrap()[2] <= 80.);
}

#[test]
fn should_lay_out_a_work_breakdown_with_sides_codes_and_arrows() {
    // given
    let source = "@startwbs
* Project
**(d) Design
---< Left
+++> Right
**_
*** Loose
** \"Roll out\" as r
d -> r #00ff00
d ..> gone
@endwbs";
    // when
    let result = draw(source);
    let nodes = list_nodes(&result.svg);
    // then
    assert!(left_of(&nodes, "Left") < left_of(&nodes, "Design"));
    assert!(left_of(&nodes, "Right") > left_of(&nodes, "Design"));
    assert!(left_of(&nodes, "Roll out") > left_of(&nodes, "Loose"));
    assert!((top_of(&nodes, "Loose") - top_of(&nodes, "Design")).abs() < 0.01);
    let xml = roxmltree::Document::parse(&result.svg).unwrap();
    let links = xml.descendants();
    let links = links.filter(|node| node.attribute("data-kind") == Some("wbs-link"));
    assert_eq!(links.count(), 1);
    assert!(result.svg.contains("#00ff00"));
    let told = format!("{:?}", result.diagnostics);
    assert!(told.contains("line 10") && told.contains("gone"), "{told}");
}

#[test]
fn should_move_up_what_skips_a_level_and_leave_out_what_it_cannot_read() {
    // given
    let source = "@startwbs\n* A\n**** Deep\nnonsense\n** B\n* Second root\n@endwbs";
    // when
    let result = draw(source);
    // then
    let nodes = list_nodes(&result.svg);
    assert_eq!(parent_of(&nodes, "Deep"), "A");
    assert_eq!(nodes.len(), 3);
    let told = format!("{:?}", result.diagnostics);
    for part in ["skips a level", "nonsense", "root already"] {
        assert!(told.contains(part), "{told}");
    }
}
