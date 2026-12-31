//! Rich text, and pictures that browsers do not know.

use crate::support::TestApp;
use axum::http::{StatusCode, header};
use model::{
    document::DocumentKind,
    file::{FileOperation, SaveText, TextFile},
    pdf::Rect,
    picture::{Crop, PictureEdit, PictureSaved, PictureState},
    search::{Place, SearchStage},
};

const RICH: &str =
    r"{\rtf1\ansi{\fonttbl{\f0 Helvetica;}}{\colortbl;\red255\green0\blue0;}\f0\b Hello\b0\par \cf1 world}";

#[tokio::test]
async fn rich_text_is_searched_as_people_read_it() {
    let app = TestApp::start().await;
    app.write("New.rtf", RICH);
    let rich = SearchStage::Texts(DocumentKind::Rtf);
    let found = app.find("world", rich.clone()).await;
    assert_eq!((found.hits[0].place, found.hits[0].range.clone()), (Some(Place::Line(1)), 6..11));
    assert!(app.find("fonttbl", rich).await.hits.is_empty());
}

#[tokio::test]
async fn rich_text_is_made_and_saved_as_its_source() {
    let app = TestApp::start().await;
    let create = FileOperation::CreateFile { parent: String::new(), name: "New.rtf".to_owned() };
    assert_eq!(app.post(&app.at("files"), &create).await.status, StatusCode::OK);
    let file: TextFile = app.get(&app.at("text?path=New.rtf")).await.json();
    assert_eq!(rtf::read(&file.text).unwrap().text, "");

    let save = SaveText { text: RICH.to_owned(), base: Some(file.version) };
    assert_eq!(app.put(&app.at("text?path=New.rtf"), &save).await.status, StatusCode::OK);
    assert_eq!(std::fs::read_to_string(app.documents.join("New.rtf")).unwrap(), RICH);
}

#[tokio::test]
async fn code_is_called_what_was_typed() {
    let app = TestApp::start().await;
    for (name, made) in
        [("main.py", "main.py"), ("Makefile", "Makefile"), ("odd.xyz", "odd.xyz"), ("Plan 2.5", "Plan 2.5.md")]
    {
        let create = FileOperation::CreateFile { parent: String::new(), name: name.to_owned() };
        assert_eq!(app.post(&app.at("files"), &create).await.status, StatusCode::OK, "{name}");
        assert!(app.documents.join(made).is_file(), "{made}");
    }
}

#[tokio::test]
async fn old_text_stays_as_it_is_written() {
    let app = TestApp::start().await;
    std::fs::write(app.documents.join("old.ini"), b"name=gr\xfcn\r\n").unwrap();
    let file: TextFile = app.get(&app.at("text?path=old.ini")).await.json();
    assert_eq!(file.text, "name=grün\r\n");
    let save = SaveText { text: "name=blaß\r\n".to_owned(), base: Some(file.version) };
    assert_eq!(app.put(&app.at("text?path=old.ini"), &save).await.status, StatusCode::OK);
    assert_eq!(std::fs::read(app.documents.join("old.ini")).unwrap(), b"name=bla\xdf\r\n");

    std::fs::write(app.documents.join("program"), b"\x7fELF\0\0").unwrap();
    assert_eq!(app.get(&app.at("text?path=program")).await.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn scans_are_shown_as_pictures_that_browsers_know() {
    let app = TestApp::start().await;
    let mut tiff = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(3, 2, image::Rgb([9, 9, 9])).write_to(&mut tiff, image::ImageFormat::Tiff).unwrap();
    std::fs::write(app.documents.join("Scan.tiff"), tiff.get_ref()).unwrap();

    let shown = app.get(&app.at("raw?path=Scan.tiff")).await;
    assert_eq!(shown.header(header::CONTENT_TYPE), "image/png");
    assert!(shown.body.starts_with(b"\x89PNG"));
    let file = app.get(&app.at("raw?path=Scan.tiff&download=true")).await;
    assert_eq!((file.header(header::CONTENT_TYPE), &file.body[..]), ("image/tiff", &tiff.get_ref()[..]));

    app.write("Broken.tiff", "nothing");
    assert_eq!(app.get(&app.at("raw?path=Broken.tiff")).await.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn pictures_are_turned_and_cropped_and_brought_back() {
    let app = TestApp::start().await;
    let picture = |format, name: &str| {
        let mut bytes = std::io::Cursor::new(Vec::new());
        let half = image::RgbaImage::from_fn(6, 2, |x, _| image::Rgba([if x < 3 { 0 } else { 255 }, 0, 0, 255]));
        image::DynamicImage::from(half).into_rgb8().write_to(&mut bytes, format).unwrap();
        app.write(name, bytes.get_ref());
    };
    let size = |name: &str| image::image_dimensions(app.documents.join(name)).unwrap();
    picture(image::ImageFormat::Png, "in/a.png");
    let at = |what: &str| app.at(&format!("picture/{what}?path=in/a.png"));
    let before: PictureState = app.get(&at("state")).await.json();

    let crop = Some(Crop(Rect { x: 0.0, y: 0.5, width: 1.0, height: 0.5 }));
    let edit = PictureEdit { base: before.version.clone(), turns: 1, crop };
    let PictureSaved::InPlace(edited) = app.post(&at("edit"), &edit).await.json() else { panic!("a copy") };
    assert!(size("in/a.png") == (2, 3) && edited.can_undo && !edited.can_redo);
    assert_eq!(app.post(&at("edit"), &edit).await.status, StatusCode::CONFLICT);
    let undone: PictureState = app.post(&at("undo"), &edited.version).await.json();
    assert!(size("in/a.png") == (6, 2) && undone.version == before.version && undone.can_redo);
    let redone: PictureState = app.post(&at("redo"), &undone.version).await.json();
    assert_eq!(redone, edited);

    app.write("b.svg", "<svg xmlns='http://www.w3.org/2000/svg'/>");
    let state: PictureState = app.get(&app.at("picture/state?path=b.svg")).await.json();
    let edit = PictureEdit { base: state.version, turns: 1, crop: None };
    let refused = app.post(&app.at("picture/edit?path=b.svg"), &edit).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
}
