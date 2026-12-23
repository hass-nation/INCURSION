use incursion::*;

#[test]
fn snapshots_restore_same_tick_commands_and_dynamic_graphs() {
    for difficulty in Difficulty::ALL {
        let mut c = Campaign::new(42, 16, difficulty).unwrap();
        let id = c
            .simulation()
            .graph()
            .universes()
            .iter()
            .find(|u| u.stability >= 700)
            .unwrap()
            .id;
        c.intervene(Intervention::Branch(id)).unwrap();
        c.intervene(Intervention::DirectResearch(
            id,
            Technology::ResonanceMapping,
        ))
        .unwrap();
        c.intervene(Intervention::AutoResearch(id)).unwrap();
        let initial = c.simulation().clone();
        assert_eq!(c.decisions().len(), 3);
        let before = c.clone();
        assert!(c.intervene(Intervention::Branch(999)).is_err());
        assert_eq!(c, before);
        for _ in 0..45 {
            if c.simulation().tick() > 0 && c.simulation().tick() % 10 == 0 {
                let _ = c.intervene(Intervention::Stabilise(id));
            }
            c.step();
        }
        assert_eq!(c.snapshot_at(0).unwrap(), initial);
        assert_eq!(
            c.snapshot_at(c.simulation().tick()).unwrap(),
            *c.simulation()
        );
        assert!(c.snapshot_at(c.simulation().tick() + 1).is_err());
        let mut restored = Campaign::decode(c.encode().unwrap().as_bytes()).unwrap();
        assert_eq!(c, restored);
        for _ in 0..150 {
            c.step();
            restored.step();
        }
        assert_eq!(c, restored);
        assert_eq!(c, Campaign::decode(c.encode().unwrap().as_bytes()).unwrap());
        assert!(c.simulation().campaign_finished());
        let terminal = c.clone();
        c.step();
        assert_eq!(c, terminal);
    }
}
#[test]
fn deterministic_save_replacement_and_failed_write() {
    let dir = std::env::temp_dir().join(format!("incursion-persistence-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("campaign.save");
    let mut c = Campaign::new(123, 12, Difficulty::Expert).unwrap();
    c.save(&path).unwrap();
    assert_eq!(Campaign::load(&path).unwrap(), c);
    for _ in 0..20 {
        c.step();
    }
    c.save(&path).unwrap();
    assert_eq!(Campaign::load(&path).unwrap(), c);
    assert!(c.save(&dir).is_err());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn intelligence_matches_independent_execution_without_mutation() {
    let mut c = Campaign::new(42, 16, Difficulty::Standard).unwrap();
    for _ in 0..50 {
        c.step();
    }
    let original = c.clone();
    let report = IntelReport::forecast(c.simulation(), 1000);
    assert_eq!(c, original);
    let mut future = c.simulation().clone();
    let mut min: Vec<_> = future
        .graph()
        .universes()
        .iter()
        .map(|u| u.stability)
        .collect();
    let mut collapsed = vec![None; min.len()];
    for _ in 0..MAX_INTEL_HORIZON {
        future.step();
        for u in future.graph().universes().iter().take(min.len()) {
            min[u.id] = min[u.id].min(u.stability);
            if u.collapsed && collapsed[u.id].is_none() {
                collapsed[u.id] = Some(future.tick());
            }
        }
    }
    assert_eq!(report.projected_tick, future.tick());
    assert_eq!(
        report.projected_loss,
        future.lost_millions() - c.simulation().lost_millions()
    );
    assert_eq!(
        report.projected_entropy,
        Some(future.timeline().unwrap().entropy())
    );
    for r in report.realities {
        assert_eq!(r.minimum_stability, min[r.id]);
        assert_eq!(r.collapse_tick, collapsed[r.id]);
    }
}
#[test]
fn difficulty_changes_actual_simulation_and_standard_is_compatible() {
    let mut story = Campaign::new(42, 16, Difficulty::Story).unwrap();
    let mut standard = Campaign::new(42, 16, Difficulty::Standard).unwrap();
    let mut expert = Campaign::new(42, 16, Difficulty::Expert).unwrap();
    let mut legacy = Simulation::with_timelines(generate(42, 16).unwrap(), 42);
    for _ in 0..10 {
        story.step();
        standard.step();
        expert.step();
        legacy.step();
    }
    assert_eq!(standard.simulation(), &legacy);
    assert!(story.simulation().energy() > standard.simulation().energy());
    assert!(expert.simulation().energy() < standard.simulation().energy());
    assert!(
        story.simulation().timeline().unwrap().entropy()
            < expert.simulation().timeline().unwrap().entropy()
    );
}
#[test]
fn genealogy_exposes_birth_lineage_and_unknown_ids() {
    let mut c = Campaign::new(42, 16, Difficulty::Standard).unwrap();
    let id = c
        .simulation()
        .graph()
        .universes()
        .iter()
        .find(|u| u.stability >= 700)
        .unwrap()
        .id;
    c.intervene(Intervention::Branch(id)).unwrap();
    let t = c.simulation().timeline().unwrap();
    assert_eq!(t.ancestry(16), Some(vec![id, 16]));
    assert_eq!(t.children(id), Some(vec![16]));
    assert_eq!(t.successor_chain(16), Some(vec![16]));
    assert_eq!(t.ancestry(999), None);
    assert_eq!(t.children(999), None);
    assert_eq!(t.successor_chain(999), None);
}
