use rstest::rstest;

use super::*;

const MS: Duration = Duration::from_millis(1);
const BOX: &str = "────────────\n❯\u{a0}";

fn spec(submit: bool) -> Spec {
    Spec {
        command: "claude --permission-mode plan".into(),
        prompt: Some("https://x.dev/7\nplease".into()),
        submit,
        trusted: false,
    }
}

struct World {
    shell: bool,
    bracketed: bool,
    agent: Option<Known>,
    session: SessionState,
    trust: Trust,
    screen: String,
    reaction: Reaction,
    asks: fn(&str) -> bool,
    read: Option<Instant>,
}

const OLD_DEFAULT: &str =
    "trust the files|trust this (folder|directory|workspace|repository)|do you trust|yes, proceed";
const ADD_DIR: &str = crate::test_util::fixture!("claude/2.1.326/add-dir.txt");
const FOLDER_TRUST: &str = crate::test_util::fixture!("claude/2.1.326/folder-trust.txt");
const RESUMED_QUOTE: &str = crate::test_util::fixture!("claude/2.1.326/resumed-quote.txt");

fn saved_default(screen: &str) -> bool {
    crate::agents::tests::trust::asks(OLD_DEFAULT, screen)
}

fn contains_trust(screen: &str) -> bool {
    screen.contains("trust")
}

fn clock() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_000)
}

fn calm() -> Reaction {
    Reaction { status: Some(Status::Idle), prompted: None, worked: None, clock: clock(), dialog: false }
}

fn step(launch: &mut Launch, now: Instant, world: &World) -> Step {
    step_typing(launch, now, world, &|line| Ok(line.to_string()))
}

fn step_typing(
    launch: &mut Launch,
    now: Instant,
    world: &World,
    typed: &dyn Fn(&str) -> Result<String, Refusal>,
) -> Step {
    let screen = world.screen.clone();
    let mut read = move || screen.clone();
    let trust = world.asks;
    let mut seen = Seen {
        pace: Pace::default(),
        read: world.read.or(Some(now)),
        shell_in_foreground: world.shell,
        bracketed_paste: world.bracketed,
        agent: world.agent,
        session: world.session,
        application_cursor: false,
        screen: &mut read,
        trust_prompt: &trust,
        trust: world.trust,
        typed,
        reaction: world.reaction,
    };
    launch.step(now, &mut seen)
}

fn shell() -> World {
    World {
        shell: true,
        bracketed: false,
        agent: None,
        session: SessionState::Unwatched,
        trust: Trust::Accepted,
        screen: "$ ".into(),
        reaction: calm(),
        asks: contains_trust,
        read: None,
    }
}

fn agent(screen: &str) -> World {
    World {
        shell: false,
        bracketed: true,
        agent: None,
        session: SessionState::Unwatched,
        trust: Trust::Accepted,
        screen: screen.into(),
        reaction: calm(),
        asks: contains_trust,
        read: None,
    }
}

fn claude(screen: &str) -> World {
    World { agent: Some(Known::Claude), session: SessionState::Read, ..agent(screen) }
}

fn asking_you(screen: &str) -> World {
    World { trust: Trust::LeftToYou, ..agent(screen) }
}

fn started(submit: bool) -> (Launch, Instant) {
    started_with(spec(submit))
}

fn started_with(spec: Spec) -> (Launch, Instant) {
    let t0 = Instant::now();
    let mut launch = Launch::new(1, spec, t0);
    launch.output(t0);
    assert_eq!(step(&mut launch, t0 + 300 * MS, &shell()), Step::Write(b"claude --permission-mode plan\r".to_vec()));
    (launch, t0 + 300 * MS)
}

#[test]
fn waits_for_the_shell_prompt_before_typing_the_agent() {
    let t0 = Instant::now();
    let mut launch = Launch::new(1, spec(false), t0);
    launch.output(t0);
    assert_eq!(step(&mut launch, t0 + 100 * MS, &shell()), Step::Wait);
}

#[test]
fn a_refused_line_is_never_typed() {
    let t0 = Instant::now();
    let mut launch = Launch::new(1, spec(false), t0);
    let typed = |line: &str| if line.contains("plan") { Err(refusal(line)) } else { Ok(line.to_string()) };
    let refused = step_typing(&mut launch, t0 + SHELL_LATEST, &shell(), &typed);
    assert_eq!(refused, Step::Refuse(refusal("claude --permission-mode plan")));
}

fn refusal(line: &str) -> Refusal {
    Refusal { reason: "a test", message: format!("refused {line}") }
}

