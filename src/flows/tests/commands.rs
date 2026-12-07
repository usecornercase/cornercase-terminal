use super::*;

#[test]
fn a_role_starts_without_asking_with_its_model_its_arguments_and_its_environment() {
    let mut config = Config::default();
    config.agent_args.insert("claude".into(), vec!["--dangerously-skip-permissions".into(), "--verbose".into()]);
    let role = Role {
        name: "coder".into(),
        agent: "claude".into(),
        model: Some("opus".into()),
        args: vec!["--add-dir".into(), "../docs".into()],
        env: [("CLAUDE_CODE_USE_BEDROCK".to_string(), "1".to_string())].into(),
        ..Role::default()
    };
    assert_eq!(
        command(&config, &role, None).as_deref(),
        Some(
            "env CLAUDE_CODE_USE_BEDROCK=1 claude --dangerously-skip-permissions --verbose --model opus --add-dir \
             ../docs"
        )
    );
}

#[test]
fn a_model_in_the_settings_gives_way_to_the_roles() {
    let mut config = Config::default();
    config.agent_args.insert("codex".into(), vec!["--model".into(), "o3".into(), "--search".into()]);
    let role = Role { agent: "codex".into(), model: Some("gpt-5.5".into()), ..Role::default() };
    assert_eq!(
        command(&config, &role, None).as_deref(),
        Some("codex --dangerously-bypass-approvals-and-sandbox --search --model gpt-5.5")
    );
}

#[rstest::rstest]
#[case::a_model_beats_every_other(Some("gpt-5.5"), &["-m", "o4", "--search"], "--model gpt-5.5 --search")]
#[case::args_beat_the_settings(None, &["--model=o4", "--search"], "--model=o4 --search")]
#[case::the_settings_stay_otherwise(None, &["--search"], "-m o3 --search")]
fn a_role_model_then_its_arguments_beat_the_settings_model(
    #[case] model: Option<&str>,
    #[case] args: &[&str],
    #[case] expected: &str,
) {
    let mut config = Config::default();
    config.agent_args.insert("codex".into(), vec!["-m".into(), "o3".into()]);
    let role = Role {
        agent: "codex".into(),
        model: model.map(str::to_string),
        args: args.iter().map(|a| (*a).to_string()).collect(),
        ..Role::default()
    };
    let line = command(&config, &role, None).expect("a known agent");
    assert_eq!(line, format!("codex --dangerously-bypass-approvals-and-sandbox {expected}"));
}

#[rstest::rstest]
#[case::an_effort_beats_every_other(Some("high"), &["--effort", "low", "-v"], "--effort high -v")]
#[case::args_beat_the_settings(None, &["--effort=low", "-v"], "--effort=low -v")]
#[case::the_settings_stay_otherwise(None, &["-v"], "--effort max -v")]
fn a_role_effort_then_its_arguments_beat_the_settings_effort(
    #[case] effort: Option<&str>,
    #[case] args: &[&str],
    #[case] expected: &str,
) {
    let mut config = Config::default();
    config.agent_args.insert("claude".into(), vec!["--effort".into(), "max".into()]);
    let role = Role {
        agent: "claude".into(),
        effort: effort.map(str::to_string),
        args: args.iter().map(|a| (*a).to_string()).collect(),
        ..Role::default()
    };
    let line = command(&config, &role, None).expect("a known agent");
    assert_eq!(line, format!("claude --dangerously-skip-permissions {expected}"));
    let resumed = resume(&config, &role, "c1".into(), None).expect("claude resumes");
    assert_eq!(resumed, format!("claude --dangerously-skip-permissions {expected} --resume c1"));
}

#[test]
fn a_role_resumes_with_its_mode_model_and_environment() {
    let role = Role {
        agent: "claude".into(),
        model: Some("opus".into()),
        env: [("CLAUDE_CODE_USE_BEDROCK".to_string(), "1".to_string())].into(),
        ..Role::default()
    };
    assert_eq!(
        resume(&Config::default(), &role, "c1".into(), None).as_deref(),
        Some("env CLAUDE_CODE_USE_BEDROCK=1 claude --dangerously-skip-permissions --model opus --resume c1")
    );
    assert_eq!(
        resume(&Config::default(), &Role { agent: "opencode".into(), ..Role::default() }, "c".into(), None),
        None
    );
}

