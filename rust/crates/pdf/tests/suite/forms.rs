//! Filling in forms, and what their buttons do (Swift: PDFFormTests.swift).

use crate::support::{color_at, open};
use lopdf::{Dictionary, Document, Object, dictionary, text_string};
use model::pdf::{FieldKind, FieldOption, FieldValue, FormField, PdfEdit, TextAlign};
use pdf::PdfFile;

/// One page of 400 by 400 points with these fields on it.
fn form(fields: impl IntoIterator<Item = Dictionary>) -> PdfFile {
    let mut document = Document::with_version("1.7");
    let root = document.new_object_id();
    let widgets: Vec<Object> = fields
        .into_iter()
        .map(|mut field| {
            field.set("Type", "Annot");
            field.set("Subtype", "Widget");
            document.add_object(field).into()
        })
        .collect();
    let page = document.add_object(dictionary! {
        "Type" => "Page", "Parent" => root, "MediaBox" => vec![0.into(), 0.into(), 400.into(), 400.into()],
        "Annots" => widgets.clone(),
    });
    document.set_object(root, dictionary! { "Type" => "Pages", "Count" => 1, "Kids" => vec![page.into()] });
    let form = dictionary! { "Fields" => widgets, "DA" => Object::string_literal("/Helv 0 Tf 0 g"), "XFA" => vec![] };
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => root, "AcroForm" => form });
    document.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    open(bytes)
}

fn field(kind: &str, name: &str, rect: [i64; 4]) -> Dictionary {
    let rect: Vec<Object> = rect.map(Object::from).into();
    dictionary! { "FT" => kind, "T" => text_string(name), "Rect" => rect, "F" => 4 }
}

fn named(file: &PdfFile, name: &str) -> FormField {
    file.structure().fields.into_iter().find(|field| field.label == name).unwrap_or_else(|| panic!("no {name}"))
}

fn fill(file: &PdfFile, name: &str, value: FieldValue) -> PdfFile {
    let edit = PdfEdit::FillField { id: named(file, name).id, value };
    open(pdf::edit::apply(file, &edit, None).unwrap())
}

fn text_of(file: &PdfFile, name: &str) -> String {
    let FieldKind::Text { value, .. } = named(file, name).kind else { panic!("{name} is no text") };
    value
}

fn is_dark(file: &PdfFile, x: std::ops::Range<i32>, y: i32) -> bool {
    x.into_iter().any(|x| color_at(file, 0, f64::from(x), f64::from(y))[0] < 128)
}

#[test]
fn a_text_is_written_and_drawn() {
    let mut name = field("Tx", "name", [40, 200, 240, 230]);
    name.set("DA", Object::string_literal("/Helv 20 Tf 0 g"));
    name.set("Q", 2);
    name.set("MK", dictionary! { "BG" => vec![1.into(), 1.into(), 0.into()] });
    let file = form([name]);
    let empty = named(&file, "name");
    assert_eq!((empty.style.size, empty.style.align, empty.style.font.as_str()), (20.0, TextAlign::Right, "Helvetica"));
    assert!(!empty.is_drawn && !is_dark(&file, 180..238, 187));

    let filled = fill(&file, "name", FieldValue::Text("Ada Łoś".into()));
    assert_eq!(text_of(&filled, "name"), "Ada Łoś");
    assert!(named(&filled, "name").is_drawn);
    assert!(is_dark(&filled, 180..238, 187), "at the right edge");
    assert!(!is_dark(&filled, 42..120, 187), "and only there");
    assert_eq!(color_at(&filled, 0, 60.0, 187.0), [255, 255, 0], "the paper of the field");
    let document = Document::load_mem(filled.bytes()).unwrap();
    let form = document.catalog().unwrap().get(b"AcroForm").unwrap().as_dict().unwrap();
    assert!(!form.has(b"XFA"), "its old values would win in Adobe's programs");
}

#[test]
fn boxes_are_ticked_even_if_the_form_draws_no_tick() {
    let file = form([field("Btn", "agree", [40, 300, 70, 330])]);
    assert!(!is_dark(&file, 45..65, 90));
    let ticked = fill(&file, "agree", FieldValue::On(true));
    assert_eq!(named(&ticked, "agree").kind, FieldKind::Check { is_on: true });
    assert!(is_dark(&ticked, 45..65, 88));
    let cleared = fill(&ticked, "agree", FieldValue::On(false));
    assert_eq!(named(&cleared, "agree").kind, FieldKind::Check { is_on: false });
    assert!(!is_dark(&cleared, 45..65, 88));
}

