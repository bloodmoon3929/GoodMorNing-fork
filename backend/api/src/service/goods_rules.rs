//! Pure goods rules, the same as the Python API's `goods/barcode.py`,
//! `goods/config.py` and `goods/upcitemdb.py`: GTIN normalisation and check
//! digit, the shop allow-list for direct links, and safe product photos.

use url::Url;

use crate::constant::{ErrorMessage, GoodsLimit, GoodsText, IMAGE_HOSTS, PRODUCT_HOSTS};

/// The GTIN-14 for 8 or 12–14 digits with a valid check digit.
pub fn normalizeBarcode(rawCode: &str) -> Result<String, ErrorMessage> {
    let digits = rawCode.trim();
    if !hasBarcodeShape(digits) {
        return Err(ErrorMessage::BarcodeShapeInvalid);
    }
    let gtin = format!("{digits:0>width$}", width = GoodsLimit::GtinDigits.getCount());
    if !hasValidCheckDigit(&gtin) {
        return Err(ErrorMessage::BarcodeCheckDigitInvalid);
    }
    Ok(gtin)
}

fn hasBarcodeShape(digits: &str) -> bool {
    let digitCount = digits.len();
    let allowedLength = digitCount == GoodsLimit::ShortBarcodeDigits.getCount()
        || (GoodsLimit::LongBarcodeShortest.getCount()..=GoodsLimit::GtinDigits.getCount()).contains(&digitCount);
    allowedLength && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// GS1 check digit: weights 3,1,3… from the right of the payload; all
/// zeros is not a barcode.
fn hasValidCheckDigit(gtin: &str) -> bool {
    let digitValues: Vec<i64> = gtin.bytes().map(|byte| i64::from(byte - b'0')).collect();
    let (payload, checkDigit) = digitValues.split_at(digitValues.len() - 1);
    let alternatingWeights = [GoodsLimit::CheckDigitWeight.getValue(), 1];
    let weightedTotal: i64 = payload.iter().rev().enumerate()
        .map(|(position, digit)| digit * alternatingWeights[position % 2])
        .sum();
    let modulus = GoodsLimit::CheckDigitModulus.getValue();
    digitValues.iter().any(|digit| *digit != 0) && (weightedTotal + checkDigit[0]) % modulus == 0
}

/// A direct link to a supported shop over HTTPS, returned trimmed.
pub fn checkProductUrl(rawUrl: &str) -> Result<String, ErrorMessage> {
    if rawUrl.chars().count() > GoodsLimit::LinkCharacters.getCount() {
        return Err(ErrorMessage::ProductLinkInvalid);
    }
    let trimmedUrl = rawUrl.trim();
    let parsedUrl = Url::parse(trimmedUrl).map_err(|_| ErrorMessage::ProductLinkNeedsHttps)?;
    if !isPlainHttps(&parsedUrl) {
        return Err(ErrorMessage::ProductLinkNeedsHttps);
    }
    let host = parsedUrl.host_str().unwrap_or_default().to_ascii_lowercase();
    let supported = PRODUCT_HOSTS.iter().any(|domain| host == *domain || host.ends_with(&format!(".{domain}")));
    supported.then(|| trimmedUrl.to_owned()).ok_or(ErrorMessage::ProductLinkHostUnsupported)
}

/// `https`, no user name or password, default port.
fn isPlainHttps(parsedUrl: &Url) -> bool {
    let httpsPort = GoodsLimit::HttpsPort.getValue() as u16;
    parsedUrl.scheme() == GoodsText::HttpsScheme.getText()
        && parsedUrl.username().is_empty()
        && parsedUrl.password().is_none()
        && parsedUrl.port().is_none_or(|port| port == httpsPort)
}

/// A UPCitemdb product photo from a known image host, without fragment.
pub fn filterPhotoUrl(rawUrl: &str) -> Option<String> {
    let unsafeText = rawUrl.chars().count() > GoodsLimit::LinkCharacters.getCount()
        || rawUrl.contains('\\')
        || rawUrl.chars().any(|character| character.is_whitespace() || character.is_control());
    if unsafeText {
        return None;
    }
    let mut parsedUrl = Url::parse(rawUrl).ok()?;
    let knownHost = IMAGE_HOSTS.contains(&parsedUrl.host_str().unwrap_or_default());
    if !isPlainHttps(&parsedUrl) || !knownHost || matches!(parsedUrl.path(), "" | "/") {
        return None;
    }
    parsedUrl.set_fragment(None);
    Some(parsedUrl.to_string())
}

/// A shopping search for a catalog product that has no link of its own.
pub fn describeShoppingSearch(productTitle: &str) -> String {
    let encodedTitle: String = url::form_urlencoded::byte_serialize(productTitle.as_bytes()).collect();
    format!("{}{}", GoodsText::NaverSearchPrefix.getText(), encodedTitle.replace('+', "%20"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn barcodesAreNormalisedToGtin14() {
        assert_eq!(normalizeBarcode(" 4521329188485 ").unwrap(), "04521329188485");
        assert_eq!(normalizeBarcode("96385074").unwrap(), "00000096385074");
        assert_eq!(normalizeBarcode("036000291452").unwrap(), "00036000291452");
        assert_eq!(normalizeBarcode("08809642670075").unwrap(), "08809642670075");
    }

    #[test]
    fn badShapesAndCheckDigitsAreRefused() {
        for badShape in ["1234567", "123456789", "12345678901", "123456789012345", "45213291884a5", ""] {
            assert_eq!(normalizeBarcode(badShape), Err(ErrorMessage::BarcodeShapeInvalid), "{badShape}");
        }
        assert_eq!(normalizeBarcode("4521329188486"), Err(ErrorMessage::BarcodeCheckDigitInvalid));
        assert_eq!(normalizeBarcode("00000000"), Err(ErrorMessage::BarcodeCheckDigitInvalid));
    }

    #[test]
    fn productLinksFollowTheShopAllowList() {
        assert_eq!(checkProductUrl(" https://smartstore.naver.com/x/products/1 ").unwrap(), "https://smartstore.naver.com/x/products/1");
        assert!(checkProductUrl("https://www.amiami.com:443/eng/detail/?gcode=1").is_ok());
        assert_eq!(checkProductUrl("http://naver.com/x"), Err(ErrorMessage::ProductLinkNeedsHttps));
        assert_eq!(checkProductUrl("https://user:pw@naver.com/x"), Err(ErrorMessage::ProductLinkNeedsHttps));
        assert_eq!(checkProductUrl("https://naver.com:8443/x"), Err(ErrorMessage::ProductLinkNeedsHttps));
        assert_eq!(checkProductUrl("not a link"), Err(ErrorMessage::ProductLinkNeedsHttps));
        assert_eq!(checkProductUrl("https://evilnaver.com/x"), Err(ErrorMessage::ProductLinkHostUnsupported));
        assert_eq!(checkProductUrl("https://naver.com.evil.example/x"), Err(ErrorMessage::ProductLinkHostUnsupported));
        assert_eq!(checkProductUrl(&format!("https://naver.com/{}", "a".repeat(2048))), Err(ErrorMessage::ProductLinkInvalid));
    }

    #[test]
    fn productPhotosComeOnlyFromKnownHosts() {
        assert_eq!(filterPhotoUrl("https://img.shop.com/a.jpg#x").as_deref(), Some("https://img.shop.com/a.jpg"));
        assert!(filterPhotoUrl("https://img.shop.com/").is_none());
        assert!(filterPhotoUrl("https://evil.example/a.jpg").is_none());
        assert!(filterPhotoUrl("http://img.shop.com/a.jpg").is_none());
        assert!(filterPhotoUrl("https://img.shop.com/a b.jpg").is_none());
        assert!(filterPhotoUrl("https://img.shop.com\\a.jpg").is_none());
    }

    #[test]
    fn shoppingSearchEncodesTheTitle() {
        assert_eq!(describeShoppingSearch("피카츄 A&B"), "https://search.shopping.naver.com/search/all?query=%ED%94%BC%EC%B9%B4%EC%B8%84%20A%26B");
    }
}
