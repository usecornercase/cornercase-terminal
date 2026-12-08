mod input_box {
    use rstest::rstest;

    use crate::agents::Known;

    const RULE: &str = "────────────────────────────────────────";
    const NAMED: &str = "──────────────────────────────── Mando ─";
    const FOOTER: &str = "  ⏵⏵ auto mode on · 1 shell · ← for agents";

    fn screen(lines: &[&str]) -> String {
        lines.join("\n")
    }

    #[rstest]
    #[case::empty(&["● Done.", "", RULE, "❯\u{a0}", RULE, FOOTER], Some(true))]
    #[case::with_text(&[RULE, "❯\u{a0}add tests", "  and run them", RULE, FOOTER], Some(true))]
    #[case::a_suggestion_list_above_it(&["  ❯ /model   Set the AI model", RULE, "❯\u{a0}/model", RULE], Some(true))]
    #[case::the_shell_details_panel(
        &["⎿  Command was manually backgrounded", RULE, "  Shell details", "  Status:   running",
          "  ← to go back · Esc/Enter/Space to close · x to stop"],
        Some(false)
    )]
    #[case::the_model_picker(&[RULE, "   Select model", "   ❯ 2.  Opus 5.5 ✔", "     3.  Fable 5.1"], Some(false))]
    #[case::the_transcript_view(&[RULE, "  Showing detailed transcript · ctrl+o to toggle"], Some(false))]
    #[case::the_prompt_history(&["  ❯ 49s ago  !sleep 300", "  ╭──────╮", "  │ ⌕ Filter history… │"], Some(false))]
    #[case::a_past_prompt_in_the_transcript(&["", "❯ fix the login", "", "● Fixed."], Some(false))]
    #[case::its_shell_mode(&[RULE, "! sleep 300", RULE, "  ! for shell mode"], Some(false))]
    #[case::named_and_empty(&["● Done.", "", NAMED, "❯\u{a0}", RULE, FOOTER], Some(true))]
    #[case::named_with_text(&[NAMED, "❯\u{a0}add tests", "  and run them", RULE, FOOTER], Some(true))]
    #[case::a_name_with_spaces_and_other_letters(
        &["────────────────────── Diseño de la señal ─", "❯\u{a0}", RULE, FOOTER],
        Some(true)
    )]
    #[case::a_name_with_a_longer_rule_after_it(&["──────────────────── Mando ──────────", "❯\u{a0}", RULE], Some(true))]
    #[case::a_named_rule_without_the_marker_under_it(
        &[NAMED, "  Showing detailed transcript · ctrl+o to toggle"],
        Some(false)
    )]
    #[case::a_named_rule_higher_up(&[NAMED, "", "❯ fix the login", "", "● Fixed."], Some(false))]
    #[case::a_name_after_a_short_rule(&["─── Mando ─", "❯\u{a0}", RULE], Some(false))]
    #[case::a_name_that_ends_its_rule(&["──────────────────────────────── Mando", "❯\u{a0}", RULE], Some(false))]
    #[case::a_name_stuck_to_its_rule(&["────────────────────────────────Mando─", "❯\u{a0}", RULE], Some(false))]
    #[case::a_gap_without_a_name(&["────────────────────────────────  ─", "❯\u{a0}", RULE], Some(false))]
    fn claudes_box_is_its_marker_right_under_a_rule(#[case] lines: &[&str], #[case] expected: Option<bool>) {
        assert_eq!(Known::Claude.input_box(|| screen(lines)), expected);
    }

    #[test]
    fn other_agents_are_not_known() {
        assert_eq!(Known::Codex.input_box(|| screen(&["› Ask Codex to do anything"])), None);
    }
}

mod survey {
    use rstest::rstest;

    use crate::agents::Known;

    const RULE: &str = "────────────────────────────────────────";
    const QUESTION: &str = "● How is Claude doing this session? (optional)";
    const OPTIONS: &str = "  1: Bad    2: Fine   3: Good   0: Dismiss";
    const EFFORT: &str = "                                                  ◐ medium · /effort";
    const FOOTER: &str = "  ⏵⏵ auto mode on (shift+tab to cycle) · ← for agents";

    fn screen(lines: &[&str]) -> String {
        [lines, &[RULE, "❯\u{a0}", RULE, FOOTER]].concat().join("\n")
    }

