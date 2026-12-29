use crate::format::{Graph, Input, Text};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fmt::Write;

/// The largest difference in points that counts as equal.
pub const TOLERANCE: f64 = 0.01;

/// The steps of the original, in their order. The last one is the finished layout.
pub const STAGES: [&str; 6] = ["init", "rank", "mincross", "position", "splines", "final"];

/// What helps to find a mistake but is compared only when our side has it.
const OPTIONAL: &str = "detail";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Difference {
    pub place: String,
    pub expected: String,
    pub actual: String,
}

/// How one stage of a file compares, over all its graphs and components.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct StageResult {
    pub stage: String,
    /// Our side has no result for this stage.
    pub is_absent: bool,
    pub numbers: usize,
    pub bit_equal: usize,
    pub max_difference: f64,
    pub differences: usize,
    pub first: Option<Difference>,
}

impl StageResult {
    pub fn agrees(&self) -> bool {
        self.differences == 0 && !self.is_absent
    }

    pub fn is_bit_equal(&self) -> bool {
        self.agrees() && self.bit_equal == self.numbers
    }
}

/// Compares our layouts of a file's graphs with the original's. A stage the original did not reach is left out.
pub fn compare(expected: &[Graph], actual: &[Value]) -> Result<Vec<StageResult>, String> {
    let mut stages = STAGES.map(|stage| (false, Walk::default(), stage));
    for (graph, ours) in expected.iter().zip(actual) {
        let theirs = serde_json::to_value(graph)
            .map_err(|error| format!("cannot encode the original's layout: {error}"))?;
        compare_graph(&graph.input, &theirs, ours, &mut stages);
    }
    Ok(stages
        .into_iter()
        .filter(|(is_reached, _, _)| *is_reached)
        .map(|(_, walk, stage)| StageResult {
            stage: stage.to_owned(),
            ..walk.result
        })
        .collect())
}

fn compare_graph(
    input: &Input,
    theirs: &Value,
    ours: &Value,
    stages: &mut [(bool, Walk, &str); 6],
) {
    let components = |graph: &Value| graph["components"].as_array().cloned().unwrap_or_default();
    let (their_components, our_components) = (components(theirs), components(ours));
    if their_components.len() != our_components.len() {
        stages[0].0 = true;
        stages[0].1.add(Difference {
            place: "number of components".into(),
            expected: their_components.len().to_string(),
            actual: our_components.len().to_string(),
        });
    }
    for (is_reached, walk, stage) in stages.iter_mut() {
        if *stage == "final" {
            *is_reached = true;
            walk.compare_stage(input, &theirs[*stage], &ours[*stage], "");
            continue;
        }
        for (index, component) in their_components.iter().enumerate() {
            if component[*stage].is_null() {
                continue;
            }
            *is_reached = true;
            let ours = our_components
                .get(index)
                .map_or(&Value::Null, |component| &component[*stage]);
            let prefix = match their_components.len() {
                1 => String::new(),
                _ => format!("component {index}: "),
            };
            walk.compare_stage(input, &component[*stage], ours, &prefix);
        }
    }
}

#[derive(Clone, Copy)]
enum Step<'a> {
    Key(&'a str),
    Index(usize),
}

#[derive(Default)]
struct Walk {
    result: StageResult,
}

struct Place<'a> {
    input: &'a Input,
    prefix: &'a str,
    steps: Vec<Step<'a>>,
    /// The objects around the current value, outermost first.
    parents: Vec<&'a Map<String, Value>>,
}

impl Walk {
    fn compare_stage(&mut self, input: &Input, theirs: &Value, ours: &Value, prefix: &str) {
        if ours.is_null() {
            self.result.is_absent = true;
            return;
        }
        let mut place = Place {
            input,
            prefix,
            steps: Vec::new(),
            parents: Vec::new(),
        };
        self.compare_values(theirs, ours, &mut place);
    }

