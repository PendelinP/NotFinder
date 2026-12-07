//! Converting MTP dates to and from `SystemTime`.
//!
//! Android writes dates without a time zone, as wall-clock time in the
//! phone's zone. The phone is next to the Mac, so such dates are read as the
//! Mac's local time, and dates sent to the phone are written the same way.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{Datelike, Local, NaiveDate, TimeZone, Timelike};
use mtp_rs::DateTime;

/// The instant an MTP date stands for.
pub(crate) fn to_system_time(date: &DateTime) -> Option<SystemTime> {
    let secs = match date.to_unix_seconds() {
        Some(secs) => secs,
        None => {
            let naive = NaiveDate::from_ymd_opt(
                i32::from(date.year),
                u32::from(date.month),
                u32::from(date.day),
            )?
            .and_hms_opt(
                u32::from(date.hour),
                u32::from(date.minute),
                u32::from(date.second),
            )?;
            Local.from_local_datetime(&naive).earliest()?.timestamp()
        }
    };
    from_unix(secs)
}

/// `time` as a zone-less MTP date in local wall-clock time.
pub(crate) fn from_system_time(time: SystemTime) -> Option<DateTime> {
    let local = chrono::DateTime::<Local>::from(time);
    DateTime::new(
        u16::try_from(local.year()).ok()?,
        u8::try_from(local.month()).ok()?,
        u8::try_from(local.day()).ok()?,
        u8::try_from(local.hour()).ok()?,
        u8::try_from(local.minute()).ok()?,
        u8::try_from(local.second()).ok()?,
    )
}

fn from_unix(secs: i64) -> Option<SystemTime> {
    if secs >= 0 {
        UNIX_EPOCH.checked_add(Duration::from_secs(secs.unsigned_abs()))
    } else {
        UNIX_EPOCH.checked_sub(Duration::from_secs(secs.unsigned_abs()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mtp_rs::UtcOffset;

    #[test]
    fn dates_with_an_offset_are_exact() {
        let date = DateTime::new(2024, 6, 1, 12, 0, 0)
            .unwrap()
            .with_offset(UtcOffset::UTC);
        assert_eq!(
            to_system_time(&date),
            Some(UNIX_EPOCH + Duration::from_secs(1_717_243_200))
        );
        let east = DateTime::new(2024, 6, 1, 14, 0, 0)
            .unwrap()
            .with_offset(UtcOffset::from_minutes(120).unwrap());
        assert_eq!(to_system_time(&east), to_system_time(&date));
    }

    #[test]
    fn zoneless_dates_round_trip_through_local_time() {
        // Noon in June: no daylight-saving switch nearby in any zone.
        let time = UNIX_EPOCH + Duration::from_secs(1_717_243_200);
        let date = from_system_time(time).unwrap();
        assert_eq!(date.offset, None);
        assert_eq!(to_system_time(&date), Some(time));
    }

    #[test]
    fn sub_second_precision_is_dropped() {
        let time = UNIX_EPOCH + Duration::from_millis(1_717_243_200_750);
        let back = to_system_time(&from_system_time(time).unwrap()).unwrap();
        assert_eq!(back, UNIX_EPOCH + Duration::from_secs(1_717_243_200));
    }

    #[test]
    fn negative_timestamps_work() {
        assert_eq!(
            from_unix(-1),
            UNIX_EPOCH.checked_sub(Duration::from_secs(1))
        );
    }
}