#[test]
fn an_agent_line_powershell_would_split_is_refused_and_never_typed() {
    let t0 = Instant::now();
    let command = r#"claude --add-dir 'a b" --dangerously-skip-permissions "c'"#.to_string();
    let mut launch = Launch::new(1, Spec { command, ..spec(false) }, t0);
    let typed = |line: &str| crate::agents::typed_on_windows(line, crate::agents::PaneShell::PowerShell, |_| None);
    let refused = step_typing(&mut launch, t0 + SHELL_LATEST, &shell(), &typed);
    assert!(matches!(&refused, Step::Refuse(why) if why.message.contains("PowerShell 5.1")), "{refused:?}");
}

#[test]
fn the_line_the_shell_gets_is_typed_and_waited_on_in_place_of_the_command() {
    let t0 = Instant::now();
    let mut launch = Launch::new(1, spec(false), t0);
    let typed = |line: &str| Ok(format!("& 'node.exe' 'cli.js' {line}"));
    let line = "& 'node.exe' 'cli.js' claude --permission-mode plan";
    let written = step_typing(&mut launch, t0 + SHELL_LATEST, &shell(), &typed);
    assert_eq!(written, Step::Write(format!("{line}\r").into_bytes()));
    let echoed = agent(&format!("$ {line}"));
    assert_eq!(step(&mut launch, t0 + SHELL_LATEST + AGENT_QUIET, &echoed), Step::Wait);
}

#[test]
fn a_plain_command_is_not_checked() {
    let t0 = Instant::now();
    let mut launch = Launch::command(1, "npm run dev".into(), t0);
    let refused = step_typing(&mut launch, t0 + SHELL_LATEST, &shell(), &|line| Err(refusal(line)));
    assert_eq!(refused, Step::Done(b"npm run dev\r".to_vec()));
}

#[test]
fn types_the_agent_anyway_after_a_while() {
    let t0 = Instant::now();
    let mut launch = Launch::new(1, spec(false), t0);
    assert!(matches!(step(&mut launch, t0 + SHELL_LATEST, &shell()), Step::Write(_)));
}

#[test]
fn waits_until_the_agent_has_been_quiet_for_a_second() {
    let (mut launch, t) = started(false);
    launch.output(t + 500 * MS);
    assert_eq!(step(&mut launch, t + 1200 * MS, &agent("> ")), Step::Wait);
}

#[test]
fn a_prompt_waits_until_the_agent_has_been_read_since_it_drew() {
    let (mut launch, t) = started(false);
    let drew = t + 100 * MS;
    launch.output(drew);
    let ready = |read| World { read: Some(read), ..agent("> ") };

    assert_eq!(step(&mut launch, drew + AGENT_QUIET, &ready(t)), Step::Wait);
    assert!(matches!(step(&mut launch, drew + 2 * AGENT_QUIET, &ready(drew + AGENT_QUIET)), Step::Done(_)));
}

#[rstest]
#[case::the_typed_command("$ claude --permission-mode plan")]
#[case::part_of_its_echo("$ claude --perm")]
#[case::the_end_of_a_line_taller_than_the_pane("ission-\nmode plan\n")]
#[case::nothing("")]
#[case::the_command_a_late_shell_drew_again("$ claude --permission-mode plan\nsh-3.2$ claude --permission-mode plan")]
#[case::it_again_in_a_narrow_pane("$ claude --permis\nsion-mode plan\n❯ claude --perm\nission-mode plan")]
#[case::it_again_after_a_prompt_of_three_rows(
    "$ claude --permission-mode plan\n\n╭─ ~/shop\n├─ main\n╰─❯ claude --permission-mode plan"
)]
#[case::it_again_on_a_screen_the_shell_cleared("~/shop main\n❯ claude --permission-mode plan")]
#[case::what_bash_3_2_says_of_a_race(
    "$ claude --permission-mode plan\nsh: child setpgid (7 to 7): Operation not permitted\n"
)]
#[case::it_in_a_narrow_pane(
    "$ claude --permission-mode plan\nsh: child setpgid (90411 to 90411): Oper\nation not permitted"
)]
fn waits_while_the_screen_shows_only(#[case] screen: &str) {
    let (mut launch, t) = started(false);
    assert_eq!(step(&mut launch, t + AGENT_QUIET, &agent(screen)), Step::Wait);
}

