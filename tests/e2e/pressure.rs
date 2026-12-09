use serde_json::{Value, json};

use super::*;

fn sort_tab_is_bold(app: &Harness, name: &str) -> bool {
    let rows = app.screen.lock().screen().size().0;
    let Some((y, row)) =
        (0..rows).map(|y| (y, app.row(y))).find(|(_, row)| row.contains(" cpu ") && row.contains(" name "))
    else {
        return false;
    };
    let Some(at) = row.find(&format!(" {name} ")) else { return false };
    let x = u16::try_from(row[..at].chars().count() + 1).expect("a column");
    app.screen.lock().screen().cell(y, x).is_some_and(vt100::Cell::bold)
}

#[test]
fn critical_memory_shows_its_button_says_it_and_opens_processes_sorted_by_memory() {
    let mut app = Harness::open_with(Session::new(), ROWS, COLS, &[(PRESSURE_ENV, "memory=critical,cpu=normal")]);
    app.wait_for("the pressure button shows", |s| s.contains("memory critical"));
    app.wait_for("the notice names the computer", |s| s.contains("memory is critical on this computer"));

    let listed: Value = serde_json::from_str(&app.session.says(&["machines", "--json"])).expect("json");
    assert_eq!(listed["here"]["pressure"], json!({ "memory": "critical", "cpu": "normal" }));

    let at = app.position_of("memory critical");
    app.click(at);
    app.wait_for("Processes opens", |s| s.contains("Processes"));
    wait_until("the memory tab is the one selected", || sort_tab_is_bold(&app, "memory"));
}