#[test]
fn only_one_round_button_is_on() {
    let round = |y| {
        let mut round = field("Btn", "size", [40, y, 60, y + 20]);
        round.set("Ff", 1 << 15);
        round.set("TU", text_string(&format!("at {y}")));
        round
    };
    let file = form([round(300), round(200)]);
    let is_on = |file: &PdfFile, label| named(file, label).kind == FieldKind::Radio { is_on: true, can_be_off: true };
    let first = fill(&file, "at 300", FieldValue::On(true));
    assert!(is_on(&first, "at 300") && !is_on(&first, "at 200"));
    let second = fill(&first, "at 200", FieldValue::On(true));
    assert!(!is_on(&second, "at 300") && is_on(&second, "at 200"));
    assert!(is_dark(&second, 48..52, 190) && !is_dark(&second, 48..52, 90));
}

#[test]
fn choices_keep_what_the_file_calls_them() {
    let options = || vec![Object::Array(vec![text_string("de"), text_string("Germany")]), text_string("France")];
    let mut menu = field("Ch", "country", [40, 300, 240, 320]);
    menu.set("Ff", 1 << 17);
    menu.set("Opt", options());
    let mut list = field("Ch", "seen", [40, 200, 240, 260]);
    list.set("Ff", 1 << 21);
    list.set("Opt", options());
    let file = form([menu, list]);
    let FieldKind::Choice { options, chosen, is_menu: true, can_type: false, is_multiple: false } =
        named(&file, "country").kind
    else {
        panic!("a menu")
    };
    assert_eq!(options[0], FieldOption { value: "de".into(), label: "Germany".into() });
    assert!(chosen.is_empty());
    let filled = fill(&file, "country", FieldValue::Chosen(vec!["de".into()]));
    let filled = fill(&filled, "seen", FieldValue::Chosen(vec!["de".into(), "France".into()]));
    let chosen = |name| match named(&filled, name).kind {
        FieldKind::Choice { chosen, .. } => chosen,
        _ => panic!("{name}"),
    };
    assert_eq!((chosen("country"), chosen("seen")), (vec!["de".into()], vec!["de".into(), "France".into()]));
    let words = pdf::flatten::export(&filled).map(open).unwrap().text(0).unwrap();
    let words: Vec<_> = words.iter().map(|line| line.text()).collect();
    assert_eq!(words, ["Germany", "Germany", "France"]);
}

#[test]
fn long_texts_and_cells_stay_inside_their_field() {
    let mut long = field("Tx", "long", [40, 300, 140, 340]);
    long.set("Ff", 1 << 12);
    let mut cells = field("Tx", "cells", [40, 200, 240, 220]);
    cells.set("Ff", 1 << 24);
    cells.set("MaxLen", 10);
    let file = form([long, cells]);
    let file =
        fill(&file, "long", FieldValue::Text("So many words that they need more than one line\nand more".into()));
    let file = fill(&file, "cells", FieldValue::Text("lll".into()));
    let FieldKind::Text { max_length: Some(10), has_cells: true, .. } = named(&file, "cells").kind else {
        panic!("ten cells")
    };
    let middle = |cell: i32| 40 + cell * 20 + 10;
    for cell in 0..4 {
        assert_eq!(is_dark(&file, middle(cell) - 3..middle(cell) + 3, 190), cell < 3, "cell {cell}");
    }
    assert!((88..99).any(|y| is_dark(&file, 40..140, y)), "the last line fits as well");
    assert!(!(100..112).any(|y| is_dark(&file, 40..140, y)), "nothing below the field");
}

#[test]
fn a_button_empties_the_form() {
    let mut name = field("Tx", "name", [40, 300, 240, 320]);
    name.set("DV", text_string("Nobody"));
    let mut reset = field("Btn", "again", [40, 100, 100, 120]);
    reset.set("Ff", 1 << 16);
    reset.set("A", dictionary! { "S" => "ResetForm" });
    let file =
        form([name, field("Tx", "place", [40, 200, 240, 220]), field("Btn", "yes", [300, 300, 320, 320]), reset]);
    let filled = fill(&file, "name", FieldValue::Text("Ada".into()));
    let filled = fill(&filled, "place", FieldValue::Text("London".into()));
    let filled = fill(&filled, "yes", FieldValue::On(true));
    let empty = fill(&filled, "again", FieldValue::Pressed);
    assert_eq!((text_of(&empty, "name").as_str(), text_of(&empty, "place").as_str()), ("Nobody", ""));
    assert_eq!(named(&empty, "yes").kind, FieldKind::Check { is_on: false });
}

