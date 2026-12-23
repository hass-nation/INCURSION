#[path = "cli/production.rs"]
mod production;
use incursion::{
    generate, BalanceProfile, Campaign, CrisisChoice, Difficulty, Goal, IntelReport, Intervention,
    Lesson, Scenario, Simulation, Stage, Stance, AUTHORITY,
};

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
    // Campaign objectives reward population, not duplicating timeline count.
    if let Some(t) = future.timeline() {
        let survivors = t.survivor_population(future.graph()) as i64;
        let living = future.living().max(1) as i64;
        let outcome = match t.status() {
            incursion::CampaignStatus::Victory => 2_000_000,
            incursion::CampaignStatus::Defeat(_) => -2_000_000,
            _ => 0,
        };
        let strategic = future.warfare().map_or(0, |w| {
            w.controlled(AUTHORITY) as i64 * 500 + w.strength(AUTHORITY) as i64 * 3
        });
        let story = future.story().map_or(0, |s| {
            s.completed() as i64 * 3500 + i64::from(s.solidarity()) * 500
        });
        return story + strategic + survivors * 100 + stability / living * 20
            - i64::from(t.entropy()) * 100
            - t.critical_links(future.graph()) as i64 * 2000
            + i64::from(future.energy()) * 40
            + outcome;
    }
    // Prefer preserving population, then healthy realities, while retaining intervention capacity.
    -(future.lost_millions() as i64) * 100
        + future.living() as i64 * 2500
        + stability
        + i64::from(future.energy()) * 30
}

fn choose_action(sim: &Simulation) -> Option<Intervention> {
    if let Some(m) = sim.story().and_then(|s| s.active_mission()) {
        if let Goal::Lesson(lesson) = m.goal {
            let action = match lesson {
                Lesson::Stabilise(i) => Some(Intervention::Stabilise(i)),
                Lesson::Mediate(i) => Some(Intervention::Mediate(i)),
                Lesson::Fund(i) => Some(Intervention::FundResearch(i)),
                Lesson::Advance(_) => None,
            };
            return action.filter(|a| sim.clone().intervene(a.clone()).is_ok());
        }
    }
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
    let timeline_candidates = sim.timeline().into_iter().flat_map(|t| {
        let graph = sim.graph();
        let purge = graph
            .universes()
            .iter()
            .filter(|u| !u.collapsed)
            .max_by_key(|u| (t.records()[u.id].scar, std::cmp::Reverse(u.id)))
            .filter(|u| t.entropy() > 100 || t.records()[u.id].scar > 0)
            .map(|u| Intervention::PurgeEntropy(u.id));
        let merge = graph
            .links()
            .iter()
            .enumerate()
            .flat_map(|(idx, l)| [(l.a, idx), (l.b, idx)])
            .filter(|&(id, idx)| {
                t.merge_eligibility(
                    graph,
                    sim.civilisations().unwrap(),
                    sim.research().unwrap(),
                    id,
                    idx,
                )
                .is_ok()
            })
            .map(|(id, idx)| Intervention::Merge(id, idx));
        let branch = graph
            .universes()
            .iter()
            .filter(|u| t.branch_eligibility(graph, u.id, sim.tick()).is_ok())
            .max_by_key(|u| (u.stability, std::cmp::Reverse(u.id)))
            .map(|u| Intervention::Branch(u.id));
        purge.into_iter().chain(merge).chain(branch)
    });
    let mut war_candidates = Vec::new();
    if let Some(w) = sim.warfare() {
        for (id, t) in w.territories().iter().enumerate() {
            if t.owner != Some(AUTHORITY) {
                continue;
            }
            if w.recruit_eligibility(sim.graph(), AUTHORITY, id).is_ok() {
                war_candidates.push(Intervention::Recruit(id));
            }
            let units = t.garrison.saturating_sub(12);
            if units >= 12 {
                for &link in sim.graph().incident_links(id).unwrap() {
                    if w.deploy_eligibility(sim.graph(), AUTHORITY, id, link, units)
                        .is_ok()
                    {
                        war_candidates.push(Intervention::Deploy(id, link, units));
                    }
                }
            }
        }
        for f in 1..w.factions().len() {
            for stance in [Stance::Peace, Stance::Alliance, Stance::War] {
                if w.diplomacy_eligibility(AUTHORITY, f, stance, sim.tick())
                    .is_ok()
                {
                    war_candidates.push(Intervention::Diplomacy(f, stance));
                }
            }
        }
    }
    let story_candidates = sim
        .story()
        .and_then(|s| s.pending_crisis())
        .into_iter()
        .flat_map(|c| {
            [
                Intervention::ResolveCrisis(c.id, CrisisChoice::Protect),
                Intervention::ResolveCrisis(c.id, CrisisChoice::Exploit),
            ]
        });
    for action in candidates
        .chain(civic_candidates)
        .chain(research_candidates)
        .chain(timeline_candidates)
        .chain(war_candidates)
        .chain(story_candidates)
        .chain(incursion::advisor::infrastructure_candidates(sim))
        .chain(incursion::advisor::exploration_candidates(sim))
        .chain(
            sim.chronicle()
                .and_then(|c| c.pending())
                .into_iter()
                .flat_map(|i| {
                    [
                        Intervention::ResolveIncident(i.id, CrisisChoice::Protect),
                        Intervention::ResolveIncident(i.id, CrisisChoice::Exploit),
                    ]
                }),
        )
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
    choice
}

