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

#[test]
fn a_turn_keeps_the_highest_measure_of_its_tree() {
    const SIZE: usize = 64 << 20;
    let own = i32::try_from(std::process::id()).expect("pid fits");
    let before = measure(&[(1, own)])[0].1.expect("before");
    let mut block = vec![0_u8; SIZE];
    for at in (0..SIZE).step_by(4096) {
        block[at] = 1;
    }
    let after = measure(&[(1, own)])[0].1.expect("after");
    std::hint::black_box(&block);

    let now = std::time::Instant::now();
    let mut turns = crate::heavy::Turns::default();
    let turn = turns.ask(crate::heavy::Asked::default(), now);
    turns.start_now(turn, now).expect("starts");
    turns.measured(turn, Some(before), now);
    turns.measured(turn, Some(after), now);
    turns.measured(turn, Some(before), now);

    let (peak, _) = turns.get(turn).and_then(|found| found.ran(now)).expect("it ran");
    assert!(peak.saturating_sub(before) > (SIZE / 2) as u64, "{before} -> {after}");
}
