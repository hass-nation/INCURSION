//! Bounded, deterministic command advisor. All counterfactuals run cloned
//! authoritative simulations. The advisor never commits an intervention.
use crate::{
    CampaignStatus, CrisisChoice, Goal, Intervention, Lesson, Simulation, Stage, Stance, AUTHORITY,
    TECH_COUNT,
};
use std::cmp::Reverse;

pub const ADVICE_HORIZON: u64 = 8;
pub const MAX_ADVICE_CANDIDATES: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Projection {
    pub end_tick: u64,
    pub losses: u64,
    pub entropy: u16,
    pub critical_links: usize,
    pub energy: u32,
    pub status: CampaignStatus,
    pub missions: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recommendation {
    pub action: Intervention,
    pub label: String,
    pub reason: &'static str,
    /// Immediate net energy spent, including any mission reward.
    pub energy_delta: i32,
    pub baseline: Projection,
    pub projected: Projection,
    pub evaluated: usize,
}
fn run_future(mut sim: Simulation, initial_lost: u64) -> (Projection, i64) {
    for _ in 0..ADVICE_HORIZON {
        if sim.campaign_finished() {
            break;
        }
        sim.step();
    }
    let t = sim.timeline().expect("campaign");
    let g = sim.graph();
    let missions = sim.story().map_or(0, |s| s.completed());
    let projection = Projection {
        end_tick: sim.tick(),
        losses: sim.lost_millions().saturating_sub(initial_lost),
        entropy: t.entropy(),
        critical_links: t.critical_links(g),
        energy: sim.energy(),
        status: t.status(),
        missions,
    };
    let stability: i64 = g
        .universes()
        .iter()
        .filter(|u| !u.collapsed)
        .map(|u| i64::from(u.stability))
        .sum();
    let pressure: i64 = g
        .links()
        .iter()
        .filter(|l| !l.separated)
        .map(|l| i64::from(l.pressure))
        .sum();
    let outcome = match t.status() {
        CampaignStatus::Victory => 2_000_000,
        CampaignStatus::Defeat(_) => -2_000_000,
        _ => 0,
    };
    let score = outcome + t.survivor_population(g) as i64 * 100 + stability * 2
        - pressure
        - i64::from(t.entropy()) * 150
        - projection.critical_links as i64 * 1500
        + missions as i64 * 5000
        + i64::from(sim.energy()) * 45
        + sim
            .warfare()
            .map_or(0, |w| w.controlled(AUTHORITY) as i64 * 500);
    (projection, score)
}
pub fn action_label(a: &Intervention) -> String {
    match *a {
        Intervention::Stabilise(i) => format!("Stabilise reality #{i}"),
        Intervention::Separate(i) => format!("Separate link #{i}"),
        Intervention::Mediate(i) => format!("Mediate link #{i}"),
        Intervention::Aid(i) => format!("Aid reality #{i}"),
        Intervention::FundResearch(i) => format!("Fund research #{i}"),
        Intervention::PurgeEntropy(i) => format!("Purge entropy at #{i}"),
        Intervention::ResolveIncident(i, c) => format!("{} incident #{i}", c.name()),
        Intervention::ResolveCrisis(i, c) => format!("{} crisis #{i}", c.name()),
        Intervention::Diplomacy(i, stance) => format!("{} with faction #{i}", stance.name()),
        _ => format!("{a:?}"),
    }
}
fn candidates(s: &Simulation) -> Vec<(Intervention, &'static str)> {
    let mut out = Vec::new();
    if let Some(i) = s.chronicle().and_then(|c| c.pending()) {
        for choice in [CrisisChoice::Protect, CrisisChoice::Exploit] {
            out.push((
                Intervention::ResolveIncident(i.id, choice),
                "Open cultural incident",
            ));
        }
    }
    let g = s.graph();
    if let Some(story) = s.story() {
        if let Some(c) = story.pending_crisis() {
            out.push((
                Intervention::ResolveCrisis(c.id, CrisisChoice::Protect),
                "Pending crisis",
            ));
            out.push((
                Intervention::ResolveCrisis(c.id, CrisisChoice::Exploit),
                "Pending crisis",
            ));
        }
        if let Some(m) = story.active_mission() {
            match m.goal {
                Goal::Restore { world, .. } => {
                    out.push((Intervention::Stabilise(world), "Mission target"))
                }
                Goal::Relieve { link, .. } => {
                    out.push((Intervention::Mediate(link), "Mission target"));
                    out.push((Intervention::Separate(link), "Mission target"));
                }
                _ => {}
            }
        }
    }
    let mut weak: Vec<_> = g
        .universes()
        .iter()
        .filter(|u| !u.collapsed && u.stability < 880)
        .collect();
    weak.sort_by_key(|u| (u.stability, Reverse(u.population_millions), u.id));
    for u in weak.iter().take(5) {
        out.push((Intervention::Stabilise(u.id), "Fragile reality"));
    }
    let mut links: Vec<_> = g
        .links()
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            !l.separated
                && !g.universes()[l.a].collapsed
                && !g.universes()[l.b].collapsed
                && l.stage() >= Stage::Anomaly
        })
        .collect();
    links.sort_by_key(|(i, l)| (Reverse(l.pressure), *i));
    for (i, _) in links.iter().take(5) {
        out.push((Intervention::Separate(*i), "Incursion pressure"));
        out.push((Intervention::Mediate(*i), "Preserve cooperation"));
    }
    if let Some(t) = s.timeline() {
        if let Some(u) = g
            .universes()
            .iter()
            .filter(|u| !u.collapsed)
            .max_by_key(|u| (t.records()[u.id].scar, Reverse(u.id)))
        {
            out.push((Intervention::PurgeEntropy(u.id), "Entropy containment"));
        }
    }
    if let Some(c) = s.civilisations() {
        let mut worlds: Vec<_> = g
            .universes()
            .iter()
            .filter(|u| {
                !u.collapsed
                    && (c.societies()[u.id].supplies < 100 || c.societies()[u.id].cohesion < 400)
            })
            .collect();
        worlds.sort_by_key(|u| {
            (
                c.societies()[u.id].supplies,
                c.societies()[u.id].cohesion,
                u.id,
            )
        });
        for u in worlds.iter().take(3) {
            out.push((Intervention::Aid(u.id), "Civilian shortage"));
        }
    }
    if let Some(r) = s.research() {
        let mut worlds: Vec<_> = g
            .universes()
            .iter()
            .filter(|u| !u.collapsed && r.labs()[u.id].completed() < TECH_COUNT)
            .collect();
        worlds.sort_by_key(|u| (Reverse(r.labs()[u.id].insight), u.id));
        for u in worlds.iter().take(3) {
            out.push((Intervention::FundResearch(u.id), "Research progress"));
        }
    }
    if let Some(w) = s.warfare() {
        for f in 1..w.factions().len() {
            out.push((
                Intervention::Diplomacy(f, Stance::Alliance),
                "Reduce rival pressure",
            ));
            out.push((
                Intervention::Diplomacy(f, Stance::Peace),
                "Reduce rival pressure",
            ));
        }
    }
    let mut unique = Vec::new();
    for (a, reason) in out {
        if !unique.iter().any(|(old, _)| *old == a) {
            unique.push((a, reason));
        }
    }
    unique.truncate(MAX_ADVICE_CANDIDATES);
    unique
}
pub fn advise(s: &Simulation) -> Option<Recommendation> {
    if s.timeline().is_none() || s.campaign_finished() {
        return None;
    }
    let (baseline, baseline_score) = run_future(s.clone(), s.lost_millions());
    let lesson = s
        .story()
        .and_then(|st| st.active_mission())
        .and_then(|m| match m.goal {
            Goal::Lesson(Lesson::Stabilise(i)) => Some(Some(Intervention::Stabilise(i))),
            Goal::Lesson(Lesson::Mediate(i)) => Some(Some(Intervention::Mediate(i))),
            Goal::Lesson(Lesson::Fund(i)) => Some(Some(Intervention::FundResearch(i))),
            Goal::Lesson(Lesson::Advance(_)) => Some(None),
            _ => None,
        });
    if let Some(lesson) = lesson {
        let mut trial = s.clone();
        let action = lesson?;
        trial.intervene(action.clone()).ok()?;
        let energy_delta = s.energy() as i32 - trial.energy() as i32;
        let (projected, _) = run_future(trial, s.lost_millions());
        return Some(Recommendation {
            label: action_label(&action),
            action,
            reason: "Next Academy lesson",
            energy_delta,
            baseline,
            projected,
            evaluated: 1,
        });
    }
    let mut best = None;
    let mut best_score = baseline_score;
    let mut evaluated = 0;
    for (action, reason) in candidates(s) {
        let mut trial = s.clone();
        if trial.intervene(action.clone()).is_err() {
            continue;
        }
        evaluated += 1;
        let energy_delta = s.energy() as i32 - trial.energy() as i32;
        let (projected, score) = run_future(trial, s.lost_millions());
        if score > best_score {
            best_score = score;
            best = Some(Recommendation {
                label: action_label(&action),
                action,
                reason,
                energy_delta,
                baseline: baseline.clone(),
                projected,
                evaluated: 0,
            });
        }
    }
    best.map(|mut r| {
        r.evaluated = evaluated;
        r
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BalanceProfile, Campaign, Difficulty, Scenario};
    #[test]
    fn advisor_is_readonly_reproducible_and_journal_compatible() {
        let mut c = Campaign::with_profile(
            42,
            16,
            Difficulty::Story,
            false,
            Scenario::Academy,
            BalanceProfile::Alpha,
        )
        .unwrap();
        let before = c.clone();
        for i in 0..3 {
            let r = advise(c.simulation()).unwrap();
            assert_eq!(r, advise(c.simulation()).unwrap());
            if i == 0 {
                assert_eq!(c, before);
            }
            c.intervene(r.action).unwrap();
        }
        assert_eq!(c.simulation().story().unwrap().completed(), 3);
        assert!(advise(c.simulation()).is_none()); // advance lesson
        assert_eq!(Campaign::decode(c.encode().unwrap().as_bytes()).unwrap(), c);
    }
    #[test]
    fn bounded_counterfactuals_and_terminal_state() {
        let mut c = Campaign::with_profile(
            5,
            48,
            Difficulty::Expert,
            true,
            Scenario::Fracture,
            BalanceProfile::Alpha,
        )
        .unwrap();
        for _ in 0..12 {
            c.step();
        }
        let before = c.clone();
        assert!(candidates(c.simulation()).len() <= MAX_ADVICE_CANDIDATES);
        if let Some(r) = advise(c.simulation()) {
            assert!(r.evaluated <= MAX_ADVICE_CANDIDATES);
            let mut trial = c.simulation().clone();
            trial.intervene(r.action).unwrap();
            assert_eq!(
                run_future(trial, c.simulation().lost_millions()).0,
                r.projected
            );
        }
        assert_eq!(c, before);
        while !c.simulation().campaign_finished() {
            c.step();
        }
        assert!(advise(c.simulation()).is_none());
    }
}
