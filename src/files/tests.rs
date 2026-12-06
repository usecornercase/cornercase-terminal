use super::*;
use crate::changes::diff;

fn entries(names: &[(&str, bool)]) -> Vec<Entry> {
    names.iter().map(|(name, dir)| Entry { name: (*name).to_string(), dir: *dir }).collect()
}

fn panel_with_listings() -> Panel {
    let mut panel = Panel::default();
    let now = Instant::now();
    let (generation, _) = panel.list(1, Path::new("/repo"), now).expect("a first listing");
    panel.listed(1, generation, vec![(String::new(), Some(entries(&[("src", true), ("README.md", false)])))]);
    panel.listed(1, 0, vec![("src".into(), Some(entries(&[("ui", true), ("main.rs", false)])))]);
    panel
}

fn content(lines: &[&str]) -> Content {
    let source = lines.join("\n").into();
    let lines = lines.iter().map(|l| (*l).to_string()).collect();
    Content { stamp: Stamp::default(), language: None, body: Body::text(lines, None, source) }
}

fn paths(rows: &[Row]) -> Vec<(&str, u16)> {
    rows.iter().map(|r| (r.path.as_str(), r.depth)).collect()
}

mod tree {
    use super::*;

    #[test]
    fn shows_the_root_until_a_folder_opens() {
        let mut panel = panel_with_listings();
        assert_eq!(paths(&panel.rows(1)), [("src", 0), ("README.md", 0)]);
        panel.toggle(1, "src");
        assert_eq!(paths(&panel.rows(1)), [("src", 0), ("src/ui", 1), ("src/main.rs", 1), ("README.md", 0)]);
        panel.toggle(1, "src");
        assert_eq!(paths(&panel.rows(1)).len(), 2);
    }

    #[test]
    fn an_opened_folder_is_listed_at_once() {
        let mut panel = panel_with_listings();
        let now = Instant::now();
        assert!(panel.list(1, Path::new("/repo"), now).is_none());
        panel.toggle(1, "src/ui");
        let (_, list) = panel.list(1, Path::new("/repo"), now).expect("the new folder is listed");
        assert_eq!(list.folders, ["", "src/ui"]);
    }

    #[test]
    fn lists_again_after_a_while() {
        let mut panel = Panel::default();
        let now = Instant::now();
        let (generation, _) = panel.list(1, Path::new("/repo"), now).expect("listing");
        assert!(panel.list(1, Path::new("/repo"), now).is_none(), "one listing at a time");
        panel.listed(1, generation, vec![(String::new(), Some(Vec::new()))]);
        assert!(panel.list(1, Path::new("/repo"), now + LIST_EVERY / 2).is_none());
        assert!(panel.list(1, Path::new("/repo"), now + LIST_EVERY).is_some());
    }

    #[test]
    fn a_root_that_went_away_shows_no_files() {
        let mut panel = panel_with_listings();
        panel.listed(1, 0, vec![(String::new(), None)]);
        assert_eq!((panel.rows(1).len(), panel.listed_root(1)), (0, true));
    }

    #[test]
    fn a_folder_that_went_away_closes() {
        let mut panel = panel_with_listings();
        panel.toggle(1, "src");
        panel.listed(1, 0, vec![("src".into(), None)]);
        assert_eq!(paths(&panel.rows(1)), [("src", 0), ("README.md", 0)]);
        assert!(!panel.rows(1)[0].open);
    }
}

mod viewer {
    use super::*;

    #[test]
    fn reads_the_open_file_and_drops_answers_for_another() {
        let mut panel = Panel::default();
        let now = Instant::now();
        panel.open_file(1, "a.rs");
        let (first, load) = panel.load(1, Path::new("/repo"), now).expect("a read");
        assert_eq!(load.file, Path::new("/repo/a.rs"));
        panel.open_file(1, "b.rs");
        panel.read(Reading { workspace: 1, generation: first, path: "a.rs" }, Some(content(&["old"])), true);
        assert!(panel.viewer(1).and_then(|v| v.content.as_ref()).is_none());
        let (second, _) = panel.load(1, Path::new("/repo"), now).expect("b is read");
        panel.read(Reading { workspace: 1, generation: second, path: "b.rs" }, Some(content(&["new"])), true);
        assert_eq!(
            panel.viewer(1).and_then(|v| v.content.as_ref()).map(|c| c.lines().to_vec()),
            Some(vec!["new".to_string()])
        );
    }

