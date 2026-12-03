//! Every numeric limit the API enforces, in one place.

#[derive(Clone, Copy, Debug)]
pub enum Limit {
    /// Stickers on one diary page.
    PageStickers,
    /// Polaroids on one diary page.
    PagePhotos,
    /// Bytes in one saved page document.
    PageBodyBytes,
    /// Nesting depth walked when checking file references in a page.
    PageNestingDepth,
    /// Characters in a diary, cover or safe name.
    TitleCharacters,
    /// Diaries a collector can own (the first one included).
    DiariesPerOwner,
    /// Highest page number in a diary.
    PageNumberMaximum,
    /// Days a visitor token stays valid after it was issued.
    VisitorTokenDays,
    /// Seconds a visitor token may be dated in the future (clock skew).
    VisitorTokenSkewSeconds,
    /// Hours of inactivity that end a member session.
    SessionIdleHours,
    /// Characters after the `member.` prefix of a member token.
    MemberSecretCharacters,
}

impl Limit {
    pub const fn getValue(self) -> i64 {
        match self {
            Limit::PageStickers => 60,
            Limit::PagePhotos => 100,
            Limit::PageBodyBytes => 512 * 1024,
            Limit::PageNestingDepth => 20,
            Limit::TitleCharacters => 24,
            Limit::DiariesPerOwner => 25,
            Limit::PageNumberMaximum => 9999,
            Limit::VisitorTokenDays => 30,
            Limit::VisitorTokenSkewSeconds => 60,
            Limit::SessionIdleHours => 24,
            Limit::MemberSecretCharacters => 43,
        }
    }

    pub const fn getCount(self) -> usize {
        self.getValue() as usize
    }
}

/// Seconds in one day, for token ages.
pub const SECONDS_PER_DAY: i64 = 86_400;
