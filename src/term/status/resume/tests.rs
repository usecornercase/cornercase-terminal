use rstest::rstest;

use super::*;

const TOKEN: &str = "83920123456789012345678901234567";
const ID: &str = "019a1234-5678-7000-8000-000000000001";
const TIME: u64 = 1_791_201_606;

#[test]
fn only_a_change_of_report_invalidates_a_move() {
    let mut reports = Reports::default();
    reports.credential(credential());
    reports.process(Some(42));
    let now = UNIX_EPOCH.elapsed().expect("clock").as_secs();
    let send = |reports: &mut Reports, body: &str| {
        let frame = signed(&format!("pid=42:time={now}:{body}"));
        reports.accept(&frame, frame.len());
    };
    let a = format!("argv={}", encoded_argv(ID));
    let revision = reports.revision();
    send(&mut reports, &a);
    assert!(revision.upgrade().is_none());
    let first = reports.revision();
    send(&mut reports, &a);
    send(&mut reports, "clear=0");
    assert!(first.upgrade().is_some());
    send(&mut reports, &format!("argv={}", encoded_argv("019a1234-5678-7000-8000-000000000002")));
    send(&mut reports, &a);
    assert!(first.upgrade().is_none());
    let again = reports.revision();
    send(&mut reports, "clear=1");
    assert!(again.upgrade().is_none());
    let cleared = reports.revision();
    reports.reset();
    assert!(cleared.upgrade().is_none());
}

#[test]
#[cfg(unix)]
fn reads_the_fixed_codex_protocol_vector() {
    let report = concat!(
        "pid=42:time=1791201606:argv=L2Jpbi9jb2RleA==,cmVzdW1l,",
        "MDE5YTEyMzQtNTY3OC03MDAwLTgwMDAtMDAwMDAwMDAwMDAx,LS1uby1kYWVtb24=:cwd=L3dvcms=",
        ":mac=e37236cdddc5523e0c81746f5fa3398b14e63ffd3f212344e30d58fd2655de13"
    );
    assert_eq!(parse(report, &Credential(TOKEN.into()), 42, TIME), Some((TIME, CodexResume::Registered(ID.into()))));
}

#[rstest]
#[case::arm64("/some/bin/codex-aarch64-apple-darwin", true)]
#[case::x64("/some/bin/codex-x86_64-apple-darwin", true)]
#[case::unrecognized("/some/bin/codex-helper", false)]
#[cfg(unix)]
fn the_signed_report_can_name_the_canonical_executable_behind_a_symlink(#[case] exe: &str, #[case] accepts: bool) {
    let args = [exe, "resume", ID].map(|arg| STANDARD.encode(arg)).join(",");
    let text = signed(&format!("pid=42:time={TIME}:argv={args}"));
    let expected = accepts.then(|| (TIME, CodexResume::Registered(ID.into())));
    assert_eq!(parse(&text, &credential(), 42, TIME), expected);
}

pub(in crate::term::status) fn credential() -> Credential {
    Credential(TOKEN.into())
}

pub(in crate::term::status) fn encoded_argv(id: &str) -> String {
    let exe = if cfg!(windows) { r"C:\bin\codex" } else { "/bin/codex" };
    [exe, "resume", id].map(|arg| STANDARD.encode(arg)).join(",")
}

pub(in crate::term::status) fn signed(body: &str) -> String {
    let mac = crate::text::hex(&Sha256::digest(format!("{body}:{TOKEN}")));
    format!("{body}:mac={mac}")
}

#[rstest]
#[case::different_pid(41, TIME)]
#[case::old(42, TIME + 61)]
#[case::future(42, TIME - 61)]
fn a_valid_digest_only_applies_to_the_foreground_at_receipt(#[case] pid: i32, #[case] now: u64) {
    let text = signed(&format!("pid=42:time={TIME}:argv={}", encoded_argv(ID)));
    assert_eq!(parse(&text, &credential(), pid, now), None);
}

#[rstest]
#[case::unknown("clear=1:extra=1")]
#[case::duplicate("clear=1:clear=1")]
#[case::not_clear("clear=0")]
#[case::bad_encoding("argv=L2J%")]
#[case::relative_executable("argv=Y29kZXg=,cmVzdW1l,MDE5YTEyMzQtNTY3OC03MDAwLTgwMDAtMDAwMDAwMDAwMDAx")]
fn malformed_fields_do_not_register(#[case] data: &str) {
    let text = signed(&format!("pid=42:time={TIME}:{data}"));
    assert_eq!(parse(&text, &credential(), 42, TIME), None);
}

#[test]
fn rejects_another_panes_report_and_a_noncanonical_id() {
    let body = format!("pid=42:time={TIME}:argv={}", encoded_argv(ID));
    let text = signed(&body);
    assert_eq!(parse(&text, &Credential("a".repeat(32)), 42, TIME), None);
    assert_eq!(parse(&text.to_ascii_uppercase(), &credential(), 42, TIME), None);
    let no_hyphens = ID.replace('-', "0");
    let text = signed(&format!("pid=42:time={TIME}:argv={}", encoded_argv(&no_hyphens)));
    assert_eq!(parse(&text, &credential(), 42, TIME), None);
}
