//! Classes and objects: a header above sections of members.
//! Geometry follows PlantUML MIT EntityImageClass, EntityImageClassHeader, EntityImageObject and VisibilityModifier.
//! Copyright 2009-2024 Arnaud Roques.
use super::{Anchor, Artist, Drawn, Figure};
use crate::{
    creole::MONOSPACED,
    graphs::{
        block::{Block, circle, closed, rect, reserve, rounded},
        body::{BESIDE_MEMBERS, Compartment, Content, stack},
        letter::draw_letter,
        look::{Dress, paint, trace},
        members::{Divider, Member, MemberKind, Section, part_body, read_sections},
        model::Entity,
        syntax::Keyword,
        typeset::Manner,
        visibility::Portion,
    },
    scene::{Brush, Point, Stroke, Style as Painted},
    style::{
        Font,
        color::{ColorScheme, parse},
        setting::Alignment,
        sheet::Style,
    },
};

/// Of the letter in the circle of a class.
const SPOT_FONT_SIZE: f64 = 17.;

/// What PlantUML takes the sign of a visibility to need.
/// The size of an icon with the space around it.
const MARK_ROOM: f64 = 10.;
const MARK_HEIGHT: f64 = 11.;

/// How much wider a class is than its qualifiers.
const KEY_SHARE: f64 = 1.3;

impl Artist<'_, '_> {
    pub(super) fn draw_class(&mut self, entity: &Entity, keyword: Keyword) -> Drawn<Figure> {
        let names = class_names(keyword);
        let dress = Dress::read(&entity.colors, &entity.outlines);
        let style = dress.wear(self.style(&names, entity));
        let generic = match &entity.generic {
            Some(generic) if !self.shows_generics_in_names() => {
                self.draw_generic(generic, entity)?
            }
            _ => Block::default(),
        };
        let header = self.draw_class_header(entity, keyword, &dress)?;
        let header = Header {
            height: header.height.max(generic.height),
            generic: generic.width,
            ..header
        };
        let compartments = self.draw_compartments(entity, &style)?;
        let least = self.measure_keys(entity)? * KEY_SHARE;
        let style = Style {
            minimum_width: Some(style.minimum_width.unwrap_or(0.).max(least)),
            ..style
        };
        let figure = assemble(
            (header, compartments),
            &style,
            self.header_fill(entity, &names, &dress),
        );
        // The drawing of a class is measured one further than its frame.
        let edge = reserve((0., 0.), (figure.block.width, 0.));
        let figure = Figure {
            block: figure.block.with([edge]),
            ..figure
        };
        Ok(add_generic(figure, generic))
    }

    /// The width of the qualifiers on the side that has more of them.
    fn measure_keys(&mut self, entity: &Entity) -> Drawn<f64> {
        let mut widest: f64 = 0.;
        for keys in &entity.keys {
            let boxes = keys
                .iter()
                .map(|key| self.draw_key(key))
                .collect::<Result<Vec<_>, _>>()?;
            widest = widest.max(boxes.iter().map(|key| key.width).sum());
        }
        Ok(widest)
    }

    pub(super) fn draw_object(&mut self, entity: &Entity) -> Drawn<Figure> {
        let dress = Dress::read(&entity.colors, &entity.outlines);
        let style = dress.wear(self.style(&["object"], entity));
        let header = self.draw_table_header(entity, "object")?;
        let sections = self.draw_object_body(entity, &style)?;
        Ok(assemble(
            (Header::of(header), sections),
            &style,
            self.header_fill(entity, &["object"], &dress),
        ))
    }

    /// The title of objects, maps and data.
    pub(super) fn draw_table_header(&mut self, entity: &Entity, name: &str) -> Drawn<Block> {
        let dress = Dress::read(&entity.colors, &entity.outlines);
        let style = dress.wear(self.style(&[name, "header"], entity));
        let stereotypes = self.draw_stereotypes(entity, &[name])?;
        let title = self.typesetter.set(
            &entity.title,
            &Manner::of(&style).aligned(Alignment::Center).name(),
        )?;
        Ok(Block::stack(vec![stereotypes, title.padded(2., 2.)], Alignment::Center).padded(5., 0.))
    }

