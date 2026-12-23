use incursion::*;

fn ledger(sim: &Simulation) {
    let w = sim.warfare().unwrap();
    assert_eq!(w.territories().len(), sim.graph().universes().len());
    for (u, t) in sim.graph().universes().iter().zip(w.territories()) {
        assert_eq!(u.collapsed, t.owner.is_none());
        if u.collapsed {
            assert_eq!(t.garrison, 0);
        } else {
            assert!(t.owner.unwrap() < w.factions().len());
        }
    }
    for (f, p) in w.factions().iter().enumerate() {
        assert_eq!(p.commissioned, p.lost + w.strength(f));
        assert!(p.treasury <= TREASURY_CAP);
        for b in 0..w.factions().len() {
            assert_eq!(w.pact(f, b), w.pact(b, f));
        }
    }
    let mut origins = std::collections::BTreeSet::new();
    for v in w.fleets() {
        assert!(origins.insert(v.from));
        assert!(v.units > 0 && v.launched <= sim.tick() && v.arrives > sim.tick());
        let l = &sim.graph().links()[v.link];
        assert!(!l.separated && ((l.a == v.from && l.b == v.to) || (l.b == v.from && l.a == v.to)));
        let owner = w.territories()[v.to].owner.unwrap();
        assert!(owner == v.faction || w.pact(owner, v.faction).unwrap().stance == Stance::War);
    }
    let t = sim.timeline().unwrap();
    assert_eq!(
        t.survivor_population(sim.graph()) + sim.lost_millions(),
        t.initial_population()
    );
}
#[test]
fn many_seed_wars_preserve_fleet_and_population_ledgers_and_replay() {
    let mut total_battles = 0;
    let mut total_captures = 0;
    for seed in 0..18 {
        let count = if seed == 0 { 2 } else { 16 };
        let mut a =
            Simulation::with_warfare(generate(seed, count).unwrap(), seed, Difficulty::Story);
        let mut b = a.clone();
        for _ in 0..150 {
            ledger(&a);
            let w = a.warfare().unwrap();
            let action = if a.tick() % 7 == 0 {
                w.territories()
                    .iter()
                    .enumerate()
                    .find(|(id, _)| w.recruit_eligibility(a.graph(), AUTHORITY, *id).is_ok())
                    .map(|(id, _)| Intervention::Recruit(id))
            } else if a.tick() % 11 == 0 {
                a.graph().links().iter().enumerate().find_map(|(i, l)| {
                    [(l.a, l.b), (l.b, l.a)].into_iter().find_map(|(id, _)| {
                        let units = w.territories()[id].garrison / 2;
                        w.deploy_eligibility(a.graph(), AUTHORITY, id, i, units)
                            .ok()
                            .map(|_| Intervention::Deploy(id, i, units))
                    })
                })
            } else {
                None
            };
            if let Some(action) = action {
                assert_eq!(a.intervene(action.clone()), b.intervene(action));
            }
            a.step();
            b.step();
            assert!(a == b);
            ledger(&a);
            if a.campaign_finished() {
                break;
            }
        }
        total_battles += a.warfare().unwrap().battles();
        total_captures += a.warfare().unwrap().captures();
        assert!(a.campaign_finished());
    }
    assert!(total_battles > 0 && total_captures > 0);
}
#[test]
fn player_orders_are_atomic_and_recorded() {
    let mut c = Campaign::with_mode(42, 16, Difficulty::Standard, true).unwrap();
    let id = c
        .simulation()
        .warfare()
        .unwrap()
        .territories()
        .iter()
        .position(|t| t.owner == Some(AUTHORITY))
        .unwrap();
    let before = c.clone();
    assert!(c.intervene(Intervention::Recruit(999)).is_err());
    assert!(c.intervene(Intervention::Deploy(id, 999, 10)).is_err());
    assert!(c
        .intervene(Intervention::Diplomacy(AUTHORITY, Stance::War))
        .is_err());
    assert!(c == before);
    c.intervene(Intervention::Recruit(id)).unwrap();
    c.intervene(Intervention::Diplomacy(1, Stance::War))
        .unwrap();
    let (from, link, units) = {
        let sim = c.simulation();
        let w = sim.warfare().unwrap();
        sim.graph()
            .links()
            .iter()
            .enumerate()
            .find_map(|(i, l)| {
                [l.a, l.b].into_iter().find_map(|from| {
                    let units = w.territories()[from].garrison / 2;
                    w.deploy_eligibility(sim.graph(), AUTHORITY, from, i, units)
                        .ok()
                        .map(|_| (from, i, units))
                })
            })
            .unwrap()
    };
    c.intervene(Intervention::Deploy(from, link, units))
        .unwrap();
    assert_eq!(c.decisions().len(), 3);
    let at_zero = c.simulation().clone();
    for _ in 0..45 {
        c.step();
    }
    assert!(c.snapshot_at(0).unwrap() == at_zero);
    let mut restored = Campaign::decode(c.encode().unwrap().as_bytes()).unwrap();
    assert!(restored == c);
    for _ in 0..100 {
        c.step();
        restored.step();
        assert!(restored == c);
    }
    ledger(c.simulation());
}
#[test]
fn branch_inherits_control_without_creating_units() {
    let mut c = Campaign::with_mode(42, 16, Difficulty::Standard, true).unwrap();
    let id = c
        .simulation()
        .graph()
        .universes()
        .iter()
        .find(|u| u.stability >= 700)
        .unwrap()
        .id;
    let old = c.simulation().warfare().unwrap().territories()[id];
    c.intervene(Intervention::Branch(id)).unwrap();
    let w = c.simulation().warfare().unwrap();
    assert_eq!(w.territories()[16].owner, old.owner);
    assert_eq!(w.territories()[16].garrison, old.garrison / 4);
    assert_eq!(
        w.territories()[id].garrison + w.territories()[16].garrison,
        old.garrison
    );
    ledger(c.simulation());
}
#[test]
fn original_campaign_is_unchanged_and_v05_save_upgrades() {
    let c = Campaign::decode(include_bytes!("fixtures/v05-campaign.save")).unwrap();
    assert!(!c.warfare_enabled());
    assert_eq!(c.simulation().tick(), 45);
    assert_eq!(c.decisions().len(), 6);
    assert!(Campaign::decode(c.encode().unwrap().as_bytes()).unwrap() == c);
    let mut legacy = Simulation::with_timelines(generate(42, 16).unwrap(), 42);
    let old = legacy.clone();
    assert_eq!(
        legacy.intervene(Intervention::Recruit(0)),
        Err(ActionError::War(WarError::Disabled))
    );
    assert!(legacy == old);
}

