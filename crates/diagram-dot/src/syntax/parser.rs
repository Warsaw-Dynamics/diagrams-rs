//! A recursive descent parser for the DOT grammar.

use super::lexer::{Lexer, Located, Token};
use super::{
    Assignment, DefaultsFor, Endpoint, GraphKind, GraphSource, Multiplicity, NodeName, Statement,
    SubgraphSource, SyntaxError, Text,
};

pub(crate) struct Parser<'a> {
    lexer: Lexer<'a>,
    next: Located,
    deepest: usize,
    has_wide_text: bool,
}

type Parsed<T> = Result<T, SyntaxError>;

impl<'a> Parser<'a> {
    /// Refuses subgraphs nested deeper than `deepest`.
    pub(crate) fn new(source: &'a str, deepest: usize) -> Parsed<Self> {
        let mut lexer = Lexer::new(source);
        let next = lexer.next_token()?;
        Ok(Self {
            lexer,
            next,
            deepest,
            has_wide_text: source.chars().any(|ch| ch > '\u{ff}'),
        })
    }

    /// The next graph of the file; `None` at its end.
    pub(crate) fn next_graph(&mut self) -> Parsed<Option<GraphSource>> {
        while self.eat(&Token::Semicolon)? {}
        if self.next.token == Token::End {
            return Ok(None);
        }
        let multiplicity = if self.eat_keyword("strict")? {
            Multiplicity::Strict
        } else {
            Multiplicity::Multiple
        };
        let kind = if self.eat_keyword("digraph")? {
            GraphKind::Directed
        } else if self.eat_keyword("graph")? {
            GraphKind::Undirected
        } else {
            return Err(self.unexpected("\"graph\" or \"digraph\""));
        };
        let name = match self.next.token {
            Token::OpenBrace => None,
            _ => Some(self.id("a graph name or \"{\"")?),
        };
        Ok(Some(GraphSource {
            kind,
            multiplicity,
            name,
            statements: self.block(0)?,
            has_wide_text: self.has_wide_text,
        }))
    }

    fn block(&mut self, depth: usize) -> Parsed<Vec<Statement>> {
        if depth > self.deepest {
            let limit = self.deepest;
            return Err(self.error(format!("subgraphs are nested deeper than {limit} levels")));
        }
        self.expect(&Token::OpenBrace)?;
        let mut statements = Vec::new();
        loop {
            while self.eat(&Token::Semicolon)? || self.eat(&Token::Comma)? {}
            if self.eat(&Token::CloseBrace)? {
                return Ok(statements);
            }
            statements.push(self.statement(depth)?);
        }
    }

    fn statement(&mut self, depth: usize) -> Parsed<Statement> {
        let defaults = [
            ("graph", DefaultsFor::Graph),
            ("node", DefaultsFor::Node),
            ("edge", DefaultsFor::Edge),
        ];
        for (keyword, target) in defaults {
            if self.eat_keyword(keyword)? {
                return Ok(Statement::Defaults(target, self.assignments()?));
            }
        }
        let first = self.endpoint(depth)?;
        if matches!(self.next.token, Token::Arrow | Token::Line) {
            return self.edge(first, depth);
        }
        match first {
            Endpoint::Subgraph(subgraph) => Ok(Statement::Subgraph(subgraph)),
            Endpoint::Nodes(nodes) if self.next.token == Token::Equals => {
                self.graph_assignment(nodes)
            }
            Endpoint::Nodes(nodes) => Ok(Statement::Node(nodes, self.assignments()?)),
        }
    }

    fn graph_assignment(&mut self, names: Vec<NodeName>) -> Parsed<Statement> {
        let [NodeName { name, port: None }] = <[NodeName; 1]>::try_from(names)
            .map_err(|_| self.unexpected("a node, an edge or an attribute"))?
        else {
            return Err(self.unexpected("a node, an edge or an attribute"));
        };
        self.expect(&Token::Equals)?;
        let value = self.id("an attribute value")?;
        let assignment = Assignment { name, value };
        Ok(Statement::Defaults(DefaultsFor::Graph, vec![assignment]))
    }

    fn edge(&mut self, first: Endpoint, depth: usize) -> Parsed<Statement> {
        let mut ends = vec![first];
        while self.eat(&Token::Arrow)? || self.eat(&Token::Line)? {
            ends.push(self.endpoint(depth)?);
        }
        Ok(Statement::Edge(ends, self.assignments()?))
    }

