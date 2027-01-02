use rstest::rstest;

use super::*;

const SIXEL: Protocol = Protocol::Sixel { registers: 256, max: None };

const BUSY: Doing = Doing { thinking: true, routine: true, asking: true, last: Last::Failed };

#[rstest]
#[case::nothing(Doing::default(), State::Idle)]
#[case::a_turn_wins(BUSY, State::Thinking)]
#[case::then_a_routine(Doing { thinking: false, ..BUSY }, State::Working)]
#[case::then_a_secret_it_lacks(Doing { thinking: false, routine: false, ..BUSY }, State::Waiting)]
#[case::then_a_failure(Doing { last: Last::Failed, ..Doing::default() }, State::Error)]
#[case::then_an_unread_answer(Doing { last: Last::Unread, ..Doing::default() }, State::Success)]
fn what_a_bot_is_doing_is_its_state(#[case] doing: Doing, #[case] state: State) {
    assert_eq!(doing.state(), state);
}

#[rstest]
#[case::an_error(Kind::Error, Some(true))]
#[case::your_next_message(Kind::You, Some(false))]
#[case::an_answer(Kind::Bot, Some(false))]
#[case::a_new_conversation(Kind::Notice, Some(false))]
#[case::an_agent_it_started(Kind::Finished, None)]
fn a_failure_lasts_until_the_chat_goes_on(#[case] kind: Kind, #[case] told: Option<bool>) {
    assert_eq!(failed(kind), told);
}

#[rstest]
#[case::prs("prs", Look::Heart)]
#[case::notes("notes", Look::Honey)]
#[case::ops("ops", Look::Cat)]
#[case::weekly("weekly", Look::Star)]
#[case::any_case_and_spaces(" Weekly ", Look::Star)]
#[case::releases("releases", Look::Cherry)]
#[case::news("news", Look::Mint)]
fn a_bot_takes_the_look_its_id_gives(#[case] id: &str, #[case] look: Look) {
    assert_eq!(Look::of(id), look);
}

#[test]
fn the_cast_is_the_one_of_the_gpui_window() {
    let cast = Look::ALL.map(|look| {
        let (shape, color, eyes, finish) = CAST[look as usize];
        format!("{}: {shape:?} {color:?} {eyes:?} {finish:?}", look.name()).to_lowercase()
    });
    assert_eq!(
        cast,
        [
            "star: star lilac oval line",
            "honey: circle honey pill gloss",
            "ghost: ghost sky pill glass",
            "cat: cat tangerine dot flat",
            "clover: clover lime pill matte",
            "cherry: circle cherry oval crochet",
            "mint: squircle mint pill fuzz",
            "cobalt: circle cobalt pill plush",
            "flower: flower bubblegum dot pearl",
            "peach: circle peach big gloss",
            "heart: heart rose pill flat",
        ]
    );
}

#[rstest]
#[case::a_look(" ghost ", Ok(Some(Look::Ghost)))]
#[case::the_default("default", Ok(None))]
#[case::empty_is_the_default("", Ok(None))]
#[case::unknown("Dragon", Err(()))]
fn a_look_is_asked_by_its_name(#[case] text: &str, #[case] wanted: Result<Option<Look>, ()>) {
    assert_eq!(Look::asked(text).map_err(|_| ()), wanted);
}

#[rstest]
#[case::nothing_known(None, Tmux::None, false, false)]
#[case::all_colours(None, Tmux::None, true, true)]
#[case::kitty_over_ssh(Some(Protocol::Kitty), Tmux::None, false, true)]
#[case::kitty_through_tmux(Some(Protocol::Kitty), Tmux::Wrap, false, false)]
#[case::kitty_through_tmux_with_all_colours(Some(Protocol::Kitty), Tmux::Wrap, true, true)]
#[case::iterm_over_ssh(Some(Protocol::Iterm), Tmux::None, false, true)]
#[case::sixel(Some(SIXEL), Tmux::None, false, false)]
#[case::sixel_with_all_colours(Some(SIXEL), Tmux::None, true, true)]
fn a_window_draws_faces_when_its_terminal_has_all_colours(
    #[case] protocol: Option<Protocol>,
    #[case] tmux: Tmux,
    #[case] truecolor: bool,
    #[case] drawn: bool,
) {
    assert_eq!(drawn_in(&Support { protocol, tmux, ..Support::default() }, truecolor), drawn);
}
