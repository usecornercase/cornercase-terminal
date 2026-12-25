use rstest::rstest;

use super::*;
use crate::test_util::{TempDir, fixture};

const A: &str = "019a1234-5678-7000-8000-000000000001";
const B: &str = "019a1234-5678-7000-8000-000000000002";
const CONTEXT: &str = fixture!("codex/0.160.0/context.jsonl");

fn root(dir: &Path, id: &str, suffix: &str, header: &str) -> PathBuf {
    let path = dir.join(format!("rollout-2026-10-05T12-00-00-{id}{suffix}.jsonl"));
    std::fs::write(&path, CONTEXT.replace(A, header)).expect("write fixture");
    path
}

#[rstest]
#[case::one("", A, true)]
#[case::with_suffix("_rollout", A, true)]
#[case::bad_header("", B, false)]
fn exact_selection_uses_both_the_filename_and_header(#[case] suffix: &str, #[case] header: &str, #[case] known: bool) {
    let dir = TempDir::new();
    let asked = root(dir.path(), A, suffix, header);
    let unrelated = root(dir.path(), B, "", B);
    assert_eq!(Held(vec![unrelated, asked.clone()]).exact(A), known.then_some(asked));
}

#[test]
fn exact_selection_cannot_choose_between_two_matching_filenames() {
    let dir = TempDir::new();
    let first = root(dir.path(), A, "", A);
    let duplicate = root(dir.path(), A, "_duplicate", A);
    assert_eq!(Held(vec![first, duplicate]).exact(A), None);
}

#[test]
fn a_direct_switch_supersedes_startup_but_conflicting_live_evidence_stays_unknown() {
    let dir = TempDir::new();
    let switched = root(dir.path(), B, "", B);
    let args = ["resume".into(), A.into()];
    let direct = || Held(vec![switched.clone()]);
    let found =
        Lookup::default().client_held(direct(), dir.path(), Some(&args)).expect("the client holds the new root");
    assert_eq!(found.path, switched);
    assert!(found.supersedes_launch);
    let reported = Lookup { report: CodexResume::Registered(A.into()), ..Lookup::default() };
    assert!(reported.client_held(direct(), dir.path(), Some(&args)).is_none());
}

#[test]
fn an_assigned_account_keeps_its_name_when_its_home_is_elsewhere() {
    let dir = TempDir::new();
    let path = root(dir.path(), A, "", A);
    let lookup =
        Lookup { assigned: Some(dir.path().to_path_buf()), assigned_name: Some("office".into()), ..Lookup::default() };
    let discovered = dir.path().canonicalize().expect("canonical home from discovery");
    let selected = lookup.client_held(Held(vec![path]), &discovered, None).expect("assigned home matches");
    assert_eq!(selected.account, Some(CodexAccount::Named("office".into())));
}

#[test]
fn a_shared_folder_blocks_new_folder_evidence_and_preserves_a_known_path_for_the_same_client() {
    let mut fallback = Fallback::default();
    let (a, b) = (PathBuf::from("first"), PathBuf::from("second"));
    let select = |fallback: &mut Fallback, client, alone, path: &Path| {
        fallback.select(client, alone, None, (vec![path.into()], SystemTime::UNIX_EPOCH))
    };
    assert_eq!(select(&mut fallback, 1, true, &a), Some(a.clone()));
    fallback.observe(false);
    assert_eq!(select(&mut fallback, 1, false, &a), None);
    assert_eq!(select(&mut fallback, 1, true, &b), None);
    assert_eq!(select(&mut fallback, 2, true, &a), None);
    assert_eq!(select(&mut fallback, 1, true, &a), Some(a));
}

#[test]
fn a_peer_naming_the_known_thread_revokes_folder_recovery() {
    let dir = TempDir::new();
    let a = root(dir.path(), A, "", A);
    let recent = || (vec![a.clone()], SystemTime::UNIX_EPOCH);
    let mut fallback = Fallback::default();
    assert_eq!(fallback.select(1, true, None, recent()), Some(a.clone()));
    assert!(fallback.observe_peer(&["resume".into(), A.into()], true, |_| None, dir.path()));
    fallback.observe(false);
    assert_eq!(fallback.select(1, true, None, recent()), None);
}

#[rstest::rstest]
#[case::another_home(Some("other"), Some("here"), None)]
#[case::same_folder(Some("home"), Some("here"), Some(true))]
#[case::another_folder(Some("home"), Some("there"), Some(false))]
#[case::unreadable_folder(Some("home"), None, Some(true))]
#[case::unreadable_home_and_folder(None, None, None)]
#[case::unreadable_home_in_another_folder(None, Some("there"), Some(false))]
#[case::unreadable_home_in_the_same_folder(None, Some("here"), Some(true))]
fn a_peer_counts_as_here_unless_it_is_proven_to_be_elsewhere(
    #[case] home: Option<&str>,
    #[case] folder: Option<&str>,
    #[case] here: Option<bool>,
) {
    let scene = (Path::new("home"), Path::new("here"));
    assert_eq!(peer_here(home.map(Path::new), folder.map(PathBuf::from), scene), here);
}
