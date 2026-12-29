//! Colours as PlantUML writes them. Names follow the CSS list and PlantUML's public documentation.
//! Based on PlantUML MIT HColorSet. Copyright 2009-2024 Arnaud Roques.
use crate::scene::{Brush, Color, GradientStop, LinearGradient, Point};

pub(crate) use diagram_scene::ColorScheme;

pub(crate) const TRANSPARENT: Color = Color::from_rgb(0xffffff).with_alpha(0);

/// Sorted by name for the binary search.
const NAMED: [(&str, u32); 155] = [
    ("aliceblue", 0xf0f8ff),
    ("antiquewhite", 0xfaebd7),
    ("application", 0xc2f0ff),
    ("aqua", 0x00ffff),
    ("aquamarine", 0x7fffd4),
    ("azure", 0xf0ffff),
    ("beige", 0xf5f5dc),
    ("bisque", 0xffe4c4),
    ("black", 0x000000),
    ("blanchedalmond", 0xffebcd),
    ("blue", 0x0000ff),
    ("blueviolet", 0x8a2be2),
    ("brown", 0xa52a2a),
    ("burlywood", 0xdeb887),
    ("business", 0xffffcc),
    ("cadetblue", 0x5f9ea0),
    ("chartreuse", 0x7fff00),
    ("chocolate", 0xd2691e),
    ("coral", 0xff7f50),
    ("cornflowerblue", 0x6495ed),
    ("cornsilk", 0xfff8dc),
    ("crimson", 0xdc143c),
    ("cyan", 0x00ffff),
    ("darkblue", 0x00008b),
    ("darkcyan", 0x008b8b),
    ("darkgoldenrod", 0xb8860b),
    ("darkgray", 0xa9a9a9),
    ("darkgreen", 0x006400),
    ("darkgrey", 0xa9a9a9),
    ("darkkhaki", 0xbdb76b),
    ("darkmagenta", 0x8b008b),
    ("darkolivegreen", 0x556b2f),
    ("darkorange", 0xff8c00),
    ("darkorchid", 0x9932cc),
    ("darkred", 0x8b0000),
    ("darksalmon", 0xe9967a),
    ("darkseagreen", 0x8fbc8f),
    ("darkslateblue", 0x483d8b),
    ("darkslategray", 0x2f4f4f),
    ("darkslategrey", 0x2f4f4f),
    ("darkturquoise", 0x00ced1),
    ("darkviolet", 0x9400d3),
    ("deeppink", 0xff1493),
    ("deepskyblue", 0x00bfff),
    ("dimgray", 0x696969),
    ("dimgrey", 0x696969),
    ("dodgerblue", 0x1e90ff),
    ("firebrick", 0xb22222),
    ("floralwhite", 0xfffaf0),
    ("forestgreen", 0x228b22),
    ("fuchsia", 0xff00ff),
    ("gainsboro", 0xdcdcdc),
    ("ghostwhite", 0xf8f8ff),
    ("gold", 0xffd700),
    ("goldenrod", 0xdaa520),
    ("gray", 0x808080),
    ("green", 0x008000),
    ("greenyellow", 0xadff2f),
    ("grey", 0x808080),
    ("honeydew", 0xf0fff0),
    ("hotpink", 0xff69b4),
    ("implementation", 0xffe0e0),
    ("indianred", 0xcd5c5c),
    ("indigo", 0x4b0082),
    ("ivory", 0xfffff0),
    ("khaki", 0xf0e68c),
    ("lavender", 0xe6e6fa),
    ("lavenderblush", 0xfff0f5),
    ("lawngreen", 0x7cfc00),
    ("lemonchiffon", 0xfffacd),
    ("lightblue", 0xadd8e6),
    ("lightcoral", 0xf08080),
    ("lightcyan", 0xe0ffff),
    ("lightgoldenrodyellow", 0xfafad2),
    ("lightgray", 0xd3d3d3),
    ("lightgreen", 0x90ee90),
    ("lightgrey", 0xd3d3d3),
    ("lightpink", 0xffb6c1),
    ("lightsalmon", 0xffa07a),
    ("lightseagreen", 0x20b2aa),
    ("lightskyblue", 0x87cefa),
    ("lightslategray", 0x778899),
    ("lightslategrey", 0x778899),
    ("lightsteelblue", 0xb0c4de),
    ("lightyellow", 0xffffe0),
    ("lime", 0x00ff00),
    ("limegreen", 0x32cd32),
    ("linen", 0xfaf0e6),
    ("magenta", 0xff00ff),
    ("maroon", 0x800000),
    ("mediumaquamarine", 0x66cdaa),
    ("mediumblue", 0x0000cd),
    ("mediumorchid", 0xba55d3),
    ("mediumpurple", 0x9370d8),
    ("mediumseagreen", 0x3cb371),
    ("mediumslateblue", 0x7b68ee),
    ("mediumspringgreen", 0x00fa9a),
    ("mediumturquoise", 0x48d1cc),
    ("mediumvioletred", 0xc71585),
    ("midnightblue", 0x191970),
    ("mintcream", 0xf5fffa),
    ("mistyrose", 0xffe4e1),
    ("moccasin", 0xffe4b5),
    ("motivation", 0xccccff),
    ("navajowhite", 0xffdead),
    ("navy", 0x000080),
    ("oldlace", 0xfdf5e6),
    ("olive", 0x808000),
    ("olivedrab", 0x6b8e23),
    ("orange", 0xffa500),
    ("orangered", 0xff4500),
    ("orchid", 0xda70d6),
    ("palegoldenrod", 0xeee8aa),
    ("palegreen", 0x98fb98),
    ("paleturquoise", 0xafeeee),
    ("palevioletred", 0xd87093),
    ("papayawhip", 0xffefd5),
    ("peachpuff", 0xffdab9),
    ("peru", 0xcd853f),
    ("physical", 0x97ff97),
    ("pink", 0xffc0cb),
    ("plum", 0xdda0dd),
    ("powderblue", 0xb0e0e6),
    ("purple", 0x800080),
    ("rebeccapurple", 0x663399),
    ("red", 0xff0000),
    ("rosybrown", 0xbc8f8f),
    ("royalblue", 0x4169e1),
    ("saddlebrown", 0x8b4513),
    ("salmon", 0xfa8072),
    ("sandybrown", 0xf4a460),
    ("seagreen", 0x2e8b57),
    ("seashell", 0xfff5ee),
    ("sienna", 0xa0522d),
    ("silver", 0xc0c0c0),
    ("skyblue", 0x87ceeb),
    ("slateblue", 0x6a5acd),
    ("slategray", 0x708090),
    ("slategrey", 0x708090),
    ("snow", 0xfffafa),
    ("springgreen", 0x00ff7f),
    ("steelblue", 0x4682b4),
    ("strategy", 0xf8e7c0),
    ("tan", 0xd2b48c),
    ("teal", 0x008080),
    ("technology", 0xc9ffc9),
    ("thistle", 0xd8bfd8),
    ("tomato", 0xff6347),
    ("turquoise", 0x40e0d0),
    ("violet", 0xee82ee),
    ("wheat", 0xf5deb3),
    ("white", 0xffffff),
    ("whitesmoke", 0xf5f5f5),
    ("yellow", 0xffff00),
    ("yellowgreen", 0x9acd32),
];

