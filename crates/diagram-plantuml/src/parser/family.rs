//! Chooses the family of a `@startuml` document: PlantUML takes the first one that reads every line.
use super::{
    BodySource, activity,
    header::{self, Selection},
    legacy, sequence,
    statements::Reading,
};
use crate::{
    RenderError,
    activity::model::Activity,
    budget::Budget,
    graphs::{self, Hint},
    sequence::model::Sequence,
};

/// The chosen family, with its model when choosing already read it.
pub(crate) enum Family {
    Sequence(Reading<Sequence>),
    Activity(Reading<Activity>),
    /// Activities in the old syntax.
    Legacy(Reading<graphs::Model>),
    Other(Selection),
}

impl Family {
    pub fn selection(&self) -> Selection {
        match self {
            Self::Sequence(_) => Selection::Sequence,
            Self::Activity(_) => Selection::Activity,
            Self::Legacy(_) => Selection::Uml,
            Self::Other(selection) => *selection,
        }
    }
}

/// `kind` is what the lines look like to the graph diagrams.
pub(crate) fn choose(
    body: &BodySource<'_>,
    kind: Hint,
    budget: &mut Budget,
) -> Result<Family, RenderError> {
    let sequence = sequence::read(body, budget)?;
    if is_whole(&sequence) {
        return Ok(Family::Sequence(sequence));
    }
    let activity = activity::read(body, budget)?;
    // PlantUML tries the graph families first, and a lone `rectangle` is a group of activities as well.
    if is_whole(&activity) && (kind != Hint::Graph || activity.model.has_actions()) {
        return Ok(Family::Activity(activity));
    }
    let legacy = legacy::read(body, budget)?;
    if legacy.model.has_flow_marks() && legacy.understood > 4 * legacy.skipped.len() {
        return Ok(Family::Legacy(legacy));
    }
    let is_lost = kind == Hint::Message && sequence.understood < sequence.skipped.len();
    if kind == Hint::Graph || is_lost {
        return Ok(Family::Other(Selection::Uml));
    }
    Ok(match header::select(body, budget)? {
        Selection::Activity => Family::Activity(activity),
        _ if is_better(&activity, &sequence) => Family::Activity(activity),
        Selection::Sequence => Family::Sequence(sequence),
        Selection::State | Selection::Uml if matches!(kind, Hint::Other | Hint::Message) => {
            Family::Sequence(sequence)
        }
        Selection::State => Family::Other(Selection::Uml),
        selection => Family::Other(selection),
    })
}

fn is_whole<T>(reading: &Reading<T>) -> bool {
    reading.understood > 0 && reading.skipped.is_empty()
}

fn is_better(activity: &Reading<Activity>, sequence: &Reading<Sequence>) -> bool {
    activity.understood > 4 * activity.skipped.len() && activity.understood > sequence.understood
}