    /// A header with its own colour, if the document asks for one.
    pub(super) fn header_fill(
        &self,
        entity: &Entity,
        names: &[&str],
        dress: &Dress,
    ) -> Option<Brush> {
        let names: Vec<_> = names.iter().chain(&["header"]).copied().collect();
        let own = self.style(&names[..names.len() - 1], entity).background;
        let header = self.style(&names, entity).background;
        dress.header.clone().or_else(|| {
            (dress.background.is_none() && (header != own || matches!(header, Brush::Linear(_))))
                .then_some(header)
        })
    }

    fn draw_class_header(
        &mut self,
        entity: &Entity,
        keyword: Keyword,
        dress: &Dress,
    ) -> Drawn<Header> {
        let style =
            dress.wear(self.style(&[&class_names(keyword)[..], &["header"]].concat(), entity));
        let stereotypes = self
            .draw_stereotypes(entity, &["class"])?
            .padded_beside(1.)
            .measured();
        let manner = Manner::of(&style).aligned(Alignment::Center).name();
        let is_italic = matches!(keyword, Keyword::Abstract | Keyword::Interface);
        let manner = if is_italic { manner.italic() } else { manner };
        let generic = entity
            .generic
            .as_ref()
            .filter(|_| self.shows_generics_in_names());
        let title = match generic {
            Some(generic) => format!("{}<{generic}>", entity.title),
            None => entity.title.clone(),
        };
        let name = self.typesetter.set(&title, &manner)?;
        let name = match entity.visibility {
            Some(mark) => Block::row(vec![
                self.draw_mark(mark, MemberKind::Method)
                    .framed([4., 1., 1., 0.]),
                name,
            ]),
            None => name,
        };
        let name = name.padded(3., 0.).measured();
        let text = Block::stack(vec![stereotypes, name], Alignment::Center);
        let spot = match !self.is_strict() && self.visibility.shows(entity, Portion::Circle, false)
        {
            true => self.draw_spot(entity, keyword)?,
            false => Block::default(),
        };
        let height = spot.height.max(text.height + 10.);
        Ok(Header {
            spot,
            text,
            generic: 0.,
            height,
        })
    }

    fn draw_spot(&mut self, entity: &Entity, keyword: Keyword) -> Drawn<Block> {
        let (letter, name) = spot_of(keyword);
        let own = entity.spot();
        let letter = own
            .as_ref()
            .map_or(letter, |spot| spot.letter.as_str())
            .to_owned();
        let style = self.style(&["spot", name], entity);
        let color = own
            .and_then(|spot| spot.color)
            .and_then(|color| parse(&color, ColorScheme::Light));
        let style = Style {
            background: color.map_or(style.background, Brush::from),
            line_thickness: 1.,
            ..style
        };
        let size = self.spot_font_size();
        let font = Font {
            family: MONOSPACED.into(),
            size: size as u16,
            weight: 700,
            ..style.font.clone()
        };
        let manner = Manner {
            font,
            ..Manner::of(&style)
        };
        let radius = self.spot_radius();
        let centre = Point::new(radius, radius);
        let ball = circle(centre, radius, paint(&style));
        let spot = Block::space(2. * radius, 2. * radius).with([ball]);
        let spot = match draw_letter(&letter, &manner.font, centre) {
            Some(outline) => spot.with([outline]),
            None => {
                let text = self.typesetter.set(&letter, &manner)?;
                let (left, top) = (radius - text.width / 2., radius - text.height / 2.);
                spot.with(text.at(left, top))
            }
        };
        Ok(spot.framed([5., 0., 5., 4.]).measured())
    }

    fn draw_generic(&mut self, generic: &str, entity: &Entity) -> Drawn<Block> {
        let style = Style {
            line_thickness: 1.,
            line_style: [2., 2.].into(),
            ..self.style(&["class", "generic"], entity)
        };
        let manner = Manner::of(&style).italic();
        let font = crate::style::Font {
            size: 12,
            ..manner.font
        };
        let text = self
            .typesetter
            .set(generic, &Manner { font, ..manner })?
            .padded(1., 1.);
        let frame = rect(0., 0., (text.width, text.height), paint(&style));
        Ok(text.over([frame]).padded(1., 1.).measured())
    }

