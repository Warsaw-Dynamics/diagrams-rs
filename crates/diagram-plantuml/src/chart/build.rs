//! Puts the statements of a chart together.
//! Translated from PlantUML MIT chart/ChartDiagram, chart/ChartAxis and chart/command. Copyright 2009-2024 Arnaud Roques.
use super::syntax::{
    AxisName, AxisPart, Data, Grouping, Kind, Orientation, Place, Pointer, SeriesLine, SeriesPart,
    Side, Statement,
};
use crate::style::setting::MarkerShape;

/// An axis shows no more steps than this.
const MOST_STEPS: f64 = 1000.;

#[derive(Clone, Debug)]
pub(super) struct Axis {
    pub title: Option<String>,
    pub title_place: TitlePlace,
    pub labels: Vec<String>,
    pub ticks: Vec<(f64, String)>,
    pub spacing: Option<f64>,
    pub grid: Grid,
    pub from: f64,
    pub to: f64,
    scale: Scale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TitlePlace {
    Beside,
    AtEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Grid {
    Hidden,
    Shown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scale {
    /// Grows with the values.
    Free,
    Fixed,
}

impl Default for Axis {
    fn default() -> Self {
        Self {
            title: None,
            title_place: TitlePlace::Beside,
            labels: Vec::new(),
            ticks: Vec::new(),
            spacing: None,
            grid: Grid::Hidden,
            from: 0.,
            to: 100.,
            scale: Scale::Free,
        }
    }
}

impl Axis {
    /// How far along the axis `value` is, from 0 to 1 when it is on the axis.
    pub fn share(&self, value: f64) -> f64 {
        (value - self.from) / (self.to - self.from)
    }

    pub fn has_zero(&self) -> bool {
        self.from <= 0. && self.to >= 0.
    }

    pub fn without_spacing(&self) -> Self {
        Self {
            spacing: None,
            ..self.clone()
        }
    }

    /// The spacing, unless it makes far too many steps.
    pub fn find_spacing(&self) -> Option<f64> {
        self.spacing
            .filter(|step| (self.to - self.from) / step <= MOST_STEPS)
    }

    /// The values from `first` on the axis, which may stray from its ends by `slack`.
    pub fn list_steps(&self, first: f64, (step, slack): (f64, f64)) -> Vec<f64> {
        let steps = std::iter::successors(Some(first), |value| Some(value + step));
        let steps = steps
            .take(MOST_STEPS as usize + 2)
            .take_while(|value| *value <= self.to + slack);
        steps.filter(|value| *value >= self.from - slack).collect()
    }

    fn include(&mut self, value: f64) {
        if self.scale == Scale::Free {
            self.from = self.from.min(value);
            self.to = self.to.max(value);
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Series {
    pub name: String,
    pub kind: Kind,
    pub stereotypes: Vec<String>,
    pub data: Data,
    pub color: Option<String>,
    pub axis: AxisName,
    pub labels: Labels,
    pub marker: MarkerShape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Labels {
    Hidden,
    Shown,
}

/// Where an annotation stands along the categories.
pub(super) enum Spot {
    Category(String),
    Number(f64),
}

pub(super) struct Annotation {
    pub text: String,
    pub place: Spot,
    pub value: f64,
    pub pointer: Pointer,
}

pub(super) struct Chart {
    pub horizontal: Axis,
    pub vertical: Axis,
    pub second: Option<Axis>,
    pub series: Vec<Series>,
    pub grouping: Grouping,
    pub legend: Option<Side>,
    pub orientation: Orientation,
    pub annotations: Vec<Annotation>,
}

impl Chart {
    pub fn new() -> Self {
        Self {
            horizontal: Axis::default(),
            vertical: Axis::default(),
            second: None,
            series: Vec::new(),
            grouping: Grouping::Grouped,
            legend: None,
            orientation: Orientation::Vertical,
            annotations: Vec::new(),
        }
    }

    pub fn categories(&self) -> &[String] {
        match self.orientation {
            Orientation::Vertical => &self.horizontal.labels,
            Orientation::Horizontal => &self.vertical.labels,
        }
    }

    /// A lying chart has no second axis.
    pub fn second(&self) -> Option<&Axis> {
        let axis = self.second.as_ref();
        axis.filter(|_| self.orientation == Orientation::Vertical)
    }

    pub fn apply(&mut self, statement: Statement<'_>) -> Result<(), String> {
        match statement {
            Statement::Axis(name, title, parts) => return self.set_axis(name, title, parts),
            Statement::Series(line) => return self.add_series(line),
            Statement::Grouping(grouping) => self.grouping = grouping,
            Statement::Legend(side) => self.legend = Some(side),
            Statement::Orientation(orientation) => self.orientation = orientation,
            Statement::Annotation(text, (place, value), pointer) => {
                let place = match place {
                    Place::Number(number) => Spot::Number(number.value),
                    Place::Category(name) => Spot::Category(name.to_owned()),
                };
                self.annotations.push(Annotation {
                    text: text.to_owned(),
                    place,
                    value,
                    pointer,
                });
            }
        }
        Ok(())
    }

    fn set_axis(
        &mut self,
        name: AxisName,
        title: Option<&str>,
        parts: Vec<AxisPart<'_>>,
    ) -> Result<(), String> {
        let has = |is: fn(&AxisPart<'_>) -> bool| parts.iter().any(is);
        let has_range = has(|part| matches!(part, AxisPart::Range(..)));
        if name != AxisName::Horizontal && has(|part| matches!(part, AxisPart::Labels(_))) {
            // PlantUML looks at nothing else in such a line, not even at which axis it is for.
            let is_labels = |part: &AxisPart<'_>| matches!(part, AxisPart::Labels(_));
            let labels = parts.into_iter().filter(is_labels);
            self.vertical = labels
                .into_iter()
                .try_fold(self.vertical.clone(), set_part)?;
            return Ok(());
        }
        let axis = self.axis_mut(name).clone();
        let is_new = name == AxisName::Horizontal && !has_range;
        let axis = Axis {
            title: title.map(str::to_owned).or(axis.title.filter(|_| !is_new)),
            labels: if is_new { Vec::new() } else { axis.labels },
            ..axis
        };
        let is_known = |part: &AxisPart<'_>| !(has_range && matches!(part, AxisPart::Labels(_)));
        let axis = parts
            .into_iter()
            .filter(is_known)
            .try_fold(axis, set_part)?;
        *self.axis_mut(name) = axis;
        Ok(())
    }

    fn axis_mut(&mut self, name: AxisName) -> &mut Axis {
        match name {
            AxisName::Horizontal => &mut self.horizontal,
            AxisName::Vertical => &mut self.vertical,
            AxisName::Second => self.second.get_or_insert_default(),
        }
    }

    fn add_series(&mut self, line: SeriesLine<'_>) -> Result<(), String> {
        if let Data::Points(points) = &line.data {
            self.check_points(line.kind, points)?;
        }
        let is_first = self.series.is_empty();
        let has_points = |data: &Data| matches!(data, Data::Points(_));
        if !is_first && has_points(&self.series[0].data) != has_points(&line.data) {
            return Err("all series have either values or points".into());
        }
        let count = self.series.len();
        let series = Series::read(line, count);
        let values: Vec<f64> = match &series.data {
            Data::Values(values) => values.clone(),
            Data::Points(points) => points.iter().map(|(_, y)| *y).collect(),
        };
        let axis = match (series.axis, &mut self.second) {
            (AxisName::Second, Some(axis)) => axis,
            _ => &mut self.vertical,
        };
        values.iter().for_each(|value| axis.include(*value));
        self.series.push(series);
        Ok(())
    }

    fn check_points(&self, kind: Kind, points: &[(f64, f64)]) -> Result<(), String> {
        let axis = &self.horizontal;
        if !matches!(kind, Kind::Line | Kind::Scatter) {
            return Err("only lines and scatters are made of points".into());
        }
        if !axis.labels.is_empty() || axis.scale == Scale::Free {
            return Err("points need an h-axis with a range, such as h-axis 0 --> 10".into());
        }
        let outside = points.iter().find(|(x, _)| *x < axis.from || *x > axis.to);
        match outside {
            Some((x, _)) => Err(format!(
                "{x} is outside the h-axis, {} to {}",
                axis.from, axis.to
            )),
            None => Ok(()),
        }
    }
}

fn set_part(axis: Axis, part: AxisPart<'_>) -> Result<Axis, String> {
    Ok(match part {
        AxisPart::Range(from, to) if from < to => Axis {
            from,
            to,
            scale: Scale::Fixed,
            ..axis
        },
        AxisPart::Range(from, to) => {
            return Err(format!("the axis does not grow from {from} to {to}"));
        }
        AxisPart::Labels(labels) => Axis {
            labels: labels.into_iter().map(str::to_owned).collect(),
            ..axis
        },
        AxisPart::Ticks(ticks) => {
            let ticks = ticks.into_iter();
            Axis {
                ticks: ticks
                    .map(|(value, text)| (value, text.to_owned()))
                    .collect(),
                ..axis
            }
        }
        AxisPart::Spacing(step) if step > 0. => Axis {
            spacing: Some(step),
            ..axis
        },
        AxisPart::Spacing(step) => return Err(format!("the spacing {step} is not above 0")),
        AxisPart::TitleAtEnd => Axis {
            title_place: TitlePlace::AtEnd,
            ..axis
        },
        AxisPart::Grid => Axis {
            grid: Grid::Shown,
            ..axis
        },
    })
}

impl Series {
    fn read(line: SeriesLine<'_>, index: usize) -> Self {
        let word = match line.kind {
            Kind::Bar => "bar",
            Kind::Line => "line",
            Kind::Area => "area",
            Kind::Scatter => "scatter",
        };
        let plain = Self {
            name: line
                .name
                .map_or_else(|| format!("{word}{index}"), str::to_owned),
            kind: line.kind,
            stereotypes: line.stereotypes.into_iter().map(str::to_owned).collect(),
            data: line.data,
            color: None,
            axis: AxisName::Vertical,
            labels: Labels::Hidden,
            marker: MarkerShape::Circle,
        };
        line.parts.iter().fold(plain, |series, part| match part {
            SeriesPart::Color(color) => Self {
                color: Some((*color).to_owned()),
                ..series
            },
            SeriesPart::OnSecondAxis => Self {
                axis: AxisName::Second,
                ..series
            },
            SeriesPart::Labels => Self {
                labels: Labels::Shown,
                ..series
            },
            SeriesPart::Marker(marker) => Self {
                marker: *marker,
                ..series
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_step_along_an_axis() {
        // given
        let axis = Axis {
            from: -10.,
            to: 10.,
            ..Axis::default()
        };
        let fine = Axis {
            spacing: Some(1e-9),
            ..axis.clone()
        };
        // when
        let steps = [
            axis.list_steps(-10., (5., 0.)),
            axis.list_steps(-12., (4., 0.)),
        ];
        // then
        assert_eq!(fine.find_spacing(), None);
        assert_eq!(
            steps,
            [vec![-10., -5., 0., 5., 10.], vec![-8., -4., 0., 4., 8.]]
        );
    }
}