    fn compare_values<'a>(&mut self, theirs: &'a Value, ours: &'a Value, place: &mut Place<'a>) {
        match (theirs, ours) {
            (Value::Object(theirs), Value::Object(ours)) => {
                self.compare_objects(theirs, ours, place);
            }
            (Value::Array(theirs), Value::Array(ours)) => self.compare_arrays(theirs, ours, place),
            (Value::Number(theirs_number), Value::Number(ours_number)) => {
                let pair = (theirs_number.as_f64(), ours_number.as_f64());
                let (Some(expected), Some(actual)) = pair else {
                    return self.differ(theirs, ours, place);
                };
                if self.count_number(expected, actual) > TOLERANCE {
                    self.differ(theirs, ours, place);
                }
            }
            _ if theirs == ours => {}
            _ => self.differ(theirs, ours, place),
        }
    }

    fn compare_objects<'a>(
        &mut self,
        theirs: &'a Map<String, Value>,
        ours: &'a Map<String, Value>,
        place: &mut Place<'a>,
    ) {
        place.parents.push(theirs);
        let only_ours = ours.keys().filter(|key| !theirs.contains_key(*key));
        for key in theirs.keys().chain(only_ours) {
            let (expected, actual) = (theirs.get(key), ours.get(key));
            if key == OPTIONAL && (expected.is_none() || actual.is_none()) {
                continue;
            }
            place.steps.push(Step::Key(key));
            self.compare_values(
                expected.unwrap_or(&Value::Null),
                actual.unwrap_or(&Value::Null),
                place,
            );
            place.steps.pop();
        }
        place.parents.pop();
    }

    fn compare_arrays<'a>(
        &mut self,
        theirs: &'a [Value],
        ours: &'a [Value],
        place: &mut Place<'a>,
    ) {
        if theirs.len() != ours.len() {
            self.add_at(
                place,
                format!("{} entries", theirs.len()),
                format!("{} entries", ours.len()),
            );
        }
        for (index, (expected, actual)) in theirs.iter().zip(ours).enumerate() {
            place.steps.push(Step::Index(index));
            self.compare_values(expected, actual, place);
            place.steps.pop();
        }
    }

    fn count_number(&mut self, expected: f64, actual: f64) -> f64 {
        let difference = (expected - actual).abs();
        self.result.numbers += 1;
        self.result.bit_equal += usize::from(expected.to_bits() == actual.to_bits());
        self.result.max_difference = self.result.max_difference.max(difference);
        difference
    }

    fn differ(&mut self, theirs: &Value, ours: &Value, place: &Place) {
        self.add_at(place, describe_value(theirs), describe_value(ours));
    }

    fn add_at(&mut self, place: &Place, expected: String, actual: String) {
        if self.result.first.is_some() {
            self.result.differences += 1;
            return;
        }
        self.add(Difference {
            place: place.describe(),
            expected,
            actual,
        });
    }

    fn add(&mut self, difference: Difference) {
        self.result.differences += 1;
        self.result.first.get_or_insert(difference);
    }
}

impl Place<'_> {
    /// `ranks[2].items[3].pos[0] (node "a")`
    fn describe(&self) -> String {
        let mut text = self.prefix.to_owned();
        for (index, step) in self.steps.iter().enumerate() {
            let _ = match step {
                Step::Key(key) if index == 0 => write!(text, "{key}"),
                Step::Key(key) => write!(text, ".{key}"),
                Step::Index(index) => write!(text, "[{index}]"),
            };
        }
        let owner = self.parents.iter().rev().find_map(|it| self.name_owner(it));
        owner.map_or(text.clone(), |owner| format!("{text} ({owner})"))
    }

    fn name_owner(&self, object: &Map<String, Value>) -> Option<String> {
        if let Some(node) = object.get("node") {
            return Some(format!("node {}", self.name_node(node)));
        }
        if let Some(edge) = object.get("edge").or_else(|| object.get("flat_label")) {
            return Some(format!("edge {}", self.name_edge(edge)));
        }
        object
            .contains_key("parent")
            .then(|| format!("cluster {}", object["name"]))
    }

    fn name_node(&self, node: &Value) -> String {
        node.as_u64()
            .and_then(|index| self.input.nodes.get(index as usize))
            .map_or_else(|| node.to_string(), |node| describe_text(&node.name))
    }

    fn name_edge(&self, edge: &Value) -> String {
        let found = edge
            .as_u64()
            .and_then(|index| self.input.edges.get(index as usize));
        found.map_or_else(
            || edge.to_string(),
            |edge| {
                let end = |node: usize| self.name_node(&Value::from(node));
                format!("{} -> {}", end(edge.tail), end(edge.head))
            },
        )
    }
}

