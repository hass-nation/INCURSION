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
    for action in candidates {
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
        println!("incursion-cli [seed] [ticks] [observe|defend]");
        return Ok(());
    }
    let seed = args.first().map(|a| a.parse()).transpose()?.unwrap_or(42);
    let ticks: u64 = args.get(1).map(|a| a.parse()).transpose()?.unwrap_or(100);
    let defensive = match args.get(2).map(String::as_str).unwrap_or("observe") {
        "observe" => false,
        "defend" => true,
        _ => return Err("expected observe or defend".into()),
    };
    let mut sim = Simulation::new(generate(seed, 16)?);
    println!(
        "INCURSION | seed {seed} | mode {}",
        if defensive { "defend" } else { "observe" }
    );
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
    Ok(())
}
