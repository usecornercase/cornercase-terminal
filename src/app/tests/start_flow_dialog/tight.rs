use super::accounts::with_accounts;
use super::running::with_claude;
use super::*;
use crate::flows::start::{ANYWAY, QUEUE, WHEN_FREE};
use crate::os::memory::Memory;
use crate::queue::{State, Task};
use crate::text::GB;

const LINE: &str = "needs 4 GB, 1 GB free here";
const PHONE: Rect = Rect { x: 0, y: 0, width: 60, height: 30 };

fn cramp(app: &mut App) {
    app.machines.memory.read = || Ok(Memory { total: 16 * GB, available: GB });
}

fn free(app: &mut App) {
    app.machines.memory.read = || Ok(Memory { total: 64 * GB, available: 48 * GB });
}

fn cramped() -> Setup {
    let mut s = setup(true);
    cramp(&mut s.app);
    open_dialog(s)
}

fn line(app: &App) -> Option<&str> {
    start(app).tight.as_deref()
}

fn choices(app: &App) -> Vec<&'static str> {
    view(app, WIDE).buttons
}

fn queued(app: &App) -> Task {
    let entries = &app.panels.queued.queue().entries;
    assert_eq!(entries.len(), 1, "{entries:?}");
    entries[0].task.clone()
}

mod the_line {
    use super::*;

    #[test]
    fn shows_on_opening_with_both_choices() {
        let s = cramped();

        assert_eq!(view(&s.app, WIDE).warnings, [LINE]);
        assert_eq!(choices(&s.app), [dialog::EDIT, dialog::CANCEL, WHEN_FREE, ANYWAY]);
    }

    #[test]
    fn shows_on_opening_from_an_issue() {
        let mut s = setup(true);
        cramp(&mut s.app);

        from_issue(&mut s);

        assert_eq!(line(&s.app), Some(LINE));
    }

    #[test]
    fn never_shows_with_room_or_with_the_memory_unknown() {
        let mut s = opened(true);
        assert_eq!((line(&s.app), choices(&s.app).contains(&START)), (None, true));
        s.app.machines.memory.read = || Err(std::io::Error::other("no reading"));
        type_in(&mut s.app, "x", WIDE);
        assert_eq!((line(&s.app), choices(&s.app).contains(&START)), (None, true));
    }

    #[test]
    fn follows_the_selected_flow() {
        let s = setup(true);
        let flows = paths::flows(s.app.config_file.path());
        let mut big = s.app.flow_listing(None).flows.remove(0).flow;
        big.name = "Big".into();
        big.memory = Some("12GB".into());
        crate::flows::store::save(&flows, &big, None).expect("save the flow");
        let mut s = open_dialog(s);
        assert_eq!(line(&s.app), None);

        click_flow(&mut s.app, "Big", 0);
        assert_eq!(line(&s.app), Some("needs 12 GB, 6 GB free here"));

        click_flow(&mut s.app, "Quick", 0);
        assert_eq!(line(&s.app), None);
    }

    #[test]
    fn goes_away_by_itself_once_there_is_room() {
        let mut s = cramped();
        free(&mut s.app);

        s.app.refresh(Instant::now());

        assert_eq!(line(&s.app), None);
    }
}

mod the_diagram {
    use super::*;

    const FITS: Rect = Rect { x: 0, y: 0, width: 50, height: 30 };
    const TOO_NARROW: Rect = Rect { width: 44, ..FITS };

    fn over_the_list() -> Setup {
        let mut s = opened(true);
        button(&mut s.app, FITS, dialog::DIAGRAM);
        cramp(&mut s.app);
        s.app.refresh(Instant::now());
        assert_eq!(line(&s.app), Some(LINE));
        s
    }

    #[test]
    fn keeps_its_way_back_to_the_list_when_the_room_goes() {
        let mut s = over_the_list();
        assert!(view(&s.app, FITS).diagram);

        button(&mut s.app, FITS, dialog::FORM);

        assert!(!view(&s.app, FITS).diagram);
    }

    #[test]
    fn gives_way_to_the_list_when_its_way_back_does_not_fit() {
        let mut s = over_the_list();
        let shown = view(&s.app, TOO_NARROW);
        assert_eq!((shown.diagram, shown.buttons.as_slice()), (false, [WHEN_FREE, ANYWAY].as_slice()));

        click_flow_in(&mut s.app, TOO_NARROW, "Cross review", 0);

        assert_eq!(selected(&s.app), "Cross review");
    }
}

mod start_anyway {
    use super::*;

    #[test]
    fn starts_the_team_and_the_line_leaves_while_it_starts() {
        let mut s = cramped();
        let _dirs = with_claude(&mut s);
        type_in(&mut s.app, "Fix the login form", WIDE);

        button(&mut s.app, WIDE, ANYWAY);

        assert!(start(&s.app).waiting);
        assert_eq!(line(&s.app), None);
        s.app.refresh(Instant::now());
        assert_eq!(line(&s.app), None);
        pump_until(&mut s.app, &s.rx, "the team's tabs open", |a| !a.runs.all().is_empty());
        assert!(s.app.overlay.is_none());
    }

    #[test]
    fn counts_the_runs_already_here() {
        let mut s = opened(true);
        let _dirs = with_claude(&mut s);
        type_in(&mut s.app, "Fix the login form", WIDE);
        button(&mut s.app, WIDE, START);
        pump_until(&mut s.app, &s.rx, "the team's tabs open", |a| !a.runs.all().is_empty());

        s.app.open_start_flow(s.app.start_flow_here());

        assert_eq!(line(&s.app), Some("needs 4 GB, 2 GB free here (4 GB reserved by 1 run)"));
    }

