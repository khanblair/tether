use super::pack::{collect_reachable, make_pack};
use super::{
    BTreeMap, BTreeSet, CancellationToken, PushError, PushPhase, PushProgress, PushReport,
    PushRequest, RefResult, Repo, Transport, ZERO, validate_branch_name,
};

const REPORT_PREVIEW_LIMIT: usize = 300;

pub(super) fn advertise(
    request: &PushRequest,
    transport: &dyn Transport,
    progress: &dyn PushProgress,
) -> Result<BTreeMap<String, String>, PushError> {
    progress.update(PushPhase::Advertising, 0, None);
    let url = format!(
        "{}{}",
        receive_url(&request.remote_url),
        "/info/refs?service=git-receive-pack"
    );
    let bytes = transport.get(
        &url,
        BTreeMap::from([(
            String::from("accept"),
            String::from("application/x-git-receive-pack-advertisement"),
        )]),
    )?;
    parse_advertisement(&bytes)
}

pub(super) fn preflight(
    repo: &Repo,
    request: &PushRequest,
    remote: &BTreeMap<String, String>,
    cancel: &CancellationToken,
) -> Result<(), PushError> {
    for update in &request.updates {
        if cancel.is_cancelled() {
            return Err(PushError::Cancelled);
        }
        validate_destination(&update.dst)?;
        let old = remote.get(&update.dst).map_or(ZERO, String::as_str);
        if let Some(source) = &update.src {
            let new = repo_ref_exists(repo, source)?;
            ensure_fast_forward(repo, update.force, old, &new)?;
        }
    }
    Ok(())
}

pub(super) fn build_request(
    repo: &Repo,
    request: &PushRequest,
    remote: &BTreeMap<String, String>,
    progress: &dyn PushProgress,
    cancel: &CancellationToken,
) -> Result<Vec<u8>, PushError> {
    let mut commands = Vec::new();
    let mut objects = BTreeSet::new();
    let mut any_upload = false;
    let git = repo.inner().map_err(|_| PushError::SourceNotFound)?;
    for update in &request.updates {
        let old = remote.get(&update.dst).map_or(ZERO, String::as_str);
        let new = match &update.src {
            Some(source) => {
                any_upload = true;
                let id = repo_ref_exists(repo, source)?;
                collect_reachable(&git, id, &mut objects)?;
                id.to_string()
            }
            None => ZERO.to_owned(),
        };
        commands.extend(pkt_line(
            format!(
                "{old} {new} {}\0report-status side-band-64k agent=tether/0.0.4\n",
                update.dst
            )
            .as_bytes(),
        ));
    }
    if commands.is_empty() {
        return Err(PushError::InvalidRequest(String::from("no ref updates")));
    }
    commands.extend(b"0000");
    if !any_upload {
        return Ok(commands);
    }
    progress.update(PushPhase::Packing, 0, Some(objects.len() as u64));
    let pack = make_pack(&git, objects, remote, progress, cancel)?;
    commands.extend(pack);
    Ok(commands)
}

pub(super) fn parse_report(bytes: &[u8], request: &PushRequest) -> Result<PushReport, PushError> {
    if bytes.is_empty() && request.updates.iter().all(|u| u.src.is_none()) {
        return Ok(PushReport {
            updates: request
                .updates
                .iter()
                .map(|u| RefResult {
                    dst: u.dst.clone(),
                    accepted: true,
                })
                .collect(),
        });
    }
    let (text, sideband) = report_parts(bytes)?;
    let text = String::from_utf8_lossy(&text);
    if let Some(line) = text.lines().find(|line| line.starts_with("ng ")) {
        let mut fields = line[3..].splitn(2, ' ');
        let dst = fields.next().unwrap_or_default().to_owned();
        let ng_reason = fields.next().unwrap_or_default();
        return Err(PushError::Rejected {
            dst,
            reason: rejection_reason(&text, &sideband, ng_reason),
        });
    }
    if !text.contains("unpack ok") {
        return Err(PushError::Protocol);
    }
    let updates = request
        .updates
        .iter()
        .map(|u| RefResult {
            dst: u.dst.clone(),
            accepted: true,
        })
        .collect();
    Ok(PushReport { updates })
}

fn rejection_reason(text: &str, sideband: &[String], ng_reason: &str) -> String {
    let sideband_reason = sideband
        .iter()
        .map(|line| clean_remote_text(line))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if !sideband_reason.is_empty() {
        return sideband_reason;
    }
    let ng_reason = clean_remote_text(ng_reason);
    if !ng_reason.is_empty() {
        return ng_reason;
    }
    if let Some(status) = failed_unpack_status(text) {
        return format!("unpack failed: {status}");
    }
    fallback_reason(text)
}

