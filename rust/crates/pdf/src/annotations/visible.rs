//! What a text box of another program looks like on the page (Swift: TextBoxVisibleStyle.swift).
//!
//! Many programs draw the words in another font, size or colour than the entries of the box say. What is drawn
//! is what everybody sees, so that is how the box goes on when it is changed here.

use fonts::{Library, Standard};
use lopdf::{Dictionary, Document, Object, Stream, content::Content};
use model::pdf::{Rgba, TextBoxStyle};

/// The names of fonts that this app puts into a PDF begin like this.
pub const OWN_FONTS: &str = "PREVPP+";
/// Nearer colours are the same one, written another way.
const SAME: f64 = 0.004;

/// The first words of a drawing.
#[derive(Debug, PartialEq)]
pub struct Visible {
    font: Option<String>,
    size: f64,
    /// `None` for colours that this does not understand.
    color: Option<Rgba>,
}

impl Visible {
    /// `None` for boxes of this app, whose entries are right, and for those without words.
    pub fn of(document: &Document, annotation: &Dictionary) -> Option<Self> {
        let drawing = drawing(document, annotation)?;
        let resources = drawing.dict.get_deref(b"Resources", document).ok()?.as_dict().ok()?;
        let operators = Content::decode(&drawing.get_plain_content().ok()?).ok()?;
        let mut reader = Reader { document, resources, state: State::default(), saved: Vec::new(), text: Matrix::ONE };
        let (visible, is_own) = operators.operations.iter().find_map(|op| reader.read(&op.operator, &op.operands))?;
        (!is_own).then_some(visible)
    }

    pub fn adopt_into(self, style: &mut TextBoxStyle) {
        if let Some(font) = self.font.filter(|font| *font != style.font)
            && (Standard::named(&font).is_some() || Library::installed().knows(&font))
        {
            style.font = Standard::named(&font).map_or(font, |font| font.name().to_owned());
        }
        if (self.size - style.size).abs() > 0.05 {
            style.size = TextBoxStyle::valid_size(self.size);
        }
        if let Some(color) = self.color.filter(|color| !color.is_like(style.color, SAME)) {
            style.color = color;
        }
    }
}

/// What the page shows for an annotation.
pub fn drawing<'a>(document: &'a Document, annotation: &'a Dictionary) -> Option<&'a Stream> {
    let looks = annotation.get_deref(b"AP", document).ok()?.as_dict().ok()?;
    looks.get_deref(b"N", document).ok()?.as_stream().ok()
}

/// The six numbers with which PDFs move, turn and stretch things.
#[derive(Clone, Copy, Debug)]
struct Matrix([f64; 6]);

