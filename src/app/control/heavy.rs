use std::time::Instant;

use super::{Asked, Handled, conflict, json, malformed};
use crate::app::App;
use crate::control::contract::{Code, Refusal};
use crate::control::heavy::{HeavyRequest, HeavyTake, RUNNING, TurnLine};
use crate::heavy::{Asked as Wanted, Missing, Reading, Turn};
use crate::log;
use crate::project::Hierarchy;

const HOLDS_A_TURN: &str = "this connection already holds a turn; open another connection";
const NO_COMMAND: &str = "name the command and the pid of the process that runs it";

fn no_turn(turn: u64) -> Refusal {
    Refusal::new(Code::NotFound, format!("there is no turn {turn}; `cornercase heavy` lists them"))
}

impl App {
    pub(super) fn heavy_request(&mut self, asked: Asked, request: HeavyRequest) -> Handled {
        match request {
            HeavyRequest::Take(take) => self.heavy_take(asked, take),
            HeavyRequest::List => Ok(Some(json(&self.turn_list(asked.now)))),
            HeavyRequest::Start(start) => self.heavy_start_request(start.turn, asked.now),
        }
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
        let needs = take.memory.unwrap_or_else(|| self.config.heavy_memory());
        let wanted = Wanted { client, pid: take.pid, command: take.command, needs, pane, folder: take.folder };
        let turn = self.machines.heavy.turns.ask(wanted, now);
        log::info!("heavy", "turn asked", turn = turn, client = client, needs = needs);
        let line =
            if self.decide_heavy(now, Some(turn)) { self.running_line(turn) } else { self.heavy_waits(turn, now) };
        self.heavy_rows_changed();
        Ok(Some(json(&line)))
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