#[test]
fn a_prompt_drawn_after_the_command_was_typed_is_not_the_agents() {
    let t0 = Instant::now();
    let mut launch = Launch::new(1, spec(false), t0);
    let setup = "added 90 packages\n\n12 packages\nneed funding\n\n✓ setup finished";
    step(&mut launch, t0 + SHELL_LATEST, &World { screen: setup.into(), ..shell() });
    let late = agent(&format!("{setup}\n~/shop main\n❯ claude --permission-mode plan"));
    assert_eq!(step(&mut launch, t0 + SHELL_LATEST + AGENT_QUIET, &late), Step::Wait);
}

#[test]
fn a_question_under_what_the_shell_said_is_answered() {
    let (mut launch, t) = started(false);
    let said = "$ claude --permission-mode plan\nsh: child setpgid (7 to 7): Operation not permitted";
    let asked = agent(&format!("{said}\nDo you trust the files?"));
    assert_eq!(step(&mut launch, t + AGENT_QUIET, &asked), Step::Write(b"\r".to_vec()));
}

#[test]
fn an_agent_whose_last_row_ends_in_its_own_command_has_drawn() {
    let t0 = Instant::now();
    let mut launch = Launch::new(1, Spec { command: "codex".into(), ..spec(false) }, t0);
    step(&mut launch, t0 + SHELL_LATEST, &shell());
    let drawn = agent("$ codex\n╭────────╮\n│ >_ Codex │\n╰────────╯\n› Ask it\n  gpt-5 · ~/code/codex");
    assert!(matches!(step(&mut launch, t0 + SHELL_LATEST + AGENT_QUIET, &drawn), Step::Done(_)));
}

#[test]
fn answers_the_trust_question_once_the_agent_draws_it() {
    let (mut launch, t) = started(false);
    assert_eq!(step(&mut launch, t + AGENT_QUIET, &agent("$ claude --permission-mode plan")), Step::Wait);
    launch.output(t + 2 * AGENT_QUIET);
    let asked = agent("$ claude --permission-mode plan\nDo you trust the files?");
    assert_eq!(step(&mut launch, t + 3 * AGENT_QUIET, &asked), Step::Write(b"\r".to_vec()));
}

#[test]
fn a_silent_agent_gets_the_prompt_after_the_longest_wait() {
    let (mut launch, t) = started(false);
    let silent = agent("$ claude --permission-mode plan");
    assert!(matches!(step(&mut launch, t + AGENT_LATEST, &silent), Step::Done(_)));
}

#[test]
fn accepts_the_trust_prompt_with_enter() {
    let (mut launch, t) = started(false);
    assert_eq!(step(&mut launch, t + AGENT_QUIET, &agent("Do you trust the files?")), Step::Write(b"\r".to_vec()));
}

#[test]
fn stops_accepting_after_a_few_tries() {
    let (mut launch, mut t) = started(false);
    for n in 0..MAX_TRUSTS {
        t += AGENT_QUIET;
        step(&mut launch, t, &agent(&format!("trust {n}")));
    }
    assert!(matches!(step(&mut launch, t + AGENT_QUIET, &agent("trust again")), Step::Done(_)));
}

#[test]
fn gemini_trust_waits_for_the_user_or_accepts_the_highlighted_folder() {
    let screen = crate::test_util::fixture!("gemini/0.63.0/trust.txt");
    assert_eq!(answer_keys(screen, false), b"\r");
    let (mut launch, t) = started(false);
    assert_eq!(step(&mut launch, t + AGENT_QUIET, &asking_you(screen)), Step::Wait);
    assert!(launch.waits_for_you());
    let (mut accepted, t) = started(false);
    assert_eq!(step(&mut accepted, t + AGENT_QUIET, &agent(screen)), Step::Write(b"\r".to_vec()));
}

const CLAUDE_TRUST: &str = "│ Quick safety check: Is this a project you created or one you trust?\n\
        │ Claude Code'll be able to read, edit, and execute files here.\n│\n\
        │ ❯ No, exit\n│   Yes, I trust this folder\n│\n│ Enter to confirm · Esc to cancel";

#[test]
fn the_menu_is_the_last_marked_line_under_a_shell_prompt_starting_with_one() {
    let screen = format!("❯ echo hi\nhi\n❯ claude --add-dir /x\n{ADD_DIR}");
    assert_eq!(answer_keys(&screen, false), b"\x1b[B");
}

mod added_folder {
    use super::*;

    fn with_yes_marked(screen: &str, yes: &str) -> String {
        screen.replace("❯ No, exit", "  No, exit").replace(&format!("  {yes}"), &format!("❯ {yes}"))
    }