fn clean_remote_text(value: &str) -> String {
    let characters = value.chars().collect::<Vec<_>>();
    let mut cleaned = String::with_capacity(value.len());
    let mut pending_space = false;
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        if character == '\x1b' {
            index = ansi_escape_end(&characters, index).unwrap_or(index + 1);
            continue;
        }
        if character.is_control()
            || matches!(character, '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}')
        {
            index += 1;
            continue;
        }
        if character.is_whitespace() {
            pending_space = !cleaned.is_empty();
            index += 1;
            continue;
        }
        if pending_space {
            cleaned.push(' ');
            pending_space = false;
        }
        cleaned.push(character);
        index += 1;
    }
    cleaned.trim().to_owned()
}

fn ansi_escape_end(characters: &[char], start: usize) -> Option<usize> {
    if characters.get(start + 1) != Some(&'[') {
        return None;
    }
    let mut end = start + 2;
    while characters
        .get(end)
        .is_some_and(|next| ('\x30'..='\x3f').contains(next) || ('\x20'..='\x2f').contains(next))
    {
        end += 1;
    }
    characters
        .get(end)
        .is_some_and(|next| ('\x40'..='\x7e').contains(next))
        .then_some(end + 1)
}

fn non_blank(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty()).then_some(value)
}

fn failed_unpack_status(text: &str) -> Option<&str> {
    text.lines().find_map(|line| {
        let status = line.strip_prefix("unpack ")?.trim();
        (status != "ok").then_some(status).and_then(non_blank)
    })
}

fn fallback_reason(text: &str) -> String {
    let escaped = text
        .escape_debug()
        .take(REPORT_PREVIEW_LIMIT)
        .collect::<String>();
    format!("the remote gave no reason (report: {escaped})")
}

fn report_parts(bytes: &[u8]) -> Result<(Vec<u8>, Vec<String>), PushError> {
    let mut text = Vec::new();
    let mut sideband = Vec::new();
    for packet in packets(bytes) {
        let packet = packet?;
        if packet.len() > 1 && matches!(packet[0], 1 | 2) {
            decode_sideband(&packet, &mut text, &mut sideband);
        } else {
            text.extend_from_slice(&packet);
        }
    }
    Ok((text, sideband))
}
fn decode_sideband(packet: &[u8], text: &mut Vec<u8>, sideband: &mut Vec<String>) {
    let nested = &packet[1..];
    let Ok(inner) = packets(nested).collect::<Result<Vec<_>, _>>() else {
        append_sideband(packet[0], nested, text, sideband);
        return;
    };
    if inner.is_empty() {
        append_sideband(packet[0], nested, text, sideband);
        return;
    }
    for line in inner {
        append_sideband(packet[0], &line, text, sideband);
    }
}
fn append_sideband(channel: u8, line: &[u8], text: &mut Vec<u8>, sideband: &mut Vec<String>) {
    if channel == 2 {
        sideband.push(String::from_utf8_lossy(line).trim().to_owned());
    }
    text.extend_from_slice(line);
}
fn parse_advertisement(bytes: &[u8]) -> Result<BTreeMap<String, String>, PushError> {
    let mut refs = BTreeMap::new();
    let mut remaining = bytes;
    while !remaining.is_empty() {
        if remaining.len() < 4 {
            return Err(PushError::Protocol);
        }
        let length = usize::from_str_radix(
            std::str::from_utf8(&remaining[..4]).map_err(|_| PushError::Protocol)?,
            16,
        )
        .map_err(|_| PushError::Protocol)?;
        if length == 0 {
            remaining = &remaining[4..];
            continue;
        }
        if length < 4 || length > remaining.len() {
            return Err(PushError::Protocol);
        }
        let line = String::from_utf8_lossy(&remaining[4..length]);
        remaining = &remaining[length..];
        if line.starts_with("# service=") || line.is_empty() {
            continue;
        }
        let line = line.trim_end_matches('\n');
        let (id, name) = line.split_once(' ').ok_or(PushError::Protocol)?;
        let name = name.split('\0').next().unwrap_or(name);
        if !name.ends_with("^{}") {
            refs.insert(name.to_owned(), id.to_owned());
        }
    }
    Ok(refs)
}

fn packets(mut bytes: &[u8]) -> impl Iterator<Item = Result<Vec<u8>, PushError>> + '_ {
    std::iter::from_fn(move || {
        if bytes.is_empty() {
            return None;
        }
        if bytes.len() < 4 {
            bytes = &[];
            return Some(Err(PushError::Protocol));
        }
        let length = usize::from_str_radix(std::str::from_utf8(&bytes[..4]).ok()?, 16).ok()?;
        if length == 0 {
            bytes = &[];
            return Some(Ok(Vec::new()));
        }
        if length < 4 || length > bytes.len() {
            bytes = &[];
            return Some(Err(PushError::Protocol));
        }
        let packet = bytes[4..length].to_vec();
        bytes = &bytes[length..];
        Some(Ok(packet))
    })
}