    fn endpoint(&mut self, depth: usize) -> Parsed<Endpoint> {
        if self.eat_keyword("subgraph")? {
            let name = match self.next.token {
                Token::Word(_) | Token::Id(_) => Some(self.id("a subgraph name")?),
                _ => None,
            };
            let statements = match self.next.token {
                Token::OpenBrace => self.block(depth + 1)?,
                _ if name.is_some() => Vec::new(),
                _ => return Err(self.unexpected("a subgraph name or \"{\"")),
            };
            return Ok(Endpoint::Subgraph(SubgraphSource {
                name: name.map(|name| name.as_str().to_owned()),
                statements,
            }));
        }
        if self.next.token == Token::OpenBrace {
            return Ok(Endpoint::Subgraph(SubgraphSource {
                name: None,
                statements: self.block(depth + 1)?,
            }));
        }
        let mut nodes = vec![self.node_name()?];
        while self.eat(&Token::Comma)? {
            let is_name = match &self.next.token {
                Token::Word(word) => !is_keyword(word),
                token => matches!(token, Token::Id(_)),
            };
            if !is_name {
                break;
            }
            nodes.push(self.node_name()?);
        }
        Ok(Endpoint::Nodes(nodes))
    }

    fn node_name(&mut self) -> Parsed<NodeName> {
        let name = self.id("a node, an edge, an attribute or \"}\"")?;
        let mut ports = Vec::new();
        while ports.len() < 2 && self.eat(&Token::Colon)? {
            ports.push(self.id("a port name")?.as_str().to_owned());
        }
        Ok(NodeName {
            name: name.as_str().to_owned(),
            port: (!ports.is_empty()).then(|| ports.join(":")),
        })
    }

    /// Any number of attribute lists, joined.
    fn assignments(&mut self) -> Parsed<Vec<Assignment>> {
        let mut found = Vec::new();
        while self.eat(&Token::OpenBracket)? {
            while !self.eat(&Token::CloseBracket)? {
                found.push(self.assignment()?);
                while self.eat(&Token::Comma)? || self.eat(&Token::Semicolon)? {}
            }
        }
        Ok(found)
    }

    /// A name without a value counts as true.
    fn assignment(&mut self) -> Parsed<Assignment> {
        let name = self.id("an attribute name or \"]\"")?.as_str().to_owned();
        let value = if self.eat(&Token::Equals)? {
            self.id("an attribute value")?
        } else {
            Text::Plain("true".into())
        };
        Ok(Assignment { name, value })
    }

    fn id(&mut self, expected: &str) -> Parsed<Text> {
        let text = match &self.next.token {
            Token::Word(word) if is_keyword(word) => return Err(self.unexpected(expected)),
            Token::Word(word) => Text::Plain(word.clone()),
            Token::Id(text) => text.clone(),
            _ => return Err(self.unexpected(expected)),
        };
        self.step()?;
        Ok(text)
    }

    fn eat_keyword(&mut self, keyword: &str) -> Parsed<bool> {
        let is_next =
            matches!(&self.next.token, Token::Word(word) if word.eq_ignore_ascii_case(keyword));
        if is_next {
            self.step()?;
        }
        Ok(is_next)
    }

    fn eat(&mut self, token: &Token) -> Parsed<bool> {
        let is_next = self.next.token == *token;
        if is_next {
            self.step()?;
        }
        Ok(is_next)
    }

    fn expect(&mut self, token: &Token) -> Parsed<()> {
        if self.eat(token)? {
            return Ok(());
        }
        Err(self.unexpected(&token.to_string()))
    }

    fn step(&mut self) -> Parsed<()> {
        self.next = self.lexer.next_token()?;
        Ok(())
    }

    fn unexpected(&self, expected: &str) -> SyntaxError {
        self.error(format!("expected {expected}, found {}", self.next.token))
    }

    fn error(&self, message: String) -> SyntaxError {
        SyntaxError {
            line: self.next.line,
            message,
        }
    }
}

fn is_keyword(word: &str) -> bool {
    ["strict", "graph", "digraph", "node", "edge", "subgraph"]
        .iter()
        .any(|keyword| word.eq_ignore_ascii_case(keyword))
}
