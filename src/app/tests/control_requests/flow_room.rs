use super::*;
use crate::agents::Known;
use crate::os::memory::Memory;
use crate::queue::State;
use crate::text::GB;

#[test]
fn a_run_that_waits_for_room_is_queued_here_on_every_system() {
    let mut apart = apart();
    crate::test_util::git(apart.folders[1].path(), &["init", "--quiet"]);
    let app = &mut apart.app;
    app.machines.memory.read = || Ok(Memory { total: 16 * GB, available: GB });
    let installed = std::env::current_exe().expect("a program that exists").display().to_string();
    app.config.agent_commands = Known::ALL.iter().map(|known| (known.name().to_string(), installed.clone())).collect();
    let run = json!({ "name": "Quick", "prompt": "Fix it", "project": app.projects[0].id, "when_free": true });

    let answer = ok(app, "flow-run", &run);

    assert_eq!(answer["reason"], json!("this computer has 1 GB free and the flow needs 4 GB"));
    let entries = &app.panels.queued.queue().entries;
    assert_eq!(entries.len(), 1);
    assert_eq!((answer["queued"].as_u64(), &entries[0].state), (Some(entries[0].id), &State::Pending));
    let task = &entries[0].task;
    assert_eq!((task.flow.as_deref(), task.machine.as_deref()), (Some("Quick"), Some("this computer")));
}