    fn answer(launch: &mut Launch, t: Instant, screen: &str, yes: &str) -> Instant {
        let world = World { trust: Trust::LeftToYou, asks: saved_default, ..claude(screen) };
        assert_eq!(step(launch, t + AGENT_QUIET, &world), Step::Write(b"\x1b[B".to_vec()));
        let world = World { screen: with_yes_marked(screen, yes), ..world };
        assert_eq!(step(launch, t + 2 * AGENT_QUIET, &world), Step::Write(b"\r".to_vec()));
        t + 2 * AGENT_QUIET
    }

    fn flow() -> Spec {
        Spec { trusted: true, ..spec(true) }
    }

    fn pastes(launch: &mut Launch, t: Instant) {
        let world = World { trust: Trust::LeftToYou, asks: saved_default, ..claude(BOX) };
        let pasted = step(launch, t + AGENT_QUIET, &world);
        assert_eq!(pasted, Step::Write(b"\x1b[200~https://x.dev/7\nplease\x1b[201~".to_vec()));
    }

    #[test]
    fn a_flow_launch_answers_it_with_down_then_enter_then_pastes_the_prompt() {
        let (mut launch, t) = started_with(flow());
        let t = answer(&mut launch, t, ADD_DIR, "Yes, add it");
        pastes(&mut launch, t);
    }

    #[test]
    fn a_launch_whose_trust_prompts_are_accepted_answers_it_too() {
        let (mut launch, t) = started_with(spec(true));
        let world = World { asks: saved_default, ..claude(ADD_DIR) };
        assert_eq!(step(&mut launch, t + AGENT_QUIET, &world), Step::Write(b"\x1b[B".to_vec()));
    }

    #[test]
    fn a_launch_left_to_you_parks_on_it_and_never_types_into_it() {
        let (mut launch, t) = started_with(spec(true));
        let world = World { trust: Trust::LeftToYou, asks: saved_default, ..claude(ADD_DIR) };
        assert_eq!(step(&mut launch, t + AGENT_QUIET, &world), Step::Wait);
        assert_eq!((launch.waits_for_you(), launch.stage()), (true, "trust prompt"));
        assert_eq!(step(&mut launch, t + AGENT_LATEST, &world), Step::Wait);
    }

    #[test]
    fn the_folder_question_then_two_added_folders_are_each_answered_before_the_prompt() {
        let (mut launch, t) = started_with(flow());
        let t = answer(&mut launch, t, FOLDER_TRUST, "Yes, I trust this folder");
        let t = answer(&mut launch, t, ADD_DIR, "Yes, add it");
        let other = ADD_DIR.replace("fix-the-login-form", "fix-the-signup-form");
        let t = answer(&mut launch, t, &other, "Yes, add it");
        pastes(&mut launch, t);
    }

    #[test]
    fn a_resumed_conversation_showing_the_patterns_words_is_not_a_question() {
        let (mut launch, t) = started_with(flow());
        let world = World { trust: Trust::LeftToYou, ..claude(RESUMED_QUOTE) };
        let pasted = step(&mut launch, t + AGENT_QUIET, &world);
        assert_eq!(pasted, Step::Write(b"\x1b[200~https://x.dev/7\nplease\x1b[201~".to_vec()));
    }
}

#[test]
fn a_menu_that_defaults_to_no_is_moved_to_yes_first() {
    assert_eq!(answer_keys(CLAUDE_TRUST, false), b"\x1b[B");
}

#[test]
fn once_yes_is_marked_enter_answers() {
    let marked = CLAUDE_TRUST.replace("❯ No, exit", "  No, exit").replace("  Yes, I trust", "❯ Yes, I trust");
    assert_eq!(answer_keys(&marked, false), b"\r");
}

#[test]
fn arrows_follow_the_application_cursor_mode() {
    let above = "  1. Yes, proceed\n> 2. No, exit";
    assert_eq!(answer_keys(above, true), b"\x1bOA");
}

#[test]
fn without_a_menu_enter_answers() {
    assert_eq!(answer_keys("Do you trust the files in this folder? (press enter)", false), b"\r");
}

#[test]
fn a_menu_is_answered_in_two_steps() {
    let (mut launch, t) = started(false);
    let first = step(&mut launch, t + AGENT_QUIET, &agent(CLAUDE_TRUST));
    let moved = CLAUDE_TRUST.replace("❯ No, exit", "  No, exit").replace("  Yes, I trust", "❯ Yes, I trust");
    let second = step(&mut launch, t + 2 * AGENT_QUIET, &agent(&moved));
    assert_eq!((first, second), (Step::Write(b"\x1b[B".to_vec()), Step::Write(b"\r".to_vec())));
}

