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

mod cancel;
mod fresh_and_told;
mod held_meanwhile;
mod moving;
mod now;
mod once_idle;
mod the_row;
