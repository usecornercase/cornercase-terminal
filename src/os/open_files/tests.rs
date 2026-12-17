use rstest::rstest;

use super::*;

mod raised {
    use super::*;

    #[rstest]
    #[case::the_soft_limit_goes_up_to_the_hard_one(Some(1024), Some(1_048_576), None, Some(1_048_576))]
    #[case::the_cap_keeps_it_lower(Some(256), None, Some(10_240), Some(10_240))]
    #[case::the_hard_limit_under_the_cap_wins(Some(256), Some(4096), Some(10_240), Some(4096))]
    #[case::the_cap_under_the_hard_limit_wins(Some(256), Some(65_536), Some(10_240), Some(10_240))]
    #[case::a_soft_limit_already_higher_is_kept(Some(20_000), None, Some(10_240), Some(20_000))]
    #[case::an_unlimited_soft_limit_is_kept(None, None, Some(10_240), None)]
    #[case::no_hard_limit_and_no_cap_leave_it_unlimited(Some(256), None, None, None)]
    #[case::a_soft_limit_at_the_hard_one_stays(Some(256), Some(256), None, Some(256))]
    fn picks_the_new_soft_limit(
        #[case] soft: Option<u64>,
        #[case] hard: Option<u64>,
        #[case] cap: Option<u64>,
        #[case] expected: Option<u64>,
    ) {
        assert_eq!(raised(soft, hard, cap), expected);
    }
}

mod describe {
    use super::*;

    #[test]
    fn says_unlimited_for_no_limit() {
        assert_eq!(describe(None), "unlimited");
        assert_eq!(describe(Some(10_240)), "10240");
    }
}

mod exhausted {
    use super::*;

    #[test]
    fn only_the_errors_of_too_many_open_files_count() {
        assert!(!exhausted(&std::io::Error::other("something else")));
        assert!(!exhausted(&std::io::Error::from(std::io::ErrorKind::NotFound)));
    }

    #[cfg(unix)]
    #[test]
    fn a_process_out_of_descriptors_counts() {
        assert!(exhausted(&std::io::Error::from_raw_os_error(rustix::io::Errno::MFILE.raw_os_error())));
    }

    #[cfg(windows)]
    #[test]
    fn a_socket_out_of_descriptors_counts() {
        assert!(exhausted(&std::io::Error::from_raw_os_error(windows_sys::Win32::Networking::WinSock::WSAEMFILE)));
    }
}
