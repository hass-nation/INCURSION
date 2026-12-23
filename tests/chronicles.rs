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
        BalanceProfile::Chronicles,
    )
    .unwrap()
}

#[test]
fn genuine_alpha_fixture_is_byte_exact_and_chronicles_are_opt_in() {
    let bytes = include_bytes!("fixtures/v08-fracture.save");
    let c = Campaign::decode(bytes).unwrap();
    assert_eq!(c.fingerprint(), 0x6664b5e2b44e852f);
    assert_eq!(c.encode().unwrap().as_bytes(), bytes);
    assert!(c.simulation().chronicle().is_none());
    let mut c = c;
    let before = c.clone();
    assert!(c
        .intervene(Intervention::ResolveIncident(0, CrisisChoice::Protect))
        .is_err());
    assert_eq!(c, before);
}

#[test]
fn identity_branches_preserve_culture_and_all_existing_signatures() {
    let mut c = campaign(42, Scenario::Sandbox, false);
    let before = c.simulation().chronicle().unwrap().identities().to_vec();
    assert_eq!(
        before,
        campaign(42, Scenario::Sandbox, false)
            .simulation()
            .chronicle()
            .unwrap()
            .identities()
    );
    assert_ne!(
        before,
        campaign(43, Scenario::Sandbox, false)
            .simulation()
            .chronicle()
            .unwrap()
            .identities()
    );
    let parent = c
        .simulation()
        .graph()
        .universes()
        .iter()
        .find(|u| u.stability >= 700 && u.population_millions >= 1000)
        .unwrap()
        .id;
    c.intervene(Intervention::Branch(parent)).unwrap();
    let after = c.simulation().chronicle().unwrap().identities();
    assert_eq!(&after[..before.len()], &before);
    assert_eq!(after.last().unwrap().parent, Some(parent));
    assert_eq!(after.last().unwrap().culture, before[parent].culture);
    assert_eq!(
        after.last().unwrap().founding_cycle,
        before[parent].founding_cycle
    );
    assert_ne!(after.last().unwrap().signature, before[parent].signature);
    assert_eq!(c.snapshot_at(0).unwrap(), *c.simulation());
}

#[test]
fn culture_changes_actual_lab_progress_and_trust() {
    let mut new = campaign(42, Scenario::Sandbox, false);
    let mut old = Campaign::with_profile(
        42,
        16,
        Difficulty::Story,
        false,
        Scenario::Sandbox,
        BalanceProfile::Alpha,
    )
    .unwrap();
    let ch = new.simulation().chronicle().unwrap();
    let (id, tech) = ch
        .identities()
        .iter()
        .enumerate()
        .find_map(|(id, i)| {
            i.culture
                .affinity()
                .iter()
                .find(|t| t.prerequisites().is_empty())
                .map(|&t| (id, t))
        })
        .unwrap();
    let edge = new
        .simulation()
        .graph()
        .links()
        .iter()
        .enumerate()
        .find(|(_, l)| ch.trust_bias(l.a, l.b) != 0)
        .unwrap()
        .0;
    for c in [&mut old, &mut new] {
        c.intervene(Intervention::DirectResearch(id, tech)).unwrap();
        c.step();
    }
    assert_eq!(
        new.simulation().research().unwrap().labs()[id].progress(tech),
        old.simulation().research().unwrap().labs()[id].progress(tech) + 2
    );
    assert_ne!(
        new.simulation().civilisations().unwrap().diplomacy()[edge].trust,
        old.simulation().civilisations().unwrap().diplomacy()[edge].trust
    );
}

#[test]
fn public_incident_choices_diverge_and_replay_exactly() {
    let mut c = campaign(42, Scenario::Sandbox, false);
    for _ in 0..12 {
        c.step();
    }
    let incident = c
        .simulation()
        .chronicle()
        .unwrap()
        .pending()
        .unwrap()
        .clone();
    let mut protected = c.clone();
    let mut exploited = c.clone();
    protected
        .intervene(Intervention::ResolveIncident(
            incident.id,
            CrisisChoice::Protect,
        ))
        .unwrap();
    exploited
        .intervene(Intervention::ResolveIncident(
            incident.id,
            CrisisChoice::Exploit,
        ))
        .unwrap();
    assert!(protected.simulation().energy() < exploited.simulation().energy());
    assert!(
        protected.simulation().graph().links()[incident.link].pressure
            <= exploited.simulation().graph().links()[incident.link].pressure
    );
    let mut expired = c.clone();
    for _ in 0..5 {
        expired.step();
    }
    assert!(matches!(
        expired.simulation().chronicle().unwrap().incidents()[0].state,
        IncidentState::Expired { .. } | IncidentState::LostRoute { .. }
    ));
    let original = c.clone();
    let _ = advisor::advise(c.simulation());
    assert_eq!(c, original);
    for trial in [&mut protected, &mut exploited, &mut expired] {
        for _ in 0..9 {
            trial.step();
        }
        let bytes = trial.encode().unwrap();
        assert!(bytes.starts_with("INCURSION-SAVE 1 9"));
        assert_eq!(Campaign::decode(bytes.as_bytes()).unwrap(), *trial);
        assert_eq!(
            trial.snapshot_at(trial.simulation().tick()).unwrap(),
            *trial.simulation()
        );
    }
    assert_ne!(protected.fingerprint(), exploited.fingerprint());
}

#[test]
fn chronicle_campaigns_preserve_population_and_warfare_ledgers_and_order() {
    for seed in 0..32 {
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
            let ch = s.chronicle().unwrap();
            assert_eq!(ch.identities().len(), s.graph().universes().len());
            assert_eq!(
                t.survivor_population(s.graph()) + s.lost_millions(),
                t.initial_population()
            );
            assert!(ch.incidents().iter().enumerate().all(|(id, i)| i.id == id
                && i.deadline == i.opened + 5
                && i.link < s.graph().links().len()));
            if let Some(w) = s.warfare() {
                for (f, p) in w.factions().iter().enumerate() {
                    assert_eq!(p.commissioned, p.lost + w.strength(f));
                }
            }
        }
        assert!(c.simulation().chronicle().unwrap().pending().is_none());
        assert_eq!(Campaign::decode(c.encode().unwrap().as_bytes()).unwrap(), c);
    }
}

#[test]
fn audit_is_worker_independent_under_chronicles() {
    let cfg = AuditConfig {
        first_seed: 120000,
        seeds: 30,
        worlds: 16,
        workers: 1,
    };
    assert_eq!(
        audit::run_profile(cfg, BalanceProfile::Chronicles).unwrap(),
        audit::run_profile(
            AuditConfig { workers: 3, ..cfg },
            BalanceProfile::Chronicles
        )
        .unwrap()
    );
}