    #[rstest]
    #[case::with_the_effort_hint_under_it(&["● Done.", "", QUESTION, OPTIONS, EFFORT])]
    #[case::with_a_blank_line_under_it(&[QUESTION, OPTIONS, ""])]
    #[case::its_question_wrapped(&["● How is Claude doing this session?", "  (optional)", OPTIONS, ""])]
    #[case::the_long_context_question(
        &["● How well is Claude following the instructions you gave earlier in this", "  conversation? (optional)",
          OPTIONS, ""]
    )]
    #[case::a_plugins_survey_with_unsure(
        &["● How helpful has the github plugin been? (optional)", "  You've used its skills recently",
          "  1: Bad    2: Fine   3: Good   4: Unsure 0: Dismiss", ""]
    )]
    fn is_its_question_and_answers_right_above_the_input_box(#[case] lines: &[&str]) {
        assert!(Known::Claude.survey(&screen(lines)));
    }

    #[rstest]
    #[case::the_input_box_alone(&["● Done.", ""])]
    #[case::the_words_in_the_conversation_above(
        &["❯ what does the survey look like", "",
          "● Claude Code shows a survey, How is Claude doing this session? (optional) with 1: Bad  2: Fine  3:",
          "  Good  0: Dismiss, above its input box. It looks like this:", "",
          "  ● How is Claude doing this session? (optional)", "    1: Bad    2: Fine   3: Good   0: Dismiss", "",
          "✻ Baked for 0s · done 6:18 PM", "", ""]
    )]
    #[case::a_quote_right_above_the_input_box(
        &["● It looks like this:", "", "  ● How is Claude doing this session? (optional)",
          "    1: Bad    2: Fine   3: Good   0: Dismiss", ""]
    )]
    #[case::the_issues_words_ending_a_message(
        &["● Here is how it reads:", "  How is Claude doing this session? (optional)",
          "  1: Bad  2: Fine  3: Good  0: Dismiss", ""]
    )]
    #[case::a_copy_ending_a_message_and_its_turn(
        &["● Here is how it reads:", "  How is Claude doing this session? (optional)", OPTIONS, "",
          "✻ Crunched for 0s · done 6:22 PM", ""]
    )]
    #[case::its_lines_higher_up(&[QUESTION, OPTIONS, "", "● Done.", "", "✻ Baked for 0s · done 6:18 PM", ""])]
    #[case::answers_without_their_question(&["● Done.", "", OPTIONS, ""])]
    #[case::answers_cut_in_a_very_narrow_pane(
        &["● How is Claude doing this session?", "  (optional)", "  1: Bad    2: Fine  3: Good   0:",
          "                               Dismiss", "                    ◐ medium · /effort"]
    )]
    fn is_nothing_else(#[case] lines: &[&str]) {
        assert!(!Known::Claude.survey(&screen(lines)));
    }

    #[test]
    fn is_seen_above_a_box_with_the_sessions_name() {
        let named = [QUESTION, OPTIONS, "", "──────────────────────────────── Mando ─", "❯\u{a0}", RULE, FOOTER];
        assert!(Known::Claude.survey(&named.join("\n")));
    }

    #[test]
    fn needs_the_input_box_under_it() {
        let panel = [QUESTION, OPTIONS, "", RULE, "  Shell details", "  x to stop"].join("\n");
        assert!(!Known::Claude.survey(&panel));
    }

    #[test]
    fn is_only_claudes() {
        assert!(!Known::Codex.survey(&screen(&[QUESTION, OPTIONS, ""])));
    }
}

mod adds_directory {
    use rstest::rstest;

    use super::bypass_consent::CONSENT;

    const ADD_DIR: &str = crate::test_util::fixture!("claude/2.1.326/add-dir.txt");
    const CUT_OFF: &str = crate::test_util::fixture!("claude/2.1.326/add-dir-cut-off.txt");
    const FOLDER: &str = crate::test_util::fixture!("claude/2.1.326/folder-trust.txt");
    const QUOTED: &str = crate::test_util::fixture!("claude/2.1.326/resumed-quote.txt");

    fn yes_marked() -> String {
        ADD_DIR.replace("❯ No, exit", "  No, exit").replace("  Yes, add it", "❯ Yes, add it")
    }

    fn wrapped() -> String {
        ADD_DIR.replace("Adding a new directory:", "Adding a new\n directory:")
    }

    fn under_a_prompt() -> String {
        format!("❯ claude --add-dir /x\n{ADD_DIR}")
    }

