use super::*;
use crate::pressure::{Level, Resource};
use crate::ui::{pressure_button, pressure_label, queue_button};

const TALL: Rect = Rect { x: 0, y: 0, width: W, height: 30 };

fn footer() -> Areas {
    layout_with(TALL, Widths::default(), false, Sidebar::ProjectsOnTop)
}

fn pressed(resource: Resource, level: Level, waiting: usize) -> View<'static> {
    View { pressure: Some((resource, level)), queue_waiting: waiting, ..view(&["shop"]) }
}

mod geometry {
    use super::*;

    #[test]
    fn alone_it_sits_left_of_help() {
        let a = footer();
        let more = more_button(a.more);
        let button = pressure_button(a.more, 0, Some("memory high"));

        assert_eq!((button.right(), button.width), (more.right(), 13));
    }

    #[test]
    fn with_the_queue_it_sits_left_of_it() {
        let a = footer();
        let queue = queue_button(a.more, 2);
        let button = pressure_button(a.more, 2, Some("cpu critical"));

        assert_eq!(button.right(), queue.x);
    }

    #[test]
    fn without_a_level_it_is_not_there() {
        assert!(pressure_button(footer().more, 0, None).is_empty());
    }

    #[test]
    fn a_narrow_row_hides_it_and_keeps_the_queue() {
        let a = footer();
        let narrow = Rect { width: 30, ..a.more };

        assert!(!queue_button(narrow, 2).is_empty());
        assert!(pressure_button(narrow, 2, Some("memory critical")).is_empty());
    }
}

mod drawing {
    use super::*;

    #[test]
    fn memory_high_between_more_and_help() {
        let t = render_sized(&pressed(Resource::Memory, Level::High, 0), W, TALL.height);

        insta::assert_snapshot!(row_text(&t, footer().more));
    }

    #[test]
    fn cpu_critical_beside_the_queue() {
        let t = render_sized(&pressed(Resource::Cpu, Level::Critical, 2), W, TALL.height);

        insta::assert_snapshot!(row_text(&t, footer().more));
    }

    #[rstest]
    #[case::high(Level::High, Color::Yellow)]
    #[case::critical(Level::Critical, Color::Red)]
    fn its_colour_says_how_bad(#[case] level: Level, #[case] colour: Color) {
        let a = footer();
        let t = render_sized(&pressed(Resource::Memory, level, 0), W, TALL.height);
        let button = pressure_button(a.more, 0, Some(&pressure_label(Resource::Memory, level)));

        assert_eq!(t.backend().buffer()[(button.x + 1, button.y)].fg, colour);
    }

    #[test]
    fn nothing_shows_without_pressure() {
        let t = render_sized(&view(&["shop"]), W, TALL.height);

        assert!(!row_text(&t, footer().more).contains("memory"));
    }
}
