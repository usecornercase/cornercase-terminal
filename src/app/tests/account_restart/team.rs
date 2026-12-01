use ratatui::layout::Position;

use super::*;
use crate::app::account_restart::Asked;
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

fn role(name: &str) -> Role {
    Role { name: name.into(), agent: "claude".into(), ..Role::default() }
}

fn later() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

impl Team {
    fn new(lead_talks: bool) -> Self {
        let mut setup = Setup::new(FakeClaude::CONTROL);
        let lead = setup.start_on("work");
        let work = setup.config.path().join("accounts/claude/work");
        setup.runs();
        let mut team = Self { setup, lead, coder: 0, work };
        if lead_talks {
            team.works(lead);
            team.turn_ends(lead);
        }
        team.setup.add("personal");
        team.setup.app.relist_accounts();
        team.coder = team.setup.split_right();
        let work = team.work.clone();
        team.setup.claude_on(&work);
        let panes = [lead, team.coder];
        team.setup.watch_until("both run claude", |app| {
            panes.iter().all(|pane| app.projects.pane_by(*pane).is_some_and(|term| term.agent_account().is_some()))
        });
        team.seat();
        team
    }

    fn seat(&mut self) {
        let workspace = self.setup.app.projects[0].workspaces[0].id;
        let flow = Flow { orchestrator: role(ORCHESTRATOR), roles: vec![role("coder")], ..Flow::default() };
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
        let panes = [self.lead, self.coder];
        pump_until(&mut self.setup.app, &self.setup.rx, "the team restarts", |app| {
            panes.iter().all(|pane| app.projects.pane_by(*pane).is_some_and(|term| term.generation() == 1))
        });
    }

    fn waits_for_personal(&mut self) {
        assert_eq!(self.app().ask_team_account(RUN, Known::Claude, "personal"), Ok(Asked::Waiting));
    }

    fn asked_from_lead(&mut self, command: Command) -> String {
        let request = wire::Request {
            caller: Some(self.lead),
            server: Some(wire::server_token().to_string()),
            contract: None,
            boot: None,
            view: None,
            bot: None,
            bot_run: None,
            command,
        };
        self.app().request(7, &serde_json::to_string(&request).expect("json"), Some(AREA), Instant::now());
        let answers = self.app().take_answers();
        assert_eq!(answers.len(), 1, "{answers:?}");
        answers[0].1.clone()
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
        let personal = team.setup.config.path().join("accounts/claude/personal/projects");
        let moved = std::fs::read_dir(personal).expect("the conversations moved").flatten().count();
        assert_eq!(moved, 1, "one project folder holds both conversations");
        team.quit();
    }

    #[test]
    fn an_orchestrator_without_a_conversation_starts_over_with_its_whole_brief() {
        let mut team = Team::new(false);
        let (lead, coder) = (team.lead, team.coder);
        team.works(coder);
        team.turn_ends(coder);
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
        team.works(coder);
        team.turn_ends(coder);
        let files = team.setup.app.projects.pane_by(coder).and_then(|t| t.context.conversation_files());
        let (_, relative) = files.expect("the coder's conversation").remove(0);
        let theirs = team.setup.config.path().join("accounts/claude/personal").join(relative);
        std::fs::create_dir_all(theirs.parent().expect("its folder")).expect("its folder");
        std::fs::write(&theirs, "theirs\n").expect("their transcript");
        team.waits_for_personal();

        team.drive(later());
        pump_until(&mut team.setup.app, &team.setup.rx, "the change ends", |app| app.team_change_text(RUN).is_none());

        assert_eq!(team.generations(), [0, 0]);
        assert!(toast(&team.setup.app).is_some_and(|t| t.starts_with("could not restart the team")));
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
        let dialog = FlowAccountNow { run: RUN, cut: Vec::new(), fresh: Vec::new(), scroll: 0 };
        team.app().overlay = Some(Overlay::FlowAccountNow(Box::new(dialog)));

        team.app().confirm_flow_account_now();

        assert_eq!(shown(&team.setup.app), Some((vec!["coder".to_string()], Vec::new())));
        assert_eq!(team.generations(), [0, 0]);
        team.quit();
    }

    #[test]
    fn now_with_nothing_cut_and_nothing_new_restarts_without_asking() {
        let mut team = Team::new(true);
        let coder = team.coder;
        team.works(coder);
        team.turn_ends(coder);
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