    fn draw_object_body(&mut self, entity: &Entity, style: &Style) -> Drawn<Vec<Compartment>> {
        if !self
            .visibility
            .shows(entity, Portion::Fields, entity.body.is_empty())
        {
            return Ok(Vec::new());
        }
        let lines = self.visible_lines(entity);
        if lines.iter().all(|line| line.trim().is_empty()) {
            return Ok(vec![Compartment {
                block: Block::space(10., 16.),
                title: Block::default(),
                divider: Divider::Edge,
                anchors: Vec::new(),
            }]);
        }
        self.draw_sections(&part_body(&lines), style)
    }

    /// The lines without the members that `hide private members` and the like hide.
    fn visible_lines(&self, entity: &Entity) -> Vec<String> {
        let is_visible = |line: &&String| {
            let member = Member::read(line);
            let portion = match member.kind {
                MemberKind::Field => Portion::Fields,
                MemberKind::Method => Portion::Methods,
            };
            let mark = member.visibility;
            mark.is_none_or(|mark| self.visibility.shows_mark(mark, portion))
        };
        entity.body.iter().filter(is_visible).cloned().collect()
    }

    /// Fields and methods, or the sections the body was parted into.
    fn draw_compartments(&mut self, entity: &Entity, style: &Style) -> Drawn<Vec<Compartment>> {
        let lines = self.visible_lines(entity);
        if let Some(sections) = read_sections(&lines) {
            let is_shown = [Portion::Fields, Portion::Methods]
                .map(|portion| self.visibility.shows(entity, portion, false));
            if is_shown == [false, false] {
                return Ok(Vec::new());
            }
            return self.draw_sections(&sections, style);
        }
        let members: Vec<_> = lines.iter().map(|line| Member::read(line)).collect();
        let parts = [
            (MemberKind::Field, Portion::Fields),
            (MemberKind::Method, Portion::Methods),
        ];
        let mut sections = Vec::new();
        for (kind, portion) in parts {
            let members = select_members(&members, kind);
            if self.visibility.shows(entity, portion, members.is_empty()) {
                sections.push(Section::of(members));
            }
        }
        self.draw_sections(&sections, style)
    }

    fn draw_sections(&mut self, sections: &[Section], style: &Style) -> Drawn<Vec<Compartment>> {
        let sections = sections.iter();
        sections
            .map(|section| self.draw_section(section, style))
            .collect()
    }

    fn draw_section(&mut self, section: &Section, style: &Style) -> Drawn<Compartment> {
        let manner = Manner::of(style);
        let title = self.typesetter.set_divider_title(&section.title, &manner)?;
        if section.content != Content::Members {
            let block = self.typesetter.set(&section.rows.join("\n"), &manner)?;
            return Ok(Compartment::around(
                block,
                section.content,
                (section.divider, title),
            ));
        }
        let (block, anchors) = self.draw_members(&section.members, style)?;
        let part = Compartment::around(block, Content::Members, (section.divider, title));
        let inset = part.inset();
        let anchors = anchors.into_iter().map(|anchor| Anchor {
            reach: (
                anchor.reach.0 + BESIDE_MEMBERS,
                anchor.reach.1 + BESIDE_MEMBERS,
            ),
            y: anchor.y + inset,
            ..anchor
        });
        Ok(Compartment {
            anchors: anchors.collect(),
            ..part
        })
    }

    fn draw_members(&mut self, members: &[Member], style: &Style) -> Drawn<(Block, Vec<Anchor>)> {
        let has_marks =
            members.iter().any(|member| member.visibility.is_some()) && !self.shows_marks_as_text();
        let left = if has_marks {
            self.spot_radius() + 3.
        } else {
            0.
        };
        let mut block = Block::space(left, 0.);
        let mut anchors = Vec::new();
        for member in members {
            let text = self.draw_member(member, style)?;
            let height = if has_marks {
                text.height.max(MARK_HEIGHT)
            } else {
                text.height
            };
            let middle = block.height + height / 2.;
            anchors.push(Anchor {
                text: member.text.clone(),
                reach: (0., left + text.width),
                y: middle,
                height: text.height,
            });
            if let Some(mark) = member.visibility.filter(|_| has_marks) {
                let icon = self.draw_mark(mark, member.kind);
                // PlantUML makes the room around the icon of a linked member part of the link.
                let paper = member.is_linked.then(|| {
                    let fill = Painted {
                        stroke: None,
                        ..paint(style)
                    };
                    rect(0., 0., (2. * MARK_ROOM, MARK_ROOM), fill)
                });
                block
                    .shapes
                    .extend(icon.over(paper).at(0., middle + 2. - MARK_HEIGHT / 2.));
            }
            block.width = block.width.max(text.width + left);
            let top = middle - text.height / 2.;
            block.height += height;
            block.shapes.extend(text.at(left, top));
        }
        Ok((block, anchors))
    }