    #[test]
    fn a_file_forgets_where_it_came_from_when_the_panel_closes_or_another_opens() {
        let mut panel = Panel::default();
        panel.open_file(1, "/runs/coder-1.md");
        panel.viewer_mut(1).expect("a viewer").origin = Some(Origin::Flow);
        panel.close();
        assert_eq!(panel.viewer(1).map(|v| v.path.as_str()), Some("/runs/coder-1.md"));
        assert_eq!(panel.viewer(1).and_then(|v| v.origin), None);
        panel.viewer_mut(1).expect("a viewer").origin = Some(Origin::Flow);
        panel.open_file(1, "src/a.rs");
        assert_eq!(panel.viewer(1).and_then(|v| v.origin), None);
    }

    #[test]
    fn checks_the_file_again_every_second() {
        let mut panel = Panel::default();
        let now = Instant::now();
        panel.open_file(1, "a.rs");
        let (generation, _) = panel.load(1, Path::new("/repo"), now).expect("a read");
        panel.read(Reading { workspace: 1, generation, path: "a.rs" }, Some(content(&["a"])), false);
        assert!(panel.load(1, Path::new("/repo"), now + CHECK_EVERY).is_none(), "the highlighting is still on its way");
        panel.read(Reading { workspace: 1, generation, path: "a.rs" }, None, true);
        assert!(panel.load(1, Path::new("/repo"), now + CHECK_EVERY / 2).is_none());
        let (_, load) = panel.load(1, Path::new("/repo"), now + CHECK_EVERY).expect("checked again");
        assert!(load.previous.is_some());
    }

    #[test]
    fn going_back_keeps_the_last_file() {
        let mut panel = Panel::default();
        panel.open_file(1, "src/a.rs");
        panel.close_file(1);
        assert_eq!((panel.viewer(1).is_none(), panel.last(1)), (true, Some("src/a.rs")));
    }
}

mod indexing {
    use super::*;

    const ROOT: &str = "/repo";

    fn request(panel: &mut Panel, now: Instant) -> (u64, Index) {
        panel.index_request(1, Path::new(ROOT), now).expect("an index request")
    }

    fn ready(panel: &mut Panel, now: Instant) {
        panel.query_mut(1).focused = true;
        let (generation, _) = request(panel, now);
        panel.indexed(1, generation, vec!["a.rs".into()]);
    }

    #[rstest::rstest]
    #[case::empty("")]
    #[case::text("needle")]
    fn an_idle_search_never_reindexes_on_a_timer(#[case] query: &str) {
        let (mut panel, now) = (Panel::default(), Instant::now());
        panel.query_mut(1).text = query.into();
        ready(&mut panel, now);
        assert!(panel.index_request(1, Path::new(ROOT), now + Duration::from_secs(3600)).is_none());
    }

    #[test]
    fn changing_the_query_refreshes_the_index() {
        let (mut panel, now) = (Panel::default(), Instant::now());
        ready(&mut panel, now);
        panel.query_mut(1).text = "new".into();
        request(&mut panel, now);
    }

    #[test]
    fn taking_focus_again_refreshes_the_index() {
        let (mut panel, now) = (Panel::default(), Instant::now());
        ready(&mut panel, now);
        panel.unfocus();
        panel.query_mut(1).focused = true;
        request(&mut panel, now);
    }

    #[test]
    fn changed_listings_refresh_the_index_but_unchanged_ones_do_not() {
        let (mut panel, now) = (panel_with_listings(), Instant::now());
        ready(&mut panel, now);
        let listing = vec![("src".into(), Some(entries(&[("ui", true), ("main.rs", false)])))];
        panel.listed(1, 0, listing);
        assert!(panel.index_request(1, Path::new(ROOT), now).is_none());
        panel.listed(1, 0, vec![("src".into(), Some(entries(&[("new.rs", false)])))]);
        request(&mut panel, now);
    }

