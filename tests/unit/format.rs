use codebase_stats::format::*;
use std::time::{Duration, UNIX_EPOCH};

#[test]
fn formats_bytes_and_numbers() {
    assert_eq!(human_bytes(512), "512 B");
    assert_eq!(human_bytes(2048), "2.0 KB");
    assert_eq!(num(1_234_567), "1,234,567");
}

#[test]
fn formats_epoch_dates() {
    assert_eq!(fmt_time(UNIX_EPOCH), "1970-01-01 00:00");
    assert_eq!(
        fmt_time(UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
        "2023-11-14 22:13"
    );
}

#[test]
fn escapes_html_and_json() {
    assert_eq!(html_escape("<a & 'b'>"), "&lt;a &amp; &#39;b&#39;&gt;");
    assert_eq!(json_escape("a\"b\\c"), "a\\\"b\\\\c");
}