/// Every colour name PlantUML knows, in alphabetical order.
#[cfg(test)]
fn names() -> impl Iterator<Item = &'static str> {
    NAMED.iter().map(|(name, _)| *name)
}

/// One colour: a name, `#RGB`, `#RRGGBB`, `#RRGGBBAA`, a single grey digit or `transparent`.
pub(crate) fn parse(text: &str, scheme: ColorScheme) -> Option<Color> {
    let text = text.trim();
    if let Some(pair) = text.trim_start_matches('#').strip_prefix('?') {
        let (light, dark) = pair.split_once(':')?;
        let chosen = match scheme {
            ColorScheme::Light => light,
            ColorScheme::Dark => dark.split(':').next().unwrap_or(dark),
        };
        return parse_plain(chosen);
    }
    parse_plain(text)
}

/// A colour or a gradient: two colours joined by `|`, `/`, `\` or `-`.
pub(crate) fn parse_brush(text: &str, scheme: ColorScheme) -> Option<Brush> {
    let text = text.trim();
    if let Some(color) = parse(text, scheme) {
        return Some(color.into());
    }
    let (at, separator) = text
        .char_indices()
        .find(|(_, ch)| matches!(ch, '|' | '/' | '\\' | '-'))?;
    let from = parse(&text[..at], scheme)?;
    let to = parse(&text[at + 1..], scheme)?;
    let (start, end) = match separator {
        '|' => (Point::new(0., 0.5), Point::new(1., 0.5)),
        '-' => (Point::new(0.5, 0.), Point::new(0.5, 1.)),
        '\\' => (Point::new(0., 1.), Point::new(1., 0.)),
        _ => (Point::new(0., 0.), Point::new(1., 1.)),
    };
    let stops = [(0., from), (1., to)]
        .map(|(offset, color)| GradientStop { offset, color })
        .to_vec();
    Some(Brush::Linear(LinearGradient { start, end, stops }))
}

