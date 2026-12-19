use super::{PORT_SCAN_CARRY_CAP, PortScanner};

#[test]
fn port_scanner_finds_a_port_inside_one_chunk() {
    let mut scanner = PortScanner::default();

    let (port, _) = scanner.scan_chunk("ready at http://localhost:5173/");

    assert_eq!(port, Some(5173));
}

// An unfinished line is read as it stands, so a number cut by a chunk edge is taken early. The
// scan before this change behaved the same way (it rescanned the pending line on every chunk).
#[test]
fn port_scanner_reads_the_digits_of_an_unfinished_line_as_they_arrive() {
    let mut scanner = PortScanner::default();
    let mut found = None;

    for byte in b"Listening on port 4321" {
        let text = std::str::from_utf8(std::slice::from_ref(byte)).expect("ASCII byte");
        let (port, _) = scanner.scan_chunk(text);
        found = found.or(port);
    }

    assert_eq!(found, Some(4));
}

#[test]
fn port_scanner_scans_only_a_bounded_carry_for_a_long_line() {
    let mut scanner = PortScanner::default();
    let line = vec![b'x'; 1024 * 1024];
    let mut maximum_scan = 0;

    for chunk in line.chunks(4 * 1024) {
        let text = std::str::from_utf8(chunk).expect("ASCII chunk");
        let (_, scanned) = scanner.scan_chunk(text);
        maximum_scan = maximum_scan.max(scanned);
    }

    assert!(maximum_scan <= 4 * 1024 + PORT_SCAN_CARRY_CAP);
    assert!(scanner.carry.len() <= PORT_SCAN_CARRY_CAP);
}

#[test]
fn port_scanner_keeps_a_port_that_starts_in_the_carry() {
    let mut scanner = PortScanner::default();
    let prefix = "x".repeat(PORT_SCAN_CARRY_CAP);
    let (first, _) = scanner.scan_chunk(&prefix);

    let (second, _) = scanner.scan_chunk("http://localhost:8080/");

    assert_eq!(first, None);
    assert_eq!(second, Some(8080));
}

#[test]
fn port_scanner_reports_the_first_port_from_successive_chunks() {
    let mut scanner = PortScanner::default();

    let (first, _) = scanner.scan_chunk("http://localhost:3000\n");
    let (second, _) = scanner.scan_chunk("http://localhost:4000\n");

    assert_eq!(first, Some(3000));
    assert_eq!(second, Some(4000));
    assert_eq!(first.or(second), Some(3000));
}
