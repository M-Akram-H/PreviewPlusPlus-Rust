//! How a field is meant to look: its paper, its frame and its letters.

use super::widget::{Widget, number};
use lopdf::{Dictionary, Document, Object};
use model::pdf::{Rgba, TextAlign};

const BLACK: Rgba = Rgba { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub paper: Option<Rgba>,
    pub frame: Option<Rgba>,
    /// How thick the frame is. Fields without a visible one still keep that distance.
    pub line: f64,
    /// Only a line below the words.
    pub is_underline: bool,
    pub font: String,
    /// 0 stands for whatever fits.
    pub size: f64,
    pub color: Rgba,
    pub align: TextAlign,
    /// The sign that ticks a box, in the letters of ZapfDingbats.
    pub tick: u8,
}

impl Look {
    pub fn of(document: &Document, widget: &Widget) -> Self {
        let own = |key: &[u8]| widget.dict(document).ok()?.get_deref(key, document).ok()?.as_dict().ok();
        let (marks, border) = (own(b"MK"), own(b"BS"));
        let colored = |key: &[u8]| color(&all_numbers(document, marks?, key));
        let width = border.and_then(|border| border.get_deref(b"W", document).ok()?.as_float().ok());
        let style = border.and_then(|border| border.get_deref(b"S", document).ok()?.as_name().ok());
        let form =
            document.catalog().ok().and_then(|catalog| catalog.get_deref(b"AcroForm", document).ok()?.as_dict().ok());
        let words = widget.entry(document, b"DA").or_else(|| form?.get_deref(b"DA", document).ok());
        let words = words.and_then(|words| words.as_str().ok()).map(String::from_utf8_lossy).unwrap_or_default();
        let Words { font, size, color } = Words::of(&words);
        let align = match widget.entry(document, b"Q").and_then(|align| align.as_i64().ok()) {
            Some(1) => TextAlign::Center,
            Some(2) => TextAlign::Right,
            _ => TextAlign::Left,
        };
        let tick = marks.and_then(|marks| marks.get_deref(b"CA", document).ok()?.as_str().ok()?.first().copied());
        Self {
            paper: colored(b"BG"),
            frame: colored(b"BC"),
            line: width.map_or(1.0, f64::from).clamp(0.0, 20.0),
            is_underline: style == Some(b"U"),
            font: font_name(document, widget, form, &font),
            size,
            color,
            align,
            tick: tick.unwrap_or(b'4'),
        }
    }
}

/// The instructions that come before the words, such as `/Helv 12 Tf 0 g`.
struct Words {
    font: String,
    size: f64,
    color: Rgba,
}

impl Words {
    fn of(operators: &str) -> Self {
        let mut words = Self { font: String::new(), size: 0.0, color: BLACK };
        let mut before: Vec<&str> = Vec::new();
        for part in operators.split_whitespace() {
            let numbers = || before.iter().filter_map(|part| part.parse().ok()).collect::<Vec<f64>>();
            match part {
                "Tf" => {
                    if let [.., font, size] = before[..] {
                        words.font = font.trim_start_matches('/').to_owned();
                        words.size = size.parse::<f64>().unwrap_or_default().max(0.0);
                    }
                }
                "g" | "rg" | "k" => words.color = color(&numbers()).unwrap_or(BLACK),
                _ => {
                    before.push(part);
                    continue;
                }
            }
            before.clear();
        }
        words
    }
}

/// Forms call their fonts what they like. This is the name of the font behind it.
fn font_name(document: &Document, widget: &Widget, form: Option<&Dictionary>, name: &str) -> String {
    let fonts = |resources: &Dictionary| {
        let fonts = resources.get_deref(b"Font", document).ok()?.as_dict().ok()?;
        let font = fonts.get_deref(name.as_bytes(), document).ok()?.as_dict().ok()?;
        Some(String::from_utf8_lossy(font.get_deref(b"BaseFont", document).ok()?.as_name().ok()?).into_owned())
    };
    let shared = || fonts(form?.get_deref(b"DR", document).ok()?.as_dict().ok()?);
    let own = || {
        let looks = widget.dict(document).ok()?.get_deref(b"AP", document).ok()?.as_dict().ok()?;
        fonts(
            looks
                .get_deref(b"N", document)
                .ok()?
                .as_stream()
                .ok()?
                .dict
                .get_deref(b"Resources", document)
                .ok()?
                .as_dict()
                .ok()?,
        )
    };
    let found = shared().or_else(own).unwrap_or_else(|| match name {
        "" | "Helv" | "HeBo" => if name == "HeBo" { "Helvetica-Bold" } else { "Helvetica" }.to_owned(),
        "TiRo" => "Times-Roman".to_owned(),
        "Cour" => "Courier".to_owned(),
        other => other.to_owned(),
    });
    // Six letters in front say that only a part of the font is in the file.
    match found.split_once('+') {
        Some((mark, name)) if mark.len() == 6 => name.to_owned(),
        _ => found,
    }
}

/// Gray, red-green-blue or printing colours, whichever number of parts there is.
fn color(parts: &[f64]) -> Option<Rgba> {
    let (r, g, b) = match *parts {
        [gray] => (gray, gray, gray),
        [r, g, b] => (r, g, b),
        [c, m, y, k] => ((1.0 - c) * (1.0 - k), (1.0 - m) * (1.0 - k), (1.0 - y) * (1.0 - k)),
        _ => return None,
    };
    let [r, g, b] = [r, g, b].map(|part| part.clamp(0.0, 1.0));
    Some(Rgba { r, g, b, a: 1.0 })
}

fn all_numbers(document: &Document, dict: &Dictionary, key: &[u8]) -> Vec<f64> {
    let list = dict.get_deref(key, document).and_then(Object::as_array);
    let number = |value: &Object| Some(document.dereference(value).ok()?.1.as_float().ok()?.into());
    list.map(|list| list.iter().filter_map(number).collect()).unwrap_or_default()
}

/// The first line of a list that shows.
pub fn first_row(document: &Document, widget: &Widget) -> usize {
    let field = document.get_dictionary(widget.field).map(|field| number(document, field, b"TI"));
    field.ok().and_then(|row| usize::try_from(row).ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_instructions_for_words_are_understood() {
        let Words { font, size, color } = Words::of("0.5 g /Helv 12.5 Tf 1 0 0 rg");
        assert_eq!((font.as_str(), size), ("Helv", 12.5));
        assert_eq!(color, Rgba { r: 1.0, g: 0.0, b: 0.0, a: 1.0 });
        let Words { font, size, color } = Words::of("0 0 0 1 k /ABC 0 Tf");
        assert_eq!((font.as_str(), size, color), ("ABC", 0.0, BLACK));
        assert_eq!(Words::of("nonsense Tf").size, 0.0);
    }
}
