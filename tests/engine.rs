use incursion::*;

fn world(id: usize, stability: u16) -> Universe {
    Universe {
        id,
        name: format!("T-{id}"),
        position: [id as i32, 0],
        phase: 0,
        drift: 0,
        stability,
        population_millions: 100,
        collapsed: stability == 0,
    }
}
fn edge(a: usize, b: usize, pressure: u16) -> Link {
    Link {
        a,
        b,
        weight: 1000,
        pressure,
        separated: false,
    }
}
fn chain(stabilities: &[u16], pressure: u16) -> Graph {
    Graph::new(
        stabilities
            .iter()
            .enumerate()
            .map(|(id, &s)| world(id, s))
            .collect(),
        (1..stabilities.len())
            .map(|i| edge(i - 1, i, pressure))
            .collect(),
    )
    .unwrap()
}

#[test]
fn identical_seeds_and_actions_are_replayable() {
    let mut a = Simulation::new(generate(42, 32).unwrap());
    let mut b = Simulation::new(generate(42, 32).unwrap());
    assert_eq!(a, b);
    assert_ne!(generate(42, 32).unwrap(), generate(43, 32).unwrap());
    for i in 0..150 {
        if i % 9 == 0 {
            assert_eq!(
                a.intervene(Intervention::Stabilise(i % 32)),
                b.intervene(Intervention::Stabilise(i % 32))
            );
        }
        a.step();
        b.step();
        assert_eq!(a, b);
    }
}

#[test]
fn generation_has_connected_unique_weighted_edges() {
    for seed in 0..20 {
        for count in [2, 16, 80] {
            let g = generate(seed, count).unwrap();
            assert!(g.links().len() >= count - 1);
            assert!(g
                .links()
                .windows(2)
                .all(|p| (p[0].a, p[0].b) < (p[1].a, p[1].b)));
            assert!(g
                .universes()
                .iter()
                .all(|u| !g.incident_links(u.id).unwrap().is_empty()));
            assert!(g.links().iter().any(|l| l.stage() >= Stage::Convergence));
        }
    }
    assert_eq!(generate(0, 1), Err(GraphError::Size));
    assert_eq!(generate(0, 257), Err(GraphError::Size));
}

#[test]
fn invalid_graphs_rejected() {
    assert_eq!(
        Graph::new(
            vec![world(0, 900), world(1, 900)],
            vec![edge(0, 1, 0), edge(1, 0, 0)]
        ),
        Err(GraphError::DuplicateLink)
    );
    assert_eq!(
        Graph::new(vec![world(0, 900), world(1, 900)], vec![]),
        Err(GraphError::Disconnected)
    );
    assert_eq!(
        Graph::new(vec![world(0, 900), world(1, 900)], vec![edge(0, 2, 0)]),
        Err(GraphError::InvalidLink)
    );
}

#[test]
fn aligned_phases_accumulate_pressure_and_damage() {
    let mut s = Simulation::new(chain(&[1000, 1000], 280));
    s.step();
    assert_eq!(s.graph().links()[0].stage(), Stage::Anomaly);
    assert!(s.graph().universes()[0].stability < 1000);
    assert!(matches!(
        s.events().front(),
        Some(Event::StageChanged {
            from: Stage::Quiet,
            to: Stage::Anomaly,
            ..
        })
    ));
}

#[test]
fn opposite_phases_dissipate_pressure() {
    let mut b = world(1, 1000);
    b.phase = 500;
    let mut s =
        Simulation::new(Graph::new(vec![world(0, 1000), b], vec![edge(0, 1, 320)]).unwrap());
    s.step();
    assert!(s.graph().links()[0].pressure < 300);
    assert_eq!(s.graph().universes()[0].stability, 1000);
}

#[test]
fn collapse_propagates_in_synchronous_waves_without_double_counting() {
    // First fails under critical edge damage; two neighbours succumb to subsequent shocks.
    let mut s = Simulation::new(chain(&[100, 700, 600], 1000));
    s.step();
    assert_eq!(s.living(), 0);
    let collapsed: Vec<_> = s
        .events()
        .iter()
        .filter_map(|e| match e {
            Event::Collapsed { universe, wave } => Some((*universe, *wave)),
            _ => None,
        })
        .collect();
    assert_eq!(collapsed, vec![(0, 0), (1, 1), (2, 2)]);
    assert_eq!(s.lost_millions(), 300);
    s.step();
    assert_eq!(s.lost_millions(), 300);
    assert_eq!(s.tick(), 1);
}

