use super::*;

#[test]
fn a_running_process_is_measured_with_its_tree() {
    let own = i32::try_from(std::process::id()).expect("pid fits");
    let measured = measure(&[(4, own)]);
    assert!(matches!(measured.as_slice(), [(4, Some(used))] if *used > 0), "{measured:?}");
}

#[test]
fn a_process_that_is_gone_cannot_be_measured() {
    assert_eq!(measure(&[(5, i32::MAX - 7)]), vec![(5, None)]);
}
