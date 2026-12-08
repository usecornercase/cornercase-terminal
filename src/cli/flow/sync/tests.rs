use super::*;
use crate::control::FlowSyncFailure;
use crate::control::persona::PersonaNotSent;

fn vps(personas: PersonasSent) -> MachineFlows {
    MachineFlows {
        machine: "vps".into(),
        sent: vec!["Review".into()],
        personas: Some(personas),
        ..MachineFlows::default()
    }
}

fn lacking() -> PersonasSent {
    let failed =
        vec![PersonaNotSent { id: "auditor".into(), error: "it is not among this computer's personas".into() }];
    PersonasSent { sent: vec!["reviewer".into()], differ: vec!["coder".into()], failed, ..PersonasSent::default() }
}

mod the_text {
    use super::*;

    #[test]
    fn says_under_each_machine_what_became_of_the_personas() {
        let synced = FlowsSynced { machines: vec![vps(lacking())] };

        assert_eq!(
            synced_text(&synced),
            "vps: sent Review\n    sent the personas reviewer\n    kept its own personas coder, which differ from \
             yours\n    persona auditor not sent: it is not among this computer's personas\n"
        );
    }

    #[test]
    fn says_a_machine_without_personas_was_sent_none_and_keeps_the_failed_flows() {
        let older =
            PersonasSent { error: Some("it runs a cornercase without personas".into()), ..PersonasSent::default() };
        let mut machine = vps(older);
        machine.failed = vec![FlowSyncFailure { name: "Big".into(), error: "too large".into() }];

        assert_eq!(
            synced_text(&FlowsSynced { machines: vec![machine] }),
            "vps: sent Review\n    personas not sent: it runs a cornercase without personas\n    Big: too large\n"
        );
    }
}

mod the_status {
    use super::*;

    #[test]
    fn fails_for_a_persona_that_was_not_sent() {
        assert!(fell_short(&vps(lacking())));
    }

    #[test]
    fn stays_zero_for_a_machine_without_personas_or_one_that_keeps_its_own() {
        let older = PersonasSent { error: Some("older".into()), ..PersonasSent::default() };
        let differ = PersonasSent { differ: vec!["coder".into()], ..PersonasSent::default() };

        assert!(!fell_short(&vps(older)));
        assert!(!fell_short(&vps(differ)));
    }

    #[test]
    fn fails_for_a_flow_that_was_not_sent() {
        let mut machine = vps(PersonasSent::default());
        machine.failed = vec![FlowSyncFailure { name: "Big".into(), error: "too large".into() }];

        assert!(fell_short(&machine));
    }
}