impl Matrix {
    const ONE: Self = Self([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    fn of(numbers: &[f64]) -> Option<Self> {
        numbers.try_into().ok().map(Self)
    }

    /// First this one, then the other.
    fn then(self, Self([a, b, c, d, e, f]): Self) -> Self {
        let along = |x: f64, y: f64| (x * a + y * c, x * b + y * d);
        let [m0, m1, m2, m3, m4, m5] = self.0;
        let ((r0, r1), (r2, r3), (r4, r5)) = (along(m0, m1), along(m2, m3), along(m4, m5));
        Self([r0, r1, r2, r3, r4 + e, r5 + f])
    }

    /// How much larger it makes an area.
    fn area(self) -> f64 {
        let [a, b, c, d, ..] = self.0;
        (a * d - b * c).abs()
    }
}

#[derive(Clone, Debug)]
struct State {
    /// From the drawing to the space around it.
    place: Matrix,
    /// How many numbers make a colour, for the operators that do not say it themselves.
    parts: usize,
    color: Option<Rgba>,
    font: Option<String>,
    size: f64,
}

impl Default for State {
    fn default() -> Self {
        Self { place: Matrix::ONE, parts: 1, color: Some(Rgba::BLACK), font: None, size: 0.0 }
    }
}

struct Reader<'a> {
    document: &'a Document,
    resources: &'a Dictionary,
    state: State,
    saved: Vec<State>,
    text: Matrix,
}

impl Reader<'_> {
    /// Follows one operator. The first one that draws words gives the answer, and says whether they are this app's.
    fn read(&mut self, operator: &str, operands: &[Object]) -> Option<(Visible, bool)> {
        let numbers = || operands.iter().filter_map(|part| Some(f64::from(part.as_float().ok()?))).collect::<Vec<_>>();
        let name = || operands.iter().rev().find_map(|part| part.as_name().ok());
        match operator {
            "q" => self.saved.push(self.state.clone()),
            "Q" => self.state = self.saved.pop().unwrap_or_default(),
            "cm" => self.state.place = Matrix::of(&numbers())?.then(self.state.place),
            "BT" => self.text = Matrix::ONE,
            "Tm" => self.text = Matrix::of(&numbers())?,
            "Tf" => {
                self.state.size = numbers().first().copied().unwrap_or_default();
                self.state.font = self.base_font(name()?);
            }
            "g" | "rg" | "k" => self.state.color = color(&numbers()),
            "cs" => self.state.parts = self.parts_of(name()?).unwrap_or_default(),
            "sc" | "scn" => self.state.color = color(&numbers()).filter(|_| numbers().len() == self.state.parts),
            "Tj" | "TJ" | "'" | "\"" => return self.words(),
            _ => {}
        }
        None
    }

    fn words(&self) -> Option<(Visible, bool)> {
        let size = self.state.size.abs() * self.text.then(self.state.place).area().sqrt();
        if !size.is_finite() || size <= 0.0 {
            return None;
        }
        let font = self.state.font.clone().unwrap_or_default();
        // This app draws from the top down, and turns its letters back upright.
        let is_flipped = self.text.0[..4] == [1.0, 0.0, 0.0, -1.0];
        let is_own = is_flipped && (font.starts_with(OWN_FONTS) || Standard::named(&font).is_some());
        // Six letters and a plus in front mean that only a part of the font is in the file.
        let font = font.rsplit('+').next().filter(|font| !font.is_empty()).map(str::to_owned);
        Some((Visible { font, size, color: self.state.color }, is_own))
    }

    fn resource(&self, kind: &[u8], name: &[u8]) -> Option<&Object> {
        self.resources.get_deref(kind, self.document).ok()?.as_dict().ok()?.get_deref(name, self.document).ok()
    }

    fn base_font(&self, name: &[u8]) -> Option<String> {
        let font = self.resource(b"Font", name)?.as_dict().ok()?;
        let base = font.get_deref(b"BaseFont", self.document).ok()?.as_name().ok()?;
        Some(String::from_utf8_lossy(base).into_owned())
    }

    fn parts_of(&self, space: &[u8]) -> Option<usize> {
        match space {
            b"DeviceGray" => return Some(1),
            b"DeviceRGB" => return Some(3),
            b"DeviceCMYK" => return Some(4),
            _ => {}
        }
        let space = self.resource(b"ColorSpace", space)?.as_array().ok()?;
        let (b"ICCBased", profile) = (space.first()?.as_name().ok()?, space.get(1)?) else { return None };
        let profile = self.document.dereference(profile).ok()?.1.as_stream().ok()?;
        usize::try_from(profile.dict.get_deref(b"N", self.document).ok()?.as_i64().ok()?).ok()
    }
}

/// Grey, red-green-blue or the four inks of a printer.
pub fn color(parts: &[f64]) -> Option<Rgba> {
    match *parts {
        [gray] => Some(Rgba::rgb(gray, gray, gray)),
        [r, g, b] => Some(Rgba::rgb(r, g, b)),
        [c, m, y, k] => Some(Rgba::rgb((1.0 - c) * (1.0 - k), (1.0 - m) * (1.0 - k), (1.0 - y) * (1.0 - k))),
        _ => None,
    }
}
