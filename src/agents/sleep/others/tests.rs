use super::*;

const SHELL: i32 = 10;
const AGENT: i32 = 20;

fn watch(agent: Option<i32>, late: bool) -> Watch {
    Watch { pane: 1, shell: Some(SHELL), agent, late }
}

fn born(pid: i32) -> Option<u64> {
    match pid {
        AGENT => Some(per_second_at(100)),
        21 => Some(per_second_at(101)),
        22 => Some(per_second_at(400)),
        _ => None,
    }
}

fn per_second_at(seconds: u64) -> u64 {
    seconds * imp::per_second()
}

mod beside_the_agent {
    use super::*;

    #[test]
    fn an_agent_alone_under_its_shell_leaves_nothing_behind() {
        assert_eq!(judge(&[(AGENT, SHELL)], &watch(Some(AGENT), false), &born), None);
    }

    #[test]
    fn the_agents_own_children_are_its_own() {
        assert_eq!(judge(&[(AGENT, SHELL), (21, AGENT)], &watch(Some(AGENT), false), &born), None);
    }

    #[test]
    fn a_shell_between_the_shell_and_the_agent_is_not_something_else() {
        assert_eq!(judge(&[(15, SHELL), (AGENT, 15)], &watch(Some(AGENT), false), &born), None);
    }

    #[test]
    fn a_job_the_shell_started_beside_the_agent_stops_a_sleep() {
        let tree = [(AGENT, SHELL), (30, SHELL)];

        assert_eq!(judge(&tree, &watch(Some(AGENT), false), &born), Some(Others::Beside));
    }

    #[test]
    fn without_a_known_agent_any_process_under_the_shell_stops_a_sleep() {
        assert_eq!(judge(&[(30, SHELL)], &watch(None, false), &born), Some(Others::Beside));
        assert_eq!(judge(&[], &watch(None, false), &born), None);
    }
}

mod late_children {
    use super::*;

    #[test]
    fn a_child_started_with_the_agent_is_one_of_its_servers() {
        assert_eq!(judge(&[(AGENT, SHELL), (21, AGENT)], &watch(Some(AGENT), true), &born), None);
    }

    #[test]
    fn a_child_started_well_after_the_agent_is_background_work() {
        let tree = [(AGENT, SHELL), (21, AGENT), (22, 21)];

        assert_eq!(judge(&tree, &watch(Some(AGENT), true), &born), Some(Others::Late));
    }

    #[test]
    fn an_agent_that_reports_its_background_work_is_not_judged_by_time() {
        let tree = [(AGENT, SHELL), (22, AGENT)];

        assert_eq!(judge(&tree, &watch(Some(AGENT), false), &born), None);
    }

    #[test]
    fn an_agent_whose_start_cannot_be_read_stops_a_sleep() {
        let tree = [(AGENT, SHELL), (21, AGENT)];

        assert_eq!(judge(&tree, &watch(Some(AGENT), true), &|_| None), Some(Others::Unread));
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
