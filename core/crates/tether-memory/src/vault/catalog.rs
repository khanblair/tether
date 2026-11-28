//! Seed and maintain the vault catalog and append-only log.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::tools::{atomic_write, checked_target_path};
use super::{MAX_NOTE_BYTES, parse_note};

const INDEX_SOURCE: &str = "---\ndescription: Catalog of every note in the vault.\n---\n# Index\n";
const LOG_SOURCE: &str =
    "---\ndescription: Append-only record of what changed in the vault.\n---\n# Log\n";

pub(super) fn ensure_seeded(root: &Path) -> Result<(), super::VaultError> {
    let index = checked_target_path(root, "index.md")?;
    let log = checked_target_path(root, "log.md")?;
    fs::create_dir_all(root)?;
    seed_if_missing(&index, INDEX_SOURCE)?;
    seed_if_missing(&log, LOG_SOURCE)?;
    Ok(())
}

pub(super) fn append_catalog_line(root: &Path, path: &str, line: &str) {
    let Ok(target) = checked_target_path(root, path) else {
        return;
    };
    let Ok(source) = fs::read_to_string(&target) else {
        return;
    };
    if parse_note(path, source.clone()).is_none() {
        return;
    }
    let separator = if source.ends_with('\n') { "" } else { "\n" };
    let updated = format!("{source}{separator}{line}\n");
    if updated.len() <= MAX_NOTE_BYTES {
        drop(atomic_write(&target, updated.as_bytes()));
    }
}

pub(super) fn created_log_line(path: &str) -> String {
    format!(
        "- {} created [[{}]]",
        utc_date(),
        path.trim_end_matches(".md")
    )
}

fn seed_if_missing(path: &Path, source: &str) -> Result<(), super::VaultError> {
    match fs::metadata(path) {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            atomic_write(path, source.as_bytes())?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

fn utc_date() -> String {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs()
        / 86_400;
    let (year, month, day) = days_to_civil_date(days);
    format!("{year:04}-{month:02}-{day:02}")
}

fn days_to_civil_date(days_since_epoch: u64) -> (i64, u32, u32) {
    let days = i64::try_from(days_since_epoch).unwrap_or(i64::MAX);
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted / 146_097
    } else {
        (shifted - 146_096) / 146_097
    };
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = month_part + if month_part < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    (
        year,
        u32::try_from(month).unwrap_or(1),
        u32::try_from(day).unwrap_or(1),
    )
}