    #[test]
    fn a_new_query_cancels_the_walk_and_drops_its_late_answer() {
        let (mut panel, now) = (Panel::default(), Instant::now());
        panel.query_mut(1).focused = true;
        let (old, first) = request(&mut panel, now);
        panel.query_mut(1).text = "new".into();
        let (latest, _) = request(&mut panel, now);
        assert!(first.cancel.load(Ordering::Relaxed));
        panel.indexed(1, latest, vec!["new.rs".into()]);
        panel.indexed(1, old, vec!["old.rs".into()]);
        assert_eq!(panel.index.get(&1).map(|paths| paths.as_slice()), Some(["new.rs".into()].as_slice()));
    }

    #[test]
    fn a_timeout_cancels_the_old_walk_before_retrying() {
        let (mut panel, now) = (Panel::default(), Instant::now());
        panel.query_mut(1).focused = true;
        let (_, first) = request(&mut panel, now);
        assert!(panel.index_request(1, Path::new(ROOT), now + GIVE_UP_AFTER / 2).is_none());
        request(&mut panel, now + GIVE_UP_AFTER);
        assert!(first.cancel.load(Ordering::Relaxed));
    }

    #[test]
    fn switching_workspaces_cancels_the_previous_walk() {
        let (mut panel, now) = (Panel::default(), Instant::now());
        panel.query_mut(1).focused = true;
        let (_, first) = request(&mut panel, now);
        panel.query_mut(2).text = "new".into();
        let (generation, _) = panel.index_request(2, Path::new("/other"), now).expect("the other workspace");
        panel.indexed(2, generation, vec!["other.rs".into()]);
        request(&mut panel, now);
        assert!(first.cancel.load(Ordering::Relaxed));
    }

    #[rstest::rstest]
    #[case::closing(false)]
    #[case::forgetting(true)]
    fn stopping_the_panel_cancels_the_walk(#[case] forget: bool) {
        let (mut panel, now) = (Panel::default(), Instant::now());
        panel.query_mut(1).focused = true;
        let (generation, index) = request(&mut panel, now);
        if forget {
            panel.forget(&HashSet::new());
        } else {
            panel.close();
        }
        panel.indexed(1, generation, vec!["late.rs".into()]);
        assert!(index.cancel.load(Ordering::Relaxed) && !panel.index.contains_key(&1));
    }

    #[test]
    fn an_unchanged_file_list_keeps_the_cached_search_answer() {
        let (mut panel, now) = (Panel::default(), Instant::now());
        panel.query_mut(1).text = "needle".into();
        ready(&mut panel, now);
        let (generation, search, _) = panel.grep_request(1, now).expect("a search");
        panel.grepped(1, generation, search, search::Text::default());
        panel.unfocus();
        panel.query_mut(1).focused = true;
        let (generation, _) = request(&mut panel, now);
        panel.indexed(1, generation, vec!["a.rs".into()]);
        assert!(panel.grep_request(1, now).is_none());
    }
}

mod searching {
    use super::*;

    fn indexed(panel: &mut Panel, mode: Mode, query: &str) {
        if mode == Mode::Name {
            panel.set_mode(1, Mode::Name);
        }
        panel.query_mut(1).text = query.into();
        let (generation, _) = panel.index_request(1, Path::new("/repo"), Instant::now()).expect("indexing");
        panel.indexed(1, generation, vec!["src/main.rs".into(), "README.md".into()]);
    }

    #[test]
    fn indexes_once_the_search_bar_is_used() {
        let mut panel = Panel::default();
        assert!(panel.index_request(1, Path::new("/repo"), Instant::now()).is_none());
        panel.query_mut(1).focused = true;
        assert!(panel.index_request(1, Path::new("/repo"), Instant::now()).is_some());
    }

