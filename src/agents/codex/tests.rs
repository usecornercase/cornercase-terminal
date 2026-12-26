use rstest::rstest;

use super::*;

mod codex_title {
    use super::*;

    #[rstest]
    #[case::starting("⠏ ⠏ | shop", false, Activity::Working)]
    #[case::working("⠴ Check example.com status | shop", false, Activity::Working)]
    #[case::approval("[ ! ] Action Required | Check example.com status | shop", true, Activity::Waiting)]
    #[case::approval_blinking("[ . ] Action Required | Check example.com status | shop", true, Activity::Waiting)]
    #[case::finished("Check example.com status | shop", false, Activity::Idle)]
    #[case::fresh("shop", false, Activity::Idle)]
    #[case::no_activity_in_the_title("shop", true, Activity::Working)]
    #[case::approval_without_a_turn("[ ! ] Action Required | shop", false, Activity::Waiting)]
    #[case::empty("", false, Activity::Idle)]
    fn shows_what_codex_is_doing(#[case] title: &str, #[case] turn: bool, #[case] expected: Activity) {
        assert_eq!(activity(title, turn), expected);
    }
}

#[rstest]
#[case::switch(CodexResume::Registered("other".into()))]
#[case::clear(CodexResume::Cleared)]
fn an_old_worker_cannot_restore_the_record_after_new_identity(#[case] report: CodexResume) {
    let mut reader = Reader::default();
    let mut look = crate::agents::context::tests::pane_look(1);
    look.args = vec!["codex".into()];
    let lookup = |report| crate::agents::context::CodexLook {
        report,
        system_home: None,
        accounts_root: std::path::Path::new("accounts"),
        assigned_name: None,
    };
    let original = CodexResume::Registered("first".into());
    let selected = || rollout::Selected {
        path: PathBuf::from("first.jsonl"),
        account: Some(CodexAccount::System),
        supersedes_launch: false,
    };
    look.codex = Some(lookup(&original));
    let mut shown = None;
    reader.request(&look, &mut shown);
    reader.select(Some(selected()));
    let old = reader.generation;
    assert!(reader.rollout.is_some());
    assert_eq!(reader.account(), Some(&CodexAccount::System));
    reader.finding.start(move || (old, rollout::Fallback::default(), Some(selected())));

    look.codex = Some(lookup(&report));
    reader.request(&look, &mut shown);
    crate::test_util::wait_until("the old worker replies", || {
        reader.poll();
        !reader.finding.running()
    });

    assert_eq!(shown, None);
    assert!(reader.rollout.is_none());
    assert_eq!(reader.account(), None);
    assert_eq!(reader.record(), None);
    assert_eq!(reader.conversation(), None);
    assert!(!reader.keeps_resume("first"));
}
