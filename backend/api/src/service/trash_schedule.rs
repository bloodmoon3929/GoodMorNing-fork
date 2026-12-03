//! When the bin is emptied: an entry thrown away on Korean date D is
//! deleted at 00:00 (Asia/Seoul) on D + 8, i.e. the first midnight after it
//! has spent 7 full days in the bin. Korea has no daylight saving, so a
//! fixed +09:00 offset is exact.

use chrono::{DateTime, Days, FixedOffset, NaiveDate, NaiveTime, Offset, TimeZone, Utc};

use crate::constant::{Limit, SECONDS_PER_HOUR};

/// Entries thrown away before this instant are due at `now`.
pub fn calculateTrashCutoff(now: DateTime<Utc>) -> DateTime<Utc> {
    let todayInKorea = now.with_timezone(&koreaOffset()).date_naive();
    convertKoreanMidnight(todayInKorea - Days::new(Limit::TrashDays.getValue() as u64))
}

/// The midnight at which an entry thrown away at `trashedAt` is deleted.
pub fn calculatePurgeTime(trashedAt: DateTime<Utc>) -> DateTime<Utc> {
    let trashedDate = trashedAt.with_timezone(&koreaOffset()).date_naive();
    convertKoreanMidnight(trashedDate + Days::new(Limit::TrashDays.getValue() as u64 + 1))
}

/// The next 00:00 in Korea strictly after `now`.
pub fn calculateNextMidnight(now: DateTime<Utc>) -> DateTime<Utc> {
    let todayInKorea = now.with_timezone(&koreaOffset()).date_naive();
    convertKoreanMidnight(todayInKorea + Days::new(1))
}

fn convertKoreanMidnight(koreanDate: NaiveDate) -> DateTime<Utc> {
    let koreanMidnight = koreanDate.and_time(NaiveTime::MIN);
    let offsetMidnight = koreaOffset().from_local_datetime(&koreanMidnight).single();
    offsetMidnight.map_or(DateTime::<Utc>::MIN_UTC, |midnight| midnight.with_timezone(&Utc))
}

fn koreaOffset() -> FixedOffset {
    let offsetSeconds = Limit::KoreaUtcOffsetHours.getValue() * SECONDS_PER_HOUR;
    FixedOffset::east_opt(offsetSeconds as i32).unwrap_or_else(|| Utc.fix())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parseInstant(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn entryIsPurgedAtTheEighthKoreanMidnight() {
        // 2026-12-03 15:00 KST → deleted 2026-12-11 00:00 KST (= 12-10 15:00 UTC).
        assert_eq!(calculatePurgeTime(parseInstant("2026-12-03T15:00:00+09:00")), parseInstant("2026-12-10T15:00:00Z"));
        // 23:59 KST on 12-03 is still Korean date 12-03 although UTC says 12-03 14:59.
        assert_eq!(calculatePurgeTime(parseInstant("2026-12-03T14:59:00Z")), parseInstant("2026-12-10T15:00:00Z"));
        // 00:30 KST on 12-04 is UTC 12-03 but a Korean 12-04 entry.
        assert_eq!(calculatePurgeTime(parseInstant("2026-12-03T15:30:00Z")), parseInstant("2026-12-11T15:00:00Z"));
    }

    #[test]
    fn cutoffAgreesWithPurgeTime() {
        let trashedTimes = ["2026-12-03T00:00:00+09:00", "2026-12-03T23:59:59+09:00", "2026-12-04T00:00:00+09:00"];
        let checkTimes = ["2026-12-10T23:59:59+09:00", "2026-12-11T00:00:00+09:00", "2026-12-11T00:00:01+09:00", "2026-12-12T00:00:00+09:00"];
        for trashedText in trashedTimes {
            for checkText in checkTimes {
                let (trashedAt, checkedAt) = (parseInstant(trashedText), parseInstant(checkText));
                let dueByCutoff = trashedAt < calculateTrashCutoff(checkedAt);
                assert_eq!(dueByCutoff, calculatePurgeTime(trashedAt) <= checkedAt, "{trashedText} at {checkText}");
            }
        }
        let checkedAt = parseInstant("2026-12-11T00:00:00+09:00");
        assert!(parseInstant("2026-12-03T23:59:59+09:00") < calculateTrashCutoff(checkedAt));
        assert!(parseInstant("2026-12-04T00:00:00+09:00") >= calculateTrashCutoff(checkedAt));
    }

    #[test]
    fn nextMidnightIsInKoreanTime() {
        assert_eq!(calculateNextMidnight(parseInstant("2026-12-03T14:59:59Z")), parseInstant("2026-12-03T15:00:00Z"));
        assert_eq!(calculateNextMidnight(parseInstant("2026-12-03T15:00:00Z")), parseInstant("2026-12-04T15:00:00Z"));
    }
}