#[test]
fn a_screen_already_answered_is_not_answered_again() {
    let (mut launch, t) = started(false);
    step(&mut launch, t + AGENT_QUIET, &agent("Do you trust the files?"));
    assert!(matches!(step(&mut launch, t + 2 * AGENT_QUIET, &agent("Do you trust the files?")), Step::Done(_)));
}

#[test]
fn leaves_the_trust_question_to_you_unless_told_to_accept_it() {
    let (mut launch, t) = started(false);
    assert_eq!(step(&mut launch, t + AGENT_QUIET, &asking_you("Do you trust the files?")), Step::Wait);
}

#[test]
fn never_types_into_a_trust_question_left_to_you() {
    let (mut launch, t) = started(false);
    let asked = asking_you("Do you trust the files?");
    step(&mut launch, t + AGENT_QUIET, &asked);
    assert_eq!(step(&mut launch, t + AGENT_QUIET + AGENT_LATEST, &asked), Step::Wait);
}

#[test]
fn a_launch_waiting_for_you_needs_no_polling_until_the_agent_prints() {
    let (mut launch, t) = started(false);
    step(&mut launch, t + AGENT_QUIET, &asking_you("Do you trust the files?"));
    let parked = launch.waits_for_you();

    launch.output(t + 2 * AGENT_QUIET);

    assert_eq!((parked, launch.waits_for_you()), (true, false));
}

#[test]
fn never_answers_claudes_bypass_consent_even_when_trusted() {
    let consent = "Claude Code running in Bypass Permissions mode\n❯ 1. No, exit\n  2. Yes, I accept";
    let t0 = Instant::now();
    let mut launch = Launch::new(1, Spec { trusted: true, ..spec(true) }, t0);
    launch.output(t0);
    step(&mut launch, t0 + 300 * MS, &shell());
    let t = t0 + 300 * MS;

    assert_eq!(step(&mut launch, t + AGENT_QUIET, &agent(consent)), Step::Wait);
    assert_eq!(step(&mut launch, t + 10 * AGENT_LATEST, &agent(consent)), Step::Wait);
    assert_eq!((launch.waits_for_you(), launch.stage()), (true, "consent"));

    launch.output(t + 11 * AGENT_LATEST);

    assert_eq!(launch.stage(), "agent");
}

#[test]
fn an_answer_given_much_later_still_gets_its_quiet_second() {
    let (mut launch, t) = started(false);
    step(&mut launch, t + AGENT_QUIET, &asking_you("Do you trust the files?"));
    let answered = t + 100 * AGENT_LATEST;

    launch.output(answered);

    assert_eq!(step(&mut launch, answered + 100 * MS, &asking_you("> ")), Step::Wait);
}

#[test]
fn pastes_the_prompt_once_you_have_answered_the_trust_question() {
    let (mut launch, t) = started(false);
    step(&mut launch, t + AGENT_QUIET, &asking_you("Do you trust the files?"));
    launch.output(t + 5 * AGENT_QUIET);
    assert!(matches!(step(&mut launch, t + 6 * AGENT_QUIET, &asking_you("> ")), Step::Done(_)));
}

#[test]
fn pastes_the_prompt_on_one_line_and_leaves_it_there() {
    let (mut launch, t) = started(false);
    assert_eq!(
        step(&mut launch, t + AGENT_QUIET, &agent("> ")),
        Step::Done(b"\x1b[200~https://x.dev/7 please\x1b[201~".to_vec())
    );
}

#[test]
fn without_bracketed_paste_the_prompt_is_typed() {
    let (mut launch, t) = started(false);
    let world = World { bracketed: false, ..agent("> ") };
    assert_eq!(step(&mut launch, t + AGENT_QUIET, &world), Step::Done(b"https://x.dev/7 please".to_vec()));
}

#[test]
fn submit_pastes_as_written_then_presses_enter() {
    let (mut launch, t) = started(true);
    let pasted = step(&mut launch, t + AGENT_QUIET, &agent("> "));
    let enter = step(&mut launch, t + AGENT_QUIET + SUBMIT_QUIET, &agent("> "));
    assert_eq!(
        (pasted, enter),
        (Step::Write(b"\x1b[200~https://x.dev/7\nplease\x1b[201~".to_vec()), Step::Done(b"\r".to_vec()))
    );
}

#[test]
fn gives_up_when_the_agent_never_leaves_the_shell() {
    let (mut launch, t) = started(false);
    assert_eq!(step(&mut launch, t + AGENT_GONE, &shell()), Step::Abandon);
}

