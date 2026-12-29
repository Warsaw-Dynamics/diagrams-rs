use super::*;

fn parse(source: &str) -> Result<GraphSource, SyntaxError> {
    let graph = Parser::new(source, 8)?.next_graph()?;
    Ok(graph.expect("the source holds a graph"))
}

fn node(name: &str, port: Option<&str>) -> NodeName {
    NodeName {
        name: name.into(),
        port: port.map(Into::into),
    }
}

fn plain(name: &str, value: &str) -> Assignment {
    Assignment {
        name: name.into(),
        value: Text::Plain(value.into()),
    }
}

#[test]
fn should_read_every_kind_of_statement() {
    // given
    let source = "STRICT DiGraph \"my graph\" { Node [shape=box][color=red; style=bold], rankdir=LR
        a:p:ne -> {b c} -> subgraph s { d } [weight=2]; a [label=<x<b>y</b>>] }";
    // when
    let graph = parse(source).unwrap();
    // then
    assert_eq!(graph.kind, GraphKind::Directed);
    assert_eq!(graph.multiplicity, Multiplicity::Strict);
    assert_eq!(graph.name, Some(Text::Plain("my graph".into())));
    let [defaults, rankdir, edge, labelled] = graph.statements.as_slice() else {
        panic!("{:?}", graph.statements);
    };
    let node_defaults = vec![
        plain("shape", "box"),
        plain("color", "red"),
        plain("style", "bold"),
    ];
    assert_eq!(
        *defaults,
        Statement::Defaults(DefaultsFor::Node, node_defaults)
    );
    let direction = vec![plain("rankdir", "LR")];
    assert_eq!(*rankdir, Statement::Defaults(DefaultsFor::Graph, direction));
    let Statement::Edge(ends, attributes) = edge else {
        panic!("{edge:?}");
    };
    assert_eq!(ends[0], Endpoint::Nodes(vec![node("a", Some("p:ne"))]));
    assert!(
        matches!(&ends[1], Endpoint::Subgraph(s) if s.name.is_none() && s.statements.len() == 2)
    );
    assert!(matches!(&ends[2], Endpoint::Subgraph(s) if s.name.as_deref() == Some("s")));
    assert_eq!(*attributes, vec![plain("weight", "2")]);
    let html = Text::Html("x<b>y</b>".into());
    assert!(matches!(labelled, Statement::Node(_, list) if list[0].value == html));
}

#[test]
fn should_join_and_unescape_quoted_strings() {
    // given
    let source = "graph { \"a\\\"b\" + /* c */ \"c\\\nd\\n\\\\\" }";
    // when
    let graph = parse(source).unwrap();
    // then
    let expected = node("a\"bcd\\n\\\\", None);
    assert_eq!(graph.statements, [Statement::Node(vec![expected], vec![])]);
}

#[test]
fn should_read_numerals_words_and_comments() {
    // given
    let source =
        "\u{feff}# 1 \"file.c\"\ngraph { // one\n -.5 -- 12.; żółw--_x1\n# two\n 3 /* \n */ }";
    // when
    let graph = parse(source).unwrap();
    // then
    let pair = |a, b| {
        Statement::Edge(
            [a, b]
                .map(|name| Endpoint::Nodes(vec![node(name, None)]))
                .to_vec(),
            vec![],
        )
    };
    let last = Statement::Node(vec![node("3", None)], vec![]);
    assert_eq!(
        graph.statements,
        [pair("-.5", "12."), pair("żółw", "_x1"), last]
    );
}

#[test]
fn should_read_lists_of_nodes() {
    // given
    let source = "graph { a, b -- c, d; e, f [color=red] }";
    // when
    let graph = parse(source).unwrap();
    // then
    let nodes = |names: [&str; 2]| names.map(|name| node(name, None)).to_vec();
    let ends = [["a", "b"], ["c", "d"]].map(|names| Endpoint::Nodes(nodes(names)));
    let last = Statement::Node(nodes(["e", "f"]), vec![plain("color", "red")]);
    assert_eq!(
        graph.statements,
        [Statement::Edge(ends.to_vec(), vec![]), last]
    );
}

#[test]
fn should_read_the_graphs_of_a_file_one_by_one() {
    // given
    let mut parser = Parser::new("graph a {} digraph {}", 8).unwrap();
    // when
    let names: Vec<_> = std::iter::from_fn(|| parser.next_graph().unwrap())
        .map(|graph| graph.name)
        .collect();
    // then
    assert_eq!(names, [Some(Text::Plain("a".into())), None]);
}

#[test]
fn should_name_the_line_and_the_offending_text() {
    for (source, line, text) in [
        ("digraph {\n a -> ;\n}", 2, "found \";\""),
        ("digraph {\n a", 2, "the end of the file"),
        ("digraph {\n\n \"abc\n\n}", 3, "never closed"),
        ("digraph { a [color=#ff0000]\n }", 2, "attribute value"),
        (
            "digraph { a [label=<<b>x] }",
            1,
            "HTML string is never closed",
        ),
        ("digraph { edge -> b }", 1, "\"->\""),
        ("hello", 1, "\"hello\""),
        ("graph {{{{{{{{{{{}}}}}}}}}}}", 1, "deeper than 8"),
    ] {
        // when
        let error = parse(source).unwrap_err();
        // then
        assert_eq!(error.line, line, "{source}: {error}");
        assert!(error.message.contains(text), "{source}: {error}");
    }
}
