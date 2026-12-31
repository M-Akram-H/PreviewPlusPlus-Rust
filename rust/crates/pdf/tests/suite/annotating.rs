use crate::support::{color_at, document, edited, plain};
use lopdf::dictionary;
use model::pdf::{AnnotationShape, Figure, InkColor, MarkupStyle, PdfEdit, Point, Rect, Rgba, TextAlign, TextBoxStyle};
use std::sync::atomic::{AtomicUsize, Ordering};

fn add(page: usize, color: InkColor, shape: AnnotationShape) -> PdfEdit {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    PdfEdit::AddAnnotation { id: format!("new-{}", COUNT.fetch_add(1, Ordering::Relaxed)), page, color, shape }
}

fn update(id: &str, page: usize, shape: AnnotationShape) -> PdfEdit {
    PdfEdit::UpdateAnnotation { id: id.into(), page, color: InkColor::Blue, shape }
}

fn box_shape(figure: Figure) -> AnnotationShape {
    AnnotationShape::Figure {
        figure,
        start: Point { x: 60.0, y: 200.0 },
        end: Point { x: 160.0, y: 260.0 },
        width: 4.0,
    }
}

/// Nothing in it is as usual.
fn fancy_style() -> TextBoxStyle {
    let [r, g, b] = InkColor::Pink.rgb().map(f64::from);
    TextBoxStyle {
        font: "Times-Italic".into(),
        size: 14.5,
        color: Rgba::rgb(r, g, b),
        fill: Some(Rgba::rgb(0.0, 0.0, 1.0)),
        border: 2.0,
        is_dashed: true,
        border_color: Rgba::rgb(0.0, 1.0, 0.0),
        align: TextAlign::Center,
    }
}

fn assert_close(a: f64, b: f64) {
    assert!((a - b).abs() < 0.01, "{a} is not {b}");
}

/// Every shape must read back as it was written, on upright and on rotated pages.
#[test]
fn shapes_survive_saving() {
    let rect = Rect { x: 40.0, y: 300.0, width: 150.0, height: 60.0 };
    let shapes = [
        AnnotationShape::Markup { style: MarkupStyle::Highlight, lines: vec![rect], text: "words".into() },
        AnnotationShape::Markup { style: MarkupStyle::Strikethrough, lines: vec![rect, rect], text: "words".into() },
        AnnotationShape::Note { at: Point { x: 30.0, y: 30.0 }, text: "Prüfung: ∑ und\nzweite Zeile".into() },
        AnnotationShape::TextBox { rect, text: "In the box".into(), style: fancy_style() },
        AnnotationShape::Ink {
            strokes: vec![vec![Point { x: 10.0, y: 20.0 }, Point { x: 50.0, y: 90.0 }]],
            width: 3.0,
        },
        box_shape(Figure::Rectangle),
        box_shape(Figure::Ellipse),
        box_shape(Figure::Line),
        box_shape(Figure::Arrow),
    ];
    for rotation in [0, 90, 180, 270] {
        for shape in &shapes {
            let file = document(&["Page"], || dictionary! { "Rotate" => rotation });
            let file = edited(&file, add(0, InkColor::Pink, shape.clone()));
            let found = file.annotations().unwrap();
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].color, InkColor::Pink, "{shape:?}");
            assert_same(&found[0].shape, shape);
        }
    }
}

/// Equal up to the rounding of stored coordinates.
fn assert_same(a: &AnnotationShape, b: &AnnotationShape) {
    let numbers = |shape: &AnnotationShape| -> Vec<f64> {
        let text = format!("{shape:?}");
        text.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .filter_map(|part| part.parse().ok())
            .collect()
    };
    let words = |shape: &AnnotationShape| -> String {
        format!("{shape:?}").chars().filter(|c| !(c.is_ascii_digit() || *c == '.' || *c == '-')).collect()
    };
    assert_eq!(words(a), words(b));
    numbers(a).iter().zip(numbers(b)).for_each(|(a, b)| assert_close(*a, b));
}

#[test]
fn annotations_are_drawn_where_they_were_placed() {
    for rotation in [0, 90, 180, 270] {
        let file = document(&[""], || dictionary! { "Rotate" => rotation });
        let file = edited(&file, add(0, InkColor::Blue, box_shape(Figure::Rectangle)));
        let [r, _, b] = color_at(&file, 0, 60.0, 230.0);
        assert!(b > r + 100, "no blue edge at rotation {rotation}");
        assert_eq!(color_at(&file, 0, 110.0, 230.0), [255; 3], "the middle stays clear");
    }
}

#[test]
fn highlights_keep_text_readable() {
    let file = plain(&["Hello"]);
    let word = file.text(0).unwrap()[0].words[0].bounds;
    let darkest = |file: &pdf::PdfFile| {
        let image = file.render(0, pdf::RenderOptions { scale: 2.0, dark: false }).unwrap();
        image
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]))
            .min()
            .unwrap()
    };
    let shape = AnnotationShape::Markup { style: MarkupStyle::Highlight, lines: vec![word], text: "Hello".into() };
    let marked = edited(&file, add(0, InkColor::Yellow, shape));
    assert!(darkest(&marked) <= darkest(&file) + 10);
    let [r, _, b] = color_at(&marked, 0, word.x + 0.5, word.y + 1.0);
    assert!(r > b + 40, "the background is yellow");
}

