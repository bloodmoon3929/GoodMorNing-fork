//! Upload rules shared by stickers, polaroids and notebook attachments
//! (same limits as the Python API): at most 24 MP, EXIF orientation
//! applied, RGBA, shrunk to fit 1600×1600, at least 32 px on each side.
//! Sticker photos must be still PNGs. GIF polaroids keep their animation
//! within 1600 px and 120 frames. GLB models are checked by their header.

use std::io::Cursor;

use image::codecs::gif::GifDecoder;
use image::codecs::png::PngDecoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};

use crate::constant::{ErrorMessage, GIF_SIGNATURES, GLB_SIGNATURE, Limit};

/// The upload as a normalised RGBA image, or the message explaining why not.
pub fn normalizeImage(imageBytes: &[u8], stillPngOnly: bool) -> Result<RgbaImage, ErrorMessage> {
    let imageFormat = image::guess_format(imageBytes).map_err(|_| ErrorMessage::PhotoUnreadable)?;
    if stillPngOnly {
        checkStillPng(imageBytes, imageFormat)?;
    }
    let decodedImage = decodeWithinPixelLimit(imageBytes, imageFormat)?;
    let fittedImage = fitLongestSide(decodedImage.to_rgba8());
    if fittedImage.width().min(fittedImage.height()) < Limit::PhotoShortestSide.getValue() as u32 {
        return Err(ErrorMessage::PhotoTooSmall);
    }
    Ok(fittedImage)
}

pub fn encodePng(rgbaImage: &RgbaImage) -> std::io::Result<Vec<u8>> {
    let mut pngBytes = Cursor::new(Vec::new());
    rgbaImage.write_to(&mut pngBytes, ImageFormat::Png).map_err(std::io::Error::other)?;
    Ok(pngBytes.into_inner())
}

pub fn isGif(uploadBytes: &[u8]) -> bool {
    GIF_SIGNATURES.iter().any(|signature| uploadBytes.starts_with(signature))
}

/// An animated polaroid must stay within 1600 px and 120 frames.
pub fn checkGifAnimation(gifBytes: &[u8]) -> Result<(), ErrorMessage> {
    let gifDecoder = GifDecoder::new(Cursor::new(gifBytes)).map_err(|_| ErrorMessage::PhotoUnreadable)?;
    let (width, height) = gifDecoder.dimensions();
    let longestSide = Limit::PhotoLongestSide.getValue() as u32;
    if width.max(height) > longestSide {
        return Err(ErrorMessage::GifTooLarge);
    }
    let frameLimit = Limit::GifFrames.getCount();
    let frameCount = gifDecoder.into_frames().take(frameLimit + 1).try_fold(0usize, |count, frame| frame.map(|_| count + 1));
    match frameCount {
        Ok(count) if count > frameLimit => Err(ErrorMessage::GifTooLarge),
        Ok(_) => Ok(()),
        Err(_) => Err(ErrorMessage::PhotoUnreadable),
    }
}

pub fn isGlb(uploadBytes: &[u8]) -> bool {
    uploadBytes.starts_with(GLB_SIGNATURE)
}

/// A binary glTF: version 2 and a declared length equal to the file size.
pub fn isValidGlb(glbBytes: &[u8]) -> bool {
    if glbBytes.len() < Limit::GlbHeaderBytes.getCount() || !isGlb(glbBytes) {
        return false;
    }
    let glbVersion = readLittleEndianWord(glbBytes, 4);
    let declaredLength = readLittleEndianWord(glbBytes, 8);
    i64::from(glbVersion) == Limit::GlbVersion.getValue() && declaredLength as usize == glbBytes.len()
}

fn readLittleEndianWord(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
}

fn checkStillPng(imageBytes: &[u8], imageFormat: ImageFormat) -> Result<(), ErrorMessage> {
    if imageFormat != ImageFormat::Png {
        return Err(ErrorMessage::StickerNeedsStillPng);
    }
    let pngDecoder = PngDecoder::new(Cursor::new(imageBytes)).map_err(|_| ErrorMessage::PhotoUnreadable)?;
    match pngDecoder.is_apng() {
        Ok(false) => Ok(()),
        Ok(true) => Err(ErrorMessage::StickerNeedsStillPng),
        Err(_) => Err(ErrorMessage::PhotoUnreadable),
    }
}

