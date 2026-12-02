use super::*;

#[test]
fn a_member_without_a_conversation_starts_over_with_its_role_s_brief() {
    let mut team = Team::new(true);
    let coder = team.coder;
    team.waits_for_personal();

    team.drive(later());
    team.restarted();

    let launch = team.setup.app.agents.launches.of_pane(coder).next().expect("the coder's launch");
    let prompt = launch.prompt().unwrap_or_default();
    assert!(prompt.contains("You are `coder` in this team"), "{prompt}");
    assert!(launch.restart.is_none(), "a fresh start, not a resume");
    team.quit();
}

#[test]
fn an_orchestrator_that_did_not_restart_is_told_once_its_team_is_back() {
    let mut team = Team::shaped(Shape { lead_agent: "codex", ..TALKING });
    let (lead, coder) = (team.lead, team.coder);
    team.talked(coder);
    team.waits_for_personal();

    team.drive(later());
    team.restarted_panes(&[coder]);
    assert_eq!(team.generations(), [0, 1]);
    team.drive(later());
    assert!(!team.setup.app.runs.waking(RUN), "the coder is still resuming");

    team.coder_is_back();
    team.drive(later());
    assert!(team.setup.app.runs.waking(RUN), "the note went to pane {lead}");
    team.quit();
}

#[test]
fn the_note_waits_while_the_orchestrator_waits_for_an_answer() {
    let mut team = Team::shaped(Shape { lead_agent: "codex", ..TALKING });
    let (lead, coder) = (team.lead, team.coder);
    team.talked(coder);
    team.app().projects.pane_by_mut(lead).expect("the orchestrator").write(b"ask\r");
    std::fs::write(team.work.join("finish"), "").expect("finish the turn");
    team.setup.watch_until("the orchestrator asks", |app| {
        app.projects.pane_by(lead).is_some_and(|term| term.agent.state() == Some("waiting"))
    });
    team.waits_for_personal();
    team.app().restart_team(RUN).expect("the move starts");
    team.restarted_panes(&[coder]);
    team.coder_is_back();

    team.drive(later());
    assert!(!team.setup.app.runs.waking(RUN));
    assert_eq!(team.setup.app.agents.restarts.notes().len(), 1, "the note is kept");

    the_note_goes_once_the_orchestrator_reads(&mut team, b"yes\r");
    team.quit();
}

fn held_note() -> Team {
    let mut team = Team::shaped(Shape { lead_agent: "codex", ..QUIET });
    team.app().agents.restarts.hold_note(RUN, "your team moved".into(), Vec::new());
    team
}

fn the_note_goes_once_the_orchestrator_reads(team: &mut Team, typed: &[u8]) {
    let lead = team.lead;
    team.app().projects.pane_by_mut(lead).expect("the orchestrator").write(typed);
    team.setup.watch_until("the orchestrator reads its box", |app| {
        app.projects.pane_by(lead).is_some_and(|term| term.agent.state() == Some("idle"))
    });
    team.drive(later());
    assert!(team.setup.app.runs.waking(RUN), "the note went to pane {lead}");
}

fn held_note_and_no_orchestrator() -> Team {
    let mut team = held_note();
    let lead = team.lead;
    team.app().projects.pane_by_mut(lead).expect("the orchestrator").write(b"\x03");
    team.setup.watch_until("the orchestrator's agent is gone", |app| {
        app.projects.pane_by(lead).is_some_and(|term| term.agent.status().is_none())
    });
    team
}

#[test]
fn a_held_note_waits_while_the_orchestrator_has_no_agent_and_goes_once_it_is_back() {
    let mut team = held_note_and_no_orchestrator();

    team.drive(later());
    assert_eq!(team.setup.app.agents.restarts.notes().len(), 1, "the note is kept");

    let line = format!("env -u CLAUDE_CONFIG_DIR {} {}\r", team.setup.claude.script().display(), team.work.display());
    the_note_goes_once_the_orchestrator_reads(&mut team, line.as_bytes());
    team.quit();
}

#[test]
fn a_held_note_is_dropped_when_the_orchestrator_s_role_exited() {
    let mut team = held_note_and_no_orchestrator();
    let lead = team.lead;
    team.app().runs.run_mut(RUN).expect("the run").exited.push(lead);

    team.drive(later());

    assert_eq!(team.setup.app.agents.restarts.notes(), Vec::new());
    team.quit();
}

#[test]
fn a_held_note_is_dropped_when_the_orchestrator_s_pane_closes() {
    let mut team = held_note();
    let lead = team.lead;

    team.app().remove(lead);
    let now = later();
    team.app().agents.set_watched(Some(now));
    team.app().drive_team_accounts(now);

    assert_eq!(team.setup.app.agents.restarts.notes(), Vec::new());
    team.quit();
}

#[test]
fn a_seat_whose_agent_exited_gets_a_new_shell_on_the_account_and_no_new_notice() {
    let mut team = Team::shaped(Shape { coder_runs: false, ..TALKING });
    let coder = team.coder;
    let now = later();
    team.app().agents.set_watched(Some(now));
    team.app().follow_sent_work(now);
    let told = team.setup.app.runs.get(RUN).map(|run| run.exits_told.clone());
    assert_eq!(told.as_deref(), Some(&["coder".to_string()][..]));
    team.waits_for_personal();

    team.drive(later());
    team.restarted();
    let now = later();
    team.app().agents.set_watched(Some(now));
    team.app().follow_sent_work(now);

    let seat = team.setup.app.projects.pane_by(coder).expect("the same pane");
    assert_eq!(seat.accounts().name(Known::Claude), Some("personal"));
    assert!(team.setup.app.agents.launches.of_pane(coder).next().is_none(), "nothing is typed in it");
    let run = team.setup.app.runs.get(RUN).expect("the run");
    assert_eq!(run.exits_told, ["coder"]);
    team.quit();
}
