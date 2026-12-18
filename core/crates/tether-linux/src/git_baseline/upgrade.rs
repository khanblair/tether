//! The saved Git baseline: its version, and the upgrade from an older one.

use std::collections::BTreeMap;

use super::{BaselineEntry, BaselineError, changed};

/// The version of the monitored set. Raise it when the set of monitored files grows.
pub(super) const BASELINE_VERSION: u32 = 2;

/// The askpass file is written by the app from embedded bytes before every check, so a newer
/// app may carry a newer script. It is the one entry an upgrade does not compare.
const HOST_ASKPASS: &str = "@host/etc/tether-askpass";

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredBaseline {
    pub(super) version: u32,
    pub(super) files: BTreeMap<String, BaselineEntry>,
}

#[derive(serde::Serialize)]
struct StoredBaselineRef<'a> {
    version: u32,
    files: &'a BTreeMap<String, BaselineEntry>,
}

/// Reads a saved baseline. A file from before versions is a bare path-to-entry map and counts as
/// version 1.
pub(super) fn parse(bytes: &[u8]) -> Result<StoredBaseline, BaselineError> {
    if let Ok(stored) = serde_json::from_slice::<StoredBaseline>(bytes) {
        return Ok(stored);
    }
    serde_json::from_slice::<BTreeMap<String, BaselineEntry>>(bytes)
        .map(|files| StoredBaseline { version: 1, files })
        .map_err(|_| BaselineError::Invalid("Git baseline is not a path-to-entry map".into()))
}

pub(super) fn to_bytes(files: &BTreeMap<String, BaselineEntry>) -> Result<Vec<u8>, BaselineError> {
    serde_json::to_vec_pretty(&StoredBaselineRef {
        version: BASELINE_VERSION,
        files,
    })
    .map_err(|_| BaselineError::Invalid("serialize Git baseline".into()))
}

/// Accepts an older baseline when every file it covers is unchanged. Files the new version also
/// monitors are trusted as they are now, the way the first baseline trusts the first install.
pub(super) fn check_upgrade(
    old: &BTreeMap<String, BaselineEntry>,
    current: &BTreeMap<String, BaselineEntry>,
) -> Result<(), BaselineError> {
    for (path, entry) in old {
        if path != HOST_ASKPASS && current.get(path) != Some(entry) {
            return Err(changed(path));
        }
    }
    Ok(())
}
