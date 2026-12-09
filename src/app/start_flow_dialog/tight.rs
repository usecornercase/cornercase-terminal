use std::time::Instant;

use ratatui::layout::Rect;

use super::run_on::Run;
use crate::app::App;
use crate::app::overlay::Overlay;
use crate::app::toast::Toast;
use crate::flows::start::Start;
use crate::ui;

impl App {
    pub(in crate::app) fn follow_start_tight(&mut self) {
        let Some(Overlay::StartFlow { start, .. }) = &self.overlay else { return };
        let tight = self.start_tight(start);
        if let Some(start) = self.start_flow() {
            start.tight = tight;
        }
    }

    fn start_tight(&self, start: &Start) -> Option<String> {
        if start.waiting || start.elsewhere() {
            return None;
        }
        let short = self.short_here(&start.selected()?.flow, Instant::now())?;
        let (taken, runs) = self.own_runs();
        Some(short.here((taken.reserved, runs)))
    }

    pub(super) fn start_flow_lost_room(&mut self) -> bool {
        let warned = self.start_flow().is_some_and(|start| start.tight.is_some());
        self.follow_start_tight();
        !warned && self.start_flow().is_some_and(|start| start.tight.is_some())
    }

    pub(super) fn start_flow_later(&mut self, project: u64, run: Run, area: Rect) {
        let queued = self.starting_of(run).and_then(|mut starting| {
            starting.follow_task();
            self.queue_run(project, starting, area).map_err(String::from)
        });
        match queued {
            Ok(id) => {
                self.overlay = None;
                let text = format!("{} starts when this computer has room", self.queued_name(id));
                self.messages.toast = Some(Toast::new(text, ui::ToastIcon::Check));
            }
            Err(why) => {
                if let Some(start) = self.start_flow() {
                    start.notice = Some(why);
                }
            }
        }
    }
}
