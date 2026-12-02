use ratatui::layout::Position;

use super::*;
use crate::app::account_restart::Asked;
use crate::app::event::AppEvent;
use crate::app::flow_panel::FlowAccountNow;
use crate::flows::run::{Member, Run, Sent};
use crate::flows::{Flow, ORCHESTRATOR, Role};

const RUN: u64 = 70;

struct Team {
    setup: Setup,
    lead: u64,
    coder: u64,
    work: PathBuf,
}

fn role(name: &str, agent: &str) -> Role {
    Role { name: name.into(), agent: agent.into(), ..Role::default() }
}

#[derive(Clone, Copy)]
struct Shape {
    lead_talks: bool,
    coder_runs: bool,
    lead_agent: &'static str,
}

const TALKING: Shape = Shape { lead_talks: true, coder_runs: true, lead_agent: "claude" };
const QUIET: Shape = Shape { lead_talks: false, ..TALKING };

fn later() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

impl Team {
    fn new(lead_talks: bool) -> Self {
        Self::shaped(if lead_talks { TALKING } else { QUIET })
    }

    fn shaped(shape: Shape) -> Self {
        let mut setup = Setup::new(FakeClaude::CONTROL);
        let lead = setup.start_on("work");
        let work = setup.config.path().join("accounts/claude/work");
        setup.runs();
        let mut team = Self { setup, lead, coder: 0, work };
        if shape.lead_talks {
            team.talked(lead);
        }
        team.setup.add("personal");
        team.setup.app.relist_accounts();
        team.coder = team.setup.split_right();
        if shape.coder_runs {
            let work = team.work.clone();
            team.setup.claude_on(&work);
            let panes = [lead, team.coder];
            team.setup.watch_until("both run claude", |app| {
                panes.iter().all(|pane| app.projects.pane_by(*pane).is_some_and(|term| term.agent_account().is_some()))
            });
        }
        team.seat(shape.lead_agent);
        team
    }

    fn seat(&mut self, lead_agent: &str) {
        let workspace = self.setup.app.projects[0].workspaces[0].id;
        let (orchestrator, roles) = (role(ORCHESTRATOR, lead_agent), vec![role("coder", "claude")]);
        let flow = Flow { orchestrator, roles, ..Flow::default() };
        let mut run = Run::new(workspace, flow, "fix it".into());
        run.id = RUN;
        run.members = vec![
            Member { role: ORCHESTRATOR.into(), pane: self.lead },
            Member { role: "coder".into(), pane: self.coder },
        ];
        self.setup.app.runs.push(run);
    }

    fn app(&mut self) -> &mut App {
        &mut self.setup.app
    }

    fn works(&mut self, pane: u64) {
        type_line(&mut self.setup.app, "go");
        self.setup.watch_until("the agent works", |app| {
            app.projects
                .pane_by(pane)
                .is_some_and(|term| term.agent.state() == Some("working") && term.resume.is_some())
        });
    }

    fn turn_ends(&mut self, pane: u64) {
        std::fs::write(self.work.join("finish"), "").expect("finish the turn");
        self.setup.watch_until("the turn ends", |app| {
            app.projects.pane_by(pane).is_some_and(|term| term.agent.state() == Some("idle"))
        });
    }

    fn talked(&mut self, pane: u64) {
        self.works(pane);
        self.turn_ends(pane);
    }

    fn confirm_an_empty_dialog(&mut self) {
        let dialog = FlowAccountNow { run: RUN, cut: Vec::new(), fresh: Vec::new(), scroll: 0 };
        self.app().overlay = Some(Overlay::FlowAccountNow(Box::new(dialog)));
        self.app().confirm_flow_account_now();
    }

    fn drive(&mut self, now: Instant) {
        for pane in [self.lead, self.coder] {
            self.setup.untouched(pane);
        }
        self.setup.app.agents.set_watched(Some(now));
        self.setup.app.drive_team_accounts(now);
    }

    fn generations(&self) -> [u32; 2] {
        [self.lead, self.coder].map(|pane| self.setup.app.projects.pane_by(pane).map_or(u32::MAX, Term::generation))
    }

    fn restarted(&mut self) {
        self.restarted_panes(&[self.lead, self.coder]);
    }