#[test]
fn text_boxes_grow_to_fit() {
    let rect = Rect { x: 40.0, y: 40.0, width: 80.0, height: 10.0 };
    let shape =
        AnnotationShape::TextBox { rect, text: "several words that need lines".into(), style: TextBoxStyle::default() };
    let file = edited(&plain(&[""]), add(0, InkColor::Black, shape));
    assert!(file.annotations().unwrap()[0].bounds.height > 40.0);
}

#[test]
fn updates_and_removals_touch_only_their_target() {
    let file = edited(&plain(&["Page"]), add(0, InkColor::Green, box_shape(Figure::Ellipse)));
    let file = edited(&file, add(0, InkColor::Pink, box_shape(Figure::Line)));
    let [ellipse, line] = file.annotations().unwrap().try_into().unwrap();

    let moved = ellipse.shape.moved(100.0, 0.0);
    let file = edited(&file, update(&ellipse.id, 0, moved));
    let after = file.annotations().unwrap();
    assert_eq!(after[0].id, ellipse.id);
    assert_eq!(after[0].color, InkColor::Blue);
    assert_close(after[0].bounds.x, ellipse.bounds.x + 100.0);
    assert_eq!(after[1], line);

    let file = edited(&file, PdfEdit::RemoveAnnotations { ids: vec![ellipse.id] });
    assert_eq!(file.annotations().unwrap(), [line]);
}

#[test]
fn annotations_can_move_to_another_page() {
    let file = edited(&plain(&["One", "Two"]), add(0, InkColor::Green, box_shape(Figure::Ellipse)));
    let id = file.annotations().unwrap()[0].id.clone();
    let file = edited(&file, update(&id, 1, box_shape(Figure::Ellipse).moved(0.0, 50.0)));
    let after = file.annotations().unwrap();
    assert_eq!((after.len(), after[0].page, &after[0].id), (1, 1, &id));
    assert!(pdf::edit::apply(&file, &update(&id, 2, box_shape(Figure::Line)), None).is_err());
}

#[test]
fn several_changes_are_one() {
    let file = plain(&["Page"]);
    let edits = [Figure::Ellipse, Figure::Line].map(|figure| add(0, InkColor::Green, box_shape(figure)));
    let file = edited(&file, PdfEdit::Several { edits: edits.into() });
    let found = file.annotations().unwrap();
    assert_eq!(found.len(), 2);
    let remove = PdfEdit::RemoveAnnotations { ids: vec![found[0].id.clone()] };
    let file = edited(&file, PdfEdit::Several { edits: vec![remove, update(&found[1].id, 0, found[1].shape.clone())] });
    assert_eq!(file.annotations().unwrap().len(), 1);
    // Pages cannot change along with them.
    let edits = PdfEdit::Several { edits: vec![PdfEdit::DeletePages { pages: vec![0] }] };
    assert!(pdf::edit::apply(&file, &edits, None).is_err());
}

#[test]
fn text_boxes_look_as_they_were_styled() {
    let rect = Rect { x: 40.0, y: 100.0, width: 120.0, height: 60.0 };
    let style = TextBoxStyle { is_dashed: false, ..fancy_style() };
    let shape = AnnotationShape::TextBox { rect, text: "Text".into(), style };
    let file = edited(&plain(&[""]), add(0, InkColor::Black, shape));
    assert_eq!(color_at(&file, 0, 60.0, 150.0), [0, 0, 255], "the background");
    assert_eq!(color_at(&file, 0, 41.0, 130.0), [0, 255, 0], "the frame");
    assert_eq!(color_at(&file, 0, 38.0, 130.0), [255; 3], "nothing outside");
}

/// The words must still be words, in whatever font they are.
#[test]
fn text_in_boxes_becomes_real_text() {
    let rect = Rect { x: 40.0, y: 100.0, width: 300.0, height: 60.0 };
    let installed = fonts::Library::installed().list();
    let other = installed.iter().find(|font| font.family.starts_with("Noto Sans") || font.family == "DejaVu Sans");
    for font in ["Helvetica-Bold", "Courier"].into_iter().chain(other.map(|font| font.name.as_str())) {
        let style = TextBoxStyle { font: font.into(), ..TextBoxStyle::default() };
        let shape = AnnotationShape::TextBox { rect, text: "Größe office".into(), style };
        let file = edited(&plain(&[""]), add(0, InkColor::Black, shape));
        let flat = crate::support::open(pdf::flatten::export(&file).unwrap());
        assert_eq!(crate::support::page_texts(&flat)[0].trim(), "Größe office", "{font}");
        assert!(flat.annotations().unwrap().is_empty());
        let AnnotationShape::TextBox { style, .. } = &file.annotations().unwrap()[0].shape else { panic!() };
        assert_eq!(style.font, font);
    }
}