fn parse_plain(text: &str) -> Option<Color> {
    let word = text.trim().trim_start_matches('#');
    let lower = word.to_ascii_lowercase();
    if matches!(lower.as_str(), "transparent" | "background" | "none") {
        return Some(TRANSPARENT);
    }
    if let Ok(index) = NAMED.binary_search_by_key(&lower.as_str(), |(name, _)| *name) {
        return Some(Color::from_rgb(NAMED[index].1));
    }
    parse_digits(word)
}

fn parse_digits(word: &str) -> Option<Color> {
    if !word.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(word, 16).ok()?;
    match word.len() {
        1 => Some(Color::from_rgb(value * 0x111111)),
        3 => {
            let [red, green, blue] = [value >> 8, (value >> 4) & 15, value & 15];
            Some(Color::from_rgb(
                (red * 17) << 16 | (green * 17) << 8 | (blue * 17),
            ))
        }
        6 => Some(Color::from_rgb(value)),
        8 => Some(Color::from_rgb(value >> 8).with_alpha(value as u8)),
        _ => None,
    }
}

/// `#rrggbb`, or `#aarrggbb` when the colour is not opaque, as PlantUML's functions print it.
pub(crate) fn print(color: Color) -> String {
    let Color {
        red,
        green,
        blue,
        alpha,
    } = color;
    if alpha == 255 {
        return format!("#{red:02X}{green:02X}{blue:02X}");
    }
    format!("#{alpha:02x}{red:02x}{green:02x}{blue:02x}")
}

pub(crate) fn is_dark(color: Color) -> bool {
    let weighted =
        u32::from(color.red) * 299 + u32::from(color.green) * 587 + u32::from(color.blue) * 114;
    weighted < 128_000
}

pub(crate) fn reverse(color: Color) -> Color {
    Color {
        red: 255 - color.red,
        green: 255 - color.green,
        blue: 255 - color.blue,
        alpha: color.alpha,
    }
}

/// Scales the HSL lightness by `1 + percent / 100`; a negative `percent` darkens.
pub(crate) fn change_lightness(color: Color, percent: i64) -> Color {
    let (hue, saturation, lightness) = to_hsl(color);
    let factor = 1. + percent.clamp(-100, 100_000) as f64 / 100.;
    from_hsl(hue, saturation, (lightness * factor).clamp(0., 1.)).with_alpha(color.alpha)
}