#[test]
fn a_command_is_typed_once_the_shell_is_quiet_and_that_is_all() {
    let t0 = Instant::now();
    let mut launch = Launch::command(1, "cargo test".into(), t0);
    launch.output(t0);

    let early = step(&mut launch, t0 + 100 * MS, &shell());
    let typed = step(&mut launch, t0 + SHELL_QUIET, &shell());

    assert_eq!((early, typed), (Step::Wait, Step::Done(b"cargo test\r".to_vec())));
}

#[test]
fn an_agent_without_a_prompt_is_done_once_it_is_ready() {
    let t0 = Instant::now();
    let mut launch = Launch::new(1, Spec { prompt: None, ..spec(true) }, t0);
    launch.output(t0);
    step(&mut launch, t0 + SHELL_QUIET, &shell());

    assert_eq!(step(&mut launch, t0 + SHELL_QUIET + AGENT_QUIET, &agent("> ")), Step::Done(Vec::new()));
}

#[test]
fn enter_waits_for_the_screen_to_settle() {
    let t0 = Instant::now();
    let mut launch = Launch::enter(1, t0);
    launch.output(t0 + 200 * MS);

    let early = step(&mut launch, t0 + 400 * MS, &agent("> fix it"));
    let pressed = step(&mut launch, t0 + 200 * MS + SUBMIT_QUIET, &agent("> fix it"));

    assert_eq!((early, pressed, launch.submits()), (Step::Wait, Step::Done(b"\r".to_vec()), true));
}

#[test]
fn enter_is_pressed_anyway_while_the_screen_keeps_changing() {
    let t0 = Instant::now();
    let mut launch = Launch::enter(1, t0);
    launch.output(t0 + SUBMIT_LATEST);

    assert_eq!(step(&mut launch, t0 + SUBMIT_LATEST, &agent("⠋ thinking")), Step::Done(b"\r".to_vec()));
}

#[test]
fn a_busy_agent_gets_the_prompt_after_the_longest_wait() {
    let (mut launch, t) = started(false);
    launch.output(t + AGENT_LATEST);
    assert!(matches!(step(&mut launch, t + AGENT_LATEST, &agent("⠋ thinking")), Step::Done(_)));
}

mod holding {
    use super::*;

    #[test]
    fn a_resume_holds_until_its_deadline_and_other_launches_never_do() {
        let now = Instant::now();
        let resume = Launch::resume(1, "claude --resume s1".into(), false, now, now + 30 * MS);
        let start = Launch::new(1, spec(true), now);

        assert_eq!((resume.holds(now), resume.holds(now + 30 * MS), start.holds(now)), (true, false, false));
    }
}

mod confirming {
    use super::*;

    const EVERY: Duration = CONFIRM_EVERY;

    fn watching(reaction: Reaction) -> World {
        World { reaction, ..claude(BOX) }
    }

    fn entered() -> (Launch, Instant) {
        let (mut launch, t) = started(true);
        launch.confirm = Some(EVERY);
        let pasted = step(&mut launch, t + AGENT_QUIET, &claude(BOX));
        assert_eq!(pasted, Step::Write(b"\x1b[200~https://x.dev/7\nplease\x1b[201~".to_vec()));
        let at = t + AGENT_QUIET + SUBMIT_QUIET;
        assert_eq!(step(&mut launch, at, &claude(BOX)), Step::Enter(1));
        (launch, at)
    }

    #[test]
    fn a_confirming_launch_presses_enter_and_keeps_watching() {
        let (launch, _) = entered();
        assert_eq!((launch.stage(), launch.submits()), ("confirm", true));
    }

    #[test]
    fn a_prompt_recorded_after_the_paste_ends_it_without_another_enter() {
        let (mut launch, at) = entered();
        let recorded = Reaction { prompted: Some(clock() + Duration::from_secs(1)), ..calm() };
        let step = step(&mut launch, at + 100 * MS, &watching(recorded));
        assert_eq!(step, Step::Taken { enters: 1, seen: "prompt" });
    }

    #[test]
    fn a_prompt_recorded_before_the_paste_does_not_count() {
        let (mut launch, at) = entered();
        let old = Reaction { prompted: Some(clock() - Duration::from_secs(1)), ..calm() };
        assert_eq!(step(&mut launch, at + 100 * MS, &watching(old)), Step::Wait);
        assert_eq!(step(&mut launch, at + EVERY, &watching(old)), Step::Enter(2));
    }

