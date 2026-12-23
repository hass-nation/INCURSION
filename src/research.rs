//! Deterministic research, technology diffusion, and time-delayed expeditions.
use crate::{Civilisations, Doctrine, Graph, Relation, UniverseId};

pub const RESEARCH_GRANT_COST: u32 = 24;
pub const EXPEDITION_COST: u32 = 30;
pub const LOCAL_EXPEDITION_COST: u32 = 35;
pub const INSIGHT_CAP: u16 = 300;
pub const TECH_COUNT: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Technology {
    ResonanceMapping,
    GateLogistics,
    SurveyProbes,
    PhaseAnchors,
    CascadeShields,
    SupplySynthesis,
    SanctuaryNetworks,
    NullLattice,
}
impl Technology {
    pub const ALL: [Self; TECH_COUNT] = [
        Self::ResonanceMapping,
        Self::GateLogistics,
        Self::SurveyProbes,
        Self::PhaseAnchors,
        Self::CascadeShields,
        Self::SupplySynthesis,
        Self::SanctuaryNetworks,
        Self::NullLattice,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::ResonanceMapping => "Resonance mapping",
            Self::GateLogistics => "Gate logistics",
            Self::SurveyProbes => "Survey probes",
            Self::PhaseAnchors => "Phase anchors",
            Self::CascadeShields => "Cascade shields",
            Self::SupplySynthesis => "Supply synthesis",
            Self::SanctuaryNetworks => "Sanctuary networks",
            Self::NullLattice => "Null lattice",
        }
    }
    pub const fn cost(self) -> u16 {
        match self {
            Self::ResonanceMapping => 65,
            Self::GateLogistics => 60,
            Self::SurveyProbes => 95,
            Self::PhaseAnchors => 125,
            Self::CascadeShields => 165,
            Self::SupplySynthesis => 130,
            Self::SanctuaryNetworks => 135,
            Self::NullLattice => 240,
        }
    }
    pub const fn prerequisites(self) -> &'static [Self] {
        match self {
            Self::ResonanceMapping | Self::GateLogistics => &[],
            Self::SurveyProbes | Self::PhaseAnchors => &[Self::ResonanceMapping],
            Self::CascadeShields => &[Self::PhaseAnchors],
            Self::SupplySynthesis | Self::SanctuaryNetworks => &[Self::GateLogistics],
            Self::NullLattice => &[Self::CascadeShields, Self::SurveyProbes],
        }
    }
    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResearchError {
    UnknownTarget,
    InactiveTarget,
    AlreadyKnown,
    Prerequisites,
    RelicRequired,
    AlreadyPrioritised,
    NotDirected,
    AllKnown,
    InsightFull,
    Surveyed,
    ExpeditionActive,
    Cooldown,
    UnsafeRoute,
    BorderClosed,
    ResearchDisabled,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Laboratory {
    progress: [u16; TECH_COUNT],
    known: [bool; TECH_COUNT],
    pub current: Option<Technology>,
    pub directed: Option<Technology>,
    pub insight: u16,
    pub relics: u32,
    pub credits_spent: u64,
    pub shared_insight: u64,
    pub research_points: u64,
}
impl Laboratory {
    fn new() -> Self {
        Self {
            progress: [0; TECH_COUNT],
            known: [false; TECH_COUNT],
            current: None,
            directed: None,
            insight: 0,
            relics: 0,
            credits_spent: 0,
            shared_insight: 0,
            research_points: 0,
        }
    }
    pub fn knows(&self, tech: Technology) -> bool {
        self.known[tech.index()]
    }
    pub fn progress(&self, tech: Technology) -> u16 {
        self.progress[tech.index()]
    }
    pub fn completed(&self) -> usize {
        self.known.iter().filter(|&&x| x).count()
    }
    pub fn eligibility(&self, tech: Technology) -> Result<(), ResearchError> {
        if self.knows(tech) {
            return Err(ResearchError::AlreadyKnown);
        }
        if tech.prerequisites().iter().any(|&t| !self.knows(t)) {
            return Err(ResearchError::Prerequisites);
        }
        if tech == Technology::NullLattice && self.relics == 0 {
            return Err(ResearchError::RelicRequired);
        }
        Ok(())
    }
    fn add_insight(&mut self, points: u16) -> u16 {
        let gain = points.min(INSIGHT_CAP - self.insight);
        self.insight += gain;
        gain
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TechEffects {
    pub pressure_damping: i32,
    pub damage_reduction_percent: u32,
    pub shock_reduction_percent: u32,
    pub production_bonus: u64,
    pub evacuation_bonus: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpeditionOutcome {
    Surveyed,
    RelicRecovered,
    Failed,
    Cancelled,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expedition {
    pub origin: UniverseId,
    pub link: usize,
    pub started: u64,
    pub arrives: u64,
    pub attempt: u32,
    pub sponsored: bool,
    // Counter-based roll; no mutable RNG or frame timing enters the outcome.
    roll: u16,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurveyRecord {
    pub surveyed: bool,
    pub discovered_relic: bool,
    pub attempts: u32,
    pub cooldown_until: u64,
    pub last_outcome: Option<ExpeditionOutcome>,
    pub active: Option<Expedition>,
    signature: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResearchEvent {
    Discovered {
        universe: UniverseId,
        technology: Technology,
    },
    Directed {
        universe: UniverseId,
        technology: Technology,
    },
    Automatic {
        universe: UniverseId,
    },
    Grant {
        universe: UniverseId,
        points: u16,
    },
    Launched {
        universe: UniverseId,
        link: usize,
        arrives: u64,
        sponsored: bool,
    },
    Returned {
        universe: UniverseId,
        link: usize,
        outcome: ExpeditionOutcome,
        insight: u16,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Research {
    labs: Vec<Laboratory>,
    surveys: Vec<SurveyRecord>,
    active_origin: Vec<Option<usize>>,
    completed_expeditions: u64,
    failed_expeditions: u64,
    cancelled_expeditions: u64,
}

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
fn route_open(graph: &Graph, link: usize) -> bool {
    let l = &graph.links()[link];
    !l.separated && !graph.universes()[l.a].collapsed && !graph.universes()[l.b].collapsed
}

impl Research {
    pub(crate) fn new(graph: &Graph) -> Self {
        let surveys = graph
            .links()
            .iter()
            .map(|l| Self::new_survey(graph, l))
            .collect();
        Self {
            labs: vec![Laboratory::new(); graph.universes().len()],
            surveys,
            active_origin: vec![None; graph.universes().len()],
            completed_expeditions: 0,
            failed_expeditions: 0,
            cancelled_expeditions: 0,
        }
    }
    fn new_survey(graph: &Graph, l: &crate::Link) -> SurveyRecord {
        let a = &graph.universes()[l.a];
        let b = &graph.universes()[l.b];
        let signature = mix((l.a as u64) << 48
            ^ (l.b as u64) << 32
            ^ (a.phase as u64) << 20
            ^ (b.phase as u64) << 10
            ^ u64::from(l.weight));
        SurveyRecord {
            surveyed: false,
            discovered_relic: false,
            attempts: 0,
            cooldown_until: 0,
            last_outcome: None,
            active: None,
            signature,
        }
    }
    pub(crate) fn extend_graph(&mut self, graph: &Graph) {
        self.labs
            .resize_with(graph.universes().len(), Laboratory::new);
        self.active_origin.resize(graph.universes().len(), None);
        for l in &graph.links()[self.surveys.len()..] {
            self.surveys.push(Self::new_survey(graph, l));
        }
    }
    #[cfg(test)]
    pub(crate) fn unlock_for_test(&mut self, id: UniverseId, t: Technology) {
        for &p in t.prerequisites() {
            self.unlock_for_test(id, p);
        }
        self.labs[id].known[t.index()] = true;
        self.labs[id].progress[t.index()] = t.cost();
    }
    pub(crate) fn bonus_insight(&mut self, world: UniverseId, points: u16) {
        self.labs[world].add_insight(points);
    }
    pub(crate) fn recover_archive(&mut self, world: UniverseId) -> u16 {
        let lab = &mut self.labs[world];
        lab.relics = lab.relics.saturating_add(1);
        lab.add_insight(45)
    }
    pub fn labs(&self) -> &[Laboratory] {
        &self.labs
    }
    pub fn surveys(&self) -> &[SurveyRecord] {
        &self.surveys
    }
    pub fn successful_expeditions(&self) -> u64 {
        self.completed_expeditions
    }
    pub fn failed_expeditions(&self) -> u64 {
        self.failed_expeditions
    }
    pub fn cancelled_expeditions(&self) -> u64 {
        self.cancelled_expeditions
    }
    pub fn effects(&self, id: UniverseId) -> TechEffects {
        let lab = &self.labs[id];
        TechEffects {
            pressure_damping: i32::from(lab.knows(Technology::ResonanceMapping)) * 1
                + i32::from(lab.knows(Technology::PhaseAnchors)) * 5
                + i32::from(lab.knows(Technology::NullLattice)) * 9,
            damage_reduction_percent: u32::from(lab.knows(Technology::PhaseAnchors)) * 12
                + u32::from(lab.knows(Technology::NullLattice)) * 15,
            shock_reduction_percent: u32::from(lab.knows(Technology::CascadeShields)) * 35
                + u32::from(lab.knows(Technology::NullLattice)) * 15,
            production_bonus: u64::from(lab.knows(Technology::SupplySynthesis)) * 25,
            evacuation_bonus: u32::from(lab.knows(Technology::GateLogistics)) * 150
                + u32::from(lab.knows(Technology::SanctuaryNetworks)) * 250,
        }
    }

    pub(crate) fn direct(
        &mut self,
        graph: &Graph,
        id: UniverseId,
        technology: Technology,
    ) -> Result<ResearchEvent, ResearchError> {
        let u = graph
            .universes()
            .get(id)
            .ok_or(ResearchError::UnknownTarget)?;
        if u.collapsed {
            return Err(ResearchError::InactiveTarget);
        }
        let lab = &mut self.labs[id];
        lab.eligibility(technology)?;
        if lab.directed == Some(technology) {
            return Err(ResearchError::AlreadyPrioritised);
        }
        lab.directed = Some(technology);
        lab.current = Some(technology);
        Ok(ResearchEvent::Directed {
            universe: id,
            technology,
        })
    }
    pub(crate) fn automatic(
        &mut self,
        graph: &Graph,
        id: UniverseId,
    ) -> Result<ResearchEvent, ResearchError> {
        let u = graph
            .universes()
            .get(id)
            .ok_or(ResearchError::UnknownTarget)?;
        if u.collapsed {
            return Err(ResearchError::InactiveTarget);
        }
        let lab = &mut self.labs[id];
        if lab.directed.is_none() {
            return Err(ResearchError::NotDirected);
        }
        lab.directed = None;
        lab.current = None;
        Ok(ResearchEvent::Automatic { universe: id })
    }
    pub(crate) fn grant(
        &mut self,
        graph: &Graph,
        id: UniverseId,
    ) -> Result<ResearchEvent, ResearchError> {
        let u = graph
            .universes()
            .get(id)
            .ok_or(ResearchError::UnknownTarget)?;
        if u.collapsed {
            return Err(ResearchError::InactiveTarget);
        }
        let lab = &mut self.labs[id];
        if lab.completed() == TECH_COUNT {
            return Err(ResearchError::AllKnown);
        }
        if lab.insight == INSIGHT_CAP {
            return Err(ResearchError::InsightFull);
        }
        let points = lab.add_insight(35);
        Ok(ResearchEvent::Grant {
            universe: id,
            points,
        })
    }
    pub fn expedition_eligibility(
        &self,
        graph: &Graph,
        civic: &Civilisations,
        id: UniverseId,
        link: usize,
        tick: u64,
    ) -> Result<(), ResearchError> {
        let u = graph
            .universes()
            .get(id)
            .ok_or(ResearchError::UnknownTarget)?;
        let l = graph
            .links()
            .get(link)
            .ok_or(ResearchError::UnknownTarget)?;
        if !route_open(graph, link) || u.collapsed || (l.a != id && l.b != id) {
            return Err(ResearchError::InactiveTarget);
        }
        if !self.labs[id].knows(Technology::SurveyProbes) {
            return Err(ResearchError::Prerequisites);
        }
        let survey = &self.surveys[link];
        if survey.surveyed {
            return Err(ResearchError::Surveyed);
        }
        if survey.active.is_some() || self.active_origin[id].is_some() {
            return Err(ResearchError::ExpeditionActive);
        }
        if tick < survey.cooldown_until {
            return Err(ResearchError::Cooldown);
        }
        if l.pressure > 750 || u.stability < 500 {
            return Err(ResearchError::UnsafeRoute);
        }
        if civic.diplomacy()[link].relation == Relation::Closed {
            return Err(ResearchError::BorderClosed);
        }
        Ok(())
    }
    pub(crate) fn launch(
        &mut self,
        graph: &Graph,
        civic: &Civilisations,
        id: UniverseId,
        link: usize,
        tick: u64,
        sponsored: bool,
    ) -> Result<ResearchEvent, ResearchError> {
        self.expedition_eligibility(graph, civic, id, link, tick)?;
        let s = &mut self.surveys[link];
        s.attempts = s.attempts.saturating_add(1);
        let l = &graph.links()[link];
        let arrives = tick.saturating_add(4 + u64::from(l.pressure) / 200);
        let roll =
            (mix(s.signature ^ u64::from(s.attempts).wrapping_mul(0x9e3779b97f4a7c15) ^ id as u64)
                % 1000) as u16;
        s.active = Some(Expedition {
            origin: id,
            link,
            started: tick,
            arrives,
            attempt: s.attempts,
            sponsored,
            roll,
        });
        self.active_origin[id] = Some(link);
        Ok(ResearchEvent::Launched {
            universe: id,
            link,
            arrives,
            sponsored,
        })
    }

    fn finish(
        &mut self,
        graph: &Graph,
        civic: &Civilisations,
        tick: u64,
        cancel_only: bool,
    ) -> Vec<ResearchEvent> {
        let mut events = Vec::new();
        for (index, s) in self.surveys.iter_mut().enumerate() {
            let Some(m) = s.active.as_ref() else { continue };
            let closed =
                !route_open(graph, index) || civic.diplomacy()[index].relation == Relation::Closed;
            if !closed && (cancel_only || tick < m.arrives) {
                continue;
            }
            let m = s.active.take().unwrap();
            self.active_origin[m.origin] = None;
            let l = &graph.links()[index];
            let hazard = u32::from(l.pressure) / 2
                + u32::from(1000 - graph.universes()[m.origin].stability) / 3;
            let risk = hazard
                .saturating_sub(if self.labs[m.origin].knows(Technology::GateLogistics) {
                    110
                } else {
                    0
                })
                .min(900);
            let outcome = if closed {
                self.cancelled_expeditions = self.cancelled_expeditions.saturating_add(1);
                ExpeditionOutcome::Cancelled
            } else if u32::from(m.roll) < risk {
                self.failed_expeditions = self.failed_expeditions.saturating_add(1);
                ExpeditionOutcome::Failed
            } else {
                self.completed_expeditions = self.completed_expeditions.saturating_add(1);
                s.surveyed = true;
                // A route carries at most one rare discovery, fixed at generation.
                if mix(s.signature ^ 0x4d1c_0b33_fed9_081b) % 4 == 0 {
                    s.discovered_relic = true;
                    self.labs[m.origin].relics = self.labs[m.origin].relics.saturating_add(1);
                    ExpeditionOutcome::RelicRecovered
                } else {
                    ExpeditionOutcome::Surveyed
                }
            };
            let reward = match outcome {
                ExpeditionOutcome::Surveyed => 25,
                ExpeditionOutcome::RelicRecovered => 60,
                _ => 0,
            };
            let insight = self.labs[m.origin].add_insight(reward);
            s.cooldown_until = tick.saturating_add(8);
            s.last_outcome = Some(outcome);
            events.push(ResearchEvent::Returned {
                universe: m.origin,
                link: index,
                outcome,
                insight,
            });
        }
        events
    }
    pub(crate) fn cancel_inactive(
        &mut self,
        graph: &Graph,
        civic: &Civilisations,
        tick: u64,
    ) -> Vec<ResearchEvent> {
        for u in graph.universes() {
            if u.collapsed {
                self.labs[u.id].current = None;
                self.labs[u.id].directed = None;
            }
        }
        self.finish(graph, civic, tick, true)
    }

    fn choose(
        lab: &Laboratory,
        doctrine: Doctrine,
        threat: u16,
        supplies: u32,
    ) -> Option<Technology> {
        Technology::ALL
            .into_iter()
            .filter(|&t| lab.eligibility(t).is_ok())
            .max_by_key(|&t| {
                let priority = match t {
                    Technology::ResonanceMapping => {
                        if doctrine == Doctrine::Mercantile {
                            50
                        } else {
                            80
                        }
                    }
                    Technology::GateLogistics => {
                        if doctrine == Doctrine::Mercantile {
                            85
                        } else {
                            55
                        }
                    }
                    Technology::SurveyProbes => {
                        if lab.relics == 0 {
                            85
                        } else {
                            55
                        }
                    }
                    Technology::PhaseAnchors => 80 + i32::from(threat) / 25,
                    Technology::CascadeShields => 60 + i32::from(threat) / 20,
                    Technology::SupplySynthesis => {
                        if supplies < 100 {
                            115
                        } else {
                            65
                        }
                    }
                    Technology::SanctuaryNetworks => {
                        if doctrine == Doctrine::Custodian {
                            75
                        } else {
                            50
                        }
                    }
                    Technology::NullLattice => 150,
                };
                (
                    priority + i32::from(lab.progress(t)) / 4,
                    std::cmp::Reverse(t),
                )
            })
    }

    /// Process previous missions, choose/fund one project per living world, then launch
    /// autonomous surveys. Discoveries become effective on subsequent engine phases.
    pub(crate) fn step(
        &mut self,
        graph: &Graph,
        civic: &mut Civilisations,
        tick: u64,
    ) -> Vec<ResearchEvent> {
        self.step_with_chronicle(graph, civic, tick, None)
    }
    pub(crate) fn step_with_chronicle(
        &mut self,
        graph: &Graph,
        civic: &mut Civilisations,
        tick: u64,
        chronicle: Option<&crate::Chronicle>,
    ) -> Vec<ResearchEvent> {
        let mut events = self.finish(graph, civic, tick, false);
        let mut threats = vec![0u16; self.labs.len()];
        for (index, l) in graph.links().iter().enumerate() {
            if route_open(graph, index) {
                threats[l.a] = threats[l.a].max(l.pressure);
                threats[l.b] = threats[l.b].max(l.pressure);
            }
        }
        let known: Vec<_> = self.labs.iter().map(|l| l.known).collect();
        let projects: Vec<_> = graph
            .universes()
            .iter()
            .map(|u| {
                let lab = &self.labs[u.id];
                let c = &civic.societies()[u.id];
                if u.collapsed {
                    None
                } else {
                    lab.directed
                        .filter(|&t| lab.eligibility(t).is_ok())
                        .or_else(|| Self::choose(lab, c.doctrine, threats[u.id], c.supplies))
                }
            })
            .collect();
        let mut shared = vec![false; self.labs.len()];
        for (index, l) in graph.links().iter().enumerate() {
            if route_open(graph, index) && civic.diplomacy()[index].relation == Relation::Accord {
                if let Some(t) = projects[l.a] {
                    shared[l.a] |= known[l.b][t.index()];
                }
                if let Some(t) = projects[l.b] {
                    shared[l.b] |= known[l.a][t.index()];
                }
            }
        }
        for u in graph.universes() {
            let lab = &mut self.labs[u.id];
            lab.current = projects[u.id];
            let Some(t) = lab.current else { continue };
            let c = &mut civic.societies_mut()[u.id];
            if c.cohesion < 200 {
                continue;
            }
            // Research competes with government maintenance for the same credits.
            let invest = if c.credits >= 18 { 2 } else { 0 };
            c.credits -= invest;
            lab.credits_spent = lab.credits_spent.saturating_add(u64::from(invest));
            let base = 1
                + u.stability / 350
                + c.cohesion / 400
                + invest as u16
                + chronicle.map_or(0, |c| c.research_bonus(u.id, t));
            let shared_points = if shared[u.id] { 2 } else { 0 };
            let bonus = lab.insight.min(8);
            let room = t.cost() - lab.progress(t);
            let regular = (base + shared_points).min(room);
            let applied_bonus = bonus.min(room - regular);
            lab.insight -= applied_bonus;
            lab.shared_insight = lab
                .shared_insight
                .saturating_add(u64::from(regular.saturating_sub(base)));
            lab.research_points = lab
                .research_points
                .saturating_add(u64::from(regular + applied_bonus));
            lab.progress[t.index()] += regular + applied_bonus;
            if lab.progress(t) == t.cost() {
                lab.known[t.index()] = true;
                if t == Technology::SanctuaryNetworks {
                    c.capacity_millions =
                        c.capacity_millions.saturating_add(c.capacity_millions / 4);
                }
                lab.current = None;
                if lab.directed == Some(t) {
                    lab.directed = None;
                }
                events.push(ResearchEvent::Discovered {
                    universe: u.id,
                    technology: t,
                });
            }
        }
        // Rotating world priority matters when both ends want the same unsurveyed route.
        let count = self.labs.len();
        if tick % 4 == 0 {
            for offset in 0..count {
                let id = ((tick % count as u64) as usize + offset) % count;
                if graph.universes()[id].collapsed
                    || civic.societies()[id].credits < LOCAL_EXPEDITION_COST + 25
                {
                    continue;
                }
                let choice = graph.adjacent[id]
                    .iter()
                    .copied()
                    .filter(|&link| {
                        self.expedition_eligibility(graph, civic, id, link, tick)
                            .is_ok()
                    })
                    .min_by_key(|&link| (graph.links()[link].pressure, link));
                if let Some(link) = choice {
                    if let Ok(e) = self.launch(graph, civic, id, link, tick, false) {
                        civic.societies_mut()[id].credits -= LOCAL_EXPEDITION_COST;
                        events.push(e);
                    }
                }
            }
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Link, Universe};

    fn graph(pressure: u16) -> Graph {
        Graph::new(
            (0..3)
                .map(|id| Universe {
                    id,
                    name: format!("T{id}"),
                    position: [id as i32, 0],
                    phase: 0,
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
                    pressure,
                    separated: false,
                },
                Link {
                    a: 0,
                    b: 2,
                    weight: 800,
                    pressure,
                    separated: false,
                },
            ],
        )
        .unwrap()
    }
    fn unlock(lab: &mut Laboratory, t: Technology) {
        for &p in t.prerequisites() {
            unlock(lab, p);
        }
        lab.progress[t.index()] = t.cost();
        lab.known[t.index()] = true;
    }
    #[test]
    fn prerequisite_graph_and_relic_gate() {
        let mut lab = Laboratory::new();
        for t in Technology::ALL {
            assert!(t.prerequisites().iter().all(|&p| p < t));
        }
        assert_eq!(
            lab.eligibility(Technology::NullLattice),
            Err(ResearchError::Prerequisites)
        );
        unlock(&mut lab, Technology::CascadeShields);
        unlock(&mut lab, Technology::SurveyProbes);
        assert_eq!(
            lab.eligibility(Technology::NullLattice),
            Err(ResearchError::RelicRequired)
        );
        lab.relics = 1;
        assert!(lab.eligibility(Technology::NullLattice).is_ok());
    }
    #[test]
    fn directed_research_preserves_progress_and_consumes_credit_and_insight() {
        let g = graph(0);
        let mut civic = Civilisations::new(&g);
        let mut r = Research::new(&g);
        r.direct(&g, 0, Technology::GateLogistics).unwrap();
        r.grant(&g, 0).unwrap();
        let old_credit = civic.societies()[0].credits;
        r.step(&g, &mut civic, 1);
        let old_progress = r.labs[0].progress(Technology::GateLogistics);
        assert!(old_progress > 8);
        assert_eq!(r.labs[0].insight, 27);
        assert_eq!(civic.societies()[0].credits, old_credit - 2);
        r.direct(&g, 0, Technology::ResonanceMapping).unwrap();
        r.step(&g, &mut civic, 2);
        assert_eq!(r.labs[0].progress(Technology::GateLogistics), old_progress);
        r.direct(&g, 0, Technology::GateLogistics).unwrap();
        for tick in 3..15 {
            r.step(&g, &mut civic, tick);
        }
        assert!(r.labs[0].knows(Technology::GateLogistics));
        assert_eq!(
            r.labs[0].progress(Technology::GateLogistics),
            Technology::GateLogistics.cost()
        );
    }
    #[test]
    fn knowledge_diffusion_is_capped_and_requires_accord() {
        let mut g = graph(0);
        let mut civic = Civilisations::new(&g);
        let mut r = Research::new(&g);
        for idx in 0..2 {
            civic.mediate(idx);
            civic.mediate(idx);
        }
        civic.step(&mut g, 1);
        assert!(civic
            .diplomacy()
            .iter()
            .all(|d| d.relation == Relation::Accord));
        unlock(&mut r.labs[1], Technology::ResonanceMapping);
        unlock(&mut r.labs[2], Technology::ResonanceMapping);
        r.direct(&g, 0, Technology::ResonanceMapping).unwrap();
        r.step(&g, &mut civic, 1);
        assert_eq!(r.labs[0].shared_insight, 2);
    }
    #[test]
    fn survey_has_duration_exclusivity_and_unique_relic() {
        let g = graph(0);
        let civic = Civilisations::new(&g);
        let mut r = Research::new(&g);
        unlock(&mut r.labs[0], Technology::SurveyProbes);
        unlock(&mut r.labs[1], Technology::SurveyProbes);
        r.surveys[0].signature = (0..100)
            .find(|&s| mix(s ^ 0x4d1c_0b33_fed9_081b) % 4 == 0)
            .unwrap();
        r.launch(&g, &civic, 0, 0, 10, true).unwrap();
        assert_eq!(
            r.expedition_eligibility(&g, &civic, 1, 0, 10),
            Err(ResearchError::ExpeditionActive)
        );
        assert_eq!(
            r.expedition_eligibility(&g, &civic, 0, 1, 10),
            Err(ResearchError::ExpeditionActive)
        );
        assert!(r.finish(&g, &civic, 13, false).is_empty());
        let events = r.finish(&g, &civic, 14, false);
        assert_eq!(
            events,
            vec![ResearchEvent::Returned {
                universe: 0,
                link: 0,
                outcome: ExpeditionOutcome::RelicRecovered,
                insight: 60
            }]
        );
        assert_eq!(r.labs[0].relics, 1);
        assert_eq!(r.successful_expeditions(), 1);
        assert!(r.finish(&g, &civic, 20, false).is_empty());
        assert_eq!(
            r.expedition_eligibility(&g, &civic, 1, 0, 20),
            Err(ResearchError::Surveyed)
        );
    }
    #[test]
    fn failed_mission_cooldown_and_cancellation_release_origin() {
        let mut g = graph(700);
        let mut civic = Civilisations::new(&g);
        let mut r = Research::new(&g);
        unlock(&mut r.labs[0], Technology::SurveyProbes);
        r.launch(&g, &civic, 0, 0, 1, true).unwrap();
        r.surveys[0].active.as_mut().unwrap().roll = 0;
        let arrives = r.surveys[0].active.as_ref().unwrap().arrives;
        assert!(matches!(
            r.finish(&g, &civic, arrives, false).as_slice(),
            [ResearchEvent::Returned {
                outcome: ExpeditionOutcome::Failed,
                ..
            }]
        ));
        assert_eq!(
            r.expedition_eligibility(&g, &civic, 0, 0, arrives),
            Err(ResearchError::Cooldown)
        );
        r.launch(&g, &civic, 0, 1, arrives, true).unwrap();
        g.links[1].separated = true;
        g.links[1].pressure = 0;
        civic.close_inactive(&g);
        assert!(matches!(
            r.cancel_inactive(&g, &civic, arrives).as_slice(),
            [ResearchEvent::Returned {
                outcome: ExpeditionOutcome::Cancelled,
                ..
            }]
        ));
        assert_eq!(r.cancelled_expeditions(), 1);
        assert_eq!(r.failed_expeditions(), 1);
        assert!(r.active_origin[0].is_none());
        assert_eq!(r.labs[0].insight, 0);
    }
    #[test]
    fn technology_effects_stack_without_zeroing_damage() {
        let g = graph(0);
        let mut r = Research::new(&g);
        assert_eq!(r.effects(0), TechEffects::default());
        unlock(&mut r.labs[0], Technology::NullLattice);
        unlock(&mut r.labs[0], Technology::SupplySynthesis);
        unlock(&mut r.labs[0], Technology::SanctuaryNetworks);
        let e = r.effects(0);
        assert_eq!(e.pressure_damping, 15);
        assert_eq!(e.damage_reduction_percent, 27);
        assert_eq!(e.shock_reduction_percent, 50);
        assert_eq!(e.production_bonus, 25);
        assert_eq!(e.evacuation_bonus, 400);
    }
}
