//! Pure profile rules, as the Python API's `accounts.py`: the nickname
//! (NFKC, 2–20 letters, digits, spaces and `._-`) and the avatar (a still
//! JPEG/PNG/WebP of at most 2 MB and 12 MP, stored as a 256×256 JPEG on
//! white).

use std::io::Cursor;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngDecoder;
use image::codecs::webp::WebPDecoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Rgb, RgbImage, RgbaImage};
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

use crate::constant::{AccountLimit, AccountText, ErrorMessage};
use crate::model::ProfileForm;

/// The NFKC, trimmed nickname, or why it is not allowed.
pub fn normalizeNickname(rawNickname: &str) -> Result<String, ErrorMessage> {
    let rawLength = rawNickname.chars().count() as i64;
    if rawLength < AccountLimit::NicknameShortest.getValue() || rawLength > AccountLimit::NicknameRawLongest.getValue() {
        return Err(ErrorMessage::InputInvalid);
    }
    let nickname: String = rawNickname.nfkc().collect::<String>().trim().to_owned();
    let nicknameLength = nickname.chars().count() as i64;
    let allowedLength = (AccountLimit::NicknameShortest.getValue()..=AccountLimit::NicknameLongest.getValue()).contains(&nicknameLength);
    if !allowedLength || !nickname.chars().all(isNicknameCharacter) {
        return Err(ErrorMessage::NicknameInvalid);
    }
    Ok(nickname)
}

/// Unicode letters (L*) and numbers (N*), space and `._-`.
fn isNicknameCharacter(character: char) -> bool {
    let categoryGroup = character.general_category_group();
    categoryGroup == GeneralCategoryGroup::Letter
        || categoryGroup == GeneralCategoryGroup::Number
        || AccountText::NicknamePunctuation.getText().contains(character)
}

/// Consent must be given (again) unless the profile is ready for the
/// current version; one photo change at a time; the photo field is bounded.
pub fn checkProfileForm(profileForm: &ProfileForm, consentNeeded: bool) -> Result<(), ErrorMessage> {
    if profileForm.getPhoto().is_some_and(|photo| photo.chars().count() > AccountLimit::PhotoTextLongest.getCount()) {
        return Err(ErrorMessage::InputInvalid);
    }
    if consentNeeded && !profileForm.acceptsCurrentPolicy() {
        return Err(ErrorMessage::ConsentRequired);
    }
    if profileForm.getPhoto().is_some() && profileForm.wantsPhotoRemoved() {
        return Err(ErrorMessage::PhotoChoiceConflict);
    }
    Ok(())
}

/// The stored avatar for a base64 photo: 256×256 JPEG (quality 85) on white.
pub fn convertAvatar(encodedPhoto: &str) -> Result<Vec<u8>, ErrorMessage> {
    let photoBytes = BASE64.decode(encodedPhoto).map_err(|_| ErrorMessage::AvatarInvalid)?;
    if photoBytes.len() > AccountLimit::AvatarBytes.getCount() {
        return Err(ErrorMessage::AvatarInvalid);
    }
    let decodedImage = decodeStillPhoto(&photoBytes).ok_or(ErrorMessage::AvatarInvalid)?;
    let side = AccountLimit::AvatarSide.getValue() as u32;
    let fittedImage = decodedImage.resize_to_fill(side, side, FilterType::CatmullRom).to_rgba8();
    encodeJpeg(&flattenOnWhite(&fittedImage), AccountLimit::AvatarQuality.getValue() as u8).ok_or(ErrorMessage::AvatarInvalid)
}

/// A JPEG, PNG or WebP with one frame and at most 12 MP, EXIF-rotated.
fn decodeStillPhoto(photoBytes: &[u8]) -> Option<DynamicImage> {
    let imageFormat = image::guess_format(photoBytes).ok()?;
    if !matches!(imageFormat, ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP) || isAnimated(photoBytes, imageFormat)? {
        return None;
    }
    let mut imageDecoder = ImageReader::with_format(Cursor::new(photoBytes), imageFormat).into_decoder().ok()?;
    let (width, height) = imageDecoder.dimensions();
    if u64::from(width) * u64::from(height) > AccountLimit::AvatarPixels.getValue() as u64 {
        return None;
    }
    let orientation = imageDecoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut decodedImage = DynamicImage::from_decoder(imageDecoder).ok()?;
    decodedImage.apply_orientation(orientation);
    Some(decodedImage)
}

