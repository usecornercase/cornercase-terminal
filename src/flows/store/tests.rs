use rstest::rstest;

use super::*;
use crate::agents::Known;
use crate::flows::builtin;
use crate::test_util::TempDir;

fn named(name: &str) -> Flow {
    Flow { name: name.to_string(), ..builtin::flows(&Known::ALL, Some(Known::Claude)).remove(0) }
}

mod slugs {
    use super::*;

    #[test]
    fn file_names_are_slugs() {
        assert_eq!(file_name("Bug, test first"), "bug-test-first");
        assert_eq!(file_name("  ¡Revisión!  "), "revisión");
        assert_eq!(file_name("***"), "flow");
    }

    #[rstest]
    #[case::latin("a")]
    #[case::cjk("流")]
    #[case::four_bytes("𠀀")]
    fn a_long_slug_is_cut_after_the_last_whole_character_that_fits(#[case] letter: &str) {
        assert_eq!(file_name(&letter.repeat(300)), letter.repeat(MAX_SLUG / letter.len()));
    }

    #[test]
    fn a_cut_that_ends_on_a_dash_drops_it() {
        let name = format!("{} {}", "a".repeat(MAX_SLUG - 1), "b".repeat(50));
        assert_eq!(file_name(&name), "a".repeat(MAX_SLUG - 1));
    }

    #[test]
    fn the_longest_file_a_save_makes_is_the_longest_name_persist_writes() {
        let longest = format!("{}-{MAX_COPIES}.{EXTENSION}", "a".repeat(MAX_SLUG));
        assert_eq!(longest.len(), persist::MAX_NAME);
    }
}

mod saving {
    use super::*;

    #[rstest]
    #[case::latin("a".repeat(300))]
    #[case::cjk("流程".repeat(40))]
    fn a_long_name_saves_under_a_cut_file_name_and_reads_back_whole(#[case] name: String) {
        let dir = TempDir::new();
        let path = save(dir.path(), &named(&name), None).expect("save");
        let file = path.file_name().and_then(std::ffi::OsStr::to_str).expect("a utf-8 name");
        assert!(file.len() <= persist::MAX_NAME);
        assert_eq!(read(&path).expect("read").name, name);
    }

    #[test]
    fn two_long_names_that_share_the_cut_slug_save_as_two_files() {
        let dir = TempDir::new();
        let long = "a".repeat(300);
        let file = |stem: &str| dir.path().join(format!("{stem}.{EXTENSION}"));
        let one = save(dir.path(), &named(&format!("{long} one")), None).expect("save one");
        let two = save(dir.path(), &named(&format!("{long} two")), None).expect("save two");
        let slug = "a".repeat(MAX_SLUG);
        assert_eq!(one, file(&slug));
        assert_eq!(two, file(&format!("{slug}-2")));
        let listing = list(Vec::new(), Chosen::default(), dir.path(), None);
        let names: Vec<_> = listing.flows.iter().map(|saved| saved.flow.name.clone()).collect();
        assert_eq!(names, [format!("{long} one"), format!("{long} two")]);
    }

    #[test]
    fn a_file_saved_under_a_longer_slug_before_moves_to_the_cut_one() {
        let dir = TempDir::new();
        let flow = named(&"a".repeat(240));
        let old = dir.path().join(format!("{}.{EXTENSION}", "a".repeat(240)));
        std::fs::write(&old, to_text(&flow).expect("text")).expect("write the old file");
        let path = save(dir.path(), &flow, Some(&old)).expect("save");
        assert_eq!(path, dir.path().join(format!("{}.{EXTENSION}", "a".repeat(MAX_SLUG))));
        assert!(!old.exists());
    }
}

mod listing {
    use super::*;

    #[test]
    fn an_entry_that_cannot_be_read_names_the_folder_and_keeps_the_flows_it_read() {
        let dir = TempDir::new();
        let duo = save(dir.path(), &named("Duo"), None).expect("save Duo");
        let entries = vec![Ok(duo.clone()), Err(std::io::Error::other("an entry went missing"))];
        let mut listing = Listing::default();

        let paths = flow_files(dir.path(), entries.into_iter(), &mut listing);

        assert_eq!(paths, [duo]);
        assert_eq!(listing.unlisted, [(dir.path().to_path_buf(), "an entry went missing".to_string())]);
    }

    #[test]
    fn a_flow_file_that_cannot_be_looked_at_is_broken_and_the_others_are_kept() {
        let dir = TempDir::new();
        let duo = save(dir.path(), &named("Duo"), None).expect("save Duo");
        let gone = dir.path().join("gone.toml");
        let mut listing = Listing::default();

        let paths = flow_files(dir.path(), vec![Ok(gone.clone()), Ok(duo.clone())].into_iter(), &mut listing);

        assert_eq!(paths, [duo]);
        assert_eq!(listing.broken.iter().map(|(path, _)| path).collect::<Vec<_>>(), [&gone]);
        assert!(listing.unlisted.is_empty(), "{listing:?}");
    }