    #[test]
    fn is_asked_for_when_the_room_went_since_the_dialog_was_drawn() {
        let mut s = opened(true);
        let _dirs = with_claude(&mut s);
        type_in(&mut s.app, "Fix the login form", WIDE);
        cramp(&mut s.app);

        button(&mut s.app, WIDE, START);

        assert_eq!((line(&s.app), start(&s.app).waiting), (Some(LINE), false));
        button(&mut s.app, WIDE, ANYWAY);
        assert!(start(&s.app).waiting);
    }

    #[test]
    fn brings_the_line_back_when_the_run_could_not_start() {
        let mut s = cramped();
        let dirs = with_claude(&mut s);
        let blocked = dirs[0].path().join("a file");
        std::fs::write(&blocked, "").expect("write a file where the worktrees go");
        s.app.config.worktrees_dir = blocked.display().to_string();
        type_in(&mut s.app, "Fix the login form", WIDE);
        button(&mut s.app, WIDE, ANYWAY);

        pump_until(
            &mut s.app,
            &s.rx,
            "the worktree fails",
            |a| matches!(&a.overlay, Some(Overlay::StartFlow { start, .. }) if !start.waiting),
        );

        assert_eq!(line(&s.app), Some(LINE));
    }
}

mod a_window_too_narrow_for_both_labels {
    use super::*;

    const NARROW: Rect = Rect { x: 0, y: 0, width: 36, height: 30 };

    fn asked() -> (Setup, [TempDir; 2]) {
        let mut s = cramped();
        let dirs = with_claude(&mut s);
        type_in(&mut s.app, "Fix the login form", NARROW);
        (s, dirs)
    }

    fn click_first_cell(app: &mut App, choice: usize) {
        let view = view(app, NARROW);
        let buttons = ui::start_buttons(NARROW, view.shape(), &view.buttons);
        click_in(app, buttons[buttons.len() - 2 + choice].as_position(), NARROW);
    }

    #[test]
    fn starts_the_run_from_the_first_cell_of_start_anyway() {
        let (mut s, _dirs) = asked();

        click_first_cell(&mut s.app, 1);

        assert_eq!(s.app.panels.queued.queue().entries, []);
        assert!(start(&s.app).waiting);
    }

    #[test]
    fn queues_the_run_from_the_short_label() {
        let (mut s, _dirs) = asked();
        assert_eq!(view(&s.app, NARROW).buttons, [QUEUE, ANYWAY]);

        click_first_cell(&mut s.app, 0);

        assert!(s.app.overlay.is_none());
        assert_eq!(queued(&s.app).machine.as_deref(), Some("this computer"));
    }
}

mod when_there_is_room {
    use super::*;

    #[test]
    fn queues_the_run_for_this_computer_and_closes() {
        let mut s = cramped();
        let _dirs = with_claude(&mut s);
        type_in(&mut s.app, "Fix the login form", WIDE);

        button(&mut s.app, WIDE, WHEN_FREE);

        assert!(s.app.overlay.is_none());
        let task = queued(&s.app);
        let id = s.app.panels.queued.queue().entries[0].id;
        assert_eq!(toast(&s.app), Some(format!("queued agent {id} starts when this computer has room").as_str()));
        assert_eq!((task.machine.as_deref(), task.flow.as_deref()), (Some("this computer"), Some("Full issue")));
        assert_eq!((task.prompt.as_str(), task.place.branch), ("Fix the login form", None));
        assert!(s.app.runs.all().is_empty());

        free(&mut s.app);
        wait_until("the queued run starts", || {
            drain(&mut s.app, &s.rx);
            s.app.refresh(Instant::now());
            matches!(s.app.panels.queued.queue().entries[0].state, State::Started { .. })
        });
        let workspace = s.app.runs.all()[0].workspace;
        let workspace = s.app.projects.workspace_by(workspace).expect("the run's workspace");
        assert_eq!(git::branch(&workspace.path).as_deref(), Some("fix-the-login-form"));
    }

    #[test]
    fn keeps_the_branch_the_name_and_the_account_chosen_for_an_issue() {
        let mut s = setup(true);
        let _dirs = with_claude(&mut s);
        with_accounts(&mut s);
        cramp(&mut s.app);
        from_issue(&mut s);
        let Some(Overlay::StartFlow { start, .. }) = &mut s.app.overlay else { panic!("the dialog is not open") };
        start.seed_accounts(&[("claude".to_string(), String::new())].into());

        button(&mut s.app, WIDE, WHEN_FREE);

        let task = queued(&s.app);
        assert_eq!(task.place.branch.as_deref(), Some("issue-7-fix-the-login"));
        assert_eq!(task.workspace_name.as_deref(), Some("#7 Fix the login"));
        assert_eq!(task.accounts.get("claude").map(String::as_str), Some(""));
    }

    #[test]
    fn a_refusal_stays_in_the_dialog() {
        let mut s = cramped();
        type_in(&mut s.app, "Fix the login form", WIDE);

        button(&mut s.app, WIDE, WHEN_FREE);

        let notice = start(&s.app).notice.clone().unwrap_or_default();
        assert!(notice.contains("cannot find on its PATH"), "{notice}");
        assert_eq!(s.app.panels.queued.queue().entries, []);
    }
}

mod pages {
    use super::*;

    #[test]
    fn wide_without_room() {
        let mut s = cramped();
        type_in(&mut s.app, "Add a dark mode to the settings page", WIDE);
        insta::assert_snapshot!(format!("{}", render(&mut s.app, WIDE).backend()));
    }

    #[test]
    fn narrow_without_room() {
        let mut s = cramped();
        type_in(&mut s.app, "Add a dark mode to the settings page", PHONE);
        insta::assert_snapshot!(format!("{}", render(&mut s.app, PHONE).backend()));
    }
}