    #[test]
    fn the_focused_bar_takes_the_keys() {
        let mut panel = Panel::default();
        panel.query_mut(1).focused = true;
        assert!(panel.typing(1));
        panel.unfocus();
        assert!(!panel.typing(1));
    }

    #[test]
    fn the_switch_sets_the_mode_and_keeps_the_query() {
        let mut panel = Panel::default();
        panel.query_mut(1).text = "main".into();
        panel.set_mode(1, Mode::Name);
        assert_eq!((panel.mode(1), panel.searched(1), panel.typing(1)), (Mode::Name, Some("main"), true));
        panel.set_mode(1, Mode::Text);
        assert_eq!((panel.mode(1), panel.searched(1)), (Mode::Text, Some("main")));
    }

    #[test]
    fn the_switch_on_the_mode_in_use_only_takes_the_keys() {
        let mut panel = Panel::default();
        panel.set_mode(1, Mode::Name);
        let query = panel.query_mut(1);
        (query.text, query.selected, query.scroll, query.focused) = ("main".into(), 3, 2, false);
        panel.set_mode(1, Mode::Name);
        let query = panel.query(1).expect("a query");
        assert_eq!((query.text.as_str(), query.selected, query.scroll, query.focused), ("main", 3, 2, true));
    }

    #[test]
    fn looks_for_names_again_when_the_query_changes() {
        let mut panel = Panel::default();
        indexed(&mut panel, Mode::Name, "main");
        let now = Instant::now();
        let (generation, search) = panel.names_request(1, now).expect("a search");
        panel.named(1, generation, search, Vec::new());
        assert!(panel.names_request(1, now).is_none());
        panel.query_mut(1).text = "read".into();
        assert_eq!(panel.names_request(1, now).map(|(_, s)| s.query), Some("read".to_string()));
    }

    #[test]
    fn a_new_text_search_cancels_the_running_one() {
        let mut panel = Panel::default();
        indexed(&mut panel, Mode::Text, "fn");
        let now = Instant::now();
        let (_, _, first) = panel.grep_request(1, now).expect("a search");
        assert!(panel.grep_request(1, now).is_none(), "the same query is already running");
        panel.query_mut(1).text = "fn main".into();
        let (generation, search, _) = panel.grep_request(1, now).expect("a new search");
        assert!(first.load(Ordering::Relaxed));
        panel.grepped(1, generation, search, search::Text::default());
        assert_eq!(panel.found_text(1).map(|(q, _)| q), Some("fn main"));
    }

    #[test]
    fn opening_a_line_selects_it_and_remembers_the_text() {
        let mut panel = Panel::default();
        panel.open_at(1, "src/main.rs", (40, 40), Some(Find::new("run", 40, false)));
        let viewer = panel.viewer(1).expect("a viewer");
        assert_eq!(
            (viewer.selection, viewer.top, viewer.jump, viewer.find.as_ref().map(Find::text)),
            (Some((40, 40)), Top::default(), Some(40), Some("run"))
        );
    }

    fn finding(panel: &mut Panel, text: &str, focused: bool) {
        panel.open_file(1, "a.rs");
        let viewer = panel.viewer_mut(1).expect("a viewer");
        viewer.find = Some(Find::new(text, 1, focused));
    }

    #[test]
    fn the_find_field_takes_the_keys_until_unfocused() {
        let mut panel = Panel::default();
        finding(&mut panel, "run", true);
        assert!(panel.typing(1));
        panel.unfocus();
        assert!(!panel.typing(1));
        finding(&mut panel, "run", false);
        assert!(!panel.typing(1));
    }

    #[test]
    fn a_find_on_a_file_that_is_not_text_takes_no_keys() {
        let mut panel = Panel::default();
        finding(&mut panel, "run", true);
        let viewer = panel.viewer_mut(1).expect("a viewer");
        viewer.content = Some(Arc::new(Content { stamp: Stamp::default(), language: None, body: Body::Binary }));
        assert!(!panel.typing(1));
        assert!(panel.viewer(1).and_then(Viewer::finding).is_none());
    }