fn isAnimated(photoBytes: &[u8], imageFormat: ImageFormat) -> Option<bool> {
    match imageFormat {
        ImageFormat::Png => PngDecoder::new(Cursor::new(photoBytes)).ok()?.is_apng().ok(),
        ImageFormat::WebP => Some(WebPDecoder::new(Cursor::new(photoBytes)).ok()?.has_animation()),
        _ => Some(false),
    }
}

/// Pastes the photo on a white square using its alpha channel.
fn flattenOnWhite(rgbaImage: &RgbaImage) -> RgbImage {
    let blendChannel = |channel: u8, alpha: u8| -> u8 {
        let (channelValue, alphaValue) = (u32::from(channel), u32::from(alpha));
        ((channelValue * alphaValue + u32::from(u8::MAX) * (u32::from(u8::MAX) - alphaValue)) / u32::from(u8::MAX)) as u8
    };
    RgbImage::from_fn(rgbaImage.width(), rgbaImage.height(), |x, y| {
        let pixel = rgbaImage.get_pixel(x, y).0;
        Rgb([blendChannel(pixel[0], pixel[3]), blendChannel(pixel[1], pixel[3]), blendChannel(pixel[2], pixel[3])])
    })
}

/// A baseline JPEG of `rgbImage` at `quality`.
pub fn encodeJpeg(rgbImage: &RgbImage, quality: u8) -> Option<Vec<u8>> {
    let mut jpegBytes = Cursor::new(Vec::new());
    JpegEncoder::new_with_quality(&mut jpegBytes, quality).encode_image(rgbImage).ok()?;
    Some(jpegBytes.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encodePhoto(width: u32, height: u32, imageFormat: ImageFormat) -> String {
        let photo = DynamicImage::ImageRgba8(RgbaImage::from_pixel(width, height, image::Rgba([10, 200, 30, 0])));
        let mut photoBytes = Cursor::new(Vec::new());
        photo.write_to(&mut photoBytes, imageFormat).unwrap();
        BASE64.encode(photoBytes.into_inner())
    }

    #[test]
    fn nicknamesAreNormalisedAndChecked() {
        assert_eq!(normalizeNickname("  굿모닝 수집가 ").unwrap(), "굿모닝 수집가");
        assert_eq!(normalizeNickname("ＡＢｃ１２").unwrap(), "ABc12");
        assert_eq!(normalizeNickname("a.b_c-d").unwrap(), "a.b_c-d");
        assert_eq!(normalizeNickname("가"), Err(ErrorMessage::InputInvalid));
        assert_eq!(normalizeNickname("  가  "), Err(ErrorMessage::NicknameInvalid));
        assert_eq!(normalizeNickname("수집가!"), Err(ErrorMessage::NicknameInvalid));
        assert_eq!(normalizeNickname("이모지😀"), Err(ErrorMessage::NicknameInvalid));
        assert_eq!(normalizeNickname(&"가".repeat(21)), Err(ErrorMessage::NicknameInvalid));
        assert_eq!(normalizeNickname(&"가".repeat(41)), Err(ErrorMessage::InputInvalid));
    }

    #[test]
    fn avatarBecomesASquareJpegOnWhite() {
        for imageFormat in [ImageFormat::Png, ImageFormat::WebP] {
            let avatar = convertAvatar(&encodePhoto(640, 320, imageFormat)).unwrap();
            let decoded = image::load_from_memory_with_format(&avatar, ImageFormat::Jpeg).unwrap().to_rgb8();
            assert_eq!(decoded.dimensions(), (256, 256));
            assert!(decoded.get_pixel(128, 128).0.iter().all(|channel| *channel > 240), "transparent becomes white");
        }
    }

    #[test]
    fn unsupportedAvatarsAreRefused() {
        assert_eq!(convertAvatar("not base64!"), Err(ErrorMessage::AvatarInvalid));
        assert_eq!(convertAvatar(&encodePhoto(64, 64, ImageFormat::Gif)), Err(ErrorMessage::AvatarInvalid));
        assert_eq!(convertAvatar(&BASE64.encode(vec![0u8; 2 * 1024 * 1024 + 1])), Err(ErrorMessage::AvatarInvalid));
        assert_eq!(convertAvatar(&encodePhoto(4000, 3001, ImageFormat::Png)), Err(ErrorMessage::AvatarInvalid));
    }
}