    fn restarted_panes(&mut self, panes: &[u64]) {
        pump_until(&mut self.setup.app, &self.setup.rx, "the team restarts", |app| {
            panes.iter().all(|pane| app.projects.pane_by(*pane).is_some_and(|term| term.generation() == 1))
        });
    }

    fn ask(&mut self, args: &serde_json::Value) {
        let request = serde_json::json!({"command": "flow-account", "args": args});
        self.app().request(9, &request.to_string(), Some(AREA), Instant::now());
    }

    fn moved(&mut self) -> AppEvent {
        let (app, rx) = (&mut self.setup.app, &self.setup.rx);
        let mut arrived = None;
        wait_until("the conversations moved", || {
            while arrived.is_none()
                && let Ok(ev) = rx.try_recv()
            {
                match ev {
                    AppEvent::TeamRestarted(_) => arrived = Some(ev),
                    ev => app.handle_event(ev, AREA).expect("handle event"),
                }
            }
            arrived.is_some()
        });
        arrived.expect("the move's answer")
    }

    fn conversations(&self, panes: &[u64]) -> Vec<PathBuf> {
        let files = |pane: &u64| self.setup.app.projects.pane_by(*pane).and_then(|t| t.context.conversation_files());
        panes.iter().map(|pane| files(pane).expect("its conversation").remove(0).1).collect()
    }

    fn moved_to_personal(&self, conversations: &[PathBuf]) {
        let personal = self.setup.config.path().join("accounts/claude/personal");
        assert_ne!(conversations[0], conversations[1]);
        for conversation in conversations {
            assert!(personal.join(conversation).is_file(), "{} moved", conversation.display());
        }
    }

    fn coder_asks(&mut self) {
        let coder = self.coder;
        type_line(self.app(), "ask");
        std::fs::write(self.work.join("finish"), "").expect("finish the turn");
        self.setup.watch_until("the coder asks", |app| {
            app.projects.pane_by(coder).is_some_and(|term| term.agent.state() == Some("waiting"))
        });
    }

    fn coder_is_back(&mut self) {
        let coder = self.coder;
        self.app().agents.launches.drop_panes(&[coder]);
        self.app().projects.pane_by_mut(coder).expect("the coder").resuming = None;
    }

    fn sent(&self) -> Vec<(u64, bool)> {
        let run = self.setup.app.runs.get(RUN).expect("the run");
        run.sent.iter().map(|sent| (sent.pane, sent.finished)).collect()
    }

    fn waits_for_personal(&mut self) {
        assert_eq!(self.app().ask_team_account(RUN, Known::Claude, "personal"), Ok(Asked::Waiting));
    }

    fn asked_from_lead(&mut self, command: Command) -> String {
        let lead = self.lead;
        let answers = self.asked_by(Some(lead), command);
        assert_eq!(answers.len(), 1, "{answers:?}");
        answers[0].1.clone()
    }

    fn asked_by(&mut self, caller: Option<u64>, command: Command) -> Vec<(u64, String)> {
        let request = wire::Request {
            caller,
            server: Some(wire::server_token().to_string()),
            contract: None,
            boot: None,
            view: None,
            bot: None,
            bot_run: None,
            command,
        };
        self.app().request(7, &serde_json::to_string(&request).expect("json"), Some(AREA), Instant::now());
        self.app().take_answers()
    }

    fn told_unchanged(&mut self) -> String {
        let note = self.app().agents.restarts.take_note(RUN).expect("a note for the orchestrator");
        assert_eq!(self.app().agents.restarts.take_note(RUN), None);
        note
    }

    fn quit(&self) {
        std::fs::write(self.work.join("quit"), "").expect("quit");
    }
}

mod the_row {
    use super::*;

    #[test]
    fn the_flow_panel_shows_the_team_s_account_and_its_menu_marks_it() {
        let mut team = Team::new(false);
        let run = team.setup.app.runs.get(RUN).expect("the run").clone();
        assert_eq!(
            team.setup.app.flow_pills(&run),
            [ui::AccountPill { agent: "claude".into(), account: "work".into() }]
        );

        team.app().open_flow_account_menu(RUN, 0, Position::new(10, 3));

        assert_eq!(menu_labels(&team.setup.app), ["  System", "  personal", "✓ work", "manage accounts…"]);
        assert_eq!(menu_disabled(&team.setup.app), [false, false, false, false]);
        team.quit();
    }

