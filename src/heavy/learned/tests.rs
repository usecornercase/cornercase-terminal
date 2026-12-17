use rstest::rstest;

use super::*;
use crate::test_util::TempDir;

const GB: u64 = 1 << 30;
const MIB: u64 = 1 << 20;
const T0: i64 = 1_760_000_000;
const DEFAULT: u64 = 3 * GB;

fn words(command: &[&str]) -> Vec<String> {
    command.iter().map(ToString::to_string).collect()
}

fn key(command: &[&str]) -> Key {
    Key::of(b"/home/me/shop", b"", &words(command))
}

fn ran(peak: u64, seconds: u64, end: End) -> Ran {
    Ran { peak, took: Duration::from_secs(seconds), end }
}

fn past(peak: u64, seconds: u64) -> Past {
    Past { at: T0, peak, took: seconds * 1000 }
}

fn learned_from(key: &Key, peaks: &[u64]) -> Learned {
    let mut learned = Learned::default();
    for (at, peak) in (T0..).zip(peaks) {
        learned.record(key, &ran(*peak, 10, End::Ok), at);
    }
    learned
}

fn margin(value: u64) -> u64 {
    value + value / 5
}

mod estimate {
    use super::*;

    #[rstest]
    #[case::none(&[])]
    #[case::one(&[GB])]
    #[case::two(&[GB, GB])]
    fn under_three_runs_it_knows_nothing(#[case] peaks: &[u64]) {
        let runs: Vec<Past> = peaks.iter().map(|peak| past(*peak, 10)).collect();
        assert_eq!(estimate(&runs), None);
    }

    #[test]
    fn three_runs_give_the_highest_peak_and_time_with_a_margin() {
        let runs = [past(GB, 30), past(2 * GB, 40), past(GB, 50)];
        assert_eq!(estimate(&runs), Some((margin(2 * GB), Duration::from_secs(60))));
    }

    #[test]
    fn a_small_command_counts_at_least_the_floor() {
        let runs = [past(10 * MIB, 1); 3];
        assert_eq!(estimate(&runs).map(|(needs, _)| needs), Some(FLOOR));
    }

    #[test]
    fn an_odd_high_run_leaves_after_eight_more() {
        let key = key(&["./test"]);
        let mut learned = learned_from(&key, &[8 * GB, GB, GB, GB, GB, GB, GB, GB]);
        assert_eq!(learned.figures(&key, None, DEFAULT).needs, margin(8 * GB));
        learned.record(&key, &ran(GB, 10, End::Ok), T0 + 9);
        assert_eq!(learned.figures(&key, None, DEFAULT).needs, margin(GB));
    }

    #[test]
    fn a_first_build_far_above_the_rest_keeps_the_estimate_near_it_while_it_is_looked_at() {
        let key = key(&["./build"]);
        let learned = learned_from(&key, &[6 * GB, 2 * GB, 2 * GB]);
        assert_eq!(learned.figures(&key, None, DEFAULT).needs, margin(6 * GB));
    }
}

mod record {
    use super::*;

    #[rstest]
    #[case::failed(End::Failed)]
    #[case::cut(End::Cut)]
    fn a_run_that_did_not_end_well_adds_no_run_and_never_lowers(#[case] end: End) {
        let key = key(&["./test"]);
        let mut learned = learned_from(&key, &[2 * GB, 2 * GB]);
        for at in 0..3 {
            learned.record(&key, &ran(GB, 1, end), T0 + 10 + at);
        }
        assert_eq!(learned.figures(&key, None, DEFAULT).source, Source::Default);
        learned.record(&key, &ran(2 * GB, 10, End::Ok), T0 + 20);
        learned.record(&key, &ran(GB, 1, end), T0 + 21);
        assert_eq!(learned.figures(&key, None, DEFAULT).needs, margin(2 * GB));
    }

