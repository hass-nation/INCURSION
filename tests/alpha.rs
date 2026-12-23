use incursion::{
    audit::{self, AuditConfig, Policy},
    BalanceProfile, Campaign, CampaignStatus, Difficulty, Scenario,
};

#[test]
fn v07_fixture_reencodes_byte_exact_and_alpha_is_distinct() {
    let fixture = include_bytes!("fixtures/v07-fracture.save");
    let classic = Campaign::decode(fixture).unwrap();
    assert_eq!(classic.balance_profile(), BalanceProfile::Classic);
    assert_eq!(classic.fingerprint(), 0x511eb5ae552661d7);
    assert_eq!(classic.encode().unwrap().as_bytes(), fixture);
    assert_eq!(classic.snapshot_at(24).unwrap(), *classic.simulation());
    let mut alpha = Campaign::with_profile(
        42,
        16,
        Difficulty::Standard,
        false,
        Scenario::Fracture,
        BalanceProfile::Alpha,
    )
    .unwrap();
    for _ in 0..24 {
        for a in audit::triage(alpha.simulation()) {
            if alpha.intervene(a).is_ok() {
                break;
            }
        }
        alpha.step();
    }
    let encoded = alpha.encode().unwrap();
    assert!(encoded.starts_with("INCURSION-SAVE 1 8\n"));
    assert_eq!(Campaign::decode(encoded.as_bytes()).unwrap(), alpha);
    assert_eq!(alpha.snapshot_at(24).unwrap(), *alpha.simulation());
    assert_ne!(alpha.fingerprint(), classic.fingerprint());
}

#[test]
fn alpha_profile_heldout_sanity_and_worker_independence() {
    let config = AuditConfig {
        first_seed: 90000,
        seeds: 30,
        worlds: 32,
        workers: 1,
    };
    let classic = audit::run(config).unwrap();
    let alpha = audit::run_profile(config, BalanceProfile::Alpha).unwrap();
    let parallel = audit::run_profile(
        AuditConfig {
            workers: 3,
            ..config
        },
        BalanceProfile::Alpha,
    )
    .unwrap();
    assert_eq!(alpha, parallel);
    let wins = |rows: &[audit::Trial]| {
        rows.iter()
            .filter(|r| r.policy == Policy::Triage && r.summary.status == CampaignStatus::Victory)
            .count()
    };
    assert!(wins(&alpha) > wins(&classic), "held-out alpha sanity check");
}