/// Checks the size before decoding, then applies the EXIF orientation.
fn decodeWithinPixelLimit(imageBytes: &[u8], imageFormat: ImageFormat) -> Result<DynamicImage, ErrorMessage> {
    let mut imageDecoder = ImageReader::with_format(Cursor::new(imageBytes), imageFormat)
        .into_decoder().map_err(|_| ErrorMessage::PhotoUnreadable)?;
    let (width, height) = imageDecoder.dimensions();
    if u64::from(width) * u64::from(height) > Limit::PhotoPixels.getValue() as u64 {
        return Err(ErrorMessage::PhotoTooManyPixels);
    }
    let orientation = imageDecoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut decodedImage = DynamicImage::from_decoder(imageDecoder).map_err(|_| ErrorMessage::PhotoUnreadable)?;
    decodedImage.apply_orientation(orientation);
    Ok(decodedImage)
}

/// Shrinks (never enlarges) so the longest side is at most 1600 px.
fn fitLongestSide(rgbaImage: RgbaImage) -> RgbaImage {
    let longestLimit = Limit::PhotoLongestSide.getValue() as f64;
    let (width, height) = rgbaImage.dimensions();
    let scale = longestLimit / f64::from(width.max(height));
    if scale >= 1.0 {
        return rgbaImage;
    }
    let scaledWidth = ((f64::from(width) * scale).round() as u32).max(1);
    let scaledHeight = ((f64::from(height) * scale).round() as u32).max(1);
    image::imageops::resize(&rgbaImage, scaledWidth, scaledHeight, FilterType::Lanczos3)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn makePng(width: u32, height: u32) -> Vec<u8> {
        encodePng(&RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 255]))).unwrap()
    }

    fn makeEncoded(width: u32, height: u32, imageFormat: ImageFormat) -> Vec<u8> {
        let rgbImage = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(width, height, image::Rgb([200, 10, 10])));
        let mut encodedBytes = Cursor::new(Vec::new());
        rgbImage.write_to(&mut encodedBytes, imageFormat).unwrap();
        encodedBytes.into_inner()
    }

    #[test]
    fn largePhotoIsShrunkToFitAndKeepsAspect() {
        let fitted = normalizeImage(&makePng(3200, 800), true).unwrap();
        assert_eq!(fitted.dimensions(), (1600, 400));
        let untouched = normalizeImage(&makePng(640, 480), false).unwrap();
        assert_eq!(untouched.dimensions(), (640, 480));
    }

    #[test]
    fn tinyOrUnreadablePhotosAreRejected() {
        assert_eq!(normalizeImage(&makePng(31, 200), false), Err(ErrorMessage::PhotoTooSmall));
        assert_eq!(normalizeImage(&makePng(6400, 100), false), Err(ErrorMessage::PhotoTooSmall));
        assert_eq!(normalizeImage(b"not an image at all", false), Err(ErrorMessage::PhotoUnreadable));
    }

    #[test]
    fn stickersAcceptOnlyStillPng() {
        let jpegBytes = makeEncoded(64, 64, ImageFormat::Jpeg);
        assert_eq!(normalizeImage(&jpegBytes, true), Err(ErrorMessage::StickerNeedsStillPng));
        assert_eq!(normalizeImage(&jpegBytes, false).unwrap().dimensions(), (64, 64));
    }

    #[test]
    fn oversizedPixelCountIsRejectedBeforeDecoding() {
        let hugeBytes = makePng(6000, 4001);
        assert_eq!(normalizeImage(&hugeBytes, false), Err(ErrorMessage::PhotoTooManyPixels));
    }

    #[test]
    fn gifFramesAndSizeAreChecked() {
        let gifBytes = makeEncoded(40, 40, ImageFormat::Gif);
        assert!(isGif(&gifBytes));
        assert_eq!(checkGifAnimation(&gifBytes), Ok(()));
        assert_eq!(checkGifAnimation(&makeEncoded(1700, 40, ImageFormat::Gif)), Err(ErrorMessage::GifTooLarge));
        assert!(!isGif(&makePng(40, 40)));
    }

    #[test]
    fn glbHeaderMustMatchVersionAndLength() {
        let mut glbBytes = b"glTF".to_vec();
        glbBytes.extend(2u32.to_le_bytes());
        glbBytes.extend(24u32.to_le_bytes());
        glbBytes.extend([0u8; 12]);
        assert!(isValidGlb(&glbBytes));
        glbBytes[4] = 1;
        assert!(!isValidGlb(&glbBytes));
        assert!(!isValidGlb(b"glTF\x02\x00\x00\x00"));
        assert!(isGlb(b"glTF\x02\x00\x00\x00"));
    }
}
