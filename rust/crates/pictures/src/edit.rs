//! Turns and crops a picture file, keeping its format, colours and camera details (Swift: ImageEditor.swift).

use crate::{Foreign, PictureError, readable};
use image::{
    AnimationDecoder, DynamicImage, ImageDecoder, ImageEncoder, ImageError, ImageFormat, ImageReader, ImageResult,
    codecs::{
        bmp::BmpEncoder, gif::GifDecoder, gif::GifEncoder, jpeg::JpegEncoder, png::PngDecoder, png::PngEncoder,
        tiff::TiffEncoder, webp::WebPDecoder, webp::WebPEncoder,
    },
    metadata::Orientation,
};
use model::picture::Crop;
use std::io::Cursor;

/// Good enough that nobody sees the difference.
const JPEG_QUALITY: u8 = 92;

pub struct Edited {
    pub bytes: Vec<u8>,
    /// Otherwise it is a PNG, which belongs next to the original.
    pub keeps_format: bool,
}

/// The colours and the camera's notes, which go into the new file as well.
struct Details {
    colors: Option<Vec<u8>>,
    camera: Option<Vec<u8>>,
}

/// The picture after some quarter turns clockwise, cut to a part of what that gives.
pub fn edit(path: &str, picture: &[u8], turns: u8, crop: Option<Crop>) -> Result<Edited, PictureError> {
    let format = image::guess_format(picture).ok();
    let kept = format.filter(|format| can_write(*format) && is_alone(picture, *format));
    let picture = match Foreign::detect(path) {
        Some(Foreign::Heic) => readable(path, picture)?,
        _ => picture.into(),
    };
    let result = change(&picture, turns, crop)
        .and_then(|(image, details)| write(image, details, kept.unwrap_or(ImageFormat::Png)));
    let bytes = result.map_err(|_| PictureError::Unchangeable)?;
    Ok(Edited { bytes, keeps_format: kept.is_some() })
}

fn change(picture: &[u8], turns: u8, crop: Option<Crop>) -> ImageResult<(DynamicImage, Details)> {
    let mut decoder = ImageReader::new(Cursor::new(picture)).with_guessed_format()?.into_decoder()?;
    // A camera stores a photo lying down with a note on how to hold it. That comes first, then the user's turns.
    let orientation = decoder.orientation()?;
    let mut details =
        Details { colors: decoder.icc_profile().unwrap_or(None), camera: decoder.exif_metadata().unwrap_or(None) };
    if let Some(camera) = &mut details.camera {
        let _ = Orientation::remove_from_exif_chunk(camera);
    }
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    let image = match turns % 4 {
        1 => image.rotate90(),
        2 => image.rotate180(),
        3 => image.rotate270(),
        _ => image,
    };
    let (x, y, width, height) = crop.unwrap_or(Crop::WHOLE).pixels((image.width(), image.height()));
    // A description of printing colours means nothing for the red, green and blue that come out here.
    let space: &[u8] = if image.color().has_color() { b"RGB " } else { b"GRAY" };
    details.colors = details.colors.filter(|colors| colors.get(16..20) == Some(space));
    Ok((image.crop_imm(x, y, width, height), details))
}

fn write(image: DynamicImage, details: Details, format: ImageFormat) -> ImageResult<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::new());
    match format {
        ImageFormat::Jpeg => with(details, JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY), &image)?,
        ImageFormat::WebP => with(details, WebPEncoder::new_lossless(&mut bytes), &image)?,
        ImageFormat::Bmp => with(details, BmpEncoder::new(&mut bytes), &image)?,
        ImageFormat::Tiff => with(details, TiffEncoder::new(&mut bytes), &image)?,
        // One picture never has more than its 256 colours, so none of them changes.
        ImageFormat::Gif => {
            let frame = image::Frame::new(image.into_rgba8());
            GifEncoder::new_with_speed(&mut bytes, 1).encode_frame(frame)?;
        }
        ImageFormat::Png => {
            // PNG has no fractions.
            let image = match image {
                DynamicImage::ImageRgb32F(_) => image.into_rgb16().into(),
                DynamicImage::ImageRgba32F(_) => image.into_rgba16().into(),
                image => image,
            };
            with(details, PngEncoder::new(&mut bytes), &image)?;
        }
        _ => return Err(ImageError::Unsupported(image::error::ImageFormatHint::Exact(format).into())),
    }
    Ok(bytes.into_inner())
}

/// Not every format has room for the details.
fn with(details: Details, mut encoder: impl ImageEncoder, image: &DynamicImage) -> ImageResult<()> {
    if let Some(colors) = details.colors {
        let _ = encoder.set_icc_profile(colors);
    }
    if let Some(camera) = details.camera {
        let _ = encoder.set_exif_metadata(camera);
    }
    image.write_with_encoder(encoder)
}

const fn can_write(format: ImageFormat) -> bool {
    use ImageFormat::{Bmp, Gif, Jpeg, Png, Tiff, WebP};
    matches!(format, Bmp | Gif | Jpeg | Png | Tiff | WebP)
}

