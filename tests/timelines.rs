use incursion::*;

#[test]
fn branching_is_atomic_and_optional() {
    let graph = generate(42, 16).unwrap();
    let mut legacy = Simulation::with_research(graph.clone());
    let old = legacy.clone();
    assert_eq!(
        legacy.intervene(Intervention::Branch(0)),
        Err(ActionError::Timeline(TimelineError::Disabled))
    );
    assert_eq!(legacy, old);
    let mut sim = Simulation::with_timelines(graph, 42);
    let old = sim.clone();
    assert_eq!(
        sim.intervene(Intervention::Branch(999)),
        Err(ActionError::Timeline(TimelineError::UnknownTarget))
    );
    assert_eq!(
        sim.intervene(Intervention::PurgeEntropy(0)),
        Err(ActionError::Timeline(TimelineError::NoEntropy))
    );
    assert_eq!(sim, old);
    let id = sim
        .graph()
        .universes()
        .iter()
        .find(|u| u.stability >= 700)
        .unwrap()
        .id;
    let initial = sim.timeline().unwrap().initial_population();
    sim.intervene(Intervention::Branch(id)).unwrap();
    assert_eq!(sim.energy(), 90 - BRANCH_COST);
    assert_eq!(
        sim.timeline().unwrap().survivor_population(sim.graph()),
        initial
    );
    assert_eq!(sim.graph().universes().len(), 17);
    let old = sim.clone();
    assert_eq!(
        sim.intervene(Intervention::Branch(id)),
        Err(ActionError::Timeline(TimelineError::Cooldown))
    );
    assert_eq!(sim, old);
    assert_eq!(
        sim.intervene(Intervention::Merge(
            id,
            sim.graph().incident_links(id).unwrap()[0]
        )),
        Err(ActionError::InsufficientEnergy)
    );
    assert_eq!(sim, old);
}
#[test]
fn graph_capacity_is_enforced_without_mutation() {
    let graph = generate(100, MAX_UNIVERSES).unwrap();
    let mut sim = Simulation::with_timelines(graph, 100);
    let old = sim.clone();
    assert_eq!(
        sim.intervene(Intervention::Branch(0)),
        Err(ActionError::Timeline(TimelineError::Limit))
    );
    assert_eq!(sim, old);
}