    #[rstest]
    #[case::failed(End::Failed)]
    #[case::cut(End::Cut)]
    fn a_run_that_did_not_end_well_raises_what_it_proved(#[case] end: End) {
        let key = key(&["./test"]);
        let mut learned = learned_from(&key, &[GB, GB, GB]);
        assert!(learned.record(&key, &ran(4 * GB, 100, end), T0 + 10));
        let figures = learned.figures(&key, None, DEFAULT);
        assert_eq!((figures.needs, figures.takes), (margin(4 * GB), Some(Duration::from_secs(120))));
    }

    #[test]
    fn a_failed_run_of_an_unknown_command_is_dropped() {
        let key = key(&["./test"]);
        let mut learned = Learned::default();
        assert!(!learned.record(&key, &ran(GB, 10, End::Failed), T0));
        assert_eq!(learned, Learned::default());
    }

    #[rstest]
    #[case::never_read(&["./test"], 0)]
    #[case::no_words(&[], GB)]
    fn a_run_with_nothing_to_learn_records_nothing(#[case] command: &[&str], #[case] peak: u64) {
        let mut learned = Learned::default();
        assert!(!learned.record(&key(command), &ran(peak, 10, End::Ok), T0));
        assert_eq!(learned, Learned::default());
    }

    #[test]
    fn the_ninth_run_drops_the_first() {
        let key = key(&["./test"]);
        let mut peaks = vec![GB; RUNS_KEPT];
        peaks[0] = 5 * GB;
        let mut learned = learned_from(&key, &peaks);
        learned.record(&key, &ran(GB, 10, End::Ok), T0 + 100);
        assert_eq!(learned.commands[0].runs.len(), RUNS_KEPT);
        assert!(learned.commands[0].runs.iter().all(|run| run.peak == GB));
    }

    #[test]
    fn the_command_run_last_moves_to_the_end() {
        let (first, second) = (key(&["./a"]), key(&["./b"]));
        let mut learned = learned_from(&first, &[GB]);
        learned.record(&second, &ran(GB, 1, End::Ok), T0 + 1);
        learned.record(&first, &ran(GB, 1, End::Ok), T0 + 2);
        let order: Vec<&Key> = learned.commands.iter().map(|known| &known.key).collect();
        assert_eq!(order, vec![&second, &first]);
    }
}

mod figures {
    use super::*;

    #[test]
    fn an_unknown_command_needs_the_default() {
        let figures = Learned::default().figures(&key(&["./test"]), None, DEFAULT);
        assert_eq!(figures, Figures { needs: DEFAULT, source: Source::Default, takes: None, own: false });
    }

    #[test]
    fn a_known_command_counts_what_it_measured() {
        let key = key(&["./test"]);
        let figures = learned_from(&key, &[GB; 3]).figures(&key, None, DEFAULT);
        let expected =
            Figures { needs: margin(GB), source: Source::Measured, takes: Some(Duration::from_secs(12)), own: true };
        assert_eq!(figures, expected);
    }

    #[test]
    fn the_given_memory_wins_and_still_says_how_long() {
        let key = key(&["./test"]);
        let figures = learned_from(&key, &[GB; 3]).figures(&key, Some(8 * GB), DEFAULT);
        let expected =
            Figures { needs: 8 * GB, source: Source::Given, takes: Some(Duration::from_secs(12)), own: true };
        assert_eq!(figures, expected);
    }

    #[test]
    fn a_command_with_one_more_word_starts_from_the_known_one() {
        let learned = learned_from(&key(&["./test"]), &[GB; 3]);
        let figures = learned.figures(&key(&["./test", "login"]), None, DEFAULT);
        let expected =
            Figures { needs: margin(GB), source: Source::Similar, takes: Some(Duration::from_secs(12)), own: false };
        assert_eq!(figures, expected);
        assert_eq!(learned.origin(&key(&["./test", "login"])), Some(key(&["./test"])));
    }

    #[test]
    fn the_longest_shared_beginning_lends() {
        let mut learned = learned_from(&key(&["./run", "tests"]), &[GB; 3]);
        learned.commands.extend(learned_from(&key(&["./run", "tests", "unit"]), &[2 * GB; 3]).commands);
        learned.commands.extend(learned_from(&key(&["./run"]), &[4 * GB; 3]).commands);
        let figures = learned.figures(&key(&["./run", "tests", "unit", "fast"]), None, DEFAULT);
        assert_eq!(figures.needs, margin(2 * GB));
    }

