use super::*;
use crate::pressure::{Level, Resource};
use crate::ui::{pressure_button, queue_button};

const TALL: Rect = Rect { x: 0, y: 0, width: W, height: 30 };

fn roomy() -> Widths {
    Widths { projects: 50, ..Widths::default() }
}

fn footer(widths: Widths) -> Areas {
    layout_with(TALL, widths, false, Sidebar::ProjectsOnTop)
}

fn pressed(pressure: (Resource, Level), waiting: usize, widths: Widths) -> View<'static> {
    View { pressure: Some(pressure), queue_waiting: waiting, widths, ..view(&["shop"]) }
}

mod geometry {
    use super::*;

    #[test]
    fn alone_it_sits_left_of_help() {
        let a = footer(Widths::default());
        let more = more_button(a.more);
        let (button, label) = pressure_button(a.more, Some((Resource::Memory, Level::High)));

        assert_eq!((button.right(), button.width, label.as_str()), (more.right(), 13, "memory high"));
    }

    #[rstest]
    #[case::default_sidebar(Widths::default(), "mem critical")]
    #[case::roomy_sidebar(roomy(), "memory critical")]
    fn critical_memory_shortens_its_label_to_fit(#[case] widths: Widths, #[case] expected: &str) {
        let (button, label) = pressure_button(footer(widths).more, Some((Resource::Memory, Level::Critical)));

        assert!(!button.is_empty());
        assert_eq!(label, expected);
    }

    #[test]
    fn with_room_the_queue_sits_left_of_it() {
        let a = footer(roomy());
        let pressure = Some((Resource::Cpu, Level::Critical));
        let queue = queue_button(a.more, 2, pressure);
        let (button, _) = pressure_button(a.more, pressure);

        assert!(!queue.is_empty());
        assert_eq!(queue.right(), button.x);
    }

    #[test]
    fn without_room_for_both_the_queue_gives_way() {
        let a = footer(Widths::default());
        let pressure = Some((Resource::Memory, Level::Critical));

        assert!(!pressure_button(a.more, pressure).0.is_empty());
        assert!(queue_button(a.more, 2, pressure).is_empty());
        assert!(!queue_button(a.more, 2, None).is_empty());
    }

    #[test]
    fn without_a_level_it_is_not_there() {
        assert!(pressure_button(footer(Widths::default()).more, None).0.is_empty());
    }

    #[test]
    fn a_narrow_row_hides_it() {
        let narrow = Rect { width: 20, ..footer(Widths::default()).more };

        assert!(pressure_button(narrow, Some((Resource::Memory, Level::Critical))).0.is_empty());
    }
}

mod drawing {
    use super::*;

    #[test]
    fn memory_high_between_more_and_help() {
        let t = render_sized(&pressed((Resource::Memory, Level::High), 0, Widths::default()), W, TALL.height);

        insta::assert_snapshot!(row_text(&t, footer(Widths::default()).more));
    }

    #[test]
    fn memory_critical_at_the_default_width() {
        let t = render_sized(&pressed((Resource::Memory, Level::Critical), 2, Widths::default()), W, TALL.height);

        insta::assert_snapshot!(row_text(&t, footer(Widths::default()).more));
    }

    #[test]
    fn cpu_critical_beside_the_queue() {
        let t = render_sized(&pressed((Resource::Cpu, Level::Critical), 2, roomy()), W, TALL.height);

        insta::assert_snapshot!(row_text(&t, footer(roomy()).more));
    }

    #[rstest]
    #[case::high(Level::High, Color::Yellow)]
    #[case::critical(Level::Critical, Color::Red)]
    fn its_colour_says_how_bad(#[case] level: Level, #[case] colour: Color) {
        let a = footer(Widths::default());
        let t = render_sized(&pressed((Resource::Memory, level), 0, Widths::default()), W, TALL.height);
        let (button, _) = pressure_button(a.more, Some((Resource::Memory, level)));

        assert!(!button.is_empty());
        assert_eq!(t.backend().buffer()[(button.x + 1, button.y)].fg, colour);
    }

    #[test]
    fn nothing_shows_without_pressure() {
        let t = render_sized(&view(&["shop"]), W, TALL.height);

        assert!(!row_text(&t, footer(Widths::default()).more).contains("mem"));
    }
}