    fn quoted_above_a_named_box() -> String {
        let named = format!("{} Mando ─", "─".repeat(92));
        QUOTED.replacen(&"─".repeat(100), &named, 1)
    }

    #[rstest]
    #[case::as_is(ADD_DIR.to_string())]
    #[case::yes_marked(yes_marked())]
    #[case::title_wrapped(wrapped())]
    #[case::cut_off(CUT_OFF.to_string())]
    #[case::under_a_shell_prompt(under_a_prompt())]
    fn is_the_question_about_an_added_folder(#[case] screen: String) {
        assert!(super::super::adds_directory(&screen));
    }

    #[rstest]
    #[case::folder_question(FOLDER.to_string())]
    #[case::bypass_consent(CONSENT.to_string())]
    #[case::quoted_above_the_box(QUOTED.to_string())]
    #[case::quoted_above_a_named_box(quoted_above_a_named_box())]
    #[case::options_alone("❯ No, exit\n  Yes, add it\n Enter to confirm · Esc to cancel".to_string())]
    fn is_nothing_else(#[case] screen: String) {
        assert!(!super::super::adds_directory(&screen));
    }
}

mod bypass_consent {
    pub(super) const CONSENT: &str = "  WARNING: Claude Code running in Bypass Permissions mode\n\n  In Bypass Permissions mode, Claude \
        Code will not ask for your approval before running potentially dangerous commands.\n\n  ❯ 1. No, exit\n    2. \
        Yes, I accept\n\n  Enter to confirm · Esc to cancel";

    #[test]
    fn is_the_screen_that_asks_to_accept_the_mode() {
        assert!(super::super::bypass_consent(CONSENT));
        assert!(super::super::bypass_consent(&CONSENT.replace("Permissions mode", "Permis\nsions\n mode")));
        assert!(!super::super::bypass_consent("⏵⏵ bypass permissions on (shift+tab to cycle)"));
    }
}

mod draft {
    use rstest::rstest;

    use crate::agents::Known;

    pub(super) const RULE: &str = "────────────────────────────────────────";
    pub(super) const NAMED: &str = "──────────────────────────────── Mando ─";
    const DIM: char = '~';

    pub(super) fn lines(rows: &[&str]) -> Vec<(String, String)> {
        let lit = |row: &str| row.chars().map(|c| if c == DIM { ' ' } else { c }).collect::<String>();
        let text = |row: &str| row.replace(DIM, "x");
        rows.iter().map(|row| (text(row), lit(row))).collect()
    }

    #[rstest]
    #[case::empty(&["● Done.", RULE, "❯\u{a0}", RULE], Some(false))]
    #[case::a_dim_suggestion(&[RULE, "❯\u{a0}~~~~~~~~~~~~~~~", RULE, "  ? for shortcuts"], Some(false))]
    #[case::typed_text(&[RULE, "❯\u{a0}add tests", RULE], Some(true))]
    #[case::a_second_line(&[RULE, "❯\u{a0}", "  and run them", RULE], Some(true))]
    #[case::text_under_the_bottom_rule(&[RULE, "❯\u{a0}", RULE, "  ⏵⏵ auto mode on"], Some(false))]
    #[case::no_box(&["  Shell details", "  x to stop"], None)]
    #[case::a_named_box_empty(&["● Done.", NAMED, "❯\u{a0}", RULE], Some(false))]
    #[case::a_named_box_with_a_dim_suggestion(&[NAMED, "❯\u{a0}~~~~~~~~~~~~~~~", RULE], Some(false))]
    #[case::a_named_box_with_typed_text(&[NAMED, "❯\u{a0}add tests", RULE], Some(true))]
    #[case::a_typed_line_that_looks_like_a_named_rule(&[RULE, "❯\u{a0}", NAMED, RULE], Some(true))]
    #[case::a_named_rule_without_the_marker_under_it(&[NAMED, "  Shell details", "  x to stop"], None)]
    fn is_text_in_the_box_that_is_not_dim(#[case] rows: &[&str], #[case] expected: Option<bool>) {
        assert_eq!(Known::Claude.draft(|| lines(rows)), expected);
    }

    #[test]
    fn is_not_read_for_other_agents() {
        assert_eq!(Known::Codex.draft(|| lines(&[RULE, "› fix it"])), None);
    }
}

mod pasted {
    use rstest::rstest;

    use super::draft::{NAMED, RULE, lines};
    use crate::agents::Known;