#[test]
fn campaign_replay_preserves_population_topology_and_all_ledgers() {
    for seed in 0..16 {
        let graph = generate(seed, 16).unwrap();
        let mut a = Simulation::with_timelines(graph.clone(), seed);
        let mut b = Simulation::with_timelines(graph, seed);
        let initial = a.timeline().unwrap().initial_population();
        let mut old_endpoints: Vec<_> = a.graph().links().iter().map(|l| (l.a, l.b)).collect();
        for _ in 0..200 {
            if a.campaign_finished() {
                let old = a.clone();
                a.step();
                assert_eq!(a, old);
                assert_eq!(
                    a.intervene(Intervention::PurgeEntropy(0)),
                    Err(ActionError::Timeline(TimelineError::Finished))
                );
                break;
            }
            let action = if a.tick() % 9 == 0 {
                a.graph()
                    .universes()
                    .iter()
                    .find(|u| !u.collapsed)
                    .map(|u| Intervention::PurgeEntropy(u.id))
            } else if a.tick() % 11 == 0 {
                let t = a.timeline().unwrap();
                let c = a.civilisations().unwrap();
                let r = a.research().unwrap();
                a.graph().links().iter().enumerate().find_map(|(i, l)| {
                    t.merge_eligibility(a.graph(), c, r, l.a, i)
                        .ok()
                        .map(|_| Intervention::Merge(l.a, i))
                })
            } else if a.tick() % 13 == 0 {
                a.graph()
                    .universes()
                    .iter()
                    .find(|u| {
                        a.timeline()
                            .unwrap()
                            .branch_eligibility(a.graph(), u.id, a.tick())
                            .is_ok()
                    })
                    .map(|u| Intervention::Branch(u.id))
            } else {
                None
            };
            if let Some(action) = action {
                assert_eq!(a.intervene(action.clone()), b.intervene(action));
            }
            a.step();
            b.step();
            assert_eq!(a, b);
            let g = a.graph();
            let t = a.timeline().unwrap();
            let c = a.civilisations().unwrap();
            let r = a.research().unwrap();
            assert_eq!(t.survivor_population(g) + a.lost_millions(), initial);
            assert_eq!(
                g.universes().len(),
                t.initial_count() + t.branches() as usize
            );
            assert!(t.branches() as usize <= MAX_NEW_REALITIES);
            assert!(t.entropy() <= 1000);
            assert_eq!(t.records().len(), g.universes().len());
            assert_eq!(c.societies().len(), g.universes().len());
            assert_eq!(r.labs().len(), g.universes().len());
            assert_eq!(c.diplomacy().len(), g.links().len());
            assert_eq!(r.surveys().len(), g.links().len());
            let endpoints: Vec<_> = g.links().iter().map(|l| (l.a, l.b)).collect();
            assert_eq!(&endpoints[..old_endpoints.len()], old_endpoints.as_slice());
            old_endpoints = endpoints;
            let mut unique = std::collections::BTreeSet::new();
            for (i, l) in g.links().iter().enumerate() {
                assert!(l.a < l.b && unique.insert((l.a, l.b)));
                assert!(
                    g.incident_links(l.a).unwrap().contains(&i)
                        && g.incident_links(l.b).unwrap().contains(&i)
                );
                if l.separated || g.universes()[l.a].collapsed || g.universes()[l.b].collapsed {
                    assert_eq!(l.pressure, 0);
                    assert_eq!(c.diplomacy()[i].relation, Relation::Closed);
                    assert!(r.surveys()[i].active.is_none());
                }
            }
            for (u, lineage) in g.universes().iter().zip(t.records()) {
                assert!(lineage.scar <= SCAR_CAP);
                if let Some(parent) = lineage.parent {
                    assert!(parent < u.id);
                }
                match lineage.fate {
                    Fate::Active => {
                        assert!(!u.collapsed && u.population_millions > 0 && u.stability > 0);
                    }
                    Fate::Collapsed { .. } => {
                        assert!(u.collapsed && u.population_millions > 0);
                    }
                    Fate::Merged { into, .. } => {
                        assert!(u.collapsed && u.population_millions == 0 && into != u.id);
                    }
                }
                assert!(u.population_millions <= c.societies()[u.id].capacity_millions);
            }
            assert_eq!(
                c.total_migrated(),
                c.societies()
                    .iter()
                    .map(|s| s.received_millions)
                    .sum::<u64>()
            );
            assert_eq!(
                c.total_migrated(),
                c.societies()
                    .iter()
                    .map(|s| s.evacuated_millions)
                    .sum::<u64>()
            );
            assert_eq!(
                c.total_traded(),
                c.diplomacy().iter().map(|d| d.traded).sum::<u64>()
            );
            let attempts: u64 = r.surveys().iter().map(|s| u64::from(s.attempts)).sum();
            assert_eq!(
                attempts,
                r.surveys().iter().filter(|s| s.active.is_some()).count() as u64
                    + r.successful_expeditions()
                    + r.failed_expeditions()
                    + r.cancelled_expeditions()
            );
        }
        assert!(a.campaign_finished());
    }
}

#[test]
fn campaign_can_win_and_ends_exactly_at_deadline() {
    let g = Graph::new(
        vec![
            Universe {
                id: 0,
                name: "A".into(),
                position: [0, 0],
                phase: 0,
                drift: 0,
                stability: 1000,
                population_millions: 50,
                collapsed: false,
            },
            Universe {
                id: 1,
                name: "B".into(),
                position: [10, 0],
                phase: 500,
                drift: 0,
                stability: 1000,
                population_millions: 50,
                collapsed: false,
            },
        ],
        vec![Link {
            a: 0,
            b: 1,
            weight: 100,
            pressure: 0,
            separated: false,
        }],
    )
    .unwrap();
    let mut sim = Simulation::with_timelines(g, 42);
    for _ in 0..CAMPAIGN_TICKS {
        sim.step();
    }
    assert_eq!(sim.tick(), CAMPAIGN_TICKS);
    assert_eq!(sim.timeline().unwrap().status(), CampaignStatus::Victory);
    assert_eq!(sim.timeline().unwrap().branches(), 0);
    assert_eq!(sim.timeline().unwrap().crises(), 7);
    let old = sim.clone();
    sim.step();
    assert_eq!(old, sim);
}