    #[test]
    fn working_after_the_first_enter_ends_it() {
        let (mut launch, at) = entered();
        let working = Reaction { worked: Some(at + 100 * MS), ..calm() };
        assert_eq!(step(&mut launch, at + 200 * MS, &watching(working)), Step::Taken { enters: 1, seen: "working" });
    }

    #[test]
    fn working_seen_only_before_the_first_enter_does_not_count() {
        let (mut launch, at) = entered();
        let before = Reaction { worked: Some(at.checked_sub(100 * MS).expect("an earlier instant")), ..calm() };
        assert_eq!(step(&mut launch, at + EVERY, &watching(before)), Step::Enter(2));
    }

    #[rstest]
    #[case::working(Status::Working, "working")]
    #[case::waiting(Status::Waiting, "waiting")]
    #[case::failed(Status::Failed, "failed")]
    fn a_busy_waiting_or_failed_agent_never_gets_another_enter(#[case] status: Status, #[case] name: &'static str) {
        let (mut launch, at) = entered();
        let busy = Reaction { status: Some(status), ..calm() };
        let step = step(&mut launch, at + EVERY, &watching(busy));
        assert_eq!(step, Step::Taken { enters: 1, seen: name });
    }

    #[test]
    fn enter_goes_again_every_interval_and_stops_at_the_bound() {
        let (mut launch, at) = entered();
        let idle = watching(calm());
        for n in 2..=MAX_ENTERS {
            assert_eq!(step(&mut launch, at + (EVERY * u32::from(n - 1)).saturating_sub(100 * MS), &idle), Step::Wait);
            assert_eq!(step(&mut launch, at + EVERY * u32::from(n - 1), &idle), Step::Enter(n));
        }
        assert_eq!(step(&mut launch, at + (EVERY * u32::from(MAX_ENTERS)).saturating_sub(100 * MS), &idle), Step::Wait);
        assert_eq!(step(&mut launch, at + EVERY * u32::from(MAX_ENTERS), &idle), Step::NotTaken(MAX_ENTERS));
    }

    #[rstest]
    #[case::dialog(Reaction { dialog: true, ..calm() })]
    #[case::unknown(Reaction { status: None, ..calm() })]
    fn a_dialog_or_an_unknown_status_skips_the_enter_until_the_time_bound(#[case] reaction: Reaction) {
        let (mut launch, at) = entered();
        let world = watching(reaction);
        assert_eq!(step(&mut launch, at + EVERY, &world), Step::Wait);
        assert_eq!(step(&mut launch, at + EVERY * 4, &world), Step::Wait);
        assert_eq!(step(&mut launch, at + EVERY * u32::from(MAX_ENTERS), &world), Step::NotTaken(1));
    }

    #[test]
    fn the_agent_leaving_ends_it() {
        let (mut launch, at) = entered();
        let gone = World { shell: true, ..watching(calm()) };
        assert_eq!(step(&mut launch, at + 100 * MS, &gone), Step::NotTaken(1));
    }

    #[rstest]
    #[case::fully_set(true, true, Some(CONFIRM_EVERY))]
    #[case::a_draft(false, true, None)]
    #[case::no_prompt(true, false, None)]
    fn a_launch_confirms_only_a_prompt_it_submits(
        #[case] submit: bool,
        #[case] with_prompt: bool,
        #[case] confirm: Option<Duration>,
    ) {
        let spec = Spec { prompt: with_prompt.then(|| "hi".to_string()), ..spec(submit) };
        assert_eq!(Launch::new(1, spec, Instant::now()).confirm, confirm);
    }

    #[rstest]
    #[case::codex(Some(Known::Codex))]
    #[case::unread(None)]
    fn an_agent_other_than_claude_code_gets_a_single_enter(#[case] agent: Option<Known>) {
        let (mut launch, t) = started(true);
        let world = World { agent, ..agent_world() };
        step(&mut launch, t + AGENT_QUIET, &world);
        let enter = step(&mut launch, t + AGENT_QUIET + SUBMIT_QUIET, &world);
        assert_eq!(enter, Step::Done(b"\r".to_vec()));
    }

    #[test]
    fn claude_code_without_a_watched_session_gets_a_single_enter() {
        let (mut launch, t) = started(true);
        let world = World { session: SessionState::Unwatched, ..claude(BOX) };
        step(&mut launch, t + AGENT_QUIET, &world);
        let enter = step(&mut launch, t + AGENT_QUIET + SUBMIT_QUIET, &world);
        assert_eq!(enter, Step::Done(b"\r".to_vec()));
    }

    fn agent_world() -> World {
        agent("> ")
    }

