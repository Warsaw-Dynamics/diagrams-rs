//! What a line of a chart says.
//! Based on PlantUML MIT ChartDiagramFactory, ChartDiagram, ChartAxis and others. Copyright 2009-2024 Arnaud Roques.
use crate::style::setting::MarkerShape;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AxisName {
    Horizontal,
    Vertical,
    /// The vertical axis on the right.
    Second,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Bar,
    Line,
    Area,
    Scatter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grouping {
    Grouped,
    Stacked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// Where the values go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Orientation {
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Number<'i> {
    pub value: f64,
    pub text: &'i str,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum AxisPart<'i> {
    Range(f64, f64),
    Labels(Vec<&'i str>),
    Ticks(Vec<(f64, &'i str)>),
    Spacing(f64),
    /// The title stands at the end of the axis.
    TitleAtEnd,
    Grid,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Data {
    /// One for each category.
    Values(Vec<f64>),
    Points(Vec<(f64, f64)>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SeriesPart<'i> {
    Color(&'i str),
    OnSecondAxis,
    Labels,
    Marker(MarkerShape),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SeriesLine<'i> {
    pub kind: Kind,
    pub stereotypes: Vec<&'i str>,
    pub name: Option<&'i str>,
    pub data: Data,
    pub parts: Vec<SeriesPart<'i>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Place<'i> {
    Number(Number<'i>),
    Category(&'i str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pointer {
    None,
    Arrow,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Statement<'i> {
    Axis(AxisName, Option<&'i str>, Vec<AxisPart<'i>>),
    Series(SeriesLine<'i>),
    Grouping(Grouping),
    Legend(Side),
    Orientation(Orientation),
    Annotation(&'i str, (Place<'i>, f64), Pointer),
}
