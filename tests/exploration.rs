use incursion::*;

fn campaign(seed: u64) -> Campaign {
    Campaign::with_profile(
        seed,
        16,
        Difficulty::Story,
        false,
        Scenario::Sandbox,
        BalanceProfile::Exploration,
    )
    .unwrap()
}
fn origin(c: &Campaign) -> usize {
    c.simulation()
        .graph()
        .universes()
        .iter()
        .filter(|u| {
            u.stability >= 700
                && !u.collapsed
                && c.simulation().civilisations().unwrap().societies()[u.id].supplies
                    >= FLEET_SUPPLIES
        })
        .max_by_key(|u| (u.stability, u.population_millions))
        .unwrap()
        .id
}
fn finish(c: &mut Campaign, signal: usize) {
    let SignalState::Fleet { due, .. } =
        c.simulation().exploration().unwrap().signals()[signal].state
    else {
        panic!("no expedition");
    };
    while c.simulation().tick() < due {
        let prior = c.simulation().tick();
        c.step();
        assert!(c.simulation().tick() > prior);
    }
}
#[test]
fn exact_v10_fixture_unchanged() {
    let bytes = include_bytes!("fixtures/v10-infrastructure.save");
    let c = Campaign::decode(bytes).unwrap();
    assert_eq!(c.fingerprint(), 0x03ef134f4dfbf157);
    assert_eq!(c.encode().unwrap().as_bytes(), bytes);
    assert!(c.simulation().exploration().is_none());
}
#[test]
fn exploration_full_loop_conserves_population_and_replays() {
    let mut c = campaign(42);
    let id = origin(&c);
    let initial = c.simulation().timeline().unwrap().initial_population();
    let signal = &c.simulation().exploration().unwrap().signals()[0];
    assert_eq!(signal.state, SignalState::Unknown);
    assert_eq!(signal.survey(), None);
    let before = c.clone();
    assert!(c
        .intervene(Intervention::Explore(id, 0, ExplorationMission::Colonise))
        .is_err());
    assert_eq!(c, before);
    c.intervene(Intervention::Explore(id, 0, ExplorationMission::Scout))
        .unwrap();
    assert_eq!(
        c.simulation().energy(),
        before.simulation().energy() - SCOUT_COST
    );
    let pending = c.clone();
    assert!(c
        .intervene(Intervention::Explore(id, 1, ExplorationMission::Scout))
        .is_err());
    assert_eq!(c, pending);
    assert_eq!(Campaign::decode(c.encode().unwrap().as_bytes()).unwrap(), c);
    finish(&mut c, 0);
    let signal = &c.simulation().exploration().unwrap().signals()[0];
    assert_eq!(signal.state, SignalState::Surveyed);
    let survey = signal.survey().unwrap();
    let n = c.simulation().graph().universes().len();
    let branches = c.simulation().timeline().unwrap().branches();
    let id = origin(&c);
    c.intervene(Intervention::Explore(id, 0, ExplorationMission::Colonise))
        .unwrap();
    finish(&mut c, 0);
    let s = c.simulation();
    assert_eq!(
        s.exploration().unwrap().signals()[0].state,
        SignalState::Integrated { world: n }
    );
    assert_eq!(s.graph().universes()[n].position, survey.position);
    assert_eq!(s.timeline().unwrap().branches(), branches);
    assert_eq!(s.timeline().unwrap().records()[n].parent, Some(id));
    assert_eq!(
        s.infrastructure().unwrap().sites().len(),
        s.graph().universes().len()
    );
    assert_eq!(
        s.research().unwrap().labs().len(),
        s.graph().universes().len()
    );
    assert_eq!(
        s.civilisations().unwrap().societies().len(),
        s.graph().universes().len()
    );
    assert_eq!(
        s.timeline().unwrap().survivor_population(s.graph()) + s.lost_millions(),
        initial
    );
    // Colony may need a supply shipment; aid is a real intervention.
    if s.civilisations().unwrap().societies()[n].supplies < FLEET_SUPPLIES {
        c.intervene(Intervention::Aid(n)).unwrap();
    }
    c.intervene(Intervention::Explore(n, 0, ExplorationMission::Excavate))
        .unwrap();
    finish(&mut c, 0);
    let s = c.simulation();
    assert_eq!(
        s.exploration().unwrap().signals()[0].state,
        SignalState::Recovered { world: n }
    );
    assert_eq!(s.exploration().unwrap().ledger().recovered, 1);
    let before = c.clone();
    assert!(c
        .intervene(Intervention::Explore(n, 0, ExplorationMission::Excavate))
        .is_err());
    assert_eq!(c, before);
    let encoded = c.encode().unwrap();
    assert!(encoded.starts_with("INCURSION-SAVE 1 11"));
    assert_eq!(Campaign::decode(encoded.as_bytes()).unwrap(), c);
    assert_eq!(
        c.snapshot_at(c.simulation().tick()).unwrap(),
        *c.simulation()
    );
}
#[test]
fn seed_and_generation_are_stable_and_distinct() {
    let a = campaign(42);
    let b = campaign(43);
    let e = a.simulation().exploration().unwrap();
    assert_eq!(e, campaign(42).simulation().exploration().unwrap());
    assert_ne!(e, b.simulation().exploration().unwrap());
    assert_eq!(e.signals().len(), 8);
    assert!(e
        .signals()
        .iter()
        .all(|s| s.survey().is_none() && s.bearing < 16));
}
#[test]
fn audit_exploration_replays_and_is_worker_independent() {
    let config = audit::AuditConfig {
        first_seed: 9300,
        seeds: 3,
        worlds: 16,
        workers: 1,
    };
    let a = audit::run_profile(config, BalanceProfile::Exploration).unwrap();
    let b = audit::run_profile(
        audit::AuditConfig {
            workers: 3,
            ..config
        },
        BalanceProfile::Exploration,
    )
    .unwrap();
    assert_eq!(a, b);
    let mut total = ExplorationLedger::default();
    for trial in a {
        let l = trial.exploration.unwrap();
        total.launched += l.launched;
        total.integrated += l.integrated;
        total.recovered += l.recovered;
    }
    assert!(
        total.launched > 0 && total.integrated > 0 && total.recovered > 0,
        "{total:?}"
    );
}