    #[test]
    fn a_seat_on_another_account_makes_the_team_mixed() {
        let mut team = Team::new(false);
        let coder = team.coder;
        team.setup.set_custom(coder);
        let run = team.setup.app.runs.get(RUN).expect("the run").clone();

        assert_eq!(team.setup.app.flow_pills(&run)[0].account, "mixed");
        team.app().open_flow_account_menu(RUN, 0, Position::new(10, 3));
        assert!(menu_labels(&team.setup.app).iter().all(|label| !label.starts_with('✓')));
        team.quit();
    }

    #[test]
    fn picking_an_account_waits_for_the_team_and_picking_its_own_again_cancels() {
        let mut team = Team::new(false);
        let coder = team.coder;
        team.works(coder);

        team.app().open_flow_account_menu(RUN, 0, Position::new(10, 3));
        pick(team.app(), "  personal");
        assert_eq!(toast(&team.setup.app), Some("the team restarts on personal for claude once it is idle"));
        assert_eq!(team.setup.app.team_change_text(RUN), Some(("restarting claude on personal…".into(), false)));

        team.app().open_flow_account_menu(RUN, 0, Position::new(10, 3));
        pick(team.app(), "✓ work");
        assert_eq!(toast(&team.setup.app), Some("claude stays on work"));
        assert_eq!(team.setup.app.team_change_text(RUN), None);
        team.quit();
    }
}

mod once_idle {
    use super::*;

    #[test]
    fn a_working_team_restarts_in_place_once_it_is_idle() {
        let mut team = Team::new(true);
        let (lead, coder) = (team.lead, team.coder);
        team.works(coder);
        let conversations = team.conversations(&[lead, coder]);
        team.waits_for_personal();

        team.drive(later());
        assert_eq!(team.generations(), [0, 0], "the coder still works");
        team.turn_ends(coder);
        team.drive(later());
        team.restarted();

        let app = &team.setup.app;
        for pane in [lead, coder] {
            assert_eq!(app.projects.pane_by(pane).and_then(|t| t.accounts().name(Known::Claude)), Some("personal"));
        }
        let launch = app.agents.launches.of_pane(lead).next().expect("the orchestrator's launch");
        assert_eq!(launch.after, [coder]);
        assert!(
            launch.prompt().is_some_and(|p| p.starts_with("Your team restarted on another account (claude: personal)"))
        );
        assert_eq!(toast(app), Some("the team restarted on personal for claude"));
        assert_eq!(app.team_change_text(RUN), None);
        let (app, rx) = (&mut team.setup.app, &team.setup.rx);
        wait_until("the coder resumes with its role's flags", || {
            drain(app, rx);
            app.refresh(Instant::now());
            screen(app).replace('\n', "").contains("restarted: --dangerously-skip-permissions --resume s")
        });
        team.moved_to_personal(&conversations);
        team.quit();
    }

    #[test]
    fn an_orchestrator_without_a_conversation_starts_over_with_its_whole_brief() {
        let mut team = Team::new(false);
        let (lead, coder) = (team.lead, team.coder);
        team.talked(coder);
        team.waits_for_personal();

        team.drive(later());
        team.restarted();

        let launch = team.setup.app.agents.launches.of_pane(lead).next().expect("the orchestrator's launch");
        let prompt = launch.prompt().unwrap_or_default();
        assert!(prompt.contains("## Where the run stands"), "{prompt}");
        assert!(prompt.contains("restarted on another account (claude: personal) before you started"), "{prompt}");
        assert!(team.setup.app.agents.launches.of_pane(coder).next().is_some_and(|l| l.restart.is_some()));
        team.quit();
    }