/// An animation would lose all but its first picture, and a scan of several pages all but its first one.
fn is_alone(picture: &[u8], format: ImageFormat) -> bool {
    let file = || Cursor::new(picture);
    let is_moving = match format {
        ImageFormat::Gif => GifDecoder::new(file()).is_ok_and(|gif| gif.into_frames().take(2).count() > 1),
        ImageFormat::WebP => WebPDecoder::new(file()).is_ok_and(|webp| webp.has_animation()),
        ImageFormat::Png => PngDecoder::new(file()).is_ok_and(|png| png.is_apng().unwrap_or(false)),
        ImageFormat::Tiff => has_pages(picture).unwrap_or(true),
        _ => false,
    };
    !is_moving
}

/// Whether there is a second picture in a TIFF. `None` if this cannot be told.
fn has_pages(tiff: &[u8]) -> Option<bool> {
    let is_little = tiff.starts_with(b"II*\0");
    if !is_little && !tiff.starts_with(b"MM\0*") {
        return None;
    }
    let number = |at: usize, length: usize| {
        let bytes = tiff.get(at..at.checked_add(length)?)?.iter();
        let add = |sum: usize, byte: &u8| sum << 8 | usize::from(*byte);
        Some(if is_little { bytes.rev().fold(0, add) } else { bytes.fold(0, add) })
    };
    // A list of twelve bytes each, and then where the next list is.
    let list = number(4, 4)?;
    let entries = number(list, 2)?;
    Some(number(list + 2 + 12 * entries, 4)? != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};
    use model::pdf::Rect;

    /// Red, green and blue above, white, grey and black below.
    fn picture() -> DynamicImage {
        let colors = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255], [128, 128, 128], [0, 0, 0]];
        RgbaImage::from_fn(30, 20, |x, y| {
            let [r, g, b] = colors[(y / 10 * 3 + x / 10) as usize];
            Rgba([r, g, b, 255])
        })
        .into()
    }

    fn written(format: ImageFormat) -> Vec<u8> {
        let details = Details { colors: None, camera: None };
        write(picture(), details, format).unwrap()
    }

    fn color(bytes: &[u8], x: u32, y: u32) -> [u8; 3] {
        let [r, g, b] = image::load_from_memory(bytes).unwrap().into_rgb8().get_pixel(x, y).0;
        // JPEG is only nearly right.
        [r, g, b].map(|part| (f64::from(part) / 32.0).round() as u8)
    }

    #[test]
    fn every_format_is_turned_and_cropped_in_place() {
        use ImageFormat::{Bmp, Gif, Jpeg, Png, Tiff, WebP};
        for (format, name) in
            [(Bmp, "a.bmp"), (Gif, "a.gif"), (Jpeg, "a.jpg"), (Png, "a.png"), (Tiff, "a.tif"), (WebP, "a.webp")]
        {
            // Clockwise, white comes to the upper left. The right half has red, green and blue from top to bottom.
            let half = Crop(Rect { x: 0.5, y: 0.0, width: 0.5, height: 1.0 });
            let edited = edit(name, &written(format), 1, Some(half)).unwrap();
            assert!(edited.keeps_format, "{name}");
            assert_eq!(image::guess_format(&edited.bytes).unwrap(), format);
            let size = image::load_from_memory(&edited.bytes).unwrap();
            assert_eq!((size.width(), size.height()), (10, 30), "{name}");
            assert_eq!(color(&edited.bytes, 5, 4), [8, 0, 0], "{name}");
            assert_eq!(color(&edited.bytes, 5, 25), [0, 0, 8], "{name}");
        }
    }

    #[test]
    fn photos_keep_their_details_and_stand_upright_once() {
        // One entry: the picture has to be turned clockwise.
        let camera = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
        let mut colors = vec![0; 128];
        colors[16..20].copy_from_slice(b"RGB ");
        let details = Details { colors: Some(colors.clone()), camera: Some(camera) };
        let photo = write(picture(), details, ImageFormat::Jpeg).unwrap();

        let edited = edit("photo.jpg", &photo, 0, None).unwrap();
        let mut decoder =
            ImageReader::with_format(Cursor::new(&edited.bytes), ImageFormat::Jpeg).into_decoder().unwrap();
        assert_eq!(decoder.dimensions(), (20, 30));
        assert_eq!(decoder.orientation().unwrap(), Orientation::NoTransforms);
        assert_eq!(decoder.icc_profile().unwrap(), Some(colors));
        assert!(decoder.exif_metadata().unwrap().is_some());
        assert_eq!(color(&edited.bytes, 15, 4), [8, 0, 0]);
    }

    #[test]
    fn an_animation_stays_whole() {
        let mut gif = Vec::new();
        let frames = [picture(), picture().fliph()].map(|image| image::Frame::new(image.into_rgba8()));
        GifEncoder::new(&mut gif).encode_frames(frames).unwrap();
        let edited = edit("a.gif", &gif, 2, None).unwrap();
        assert!(!edited.keeps_format);
        assert_eq!(image::guess_format(&edited.bytes).unwrap(), ImageFormat::Png);
        assert!(matches!(edit("a.svg", b"<svg/>", 1, None), Err(PictureError::Unchangeable)));
    }
}
