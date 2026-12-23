//! Deterministic, non-mutating intelligence projections.
use crate::{Simulation, Stage, UniverseId, AUTHORITY};

pub const MAX_INTEL_HORIZON: u64 = 20;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RealityRisk {
    pub id: UniverseId,
    pub stability: u16,
    pub minimum_stability: u16,
    pub collapse_tick: Option<u64>,
    pub max_pressure: u16,
    pub critical_links: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WarProjection {
    pub additional_battles: u64,
    pub additional_captures: u64,
    pub authority_territory_delta: i64,
    pub formations_lost: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntelReport {
    pub tick: u64,
    pub projected_tick: u64,
    pub projected_loss: u64,
    pub projected_entropy: Option<u16>,
    pub warfare: Option<WarProjection>,
    pub realities: Vec<RealityRisk>,
}
impl IntelReport {
    /// Project the current world with no additional interventions. Existing
    /// autonomous systems continue to run. Terminal states stop the forecast.
    pub fn forecast(sim: &Simulation, horizon: u64) -> Self {
        let mut future = sim.clone();
        let graph = sim.graph();
        let mut realities: Vec<_> = graph
            .universes()
            .iter()
            .filter(|u| !u.collapsed)
            .map(|u| {
                let links = graph
                    .incident_links(u.id)
                    .unwrap()
                    .iter()
                    .map(|&i| &graph.links()[i])
                    .filter(|l| {
                        !l.separated
                            && !graph.universes()[l.a].collapsed
                            && !graph.universes()[l.b].collapsed
                    });
                RealityRisk {
                    id: u.id,
                    stability: u.stability,
                    minimum_stability: u.stability,
                    collapse_tick: None,
                    max_pressure: links.clone().map(|l| l.pressure).max().unwrap_or(0),
                    critical_links: links.filter(|l| l.stage() == Stage::Critical).count(),
                }
            })
            .collect();
        for _ in 0..horizon.min(MAX_INTEL_HORIZON) {
            let before = future.tick();
            future.step();
            if future.tick() == before {
                break;
            }
            for risk in &mut realities {
                let u = &future.graph().universes()[risk.id];
                risk.minimum_stability = risk.minimum_stability.min(u.stability);
                if u.collapsed && risk.collapse_tick.is_none() {
                    risk.collapse_tick = Some(future.tick());
                }
            }
        }
        realities.sort_by_key(|r| {
            (
                r.collapse_tick.unwrap_or(u64::MAX),
                r.minimum_stability,
                std::cmp::Reverse(r.max_pressure),
                r.id,
            )
        });
        Self {
            tick: sim.tick(),
            projected_tick: future.tick(),
            projected_loss: future.lost_millions().saturating_sub(sim.lost_millions()),
            projected_entropy: future.timeline().map(|t| t.entropy()),
            warfare: sim
                .warfare()
                .zip(future.warfare())
                .map(|(before, after)| WarProjection {
                    additional_battles: after.battles() - before.battles(),
                    additional_captures: after.captures() - before.captures(),
                    authority_territory_delta: after.controlled(AUTHORITY) as i64
                        - before.controlled(AUTHORITY) as i64,
                    formations_lost: after
                        .factions()
                        .iter()
                        .zip(before.factions())
                        .map(|(a, b)| a.lost - b.lost)
                        .sum(),
                }),
            realities,
        }
    }
}