    #[test]
    fn a_conversation_in_the_way_leaves_the_whole_team_as_it_was() {
        let mut team = Team::new(false);
        let coder = team.coder;
        team.talked(coder);
        let files = team.setup.app.projects.pane_by(coder).and_then(|t| t.context.conversation_files());
        let (_, relative) = files.expect("the coder's conversation").remove(0);
        let theirs = team.setup.config.path().join("accounts/claude/personal").join(relative);
        std::fs::create_dir_all(theirs.parent().expect("its folder")).expect("its folder");
        std::fs::write(&theirs, "theirs\n").expect("their transcript");
        let at = Instant::now();
        let work = Sent { pane: coder, at, finished: false, failed: false, back: false };
        team.app().runs.run_mut(RUN).expect("the run").sent.push(work);
        team.waits_for_personal();

        team.drive(later());
        pump_until(&mut team.setup.app, &team.setup.rx, "the change ends", |app| app.team_change_text(RUN).is_none());

        assert_eq!(team.generations(), [0, 0]);
        assert_eq!(team.sent(), [(coder, false)], "the coder's work is still followed");
        assert!(toast(&team.setup.app).is_some_and(|t| t.starts_with("could not restart the team")));
        team.quit();
    }

    #[test]
    fn an_account_folder_gone_from_disk_ends_the_change_with_why() {
        let mut team = Team::new(false);
        team.waits_for_personal();
        std::fs::remove_dir_all(team.setup.config.path().join("accounts/claude/personal")).expect("remove it");

        team.drive(later());

        assert_eq!(team.setup.app.team_change_text(RUN), None);
        let gone = "could not restart the team: the claude account `personal` is gone";
        assert_eq!(toast(&team.setup.app), Some(gone));
        assert_eq!(team.generations(), [0, 0]);
        team.quit();
    }
}

mod held_meanwhile {
    use super::*;

    #[test]
    fn a_send_or_a_key_to_the_team_is_refused_even_forced() {
        let mut team = Team::new(false);
        let coder = team.coder;
        team.works(coder);
        team.waits_for_personal();

        let send = wire::SendText {
            pane: Some(coder),
            text: Some("more".into()),
            enter: true,
            force: true,
            ..wire::SendText::default()
        };
        let refused = team.asked_from_lead(Command::Send(send));
        assert!(refused.contains("restarts on claude: personal once it is idle"), "{refused}");
        assert!(refused.contains("end your turn now"), "{refused}");
        let keys = wire::Keys { pane: Some(coder), keys: vec!["Enter".into()], ..wire::Keys::default() };
        assert!(team.asked_from_lead(Command::Keys(keys)).contains("so no key was pressed"));
        team.quit();
    }

    #[test]
    fn a_key_to_a_seat_that_waits_for_an_answer_still_goes() {
        let mut team = Team::new(false);
        let coder = team.coder;
        team.coder_asks();
        team.waits_for_personal();

        let keys = wire::Keys { pane: Some(coder), keys: vec!["Enter".into()], ..wire::Keys::default() };
        let answer = team.asked_from_lead(Command::Keys(keys));

        assert!(!answer.contains("restarts on") && answer.contains(&coder.to_string()), "{answer}");
        team.quit();
    }

    #[test]
    fn a_seat_s_shell_running_a_program_holds_the_change_and_refuses_now() {
        let mut team = Team::shaped(Shape { coder_runs: false, ..TALKING });
        let coder = team.coder;
        team.setup.runs_sleep(coder);
        team.waits_for_personal();

        team.drive(later());
        assert_eq!(team.generations(), [0, 0]);
        assert!(team.setup.app.team_change_text(RUN).is_some(), "the change still waits");

        team.ask(&serde_json::json!({"run": RUN, "accounts": {"claude": "personal"}, "now": true}));
        let answers = team.app().take_answers();
        assert_eq!(answers.len(), 1, "{answers:?}");
        let why = format!("the shell in pane {coder} cannot restart yet: stop sleep first");
        assert!(answers[0].1.contains(&why), "{answers:?}");
        assert_eq!(team.generations(), [0, 0], "nothing moved and nothing restarted");
        team.quit();
    }

    #[test]
    fn a_key_to_a_seat_that_waits_for_an_answer_is_refused_once_the_conversations_move() {
        let mut team = Team::new(true);
        let coder = team.coder;
        team.coder_asks();
        team.waits_for_personal();
        team.app().restart_team(RUN).expect("the move starts");

        let keys = wire::Keys { pane: Some(coder), keys: vec!["Enter".into()], ..wire::Keys::default() };
        let refused = team.asked_from_lead(Command::Keys(keys));

        assert!(refused.contains("as soon as its conversations have moved, so no key was pressed"), "{refused}");
        team.quit();
    }

