//! Append-only topology, population-preserving timeline operations, and campaign rules.
use crate::{
    BalanceProfile, BalanceTuning, Civilisations, Graph, Link, Relation, Research, Technology,
    Universe, UniverseId, MAX_UNIVERSES,
};

pub const BRANCH_COST: u32 = 45;
pub const MERGE_COST: u32 = 50;
pub const PURGE_COST: u32 = 35;
pub const CAMPAIGN_TICKS: u64 = 150;
pub const SURVIVAL_PERCENT: u64 = 65;
pub const ENTROPY_LIMIT: u16 = 700;
pub const MAX_CRITICAL_LINKS: usize = 3;
pub const MAX_NEW_REALITIES: usize = 12;
pub const SCAR_CAP: u16 = 200;

/// Difficulty affects only campaign-layer rules. Standard preserves v0.4 exactly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    Story,
    #[default]
    Standard,
    Expert,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CampaignRules {
    pub ticks: u64,
    pub survival_percent: u64,
    pub entropy_limit: u16,
    pub critical_limit: usize,
    pub energy_regen: u32,
    pub base_entropy: u16,
    pub crisis_interval: u64,
    pub branch_interval: u64,
}
impl Difficulty {
    pub const ALL: [Self; 3] = [Self::Story, Self::Standard, Self::Expert];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Story => "story",
            Self::Standard => "standard",
            Self::Expert => "expert",
        }
    }
    pub const fn rules(self) -> CampaignRules {
        match self {
            Self::Story => CampaignRules {
                ticks: CAMPAIGN_TICKS,
                survival_percent: 50,
                entropy_limit: 850,
                critical_limit: 5,
                energy_regen: 5,
                base_entropy: 1,
                crisis_interval: 30,
                branch_interval: 20,
            },
            Self::Standard => CampaignRules {
                ticks: CAMPAIGN_TICKS,
                survival_percent: SURVIVAL_PERCENT,
                entropy_limit: ENTROPY_LIMIT,
                critical_limit: MAX_CRITICAL_LINKS,
                energy_regen: 3,
                base_entropy: 2,
                crisis_interval: 20,
                branch_interval: 15,
            },
            Self::Expert => CampaignRules {
                ticks: CAMPAIGN_TICKS,
                survival_percent: 75,
                entropy_limit: 600,
                critical_limit: 2,
                energy_regen: 2,
                base_entropy: 3,
                crisis_interval: 15,
                branch_interval: 12,
            },
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Story => Self::Standard,
            Self::Standard => Self::Expert,
            Self::Expert => Self::Story,
        }
    }
}
impl std::str::FromStr for Difficulty {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "story" => Ok(Self::Story),
            "standard" => Ok(Self::Standard),
            "expert" => Ok(Self::Expert),
            _ => Err("expected story, standard or expert"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Active,
    Collapsed { tick: u64 },
    Merged { tick: u64, into: UniverseId },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lineage {
    pub parent: Option<UniverseId>,
    pub born: u64,
    pub fate: Fate,
    pub scar: u16,
    pub last_branch: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Epoch {
    Calm,
    Strain,
    Rupture,
    Extinction,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Defeat {
    Population,
    Entropy,
    CriticalIncursions,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CampaignStatus {
    Ongoing,
    Victory,
    Defeat(Defeat),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineError {
    Disabled,
    Finished,
    UnknownTarget,
    InactiveTarget,
    Limit,
    TooUnstable,
    PopulationTooLow,
    Cooldown,
    Prerequisites,
    NoAccord,
    TooMuchPressure,
    CapacityOverflow,
    NoEntropy,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimelineEvent {
    Branched {
        parent: UniverseId,
        child: UniverseId,
        population: u32,
        autonomous: bool,
    },
    Merged {
        source: UniverseId,
        into: UniverseId,
        population: u32,
        new_links: usize,
    },
    Crisis {
        link: usize,
        pressure_added: u16,
        epoch: Epoch,
    },
    EpochChanged {
        from: Epoch,
        to: Epoch,
    },
    Scarred {
        universe: UniverseId,
        scar: u16,
    },
    Purged {
        universe: UniverseId,
        entropy_removed: u16,
        scar_removed: u16,
    },
    Finished {
        result: CampaignStatus,
        survivors: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timeline {
    records: Vec<Lineage>,
    seed: u64,
    initial_population: u64,
    initial_count: usize,
    difficulty: Difficulty,
    entropy: u16,
    epoch: Epoch,
    status: CampaignStatus,
    branches: u32,
    mergers: u32,
    crises: u32,
}

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
fn epoch(entropy: u16) -> Epoch {
    match entropy {
        0..=249 => Epoch::Calm,
        250..=499 => Epoch::Strain,
        500..=749 => Epoch::Rupture,
        _ => Epoch::Extinction,
    }
}
fn alive(graph: &Graph, id: UniverseId) -> Result<&Universe, TimelineError> {
    let u = graph
        .universes()
        .get(id)
        .ok_or(TimelineError::UnknownTarget)?;
    if u.collapsed {
        Err(TimelineError::InactiveTarget)
    } else {
        Ok(u)
    }
}
fn active_link(graph: &Graph, l: &Link) -> bool {
    !l.separated && !graph.universes()[l.a].collapsed && !graph.universes()[l.b].collapsed
}
impl Timeline {
    #[cfg(test)]
    pub(crate) fn new(graph: &Graph, seed: u64) -> Self {
        Self::with_difficulty(graph, seed, Difficulty::Standard)
    }
    pub(crate) fn with_difficulty(graph: &Graph, seed: u64, difficulty: Difficulty) -> Self {
        Self {
            records: graph
                .universes()
                .iter()
                .map(|u| Lineage {
                    parent: None,
                    born: 0,
                    fate: if u.collapsed {
                        Fate::Collapsed { tick: 0 }
                    } else {
                        Fate::Active
                    },
                    scar: 0,
                    last_branch: None,
                })
                .collect(),
            seed,
            initial_population: graph
                .universes()
                .iter()
                .map(|u| u64::from(u.population_millions))
                .sum(),
            initial_count: graph.universes().len(),
            difficulty,
            entropy: 0,
            epoch: Epoch::Calm,
            status: CampaignStatus::Ongoing,
            branches: 0,
            mergers: 0,
            crises: 0,
        }
    }
    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
    }
    pub fn rules(&self) -> CampaignRules {
        self.difficulty.rules()
    }
    /// Ordered oldest-to-newest ancestry (including the selected reality).
    pub fn ancestry(&self, id: UniverseId) -> Option<Vec<UniverseId>> {
        self.records.get(id)?;
        let mut chain = vec![id];
        let mut current = id;
        while let Some(parent) = self.records[current].parent {
            chain.push(parent);
            current = parent;
        }
        chain.reverse();
        Some(chain)
    }
    pub fn children(&self, id: UniverseId) -> Option<Vec<UniverseId>> {
        self.records.get(id)?;
        Some(
            self.records
                .iter()
                .enumerate()
                .filter(|(_, l)| l.parent == Some(id))
                .map(|(i, _)| i)
                .collect(),
        )
    }
    /// Follows merge successors chronologically. IDs can decrease, unlike ancestry.
    pub fn successor_chain(&self, id: UniverseId) -> Option<Vec<UniverseId>> {
        self.records.get(id)?;
        let mut chain = vec![id];
        let mut current = id;
        while let Fate::Merged { into, .. } = self.records[current].fate {
            chain.push(into);
            current = into;
        }
        Some(chain)
    }
    pub fn records(&self) -> &[Lineage] {
        &self.records
    }
    pub fn entropy(&self) -> u16 {
        self.entropy
    }
    pub fn epoch(&self) -> Epoch {
        self.epoch
    }
    pub fn status(&self) -> CampaignStatus {
        self.status
    }
    pub fn initial_population(&self) -> u64 {
        self.initial_population
    }
    pub fn initial_count(&self) -> usize {
        self.initial_count
    }
    pub fn branches(&self) -> u32 {
        self.branches
    }
    pub fn mergers(&self) -> u32 {
        self.mergers
    }
    pub fn crises(&self) -> u32 {
        self.crises
    }
    pub fn survivor_population(&self, graph: &Graph) -> u64 {
        graph
            .universes()
            .iter()
            .filter(|u| !u.collapsed)
            .map(|u| u64::from(u.population_millions))
            .sum()
    }
    pub fn critical_links(&self, graph: &Graph) -> usize {
        graph
            .links()
            .iter()
            .filter(|l| active_link(graph, l) && l.pressure >= 900)
            .count()
    }
    pub fn pressure_bias(&self, a: UniverseId, b: UniverseId) -> i32 {
        i32::from(self.entropy / 90)
            + i32::from(self.records[a].scar / 30)
            + i32::from(self.records[b].scar / 30)
    }
    pub fn branch_eligibility(
        &self,
        graph: &Graph,
        id: UniverseId,
        tick: u64,
    ) -> Result<(), TimelineError> {
        if self.status != CampaignStatus::Ongoing {
            return Err(TimelineError::Finished);
        }
        let u = alive(graph, id)?;
        if graph.universes().len() >= MAX_UNIVERSES || self.branches as usize >= MAX_NEW_REALITIES {
            return Err(TimelineError::Limit);
        }
        if u.stability < 700 {
            return Err(TimelineError::TooUnstable);
        }
        if u.population_millions < 100 {
            return Err(TimelineError::PopulationTooLow);
        }
        if self.records[id]
            .last_branch
            .is_some_and(|t| tick.saturating_sub(t) < 20)
        {
            return Err(TimelineError::Cooldown);
        }
        Ok(())
    }
    pub fn merge_eligibility(
        &self,
        graph: &Graph,
        civic: &Civilisations,
        research: &Research,
        into: UniverseId,
        link: usize,
    ) -> Result<UniverseId, TimelineError> {
        if self.status != CampaignStatus::Ongoing {
            return Err(TimelineError::Finished);
        }
        let target = alive(graph, into)?;
        let l = graph
            .links()
            .get(link)
            .ok_or(TimelineError::UnknownTarget)?;
        if !active_link(graph, l) || (l.a != into && l.b != into) {
            return Err(TimelineError::InactiveTarget);
        }
        let source = if l.a == into { l.b } else { l.a };
        let u = alive(graph, source)?;
        if target.stability < 600 || u.stability < 200 {
            return Err(TimelineError::TooUnstable);
        }
        if l.pressure > 750 {
            return Err(TimelineError::TooMuchPressure);
        }
        if !research.labs()[into].knows(Technology::PhaseAnchors) {
            return Err(TimelineError::Prerequisites);
        }
        if civic.diplomacy()[link].relation != Relation::Accord {
            return Err(TimelineError::NoAccord);
        }
        if target
            .population_millions
            .checked_add(u.population_millions)
            .is_none()
        {
            return Err(TimelineError::CapacityOverflow);
        }
        Ok(source)
    }

    /// Bifurcation splits people, capacity, supplies and credits; it never manufactures population.
    pub(crate) fn branch(
        &mut self,
        graph: &mut Graph,
        civic: &mut Civilisations,
        research: &mut Research,
        id: UniverseId,
        tick: u64,
        autonomous: bool,
    ) -> Result<Vec<TimelineEvent>, TimelineError> {
        self.branch_eligibility(graph, id, tick)?;
        let parent = graph.universes()[id].clone();
        let child = graph.universes().len();
        let signature = mix(self.seed
            ^ (child as u64).wrapping_mul(0x9e3779b97f4a7c15)
            ^ tick.rotate_left(17)
            ^ id as u64);
        let displacement = |shift: u32| {
            let magnitude = 55 + ((signature >> shift) % 90) as i32;
            if (signature >> (shift + 8)) & 1 == 0 {
                magnitude
            } else {
                -magnitude
            }
        };
        let position = [
            (parent.position[0] + displacement(0)).clamp(-1000, 1000),
            (parent.position[1] + displacement(16)).clamp(-1000, 1000),
        ];
        let population = parent.population_millions / 4;
        let u = Universe {
            id: child,
            name: format!("Echo-{child:03}"),
            position,
            phase: (parent.phase + 160 + (signature % 200) as i32).rem_euclid(1000),
            drift: (parent.drift + ((signature >> 32) % 9) as i32 - 4).clamp(-20, 20),
            stability: parent.stability.saturating_sub(130).min(850),
            population_millions: population,
            collapsed: false,
        };
        let nearest = graph
            .universes()
            .iter()
            .filter(|w| !w.collapsed && w.id != id)
            .min_by_key(|w| {
                let dx = i64::from(w.position[0] - position[0]);
                let dy = i64::from(w.position[1] - position[1]);
                (dx * dx + dy * dy, w.id)
            })
            .map(|w| w.id);
        graph.universes[id].population_millions -= population;
        graph.universes[id].stability -= 60;
        graph.append_universe(u);
        graph.append_link(Link {
            a: id,
            b: child,
            weight: 650,
            pressure: 330,
            separated: false,
        });
        if let Some(other) = nearest {
            graph.append_link(Link {
                a: other,
                b: child,
                weight: 350,
                pressure: 200,
                separated: false,
            });
        }
        civic.split_world(id);
        civic.extend_links(graph);
        research.extend_graph(graph);
        self.records[id].last_branch = Some(tick);
        self.records.push(Lineage {
            parent: Some(id),
            born: tick,
            fate: Fate::Active,
            scar: 0,
            last_branch: Some(tick),
        });
        self.branches += 1;
        self.entropy = (self.entropy + 30).min(1000);
        let mut events = vec![TimelineEvent::Branched {
            parent: id,
            child,
            population,
            autonomous,
        }];
        self.update_epoch(&mut events);
        Ok(events)
    }
    // Discovery records settlement provenance rather than a physical bifurcation.
    pub(crate) fn record_discovery(&mut self, origin: UniverseId, tick: u64) {
        self.records.push(Lineage {
            parent: Some(origin),
            born: tick,
            fate: Fate::Active,
            scar: 0,
            last_branch: Some(tick),
        });
    }
    /// A controlled merge archives the source; the physical inactive flag is used
    /// for both tombstones. Its population is zeroed, not counted as a death.
    pub(crate) fn merge(
        &mut self,
        graph: &mut Graph,
        civic: &mut Civilisations,
        research: &mut Research,
        into: UniverseId,
        link: usize,
        tick: u64,
    ) -> Result<Vec<TimelineEvent>, TimelineError> {
        let source = self.merge_eligibility(graph, civic, research, into, link)?;
        let population = graph.universes[source].population_millions;
        let target_population = graph.universes[into].population_millions;
        let old_links = graph.adjacent[source].clone();
        // Validate first; now retire source and preserve its live neighbours with new stable edge IDs.
        let mut candidates = Vec::new();
        for &idx in &old_links {
            let l = &graph.links[idx];
            let other = if l.a == source { l.b } else { l.a };
            if !l.separated && !graph.universes[other].collapsed && other != into {
                candidates.push((other, l.weight, l.pressure));
            }
        }
        let weighted = (u64::from(graph.universes[into].stability) * u64::from(target_population)
            + u64::from(graph.universes[source].stability) * u64::from(population))
            / u64::from(target_population + population);
        graph.universes[into].population_millions = target_population + population;
        graph.universes[into].stability = (weighted as u16).saturating_sub(80).max(1);
        graph.universes[source].population_millions = 0;
        graph.universes[source].stability = 0;
        graph.universes[source].collapsed = true;
        for idx in old_links {
            graph.links[idx].separated = true;
            graph.links[idx].pressure = 0;
        }
        let start = graph.links.len();
        for (other, weight, pressure) in candidates {
            let a = into.min(other);
            let b = into.max(other);
            if let Some(&idx) = graph.adjacent[into].iter().find(|&&i| {
                let l = &graph.links[i];
                l.a == a && l.b == b
            }) {
                if !graph.links[idx].separated {
                    graph.links[idx].pressure = graph.links[idx].pressure.max(pressure / 2);
                }
            } else {
                graph.append_link(Link {
                    a,
                    b,
                    weight: (weight / 2).max(1),
                    pressure: pressure / 2,
                    separated: false,
                });
            }
        }
        civic.merge_worlds(into, source, target_population, population);
        civic.extend_links(graph);
        research.extend_graph(graph);
        self.records[source].fate = Fate::Merged { tick, into };
        self.records[into].scar =
            (self.records[into].scar.max(self.records[source].scar) + 20).min(SCAR_CAP);
        self.mergers += 1;
        self.entropy = self.entropy.saturating_sub(60);
        let mut events = vec![TimelineEvent::Merged {
            source,
            into,
            population,
            new_links: graph.links.len() - start,
        }];
        self.update_epoch(&mut events);
        Ok(events)
    }

    pub(crate) fn purge(
        &mut self,
        graph: &Graph,
        id: UniverseId,
    ) -> Result<Vec<TimelineEvent>, TimelineError> {
        alive(graph, id)?;
        let scar = self.records[id].scar.min(45);
        let entropy = self.entropy.min(110);
        if scar == 0 && entropy == 0 {
            return Err(TimelineError::NoEntropy);
        }
        self.records[id].scar -= scar;
        self.entropy -= entropy;
        let mut events = vec![TimelineEvent::Purged {
            universe: id,
            entropy_removed: entropy,
            scar_removed: scar,
        }];
        self.update_epoch(&mut events);
        Ok(events)
    }
    fn update_epoch(&mut self, events: &mut Vec<TimelineEvent>) {
        let next = epoch(self.entropy);
        if next != self.epoch {
            events.push(TimelineEvent::EpochChanged {
                from: self.epoch,
                to: next,
            });
            self.epoch = next;
        }
    }

    /// Before physics: cumulative entropy, deterministic crisis, occasional bifurcation.
    pub(crate) fn before_tick(
        &mut self,
        graph: &mut Graph,
        civic: &mut Civilisations,
        research: &mut Research,
        tick: u64,
        tuning: BalanceTuning,
    ) -> Vec<TimelineEvent> {
        let mut events = Vec::new();
        let critical = self.critical_links(graph).min(20) as u16;
        let prior_deaths = self
            .records
            .iter()
            .filter(|r| matches!(r.fate, Fate::Collapsed { .. }))
            .count()
            .min(20) as u16;
        self.entropy = (self.entropy
            + tuning.rules.base_entropy
            + tuning.scaled_entropy(critical / 2 + prior_deaths / 4))
        .min(1000);
        self.update_epoch(&mut events);
        if tick % tuning.rules.crisis_interval == 0 {
            if let Some(index) = graph
                .links()
                .iter()
                .enumerate()
                .filter(|(_, l)| active_link(graph, l))
                .max_by_key(|(i, l)| {
                    (
                        l.pressure,
                        mix(self.seed ^ tick ^ (*i as u64).wrapping_mul(0x9e3779b97f4a7c15)),
                    )
                })
                .map(|(i, _)| i)
            {
                let l = &mut graph.links[index];
                let boost = match self.epoch {
                    Epoch::Calm => 150,
                    Epoch::Strain => 230,
                    Epoch::Rupture => 310,
                    Epoch::Extinction => 400,
                };
                let added = (1000 - l.pressure).min(boost);
                l.pressure += added;
                self.crises += 1;
                events.push(TimelineEvent::Crisis {
                    link: index,
                    pressure_added: added,
                    epoch: self.epoch,
                });
            }
        }
        if tick % tuning.rules.branch_interval == 0 && tick > 0 {
            let parent = graph
                .universes()
                .iter()
                .filter(|u| {
                    u.stability >= 850 && self.branch_eligibility(graph, u.id, tick).is_ok()
                })
                .max_by_key(|u| {
                    (
                        u.stability,
                        mix(self.seed ^ tick.rotate_left(7) ^ u.id as u64),
                    )
                })
                .map(|u| u.id);
            if let Some(id) = parent {
                if let Ok(mut spawned) = self.branch(graph, civic, research, id, tick, true) {
                    events.append(&mut spawned);
                }
            }
        }
        events
    }

    /// Deaths are processed exactly once, independently of the bounded event journal.
    pub(crate) fn after_tick(&mut self, graph: &Graph, tick: u64) -> Vec<TimelineEvent> {
        self.after_tick_tuned(
            graph,
            tick,
            BalanceProfile::Classic.tuning(self.difficulty, self.initial_count),
        )
    }
    pub(crate) fn after_tick_tuned(
        &mut self,
        graph: &Graph,
        tick: u64,
        tuning: BalanceTuning,
    ) -> Vec<TimelineEvent> {
        let mut events = Vec::new();
        let deaths: Vec<_> = graph
            .universes()
            .iter()
            .filter(|u| u.collapsed && matches!(self.records[u.id].fate, Fate::Active))
            .map(|u| u.id)
            .collect();
        let mut scar_add = vec![0u32; self.records.len()];
        for id in deaths {
            self.records[id].fate = Fate::Collapsed { tick };
            self.entropy = (self.entropy + tuning.scaled_entropy(45)).min(1000);
            for &idx in &graph.adjacent[id] {
                let l = &graph.links()[idx];
                let other = if l.a == id { l.b } else { l.a };
                if !l.separated && !graph.universes()[other].collapsed {
                    scar_add[other] += 30 + u32::from(l.weight) / 20;
                }
            }
        }
        for (id, added) in scar_add.into_iter().enumerate() {
            if added > 0 {
                let old = self.records[id].scar;
                self.records[id].scar = (u32::from(old) + added).min(u32::from(SCAR_CAP)) as u16;
                if self.records[id].scar != old {
                    events.push(TimelineEvent::Scarred {
                        universe: id,
                        scar: self.records[id].scar,
                    });
                }
            }
        }
        self.update_epoch(&mut events);
        let survivors = self.survivor_population(graph);
        let result = if survivors * 100 < self.initial_population * tuning.rules.survival_percent {
            CampaignStatus::Defeat(Defeat::Population)
        } else if tick >= tuning.rules.ticks {
            if self.entropy > tuning.rules.entropy_limit {
                CampaignStatus::Defeat(Defeat::Entropy)
            } else if self.critical_links(graph) > tuning.rules.critical_limit {
                CampaignStatus::Defeat(Defeat::CriticalIncursions)
            } else {
                CampaignStatus::Victory
            }
        } else {
            CampaignStatus::Ongoing
        };
        if self.status == CampaignStatus::Ongoing && result != CampaignStatus::Ongoing {
            self.status = result;
            events.push(TimelineEvent::Finished { result, survivors });
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ExpeditionOutcome, STOCK_CAP};
    fn fixture() -> Graph {
        Graph::new(
            (0..3)
                .map(|id| Universe {
                    id,
                    name: format!("T{id}"),
                    position: [id as i32 * 100, 0],
                    phase: id as i32 * 150,
                    drift: 0,
                    stability: 1000,
                    population_millions: 1200,
                    collapsed: false,
                })
                .collect(),
            vec![
                Link {
                    a: 0,
                    b: 1,
                    weight: 800,
                    pressure: 400,
                    separated: false,
                },
                Link {
                    a: 1,
                    b: 2,
                    weight: 600,
                    pressure: 300,
                    separated: false,
                },
            ],
        )
        .unwrap()
    }
    #[test]
    fn branch_splits_stock_population_capacity_and_preserves_existing_ids() {
        let mut g = fixture();
        let mut c = Civilisations::new(&g);
        let mut r = Research::new(&g);
        let mut t = Timeline::new(&g, 42);
        let old_links = g.links().to_vec();
        let parent = c.societies()[0].clone();
        let old_survey = r.surveys()[0].clone();
        r.unlock_for_test(0, Technology::PhaseAnchors);
        let e = t.branch(&mut g, &mut c, &mut r, 0, 1, false).unwrap();
        assert!(matches!(
            e.first(),
            Some(TimelineEvent::Branched {
                parent: 0,
                child: 3,
                population: 300,
                autonomous: false
            })
        ));
        assert_eq!(g.universes()[0].population_millions, 900);
        assert_eq!(g.universes()[3].population_millions, 300);
        assert_eq!(&g.links()[..old_links.len()], old_links.as_slice());
        assert_eq!(r.surveys()[0], old_survey);
        assert_eq!(r.labs()[3].completed(), 0);
        assert!(r.labs()[0].knows(Technology::PhaseAnchors));
        assert_eq!(
            c.societies()[0].supplies + c.societies()[3].supplies,
            parent.supplies
        );
        assert_eq!(
            c.societies()[0].credits + c.societies()[3].credits,
            parent.credits
        );
        assert_eq!(
            c.societies()[0].capacity_millions + c.societies()[3].capacity_millions,
            parent.capacity_millions
        );
        assert_eq!(t.records()[3].parent, Some(0));
        assert_eq!(
            t.branch_eligibility(&g, 0, 10),
            Err(TimelineError::Cooldown)
        );
        assert_eq!(
            t.branch_eligibility(&g, 3, 10),
            Err(TimelineError::Cooldown)
        );
    }
    #[test]
    fn merge_retires_source_rewires_neighbors_and_cancels_active_mission() {
        let mut g = fixture();
        let mut c = Civilisations::new(&g);
        let mut r = Research::new(&g);
        let mut t = Timeline::new(&g, 42);
        r.unlock_for_test(0, Technology::PhaseAnchors);
        r.unlock_for_test(1, Technology::SurveyProbes);
        c.mediate(0);
        c.mediate(0);
        c.step(&mut g, 1);
        let before = c.societies().to_vec();
        r.launch(&g, &c, 1, 1, 1, true).unwrap();
        let e = t.merge(&mut g, &mut c, &mut r, 0, 0, 2).unwrap();
        assert!(matches!(
            e.first(),
            Some(TimelineEvent::Merged {
                source: 1,
                into: 0,
                population: 1200,
                new_links: 1
            })
        ));
        assert_eq!(g.universes()[0].population_millions, 2400);
        assert_eq!(g.universes()[1].population_millions, 0);
        assert_eq!(t.records()[1].fate, Fate::Merged { tick: 2, into: 0 });
        assert_eq!(t.successor_chain(1), Some(vec![1, 0]));
        assert!(g.links()[0].separated && g.links()[1].separated);
        assert_eq!((g.links()[2].a, g.links()[2].b), (0, 2));
        assert_eq!(
            c.societies()[0].capacity_millions,
            before[0].capacity_millions + before[1].capacity_millions
        );
        assert_eq!(
            c.societies()[0].supplies,
            (before[0].supplies + before[1].supplies).min(STOCK_CAP)
        );
        assert_eq!(c.societies()[1].credits, 0);
        c.close_inactive(&g);
        r.cancel_inactive(&g, &c, 2);
        assert_eq!(
            r.surveys()[1].last_outcome,
            Some(ExpeditionOutcome::Cancelled)
        );
        assert_eq!(r.cancelled_expeditions(), 1);
        let entropy = t.entropy();
        t.after_tick(&g, 2);
        assert_eq!(t.entropy(), entropy); // a merge is not a collapse
        assert_eq!(t.survivor_population(&g), 3600);
    }
    #[test]
    fn death_scars_once_separated_links_do_not_propagate_and_purge_works() {
        let mut g = fixture();
        let mut t = Timeline::new(&g, 42);
        g.links[1].separated = true;
        g.links[1].pressure = 0;
        g.universes[1].collapsed = true;
        g.universes[1].stability = 0;
        g.links[0].pressure = 0;
        t.after_tick(&g, 10);
        assert_eq!(t.records()[1].fate, Fate::Collapsed { tick: 10 });
        assert_eq!(t.records()[0].scar, 70);
        assert_eq!(t.records()[2].scar, 0);
        assert_eq!(t.entropy(), 45);
        t.after_tick(&g, 11);
        assert_eq!(t.entropy(), 45);
        assert_eq!(t.records()[0].scar, 70);
        // This direct internal call tests the purge arithmetic; the public
        // intervention dispatcher prevents any action after campaign defeat.
        t.purge(&g, 0).unwrap();
        assert_eq!(t.entropy(), 0);
        assert_eq!(t.records()[0].scar, 25);
    }
    #[test]
    fn terminal_objectives_check_population_entropy_and_critical_links() {
        let mut g = fixture();
        let mut t = Timeline::new(&g, 42);
        t.after_tick(&g, CAMPAIGN_TICKS - 1);
        assert_eq!(t.status(), CampaignStatus::Ongoing);
        t.after_tick(&g, CAMPAIGN_TICKS);
        assert_eq!(t.status(), CampaignStatus::Victory);
        let mut t = Timeline::new(&g, 42);
        t.entropy = 701;
        t.after_tick(&g, CAMPAIGN_TICKS);
        assert_eq!(t.status(), CampaignStatus::Defeat(Defeat::Entropy));
        let mut t = Timeline::new(&g, 42);
        g.universes[0].population_millions = 400;
        t.after_tick(&g, 1);
        assert_eq!(t.status(), CampaignStatus::Ongoing);
        g.universes[1].collapsed = true;
        g.universes[1].stability = 0;
        t.after_tick(&g, 2);
        assert_eq!(t.status(), CampaignStatus::Defeat(Defeat::Population));
        let g = crate::generate(42, 16).unwrap();
        let mut g = g;
        for l in g.links.iter_mut().take(4) {
            l.pressure = 950;
        }
        let mut t = Timeline::new(&g, 1);
        t.after_tick(&g, CAMPAIGN_TICKS);
        assert_eq!(
            t.status(),
            CampaignStatus::Defeat(Defeat::CriticalIncursions)
        );
    }
}
