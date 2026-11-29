#![cfg(unix)]

use super::*;
use crate::error::Error;
use crate::test_util::{TempDir, fake_gh};

const LIST: &str = r#"[{"author":{"login":"ana","is_bot":false},"labels":[{"name":"bug","color":"d73a4a"}],
        "assignees":[{"login":"luis"}],"number":482,"title":"Returns page crashes","state":"OPEN",
        "updatedAt":"2026-09-19T12:50:24Z","url":"https://github.com/acme/shop/issues/482"}]"#;

fn gh_printing(tmp: &TempDir, json: &str) -> std::path::PathBuf {
    fake_gh(tmp.path(), &format!("echo \"$@\" > args; cat <<'EOF'\n{json}\nEOF"))
}

fn args(tmp: &TempDir) -> String {
    std::fs::read_to_string(tmp.path().join("args")).expect("args").trim().to_string()
}

mod list {
    use super::*;

    #[test]
    fn reads_what_gh_prints() {
        let tmp = TempDir::new();
        let gh = gh_printing(&tmp, LIST);

        let issues = list(&gh, tmp.path(), &Query::default(), &Page::default()).expect("list").issues;

        let expected = Issue {
            labels: vec!["bug".into()],
            assignees: vec!["luis".into()],
            updated_at: "2026-09-19T12:50:24Z".into(),
            url: "https://github.com/acme/shop/issues/482".into(),
            ..crate::issues::issue(Source::Github, 482, "Returns page crashes")
        };
        assert_eq!(issues, [expected]);
    }

    #[test]
    fn asks_for_open_issues_by_default() {
        let tmp = TempDir::new();
        list(&gh_printing(&tmp, "[]"), tmp.path(), &Query::default(), &Page::default()).expect("list");
        assert_eq!(args(&tmp), format!("issue list --state open --limit 100 --json {LIST_FIELDS}"));
    }

    #[test]
    fn closed_and_people_change_the_query() {
        let tmp = TempDir::new();
        let query = Query { closed: true, people: [Who::Me, Who::Person("bo".into())] };
        list(&gh_printing(&tmp, "[]"), tmp.path(), &query, &Page::default()).expect("list");
        assert_eq!(
            args(&tmp),
            format!("issue list --state all --limit 100 --json {LIST_FIELDS} --assignee @me --author bo")
        );
    }

    #[test]
    fn people_are_the_assignable_users_of_the_repo() {
        let tmp = TempDir::new();
        let gh = fake_gh(tmp.path(), "echo \"$@\" > args; printf 'zoe\\nana\\n'");

        let found = people(&gh, tmp.path()).expect("people");

        assert_eq!(found.iter().map(|p| p.handle.as_str()).collect::<Vec<_>>(), ["ana", "zoe"]);
        assert_eq!(args(&tmp), "api repos/{owner}/{repo}/assignees --paginate --jq .[].login");
    }

    #[test]
    fn a_closed_issue_says_so() {
        let tmp = TempDir::new();
        let json = r#"[{"number":1,"title":"x","state":"CLOSED","author":null,"url":"u"}]"#;
        let issue = list(&gh_printing(&tmp, json), tmp.path(), &Query::default(), &Page::default())
            .expect("list")
            .issues
            .remove(0);
        assert_eq!((issue.closed, issue.state.as_str(), issue.author.as_str()), (true, "closed", ""));
    }

    #[test]
    fn reports_the_first_line_gh_prints() {
        let tmp = TempDir::new();
        let gh = fake_gh(tmp.path(), "echo >&2; echo 'no git remotes found' >&2; echo more >&2; exit 1");

        let err = list(&gh, tmp.path(), &Query::default(), &Page::default()).expect_err("gh fails");

        assert_eq!(err.to_string(), "no git remotes found");
    }

    #[test]
    fn says_when_gh_is_missing() {
        let tmp = TempDir::new();
        let err = list(&tmp.path().join("gh"), tmp.path(), &Query::default(), &Page::default()).expect_err("no gh");
        assert!(matches!(err, Error::RunGh(_)), "{err:?}");
    }

    #[test]
    fn rejects_other_output() {
        let tmp = TempDir::new();
        let err = list(&gh_printing(&tmp, "not json"), tmp.path(), &Query::default(), &Page::default())
            .expect_err("bad output");
        assert!(matches!(err, Error::GhOutput(_)), "{err:?}");
    }
}

mod pages {
    use rstest::rstest;

    use super::*;

