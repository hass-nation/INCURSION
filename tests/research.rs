use incursion::*;

#[test]
fn research_interventions_are_validated_atomically() {
    let graph = generate(42, 16).unwrap();
    let mut classic = Simulation::with_civilisations(graph.clone());
    let old = classic.clone();
    assert_eq!(
        classic.intervene(Intervention::FundResearch(0)),
        Err(ActionError::Research(ResearchError::ResearchDisabled))
    );
    assert_eq!(classic, old);
    let mut sim = Simulation::with_research(graph);
    let old = sim.clone();
    assert_eq!(
        sim.intervene(Intervention::DirectResearch(0, Technology::NullLattice)),
        Err(ActionError::Research(ResearchError::Prerequisites))
    );
    assert_eq!(
        sim.intervene(Intervention::LaunchExpedition(
            0,
            sim.graph().incident_links(0).unwrap()[0]
        )),
        Err(ActionError::Research(ResearchError::Prerequisites))
    );
    assert_eq!(sim, old);
    sim.intervene(Intervention::DirectResearch(0, Technology::GateLogistics))
        .unwrap();
    let old = sim.clone();
    assert_eq!(
        sim.intervene(Intervention::DirectResearch(0, Technology::GateLogistics)),
        Err(ActionError::Research(ResearchError::AlreadyPrioritised))
    );
    assert_eq!(sim, old);
    sim.intervene(Intervention::AutoResearch(0)).unwrap();
    let reset = sim.clone();
    assert_eq!(
        sim.intervene(Intervention::AutoResearch(0)),
        Err(ActionError::Research(ResearchError::NotDirected))
    );
    assert_eq!(sim, reset);
    for _ in 0..3 {
        sim.intervene(Intervention::FundResearch(0)).unwrap();
    }
    assert_eq!(sim.energy(), 90 - 3 * RESEARCH_GRANT_COST);
    assert_eq!(sim.research().unwrap().labs()[0].insight, 105);
    let old = sim.clone();
    assert_eq!(
        sim.intervene(Intervention::FundResearch(0)),
        Err(ActionError::InsufficientEnergy)
    );
    assert_eq!(sim, old);
}

#[test]
fn research_replays_and_conserves_population_and_mission_ledgers() {
    for seed in 0..12 {
        let graph = generate(seed, 32).unwrap();
        let original: u64 = graph
            .universes()
            .iter()
            .map(|u| u64::from(u.population_millions))
            .sum();
        let mut a = Simulation::with_research(graph.clone());
        let mut b = Simulation::with_research(graph);
        for tick in 0..180 {
            if tick % 13 == 0 {
                let action = Intervention::FundResearch(tick % 32);
                assert_eq!(a.intervene(action.clone()), b.intervene(action));
            }
            a.step();
            b.step();
            assert_eq!(a, b);
            let r = a.research().unwrap();
            let civic = a.civilisations().unwrap();
            let live: u64 = a
                .graph()
                .universes()
                .iter()
                .filter(|u| !u.collapsed)
                .map(|u| u64::from(u.population_millions))
                .sum();
            assert_eq!(live + a.lost_millions(), original);
            let active = r.surveys().iter().filter(|s| s.active.is_some()).count() as u64;
            let attempts: u64 = r.surveys().iter().map(|s| u64::from(s.attempts)).sum();
            assert_eq!(
                attempts,
                active
                    + r.successful_expeditions()
                    + r.failed_expeditions()
                    + r.cancelled_expeditions()
            );
            assert_eq!(
                r.successful_expeditions(),
                r.surveys().iter().filter(|s| s.surveyed).count() as u64
            );
            assert_eq!(
                r.labs().iter().map(|l| u64::from(l.relics)).sum::<u64>(),
                r.surveys().iter().filter(|s| s.discovered_relic).count() as u64
            );
            let mut origins = std::collections::BTreeSet::new();
            for (i, s) in r.surveys().iter().enumerate() {
                if let Some(m) = &s.active {
                    assert!(origins.insert(m.origin));
                    let l = &a.graph().links()[i];
                    assert!(
                        m.link == i && (m.origin == l.a || m.origin == l.b) && m.arrives > a.tick()
                    );
                    assert!(
                        !l.separated
                            && !a.graph().universes()[l.a].collapsed
                            && !a.graph().universes()[l.b].collapsed
                    );
                    assert_ne!(civic.diplomacy()[i].relation, Relation::Closed);
                    assert!(!s.surveyed);
                }
            }
            for (i, l) in r.labs().iter().enumerate() {
                assert!(l.insight <= INSIGHT_CAP);
                assert!(civic.societies()[i].credits <= STOCK_CAP);
                assert!(
                    a.graph().universes()[i].population_millions
                        <= civic.societies()[i].capacity_millions
                );
                for t in Technology::ALL {
                    assert!(l.progress(t) <= t.cost());
                    assert_eq!(l.knows(t), l.progress(t) == t.cost());
                    if l.knows(t) {
                        assert!(t.prerequisites().iter().all(|&p| l.knows(p)));
                        if t == Technology::NullLattice {
                            assert!(l.relics > 0);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn research_alters_physics_and_has_real_expedition_outcomes() {
    let g = generate(42, 16).unwrap();
    let mut old = Simulation::with_civilisations(g.clone());
    let mut new = Simulation::with_research(g);
    for _ in 0..100 {
        old.step();
        new.step();
    }
    let r = new.research().unwrap();
    assert!(r.labs().iter().any(|l| l.knows(Technology::PhaseAnchors)));
    assert!(r.successful_expeditions() > 0);
    assert!(r.labs().iter().any(|l| l.relics > 0));
    assert_ne!(new.graph(), old.graph());
}
