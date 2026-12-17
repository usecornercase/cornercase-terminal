use super::{Room, START, Start};
use crate::flows::dialog::{CANCEL, DIAGRAM, EDIT, FORM};

pub(crate) const ANYWAY: &str = "start anyway";
pub(crate) const WHEN_FREE: &str = "when there is room";
pub(crate) const QUEUE: &str = "queue";
const ENTER_STARTS: &str = "enter starts the flow";
const ENTER_ANYWAY: &str = "enter starts it anyway";
const DROPPED: [&str; 3] = [EDIT, DIAGRAM, CANCEL];
const DROPPED_WITH_DIAGRAM: [&str; 3] = [EDIT, CANCEL, FORM];

fn row_width(buttons: &[&str]) -> usize {
    let labels: usize = buttons.iter().map(|label| label.chars().count() + 2).sum();
    labels + buttons.len().saturating_sub(1)
}

impl Start {
    pub(super) fn start_buttons(&self, mut buttons: Vec<&'static str>, room: Room) -> Vec<&'static str> {
        if self.tight.is_none() {
            buttons.push(START);
            return buttons;
        }
        buttons.extend([WHEN_FREE, ANYWAY]);
        let order = if self.diagram { DROPPED_WITH_DIAGRAM } else { DROPPED };
        for dropped in order {
            if row_width(&buttons) <= room.buttons {
                break;
            }
            buttons.retain(|label| *label != dropped);
        }
        if row_width(&buttons) > room.buttons {
            return vec![QUEUE, ANYWAY];
        }
        buttons
    }

    pub(crate) fn diagram_on_top(&self, room: Room) -> bool {
        self.diagram && self.buttons(room).contains(&FORM)
    }

    pub(super) fn hint_tight(&self, hint: &str) -> String {
        if self.tight.is_some() { hint.replace(ENTER_STARTS, ENTER_ANYWAY) } else { hint.to_string() }
    }
}