    fn rows(count: usize) -> String {
        let rows: Vec<String> =
            (1..=count).map(|n| format!(r#"{{"number":{n},"title":"t{n}","state":"OPEN","url":"u"}}"#)).collect();
        format!("[{}]", rows.join(","))
    }

    fn page(search: &str, after: Option<&str>) -> Page {
        Page { search: search.into(), after: after.map(String::from) }
    }

    #[test]
    fn a_search_is_one_argument_after_the_filters() {
        let tmp = TempDir::new();
        let query = Query { closed: false, people: [Who::Me, Who::Anyone] };
        list(&gh_printing(&tmp, "[]"), tmp.path(), &query, &page("-login fails", None)).expect("list");
        assert_eq!(
            args(&tmp),
            format!("issue list --state open --limit 100 --json {LIST_FIELDS} --assignee @me --search=-login fails")
        );
    }

    #[test]
    fn a_later_page_asks_for_more_rows_and_keeps_those_after_the_offset() {
        let tmp = TempDir::new();

        let listed =
            list(&gh_printing(&tmp, &rows(150)), tmp.path(), &Query::default(), &page("", Some("100"))).expect("list");

        assert!(args(&tmp).contains("--limit 200"), "{}", args(&tmp));
        let numbers: Vec<u64> = listed.issues.iter().map(|issue| issue.number).collect();
        assert_eq!(numbers, (101..=150).collect::<Vec<_>>());
        assert_eq!(listed.next, None);
    }

    #[test]
    fn a_page_near_the_cap_asks_for_no_more_than_the_cap() {
        let tmp = TempDir::new();

        let listed =
            list(&gh_printing(&tmp, &rows(1000)), tmp.path(), &Query::default(), &page("", Some("950"))).expect("list");

        assert!(args(&tmp).contains("--limit 1000 "), "{}", args(&tmp));
        assert_eq!((listed.issues.len(), listed.next), (50, None));
    }

    #[rstest]
    #[case::a_full_first_page(None, 100, Some("100"))]
    #[case::a_short_first_page(None, 99, None)]
    #[case::a_full_later_page(Some("100"), 200, Some("200"))]
    #[case::the_last_page_gh_can_reach(Some("900"), 1000, None)]
    fn next_follows_a_full_page(#[case] after: Option<&str>, #[case] printed: usize, #[case] next: Option<&str>) {
        let tmp = TempDir::new();
        let listed =
            list(&gh_printing(&tmp, &rows(printed)), tmp.path(), &Query::default(), &page("", after)).expect("list");
        assert_eq!(listed.next.as_deref(), next);
    }

    #[rstest]
    #[case::no_number("abc")]
    #[case::the_cap("1000")]
    #[case::past_the_cap("50000")]
    #[case::the_largest_number("18446744073709551615")]
    fn a_page_gh_cannot_give_is_refused_without_running_gh(#[case] after: &str) {
        let tmp = TempDir::new();

        let err = list(&gh_printing(&tmp, "[]"), tmp.path(), &Query::default(), &page("", Some(after)))
            .expect_err("bad page");

        assert_eq!(err.to_string(), bad_page(Source::Github).to_string());
        assert!(!tmp.path().join("args").exists());
    }
}

mod view {
    use super::*;

    const VIEW: &str = r#"{"number":482,"title":"Returns page crashes","state":"OPEN","labels":[{"name":"bug"}],
            "assignees":[{"login":"luis"}],"author":{"login":"ana"},"updatedAt":"","url":"u",
            "body":"It **crashes**.","comments":[{"author":{"login":"bo"},"body":"Same here","createdAt":"2026-09-20T10:00:00Z"},
            {"author":{"login":"x"},"body":"  ","createdAt":""}]}"#;

    #[test]
    fn reads_the_body_and_the_comments() {
        let tmp = TempDir::new();

        let detail = view(&gh_printing(&tmp, VIEW), tmp.path(), 482).expect("view");

        assert_eq!(
            detail,
            Detail {
                info: vec!["open".into(), "bug".into(), "assigned to @luis".into(), "opened by @ana".into()],
                body: "It **crashes**.".into(),
                comments: vec![Comment {
                    author: "bo".into(),
                    created_at: "2026-09-20T10:00:00Z".into(),
                    body: "Same here".into()
                }],
            }
        );
    }

    #[test]
    fn asks_gh_for_that_issue() {
        let tmp = TempDir::new();
        view(&gh_printing(&tmp, VIEW), tmp.path(), 482).expect("view");
        assert_eq!(args(&tmp), format!("issue view 482 --json {VIEW_FIELDS}"));
    }
}
