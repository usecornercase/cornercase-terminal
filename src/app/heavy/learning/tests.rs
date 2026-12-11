use std::path::Path;

use super::*;
use crate::test_util::TempDir;

#[test]
fn an_older_save_that_ends_late_never_overwrites_a_newer_one() {
    let dir = TempDir::new();
    let path = dir.path().join("heavy.json");
    let mut state = HeavyState::default();
    let older = state.snapshot();
    let ran = Ran { peak: 1 << 30, took: std::time::Duration::from_secs(5), end: End::Ok };
    assert!(state.learned.record(&Key::of(b"/shop", b"", &["make".into()]), &ran, time::now()));
    let newer = state.snapshot();

    newer.write(&path).expect("the newer one");
    older.write(&path).expect("the older one");

    assert_eq!(learned::load(&path), newer.learned);
}

#[test]
fn a_folder_inside_the_project_reads_as_its_names_joined_by_slashes() {
    let top = Path::new("shop");

    assert_eq!(inner(&top.join("web").join("api"), top), b"web/api");
    assert_eq!(inner(top, top), b"");
}

#[cfg(unix)]
mod names_that_are_not_text {
    use super::*;
    use crate::os::ffi::to_path;

    const COMMAND: &[String] = &[];

    #[test]
    fn two_projects_whose_names_differ_only_in_bytes_that_are_not_text_keep_apart() {
        let (one, two) = (to_path(b"/src/repo-\x80"), to_path(b"/src/repo-\x81"));

        assert_ne!(key_of(&one, b"", COMMAND), key_of(&two, b"", COMMAND));
    }

    #[test]
    fn two_folders_whose_names_differ_only_in_bytes_that_are_not_text_keep_apart() {
        let top = Path::new("/src/repo");

        assert_ne!(inner(&top.join(to_path(b"web-\x80")), top), inner(&top.join(to_path(b"web-\x81")), top));
    }
}
