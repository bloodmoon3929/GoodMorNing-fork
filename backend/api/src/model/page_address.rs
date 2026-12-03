//! The page addresses the Flutter app sends (`story:chiikawa`, `page:3`,
//! `book:<32hex>:page:2`, `diary-cover`, `book:<32hex>:cover`, `home-note`)
//! turned into a typed value, and back.

use uuid::Uuid;

use crate::constant::{Limit, PageKeyPart};

/// Which diary: the collector's first one, or another by id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookReference {
    FirstDiary,
    OtherDiary(Uuid),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageAddress {
    DiaryPage { bookReference: BookReference, pageNumber: i32 },
    DiaryCover { bookReference: BookReference },
    Safe,
}

impl BookReference {
    /// `""` is the first diary; otherwise exactly 32 lowercase hex digits.
    pub fn parseBookIdentifier(bookIdentifier: &str) -> Option<Self> {
        if bookIdentifier.is_empty() {
            return Some(BookReference::FirstDiary);
        }
        if !isLowercaseHex(bookIdentifier, 32) {
            return None;
        }
        Uuid::parse_str(bookIdentifier).ok().map(BookReference::OtherDiary)
    }

    pub fn formatBookIdentifier(self) -> String {
        match self {
            BookReference::FirstDiary => String::new(),
            BookReference::OtherDiary(diaryId) => diaryId.simple().to_string(),
        }
    }
}

impl PageAddress {
    pub fn parsePageKey(pageKey: &str) -> Option<Self> {
        if pageKey == PageKeyPart::Safe.getText() {
            return Some(PageAddress::Safe);
        }
        if pageKey == PageKeyPart::FirstDiaryCover.getText() {
            return Some(PageAddress::DiaryCover { bookReference: BookReference::FirstDiary });
        }
        if pageKey == PageKeyPart::FirstPageOfFirstDiary.getText() {
            return Some(Self::makeDiaryPage(BookReference::FirstDiary, 1));
        }
        if let Some(pageNumber) = parsePageNumber(pageKey) {
            return Some(Self::makeDiaryPage(BookReference::FirstDiary, pageNumber));
        }
        Self::parseBookKey(pageKey)
    }

    /// `book:<id>:page:N` or `book:<id>:cover`.
    fn parseBookKey(pageKey: &str) -> Option<Self> {
        let remainder = pageKey.strip_prefix(PageKeyPart::BookPrefix.getText())?;
        let (bookIdentifier, pagePart) = remainder.split_once(PageKeyPart::Separator.getText())?;
        if bookIdentifier.is_empty() {
            return None;
        }
        let bookReference = BookReference::parseBookIdentifier(bookIdentifier)?;
        if pagePart == PageKeyPart::CoverSuffix.getText() {
            return Some(PageAddress::DiaryCover { bookReference });
        }
        parsePageNumber(pagePart).map(|pageNumber| Self::makeDiaryPage(bookReference, pageNumber))
    }

    pub fn makeDiaryPage(bookReference: BookReference, pageNumber: i32) -> Self {
        PageAddress::DiaryPage { bookReference, pageNumber }
    }

    /// The key the app expects back for a diary page.
    pub fn formatPageKey(self) -> String {
        match self {
            PageAddress::Safe => PageKeyPart::Safe.getText().to_owned(),
            PageAddress::DiaryCover { bookReference } => formatCoverKey(bookReference),
            PageAddress::DiaryPage { bookReference, pageNumber } => {
                formatDiaryPageKey(bookReference, pageNumber)
            }
        }
    }
}

fn formatCoverKey(bookReference: BookReference) -> String {
    match bookReference {
        BookReference::FirstDiary => PageKeyPart::FirstDiaryCover.getText().to_owned(),
        BookReference::OtherDiary(_) => format!(
            "{}{}{}{}",
            PageKeyPart::BookPrefix.getText(),
            bookReference.formatBookIdentifier(),
            PageKeyPart::Separator.getText(),
            PageKeyPart::CoverSuffix.getText()
        ),
    }
}

fn formatDiaryPageKey(bookReference: BookReference, pageNumber: i32) -> String {
    let pageText = format!("{}{pageNumber}", PageKeyPart::PagePrefix.getText());
    match bookReference {
        BookReference::FirstDiary if pageNumber == 1 => {
            PageKeyPart::FirstPageOfFirstDiary.getText().to_owned()
        }
        BookReference::FirstDiary => pageText,
        BookReference::OtherDiary(_) => format!(
            "{}{}{}{pageText}",
            PageKeyPart::BookPrefix.getText(),
            bookReference.formatBookIdentifier(),
            PageKeyPart::Separator.getText()
        ),
    }
}

/// `page:N` with N in 1..=9999 and no leading zero.
fn parsePageNumber(pageText: &str) -> Option<i32> {
    let digits = pageText.strip_prefix(PageKeyPart::PagePrefix.getText())?;
    let validShape = !digits.is_empty() && digits.len() <= 4 && !digits.starts_with('0');
    if !validShape || !digits.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let pageNumber: i32 = digits.parse().ok()?;
    let withinLimit = i64::from(pageNumber) <= Limit::PageNumberMaximum.getValue();
    withinLimit.then_some(pageNumber)
}

fn isLowercaseHex(text: &str, expectedLength: usize) -> bool {
    text.len() == expectedLength && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOK: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn appPageKeysRoundTrip() {
        for pageKey in ["story:chiikawa", "page:2", "page:9999", "diary-cover", "home-note"] {
            let pageAddress = PageAddress::parsePageKey(pageKey).unwrap();
            assert_eq!(pageAddress.formatPageKey(), pageKey);
        }
        for pageKey in [format!("book:{BOOK}:page:1"), format!("book:{BOOK}:page:42"), format!("book:{BOOK}:cover")] {
            assert_eq!(PageAddress::parsePageKey(&pageKey).unwrap().formatPageKey(), pageKey);
        }
    }

    #[test]
    fn firstPageAliasesShareOneAddress() {
        assert_eq!(PageAddress::parsePageKey("page:1"), PageAddress::parsePageKey("story:chiikawa"));
    }

    #[test]
    fn malformedPageKeysAreRejected() {
        let bad = ["page:0", "page:01", "page:10000", "page:", "book::page:1", "book:ABC:cover",
            "book:0123456789abcdef0123456789abcde:cover", "home", "story:other", "../etc"];
        for pageKey in bad {
            assert!(PageAddress::parsePageKey(pageKey).is_none(), "{pageKey} should be rejected");
        }
    }
}
