//! Reproducible paired campaign trials. Timing is measured by the CLI, never
//! included in the result or used to make simulation decisions.
use crate::{
    BalanceProfile, Campaign, CampaignStatus, CrisisChoice, Difficulty, Goal, Intervention, Lesson,
    Scenario, Simulation, Stage, ENERGY_CAP,
};
use std::{
    cmp::Reverse,
    fmt,
    io::{self, Write},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    Observe,
    Triage,
}
impl Policy {
    pub const ALL: [Self; 2] = [Self::Observe, Self::Triage];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Observe => "observe",
            Self::Triage => "triage",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CampaignSummary {
    pub tick: u64,
    pub status: CampaignStatus,
    pub initial_population: u64,
    pub survivors: u64,
    pub lost: u64,
    pub living: usize,
    pub entropy: u16,
    pub critical: usize,
    pub missions: usize,
    pub battles: u64,
    pub commands: usize,
    pub fingerprint: u64,
}
impl CampaignSummary {
    pub fn from_campaign(c: &Campaign) -> Self {
        let s = c.simulation();
        let t = s.timeline().expect("campaign");
        Self {
            tick: s.tick(),
            status: t.status(),
            initial_population: t.initial_population(),
            survivors: t.survivor_population(s.graph()),
            lost: s.lost_millions(),
            living: s.living(),
            entropy: t.entropy(),
            critical: t.critical_links(s.graph()),
            missions: s.story().map_or(0, |story| story.completed()),
            battles: s.warfare().map_or(0, |war| war.battles()),
            commands: c.decisions().len(),
            fingerprint: c.fingerprint(),
        }
    }
    pub fn survival_basis_points(&self) -> u64 {
        self.survivors * 10_000 / self.initial_population.max(1)
    }
    /// Campaign-local accomplishments, computed from validated state instead
    /// of a separate mutable achievements ledger.
    pub fn achievements(&self) -> Vec<&'static str> {
        let mut result = Vec::new();
        if self.missions == 4 {
            result.push("Chapter master");
        }
        if self.status == CampaignStatus::Victory {
            result.push("Continuity preserved");
            if self.lost == 0 {
                result.push("Every life counts");
            }
            if self.critical == 0 {
                result.push("Rift containment");
            }
        }
        result
    }
}
#[derive(Clone, Copy, Debug)]
pub struct AuditConfig {
    pub first_seed: u64,
    pub seeds: usize,
    pub worlds: usize,
    pub workers: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trial {
    pub seed: u64,
    pub scenario: Scenario,
    pub difficulty: Difficulty,
    pub warfare: bool,
    pub policy: Policy,
    pub summary: CampaignSummary,
    pub infrastructure: Option<crate::InfrastructureLedger>,
    pub exploration: Option<crate::ExplorationLedger>,
}
#[derive(Debug)]
pub struct AuditError(pub String);
impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for AuditError {}

/// A deliberately cheap, documented policy; at most one accepted action per
/// tick. It is a comparison baseline, not a claim of optimal play.
pub fn triage(s: &Simulation) -> Vec<Intervention> {
    let mut actions = Vec::new();
    if let Some(story) = s.story() {
        if let Some(m) = story.active_mission() {
            let lesson = match m.goal {
                Goal::Lesson(Lesson::Stabilise(i)) => Some(Intervention::Stabilise(i)),
                Goal::Lesson(Lesson::Mediate(i)) => Some(Intervention::Mediate(i)),
                Goal::Lesson(Lesson::Fund(i)) => Some(Intervention::FundResearch(i)),
                _ => None,
            };
            if let Some(a) = lesson {
                actions.push(a);
            }
        }
        if let Some(c) = story.pending_crisis() {
            actions.push(Intervention::ResolveCrisis(c.id, CrisisChoice::Protect));
        }
    }
    if let Some(i) = s.chronicle().and_then(|c| c.pending()) {
        actions.push(Intervention::ResolveIncident(i.id, CrisisChoice::Protect));
    }
    let g = s.graph();
    if let Some((i, _)) = g
        .links()
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            !l.separated
                && !g.universes()[l.a].collapsed
                && !g.universes()[l.b].collapsed
                && l.stage() >= Stage::Convergence
        })
        .max_by_key(|(i, l)| (l.pressure, Reverse(*i)))
    {
        actions.push(Intervention::Separate(i));
    }
    let weakest = g
        .universes()
        .iter()
        .filter(|u| !u.collapsed)
        .min_by_key(|u| (u.stability, u.id));
    if let Some(u) = weakest.filter(|u| u.stability < 650) {
        actions.push(Intervention::Stabilise(u.id));
    }
    if let Some(t) = s.timeline().filter(|t| t.entropy() >= 100) {
        if let Some(u) = g
            .universes()
            .iter()
            .filter(|u| !u.collapsed)
            .max_by_key(|u| (t.records()[u.id].scar, Reverse(u.id)))
        {
            actions.push(Intervention::PurgeEntropy(u.id));
        }
    }
    if s.tick() % 5 == 0 && s.tick() < 100 && s.energy() >= 55 {
        actions.extend(crate::advisor::exploration_candidates(s));
    }
    if s.tick() % 6 == 0 && s.tick() < 100 && s.energy() >= 60 {
        let mut candidates = crate::advisor::infrastructure_candidates(s);
        if (s.tick() / 6) % 3 == 2 {
            // Periodic economic investment rather than exclusively defensive
            // construction. Stable sort gives relays and labs first.
            candidates.sort_by_key(|a| match a {
                Intervention::Build(_, k)
                | Intervention::Upgrade(_, k)
                | Intervention::RepairInstallation(_, k) => !matches!(
                    k,
                    crate::InstallationKind::Relay | crate::InstallationKind::Laboratory
                ),
                _ => true,
            });
        }
        actions.extend(candidates);
    }
    actions
}
fn invariant(c: &Campaign) -> Result<(), AuditError> {
    let s = c.simulation();
    let t = s.timeline().expect("campaign");
    let g = s.graph();
    let bad = t.survivor_population(g).checked_add(s.lost_millions())
        != Some(t.initial_population())
        || s.energy() > ENERGY_CAP
        || s.infrastructure().is_some_and(|i| !i.valid(g))
        || s.exploration().is_some_and(|e| !e.valid(g))
        || g.universes()
            .iter()
            .enumerate()
            .any(|(i, u)| u.id != i || u.stability > crate::MAX_STABILITY)
        || g.links().iter().any(|l| {
            l.a >= g.universes().len()
                || l.b >= g.universes().len()
                || l.pressure > crate::MAX_PRESSURE
        });
    if bad {
        return Err(AuditError(format!(
            "invariant failure: seed {} scenario {} difficulty {} tick {}",
            c.seed(),
            c.scenario().name(),
            c.difficulty().name(),
            s.tick()
        )));
    }
    Ok(())
}

