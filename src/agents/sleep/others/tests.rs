use super::*;

const SHELL: i32 = 10;
const AGENT: i32 = 20;
const GITSTATUSD: i32 = 40;
const WRAPPER: i32 = 41;
const UNNAMED: i32 = 43;

fn watch(agent: Option<i32>, late: bool) -> Watch {
    Watch { pane: 1, shell: Some(SHELL), agent, late }
}

fn born(pid: i32) -> Option<u64> {
    match pid {
        AGENT => Some(per_second_at(100)),
        21 | 30 | GITSTATUSD | WRAPPER | UNNAMED => Some(per_second_at(101)),
        22 => Some(per_second_at(400)),
        _ => None,
    }
}

fn named(pid: i32) -> Option<String> {
    match pid {
        GITSTATUSD => Some("gitstatusd-linu".into()),
        WRAPPER => Some("zsh".into()),
        UNNAMED => None,
        _ => Some("node".into()),
    }
}

fn judged(tree: &[(i32, i32)], watch: &Watch) -> Option<Others> {
    judge(tree, watch, &Probe { started: &born, name: &named })
}

fn unstamped(tree: &[(i32, i32)], watch: &Watch) -> Option<Others> {
    judge(tree, watch, &Probe { started: &|_| None, name: &named })
}

fn per_second_at(seconds: u64) -> u64 {
    seconds * imp::per_second()
}

mod beside_the_agent {
    use super::*;

    #[test]
    fn an_agent_alone_under_its_shell_leaves_nothing_behind() {
        assert_eq!(judged(&[(AGENT, SHELL)], &watch(Some(AGENT), false)), None);
    }

    #[test]
    fn the_agents_own_children_are_its_own() {
        assert_eq!(judged(&[(AGENT, SHELL), (21, AGENT)], &watch(Some(AGENT), false)), None);
    }

    #[test]
    fn a_shell_between_the_shell_and_the_agent_is_not_something_else() {
        assert_eq!(judged(&[(15, SHELL), (AGENT, 15)], &watch(Some(AGENT), false)), None);
    }

    #[test]
    fn a_job_the_shell_started_beside_the_agent_stops_a_sleep() {
        let tree = [(AGENT, SHELL), (30, SHELL)];

        assert_eq!(judged(&tree, &watch(Some(AGENT), false)), Some(Others::Beside));
    }

    #[test]
    fn without_a_known_agent_any_process_under_the_shell_stops_a_sleep() {
        assert_eq!(judged(&[(30, SHELL)], &watch(None, false)), Some(Others::Beside));
    }
}

mod the_shells_own_helpers {
    use super::*;

    #[test]
    fn gitstatusd_under_the_shell_is_the_shells_own() {
        let tree = [(AGENT, SHELL), (GITSTATUSD, SHELL)];

        assert_eq!(judged(&tree, &watch(Some(AGENT), false)), None);
    }

    #[test]
    fn a_shell_that_only_runs_gitstatusd_is_the_shells_own() {
        let tree = [(AGENT, SHELL), (WRAPPER, SHELL), (GITSTATUSD, WRAPPER)];

        assert_eq!(judged(&tree, &watch(Some(AGENT), false)), None);
    }

    #[test]
    fn a_shell_that_also_runs_something_else_is_not() {
        let tree = [(AGENT, SHELL), (WRAPPER, SHELL), (GITSTATUSD, WRAPPER), (30, WRAPPER)];

        assert_eq!(judged(&tree, &watch(Some(AGENT), false)), Some(Others::Beside));
    }

    #[test]
    fn a_shell_with_nothing_under_it_is_a_job_of_its_own() {
        let tree = [(AGENT, SHELL), (WRAPPER, SHELL)];

        assert_eq!(judged(&tree, &watch(Some(AGENT), false)), Some(Others::Beside));
    }

    #[test]
    fn a_process_whose_name_cannot_be_read_is_not_a_helper() {
        let tree = [(AGENT, SHELL), (UNNAMED, SHELL)];

        assert_eq!(judged(&tree, &watch(Some(AGENT), false)), Some(Others::Beside));
    }
}

mod late_children {
    use super::*;

    #[test]
    fn a_child_started_with_the_agent_is_one_of_its_servers() {
        assert_eq!(judged(&[(AGENT, SHELL), (21, AGENT)], &watch(Some(AGENT), true)), None);
    }

    #[test]
    fn a_child_started_well_after_the_agent_is_background_work() {
        let tree = [(AGENT, SHELL), (21, AGENT), (22, 21)];

        assert_eq!(judged(&tree, &watch(Some(AGENT), true)), Some(Others::Late));
    }

    #[test]
    fn an_agent_that_reports_its_background_work_is_not_judged_by_time() {
        let tree = [(AGENT, SHELL), (22, AGENT)];

        assert_eq!(judged(&tree, &watch(Some(AGENT), false)), None);
    }
}

mod unknown_readings {
    use super::*;

    #[test]
    fn a_pane_without_a_shell_pid_cannot_be_read() {
        let watch = Watch { pane: 1, shell: None, agent: Some(AGENT), late: false };

        assert_eq!(read(&watch), Some(Others::Unread));
    }

    #[test]
    fn an_empty_tree_is_a_reading_that_failed() {
        assert_eq!(judged(&[], &watch(Some(AGENT), false)), Some(Others::Unread));
        assert_eq!(judged(&[], &watch(None, false)), Some(Others::Unread));
    }

    #[test]
    fn a_tree_without_the_agent_is_a_reading_that_failed() {
        assert_eq!(judged(&[(21, SHELL)], &watch(Some(AGENT), false)), Some(Others::Unread));
    }

    #[test]
    fn a_tree_cut_at_its_limit_is_a_reading_that_failed() {
        let children = (0..).map(|pid| (1_000 + pid, AGENT));
        let tree: Vec<(i32, i32)> =
            std::iter::once((AGENT, SHELL)).chain(children).take(process::MAX_DESCENDANTS).collect();

        assert_eq!(judged(&tree, &watch(Some(AGENT), false)), Some(Others::Unread));
        assert_eq!(judged(&tree[..tree.len() - 1], &watch(Some(AGENT), false)), None);
    }

    #[test]
    fn an_agent_whose_start_cannot_be_read_stops_a_sleep() {
        let tree = [(AGENT, SHELL), (21, AGENT)];

        assert_eq!(unstamped(&tree, &watch(Some(AGENT), true)), Some(Others::Unread));
    }

    #[test]
    fn a_child_whose_start_cannot_be_read_stops_a_sleep() {
        let tree = [(AGENT, SHELL), (21, AGENT), (23, AGENT)];

        assert_eq!(judged(&tree, &watch(Some(AGENT), true)), Some(Others::Unread));
        assert_eq!(judged(&tree, &watch(Some(AGENT), false)), None);
    }
}

#[cfg(unix)]
#[test]
fn a_real_family_is_read_with_its_start_times() {
    let family = crate::test_util::Family::new();
    let alone = Watch { pane: 1, shell: Some(family.pid()), agent: None, late: false };
    let agent = Watch { agent: family.child(), late: true, ..alone.clone() };

    assert_eq!(read(&alone), Some(Others::Beside));
    assert_eq!(read(&agent), None);
}