#[test]
fn separation_blocks_cascade_and_consumes_energy_once() {
    let mut s = Simulation::new(chain(&[100, 700, 600], 1000));
    s.intervene(Intervention::Separate(0)).unwrap();
    assert_eq!(s.energy(), 30);
    let old = s.clone();
    assert_eq!(
        s.intervene(Intervention::Separate(0)),
        Err(ActionError::InactiveTarget)
    );
    assert_eq!(s, old);
    s.step();
    assert_eq!(s.living(), 3);
    assert_eq!(s.graph().links()[0].pressure, 0);
}

#[test]
fn invalid_and_unaffordable_commands_are_atomic() {
    let mut s = Simulation::new(chain(&[600, 700, 800], 900));
    s.intervene(Intervention::Separate(0)).unwrap();
    let old = s.clone();
    assert_eq!(
        s.intervene(Intervention::Separate(1)),
        Err(ActionError::InsufficientEnergy)
    );
    assert_eq!(
        s.intervene(Intervention::Stabilise(99)),
        Err(ActionError::UnknownTarget)
    );
    assert_eq!(s, old);
}

#[test]
fn stress_simulation_respects_bounds_and_population_conservation() {
    for seed in 0..12 {
        let mut s = Simulation::new(generate(seed, 64).unwrap());
        let total: u64 = s
            .graph()
            .universes()
            .iter()
            .map(|u| u64::from(u.population_millions))
            .sum();
        for _ in 0..300 {
            s.step();
            let living: u64 = s
                .graph()
                .universes()
                .iter()
                .filter(|u| !u.collapsed)
                .map(|u| u64::from(u.population_millions))
                .sum();
            assert_eq!(living + s.lost_millions(), total);
            assert!(s.energy() <= ENERGY_CAP);
            assert!(s.events().len() <= 256);
            assert!(s
                .graph()
                .universes()
                .iter()
                .all(|u| u.stability <= MAX_STABILITY && u.collapsed == (u.stability == 0)));
            assert!(s.graph().links().iter().all(|l| l.pressure <= MAX_PRESSURE
                && (!(l.separated
                    || s.graph().universes()[l.a].collapsed
                    || s.graph().universes()[l.b].collapsed)
                    || l.pressure == 0)));
        }
    }
}

#[test]
fn stage_boundaries_are_exact() {
    for (pressure, expected) in [
        (0, Stage::Quiet),
        (299, Stage::Quiet),
        (300, Stage::Anomaly),
        (499, Stage::Anomaly),
        (500, Stage::Contact),
        (699, Stage::Contact),
        (700, Stage::Convergence),
        (899, Stage::Convergence),
        (900, Stage::Critical),
        (1000, Stage::Critical),
    ] {
        assert_eq!(Stage::from_pressure(pressure), expected);
    }
}

#[test]
fn two_collapses_combine_shocks_in_one_wave() {
    let graph = Graph::new(
        vec![world(0, 100), world(1, 1000), world(2, 100)],
        vec![edge(0, 1, 1000), edge(1, 2, 1000)],
    )
    .unwrap();
    let mut sim = Simulation::new(graph);
    sim.step();
    let waves: Vec<_> = sim
        .events()
        .iter()
        .filter_map(|e| match e {
            Event::Collapsed { universe, wave } => Some((*universe, *wave)),
            _ => None,
        })
        .collect();
    assert_eq!(waves, vec![(0, 0), (2, 0), (1, 1)]);
    assert_eq!(sim.lost_millions(), 300);
}

#[test]
fn stabilisation_cannot_revive_or_overfill() {
    let mut sim = Simulation::new(chain(&[0, 950], 0));
    assert_eq!(sim.lost_millions(), 100);
    let before = sim.clone();
    assert_eq!(
        sim.intervene(Intervention::Stabilise(0)),
        Err(ActionError::InactiveTarget)
    );
    assert_eq!(sim, before);
    sim.intervene(Intervention::Stabilise(1)).unwrap();
    assert_eq!(sim.graph().universes()[1].stability, 1000);
    assert_eq!(sim.energy(), 62);
}