    #[test]
    fn on_a_tie_the_higher_memory_lends() {
        let mut learned = learned_from(&key(&["./run", "a"]), &[GB; 3]);
        learned.commands.extend(learned_from(&key(&["./run", "b"]), &[2 * GB; 3]).commands);
        learned.commands.extend(learned_from(&key(&["./run", "c"]), &[GB; 3]).commands);
        assert_eq!(learned.figures(&key(&["./run", "d"]), None, DEFAULT).needs, margin(2 * GB));
    }

    #[rstest]
    #[case::no_shared_word(Key::of(b"/home/me/shop", b"", &words(&["./lint"])))]
    #[case::another_project(Key::of(b"/home/me/blog", b"", &words(&["./test", "login"])))]
    #[case::another_folder_inside(Key::of(b"/home/me/shop", b"api", &words(&["./test", "login"])))]
    fn nothing_shared_lends_nothing(#[case] asked: Key) {
        let learned = learned_from(&key(&["./test"]), &[GB; 3]);
        assert_eq!(learned.figures(&asked, None, DEFAULT).source, Source::Default);
        assert_eq!(learned.origin(&asked), None);
    }

    #[test]
    fn a_command_with_too_few_runs_lends_nothing() {
        let learned = learned_from(&key(&["./test"]), &[GB; 2]);
        assert_eq!(learned.figures(&key(&["./test", "login"]), None, DEFAULT).source, Source::Default);
    }

    #[test]
    fn the_figures_never_depend_on_which_tool_runs() {
        let one = key(&["cargo", "test"]);
        let two = key(&["npm", "test"]);
        let figures = |key: &Key| learned_from(key, &[GB, 2 * GB, GB]).figures(key, None, DEFAULT);
        assert_eq!(figures(&one), figures(&two));
    }

    #[rstest]
    #[case::measured(Source::Measured, "measured", true)]
    #[case::similar(Source::Similar, "similar command", true)]
    #[case::given(Source::Given, "given", false)]
    #[case::default(Source::Default, "default", false)]
    fn a_source_says_its_name(#[case] source: Source, #[case] shown: &str, #[case] learned: bool) {
        assert_eq!((label(source.name()), source.learned()), (shown, learned));
    }
}

mod key {
    use super::*;

    #[test]
    fn the_same_command_in_two_worktrees_of_a_project_has_one_key() {
        let one = Key::of(b"/home/me/shop/.git", b"web", &words(&["./test"]));
        let two = Key::of(b"/home/me/shop/.git", b"web", &words(&["./test"]));
        assert_eq!(one, two);
    }

    #[test]
    fn a_word_depends_on_its_place_its_project_and_the_words_before_it() {
        let base = key(&["./test", "login"]);
        let elsewhere = [
            key(&["login", "./test"]),
            Key::of(b"/home/me/blog", b"", &words(&["./test", "login"])),
            Key::of(b"/home/me/shop", b"api", &words(&["./test", "login"])),
            key(&["./lint", "login"]),
        ];
        for other in elsewhere {
            assert_ne!(other.words[1], base.words[1], "{other:?}");
        }
    }

    #[test]
    fn every_digest_is_sixteen_hex_characters() {
        let key = key(&["./test", "login"]);
        for digest in std::iter::once(&key.project).chain(&key.words) {
            assert!(digest.len() == 16 && digest.chars().all(|c| c.is_ascii_hexdigit()), "{digest}");
        }
    }

    #[test]
    fn shared_counts_the_equal_words_at_the_start() {
        assert_eq!(key(&["a", "b", "c"]).shared(&key(&["a", "b", "d"])), 2);
        assert_eq!(key(&["a"]).shared(&key(&["b"])), 0);
        assert_eq!(key(&["a"]).shared(&Key::of(b"/other", b"", &words(&["a"]))), 0);
    }
}