fn defend(sim: &mut Simulation) {
    if let Some(action) = choose_action(sim) {
        let _ = sim.intervene(action);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("audit") => return production::audit_command(&args),
        Some("slots") => return production::slots_command(&args),
        Some("stats") => return production::stats_command(&args),
        Some("advise") => return production::advise_command(&args),
        Some("--version") => {
            println!("INCURSION {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        _ => {}
    }
    if matches!(
        args.first().map(String::as_str),
        Some(
            "record"
                | "record-war"
                | "story"
                | "alpha"
                | "chronicles"
                | "infrastructure"
                | "exploration"
                | "resume"
                | "replay"
                | "inspect"
                | "order"
        )
    ) {
        return campaign_command(&args);
    }
    if args.iter().any(|a| a == "--help") || args.len() > 3 {
        println!(
            "incursion-cli [seed] [ticks] [observe|defend|civilisations|council|frontier|director|timeline|campaign|warfare|warfront]"
        );
        println!("story / alpha / chronicles / infrastructure / exploration <scenario> <seed> <count> <difficulty> <ticks> <file> [auto|observe|triage|advisor]\nrecord / record-war <seed> <count> <difficulty> <ticks> <file> [auto|observe]\nresume <file> <ticks> [auto|observe]\nreplay <file> <tick>\ninspect <file> [universe-id]\norder <file> recruit <world> | deploy <world> <link> <units> | diplomacy <faction> <peace|alliance|war> | crisis <id> <protect|exploit> | incident <id> <protect|exploit> | stabilise <world> | mediate <link> | fund <world> | build/upgrade/repair-installation/cancel-construction <world> <anchor|bastion|laboratory|relay> | scout/colonise/excavate <world> <signal>");
        println!("audit <first-seed> <seed-count> <worlds> <workers> <csv-file> [classic|alpha|chronicles|infrastructure|exploration]\nadvise <save-file>\nslots list | import/export/recover <slot> <file>\nstats <save-file>");
        return Ok(());
    }
    let seed = args.first().map(|a| a.parse()).transpose()?.unwrap_or(42);
    let ticks: u64 = args.get(1).map(|a| a.parse()).transpose()?.unwrap_or(100);
    let mode = args.get(2).map(String::as_str).unwrap_or("observe");
    let (defensive, civic, research, timeline) = match mode {
        "observe" => (false, false, false, false),
        "defend" => (true, false, false, false),
        "civilisations" => (false, true, false, false),
        "council" => (true, true, false, false),
        "frontier" => (false, true, true, false),
        "director" => (true, true, true, false),
        "timeline"=>(false,true,true,true),
        "campaign" | "warfront"=>(true,true,true,true),
        "warfare"=>(false,true,true,true),
        _ => {
            return Err(
                "expected observe, defend, civilisations, council, frontier, director, timeline, campaign, warfare or warfront".into(),
            )
        }
    };
    let graph = generate(seed, 16)?;
    let mut sim = if matches!(mode, "warfare" | "warfront") {
        Simulation::with_warfare(graph, seed, Difficulty::Standard)
    } else if timeline {
        Simulation::with_timelines(graph, seed)
    } else if research {
        Simulation::with_research(graph)
    } else if civic {
        Simulation::with_civilisations(graph)
    } else {
        Simulation::new(graph)
    };
    println!("INCURSION | seed {seed} | mode {mode}");
    for _ in 0..ticks {
        if sim.living() == 0 || sim.campaign_finished() {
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
            if sim
                .timeline()
                .is_some_and(|t| matches!(t.records()[u.id].fate, incursion::Fate::Merged { .. }))
            {
                "MERGED"
            } else if u.collapsed {
                "COLLAPSED"
            } else {
                "LIVE"
            }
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
    if let Some(t) = sim.timeline() {
        println!("Timeline: {:?} | tick {} | entropy {} | {} branches | {} merges | {} crises | survivors {} / {} million | {} critical links", t.status(),sim.tick(),t.entropy(),t.branches(),t.mergers(),t.crises(),t.survivor_population(sim.graph()),t.initial_population(),t.critical_links(sim.graph()));
    }
    war_report(&sim);
    Ok(())
}

fn advance_campaign(
    c: &mut Campaign,
    ticks: u64,
    policy: Option<&String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let policy = policy.map(String::as_str).unwrap_or("observe");
    if !matches!(policy, "auto" | "observe" | "triage" | "advisor") {
        return Err("expected auto, observe, triage or advisor".into());
    }
    for _ in 0..ticks.min(c.difficulty().rules().ticks) {
        if c.simulation().campaign_finished() {
            break;
        }
        match policy {
            "auto" => {
                if let Some(action) = choose_action(c.simulation()) {
                    c.intervene(action).map_err(|e| format!("{e:?}"))?;
                }
            }
            "triage" => {
                for action in incursion::audit::triage(c.simulation()) {
                    if c.intervene(action).is_ok() {
                        break;
                    }
                }
            }
            "advisor" => {
                if let Some(r) = incursion::advisor::advise(c.simulation()) {
                    c.intervene(r.action).map_err(|e| format!("{e:?}"))?;
                }
            }
            _ => {}
        }
        c.step();
    }
    Ok(())
}
fn war_report(sim: &Simulation) {
    if let Some(w) = sim.warfare() {
        println!(
            "Warfare: {} battles | {} captures | {} fleets in transit",
            w.battles(),
            w.captures(),
            w.fleets().len()
        );
        for (f, power) in w.factions().iter().enumerate() {
            println!("Faction {f}: {} | {} territories | {} fleet units | treasury {} | commissioned {} | lost {}",power.name,w.controlled(f),w.strength(f),power.treasury,power.commissioned,power.lost);
            for other in f + 1..w.factions().len() {
                println!(
                    "  Treaty {f}-{other}: {:?}",
                    w.pact(f, other).unwrap().stance
                );
            }
        }
        for fleet in w.fleets().iter().take(10) {
            println!(
                "  Fleet #{} faction {}: {} -> {} / {} units / ETA {}",
                fleet.id, fleet.faction, fleet.from, fleet.to, fleet.units, fleet.arrives
            );
        }
        for (id, world) in w.territories().iter().enumerate() {
            if let Some(f) = world.owner {
                println!("  Reality #{id}: faction {f} | {} garrison", world.garrison);
            }
        }
    }
}
fn story_report(sim: &Simulation) {
    if let Some(s) = sim.story() {
        println!(
            "Scenario: {} | {} | solidarity {} | missions {}/4 | ending {:?}",
            s.scenario().name(),
            s.scenario().briefing(),
            s.solidarity(),
            s.completed(),
            s.ending()
        );
        if let Some(ending) = s.ending() {
            println!("{}", ending.epilogue());
        }
        for m in s.missions() {
            println!(
                "Mission #{}: {} — {} | due {} | {:?}",
                m.id,
                s.scenario().chapter(m.id),
                m.goal,
                m.deadline,
                m.state
            );
        }
        for c in s.crises() {
            println!("Crisis #{}: {} | reality #{} / link #{} | due {} | {:?} | protect {} energy / exploit +20",c.id,c.kind.name(),c.world,c.link,c.deadline,c.state,c.kind.cost());
            if c.state == incursion::CrisisState::Pending {
                let (relief, repair, surge, harm) = c.kind.effects();
                println!("  {} Protect: -{relief} pressure, +{repair} stability; exploit: +{surge} pressure, -{harm} stability.",c.kind.dilemma());
            }
        }
    }
}
fn report(sim: &Simulation) {
    let r = IntelReport::forecast(sim, 8);
    println!("Tick {} | living {} | energy {} | lost {}M | forecast through tick {}: +{}M lost, entropy {:?}",
        sim.tick(), sim.living(), sim.energy(), sim.lost_millions(), r.projected_tick, r.projected_loss, r.projected_entropy);
    if let Some(w) = &r.warfare {
        println!("War forecast: {} battles | {} captures | Authority territory {:+} | {} formations lost",w.additional_battles,w.additional_captures,w.authority_territory_delta,w.formations_lost);
    }
    for risk in r.realities.iter().take(8) {
        println!("Reality {} | stability {} -> minimum {} | pressure {} | critical links {} | collapse {:?}",
            risk.id,risk.stability,risk.minimum_stability,risk.max_pressure,risk.critical_links,risk.collapse_tick);
    }
    war_report(sim);
    story_report(sim);
    if let Some(e) = sim.exploration() {
        println!("Exploration: {:?}", e.ledger());
        for s in e.signals() {
            println!(
                "Signal #{} sector {} strength {}: {:?} {}",
                s.id,
                s.bearing,
                s.strength,
                s.state,
                s.survey().map(|v| format!("{v:?}")).unwrap_or_default()
            );
        }
    }
    if let Some(i) = sim.infrastructure() {
        let ledger = i.ledger();
        println!("Infrastructure: {} queued / {} completed / {} cancelled / {} destroyed / {} supply delivered",ledger.queued,ledger.completed,ledger.cancelled,ledger.destroyed,ledger.delivered);
        println!(
            "Build spending: {} energy / {} supplies / {} credits; upkeep {} credits",
            ledger.construction_energy,
            ledger.construction_supplies,
            ledger.construction_credits,
            ledger.upkeep_credits
        );
    }
    if let Some(c) = sim.chronicle() {
        println!(
            "Chronicles: {} identities, {} incidents",
            c.identities().len(),
            c.incidents().len()
        );
        for i in c.incidents() {
            println!(
                "Incident #{}: {} | world #{} / link #{} | due {} | {:?}",
                i.id,
                i.kind.name(),
                i.world,
                i.link,
                i.deadline,
                i.state
            );
            if i.state == incursion::IncidentState::Pending {
                let (relief, surge, down, up) = i.kind.effects();
                println!("  {} Protect {} energy: -{relief} pressure, -{down}/tick for 8 ticks; exploit +20 energy: +{surge} pressure, +{up}/tick for 8 ticks.",i.kind.dilemma(),i.kind.cost());
                println!("  {}", i.kind.extra_effects());
            }
        }
    }
}
fn campaign_command(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    match (args[0].as_str(), args.len()) {
        ("story" | "alpha" | "chronicles" | "infrastructure" | "exploration", 7 | 8) => {
            let scenario: Scenario = args[1].parse()?;
            let mut c = Campaign::with_profile(
                args[2].parse()?,
                args[3].parse()?,
                args[4].parse()?,
                scenario == Scenario::ColdWar,
                scenario,
                match args[0].as_str() {
                    "chronicles" => BalanceProfile::Chronicles,
                    "infrastructure" => BalanceProfile::Infrastructure,
                    "exploration" => BalanceProfile::Exploration,
                    "alpha" => BalanceProfile::Alpha,
                    _ => BalanceProfile::Classic,
                },
            )?;
            advance_campaign(&mut c, args[5].parse()?, args.get(7))?;
            c.save(&args[6])?;
            report(c.simulation());
        }
        ("record" | "record-war", 6 | 7) => {
            let mut c = Campaign::with_mode(
                args[1].parse()?,
                args[2].parse()?,
                args[3].parse()?,
                args[0] == "record-war",
            )?;
            advance_campaign(&mut c, args[4].parse()?, args.get(6))?;
            c.save(&args[5])?;
            println!(
                "Saved {} decisions; fingerprint {:016x}",
                c.decisions().len(),
                c.fingerprint()
            );
            report(c.simulation());
        }
        ("order", 4 | 5 | 6) => {
            let action = match (args[2].as_str(), args.len()) {
                ("recruit", 4) => Intervention::Recruit(args[3].parse()?),
                ("stabilise", 4) => Intervention::Stabilise(args[3].parse()?),
                ("aid", 4) => Intervention::Aid(args[3].parse()?),
                ("mediate", 4) => Intervention::Mediate(args[3].parse()?),
                ("fund", 4) => Intervention::FundResearch(args[3].parse()?),
                ("scout" | "colonise" | "excavate", 5) => Intervention::Explore(
                    args[3].parse()?,
                    args[4].parse()?,
                    match args[2].as_str() {
                        "scout" => incursion::ExplorationMission::Scout,
                        "colonise" => incursion::ExplorationMission::Colonise,
                        _ => incursion::ExplorationMission::Excavate,
                    },
                ),
                ("build", 5) => Intervention::Build(args[3].parse()?, args[4].parse()?),
                ("upgrade", 5) => Intervention::Upgrade(args[3].parse()?, args[4].parse()?),
                ("repair-installation", 5) => {
                    Intervention::RepairInstallation(args[3].parse()?, args[4].parse()?)
                }
                ("cancel-construction", 5) => {
                    Intervention::CancelConstruction(args[3].parse()?, args[4].parse()?)
                }
                ("incident", 5) => {
                    Intervention::ResolveIncident(args[3].parse()?, args[4].parse()?)
                }
                ("crisis", 5) => Intervention::ResolveCrisis(args[3].parse()?, args[4].parse()?),
                ("deploy", 6) => {
                    Intervention::Deploy(args[3].parse()?, args[4].parse()?, args[5].parse()?)
                }
                ("diplomacy", 5) => Intervention::Diplomacy(args[3].parse()?, args[4].parse()?),
                _ => return Err("invalid order; use --help".into()),
            };
            let mut c = Campaign::load(&args[1])?;
            c.intervene(action).map_err(|e| format!("{e:?}"))?;
            c.save(&args[1])?;
            report(c.simulation());
        }
        ("resume", 3 | 4) => {
            let mut c = Campaign::load(&args[1])?;
            advance_campaign(&mut c, args[2].parse()?, args.get(3))?;
            c.save(&args[1])?;
            println!(
                "Saved {} decisions; fingerprint {:016x}",
                c.decisions().len(),
                c.fingerprint()
            );
            report(c.simulation());
        }
        ("replay", 3) => {
            let c = Campaign::load(&args[1])?;
            report(&c.snapshot_at(args[2].parse()?)?);
        }
        ("inspect", 2 | 3) => {
            let c = Campaign::load(&args[1])?;
            println!(
                "Seed {} | {} | {} decisions | fingerprint {:016x}",
                c.seed(),
                c.difficulty().name(),
                c.decisions().len(),
                c.fingerprint()
            );
            report(c.simulation());
            if let Some(id) = args.get(2) {
                let id = id.parse()?;
                let t = c.simulation().timeline().unwrap();
                println!(
                    "Ancestry: {:?} | children: {:?} | successors: {:?}",
                    t.ancestry(id).ok_or("unknown reality")?,
                    t.children(id).unwrap(),
                    t.successor_chain(id).unwrap()
                );
                if let Some(i) = c.simulation().infrastructure() {
                    let site = &i.sites()[id];
                    for k in incursion::InstallationKind::ALL {
                        println!(
                            "{}: {:?} | {}",
                            k.name(),
                            site.installation(k),
                            k.description()
                        );
                    }
                    for p in site.queue() {
                        println!(
                            "Queued {} L{}: {} ticks remaining",
                            p.kind.name(),
                            p.target_level,
                            p.remaining
                        );
                    }
                }
                if let Some(identity) = c
                    .simulation()
                    .chronicle()
                    .and_then(|x| x.identities().get(id))
                {
                    println!(
                        "{} | {} | cycle {} | signature {:016x}\n{}\nResearch affinity: {}",
                        identity.name,
                        identity.culture.name(),
                        identity.founding_cycle,
                        identity.signature,
                        identity.culture.history(),
                        identity
                            .culture
                            .affinity()
                            .iter()
                            .map(|t| t.name())
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                    println!(
                        "Specialisation: {} {}/{} | {}",
                        identity.culture.specialisation(),
                        identity.specialisation_progress,
                        incursion::SPECIALISATION_COST,
                        identity.culture.specialisation_effect()
                    );
                }
            }
        }
        _ => return Err("invalid campaign command arguments; use --help".into()),
    }
    Ok(())
}