#[test]
fn war_forecast_is_exact_and_non_mutating() {
    let mut c = Campaign::with_mode(42, 16, Difficulty::Standard, true).unwrap();
    for _ in 0..20 {
        c.step();
    }
    let original = c.clone();
    let report = IntelReport::forecast(c.simulation(), 8);
    assert!(c == original);
    let before = c.simulation().warfare().unwrap();
    let mut future = c.simulation().clone();
    for _ in 0..8 {
        future.step();
    }
    let after = future.warfare().unwrap();
    let projected = report.warfare.unwrap();
    assert_eq!(
        projected.additional_battles,
        after.battles() - before.battles()
    );
    assert_eq!(
        projected.additional_captures,
        after.captures() - before.captures()
    );
    assert_eq!(
        projected.authority_territory_delta,
        after.controlled(AUTHORITY) as i64 - before.controlled(AUTHORITY) as i64
    );
    assert_eq!(
        projected.formations_lost,
        after
            .factions()
            .iter()
            .zip(before.factions())
            .map(|(a, b)| a.lost - b.lost)
            .sum::<u64>()
    );
}
#[test]
fn warfare_changes_authoritative_physical_pressure() {
    let g = Graph::new(
        (0..3)
            .map(|id| Universe {
                id,
                name: format!("Test{id}"),
                position: [id as i32 * 100, 0],
                phase: 0,
                drift: 0,
                stability: 1000,
                population_millions: 1000,
                collapsed: false,
            })
            .collect(),
        [(0, 1), (0, 2), (1, 2)]
            .into_iter()
            .map(|(a, b)| Link {
                a,
                b,
                weight: 1000,
                pressure: 100,
                separated: false,
            })
            .collect(),
    )
    .unwrap();
    let mut peaceful = Simulation::with_timelines(g.clone(), 0);
    let mut war = Simulation::with_warfare(g, 0, Difficulty::Standard);
    let w = war.warfare().unwrap();
    let idx = war
        .graph()
        .links()
        .iter()
        .position(|l| {
            [w.territories()[l.a].owner, w.territories()[l.b].owner].contains(&Some(1))
                && [w.territories()[l.a].owner, w.territories()[l.b].owner].contains(&Some(2))
        })
        .unwrap();
    war.step();
    peaceful.step();
    assert!(war.graph().links()[idx].pressure >= peaceful.graph().links()[idx].pressure + 9);
}
