use tempfile::tempdir;

use crate::model::Metadata;
use crate::store::ArtifactStore;

pub(crate) fn store() -> ArtifactStore {
    ArtifactStore::open(tempdir().unwrap().keep()).unwrap()
}
pub(crate) fn meta(t: &str) -> Metadata {
    Metadata {
        title: t.into(),
        ..Default::default()
    }
}
