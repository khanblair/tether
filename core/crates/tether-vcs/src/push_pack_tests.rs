use std::fs::{self, File};
use std::process::{Command, Stdio};

use super::push::pack::{make_pack_for_test, pack_header};
use super::push::{PushPhase, PushProgress};
use super::test_support::{TempDir, add_commit, git_ok, init_repo, write};
use super::{CancellationToken, Repo};

struct Progress;

impl PushProgress for Progress {
    fn update(&self, _phase: PushPhase, _current: u64, _total: Option<u64>) {}
}

#[test]
fn pack_header_vectors_decode_to_their_original_values() {
    for kind in 1..=4 {
        for (size, base) in header_vectors() {
            let actual = pack_header(kind, size);
            let mut expected = base.to_vec();
            expected[0] |= kind << 4;
            assert_eq!(actual, expected, "kind {kind}, size {size}");
            assert_eq!(decode_header(&actual), (kind, size));
        }
    }
}

fn header_vectors() -> [(u64, &'static [u8]); 12] {
    [
        (0, &[0x00]),
        (1, &[0x01]),
        (15, &[0x0f]),
        (16, &[0x80, 0x01]),
        (127, &[0x8f, 0x07]),
        (255, &[0x8f, 0x0f]),
        (256, &[0x80, 0x10]),
        (300, &[0x8c, 0x12]),
        (4095, &[0x8f, 0xff, 0x01]),
        (4096, &[0x80, 0x80, 0x02]),
        (70_000, &[0x80, 0x97, 0x22]),
        (u64::from(u32::MAX), &[0x8f, 0xff, 0xff, 0xff, 0x7f]),
    ]
}

fn decode_header(bytes: &[u8]) -> (u8, u64) {
    let first = bytes[0];
    let kind = (first >> 4) & 0x07;
    let mut size = u64::from(first & 0x0f);
    let mut shift = 4;
    let mut index = 1;
    while bytes[index - 1] & 0x80 != 0 {
        let byte = bytes[index];
        size |= u64::from(byte & 0x7f) << shift;
        shift += 7;
        index += 1;
    }
    assert_eq!(index, bytes.len());
    (kind, size)
}

#[test]
fn git_accepts_pack_with_large_blobs_and_complete_zlib_streams() {
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("skipping pack round trip because git is not on PATH");
        return;
    }
    let (local_dir, repo, tip, blobs) = create_blob_repository();
    let pack = make_pack_for_test(
        &repo,
        gix::hash::ObjectId::from_hex(tip.as_bytes()).expect("commit id"),
        &Progress,
        &CancellationToken::new(),
    )
    .expect("build pack");

    let remote = TempDir::new("pack-round-trip-remote");
    git_ok(remote.path(), &["init", "--bare", "."]);
    let pack_path = local_dir.path().join("round-trip.pack");
    fs::write(&pack_path, &pack).expect("write pack");
    index_pack(remote.path(), &pack_path);
    assert_blob_contents(remote.path(), &blobs);
}

fn create_blob_repository() -> (TempDir, Repo, String, Vec<(Vec<u8>, String)>) {
    let (dir, repo) = init_repo("pack-round-trip");
    let sizes = [0, 1, 255, 256, 300, 4096, 70_000, 300_000];
    let mut blobs = Vec::new();
    for (index, size) in sizes.into_iter().enumerate() {
        let data = blob_data(size, index);
        let name = format!("blob-{size}");
        write(&dir.path().join(&name), &data);
        blobs.push((data, name));
    }
    let tip = add_commit(dir.path(), "large blobs");
    let blobs = blobs
        .into_iter()
        .map(|(data, name)| {
            let id = String::from_utf8(git_ok(dir.path(), &["hash-object", &name]))
                .expect("blob id")
                .trim()
                .to_owned();
            (data, id)
        })
        .collect();
    (dir, repo, tip, blobs)
}

fn blob_data(size: usize, index: usize) -> Vec<u8> {
    let pattern = b"tether pack compression test ";
    let mut state = 0x1357_9bdf_u32.wrapping_add(u32::try_from(index).unwrap_or_default());
    (0..size)
        .map(|offset| {
            if index.is_multiple_of(2) {
                pattern[offset % pattern.len()]
            } else {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (state >> 24) as u8
            }
        })
        .collect()
}

fn index_pack(remote: &std::path::Path, pack_path: &std::path::Path) {
    let input = File::open(pack_path).expect("open pack");
    let output = Command::new("git")
        .current_dir(remote)
        .args(["index-pack", "--strict", "--stdin"])
        .stdin(Stdio::from(input))
        .output()
        .expect("run git index-pack");
    assert!(
        output.status.success(),
        "git index-pack: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_blob_contents(remote: &std::path::Path, blobs: &[(Vec<u8>, String)]) {
    for (expected, id) in blobs {
        let output = Command::new("git")
            .current_dir(remote)
            .args(["cat-file", "-p", id])
            .output()
            .expect("run git cat-file");
        assert!(
            output.status.success(),
            "git cat-file {id}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(&output.stdout, expected, "blob {id}");
    }
}