    fn refused_send(team: &mut Team) -> String {
        let send = wire::SendText {
            pane: Some(team.coder),
            text: Some("more".into()),
            enter: true,
            ..wire::SendText::default()
        };
        team.asked_from_lead(Command::Send(send))
    }

    #[test]
    fn a_cancelled_change_tells_an_orchestrator_whose_send_was_refused() {
        let mut team = Team::new(false);
        team.waits_for_personal();
        let refused = refused_send(&mut team);
        assert!(refused.contains("or that it did not restart"), "{refused}");

        team.app().cancel_flow_account(RUN);
        let notes = team.setup.app.agents.restarts.notes();
        assert_eq!(notes.len(), 1, "a note waits for the orchestrator");
        team.drive(later());

        assert!(team.setup.app.runs.waking(RUN), "the note went to pane {}", team.lead);
        assert_eq!(team.setup.app.agents.restarts.notes(), Vec::new());
        team.quit();
    }

    fn more_to_coder(team: &Team) -> Command {
        Command::Send(wire::SendText {
            pane: Some(team.coder),
            text: Some("more".into()),
            enter: true,
            ..wire::SendText::default()
        })
    }

    #[test]
    fn a_send_refused_to_someone_else_leaves_the_orchestrator_no_note() {
        let mut team = Team::new(false);
        team.waits_for_personal();
        let command = more_to_coder(&team);
        let refused = team.asked_by(None, command);
        assert!(refused[0].1.contains("nothing was sent"), "{refused:?}");

        team.app().cancel_flow_account(RUN);

        assert_eq!(team.setup.app.agents.restarts.notes(), Vec::new());
        team.quit();
    }

    #[test]
    fn refused_keys_from_the_orchestrator_are_remembered_too() {
        let mut team = Team::new(false);
        team.waits_for_personal();
        let keys = wire::Keys { pane: Some(team.coder), keys: vec!["Enter".into()], ..wire::Keys::default() };
        assert!(team.asked_from_lead(Command::Keys(keys)).contains("so no key was pressed"));

        team.app().cancel_flow_account(RUN);

        assert!(team.told_unchanged().contains("(the account change was cancelled in the window)"));
        team.quit();
    }

    #[test]
    fn the_note_says_why_the_change_ended() {
        let mut team = Team::new(false);
        team.waits_for_personal();
        assert!(refused_send(&mut team).contains("nothing was sent"));
        assert_eq!(team.app().ask_team_account(RUN, Known::Claude, "work"), Ok(Asked::Cancelled));
        assert!(team.told_unchanged().contains("(the account change was cancelled)"));

        team.waits_for_personal();
        assert!(refused_send(&mut team).contains("nothing was sent"));
        let remove =
            serde_json::json!({"command": "account-remove", "args": {"provider": "claude", "name": "personal"}});
        team.app().request(8, &remove.to_string(), None, Instant::now());
        assert!(team.told_unchanged().contains("(its claude account personal was removed)"));
        team.quit();
    }

    #[test]
    fn a_send_held_behind_a_draft_and_refused_on_its_release_is_remembered() {
        let mut team = Team::new(false);
        let coder = team.coder;
        type_text(team.app(), "half");
        let command = more_to_coder(&team);
        let lead = team.lead;
        assert_eq!(team.asked_by(Some(lead), command), Vec::new(), "the send waits behind the draft");
        team.waits_for_personal();

        send_key(team.app(), KeyCode::Enter, KeyModifiers::NONE);
        let mut answers = Vec::new();
        let (app, rx) = (&mut team.setup.app, &team.setup.rx);
        wait_until("the held send is let go", || {
            drain(app, rx);
            app.refresh(Instant::now());
            answers.extend(app.take_answers());
            !answers.is_empty()
        });
        assert!(answers[0].1.contains(&format!("so nothing was sent to pane {coder}")), "{answers:?}");
        team.app().cancel_flow_account(RUN);

        assert!(team.told_unchanged().contains("did not restart"));
        team.quit();
    }

