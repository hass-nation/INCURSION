use incursion::*;

#[test]
fn civic_actions_are_atomic_and_physics_mode_unchanged() {
    let graph = generate(42, 16).unwrap();
    let mut classic = Simulation::new(graph.clone());
    let snapshot = classic.clone();
    assert_eq!(
        classic.intervene(Intervention::Aid(0)),
        Err(ActionError::CivilisationsDisabled)
    );
    assert_eq!(classic, snapshot);
    let mut sim = Simulation::with_civilisations(graph);
    let supply = sim.civilisations().unwrap().societies()[0].supplies;
    sim.intervene(Intervention::Aid(0)).unwrap();
    assert_eq!(sim.energy(), 90 - AID_COST);
    assert_eq!(
        sim.civilisations().unwrap().societies()[0].supplies,
        (supply + 200).min(STOCK_CAP)
    );
    let trust = sim.civilisations().unwrap().diplomacy()[0].trust;
    sim.intervene(Intervention::Mediate(0)).unwrap();
    assert_eq!(
        sim.civilisations().unwrap().diplomacy()[0].trust,
        (trust + 35).min(100)
    );
    let old = sim.clone();
    assert_eq!(
        sim.intervene(Intervention::Aid(999)),
        Err(ActionError::UnknownTarget)
    );
    assert_eq!(sim, old);
    sim.intervene(Intervention::Aid(0)).unwrap();
    sim.intervene(Intervention::Aid(0)).unwrap();
    let old = sim.clone();
    assert_eq!(
        sim.intervene(Intervention::Aid(0)),
        Err(ActionError::InsufficientEnergy)
    );
    assert_eq!(sim, old);
}

#[test]
fn civic_replay_and_invariants_across_seeds() {
    for seed in 0..16 {
        let g = generate(seed, 48).unwrap();
        let initial_population: u64 = g
            .universes()
            .iter()
            .map(|u| u64::from(u.population_millions))
            .sum();
        let mut a = Simulation::with_civilisations(g.clone());
        let mut b = Simulation::with_civilisations(g);
        for tick in 0..180 {
            if tick % 11 == 0 {
                let action = Intervention::Aid(tick % 48);
                assert_eq!(a.intervene(action.clone()), b.intervene(action));
            }
            if tick % 17 == 0 {
                let action = Intervention::Mediate(tick % a.graph().links().len());
                assert_eq!(a.intervene(action.clone()), b.intervene(action));
            }
            a.step();
            b.step();
            assert_eq!(a, b);
            let c = a.civilisations().unwrap();
            let living: u64 = a
                .graph()
                .universes()
                .iter()
                .filter(|u| !u.collapsed)
                .map(|u| u64::from(u.population_millions))
                .sum();
            assert_eq!(living + a.lost_millions(), initial_population);
            assert_eq!(
                c.total_migrated(),
                c.societies()
                    .iter()
                    .map(|s| s.evacuated_millions)
                    .sum::<u64>()
            );
            assert_eq!(
                c.total_migrated(),
                c.societies()
                    .iter()
                    .map(|s| s.received_millions)
                    .sum::<u64>()
            );
            assert_eq!(
                c.total_migrated(),
                c.diplomacy().iter().map(|d| d.migrated).sum::<u64>()
            );
            assert_eq!(
                c.total_traded(),
                c.diplomacy().iter().map(|d| d.traded).sum::<u64>()
            );
            for (u, s) in a.graph().universes().iter().zip(c.societies()) {
                assert!(s.supplies <= STOCK_CAP && s.credits <= STOCK_CAP && s.cohesion <= 1000);
                assert!(u.population_millions <= s.capacity_millions && u.population_millions > 0);
                assert_eq!(u.collapsed, u.stability == 0);
            }
            for (l, d) in a.graph().links().iter().zip(c.diplomacy()) {
                assert!((-100..=100).contains(&d.trust));
                if l.separated
                    || a.graph().universes()[l.a].collapsed
                    || a.graph().universes()[l.b].collapsed
                {
                    assert_eq!(d.relation, Relation::Closed);
                }
            }
        }
    }
}
#[test]
fn seed_42_exercises_all_economic_mechanics() {
    let mut sim = Simulation::with_civilisations(generate(42, 16).unwrap());
    for _ in 0..100 {
        sim.step();
    }
    let c = sim.civilisations().unwrap();
    assert!(c.total_migrated() > 0);
    assert!(c.total_traded() > 0);
    assert!(c.societies().iter().any(|s| s.repairs > 0));
    assert!(c.societies().iter().any(|s| s.shortages > 0));
    assert!(c.diplomacy().iter().any(|d| d.joint_repairs > 0));
    assert!(c.diplomacy().iter().any(|d| d.relation == Relation::Accord));
}

#[test]
fn separation_immediately_closes_accord() {
    let mut sim = Simulation::with_civilisations(generate(42, 16).unwrap());
    let index = sim
        .graph()
        .links()
        .iter()
        .position(|l| l.pressure >= 700)
        .unwrap();
    sim.intervene(Intervention::Mediate(index)).unwrap();
    sim.step();
    sim.intervene(Intervention::Separate(index)).unwrap();
    assert_eq!(
        sim.civilisations().unwrap().diplomacy()[index].relation,
        Relation::Closed
    );
    let before = sim.clone();
    assert_eq!(
        sim.intervene(Intervention::Mediate(index)),
        Err(ActionError::InactiveTarget)
    );
    assert_eq!(sim, before);
}