fn run_pair(
    config: AuditConfig,
    index: usize,
    profile: BalanceProfile,
) -> Result<Vec<Trial>, AuditError> {
    let seed = config.first_seed + index as u64;
    // 15 evenly cycled strata; every seed is run under both policies.
    let scenario = Scenario::ALL[index % Scenario::ALL.len()];
    let difficulty = Difficulty::ALL[(index / Scenario::ALL.len()) % Difficulty::ALL.len()];
    let warfare = match scenario {
        Scenario::Academy => false,
        Scenario::ColdWar => true,
        _ => (index / 15) % 2 == 0,
    };
    let mut rows = Vec::new();
    for policy in Policy::ALL {
        let mut c =
            Campaign::with_profile(seed, config.worlds, difficulty, warfare, scenario, profile)
                .map_err(|e| AuditError(e.to_string()))?;
        invariant(&c)?;
        while !c.simulation().campaign_finished() {
            if policy == Policy::Triage {
                for action in triage(c.simulation()) {
                    if c.intervene(action).is_ok() {
                        break;
                    }
                }
            }
            let before = c.simulation().tick();
            c.step();
            invariant(&c)?;
            if c.simulation().tick() <= before || c.simulation().tick() > difficulty.rules().ticks {
                return Err(AuditError(format!(
                    "stalled campaign seed {seed} at tick {before}"
                )));
            }
        }
        // End-to-end validate every campaign, not just the paired-policy metrics.
        let encoded = c.encode().map_err(|e| AuditError(e.to_string()))?;
        let restored = Campaign::decode(encoded.as_bytes())
            .map_err(|e| AuditError(format!("seed {seed}: {e}")))?;
        if restored != c {
            return Err(AuditError(format!("replay mismatch seed {seed}")));
        }
        rows.push(Trial {
            seed,
            scenario,
            difficulty,
            warfare,
            policy,
            summary: CampaignSummary::from_campaign(&c),
            infrastructure: c.simulation().infrastructure().map(|i| i.ledger().clone()),
            exploration: c.simulation().exploration().map(|e| e.ledger().clone()),
        });
    }
    Ok(rows)
}
pub fn run(config: AuditConfig) -> Result<Vec<Trial>, AuditError> {
    run_profile(config, BalanceProfile::Classic)
}
pub fn run_profile(config: AuditConfig, profile: BalanceProfile) -> Result<Vec<Trial>, AuditError> {
    if !(1..=100_000).contains(&config.seeds)
        || !(8..=64).contains(&config.worlds)
        || !(1..=16).contains(&config.workers)
        || config
            .first_seed
            .checked_add(config.seeds as u64 - 1)
            .is_none()
    {
        return Err(AuditError(
            "expected 1–100000 seeds, 8–64 worlds, 1–16 workers and nonoverflowing seed range"
                .into(),
        ));
    }
    // Contiguous chunks joined in index order ensure byte-identical CSV for
    // any worker count. Thread completion order cannot affect output.
    let chunk = config.seeds.div_ceil(config.workers);
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..config.seeds)
            .step_by(chunk)
            .map(|start| {
                scope.spawn(move || {
                    let mut rows = Vec::new();
                    for i in start..(start + chunk).min(config.seeds) {
                        rows.extend(run_pair(config, i, profile)?);
                    }
                    Ok::<_, AuditError>(rows)
                })
            })
            .collect();
        let mut rows = Vec::with_capacity(config.seeds * 2);
        for h in handles {
            rows.extend(
                h.join()
                    .map_err(|_| AuditError("audit worker panicked".into()))??,
            );
        }
        Ok(rows)
    })
}
pub fn write_csv(rows: &[Trial], mut out: impl Write) -> io::Result<()> {
    writeln!(out, "seed,scenario,difficulty,warfare,policy,tick,status,initial_population,survivors,lost,survival_bp,living,entropy,critical,missions,battles,commands,fingerprint")?;
    for r in rows {
        let s = &r.summary;
        writeln!(
            out,
            "{},{},{},{},{},{},{:?},{},{},{},{},{},{},{},{},{},{},{:016x}",
            r.seed,
            r.scenario.name(),
            r.difficulty.name(),
            r.warfare,
            r.policy.name(),
            s.tick,
            s.status,
            s.initial_population,
            s.survivors,
            s.lost,
            s.survival_basis_points(),
            s.living,
            s.entropy,
            s.critical,
            s.missions,
            s.battles,
            s.commands,
            s.fingerprint
        )?;
    }
    Ok(())
}
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Aggregate {
    pub trials: usize,
    pub victories: usize,
    pub population_bp_sum: u64,
    pub tick_sum: u64,
    pub commands: usize,
}
impl Aggregate {
    pub fn add(&mut self, r: &Trial) {
        self.trials += 1;
        self.victories += usize::from(r.summary.status == CampaignStatus::Victory);
        self.population_bp_sum += r.summary.survival_basis_points();
        self.tick_sum += r.summary.tick;
        self.commands += r.summary.commands;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audit_is_paired_stratified_and_worker_independent() {
        let config = AuditConfig {
            first_seed: 42,
            seeds: 15,
            worlds: 8,
            workers: 1,
        };
        let a = run(config).unwrap();
        let b = run(AuditConfig {
            workers: 4,
            ..config
        })
        .unwrap();
        assert_eq!(a, b);
        assert_eq!(a.len(), 30);
        for pair in a.chunks_exact(2) {
            assert_eq!(
                (pair[0].seed, pair[0].scenario, pair[0].difficulty),
                (pair[1].seed, pair[1].scenario, pair[1].difficulty)
            );
            assert_eq!(pair[0].policy, Policy::Observe);
            assert_eq!(pair[0].summary.commands, 0);
            assert_eq!(pair[1].policy, Policy::Triage);
        }
        let mut csv = Vec::new();
        write_csv(&a, &mut csv).unwrap();
        assert_eq!(String::from_utf8(csv).unwrap().lines().count(), 31);
    }
    #[test]
    fn invalid_configuration_and_achievement_rules() {
        let c = AuditConfig {
            first_seed: u64::MAX,
            seeds: 2,
            worlds: 8,
            workers: 1,
        };
        assert!(run(c).is_err());
        assert!(run(AuditConfig { seeds: 0, ..c }).is_err());
        let c = Campaign::new(1, 8, Difficulty::Story).unwrap();
        assert!(CampaignSummary::from_campaign(&c).achievements().is_empty());
    }
}