    fn spot_radius(&self) -> f64 {
        let radius = self.typesetter.look.number("circledcharacterradius");
        radius.unwrap_or_else(|| (self.spot_font_size() / 3.).floor() + 6.)
    }

    fn spot_font_size(&self) -> f64 {
        let look = self.typesetter.look;
        let size = look
            .number("circledcharacterfontsize")
            .or_else(|| look.number("defaultfontsize"));
        size.unwrap_or(SPOT_FONT_SIZE)
    }

    /// `skinparam style strictuml`
    pub fn is_strict(&self) -> bool {
        let style = self.typesetter.look.parameter("style");
        style.is_some_and(|style| style.eq_ignore_ascii_case("strictuml"))
    }

    /// `skinparam genericDisplay old`
    fn shows_generics_in_names(&self) -> bool {
        let display = self.typesetter.look.parameter("genericdisplay");
        display.is_some_and(|display| display.eq_ignore_ascii_case("old"))
    }

    pub fn shows_marks_as_text(&self) -> bool {
        self.typesetter.look.number("classattributeiconsize") == Some(0.)
    }

    fn draw_member(&mut self, member: &Member, style: &Style) -> Drawn<Block> {
        let manner = Manner::of(style).name();
        let manner = if member.is_abstract {
            manner.italic()
        } else {
            manner
        };
        let text = match member.visibility.filter(|_| self.shows_marks_as_text()) {
            Some(mark) => format!("{mark}{}", member.text),
            None => member.text.clone(),
        };
        let text = if member.is_static {
            format!("<u>{text}</u>")
        } else {
            text
        };
        self.typesetter.set(&text, &manner)
    }

    /// The icon of a visibility mark: hollow for fields, filled for methods.
    pub fn draw_mark(&self, mark: char, kind: MemberKind) -> Block {
        let name = match mark {
            '+' => "public",
            '-' => "private",
            '#' => "protected",
            '~' => "package",
            _ => "ieMandatory",
        };
        let style = self
            .typesetter
            .look
            .style::<&str>(&[self.diagram_name(), "visibilityIcon", name], &[]);
        let style = Style {
            line_thickness: 1.,
            ..style
        };
        let style = if kind == MemberKind::Method || mark == '*' {
            paint(&style)
        } else {
            trace(&style)
        };
        let icon = match mark {
            '+' => circle(Point::new(5., 5.), 3., style),
            '-' => rect(2., 2., (6., 6.), style),
            '#' => closed(&[(5., 0.), (9., 4.), (5., 8.), (1., 4.)], style),
            '~' => closed(&[(5., 1.), (9., 7.), (1., 7.)], style),
            _ => circle(Point::new(5., 5.), 3., style),
        };
        Block::space(10., 10.).with([icon])
    }
}

/// An empty line between two methods belongs to them, too.
fn select_members(members: &[Member], kind: MemberKind) -> Vec<Member> {
    let is_method = |index: Option<usize>| {
        let member = index.and_then(|index| members.get(index));
        member.is_some_and(|member| member.kind == MemberKind::Method)
    };
    let is_between = |index: usize| is_method(index.checked_sub(1)) && is_method(Some(index + 1));
    let chosen = members.iter().enumerate().filter(|(index, member)| {
        let is_gap = kind == MemberKind::Method && member.is_gap && is_between(*index);
        member.kind == kind || is_gap
    });
    let chosen: Vec<_> = chosen.map(|(_, member)| member).collect();
    let is_text = |member: &&Member| !member.text.is_empty();
    let start = chosen
        .iter()
        .position(|member| !member.is_gap)
        .unwrap_or(chosen.len());
    let end = chosen
        .iter()
        .rposition(is_text)
        .map_or(start, |last| last + 1);
    chosen[start..end].iter().copied().cloned().collect()
}

