use incursion::{generate, Intervention, Simulation, Stage};

fn forecast(sim: &Simulation) -> i64 {
    let mut future = sim.clone();
    for _ in 0..20 {
        future.step();
    }
    let stability: i64 = future
        .graph()
        .universes()
        .iter()
        .map(|u| i64::from(u.stability))
        .sum();
    // Prefer preserving population, then healthy realities, while retaining intervention capacity.
    -(future.lost_millions() as i64) * 100
        + future.living() as i64 * 2500
        + stability
        + i64::from(future.energy()) * 30
}

fn defend(sim: &mut Simulation) {
    let mut best = forecast(sim);
    let mut choice = None;
    let candidates = sim
        .graph()
        .links()
        .iter()
        .enumerate()
        .filter(|(_, l)| l.stage() >= Stage::Anomaly)
        .map(|(i, _)| Intervention::Separate(i))
        .chain(
            sim.graph()
                .universes()
                .iter()
                .filter(|u| !u.collapsed && u.stability < 800)
                .map(|u| Intervention::Stabilise(u.id)),
        );
    let civic_candidates = sim.civilisations().into_iter().flat_map(|c| {
        c.societies()
            .iter()
            .enumerate()
            .filter(|(i, s)| {
                !sim.graph().universes()[*i].collapsed && (s.supplies < 100 || s.cohesion < 400)
            })
            .map(|(i, _)| Intervention::Aid(i))
            .chain(
                c.diplomacy()
                    .iter()
                    .enumerate()
                    .filter(|(i, d)| {
                        sim.graph().links()[*i].pressure >= 300
                            && d.relation != incursion::Relation::Accord
                    })
                    .map(|(i, _)| Intervention::Mediate(i)),
            )
    });
    let research_candidates = sim.research().into_iter().flat_map(|r| {
        r.labs()
            .iter()
            .enumerate()
            .filter(|(i, l)| {
                !sim.graph().universes()[*i].collapsed
                    && l.completed() < incursion::TECH_COUNT
                    && l.insight < 30
            })
            .map(|(i, _)| Intervention::FundResearch(i))
            .chain(r.labs().iter().enumerate().filter_map(|(i, _)| {
                let c = sim.civilisations()?;
                sim.graph()
                    .incident_links(i)?
                    .iter()
                    .copied()
                    .filter(|&link| {
                        r.expedition_eligibility(sim.graph(), c, i, link, sim.tick())
                            .is_ok()
                    })
                    .min_by_key(|&link| (sim.graph().links()[link].pressure, link))
                    .map(|link| Intervention::LaunchExpedition(i, link))
            }))
    });
    for action in candidates
        .chain(civic_candidates)
        .chain(research_candidates)
    {
        let mut trial = sim.clone();
        if trial.intervene(action.clone()).is_ok() {
            let score = forecast(&trial);
            if score > best {
                best = score;
                choice = Some(action);
            }
        }
    }
    if let Some(action) = choice {
        let _ = sim.intervene(action);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help") || args.len() > 3 {
        println!(
            "incursion-cli [seed] [ticks] [observe|defend|civilisations|council|frontier|director]"
        );
        return Ok(());
    }
    let seed = args.first().map(|a| a.parse()).transpose()?.unwrap_or(42);
    let ticks: u64 = args.get(1).map(|a| a.parse()).transpose()?.unwrap_or(100);
    let mode = args.get(2).map(String::as_str).unwrap_or("observe");
    let (defensive, civic, research) = match mode {
        "observe" => (false, false, false),
        "defend" => (true, false, false),
        "civilisations" => (false, true, false),
        "council" => (true, true, false),
        "frontier" => (false, true, true),
        "director" => (true, true, true),
        _ => {
            return Err(
                "expected observe, defend, civilisations, council, frontier or director".into(),
            )
        }
    };
    let graph = generate(seed, 16)?;
    let mut sim = if research {
        Simulation::with_research(graph)
    } else if civic {
        Simulation::with_civilisations(graph)
    } else {
        Simulation::new(graph)
    };
    println!("INCURSION | seed {seed} | mode {mode}");
    for _ in 0..ticks {
        if sim.living() == 0 {
            break;
        }
        if defensive {
            defend(&mut sim);
        }
        sim.step();
        if sim.tick() % 10 == 0 {
            println!(
                "tick {:4} | living {:2} | incursions {:2} | energy {:3} | loss {} million",
                sim.tick(),
                sim.living(),
                sim.active_incursions(),
                sim.energy(),
                sim.lost_millions()
            );
        }
    }
    println!(
        "Final: {} living, {} lost million",
        sim.living(),
        sim.lost_millions()
    );
    for u in sim.graph().universes() {
        println!(
            "{:12} {:4}/1000 {}",
            u.name,
            u.stability,
            if u.collapsed { "COLLAPSED" } else { "LIVE" }
        );
    }
    if let Some(c) = sim.civilisations() {
        let repairs: u64 = c.societies().iter().map(|s| s.repairs).sum();
        let treaties = c
            .diplomacy()
            .iter()
            .filter(|d| d.relation == incursion::Relation::Accord)
            .count();
        let joint: u64 = c.diplomacy().iter().map(|d| d.joint_repairs).sum();
        println!("Civilisations: {repairs} local repairs | {joint} joint repairs | {treaties} active accords | {} migrated million | {} supplies traded", c.total_migrated(), c.total_traded());
    }
    if let Some(r) = sim.research() {
        let discoveries: usize = r.labs().iter().map(|l| l.completed()).sum();
        let relics: u32 = r.labs().iter().map(|l| l.relics).sum();
        let null = r
            .labs()
            .iter()
            .filter(|l| l.knows(incursion::Technology::NullLattice))
            .count();
        println!("Research: {discoveries} discoveries | {relics} relics | {null} null lattices | {} surveys | {} failed | {} cancelled",r.successful_expeditions(),r.failed_expeditions(),r.cancelled_expeditions());
    }
    Ok(())
}
