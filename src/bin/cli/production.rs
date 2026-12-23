use incursion::{
    audit::{self, Aggregate, AuditConfig, CampaignSummary, Policy},
    save_store::{SaveStore, Slot, SlotState},
    BalanceProfile, Campaign, Difficulty, Scenario,
};
use std::{fs::File, io::BufWriter, time::Instant};

pub fn audit_command(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(args.len(), 6 | 7) {
        return Err(
            "audit <first-seed> <seed-count> <worlds> <workers> <csv-file> [classic|alpha|chronicles|infrastructure|exploration]".into(),
        );
    }
    let config = AuditConfig {
        first_seed: args[1].parse()?,
        seeds: args[2].parse()?,
        worlds: args[3].parse()?,
        workers: args[4].parse()?,
    };
    let start = Instant::now();
    let profile = match args.get(6).map(String::as_str) {
        None | Some("classic") => BalanceProfile::Classic,
        Some("alpha") => BalanceProfile::Alpha,
        Some("chronicles") => BalanceProfile::Chronicles,
        Some("infrastructure") => BalanceProfile::Infrastructure,
        Some("exploration") => BalanceProfile::Exploration,
        _ => {
            return Err("expected classic, alpha, chronicles, infrastructure or exploration".into())
        }
    };
    let rows = audit::run_profile(config, profile)?;
    println!("Balance profile: {}", profile.name());
    // Do not truncate a prior report until all runs and replay checks succeed.
    let mut out = BufWriter::new(File::create(&args[5])?);
    audit::write_csv(&rows, &mut out)?;
    std::io::Write::flush(&mut out)?;
    println!(
        "{} campaigns, {} distinct seeds, {:.2}s elapsed (including replay checks)",
        rows.len(),
        config.seeds,
        start.elapsed().as_secs_f64()
    );
    println!("scenario difficulty policy trials victories win% mean-survival% mean-tick commands");
    for scenario in Scenario::ALL {
        for difficulty in Difficulty::ALL {
            for policy in Policy::ALL {
                let mut a = Aggregate::default();
                for r in rows.iter().filter(|r| {
                    r.scenario == scenario && r.difficulty == difficulty && r.policy == policy
                }) {
                    a.add(r);
                }
                if a.trials > 0 {
                    println!(
                        "{} {} {} {} {} {:.2} {:.2} {:.2} {}",
                        scenario.name(),
                        difficulty.name(),
                        policy.name(),
                        a.trials,
                        a.victories,
                        a.victories as f64 * 100. / a.trials as f64,
                        a.population_bp_sum as f64 / a.trials as f64 / 100.,
                        a.tick_sum as f64 / a.trials as f64,
                        a.commands
                    );
                }
            }
        }
    }
    for policy in Policy::ALL {
        let mut a = Aggregate::default();
        for r in rows.iter().filter(|r| r.policy == policy) {
            a.add(r);
        }
        println!(
            "TOTAL {}: {}/{} victories; mean survival {:.2}%; {} commands",
            policy.name(),
            a.victories,
            a.trials,
            a.population_bp_sum as f64 / a.trials as f64 / 100.,
            a.commands
        );
    }
    if profile == BalanceProfile::Exploration {
        for policy in Policy::ALL {
            let stats = rows
                .iter()
                .filter(|r| r.policy == policy)
                .filter_map(|r| r.exploration.as_ref())
                .fold([0u64; 5], |a, l| {
                    [
                        a[0] + u64::from(l.launched),
                        a[1] + u64::from(l.surveyed),
                        a[2] + u64::from(l.integrated),
                        a[3] + u64::from(l.recovered),
                        a[4] + u64::from(l.lost),
                    ]
                });
            println!("EXPLORATION {}: {} launches / {} surveyed / {} integrated / {} recovered / {} lost",policy.name(),stats[0],stats[1],stats[2],stats[3],stats[4]);
        }
    }
    if matches!(
        profile,
        BalanceProfile::Infrastructure | BalanceProfile::Exploration
    ) {
        for policy in Policy::ALL {
            let ledgers = rows
                .iter()
                .filter(|r| r.policy == policy)
                .filter_map(|r| r.infrastructure.as_ref());
            let (queued, completed, cancelled, destroyed, delivered, upkeep) = ledgers.fold(
                (0u64, 0u64, 0u64, 0u64, 0u64, 0u64),
                |(q, b, c, d, s, u), l| {
                    (
                        q + l.queued,
                        b + l.completed,
                        c + l.cancelled,
                        d + l.destroyed,
                        s + l.delivered,
                        u + l.upkeep_credits,
                    )
                },
            );
            println!("INFRASTRUCTURE {}: queued {queued} completed {completed} cancelled {cancelled} destroyed {destroyed} delivered {delivered} upkeep {upkeep}",policy.name());
        }
    }
    Ok(())
}
fn print_state(s: SlotState) -> String {
    match s {
        SlotState::Empty => "empty".into(),
        SlotState::Invalid(e) => format!("invalid: {e}"),
        SlotState::Valid(s) => format!(
            "{} / {} / {} / seed {} / tick {} / {:?} / {} decisions",
            s.scenario.name(),
            s.profile.name(),
            s.difficulty.name(),
            s.seed,
            s.tick,
            s.status,
            s.decisions
        ),
    }
}
pub fn slots_command(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let store = SaveStore::default();
    match args.get(1).map(String::as_str) {
        Some("list") if args.len() == 2 => {
            println!("Save directory: {}", store.root().display());
            for slot in Slot::ALL {
                println!("{} primary: {} | previous: {}", slot.name(), print_state(store.inspect(slot, false)), print_state(store.inspect(slot, true)));
            }
        }
        Some("import") if args.len() == 4 => {
            let slot = args[2].parse()?;
            store.import(slot, &args[3])?;
            println!("Imported into slot {}", args[2]);
        }
        Some("export" | "recover") if args.len() == 4 => {
            let slot = args[2].parse()?;
            let backup = args[1] == "recover";
            store.export(slot, backup, &args[3])?;
            println!("Exported {} generation to {}", if backup {"previous"} else {"primary"}, args[3]);
        }
        _ => return Err("slots list | slots import <slot> <file> | slots export <slot> <file> | slots recover <slot> <file>".into()),
    }
    Ok(())
}
pub fn stats_command(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 2 {
        return Err("stats <save-file>".into());
    }
    let c = Campaign::load(&args[1])?;
    let s = CampaignSummary::from_campaign(&c);
    println!(
        "{} / {} / {} / seed {} / tick {} / {:?}",
        c.scenario().name(),
        c.balance_profile().name(),
        c.difficulty().name(),
        c.seed(),
        s.tick,
        s.status
    );
    println!(
        "Population: {} / {} million ({:.2}%), lost {} million",
        s.survivors,
        s.initial_population,
        s.survival_basis_points() as f64 / 100.,
        s.lost
    );
    println!(
        "Realities: {} | entropy {} | critical links {} | missions {} | battles {} | decisions {}",
        s.living, s.entropy, s.critical, s.missions, s.battles, s.commands
    );
    println!(
        "Fingerprint {:016x} | accomplishments: {}",
        s.fingerprint,
        if s.achievements().is_empty() {
            "none".into()
        } else {
            s.achievements().join(", ")
        }
    );
    if let Some(i) = c.simulation().infrastructure() {
        println!("Infrastructure ledger: {:?}", i.ledger());
    }
    Ok(())
}

pub fn advise_command(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 2 {
        return Err("advise <save-file>".into());
    }
    let c = Campaign::load(&args[1])?;
    if let Some(r) = incursion::advisor::advise(c.simulation()) {
        println!(
            "{} / {} / net energy spent {} / {} candidates",
            r.label, r.reason, r.energy_delta, r.evaluated
        );
        println!(
            "No action: {:?}\nWith action: {:?}",
            r.baseline, r.projected
        );
    } else {
        println!("No eligible beneficial command predicted.");
    }
    Ok(())
}