    #[test]
    fn closing_the_panel_or_opening_a_file_drops_the_find() {
        let mut panel = Panel::default();
        finding(&mut panel, "run", true);
        panel.close();
        assert!(panel.viewer(1).is_some_and(|v| v.find.is_none()));
        finding(&mut panel, "run", true);
        panel.open_file(1, "b.rs");
        assert!(panel.viewer(1).is_some_and(|v| v.find.is_none()));
    }

    #[test]
    fn a_reread_counts_again_with_the_new_lines() {
        let mut panel = Panel::default();
        let now = Instant::now();
        panel.open_file(1, "a.rs");
        let (first, _) = panel.load(1, Path::new("/repo"), now).expect("a read");
        let reading = Reading { workspace: 1, generation: first, path: "a.rs" };
        panel.read(reading, Some(content(&["run", "x"])), false);
        let viewer = panel.viewer_mut(1).expect("a viewer");
        viewer.find = Some(Find::new("run", 1, false));
        panel.read(reading, Some(content(&["run", "x"])), false);
        assert_eq!(panel.viewer(1).and_then(|v| v.find.as_ref()).map(Find::count), Some(0), "the same lines");
        panel.read(reading, Some(content(&["x", "run", "run"])), true);
        let find = panel.viewer(1).and_then(|v| v.find.as_ref()).expect("a find");
        assert_eq!((find.count(), find.current().map(|(_, o)| o.line)), (2, Some(2)));
    }
}

mod marks {
    use super::*;

    const PATCH: &str = "diff --git a/src/a.rs b/src/a.rs
--- a/src/a.rs
+++ b/src/a.rs
@@ -1,7 +1,6 @@
-gone at the top
 one
-two
+TWO
 three
+new
 four
-five
 six
";

    fn file() -> Changed {
        diff::parse(PATCH).remove(0)
    }

    #[test]
    fn marks_added_modified_and_deleted_lines() {
        let gutter = gutter(&file(), 6);
        let marks: Vec<Option<Mark>> = (1..=6).map(|n| gutter.mark(n)).collect();
        assert_eq!(
            marks,
            [Some(Mark::DeletedAbove), Some(Mark::Modified), None, Some(Mark::Added), Some(Mark::Deleted), None]
        );
    }

    #[test]
    fn keeps_the_removed_lines_where_they_were() {
        let gutter = gutter(&file(), 6);
        let removed: Vec<(u32, Vec<&str>)> =
            gutter.removed.iter().map(|(k, v)| (*k, v.iter().map(String::as_str).collect())).collect();
        assert_eq!(removed, [(1, vec!["gone at the top"]), (2, vec!["two"]), (6, vec!["five"])]);
        assert_eq!((gutter.block(2), gutter.block(4), gutter.block(5)), (Some(2), None, Some(6)));
    }

    #[test]
    fn a_new_file_is_all_added() {
        let file = diff::untracked("new.rs", 4, Some(b"a\nb\n"));
        let gutter = gutter(&file, 2);
        assert_eq!((gutter.mark(1), gutter.mark(2), gutter.mark(3)), (Some(Mark::Added), Some(Mark::Added), None));
    }

    #[test]
    fn folders_show_what_changed_inside() {
        let added = diff::untracked("src/ui/new.rs", 1, Some(b"a"));
        let changed = file();
        let marks = statuses([(added.path.as_str(), added.status), (changed.path.as_str(), changed.status)]);
        let mark = |path: &str| marks.get(path).copied();
        assert_eq!(
            [mark("src/a.rs"), mark("src/ui/new.rs"), mark("src"), mark("src/ui"), mark("README.md")],
            [Some(Status::Modified), Some(Status::Untracked), Some(Status::Modified), Some(Status::Added), None]
        );
    }

