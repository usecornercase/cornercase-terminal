use super::*;

#[test]
fn a_refusal_is_not_a_lost_connection() {
    assert!(remembered(&Error::NoRoom("no machine has room".into())).is_none());
    assert!(remembered(&Error::StaleBoot("it restarted".into())).is_none());
}

#[test]
fn a_gone_server_is_remembered() {
    assert!(matches!(remembered(&Error::ServerGone), Some(Error::ServerGone)));
}
