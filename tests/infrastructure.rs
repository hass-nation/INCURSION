use incursion::{
    audit::{self, AuditConfig},
    *,
};

fn campaign(seed: u64, scenario: Scenario, war: bool) -> Campaign {
    Campaign::with_profile(
        seed,
        16,
        Difficulty::Story,
        war,
        scenario,
        BalanceProfile::Infrastructure,
    )
    .unwrap()
}
fn first_world(c: &Campaign) -> usize {
    let s = c.simulation();
    s.graph()
        .universes()
        .iter()
        .filter(|u| !u.collapsed && u.stability >= 700 && u.population_millions >= 2000)
        .max_by_key(|u| (u.stability, u.population_millions))
        .unwrap()
        .id
}
#[test]
fn exact_ruleset_9_fixture_disables_infrastructure() {
    let bytes = include_bytes!("fixtures/v09-chronicles.save");
    let mut c = Campaign::decode(bytes).unwrap();
    assert_eq!(c.fingerprint(), 0xef5f80b5d1df77c2);
    assert_eq!(c.encode().unwrap().as_bytes(), bytes);
    assert!(c.simulation().infrastructure().is_none());
    let old = c.clone();
    assert!(c
        .intervene(Intervention::Build(0, InstallationKind::Anchor))
        .is_err());
    assert_eq!(c, old);
}
#[test]
fn construction_commands_are_journalled_and_branch_does_not_duplicate() {
    let mut c = campaign(42, Scenario::Sandbox, false);
    let id = first_world(&c);
    c.intervene(Intervention::Build(id, InstallationKind::Anchor))
        .unwrap();
    c.intervene(Intervention::Build(id, InstallationKind::Relay))
        .unwrap();
    // Cancel the second queued project before any construction.
    c.intervene(Intervention::CancelConstruction(
        id,
        InstallationKind::Relay,
    ))
    .unwrap();
    for _ in 0..4 {
        c.step();
    }
    assert_eq!(
        c.simulation().infrastructure().unwrap().sites()[id]
            .installation(InstallationKind::Anchor)
            .unwrap()
            .level,
        1
    );
    let before = c.clone();
    assert!(c
        .intervene(Intervention::Build(id, InstallationKind::Anchor))
        .is_err());
    assert_eq!(c, before);
    let initial_count = c.simulation().graph().universes().len();
    c.intervene(Intervention::Branch(id)).unwrap();
    let i = c.simulation().infrastructure().unwrap();
    assert_eq!(i.sites().len(), initial_count + 1);
    assert!(i.sites()[initial_count]
        .installation(InstallationKind::Anchor)
        .is_none());
    assert!(i.valid(c.simulation().graph()));
    let bytes = c.encode().unwrap();
    assert!(bytes.starts_with("INCURSION-SAVE 1 10"));
    assert_eq!(Campaign::decode(bytes.as_bytes()).unwrap(), c);
    assert_eq!(
        c.snapshot_at(c.simulation().tick()).unwrap(),
        *c.simulation()
    );
}
#[test]
fn powered_anchor_changes_real_link_pressure() {
    let mut c = campaign(42, Scenario::Sandbox, false);
    let id = first_world(&c);
    let mut baseline = c.clone();
    c.intervene(Intervention::Build(id, InstallationKind::Anchor))
        .unwrap();
    for _ in 0..8 {
        c.step();
        baseline.step();
    }
    let s = c.simulation();
    let b = baseline.simulation();
    assert_eq!(
        s.infrastructure()
            .unwrap()
            .level(id, InstallationKind::Anchor),
        1
    );
    assert!(s
        .graph()
        .incident_links(id)
        .unwrap()
        .iter()
        .any(|&i| s.graph().links()[i].pressure < b.graph().links()[i].pressure));
    assert_ne!(c.fingerprint(), baseline.fingerprint());
}
#[test]
fn infrastructure_trials_exercise_real_construction_and_ledgers() {
    let mut built = 0;
    let mut destroyed = 0;
    for seed in 0..40 {
        let mut c = campaign(
            seed,
            if seed % 2 == 0 {
                Scenario::Sandbox
            } else {
                Scenario::ColdWar
            },
            seed % 2 == 1,
        );
        while !c.simulation().campaign_finished() {
            for a in audit::triage(c.simulation()) {
                if c.intervene(a).is_ok() {
                    break;
                }
            }
            c.step();
            let s = c.simulation();
            let t = s.timeline().unwrap();
            assert!(s.infrastructure().unwrap().valid(s.graph()));
            assert_eq!(
                t.survivor_population(s.graph()) + s.lost_millions(),
                t.initial_population()
            );
            if let Some(w) = s.warfare() {
                for (f, p) in w.factions().iter().enumerate() {
                    assert_eq!(p.commissioned, p.lost + w.strength(f));
                }
            }
        }
        let l = c.simulation().infrastructure().unwrap().ledger();
        built += l.completed;
        destroyed += l.destroyed;
        assert_eq!(Campaign::decode(c.encode().unwrap().as_bytes()).unwrap(), c);
    }
    assert!(built > 0, "triage should actually finish installations");
    assert!(
        destroyed > 0,
        "war and collapse should destroy infrastructure"
    );
}
#[test]
fn infrastructure_audit_worker_invariance() {
    let cfg = AuditConfig {
        first_seed: 140000,
        seeds: 30,
        worlds: 16,
        workers: 1,
    };
    assert_eq!(
        audit::run_profile(cfg, BalanceProfile::Infrastructure).unwrap(),
        audit::run_profile(
            AuditConfig { workers: 3, ..cfg },
            BalanceProfile::Infrastructure
        )
        .unwrap()
    );
}
