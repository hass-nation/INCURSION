use incursion::*;

fn campaign(s: Scenario) -> Campaign {
    Campaign::with_scenario(42, 16, Difficulty::Standard, s == Scenario::ColdWar, s).unwrap()
}
#[test]
fn academy_is_playable_and_rewards_once() {
    let mut c = campaign(Scenario::Academy);
    let first = c
        .simulation()
        .story()
        .unwrap()
        .active_mission()
        .unwrap()
        .clone();
    let Goal::Lesson(Lesson::Stabilise(world)) = first.goal else {
        panic!("first lesson")
    };
    let before = c.clone();
    assert!(c.intervene(Intervention::Stabilise(999)).is_err());
    assert!(c == before);
    c.intervene(Intervention::Stabilise(world)).unwrap();
    assert_eq!(c.simulation().energy(), 90 - 28 + 20);
    assert_eq!(c.simulation().story().unwrap().completed(), 1);
    let Goal::Lesson(Lesson::Mediate(link)) = c
        .simulation()
        .story()
        .unwrap()
        .active_mission()
        .unwrap()
        .goal
    else {
        panic!("second lesson")
    };
    c.intervene(Intervention::Mediate(link)).unwrap();
    let Goal::Lesson(Lesson::Fund(world)) = c
        .simulation()
        .story()
        .unwrap()
        .active_mission()
        .unwrap()
        .goal
    else {
        panic!("third lesson")
    };
    c.intervene(Intervention::FundResearch(world)).unwrap();
    assert_eq!(c.simulation().story().unwrap().completed(), 3);
    for _ in 0..5 {
        c.step();
    }
    assert_eq!(c.simulation().story().unwrap().completed(), 4);
    assert!(c.simulation().story().unwrap().active_mission().is_none());
    assert!(c.simulation().story().unwrap().crises().is_empty());
    assert!(Campaign::decode(c.encode().unwrap().as_bytes()).unwrap() == c);
    assert_eq!(c.snapshot_at(0).unwrap().story().unwrap().completed(), 3);
}
#[test]
fn dilemma_changes_actual_state_and_is_transactional() {
    let mut c = campaign(Scenario::Fracture);
    for _ in 0..12 {
        c.step();
    }
    let crisis = c
        .simulation()
        .story()
        .unwrap()
        .pending_crisis()
        .unwrap()
        .clone();
    let mut protect = c.clone();
    let mut exploit = c.clone();
    let before = c.clone();
    assert!(c
        .intervene(Intervention::ResolveCrisis(999, CrisisChoice::Protect))
        .is_err());
    assert!(c == before);
    let energy = c.simulation().energy();
    let pressure = c.simulation().graph().links()[crisis.link].pressure;
    let stability = c.simulation().graph().universes()[crisis.world].stability;
    let (relief, repair, surge, harm) = crisis.kind.effects();
    protect
        .intervene(Intervention::ResolveCrisis(
            crisis.id,
            CrisisChoice::Protect,
        ))
        .unwrap();
    exploit
        .intervene(Intervention::ResolveCrisis(
            crisis.id,
            CrisisChoice::Exploit,
        ))
        .unwrap();
    assert_eq!(
        protect.simulation().graph().links()[crisis.link].pressure,
        pressure.saturating_sub(relief)
    );
    assert_eq!(
        exploit.simulation().graph().links()[crisis.link].pressure,
        (pressure + surge).min(1000)
    );
    assert_eq!(
        protect.simulation().graph().universes()[crisis.world].stability,
        (stability + repair).min(1000)
    );
    assert_eq!(
        exploit.simulation().graph().universes()[crisis.world].stability,
        stability.saturating_sub(harm).max(1)
    );
    // A protective response can simultaneously satisfy a mission and award energy.
    assert!(protect.simulation().energy() >= energy - crisis.kind.cost());
    assert!(exploit.simulation().energy() > energy || energy > 130);
    let s = protect.simulation().story().unwrap();
    assert_eq!(s.solidarity(), 2);
    assert_eq!(s.pressure_bias(crisis.link, 13), -8);
    assert_eq!(
        exploit
            .simulation()
            .story()
            .unwrap()
            .pressure_bias(crisis.link, 13),
        12
    );
    let old = protect.clone();
    assert!(protect
        .intervene(Intervention::ResolveCrisis(
            crisis.id,
            CrisisChoice::Exploit
        ))
        .is_err());
    assert!(old == protect);
    for x in [&mut protect, &mut exploit] {
        let saved = Campaign::decode(x.encode().unwrap().as_bytes()).unwrap();
        assert!(saved == *x);
        assert!(x.snapshot_at(12).unwrap() == *x.simulation());
    }
    for _ in 0..10 {
        protect.step();
        exploit.step();
    }
    assert!(protect.simulation() != exploit.simulation());
}
#[test]
fn scenario_compatibility_and_real_legacy_fixture() {
    assert!(
        Campaign::with_scenario(42, 16, Difficulty::Standard, false, Scenario::ColdWar).is_err()
    );
    assert!(
        Campaign::with_scenario(42, 16, Difficulty::Standard, true, Scenario::Academy).is_err()
    );
    let mut old = Campaign::decode(include_bytes!("fixtures/v06-warfare.save")).unwrap();
    assert!(old.warfare_enabled());
    assert_eq!(old.scenario(), Scenario::Sandbox);
    assert!(old.simulation().story().is_none());
    assert_eq!(old.simulation().tick(), 20);
    assert!(old
        .intervene(Intervention::ResolveCrisis(0, CrisisChoice::Protect))
        .is_err());
    assert!(Campaign::decode(old.encode().unwrap().as_bytes()).unwrap() == old);
}
#[test]
fn story_replay_invariants_across_scenarios_and_seeds() {
    for scenario in [Scenario::Fracture, Scenario::Exodus, Scenario::ColdWar] {
        for seed in 0..8 {
            let mut c = Campaign::with_scenario(
                seed,
                16,
                Difficulty::Story,
                scenario == Scenario::ColdWar,
                scenario,
            )
            .unwrap();
            for _ in 0..150 {
                let sim = c.simulation();
                let story = sim.story().unwrap();
                assert!(story.missions().len() <= 4 && story.crises().len() <= 4);
                assert_eq!(
                    sim.timeline().unwrap().survivor_population(sim.graph()) + sim.lost_millions(),
                    sim.timeline().unwrap().initial_population()
                );
                if let Some(crisis) = story.pending_crisis() {
                    let id = crisis.id;
                    if seed % 3 != 0 {
                        let _ = c.intervene(Intervention::ResolveCrisis(
                            id,
                            if seed % 2 == 0 {
                                CrisisChoice::Protect
                            } else {
                                CrisisChoice::Exploit
                            },
                        ));
                    }
                }
                c.step();
                if c.simulation().campaign_finished() {
                    break;
                }
            }
            assert!(c.simulation().campaign_finished());
            let s = c.simulation().story().unwrap();
            assert!(s.ending().is_some());
            assert!(s.active_mission().is_none());
            assert!(s.pending_crisis().is_none());
            assert!(Campaign::decode(c.encode().unwrap().as_bytes()).unwrap() == c);
            assert!(c.snapshot_at(c.simulation().tick()).unwrap() == *c.simulation());
        }
    }
}
#[test]
fn story_forecast_does_not_mutate_authority() {
    let mut c = campaign(Scenario::Exodus);
    for _ in 0..10 {
        c.step();
    }
    let before = c.clone();
    let intel = IntelReport::forecast(c.simulation(), 12);
    assert!(c == before);
    let mut future = c.simulation().clone();
    for _ in 0..12 {
        future.step();
    }
    assert_eq!(intel.projected_tick, future.tick());
    assert!(future.story().unwrap().crises().len() >= 1);
    assert_eq!(
        intel.projected_loss,
        future.lost_millions() - c.simulation().lost_millions()
    );
}