/// Hue in degrees, saturation and lightness from 0 to 1.
fn to_hsl(color: Color) -> (f64, f64, f64) {
    let [red, green, blue] =
        [color.red, color.green, color.blue].map(|channel| f64::from(channel) / 255.);
    let (high, low) = (red.max(green).max(blue), red.min(green).min(blue));
    let (lightness, spread) = ((high + low) / 2., high - low);
    if spread == 0. {
        return (0., 0., lightness);
    }
    let hue = if high == red {
        (green - blue) / spread
    } else if high == green {
        (blue - red) / spread + 2.
    } else {
        (red - green) / spread + 4.
    };
    let saturation = spread / (1. - (2. * lightness - 1.).abs());
    ((hue * 60.).rem_euclid(360.), saturation, lightness)
}

/// The opaque colour of a hue in degrees and a saturation and lightness from 0 to 1.
pub(crate) fn from_hsl(hue: f64, saturation: f64, lightness: f64) -> Color {
    let chroma = (1. - (2. * lightness - 1.).abs()) * saturation;
    let sector = hue.rem_euclid(360.) / 60.;
    let second = chroma * (1. - (sector % 2. - 1.).abs());
    let (red, green, blue) = match sector as u8 {
        0 => (chroma, second, 0.),
        1 => (second, chroma, 0.),
        2 => (0., chroma, second),
        3 => (0., second, chroma),
        4 => (second, 0., chroma),
        _ => (chroma, 0., second),
    };
    let base = lightness - chroma / 2.;
    let [red, green, blue] =
        [red, green, blue].map(|channel| ((channel + base) * 255.).round().clamp(0., 255.) as u8);
    Color {
        red,
        green,
        blue,
        alpha: 255,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(text: &str) -> Option<Color> {
        parse(text, ColorScheme::Light)
    }

    #[test]
    fn should_keep_the_name_table_sorted_for_searching() {
        // given
        let names: Vec<_> = names().collect();
        // when
        let sorted = names.windows(2).all(|pair| pair[0] < pair[1]);
        // then
        assert!(sorted);
    }

    #[test]
    fn should_read_names_digits_and_alpha() {
        for (text, expected) in [
            ("LightBlue", Color::from_rgb(0xadd8e6)),
            ("#red", Color::from_rgb(0xff0000)),
            ("#8", Color::from_rgb(0x888888)),
            ("#abc", Color::from_rgb(0xaabbcc)),
            ("123456", Color::from_rgb(0x123456)),
            ("#12345680", Color::from_rgb(0x123456).with_alpha(0x80)),
            ("transparent", TRANSPARENT),
        ] {
            // given
            let text = text.to_owned();
            // when
            let color = light(&text);
            // then
            assert_eq!(color, Some(expected), "{text}");
        }
        assert_eq!(light("#12"), None);
        assert_eq!(light("nonsense"), None);
    }

    #[test]
    fn should_choose_the_half_of_an_automatic_colour() {
        // given
        let text = "#?white:black";
        // when
        let colors = [ColorScheme::Light, ColorScheme::Dark].map(|scheme| parse(text, scheme));
        // then
        assert_eq!(colors, [Some(Color::WHITE), Some(Color::BLACK)]);
    }

    #[test]
    fn should_read_gradients_in_four_directions() {
        for (text, start) in [
            ("#red|green", Point::new(0., 0.5)),
            ("#red-green", Point::new(0.5, 0.)),
            ("#red\\green", Point::new(0., 1.)),
            ("#ff0000/#008000", Point::new(0., 0.)),
        ] {
            // given
            let scheme = ColorScheme::Light;
            // when
            let brush = parse_brush(text, scheme);
            // then
            let Some(Brush::Linear(gradient)) = brush else {
                panic!("{text} is not a gradient");
            };
            assert_eq!(gradient.start, start, "{text}");
            assert_eq!(gradient.stops[1].color, Color::from_rgb(0x008000));
        }
    }

    #[test]
    fn should_change_lightness_and_keep_the_hue() {
        // given
        let color = Color::from_rgb(0x336699);
        // when
        let (lighter, darker) = (change_lightness(color, 20), change_lightness(color, -100));
        // then
        assert_eq!(lighter, Color::from_rgb(0x3d7ab8));
        assert_eq!(darker, Color::BLACK);
    }
}