mod on_disk {
    use super::*;

    const SECRET: [&str; 3] = ["./run", "--token=s3cr3t-value", "tests/login"];

    fn strings(value: &serde_json::Value, out: &mut Vec<String>) {
        match value {
            serde_json::Value::String(text) => out.push(text.clone()),
            serde_json::Value::Array(items) => items.iter().for_each(|item| strings(item, out)),
            serde_json::Value::Object(fields) => fields.values().for_each(|item| strings(item, out)),
            _ => {}
        }
    }

    #[test]
    fn no_word_of_a_command_can_be_read_from_the_file() {
        let key = key(&SECRET);
        let learned = learned_from(&key, &[GB; 3]);
        let bytes = serde_json::to_string(&learned).expect("serialises");
        for word in SECRET.iter().chain(&["s3cr3t", "/home/me/shop", "shop", "login"]) {
            assert!(!bytes.contains(word), "{word} in {bytes}");
        }
        let mut found = Vec::new();
        strings(&serde_json::from_str(&bytes).expect("json"), &mut found);
        assert_eq!(found.len(), 1 + SECRET.len());
        for text in found {
            assert!(text.len() == 16 && text.chars().all(|c| c.is_ascii_hexdigit()), "{text}");
        }
    }

    #[test]
    fn what_was_saved_reads_back() {
        let dir = TempDir::new();
        let path = dir.path().join("heavy.json");
        let learned = learned_from(&key(&SECRET), &[GB; 3]);
        crate::persist::write(&path, &learned, true).expect("written");
        assert_eq!(load(&path), learned);
    }

    #[rstest]
    #[case::another_version(r#"{"version": 2, "commands": [{"project": "ab", "words": ["cd"], "runs": []}]}"#)]
    #[case::broken("{not json")]
    fn a_file_it_cannot_read_loads_empty(#[case] text: &str) {
        let dir = TempDir::new();
        let path = dir.path().join("heavy.json");
        std::fs::write(&path, text).expect("written");
        assert_eq!(load(&path), Learned::default());
    }

    #[test]
    fn a_missing_file_loads_empty() {
        let dir = TempDir::new();
        assert_eq!(load(&dir.path().join("heavy.json")), Learned::default());
    }

    #[test]
    fn a_command_not_run_for_long_is_dropped() {
        let (old, new) = (key(&["./old"]), key(&["./new"]));
        let mut learned = learned_from(&old, &[GB]);
        learned.record(&new, &ran(GB, 1, End::Ok), T0 + 10);
        let forget_after = i64::try_from(FORGET_AFTER.as_secs()).expect("fits");
        learned.prune(T0 + forget_after + 5);
        let kept: Vec<&Key> = learned.commands.iter().map(|known| &known.key).collect();
        assert_eq!(kept, vec![&new]);
    }

    #[test]
    fn the_commands_run_least_recently_go_first_past_the_limit() {
        let mut learned = Learned::default();
        for at in 0..=COMMANDS_KEPT {
            let name = format!("./{at}");
            learned.record(&key(&[name.as_str()]), &ran(GB, 1, End::Ok), T0 + i64::try_from(at).expect("fits"));
        }
        learned.prune(T0 + 1000);
        assert_eq!(learned.commands.len(), COMMANDS_KEPT);
        assert_eq!(learned.commands[0].key, key(&["./1"]));
    }
}

mod forgetting {
    use super::*;

    #[test]
    fn one_command_or_all_can_be_forgotten() {
        let (one, two) = (key(&["./a"]), key(&["./b"]));
        let mut learned = learned_from(&one, &[GB]);
        learned.record(&two, &ran(GB, 1, End::Ok), T0 + 1);
        assert_eq!(learned.forget(Some(&key(&["./c"]))), 0);
        assert_eq!(learned.forget(Some(&one)), 1);
        assert_eq!(learned.commands.len(), 1);
        learned.record(&one, &ran(GB, 1, End::Ok), T0 + 2);
        assert_eq!(learned.forget(None), 2);
        assert_eq!(learned, Learned::default());
    }
}
