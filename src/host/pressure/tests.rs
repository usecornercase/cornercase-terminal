use rstest::rstest;

use super::*;

#[rstest]
#[case::both_keys("memory=high,cpu=normal", Level::High, Level::Normal)]
#[case::one_key("cpu=critical", Level::Unknown, Level::Critical)]
#[case::upper_case_and_spaces(" Memory = CRITICAL , CPU = High ", Level::Critical, Level::High)]
#[case::a_level_it_does_not_know("memory=severe,cpu=high", Level::Unknown, Level::High)]
#[case::garbage("whatever", Level::Unknown, Level::Unknown)]
fn given_levels(#[case] value: &str, #[case] memory: Level, #[case] cpu: Level) {
    assert_eq!(given(value), PressureInfo { memory, cpu });
}