    #[test]
    fn a_cancelled_change_that_refused_nothing_tells_nobody() {
        let mut team = Team::new(false);
        team.waits_for_personal();

        team.app().cancel_flow_account(RUN);
        team.drive(later());

        assert_eq!(team.setup.app.agents.restarts.notes(), Vec::new());
        assert!(!team.setup.app.runs.waking(RUN));
        team.quit();
    }

    #[test]
    fn the_orchestrator_is_not_woken_until_the_change_is_gone() {
        let mut team = Team::new(true);
        let coder = team.coder;
        team.waits_for_personal();
        let at = Instant::now();
        team.app().runs.run_mut(RUN).expect("the run").sent.push(Sent {
            pane: coder,
            at,
            finished: true,
            failed: false,
            back: false,
        });

        let now = later();
        team.app().agents.set_watched(Some(now));
        team.app().follow_sent_work(now);
        assert!(!team.setup.app.runs.waking(RUN));
        assert_eq!(team.setup.app.runs.get(RUN).map(Run::due), Some(vec![coder]));

        team.app().cancel_flow_account(RUN);
        team.app().agents.set_watched(Some(now));
        team.app().follow_sent_work(now);
        assert!(team.setup.app.runs.waking(RUN));
        team.quit();
    }
}

mod now {
    use super::*;

    fn shown(app: &App) -> Option<(Vec<String>, Vec<String>)> {
        match &app.overlay {
            Some(Overlay::FlowAccountNow(dialog)) => Some((dialog.cut.clone(), dialog.fresh.clone())),
            _ => None,
        }
    }

    #[test]
    fn now_with_a_working_coder_names_its_turn_and_restarts_once_confirmed() {
        let mut team = Team::new(true);
        let coder = team.coder;
        team.works(coder);
        team.waits_for_personal();

        team.app().flow_account_now(RUN);
        assert_eq!(shown(&team.setup.app), Some((vec!["coder".to_string()], Vec::new())));
        let ui::Overlay::Update(view) = overlay_shown(team.app(), AREA) else { panic!("the dialog") };
        assert_eq!(view.title, "Restart the team now");
        let notes: Vec<String> = view.notes.iter().map(ToString::to_string).collect();
        assert!(notes.join(" ").contains("coder is working: restarting cuts its turn."), "{notes:?}");
        team.app().confirm_flow_account_now();
        team.restarted();
        team.quit();
    }

    #[test]
    fn a_turn_that_started_after_the_dialog_showed_asks_again() {
        let mut team = Team::new(true);
        let coder = team.coder;
        team.works(coder);
        team.waits_for_personal();
        team.confirm_an_empty_dialog();

        assert_eq!(shown(&team.setup.app), Some((vec!["coder".to_string()], Vec::new())));
        assert_eq!(team.generations(), [0, 0]);
        team.quit();
    }

    #[test]
    fn now_with_nothing_cut_and_nothing_new_restarts_without_asking() {
        let mut team = Team::new(true);
        let coder = team.coder;
        team.talked(coder);
        team.waits_for_personal();

        team.app().flow_account_now(RUN);

        assert_eq!(shown(&team.setup.app), None);
        team.restarted();
        team.quit();
    }
}

mod cancel {
    use super::*;

    #[test]
    fn cancel_drops_the_change_and_nothing_restarts() {
        let mut team = Team::new(false);
        let coder = team.coder;
        team.works(coder);
        team.waits_for_personal();

        team.app().cancel_flow_account(RUN);
        team.turn_ends(coder);
        team.drive(later());

        assert_eq!(toast(&team.setup.app), Some("the team's account change was cancelled"));
        assert_eq!(team.setup.app.team_change_text(RUN), None);
        assert_eq!(team.generations(), [0, 0]);
        team.quit();
    }

    #[test]
    fn a_run_that_ends_drops_its_change() {
        let mut team = Team::new(false);
        team.waits_for_personal();

        team.app().runs.clear();
        team.drive(later());

        assert_eq!(team.setup.app.team_change_text(RUN), None);
        assert_eq!(team.generations(), [0, 0]);
        team.quit();
    }
}

mod fresh_and_told {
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

        let line =
            format!("env -u CLAUDE_CONFIG_DIR {} {}\r", team.setup.claude.script().display(), team.work.display());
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
}

mod moving {
    use super::*;