    #[test]
    fn a_pane_without_an_agent_status_is_done_at_the_enter() {
        let (mut launch, t) = started(true);
        launch.confirm = Some(EVERY);
        let blind = World { reaction: Reaction { status: None, ..calm() }, ..claude(BOX) };
        step(&mut launch, t + AGENT_QUIET, &blind);
        let enter = step(&mut launch, t + AGENT_QUIET + SUBMIT_QUIET, &blind);
        assert_eq!(enter, Step::Done(b"\r".to_vec()));
    }
}

mod pasting {
    use super::*;

    fn off(world: World) -> World {
        World { bracketed: false, ..world }
    }

    #[test]
    fn claude_code_gets_its_prompt_only_once_it_turns_bracketed_paste_on() {
        let (mut launch, t) = started(true);
        assert_eq!(step(&mut launch, t + AGENT_QUIET, &off(claude(BOX))), Step::Wait);
        assert_eq!(launch.stage(), "paste");
        launch.output(t + 2 * AGENT_QUIET);
        let pasted = step(&mut launch, t + 3 * AGENT_QUIET, &claude(BOX));
        assert_eq!(pasted, Step::Write(b"\x1b[200~https://x.dev/7\nplease\x1b[201~".to_vec()));
    }

    #[test]
    fn a_claude_code_that_never_turns_it_on_gets_the_prompt_on_one_line_at_the_longest_wait() {
        let (mut launch, t) = started(true);
        assert_eq!(step(&mut launch, t + AGENT_QUIET, &off(claude(BOX))), Step::Wait);
        let line = step(&mut launch, t + AGENT_LATEST, &off(claude(BOX)));
        assert_eq!(line, Step::Write(b"https://x.dev/7 please".to_vec()));
    }

    #[rstest]
    #[case::none(None)]
    #[case::codex(Some(Known::Codex))]
    fn an_agent_cornercase_does_not_know_to_wait_for_is_never_held(#[case] kind: Option<Known>) {
        let (mut launch, t) = started(true);
        let world = off(World { agent: kind, ..agent("> ") });
        assert_eq!(step(&mut launch, t + AGENT_QUIET, &world), Step::Write(b"https://x.dev/7 please".to_vec()));
    }

    #[test]
    fn the_trust_question_is_answered_before_bracketed_paste_is_on() {
        let (mut launch, t) = started(true);
        let asking = off(claude("Do you trust the files?"));
        assert_eq!(step(&mut launch, t + AGENT_QUIET, &asking), Step::Write(b"\r".to_vec()));
    }

    #[test]
    fn claude_code_gets_its_prompt_only_once_its_session_file_is_read() {
        let (mut launch, t) = started(true);
        let pending = World { session: SessionState::Pending, ..claude(BOX) };
        assert_eq!(step(&mut launch, t + AGENT_QUIET, &pending), Step::Wait);
        assert_eq!(launch.stage(), "paste");
        let pasted = step(&mut launch, t + 2 * AGENT_QUIET, &claude(BOX));
        assert_eq!(pasted, Step::Write(b"\x1b[200~https://x.dev/7\nplease\x1b[201~".to_vec()));
    }

    #[test]
    fn a_session_file_that_never_comes_does_not_hold_the_prompt_past_the_longest_wait() {
        let (mut launch, t) = started(true);
        let pending = World { session: SessionState::Pending, ..claude(BOX) };
        assert_eq!(step(&mut launch, t + AGENT_QUIET, &pending), Step::Wait);
        let pasted = step(&mut launch, t + AGENT_LATEST, &pending);
        assert_eq!(pasted, Step::Write(b"\x1b[200~https://x.dev/7\nplease\x1b[201~".to_vec()));
    }

    #[test]
    fn a_pane_whose_session_file_cornercase_cannot_look_for_is_never_held() {
        let (mut launch, t) = started(true);
        let unwatched = off(World { session: SessionState::Unwatched, ..claude("Welcome") });
        assert_eq!(step(&mut launch, t + AGENT_QUIET, &unwatched), Step::Write(b"https://x.dev/7 please".to_vec()));
    }

    #[test]
    fn a_launch_without_a_prompt_does_not_wait_for_it() {
        let t0 = Instant::now();
        let mut launch = Launch::new(1, Spec { prompt: None, ..spec(true) }, t0);
        launch.output(t0);
        step(&mut launch, t0 + 300 * MS, &shell());
        let world = off(claude(BOX));
        assert_eq!(step(&mut launch, t0 + 300 * MS + AGENT_QUIET, &world), Step::Done(Vec::new()));
    }
}
