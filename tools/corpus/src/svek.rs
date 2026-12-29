//! Compares the graphs we would send to dot with those the original PlantUML sent.
use crate::{
    cli::SvekOptions,
    dotfile,
    engine::{self, Study},
    pool, worker,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt::Write, fs, path::Path, thread};

#[derive(Clone, Debug, Deserialize)]
pub struct Captured {
    /// The source and the number of the graph: `a/b.puml/0.dot`.
    path: String,
    pub family: String,
    from: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
enum Verdict {
    /// Equal but for the sizes; the largest difference is in the unit it is written in.
    SameOrder {
        largest: f64,
        first: Option<Difference>,
    },
    Different {
        first: Difference,
    },
    Missing {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Difference {
    line: usize,
    ours: String,
    theirs: String,
}

#[derive(Clone, Debug, Serialize)]
struct Compared {
    path: String,
    family: String,
    #[serde(flatten)]
    verdict: Verdict,
}

pub fn run(options: &SvekOptions) -> Result<(), String> {
    let sources = load(options)?;
    let compared = pool::map(&sources, options.jobs, |(from, graphs)| {
        compare(options, from, graphs)
    });
    let compared: Vec<_> = compared.into_iter().flatten().collect();
    print!("{}", describe(&compared));
    let Some(path) = &options.json else {
        return Ok(());
    };
    let text = serde_json::to_string_pretty(&compared)
        .map_err(|error| format!("cannot encode the comparison: {error}"))?;
    worker::write_file(path, text.as_bytes())
}

/// The captured graphs by the source they come from.
pub fn load(options: &SvekOptions) -> Result<Vec<(String, Vec<Captured>)>, String> {
    let manifest = options.refs.join("svek-corpus/manifest.json");
    let text = fs::read_to_string(&manifest)
        .map_err(|error| format!("cannot read {}: {error}", manifest.display()))?;
    let all: Vec<Captured> = serde_json::from_str(&text)
        .map_err(|error| format!("cannot parse {}: {error}", manifest.display()))?;
    let is_chosen = |graph: &Captured| {
        let family = options
            .family
            .as_deref()
            .map(|family| format!("svek-{family}"));
        family.is_none_or(|family| graph.family == family)
            && options
                .path
                .as_deref()
                .is_none_or(|text| graph.path.contains(text))
    };
    let mut sources: BTreeMap<String, Vec<Captured>> = BTreeMap::new();
    for graph in all.into_iter().filter(is_chosen) {
        sources.entry(graph.from.clone()).or_default().push(graph);
    }
    Ok(sources.into_iter().collect())
}

fn compare(options: &SvekOptions, from: &str, graphs: &[Captured]) -> Vec<Compared> {
    let root = options.refs.join("corpus/files");
    let ours = with_stack(|| {
        engine::list_layout_graphs(&Study {
            source: &root.join(from),
            root: &root,
            stdlib: options.stdlib.as_deref(),
        })
    });
    let ours = ours.unwrap_or_else(|error| (Vec::new(), vec![error]));
    if let Some(folder) = &options.out {
        save_graphs(&folder.join(from), &ours.0);
    }
    let judge = |graph: &Captured| {
        let theirs = options.refs.join("svek-corpus/files").join(&graph.path);
        judge(&ours, (number_of(&graph.path), &theirs))
            .unwrap_or_else(|reason| Verdict::Missing { reason })
    };
    let compared = graphs.iter().map(|graph| Compared {
        path: graph.path.clone(),
        family: graph.family.clone(),
        verdict: judge(graph),
    });
    compared.collect()
}

/// Runs on a thread of its own, since a deep diagram needs more stack than a worker has.
pub fn with_stack<R: Send>(work: impl FnOnce() -> R + Send) -> Result<R, String> {
    const STACK: usize = 64 << 20;
    let done = thread::scope(|scope| {
        let thread = thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, work);
        thread.map(|thread| thread.join())
    });
    match done {
        Ok(Ok(result)) => Ok(result),
        Ok(Err(_)) => Err("the engine panicked".to_owned()),
        Err(error) => Err(format!("no thread: {error}")),
    }
}

/// Files that cannot be written only cost a look at them.
fn save_graphs(folder: &Path, graphs: &[String]) {
    for (number, graph) in graphs.iter().enumerate() {
        if let Err(error) =
            worker::write_file(&folder.join(format!("{number}.dot")), graph.as_bytes())
        {
            eprintln!("diagram-corpus: {error}");
        }
    }
}

fn number_of(path: &str) -> usize {
    let name = Path::new(path).file_stem().and_then(|name| name.to_str());
    name.and_then(|name| name.parse().ok()).unwrap_or(0)
}

fn judge(
    ours: &(Vec<String>, Vec<String>),
    (number, theirs): (usize, &Path),
) -> Result<Verdict, String> {
    let (graphs, errors) = ours;
    let ours = graphs
        .get(number)
        .ok_or_else(|| format!("{} graphs; {}", graphs.len(), errors.join("; ")))?;
    let theirs = fs::read_to_string(theirs)
        .map_err(|error| format!("cannot read {}: {error}", theirs.display()))?;
    let (ours, theirs) = (dotfile::read(ours)?, dotfile::read(&theirs)?);
    let count = ours.len().max(theirs.len());
    let differs = |same: &dyn Fn(&dotfile::Statement, &dotfile::Statement) -> bool| {
        let at = (0..count).find(|at| match (ours.get(*at), theirs.get(*at)) {
            (Some(ours), Some(theirs)) => !same(ours, theirs),
            _ => true,
        })?;
        Some(Difference {
            line: at,
            ours: ours.get(at).map_or(String::new(), show),
            theirs: theirs.get(at).map_or(String::new(), show),
        })
    };
    if let Some(first) = differs(&|ours, theirs| ours.text == theirs.text) {
        return Ok(Verdict::Different { first });
    }
    let sizes = ours.iter().flat_map(|statement| &statement.sizes);
    let pairs = sizes.zip(theirs.iter().flat_map(|statement| &statement.sizes));
    Ok(Verdict::SameOrder {
        largest: pairs
            .map(|(ours, theirs)| (ours - theirs).abs())
            .fold(0., f64::max),
        first: differs(&|ours, theirs| ours.sizes == theirs.sizes),
    })
}

fn show(statement: &dotfile::Statement) -> String {
    format!("{} {:?}", statement.text.trim(), statement.sizes)
}

fn describe(compared: &[Compared]) -> String {
    let mut families: BTreeMap<&str, Vec<&Compared>> = BTreeMap::new();
    for graph in compared {
        families.entry(&graph.family).or_default().push(graph);
        families.entry("total").or_default().push(graph);
    }
    let mut text = format!(
        "{:22}{:>7}{:>11}{:>7}{:>9}\n",
        "family", "graphs", "structure", "sizes", "missing"
    );
    for (family, graphs) in families {
        let count = |test: &dyn Fn(&Verdict) -> bool| {
            graphs.iter().filter(|graph| test(&graph.verdict)).count()
        };
        let structure = count(&|verdict| matches!(verdict, Verdict::SameOrder { .. }));
        let sizes = count(&|verdict| matches!(verdict, Verdict::SameOrder { first: None, .. }));
        let missing = count(&|verdict| matches!(verdict, Verdict::Missing { .. }));
        let _ = writeln!(
            text,
            "{family:22}{:>7}{structure:>11}{sizes:>7}{missing:>9}",
            graphs.len()
        );
    }
    text
}
