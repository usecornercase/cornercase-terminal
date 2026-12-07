use std::fs;
use std::io;
use std::path::Path;

use super::*;
use crate::accounts::{add, names};
use crate::test_util::TempDir;

fn account(root: &Path, name: &str) {
    let dir = add(root, Known::Claude, name, None).expect("add the account");
    fs::write(dir.join("settings.json"), "{}").expect("write a setting");
    fs::create_dir_all(dir.join("projects/a")).expect("make a folder");
    fs::write(dir.join("projects/a/b.jsonl"), "{}").expect("write a history");
}

fn left_in(root: &Path) -> Vec<String> {
    let mut left: Vec<String> = fs::read_dir(root.join("claude"))
        .expect("read the accounts folder")
        .map(|entry| entry.expect("an entry").file_name().into_string().expect("a name"))
        .collect();
    left.sort();
    left
}

mod removing {
    use super::*;

    #[test]
    fn deletes_the_folder_and_leaves_nothing_beside_the_other_accounts() {
        let temp = TempDir::new();
        account(temp.path(), "work");
        account(temp.path(), "home");
        remove(temp.path(), Known::Claude, "work").expect("remove");
        assert_eq!(left_in(temp.path()), ["home"]);
    }

    #[test]
    fn sets_the_folder_aside_before_deleting_it() {
        let temp = TempDir::new();
        account(temp.path(), "work");
        let root = temp.path().to_path_buf();
        remove_with(&root, Known::Claude, "work", |aside| {
            let name = aside.file_name().and_then(|name| name.to_str()).expect("a name");
            let millis = name.strip_prefix("work~removing-").expect("the set aside name");
            assert!(!millis.is_empty() && millis.chars().all(|c| c.is_ascii_digit()), "{name}");
            assert!(!valid(name));
            assert!(!path(&root, Known::Claude, "work").exists());
            assert_eq!(names(&root, Known::Claude), Vec::<String>::new());
            fs::remove_dir_all(aside)
        })
        .expect("remove");
        assert_eq!(left_in(&root), Vec::<String>::new());
    }

    #[test]
    fn a_failure_halfway_puts_the_folder_back() {
        let temp = TempDir::new();
        account(temp.path(), "work");
        let error = remove_with(temp.path(), Known::Claude, "work", |aside| {
            fs::remove_file(aside.join("settings.json"))?;
            Err(io::Error::other("stopped halfway"))
        })
        .expect_err("the deletion fails");
        let said = error.to_string();
        assert!(said.contains("stopped halfway") && said.contains("put back"), "{said}");
        assert!(temp.path().join("claude/work/projects/a/b.jsonl").is_file());
        assert_eq!(left_in(temp.path()), ["work"]);
        assert_eq!(names(temp.path(), Known::Claude), ["work"]);
    }

    #[test]
    fn says_so_when_it_cannot_put_the_folder_back() {
        let temp = TempDir::new();
        account(temp.path(), "work");
        let root = temp.path().to_path_buf();
        let error = remove_with(&root, Known::Claude, "work", |aside| {
            fs::remove_dir_all(aside)?;
            fs::create_dir(path(&root, Known::Claude, "work"))?;
            Err(io::Error::other("stopped halfway"))
        })
        .expect_err("the deletion fails");
        let said = error.to_string();
        assert!(said.contains("stopped halfway") && said.contains("nor put it back"), "{said}");
    }

    #[test]
    fn touches_nothing_when_there_is_no_such_folder() {
        let temp = TempDir::new();
        account(temp.path(), "home");
        let error = remove(temp.path(), Known::Claude, "work").expect_err("no such account");
        assert_eq!(error.to_string(), "there is no claude account `work`");
        assert_eq!(left_in(temp.path()), ["home"]);
    }
}