fn is_ancestor(repo: &Repo, old: &str, new: &str) -> bool {
    let Ok(git) = repo.inner() else {
        return false;
    };
    let Ok(old) = gix::hash::ObjectId::from_hex(old.as_bytes()) else {
        return false;
    };
    let Ok(new) = gix::hash::ObjectId::from_hex(new.as_bytes()) else {
        return false;
    };
    if new == old {
        return true;
    }
    let Ok(mut walk) = git
        .find_commit(new)
        .and_then(|commit| commit.ancestors().all())
    else {
        return false;
    };
    walk.any(|item| item.is_ok_and(|id| id.id() == old))
}

fn rejects_non_fast_forward(
    repo: &Repo,
    force: bool,
    old: &str,
    new: &gix::hash::ObjectId,
) -> bool {
    !force && old != ZERO && !is_ancestor(repo, old, &new.to_string())
}

fn ensure_fast_forward(
    repo: &Repo,
    force: bool,
    old: &str,
    new: &gix::hash::ObjectId,
) -> Result<(), PushError> {
    if rejects_non_fast_forward(repo, force, old, new) {
        Err(PushError::NonFastForward)
    } else {
        Ok(())
    }
}

pub(super) fn repo_ref_exists(repo: &Repo, name: &str) -> Result<gix::hash::ObjectId, PushError> {
    repo.inner()
        .map_err(|_| PushError::SourceNotFound)?
        .rev_parse_single(name)
        .map(gix::Id::detach)
        .map_err(|_| PushError::SourceNotFound)
}
fn validate_destination(dst: &str) -> Result<(), PushError> {
    let Some(branch) = dst.strip_prefix("refs/heads/") else {
        return Err(PushError::InvalidRequest(String::from(
            "remote ref is forbidden",
        )));
    };
    validate_branch_name(branch)
        .map_err(|_| PushError::InvalidRequest(String::from("remote ref is forbidden")))
}
pub(super) fn receive_url(url: &str) -> String {
    url.trim_end_matches('/').to_owned()
}
fn pkt_line(data: &[u8]) -> Vec<u8> {
    let mut out = format!("{:04x}", data.len() + 4).into_bytes();
    out.extend(data);
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{REPORT_PREVIEW_LIMIT, parse_advertisement, parse_report, pkt_line};
    use crate::push::{PushError, PushRequest, RefUpdate};

    fn request() -> PushRequest {
        PushRequest {
            remote_url: String::from("https://example.test/repo.git"),
            updates: vec![RefUpdate {
                src: Some(String::from("HEAD")),
                dst: String::from("refs/heads/main"),
                force: false,
            }],
        }
    }

    fn report(data: &[u8]) -> Vec<u8> {
        let mut bytes = pkt_line(data);
        bytes.extend_from_slice(b"0000");
        bytes
    }

    fn sideband_packet(channel: u8, data: &[u8]) -> Vec<u8> {
        let mut payload = vec![channel];
        payload.extend(pkt_line(data));
        pkt_line(&payload)
    }

    fn rejected_reason(bytes: &[u8]) -> String {
        match parse_report(bytes, &request()) {
            Err(PushError::Rejected { reason, .. }) => reason,
            result => panic!("expected rejected push, got {result:?}"),
        }
    }

    #[test]
    fn blank_ng_reason_uses_a_non_blank_fallback() {
        let reason = rejected_reason(&report(b"unpack ok\nng refs/heads/main \n"));

        assert!(reason.contains("no reason"));
        assert_eq!(reason.trim(), reason);
    }

    #[test]
    fn ng_without_a_reason_uses_a_non_blank_fallback() {
        let reason = rejected_reason(&report(b"ng refs/heads/main\n"));

        assert!(reason.contains("no reason"));
    }

    #[test]
    fn ng_reason_is_trimmed() {
        let reason = rejected_reason(&report(b"ng refs/heads/main hook declined \n"));

        assert_eq!(reason, "hook declined");
    }

    #[test]
    fn sideband_reason_wins_over_ng_reason() {
        let mut bytes = sideband_packet(2, b"remote: error: GH013 rules\n");
        bytes.extend(pkt_line(b"ng refs/heads/main hook declined\n"));
        bytes.extend_from_slice(b"0000");

        let reason = rejected_reason(&bytes);

        assert!(reason.contains("GH013"));
    }

    #[test]
    fn escape_only_sideband_reason_uses_ng_reason() {
        let mut bytes = sideband_packet(2, b"\x1b[K\n");
        bytes.extend(pkt_line(b"ng refs/heads/main hook declined\n"));
        bytes.extend_from_slice(b"0000");

        assert_eq!(rejected_reason(&bytes), "hook declined");
    }

    #[test]
    fn ansi_sequences_are_removed_from_sideband_reason() {
        let mut bytes = sideband_packet(2, b"\x1b[1;31mremote: error: GH013 rules\x1b[m\n");
        bytes.extend(pkt_line(b"ng refs/heads/main hook declined\n"));
        bytes.extend_from_slice(b"0000");

        assert_eq!(rejected_reason(&bytes), "remote: error: GH013 rules");
    }

    #[test]
    fn zero_width_only_sideband_reason_uses_report_preview() {
        let mut bytes = sideband_packet(2, "\u{200b}\n".as_bytes());
        bytes.extend(pkt_line(b"ng refs/heads/main\n"));
        bytes.extend_from_slice(b"0000");

        let reason = rejected_reason(&bytes);

        assert!(reason.contains("no reason"));
        assert!(reason.contains("\\u{200b}"));
    }

    #[test]
    fn escape_only_ng_reason_uses_report_preview() {
        let reason = rejected_reason(&report(b"ng refs/heads/main \x1b[K\n"));

        assert!(reason.contains("no reason"));
    }

    #[test]
    fn sideband_lines_are_joined_with_one_space() {
        let mut bytes = sideband_packet(2, b"remote: one\n");
        bytes.extend(sideband_packet(2, b"remote: two\n"));
        bytes.extend(pkt_line(b"ng refs/heads/main\n"));
        bytes.extend_from_slice(b"0000");

        assert_eq!(rejected_reason(&bytes), "remote: one remote: two");
    }

    #[test]
    fn unpack_status_is_used_when_ng_has_no_reason() {
        let reason = rejected_reason(&report(
            b"unpack missing necessary objects\nng refs/heads/main\n",
        ));

        assert_eq!(reason, "unpack failed: missing necessary objects");
    }

    #[test]
    fn fallback_report_preview_is_cut_to_the_limit() {
        let text = format!(
            "unpack ok\nng refs/heads/main \n{}\n",
            "x".repeat(REPORT_PREVIEW_LIMIT),
        );
        let reason = rejected_reason(&report(text.as_bytes()));
        let preview = reason
            .strip_prefix("the remote gave no reason (report: ")
            .and_then(|value| value.strip_suffix(')'))
            .expect("fallback report preview");

        assert_eq!(preview.chars().count(), REPORT_PREVIEW_LIMIT);
        assert!(preview.contains("\\n"));
    }

    #[test]
    fn successful_report_returns_ok() {
        let result = parse_report(&report(b"unpack ok\nok refs/heads/main\n"), &request())
            .expect("successful push report");

        assert_eq!(result.updates.len(), 1);
        assert!(result.updates[0].accepted);
    }

    #[test]
    fn advertisement_reads_refs_after_the_service_flush() {
        let oid = "1111111111111111111111111111111111111111";
        let mut bytes = pkt_line(b"# service=git-receive-pack\n");
        bytes.extend_from_slice(b"0000");
        bytes.extend(pkt_line(
            format!("{oid} refs/heads/main\0report-status side-band-64k\n").as_bytes(),
        ));
        bytes.extend_from_slice(b"0000");

        let refs = parse_advertisement(&bytes).expect("advertisement");

        assert_eq!(
            refs,
            BTreeMap::from([(String::from("refs/heads/main"), oid.into())])
        );
    }

    #[test]
    fn advertisement_reads_multiple_refs_and_ignores_peeled_refs() {
        let commit = "2222222222222222222222222222222222222222";
        let tag = "3333333333333333333333333333333333333333";
        let peeled = "4444444444444444444444444444444444444444";
        let mut bytes = pkt_line(b"# service=git-receive-pack\n");
        bytes.extend_from_slice(b"0000");
        bytes.extend(pkt_line(format!("{commit} refs/heads/main\n").as_bytes()));
        bytes.extend_from_slice(b"0000");
        bytes.extend(pkt_line(format!("{tag} refs/tags/v1\n").as_bytes()));
        bytes.extend(pkt_line(format!("{peeled} refs/tags/v1^{{}}\n").as_bytes()));
        bytes.extend_from_slice(b"0000");

        let refs = parse_advertisement(&bytes).expect("advertisement");

        assert_eq!(
            refs,
            BTreeMap::from([
                (String::from("refs/heads/main"), commit.into()),
                (String::from("refs/tags/v1"), tag.into()),
            ])
        );
    }

    #[test]
    fn empty_advertisement_has_no_refs() {
        let mut bytes = pkt_line(b"# service=git-receive-pack\n");
        bytes.extend_from_slice(b"0000");
        bytes.extend(pkt_line(
            b"0000000000000000000000000000000000000000 capabilities^{}\0report-status\n",
        ));
        bytes.extend_from_slice(b"0000");

        assert!(
            parse_advertisement(&bytes)
                .expect("empty advertisement")
                .is_empty()
        );
    }
}