fn describe_text(text: &Text) -> String {
    match text {
        Text::Plain(text) => format!("{:?}", shorten(text)),
        Text::Hex { hex } => format!("hex {}", shorten(hex)),
    }
}

fn describe_value(value: &Value) -> String {
    match value {
        Value::Null => "nothing".into(),
        _ => shorten(&value.to_string()),
    }
}

fn shorten(text: &str) -> String {
    const LIMIT: usize = 80;
    match text.char_indices().nth(LIMIT) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::Dump;

    const DUMP: &str = include_str!("../tests/small.json");

    fn load() -> Vec<Graph> {
        serde_json::from_str::<Dump>(DUMP).unwrap().graphs
    }

    fn change(graph: &Graph, pointer: &str, value: Value) -> Value {
        let mut changed = serde_json::to_value(graph).unwrap();
        *changed.pointer_mut(pointer).expect(pointer) = value;
        changed
    }

    fn find<'a>(stages: &'a [StageResult], stage: &str) -> &'a StageResult {
        stages.iter().find(|result| result.stage == stage).unwrap()
    }

    #[test]
    fn should_find_the_original_equal_to_itself() {
        // given
        let graphs = load();
        let same: Vec<Value> = graphs
            .iter()
            .map(|graph| serde_json::to_value(graph).unwrap())
            .collect();

        // when
        let stages = compare(&graphs, &same).unwrap();

        // then
        assert_eq!(stages.len(), STAGES.len());
        assert!(stages.iter().all(StageResult::is_bit_equal), "{stages:?}");
        assert!(stages.iter().all(|stage| stage.numbers > 0));
    }

    #[test]
    fn should_name_the_place_of_a_changed_coordinate() {
        // given
        let graphs = load();
        let ours = change(
            &graphs[0],
            "/components/0/position/ranks/2/items/0/pos/0",
            Value::from(1e6),
        );

        // when
        let stages = compare(&graphs, &[ours]).unwrap();

        // then
        let first = find(&stages, "position").first.clone().unwrap();
        assert_eq!(first.place, "ranks[2].items[0].pos[0] (node \"b\")");
        assert_eq!(first.actual, "1000000.0");
        assert!(find(&stages, "mincross").is_bit_equal());
        assert!(find(&stages, "splines").is_bit_equal());
    }

    #[test]
    fn should_accept_a_difference_within_the_tolerance_but_not_call_it_equal() {
        // given
        let graphs = load();
        let x = graphs[0].placement.nodes[0].pos[0].0;
        let ours = change(&graphs[0], "/final/nodes/0/pos/0", Value::from(x + 0.009));

        // when
        let stages = compare(&graphs, &[ours]).unwrap();

        // then
        let last = find(&stages, "final");
        assert!(last.agrees() && !last.is_bit_equal(), "{last:?}");
    }

    #[test]
    fn should_report_a_missing_node_and_a_missing_stage() {
        // given
        let graphs = load();
        let mut ours = change(&graphs[0], "/components/0/splines", Value::Null);
        ours["components"][0]["rank"]["nodes"]
            .as_array_mut()
            .unwrap()
            .pop();

        // when
        let stages = compare(&graphs, &[ours]).unwrap();

        // then
        let rank = find(&stages, "rank").first.clone().unwrap();
        assert_eq!(
            (rank.place.as_str(), rank.actual.as_str()),
            ("nodes", "2 entries")
        );
        assert!(find(&stages, "splines").is_absent);
    }

    #[test]
    fn should_compare_details_only_when_both_sides_have_them() {
        // given
        let graphs = load();
        let pointer = "/components/0/init/nodes/0/detail";
        let without = {
            let mut ours = serde_json::to_value(&graphs[0]).unwrap();
            let node = ours.pointer_mut("/components/0/init/nodes/0").unwrap();
            node.as_object_mut().unwrap().remove(OPTIONAL);
            ours
        };
        let wrong = change(&graphs[0], pointer, serde_json::json!({}));

        // when
        let [left_out, changed] = [without, wrong].map(|ours| compare(&graphs, &[ours]).unwrap());

        // then
        assert!(find(&left_out, "init").is_bit_equal());
        assert!(!find(&changed, "init").agrees());
    }
}