    fn moves(team: &mut Team) -> Option<u64> {
        let coder = team.coder;
        team.talked(coder);
        team.waits_for_personal();
        team.app().restart_team(RUN).expect("the move starts");
        team.setup.app.agents.restarts.team(RUN).and_then(|change| change.moving)
    }

    fn moving_with_a_request() -> Team {
        moving_shaped(TALKING)
    }

    fn moving_shaped(shape: Shape) -> Team {
        let mut team = Team::shaped(shape);
        let coder = team.coder;
        team.talked(coder);
        team.ask(&serde_json::json!({"run": RUN, "accounts": {"claude": "personal"}, "now": true}));
        assert_eq!(team.app().take_answers(), Vec::new(), "it waits for the move");
        team
    }

    fn one_answer(team: &mut Team) -> Vec<(u64, String)> {
        let answers = team.app().take_answers();
        assert_eq!(answers.len(), 1, "{answers:?}");
        answers
    }

    #[test]
    fn now_while_the_conversations_move_starts_no_second_move() {
        let mut team = Team::new(true);
        let job = moves(&mut team);
        assert!(job.is_some());
        team.confirm_an_empty_dialog();

        assert_eq!(team.setup.app.agents.restarts.team(RUN).and_then(|change| change.moving), job);
        assert_eq!(toast(&team.setup.app), Some("the team's conversations are already moving"));
        team.quit();
    }

    #[test]
    fn a_now_request_is_answered_when_the_move_is_cancelled_and_nothing_restarts() {
        let mut team = moving_with_a_request();
        team.app().cancel_flow_account(RUN);

        let answers = one_answer(&mut team);
        assert!(answers[0].1.contains("cancelled in the window"), "{answers:?}");
        let arrived = team.moved();
        team.app().handle_event(arrived, AREA).expect("the move's answer");

        assert_eq!(team.generations(), [0, 0]);
        assert_eq!(team.app().take_answers(), Vec::new(), "no second answer");
        team.quit();
    }

    #[test]
    fn an_account_removed_while_the_conversations_move_restarts_nothing() {
        let mut team = moving_with_a_request();
        let arrived = team.moved();
        let remove =
            serde_json::json!({"command": "account-remove", "args": {"provider": "claude", "name": "personal"}});
        team.app().request(8, &remove.to_string(), None, Instant::now());
        team.app().handle_event(arrived, AREA).expect("the move's answer");

        let answers: Vec<String> =
            team.app().take_answers().into_iter().filter(|(c, _)| *c == 9).map(|a| a.1).collect();
        assert_eq!(answers.len(), 1, "{answers:?}");
        assert!(answers[0].contains("the claude account `personal` is gone"), "{answers:?}");
        assert_eq!(team.generations(), [0, 0]);
        team.quit();
    }

    #[test]
    fn a_move_whose_every_seat_changed_meanwhile_restarts_nothing_and_says_so() {
        let (team, answers) = the_coder_exits_during_the_move(Shape { lead_agent: "codex", ..TALKING });
        let coder = team.coder;
        let why = format!("no agent of the team restarted: pane {coder}: the pane changed before it could restart");
        assert!(answers[0].1.contains(&why), "{answers:?}");
        assert!(toast(&team.setup.app).is_some_and(|t| t.starts_with("no agent of the team restarted")));
        assert_eq!(team.generations(), [0, 0]);
        team.quit();
    }

    #[test]
    fn a_now_request_is_answered_when_the_run_ends() {
        let mut team = moving_with_a_request();

        team.app().runs.clear();
        team.app().forget_runs();

        let answers = one_answer(&mut team);
        assert!(answers[0].1.contains("the run ended"), "{answers:?}");
        team.quit();
    }

    fn agent_exits(team: &mut Team, pane: u64) {
        team.app().projects.pane_by_mut(pane).expect("the pane").write(b"\x03");
        team.setup.watch_until("the agent exits", |app| {
            app.projects.pane_by(pane).is_some_and(|term| term.agent_account().is_none())
        });
    }

    fn the_coder_exits_during_the_move(shape: Shape) -> (Team, Vec<(u64, String)>) {
        let mut team = moving_shaped(shape);
        let coder = team.coder;
        let arrived = team.moved();
        agent_exits(&mut team, coder);
        team.app().handle_event(arrived, AREA).expect("the move's answer");
        let answers = one_answer(&mut team);
        (team, answers)
    }