/// A text box as other programs leave it: the entries say one thing, and the page shows another.
fn foreign_box(rotation: i64) -> pdf::PdfFile {
    let file = plain(&[""]);
    let mut document = lopdf::Document::load_mem(file.bytes()).unwrap();
    let page = document.page_iter().next().unwrap();
    let font =
        document.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "ABCDEF+Times-Bold" });
    let drawing = "0.9 1 0.9 rg 0 0 120 40 re f q 2 0 0 2 0 0 cm 1 0 0 rg BT /Tx 9 Tf 1 0 0 1 2 6 Tm (Hello) Tj ET Q";
    let form = dictionary! {
        "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 120.into(), 40.into()],
        "Resources" => dictionary! { "Font" => dictionary! { "Tx" => font } },
    };
    let drawing = document.add_object(lopdf::Stream::new(form, drawing.as_bytes().to_vec()));
    let annotation = document.add_object(dictionary! {
        "Type" => "Annot", "Subtype" => "FreeText", "Contents" => lopdf::Object::string_literal("Hello"),
        "Rect" => vec![100.into(), 400.into(), 220.into(), 440.into()],
        "DA" => lopdf::Object::string_literal("/Helv 12 Tf 0 g"),
        "AP" => dictionary! { "N" => drawing },
        "T" => lopdf::Object::string_literal("Someone"),
    });
    let page = document.get_dictionary_mut(page).unwrap();
    page.set("Annots", vec![annotation.into()]);
    page.set("Rotate", rotation);
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    crate::support::open(bytes)
}

#[test]
fn boxes_of_other_programs_look_as_they_are_drawn() {
    let found = foreign_box(0).annotations().unwrap().remove(0);
    let AnnotationShape::TextBox { style, .. } = &found.shape else { panic!() };
    assert_eq!((style.font.as_str(), style.size, style.color), ("Times-Bold", 18.0, Rgba::rgb(1.0, 0.0, 0.0)));
    assert!(found.is_foreign);

    // What this app draws is known from its entries.
    let rect = Rect { x: 40.0, y: 40.0, width: 80.0, height: 30.0 };
    let shape = AnnotationShape::TextBox { rect, text: "Ours".into(), style: fancy_style() };
    assert!(!edited(&plain(&[""]), add(0, InkColor::Black, shape)).annotations().unwrap()[0].is_foreign);
}

#[test]
fn a_moved_box_keeps_its_look() {
    for rotation in [0, 90] {
        let file = foreign_box(rotation);
        let before = file.annotations().unwrap().remove(0);
        let corner = |bounds: Rect| (bounds.x + 3.0, bounds.y + 3.0);
        let paper = {
            let (x, y) = corner(before.bounds);
            color_at(&file, 0, x, y)
        };
        assert!(paper[1] > paper[0] + 10, "the box has green paper: {paper:?}");

        let moved = edited(&file, update(&before.id, 0, before.shape.moved(30.0, 50.0)));
        let after = moved.annotations().unwrap().remove(0);
        assert!(after.is_foreign);
        assert_eq!(after.id, before.id);
        assert_close(after.bounds.x, before.bounds.x + 30.0);
        assert_close(after.bounds.y, before.bounds.y + 50.0);
        let (x, y) = corner(after.bounds);
        assert_eq!(color_at(&moved, 0, x, y), paper);
        let (x, y) = corner(before.bounds);
        assert_eq!(color_at(&moved, 0, x, y), [255; 3]);

        // Other words are drawn anew, in the same letters.
        let AnnotationShape::TextBox { rect, style, .. } = after.shape else { panic!() };
        let shape = AnnotationShape::TextBox { rect, text: "Goodbye".into(), style: style.clone() };
        let written = edited(&moved, update(&after.id, 0, shape)).annotations().unwrap().remove(0);
        assert!(!written.is_foreign);
        assert!(matches!(written.shape, AnnotationShape::TextBox { style: now, .. } if now.is_same(&style)));
    }
}

#[test]
fn the_look_of_a_box_has_no_paper() {
    let file = foreign_box(0);
    let id = file.annotations().unwrap().remove(0).id;
    let light = file.annotation_look(&id, pdf::RenderOptions { scale: 2.0, dark: false }).unwrap();
    assert_eq!((light.width, light.height), (240, 80));
    assert_eq!(light.pixels[..4], [230, 255, 230, 255]);
    let dark = file.annotation_look(&id, pdf::RenderOptions { scale: 1.0, dark: true }).unwrap();
    assert!(dark.pixels[..3].iter().all(|part| *part < 100), "{:?}", &dark.pixels[..4]);

    let rect = Rect { x: 40.0, y: 40.0, width: 80.0, height: 30.0 };
    let shape = AnnotationShape::TextBox { rect, text: "Ours".into(), style: TextBoxStyle::default() };
    let file = edited(&plain(&["Page"]), add(0, InkColor::Black, shape));
    let id = file.annotations().unwrap().remove(0).id;
    let look = file.annotation_look(&id, pdf::RenderOptions { scale: 1.0, dark: false }).unwrap();
    assert_eq!(look.pixels[3], 0, "there is nothing in the corner");
    assert!(look.pixels.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 200), "there are words");
}