    #[test]
    fn a_folder_of_untracked_files_is_added_until_something_in_it_is_modified() {
        let marks = statuses([("a/b/new.rs", Status::Untracked), ("a/c.rs", Status::Untracked)]);
        assert_eq!((marks.get("a").copied(), marks.get("a/b").copied()), (Some(Status::Added), Some(Status::Added)));
        let marks = statuses([("a/b/new.rs", Status::Untracked), ("a/c.rs", Status::Modified)]);
        assert_eq!((marks.get("a").copied(), marks.get("a/b").copied()), (Some(Status::Modified), Some(Status::Added)));
    }

    #[test]
    fn unfolded_removals_take_rows_before_their_line() {
        let gutter = gutter(&file(), 6);
        let unfolded = HashSet::from([2, 6]);
        let lines = Lines::new(6, Some(&gutter), &unfolded);
        let rows: Vec<Line> = (0..lines.len()).filter_map(|r| lines.at(r)).collect();
        assert_eq!(
            rows,
            [
                Line::Code(1),
                Line::Removed(2, 0),
                Line::Code(2),
                Line::Code(3),
                Line::Code(4),
                Line::Code(5),
                Line::Removed(6, 0),
                Line::Code(6)
            ]
        );
        assert_eq!((lines.index_of(2), lines.index_of(6), lines.removed(6, 0)), (2, 7, Some("five")));
    }
}

mod fed_from_outside {
    use super::*;

    fn fed() -> Panel {
        let mut panel = Panel::default();
        panel.fed_listing(1, vec![(String::new(), Some(entries(&[("src", true), ("README.md", false)])))]);
        panel.fed_listing(1, vec![("src".into(), Some(entries(&[("ui", true), ("main.rs", false)])))]);
        panel
    }

    fn name(path: &str) -> search::Name {
        search::Name { path: path.into(), indices: Vec::new() }
    }

    #[test]
    fn asks_for_the_root_and_the_open_folders_in_order() {
        let mut panel = fed();
        assert_eq!(panel.wanted_folders(1), [""]);
        panel.toggle(1, "src/ui");
        panel.toggle(1, "src");
        assert_eq!(panel.wanted_folders(1), ["", "src", "src/ui"]);
    }

    #[test]
    fn a_folder_that_went_away_there_closes() {
        let mut panel = fed();
        panel.toggle(1, "src");
        assert_eq!(paths(&panel.rows(1)), [("src", 0), ("src/ui", 1), ("src/main.rs", 1), ("README.md", 0)]);

        panel.fed_listing(1, vec![(String::new(), Some(entries(&[("src", true)]))), ("src".into(), None)]);

        assert_eq!((paths(&panel.rows(1)), panel.wanted_folders(1)), (vec![("src", 0)], vec![String::new()]));
    }

    #[test]
    fn a_read_of_another_file_stays_out_of_the_viewer() {
        let mut panel = fed();
        panel.open_file(1, "src/main.rs");
        let shown = |panel: &Panel| panel.viewer(1).and_then(|v| v.content.as_ref()).map(|c| c.lines().to_vec());

        panel.fed_read(1, "README.md", content(&["readme"]));
        assert_eq!(shown(&panel), None);
        panel.fed_read(1, "src/main.rs", content(&["fn main() {}"]));
        assert_eq!(shown(&panel), Some(vec!["fn main() {}".to_string()]));
    }

    #[test]
    fn a_search_keeps_only_the_answer_to_the_current_query() {
        let mut panel = fed();
        panel.query_mut(1).text = "main".into();
        panel.query_mut(1).selected = 3;

        panel.fed_names(1, "mai", vec![name("src/mai.rs")]);
        panel.fed_text(1, "mai", search::Text::default());
        assert_eq!((panel.found_names(1), panel.found_text(1)), (None, None));

        panel.fed_names(1, "main", vec![name("src/main.rs")]);
        panel.fed_text(1, "main", search::Text { matches: 2, ..search::Text::default() });
        assert_eq!(panel.found_names(1), Some(("main", [name("src/main.rs")].as_slice())));
        assert_eq!(panel.found_text(1).map(|(q, t)| (q, t.matches)), Some(("main", 2)));
        assert_eq!((panel.answered(1), panel.query(1).map(|q| q.selected)), (Some("main"), Some(0)));
    }
}
