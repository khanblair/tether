//! IANA time-zone recurrence with local wall-clock intent across DST changes.

use jiff::{Timestamp, tz::TimeZone};

use crate::{Frequency, Recurrence, ScheduleError};

/// Finds the first local daily or weekly occurrence strictly after `after_ms`.
///
/// Ambiguous fall-back times use the earlier offset once for that local date.
/// Spring-forward times in the gap move to the first compatible clock time.
///
/// # Errors
/// Returns an error when the time zone is unknown or the timestamp is out of range.
#[expect(
    clippy::excessive_nesting,
    reason = "the bounded calendar search keeps date and time-zone checks together"
)]
pub fn next_occurrence(
    recurrence: &Recurrence,
    time_zone_id: &str,
    after_ms: i64,
) -> Result<i64, ScheduleError> {
    let zone = TimeZone::get(time_zone_id).map_err(|_| ScheduleError::Invalid("time zone"))?;
    let after =
        Timestamp::from_millisecond(after_ms).map_err(|_| ScheduleError::Invalid("time"))?;
    let mut date = after.to_zoned(zone.clone()).date();
    for _ in 0..8 {
        let matching_day = match recurrence.frequency {
            Frequency::Daily => true,
            Frequency::Weekly => recurrence.day_of_week == Some(date.weekday() as u8),
        };
        if matching_day {
            let local = date.at(
                i8::try_from(recurrence.hour).unwrap_or(0),
                i8::try_from(recurrence.minute).unwrap_or(0),
                0,
                0,
            );
            let zoned = local
                .to_zoned(zone.clone())
                .map_err(|_| ScheduleError::Invalid("local time"))?;
            let candidate = zoned.timestamp().as_millisecond();
            if candidate > after_ms {
                return Ok(candidate);
            }
        }
        date = date
            .tomorrow()
            .map_err(|_| ScheduleError::Invalid("date"))?;
    }
    Err(ScheduleError::Invalid("recurrence"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn daily() -> Recurrence {
        Recurrence {
            frequency: Frequency::Daily,
            hour: 9,
            minute: 0,
            day_of_week: None,
        }
    }

    #[test]
    fn local_hour_stays_fixed_across_dst() {
        let before = "2026-03-07T12:00:00Z"
            .parse::<Timestamp>()
            .unwrap()
            .as_millisecond();
        let first = next_occurrence(&daily(), "America/New_York", before).unwrap();
        let second = next_occurrence(&daily(), "America/New_York", first).unwrap();
        assert_eq!(second - first, 23 * 60 * 60 * 1000);
    }

    #[test]
    fn weekly_uses_iso_weekday() {
        let after = "2026-12-01T00:00:00Z"
            .parse::<Timestamp>()
            .unwrap()
            .as_millisecond();
        let recurrence = Recurrence {
            frequency: Frequency::Weekly,
            hour: 8,
            minute: 30,
            day_of_week: Some(1),
        };
        let next = next_occurrence(&recurrence, "Africa/Kampala", after).unwrap();
        let local = Timestamp::from_millisecond(next)
            .unwrap()
            .in_tz("Africa/Kampala")
            .unwrap();
        assert_eq!(local.weekday() as u8, 1);
        assert_eq!(local.hour(), 8);
    }
}