// MARK: Switches

/// A text field under a full-page picture on two pages, with a pair of switches for it.
fn calendar() -> PdfFile {
    let hex = |text: &str| {
        let units: String = text.encode_utf16().map(|unit| format!("{unit:04X}")).collect();
        format!("<FEFF{units}>")
    };
    let full = |part: &str| hex(&format!("Schalter für Feste.{part}"));
    let hide = |target: &str, hides: &str, next: &str| format!("<< /S /Hide /T {target} {hides} {next} >>");
    let last = hide(&format!("[{}]", full("Ein")), "/H false", "");
    let off = hide("(Feste)", "", &format!("/Next {}", hide(&full("Aus"), "/H true", &format!("/Next {last}"))));
    let both = format!("/Next [{} {}]", hide("9 0 R", "/H false", ""), hide(&full("Ein"), "/H true", ""));
    let on = hide("(Feste)", "/H false", &both);
    let button = "/Type /Annot /Subtype /Widget /FT /Btn /Ff 65536";
    let page = "/Type /Page /Parent 2 0 R /MediaBox [0 0 400 400]";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R 8 0 R] /DA (/Helv 0 Tf 0 g) >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into(),
        format!("<< {page} /Annots [5 0 R 7 0 R 9 0 R 10 0 R] >>"),
        format!("<< {page} /Annots [11 0 R] >>"),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Tag) /Rect [40 200 240 230] /F 4 /P 3 0 R >>".into(),
        "<< /T (Feste) /FT /Btn /Ff 65536 /Kids [7 0 R 11 0 R] >>".into(),
        format!("<< {button} /Parent 6 0 R /T (1) /Rect [20 20 380 300] /F 4 /P 3 0 R >>"),
        format!("<< /T {} /Kids [9 0 R 10 0 R] >>", hex("Schalter für Feste")),
        format!("<< {button} /Parent 8 0 R /T (Aus) /Rect [300 340 330 370] /F 4 /P 3 0 R /A {off} >>"),
        format!("<< {button} /Parent 8 0 R /T (Ein) /Rect [300 340 330 370] /F 36 /P 3 0 R /A {on} >>"),
        format!("<< {button} /Parent 6 0 R /T (2) /Rect [20 20 380 300] /F 4 /P 4 0 R >>"),
    ];
    let mut file = String::from("%PDF-1.7\n");
    let mut table = String::from("0000000000 65535 f \n");
    for (index, object) in objects.iter().enumerate() {
        table += &format!("{:010} 00000 n \n", file.len());
        file += &format!("{} 0 obj\n{object}\nendobj\n", index + 1);
    }
    let start = file.len();
    file += &format!("xref\n0 12\n{table}trailer\n<< /Size 12 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n");
    open(file.into_bytes())
}

/// Which of the objects can be seen.
fn shown(file: &PdfFile) -> Vec<u32> {
    let document = Document::load_mem(file.bytes()).unwrap();
    let is_shown =
        |id: &u32| document.get_dictionary((*id, 0)).unwrap().get(b"F").unwrap().as_i64().unwrap() & 0x22 == 0;
    [5, 7, 9, 10, 11].into_iter().filter(is_shown).collect()
}

#[test]
fn a_switch_shows_and_hides_its_layer_on_every_page() {
    let file = calendar();
    let labels = |file: &PdfFile| file.structure().fields.into_iter().map(|field| field.label).collect::<Vec<_>>();
    assert_eq!(labels(&file), ["Tag", "Schalter für Feste.Aus"], "a picture does nothing, and one switch is hidden");
    assert_eq!(shown(&file), [5, 7, 9, 11]);
    let off = fill(&file, "Schalter für Feste.Aus", FieldValue::Pressed);
    assert_eq!(shown(&off), [5, 10]);
    assert_eq!(labels(&off), ["Tag", "Schalter für Feste.Ein"]);
    let on = fill(&off, "Schalter für Feste.Ein", FieldValue::Pressed);
    assert_eq!(shown(&on), [5, 7, 9, 11]);
}

#[test]
fn a_field_under_a_picture_can_be_filled_in() {
    let file = fill(&calendar(), "Tag", FieldValue::Text("Zahnarzt".into()));
    assert_eq!(text_of(&file, "Tag"), "Zahnarzt");
    assert_eq!(shown(&file), [5, 7, 9, 11]);
}
