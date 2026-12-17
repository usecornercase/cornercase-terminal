use std::time::Instant;

use super::{Asked, Handled, conflict, json, malformed};
use crate::app::App;
use crate::control::contract::{Code, Refusal};
use crate::control::heavy::{HeavyEnded, HeavyForget, HeavyForgotten, HeavyRequest, HeavyTake, RUNNING, TurnLine};
use crate::heavy::{Asked as Wanted, Missing, Reading, Turn};
use crate::log;
use crate::project::Hierarchy;

const HOLDS_A_TURN: &str = "this connection already holds a turn; open another connection";
const NO_COMMAND: &str = "name the command and the pid of the process that runs it";
const HOLDS_NO_TURN: &str = "this connection holds no turn";

fn no_turn(turn: u64) -> Refusal {
    Refusal::new(Code::NotFound, format!("there is no turn {turn}; `cornercase heavy` lists them"))
}

impl App {
    pub(super) fn heavy_request(&mut self, asked: Asked, request: HeavyRequest) -> Handled {
        match request {
            HeavyRequest::Take(take) => self.heavy_take(asked, take),
            HeavyRequest::List => Ok(Some(json(&self.turn_list(asked.now)))),
            HeavyRequest::Start(start) => self.heavy_start_request(start.turn, asked.now),
            HeavyRequest::End(end) => {
                let ended = self.end_heavy(asked.client, end.ok, asked.now);
                let ended = ended.ok_or_else(|| Refusal::new(Code::NotFound, HOLDS_NO_TURN))?;
                Ok(Some(json(&HeavyEnded { ended })))
            }
            HeavyRequest::Forget(forget) => Ok(Some(json(&self.heavy_forget(&asked, &forget)))),
        }
    }

    fn heavy_forget(&mut self, asked: &Asked, forget: &HeavyForget) -> HeavyForgotten {
        let key = (!forget.command.is_empty())
            .then(|| self.heavy_key(&forget.command, forget.folder.as_deref(), asked.asker.caller));
        HeavyForgotten { forgotten: self.forget_learned(key.as_ref()) }
    }

    fn heavy_take(&mut self, asked: Asked, take: HeavyTake) -> Handled {
        let Asked { client, asker, now, .. } = asked;
        if take.command.is_empty() || take.pid < 1 {
            return Err(malformed(NO_COMMAND));
        }
        if self.machines.heavy.turns.of_client(client).is_some() {
            return Err(conflict(HOLDS_A_TURN));
        }
        if let Some(inside) = take.inside.filter(|turn| self.machines.heavy.turns.get(*turn).is_some_and(Turn::running))
        {
            log::info!("heavy", "nested call", turn = inside, client = client);
            return Ok(Some(json(&TurnLine {
                turn: inside,
                state: RUNNING.into(),
                nested: true,
                ..TurnLine::default()
            })));
        }
        let pane = asker.caller.filter(|pane| self.projects.tab_of_pane(*pane).is_some());
        let wanted = self.wanted(client, pane, take);
        let (needs, source) = (wanted.needs, wanted.source.name());
        let turn = self.machines.heavy.turns.ask(wanted, now);
        log::info!("heavy", "turn asked", turn = turn, client = client, needs = needs, source = source);
        let line =
            if self.decide_heavy(now, Some(turn)) { self.running_line(turn) } else { self.heavy_waits(turn, now) };
        self.heavy_rows_changed();
        Ok(Some(json(&line)))
    }

    fn wanted(&self, client: u64, pane: Option<u64>, take: HeavyTake) -> Wanted {
        let key = self.heavy_key(&take.command, take.folder.as_deref(), pane);
        let (figures, origin) = self.heavy_figures(&key, take.memory);
        Wanted {
            client,
            pid: take.pid,
            command: take.command,
            needs: figures.needs,
            pane,
            folder: take.folder,
            source: figures.source,
            takes: figures.takes,
            own: figures.own,
            key,
            origin,
        }
    }

    fn heavy_start_request(&mut self, turn: u64, now: Instant) -> Handled {
        self.start_turn_now(turn, now)?;
        let found = self.machines.heavy.turns.get(turn).cloned().ok_or_else(|| no_turn(turn))?;
        Ok(Some(json(&self.turn_info(&found, &Reading::default(), now))))
    }

    pub(in crate::app) fn start_turn_now(&mut self, turn: u64, now: Instant) -> Result<(), Refusal> {
        match self.machines.heavy.turns.start_now(turn, now) {
            Err(Missing::NoTurn) => Err(no_turn(turn)),
            Err(Missing::Running) => Err(conflict(format!("turn {turn} is already running"))),
            Ok(()) => {
                log::info!("heavy", "turn started by hand", turn = turn);
                self.heavy_started(turn, true);
                Ok(())
            }
        }
    }
}