    const TYPED: &str = "/tmp/a/notes.txt ";
    const KEYS: usize = TYPED.len();

    #[rstest]
    #[case::an_attachment(&[RULE, "❯\u{a0}[Image #1]", RULE], (1, 0), 1, Some(1))]
    #[case::an_attachment_and_a_blank(&[RULE, "❯\u{a0}[Image #5] ", RULE], (1, 1), 1, Some(2))]
    #[case::the_second_attachment(&[RULE, "❯\u{a0}[Image #5] [Image #6]", RULE], (1, 0), 2, Some(1))]
    #[case::an_attachment_split(&[RULE, "❯\u{a0}[Image #8] [Image", "  #12]", RULE], (2, 0), 2, Some(1))]
    #[case::after_text(&[RULE, "❯\u{a0}hello[Image #7]", RULE], (1, 0), 1, Some(1))]
    #[case::a_bracket_that_is_no_attachment(&[RULE, "❯\u{a0}[Image #] [Image #3]", RULE], (1, 0), 1, Some(1))]
    #[case::an_earlier_attachment_alone(&[RULE, "❯\u{a0}[Image #1]", RULE], (1, 0), 2, None)]
    #[case::more_attachments_than_pastes(&[RULE, "❯\u{a0}[Image #1] [Image #2]", RULE], (1, 0), 1, None)]
    #[case::a_path_before_an_attachment(&[RULE, "❯\u{a0}/tmp/a/notes.txt [Image #2]", RULE], (1, 0), 2, None)]
    #[case::the_path_as_typed(&[RULE, "❯\u{a0}/tmp/a/notes.txt", RULE], (1, 1), 1, Some(KEYS))]
    #[case::the_path_after_an_attachment(&[RULE, "❯\u{a0}[Image #1] /tmp/a/notes.txt", RULE], (1, 1), 2, Some(KEYS))]
    #[case::the_path_on_two_rows(&[RULE, "❯\u{a0}/tmp/a/no", "  tes.txt", RULE], (2, 1), 1, Some(KEYS))]
    #[case::a_dim_suggestion(&[RULE, "❯\u{a0}~~~~~~~~~~", RULE], (1, 2), 1, None)]
    #[case::other_text(&[RULE, "❯\u{a0}hello", RULE], (1, 0), 1, None)]
    #[case::a_number_alone(&[RULE, "❯\u{a0}[12]", RULE], (1, 0), 1, None)]
    #[case::a_bracket_alone_for_no_paste(&[RULE, "❯\u{a0}[Image #]", RULE], (1, 0), 0, None)]
    #[case::a_number_alone_for_no_paste(&[RULE, "❯\u{a0}[12]", RULE], (1, 0), 0, None)]
    #[case::empty_rows_below(&[RULE, "❯\u{a0}[Image #1]", "   ", RULE], (1, 0), 1, Some(1))]
    #[case::one_word_below(&[RULE, "❯\u{a0}[Image #1]", "more", RULE], (1, 0), 1, None)]
    #[case::two_blanks(&[RULE, "❯\u{a0}[Image #1]", "", RULE], (2, 2), 1, None)]
    #[case::text_on_a_later_row(&[RULE, "❯\u{a0}[Image #1]", "  more", RULE], (1, 0), 1, None)]
    #[case::the_cursor_under_the_box(&[RULE, "❯\u{a0}[Image #1]", RULE, ""], (3, 0), 1, None)]
    #[case::no_box(&["  Shell details", "  x to stop"], (1, 0), 1, None)]
    #[case::an_attachment_in_a_named_box(&[NAMED, "❯\u{a0}[Image #1]", RULE], (1, 0), 1, Some(1))]
    #[case::the_path_in_a_named_box(&[NAMED, "❯\u{a0}/tmp/a/notes.txt", RULE], (1, 1), 1, Some(KEYS))]
    fn is_the_backspaces_that_erase_the_paste_at_the_end_of_the_box(
        #[case] rows: &[&str],
        #[case] at: (usize, usize),
        #[case] files: usize,
        #[case] expected: Option<usize>,
    ) {
        assert_eq!(Known::Claude.pasted(&lines(rows), at, TYPED, files), expected);
    }

    #[test]
    fn is_not_read_for_other_agents() {
        assert_eq!(Known::Codex.pasted(&lines(&[RULE, "❯\u{a0}[Image #1]", RULE]), (1, 0), TYPED, 1), None);
    }
}
