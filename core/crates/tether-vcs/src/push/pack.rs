#[cfg(test)]
use super::Repo;
use super::{BTreeMap, BTreeSet, CancellationToken, PushError, PushPhase, PushProgress};
use std::io::Write;

pub(super) fn make_pack(
    repo: &gix::Repository,
    mut objects: BTreeSet<gix::hash::ObjectId>,
    remote: &BTreeMap<String, String>,
    progress: &dyn PushProgress,
    cancel: &CancellationToken,
) -> Result<Vec<u8>, PushError> {
    let mut have = BTreeSet::new();
    for id in remote
        .values()
        .filter_map(|id| gix::hash::ObjectId::from_hex(id.as_bytes()).ok())
    {
        let _ignored = collect_reachable(repo, id, &mut have);
    }
    objects.retain(|id| !have.contains(id));
    let mut pack = b"PACK\0\0\0\x02".to_vec();
    pack.extend(
        u32::try_from(objects.len())
            .map_err(|_| PushError::Protocol)?
            .to_be_bytes(),
    );
    for (index, id) in objects.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(PushError::Cancelled);
        }
        let object = repo.find_object(*id).map_err(|_| PushError::Protocol)?;
        let kind = match object.kind {
            gix::object::Kind::Commit => 1,
            gix::object::Kind::Tree => 2,
            gix::object::Kind::Blob => 3,
            gix::object::Kind::Tag => 4,
        };
        pack.extend(pack_header(kind, object.data.len() as u64));
        let mut compressed =
            gix::zlib::stream::deflate::Write::new(Vec::new(), gix::zlib::Compression::DEFAULT);
        compressed
            .write_all(&object.data)
            .map_err(|_| PushError::Protocol)?;
        compressed.flush().map_err(|_| PushError::Protocol)?;
        pack.extend(compressed.into_inner());
        progress.update(
            PushPhase::Packing,
            (index + 1) as u64,
            Some(objects.len() as u64),
        );
    }
    let mut hash = gix::hash::hasher(gix::hash::Kind::Sha1);
    hash.update(&pack);
    let digest = hash.try_finalize().map_err(|_| PushError::Protocol)?;
    pack.extend(digest.as_slice());
    Ok(pack)
}

pub(super) fn collect_reachable(
    repo: &gix::Repository,
    id: gix::hash::ObjectId,
    out: &mut BTreeSet<gix::hash::ObjectId>,
) -> Result<(), PushError> {
    if !out.insert(id) {
        return Ok(());
    }
    let object = repo.find_object(id).map_err(|_| PushError::Protocol)?;
    match object.kind {
        gix::object::Kind::Commit => {
            let decoded = gix::objs::CommitRef::from_bytes(&object.data, id.kind())
                .map_err(|_| PushError::Protocol)?;
            let tree =
                gix::hash::ObjectId::from_hex(decoded.tree).map_err(|_| PushError::Protocol)?;
            collect_tree(repo, tree, out)?;
            for parent in decoded.parents {
                collect_reachable(
                    repo,
                    gix::hash::ObjectId::from_hex(parent).map_err(|_| PushError::Protocol)?,
                    out,
                )?;
            }
        }
        gix::object::Kind::Tree => collect_tree(repo, id, out)?,
        _ => {}
    }
    Ok(())
}

fn collect_tree(
    repo: &gix::Repository,
    id: gix::hash::ObjectId,
    out: &mut BTreeSet<gix::hash::ObjectId>,
) -> Result<(), PushError> {
    if !out.insert(id) {
        return Ok(());
    }
    let tree_object = repo.find_tree(id).map_err(|_| PushError::Protocol)?;
    let tree = tree_object.decode().map_err(|_| PushError::Protocol)?;
    for entry in tree.entries {
        let child = (*entry.oid).into();
        if entry.mode.is_tree() {
            collect_tree(repo, child, out)?;
        } else {
            out.insert(child);
        }
    }
    Ok(())
}

pub(crate) fn pack_header(kind: u8, mut size: u64) -> Vec<u8> {
    let low = u8::try_from(size & 0x0f).unwrap_or_default();
    let mut first = kind << 4 | low;
    size >>= 4;
    if size > 0 {
        first |= 0x80;
    }
    let mut out = vec![first];
    while size > 0 {
        let mut byte = u8::try_from(size & 0x7f).unwrap_or_default();
        size >>= 7;
        if size > 0 {
            byte |= 0x80;
        }
        out.push(byte);
    }
    out
}

#[cfg(test)]
pub(crate) fn make_pack_for_test(
    repo: &Repo,
    tip: gix::hash::ObjectId,
    progress: &dyn PushProgress,
    cancel: &CancellationToken,
) -> Result<Vec<u8>, PushError> {
    let git = repo.inner().map_err(|_| PushError::Protocol)?;
    let mut objects = BTreeSet::new();
    collect_reachable(&git, tip, &mut objects)?;
    make_pack(&git, objects, &BTreeMap::new(), progress, cancel)
}