fn class_names(keyword: Keyword) -> Vec<&'static str> {
    match keyword {
        Keyword::Interface => vec!["class", "interface"],
        Keyword::Enum => vec!["class", "enum"],
        Keyword::Abstract => vec!["class", "abstract"],
        Keyword::Annotation => vec!["class", "annotation"],
        _ => vec!["class"],
    }
}

fn spot_of(keyword: Keyword) -> (&'static str, &'static str) {
    match keyword {
        Keyword::Abstract => ("A", "spotAbstractClass"),
        Keyword::Interface => ("I", "spotInterface"),
        Keyword::Enum => ("E", "spotEnum"),
        Keyword::Annotation => ("@", "spotAnnotation"),
        Keyword::Entity => ("E", "spotEntity"),
        Keyword::Protocol => ("P", "spotProtocol"),
        Keyword::Struct => ("S", "spotStruct"),
        Keyword::Exception => ("X", "spotException"),
        Keyword::Metaclass => ("M", "spotMetaClass"),
        Keyword::Stereotype => ("S", "spotStereotype"),
        Keyword::Dataclass => ("D", "spotDataClass"),
        Keyword::Record => ("R", "spotRecord"),
        _ => ("C", "spotClass"),
    }
}

/// The title of a class, before the width of the class is known.
struct Header {
    spot: Block,
    text: Block,
    /// Kept free for the type parameters.
    generic: f64,
    height: f64,
}

impl Header {
    fn of(text: Block) -> Self {
        Self {
            height: text.height,
            spot: Block::default(),
            generic: 0.,
            text,
        }
    }

    fn width(&self) -> f64 {
        self.spot.width + self.text.width + self.generic
    }

    /// Most of the spare width goes beside both parts, a little between them.
    fn place(self, width: f64) -> Block {
        let spare = (width - self.width()).max(0.);
        let between = (self.spot.width / 4.).min(spare * 0.1);
        let left = (spare - between) / 2.;
        let middle = |block: &Block| (self.height - block.height) / 2.;
        let (spot_top, text_top) = (middle(&self.spot), middle(&self.text));
        let text_left = left + self.spot.width + between;
        Block::space(width, self.height)
            .with(self.spot.at(left, spot_top))
            .with(self.text.at(text_left, text_top))
    }
}

/// Puts the header and the compartments into one frame.
fn assemble(
    (header, compartments): (Header, Vec<Compartment>),
    style: &Style,
    fill: Option<Brush>,
) -> Figure {
    let minimum = style.minimum_width.unwrap_or(0.);
    let widths = compartments.iter().map(Compartment::width);
    let width = widths.chain([header.width(), minimum]).fold(0., f64::max);
    let (body, anchors) = stack(compartments, (width, Alignment::Left), style);
    let height = header.height + body.height;
    let radius = style.round_corner / 2.;
    let mut shapes = vec![rounded((0., 0.), (width, height), (radius, paint(style)))];
    if let Some(fill) = fill {
        let edge =
            Stroke::solid(fill.clone(), style.line_thickness).with_dash(style.line_style.to_vec());
        let painted = Painted::filled(fill).with_stroke(edge);
        let edge = painted.clone();
        shapes.push(rounded((0., 0.), (width, header.height), (radius, painted)));
        if radius > 0. {
            shapes.push(rect(0., header.height - radius, (width, radius), edge));
            let outline = Painted {
                fill: None,
                ..paint(style)
            };
            shapes.push(rounded((0., 0.), (width, height), (radius, outline)));
        }
    }
    let top = header.height;
    shapes.extend(header.place(width).shapes);
    shapes.extend(body.at(0., top));
    let anchors = anchors.into_iter().map(|anchor| Anchor {
        y: anchor.y + top,
        ..anchor
    });
    Figure {
        block: Block {
            width,
            height,
            shapes,
            ..Block::default()
        },
        anchors: anchors.collect(),
        ..Figure::boxed(Block::default())
    }
}

/// The type parameters stick out of the top right corner without changing the size.
fn add_generic(figure: Figure, generic: Block) -> Figure {
    const OVERLAP: f64 = 4.;
    let left = figure.block.width - generic.width + OVERLAP;
    Figure {
        block: figure.block.with(generic.at(left, -OVERLAP)),
        ..figure
    }
}