    #[test]
    fn a_skipped_seat_is_not_reported_as_cut() {
        let mut team = Team::new(true);
        let coder = team.coder;
        team.works(coder);
        let answer = skipped_coder(&mut team);
        assert_eq!(answer["ok"]["cut"], serde_json::json!([]), "{answer}");
        team.quit();
    }

    #[test]
    fn a_skipped_seat_is_not_reported_as_fresh() {
        let mut team = Team::new(true);
        let answer = skipped_coder(&mut team);
        assert_eq!(answer["ok"]["fresh"], serde_json::json!([]), "{answer}");
        team.quit();
    }

    fn skipped_coder(team: &mut Team) -> serde_json::Value {
        let coder = team.coder;
        team.ask(&serde_json::json!({"run": RUN, "accounts": {"claude": "personal"}, "now": true}));
        assert_eq!(team.app().take_answers(), Vec::new(), "it waits for the move");
        let arrived = team.moved();
        agent_exits(team, coder);
        team.app().handle_event(arrived, AREA).expect("the move's answer");
        let answers = one_answer(team);
        let answer: serde_json::Value = serde_json::from_str(&answers[0].1).expect("json");
        assert_eq!(answer["ok"]["skipped"][0]["pane"], coder, "{answer}");
        answer
    }

    #[test]
    fn a_move_that_restarts_nobody_tells_an_orchestrator_whose_send_was_refused() {
        let mut team = Team::shaped(Shape { lead_agent: "codex", ..TALKING });
        let coder = team.coder;
        team.talked(coder);
        team.waits_for_personal();
        let command = Command::Send(wire::SendText {
            pane: Some(coder),
            text: Some("more".into()),
            enter: true,
            ..wire::SendText::default()
        });
        assert!(team.asked_from_lead(command).contains("nothing was sent"));
        team.app().restart_team(RUN).expect("the move starts");
        let arrived = team.moved();
        agent_exits(&mut team, coder);
        team.app().handle_event(arrived, AREA).expect("the move's answer");

        let note = team.told_unchanged();
        assert!(
            note.starts_with("Your team did not restart on another account (no agent of the team restarted"),
            "{note}"
        );
        team.quit();
    }

    #[test]
    fn a_shell_that_starts_a_program_while_the_conversations_move_restarts_nobody() {
        let mut team = Team::shaped(Shape { coder_runs: false, ..TALKING });
        let coder = team.coder;
        team.ask(&serde_json::json!({"run": RUN, "accounts": {"claude": "personal"}, "now": true}));
        assert_eq!(team.app().take_answers(), Vec::new(), "it waits for the move");
        let arrived = team.moved();
        team.app().projects.pane_by_mut(coder).expect("the coder").write(b"sleep 30\r");
        pump_until(&mut team.setup.app, &team.setup.rx, "sleep runs", |app| {
            app.projects.pane_by(coder).is_some_and(|term| term.program(&Config::default()).as_deref() == Some("sleep"))
        });
        team.app().handle_event(arrived, AREA).expect("the move's answer");

        let answers = one_answer(&mut team);
        let why = format!("the shell in pane {coder} cannot restart yet: stop sleep first");
        assert!(answers[0].1.contains(&why), "{answers:?}");
        assert_eq!(team.generations(), [0, 0], "the orchestrator did not restart");
        team.quit();
    }

    #[test]
    fn a_restart_that_skips_a_seat_names_it() {
        let (team, answers) = the_coder_exits_during_the_move(TALKING);
        let coder = team.coder;
        let answer: serde_json::Value = serde_json::from_str(&answers[0].1).expect("json");
        let result = &answer["ok"];
        assert_eq!(result["state"], "restarted", "{answer}");
        assert_eq!(result["skipped"][0]["pane"], coder, "{answer}");
        let skipped = format!("but not everywhere: pane {coder}: the pane changed before it could restart");
        let shown = toast(&team.setup.app).unwrap_or_default();
        assert!(shown.starts_with("the team restarted on") && shown.contains(&skipped), "{shown}");
        assert_eq!(team.generations(), [1, 0]);
        team.quit();
    }
}