    #[test]
    fn broken_files_are_in_path_order_whatever_made_them_broken() {
        let dir = TempDir::new();
        std::fs::write(dir.path().join("a.toml"), "not a flow").expect("write a.toml");
        let mut listing = Listing::default();
        let (a, z) = (dir.path().join("a.toml"), dir.path().join("z.toml"));

        read_entries(dir.path(), [Ok(z.clone()), Ok(a.clone())].into_iter(), Origin::User, &mut listing);

        assert_eq!(listing.broken.iter().map(|(path, _)| path).collect::<Vec<_>>(), [&a, &z]);
    }

    #[test]
    fn a_flow_file_read_out_of_file_handles_leaves_its_folder_unlisted() {
        let dir = TempDir::new();
        let path = dir.path().join("mine.toml");
        let mut listing = Listing::default();

        read_flow(dir.path(), (path.clone(), Err(open_files::too_many())), Origin::User, &mut listing);

        assert_eq!(listing.broken.iter().map(|(path, _)| path).collect::<Vec<_>>(), [&path]);
        assert_eq!(listing.unlisted.iter().map(|(dir, _)| dir.as_path()).collect::<Vec<_>>(), [dir.path()]);
    }

    #[test]
    fn a_flow_file_that_is_not_a_flow_leaves_its_folder_listed() {
        let dir = TempDir::new();
        let mut listing = Listing::default();

        read_flow(dir.path(), (dir.path().join("a.toml"), Ok("not a flow".into())), Origin::User, &mut listing);

        assert_eq!(listing.broken.len(), 1);
        assert!(listing.unlisted.is_empty(), "{listing:?}");
    }

    fn unlisted(yours: bool) -> Listing {
        Listing {
            flows: vec![Saved { flow: named("Duo"), origin: Origin::BuiltIn }],
            unlisted: vec![(PathBuf::from("flows"), "Too many open files".into())],
            yours: yours.then(|| PathBuf::from("flows")),
            ..Listing::default()
        }
    }

    #[test]
    fn a_flow_not_found_in_a_listing_that_could_not_read_a_folder_is_unread_not_missing() {
        let mut listing = unlisted(false);

        let unread = listing.unread(" Mine ").expect("unread");

        assert_eq!(unread, "cannot look for the flow `Mine`: flows cannot be read (Too many open files)");
        listing.unlisted.clear();
        assert_eq!(listing.unread("Mine"), None);
    }

    #[test]
    fn a_built_in_flow_is_trusted_only_while_your_folder_reads() {
        assert_eq!(unlisted(false).unread("duo"), None);
        assert!(unlisted(true).unread("duo").is_some(), "your folder may hold your own Duo");
    }

    #[test]
    fn your_own_flow_is_found_whatever_could_not_be_read() {
        let mut listing = unlisted(true);
        listing.flows.push(Saved { flow: named("Duo"), origin: Origin::User(PathBuf::from("flows/duo.toml")) });

        assert_eq!(listing.unread("Duo"), None);
    }

    #[test]
    fn a_folder_not_made_yet_is_no_error() {
        let dir = TempDir::new();
        let mut listing = Listing::default();

        read_dir(&dir.path().join("flows"), Origin::User, &mut listing);

        assert_eq!(listing, Listing::default());
    }
}

#[cfg(unix)]
mod modes {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).expect("metadata").permissions().mode() & 0o777
    }

    #[test]
    fn yours_are_readable_only_by_their_owner_and_a_project_s_are_not() {
        let dir = TempDir::new();
        let mut secret = named("Deploy");
        secret.roles[0].args = vec!["--api-key=abc".into()];

        let yours = save_in(&dir.path().join("flows"), &secret, None, Folder::Yours).expect("save it");
        let project = save_in(&project_dir(dir.path()), &named("Plain"), None, Folder::Project).expect("save it");
        let ordinary = project_dir(dir.path()).join("ordinary.txt");
        std::fs::write(&ordinary, "plain").expect("an ordinary file");

        assert_eq!(mode(&yours), 0o600);
        assert_eq!(mode(&project), mode(&ordinary));
    }

    #[test]
    fn a_folder_of_yours_named_like_a_project_s_is_still_yours() {
        let dir = TempDir::new();
        let yours = dir.path().join(".cornercase").join("flows");

        let saved = save_in(&yours, &named("Deploy"), None, Folder::Yours).expect("save it");
        let unsaid = save(&yours, &named("Quick"), None).expect("save it");

        assert_eq!((mode(&saved), mode(&unsaid)), (0o600, 0o600));
    }

    #[test]
    fn a_flow_file_in_a_folder_that_can_be_listed_but_not_searched_is_broken() {
        let dir = TempDir::new();
        let flows = dir.path().join("flows");
        let duo = save(&flows, &named("Duo"), None).expect("save Duo");
        let mut listing = Listing::default();

        std::fs::set_permissions(&flows, std::fs::Permissions::from_mode(0o600)).expect("lock the folder");
        read_dir(&flows, Origin::User, &mut listing);
        std::fs::set_permissions(&flows, std::fs::Permissions::from_mode(0o700)).expect("unlock the folder");

        assert_eq!(listing.broken.iter().map(|(path, _)| path).collect::<Vec<_>>(), [&duo]);
        assert!(listing.broken[0].1.contains("ermission denied"), "{:?}", listing.broken);
        assert!(listing.flows.is_empty() && listing.unlisted.is_empty(), "{listing:?}");
    }
}
