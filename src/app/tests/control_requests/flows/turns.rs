use super::*;

fn prompts(order: &[String]) -> (Vec<&String>, &String) {
    let got: Vec<&String> = order.iter().filter(|l| l.starts_with("got ")).collect();
    let (briefs, members): (Vec<&String>, Vec<&String>) =
        got.into_iter().partition(|l| l.starts_with("got You are the orchestrator"));
    (members, briefs.first().copied().expect("a brief"))
}

#[test]
fn every_member_and_the_brief_are_told_to_take_turns() {
    let mut team = Team::new();
    team.started();

    let order = team.until_got(3);

    let (members, brief) = prompts(&order);
    assert_eq!(members.len(), 2, "{order:#?}");
    assert!(members.iter().all(|l| l.contains("cornercase heavy --")), "{order:#?}");
    assert!(brief.contains("The roles put `cornercase heavy --`"), "{brief}");
}

#[test]
fn with_the_setting_off_no_agent_of_the_run_hears_of_heavy_commands() {
    let mut team = Team::configured(FAKE, |config, _| config.heavy_flows = false);
    team.started();

    let order = team.until_got(3);

    let (members, brief) = prompts(&order);
    assert_eq!(members.len(), 2, "{order:#?}");
    assert!(members.iter().all(|l| !l.contains("cornercase heavy")), "{order:#?}");
    assert!(!brief.contains("cornercase heavy"), "{brief}");
}