#[rstest]
#[case::claude(
    "claude",
    "claude --dangerously-skip-permissions --add-dir /r/d",
    "claude --dangerously-skip-permissions --add-dir /r/d --resume c1"
)]
#[case::codex(
    "codex",
    "codex --dangerously-bypass-approvals-and-sandbox --add-dir /r/d",
    "codex resume --dangerously-bypass-approvals-and-sandbox --add-dir /r/d c1"
)]
#[case::cursor(
    "cursor",
    "cursor-agent --force --trust --add-dir /r/d",
    "cursor-agent --force --trust --add-dir /r/d --resume c1"
)]
#[case::gemini("gemini", "gemini --yolo --skip-trust", "gemini --yolo --skip-trust --resume c1")]
#[case::grok("grok", "grok --always-approve", "grok --always-approve --resume c1")]
#[case::copilot(
    "copilot",
    "copilot --allow-all --no-ask-user --add-dir /r/d",
    "copilot --allow-all --no-ask-user --add-dir /r/d --resume=c1"
)]
fn the_run_folder_is_the_last_argument(#[case] agent: &str, #[case] start: &str, #[case] resumed: &str) {
    let role = Role { agent: agent.into(), ..Role::default() };
    let dir = Some(std::path::Path::new("/r/d"));
    assert_eq!(command(&Config::default(), &role, dir).as_deref(), Some(start));
    assert_eq!(resume(&Config::default(), &role, "c1".into(), dir).as_deref(), Some(resumed));
}

#[rstest]
#[case::claude(Known::Claude, true)]
#[case::codex(Known::Codex, false)]
#[case::gemini(Known::Gemini, false)]
#[case::opencode(Known::Opencode, false)]
#[case::grok(Known::Grok, false)]
#[case::cursor(Known::Cursor, false)]
#[case::copilot(Known::Copilot, false)]
#[case::vibe(Known::Vibe, false)]
fn a_persona_is_the_system_prompt_only_where_the_agent_takes_one_from_a_file(
    #[case] kind: Known,
    #[case] native: bool,
) {
    let role = Role { agent: kind.name().into(), persona: Some("engineering-code-reviewer".into()), ..Role::default() };
    let dir = std::path::Path::new("r");
    let lines =
        [command(&Config::default(), &role, Some(dir)), resume(&Config::default(), &role, "c1".into(), Some(dir))];
    for line in lines.into_iter().flatten() {
        let given = line.split_once("--append-system-prompt-file ").map(|(_, rest)| rest);
        assert_eq!(given.is_some(), native, "{line}");
        assert!(given.is_none_or(|rest| rest.contains("engineering-code-reviewer.md")), "{line}");
        assert_eq!(line.contains("system-prompt"), native, "{line}");
    }
    assert_eq!(role.persona_flag(&Config::default()).is_some(), native);
    let without = Role { persona: None, ..role };
    assert!(!command(&Config::default(), &without, Some(dir)).expect("a known agent").contains("system-prompt"));
}

#[rstest]
#[case::apart(&["--append-system-prompt-file", "mine.md"])]
#[case::joined(&["--append-system-prompt-file=mine.md"])]
fn a_role_that_appends_its_own_file_reads_the_persona_instead(#[case] own: &[&str]) {
    let args = own.iter().map(|a| (*a).to_string()).collect();
    let role = Role { agent: "claude".into(), persona: Some("reviewer".into()), args, ..Role::default() };
    let line = command(&Config::default(), &role, Some(std::path::Path::new("r"))).expect("a known agent");
    assert_eq!(line.matches("--append-system-prompt-file").count(), 1, "{line}");
    assert!(line.contains("mine.md") && !line.contains("reviewer.md"), "{line}");
    assert_eq!(role.persona_flag(&Config::default()), None);
}

#[test]
fn an_agent_that_appends_its_own_file_for_every_launch_reads_the_persona_instead() {
    let mut config = Config::default();
    config.agent_args.insert("claude".into(), vec!["--append-system-prompt-file".into(), "mine.md".into()]);
    let role = Role { agent: "claude".into(), persona: Some("reviewer".into()), ..Role::default() };
    let dir = std::path::Path::new("r");
    let line = command(&config, &role, Some(dir)).expect("a known agent");
    assert_eq!(line.matches("--append-system-prompt-file").count(), 1, "{line}");
    assert!(!line.contains("reviewer.md"), "{line}");
    assert!(crate::flows::brief::member(&config, &role, None, Some(dir)).contains("read it again"));
}

#[test]
fn opencode_gets_no_folder_flag() {
    let role = Role { agent: "opencode".into(), ..Role::default() };
    let dir = Some(std::path::Path::new("/r/d"));
    assert_eq!(command(&Config::default(), &role, dir), command(&Config::default(), &role, None));
}

#[test]
fn the_branch_is_a_slug_of_the_tasks_first_words() {
    assert_eq!(
        branch("Fix the login form, then add a test for the empty password"),
        "fix-the-login-form-then-add-a-test"
    );
    assert_eq!(branch("¿Qué?"), "que");
    assert_eq!(branch("!!!"), "flow");
}

#[test]
fn every_known_agent_has_a_mode_that_never_asks() {
    for kind in Known::ALL {
        let role = Role { agent: kind.name().into(), ..Role::default() };
        let line = command(&Config::default(), &role, None).expect("known agent");
        assert!(line.starts_with(kind.name()), "{line}");
        assert!(line.len() > kind.name().len(), "{line}");
    }
    assert_eq!(command(&Config::default(), &Role { agent: "vim".into(), ..Role::default() }, None), None);
}
