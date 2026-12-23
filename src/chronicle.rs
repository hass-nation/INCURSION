//! Deterministic cultural identities and branching crisis histories. These systems
//! are enabled only in ruleset 9; no presentation clock or mutable RNG is used.
use crate::{CrisisChoice, Graph, Technology, Timeline, UniverseId, ENERGY_CAP};

const PERIOD: u64 = 12;
const RESPONSE_WINDOW: u64 = 5;
const EFFECT_DURATION: u64 = 8;
pub const SPECIALISATION_COST: u16 = 36;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Culture {
    Assembly,
    Exchange,
    Enclave,
    Observatory,
}
impl Culture {
    pub fn name(self) -> &'static str {
        match self {
            Self::Assembly => "Assembly",
            Self::Exchange => "Exchange",
            Self::Enclave => "Enclave",
            Self::Observatory => "Observatory",
        }
    }
    fn openness(self) -> i16 {
        match self {
            Self::Assembly => 2,
            Self::Exchange => 1,
            Self::Enclave => -2,
            Self::Observatory => 0,
        }
    }
    pub fn affinity(self) -> &'static [Technology] {
        use Technology::*;
        match self {
            Self::Assembly => &[GateLogistics, SanctuaryNetworks],
            Self::Exchange => &[GateLogistics, SupplySynthesis],
            Self::Enclave => &[PhaseAnchors, CascadeShields],
            Self::Observatory => &[ResonanceMapping, SurveyProbes, NullLattice],
        }
    }
    pub fn specialisation(self) -> &'static str {
        match self {
            Self::Assembly => "Continuity flotilla",
            Self::Exchange => "Resonant foundries",
            Self::Enclave => "Citadel lattice",
            Self::Observatory => "Phase cartography",
        }
    }
    pub fn specialisation_effect(self) -> &'static str {
        match self {
            Self::Assembly => "+200M evacuation capacity per transfer",
            Self::Exchange => "+20 production efficiency",
            Self::Enclave => "Additional 15% collapse shock reduction",
            Self::Observatory => "Additional 4 pressure damping",
        }
    }
    pub fn history(self) -> &'static str {
        match self {
            Self::Assembly => {
                "Founded by dispersed settlements that united through refuge corridors."
            }
            Self::Exchange => "Trade leagues made passage rights their first common law.",
            Self::Enclave => "A sequence of failed crossings led to sealed civic borders.",
            Self::Observatory => {
                "Independent observatories united to catalogue divergent histories."
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub name: String,
    pub culture: Culture,
    pub founding_cycle: u16,
    pub signature: u64,
    pub parent: Option<UniverseId>,
    pub specialisation_progress: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncidentKind {
    PhaseStorm,
    RefugeCorridor,
    ArchiveSignal,
}
impl IncidentKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::PhaseStorm => "Phase storm",
            Self::RefugeCorridor => "Refuge corridor",
            Self::ArchiveSignal => "Archive signal",
        }
    }
    pub fn dilemma(self) -> &'static str {
        match self {
            Self::PhaseStorm => "Anchor the fault or harvest its unstable resonance.",
            Self::RefugeCorridor => "Supply the corridor or divert its reserves.",
            Self::ArchiveSignal => "Safeguard a living archive or strip its resonance cores.",
        }
    }
    pub fn cost(self) -> u32 {
        match self {
            Self::PhaseStorm => 24,
            Self::RefugeCorridor => 18,
            Self::ArchiveSignal => 20,
        }
    }
    // Instant relief, instant surge, protected per-tick relief, exploited per-tick surge.
    pub fn effects(self) -> (u16, u16, i32, i32) {
        match self {
            Self::PhaseStorm => (140, 100, 8, 9),
            Self::RefugeCorridor => (70, 60, 4, 6),
            Self::ArchiveSignal => (90, 80, 6, 7),
        }
    }
    pub fn extra_effects(self) -> &'static str {
        match self {
            Self::PhaseStorm => "Pressure effects only",
            Self::RefugeCorridor => {
                "Protect +180 supplies/+80 cohesion; exploit -100 supplies/-80 cohesion"
            }
            Self::ArchiveSignal => "Protect +35 local research insight (capped)",
        }
    }
    pub fn insight(self) -> u16 {
        match self {
            Self::PhaseStorm => 0,
            Self::RefugeCorridor => 0,
            Self::ArchiveSignal => 35,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncidentState {
    Pending,
    Protected { tick: u64, until: u64 },
    Exploited { tick: u64, until: u64 },
    Expired { tick: u64 },
    LostRoute { tick: u64 },
    CampaignEnded { tick: u64 },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incident {
    pub id: usize,
    pub kind: IncidentKind,
    pub world: UniverseId,
    pub link: usize,
    pub opened: u64,
    pub deadline: u64,
    pub state: IncidentState,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChronicleError {
    Disabled,
    UnknownIncident,
    Closed,
    LostRoute,
    InsufficientEnergy,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChronicleEvent {
    Specialised {
        world: UniverseId,
        culture: Culture,
    },
    Opened {
        id: usize,
        kind: IncidentKind,
        world: UniverseId,
        link: usize,
    },
    Resolved {
        id: usize,
        choice: CrisisChoice,
        until: u64,
    },
    Expired {
        id: usize,
    },
    LostRoute {
        id: usize,
    },
    CampaignEnded {
        id: usize,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chronicle {
    seed: u64,
    identities: Vec<Identity>,
    incidents: Vec<Incident>,
}
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
fn open(graph: &Graph, link: usize) -> bool {
    let l = &graph.links()[link];
    !l.separated && !graph.universes()[l.a].collapsed && !graph.universes()[l.b].collapsed
}
impl Chronicle {
    pub(crate) fn new(seed: u64, timeline: &Timeline) -> Self {
        let mut state = Self {
            seed,
            identities: Vec::new(),
            incidents: Vec::new(),
        };
        state.sync_identities(timeline);
        state
    }
    pub(crate) fn sync_identities(&mut self, timeline: &Timeline) {
        let first = [
            "Lumen", "Nacre", "Eidolon", "Vela", "Fallow", "Meridian", "Axiom", "Umbra",
        ];
        let second = [
            "Reach", "Basin", "Spire", "Haven", "Weave", "Crown", "Vault", "March",
        ];
        for (id, record) in timeline
            .records()
            .iter()
            .enumerate()
            .skip(self.identities.len())
        {
            let ancestry = record
                .parent
                .map_or(self.seed, |p| self.identities[p].signature);
            let signature = mix(ancestry
                ^ (id as u64).wrapping_mul(0x9e3779b97f4a7c15)
                ^ record.born.rotate_left(23));
            let culture = record.parent.map_or_else(
                || match (signature >> 12) % 4 {
                    0 => Culture::Assembly,
                    1 => Culture::Exchange,
                    2 => Culture::Enclave,
                    _ => Culture::Observatory,
                },
                |p| self.identities[p].culture,
            );
            self.identities.push(Identity {
                name: format!(
                    "{} {}-{id:03}",
                    first[(signature & 7) as usize],
                    second[((signature >> 3) & 7) as usize]
                ),
                culture,
                founding_cycle: record
                    .parent
                    .map_or(100 + ((signature >> 24) % 900) as u16, |p| {
                        self.identities[p].founding_cycle
                    }),
                signature,
                parent: record.parent,
                specialisation_progress: 0,
            });
        }
    }
    pub fn identities(&self) -> &[Identity] {
        &self.identities
    }
    pub fn incidents(&self) -> &[Incident] {
        &self.incidents
    }
    pub fn pending(&self) -> Option<&Incident> {
        self.incidents
            .iter()
            .find(|i| i.state == IncidentState::Pending)
    }
    pub fn trust_bias(&self, a: UniverseId, b: UniverseId) -> i16 {
        (self.identities[a].culture.openness() + self.identities[b].culture.openness()) / 2
    }
    pub fn research_bonus(&self, world: UniverseId, tech: Technology) -> u16 {
        u16::from(self.identities[world].culture.affinity().contains(&tech)) * 2
    }
    pub fn specialisation_effects(&self, world: UniverseId) -> crate::TechEffects {
        let i = &self.identities[world];
        let mut e = crate::TechEffects::default();
        if i.specialisation_progress == SPECIALISATION_COST {
            match i.culture {
                Culture::Assembly => e.evacuation_bonus = 200,
                Culture::Exchange => e.production_bonus = 20,
                Culture::Enclave => e.shock_reduction_percent = 15,
                Culture::Observatory => e.pressure_damping = 4,
            }
        }
        e
    }
    /// A fourth layer of research after the culture's entire affinity path.
    /// The local society, not the Authority, pays two credits per active tick.
    pub(crate) fn advance_specialisations(
        &mut self,
        graph: &Graph,
        civic: &mut crate::Civilisations,
        research: &crate::Research,
    ) -> Vec<ChronicleEvent> {
        let mut events = Vec::new();
        for (id, i) in self.identities.iter_mut().enumerate() {
            if graph.universes()[id].collapsed
                || i.specialisation_progress == SPECIALISATION_COST
                || !i
                    .culture
                    .affinity()
                    .iter()
                    .all(|&t| research.labs()[id].knows(t))
            {
                continue;
            }
            let society = &mut civic.societies_mut()[id];
            if society.credits < 2 || society.cohesion < 200 {
                continue;
            }
            society.credits -= 2;
            i.specialisation_progress =
                (i.specialisation_progress + 1 + society.cohesion / 500).min(SPECIALISATION_COST);
            if i.specialisation_progress == SPECIALISATION_COST {
                events.push(ChronicleEvent::Specialised {
                    world: id,
                    culture: i.culture,
                });
            }
        }
        events
    }
    pub fn pressure_bias(&self, link: usize, tick: u64) -> i32 {
        self.incidents
            .iter()
            .filter(|i| i.link == link)
            .map(|i| {
                let (_, _, relief, surge) = i.kind.effects();
                match i.state {
                    IncidentState::Protected { tick: start, until }
                        if tick > start && tick <= until =>
                    {
                        -relief
                    }
                    IncidentState::Exploited { tick: start, until }
                        if tick > start && tick <= until =>
                    {
                        surge
                    }
                    _ => 0,
                }
            })
            .sum()
    }
    pub(crate) fn sync_routes(
        &mut self,
        graph: &Graph,
        tick: u64,
        ended: bool,
    ) -> Vec<ChronicleEvent> {
        let mut events = Vec::new();
        for i in &mut self.incidents {
            if i.state != IncidentState::Pending {
                continue;
            }
            if !open(graph, i.link) {
                i.state = IncidentState::LostRoute { tick };
                events.push(ChronicleEvent::LostRoute { id: i.id });
            } else if ended {
                i.state = IncidentState::CampaignEnded { tick };
                events.push(ChronicleEvent::CampaignEnded { id: i.id });
            }
        }
        events
    }
    pub(crate) fn before_tick(&mut self, graph: &mut Graph, tick: u64) -> Vec<ChronicleEvent> {
        let mut events = self.sync_routes(graph, tick, false);
        for i in &mut self.incidents {
            if i.state == IncidentState::Pending && tick >= i.deadline {
                i.state = IncidentState::Expired { tick };
                let (_, surge, _, _) = i.kind.effects();
                events.push(ChronicleEvent::Expired { id: i.id });
                // Apply before physics so the ordinary cascade and objective checks see it.
                let l = &mut graph.links[i.link];
                l.pressure = (l.pressure + surge / 2).min(1000);
            }
        }
        events
    }
    pub(crate) fn after_tick(
        &mut self,
        graph: &mut Graph,
        tick: u64,
        ended: bool,
    ) -> Vec<ChronicleEvent> {
        let mut events = self.sync_routes(graph, tick, ended);
        if ended {
            return events;
        }
        if tick % PERIOD != 0 || self.pending().is_some() {
            return events;
        }
        let selector = mix(self.seed ^ tick.wrapping_mul(0xe7037ed1a0b428db));
        let kind = match (selector >> 16) % 3 {
            0 => IncidentKind::PhaseStorm,
            1 => IncidentKind::RefugeCorridor,
            _ => IncidentKind::ArchiveSignal,
        };
        let Some((link, l)) = graph
            .links()
            .iter()
            .enumerate()
            .filter(|(id, _)| open(graph, *id))
            .max_by_key(|(id, l)| {
                let a = &graph.universes()[l.a];
                let b = &graph.universes()[l.b];
                let priority = match kind {
                    IncidentKind::PhaseStorm => u64::from(l.pressure),
                    IncidentKind::RefugeCorridor => u64::from(1000 - a.stability.min(b.stability)),
                    IncidentKind::ArchiveSignal => u64::from(l.weight),
                };
                (priority, mix(selector ^ *id as u64), std::cmp::Reverse(*id))
            })
        else {
            return events;
        };
        let world =
            if (graph.universes()[l.a].stability, l.a) <= (graph.universes()[l.b].stability, l.b) {
                l.a
            } else {
                l.b
            };
        let id = self.incidents.len();
        self.incidents.push(Incident {
            id,
            kind,
            world,
            link,
            opened: tick,
            deadline: tick + RESPONSE_WINDOW,
            state: IncidentState::Pending,
        });
        events.push(ChronicleEvent::Opened {
            id,
            kind,
            world,
            link,
        });
        events
    }
    pub(crate) fn resolve(
        &mut self,
        graph: &mut Graph,
        energy: &mut u32,
        tick: u64,
        id: usize,
        choice: CrisisChoice,
    ) -> Result<(ChronicleEvent, IncidentKind, UniverseId), ChronicleError> {
        let i = self
            .incidents
            .get_mut(id)
            .ok_or(ChronicleError::UnknownIncident)?;
        if i.state != IncidentState::Pending || tick >= i.deadline {
            return Err(ChronicleError::Closed);
        }
        if !open(graph, i.link) {
            return Err(ChronicleError::LostRoute);
        }
        let (relief, surge, _, _) = i.kind.effects();
        let until = tick + EFFECT_DURATION;
        let l = &mut graph.links[i.link];
        match choice {
            CrisisChoice::Protect => {
                if *energy < i.kind.cost() {
                    return Err(ChronicleError::InsufficientEnergy);
                }
                *energy -= i.kind.cost();
                l.pressure = l.pressure.saturating_sub(relief);
                i.state = IncidentState::Protected { tick, until };
            }
            CrisisChoice::Exploit => {
                *energy = (*energy + 20).min(ENERGY_CAP);
                l.pressure = (l.pressure + surge).min(1000);
                i.state = IncidentState::Exploited { tick, until };
            }
        }
        Ok((
            ChronicleEvent::Resolved { id, choice, until },
            i.kind,
            i.world,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate, Difficulty};
    fn fixture(kind: IncidentKind) -> (Graph, Chronicle) {
        let mut graph = generate(44, 8).unwrap();
        graph.links[0].pressure = 500;
        let t = Timeline::with_difficulty(&graph, 44, Difficulty::Story);
        let mut c = Chronicle::new(44, &t);
        c.incidents.push(Incident {
            id: 0,
            kind,
            world: graph.links[0].a,
            link: 0,
            opened: 12,
            deadline: 17,
            state: IncidentState::Pending,
        });
        (graph, c)
    }
    #[test]
    fn all_incident_choices_are_atomic_bounded_and_have_exact_effect_windows() {
        for kind in [
            IncidentKind::PhaseStorm,
            IncidentKind::RefugeCorridor,
            IncidentKind::ArchiveSignal,
        ] {
            let (g, c) = fixture(kind);
            let (relief, surge, down, up) = kind.effects();
            for choice in [CrisisChoice::Protect, CrisisChoice::Exploit] {
                let (mut graph, mut chronicle) = (g.clone(), c.clone());
                let mut energy = 100;
                chronicle
                    .resolve(&mut graph, &mut energy, 13, 0, choice)
                    .unwrap();
                match choice {
                    CrisisChoice::Protect => {
                        assert_eq!(energy, 100 - kind.cost());
                        assert_eq!(graph.links[0].pressure, 500 - relief);
                    }
                    CrisisChoice::Exploit => {
                        assert_eq!(energy, 120);
                        assert_eq!(graph.links[0].pressure, 500 + surge);
                    }
                }
                let bias = if choice == CrisisChoice::Protect {
                    -down
                } else {
                    up
                };
                assert_eq!(chronicle.pressure_bias(0, 13), 0);
                for tick in 14..=21 {
                    assert_eq!(chronicle.pressure_bias(0, tick), bias);
                }
                assert_eq!(chronicle.pressure_bias(0, 22), 0);
                assert_eq!(chronicle.pressure_bias(1, 15), 0);
                let before = (graph.clone(), chronicle.clone(), energy);
                assert_eq!(
                    chronicle.resolve(&mut graph, &mut energy, 14, 0, choice),
                    Err(ChronicleError::Closed)
                );
                assert_eq!((graph, chronicle, energy), before);
            }
            let (mut graph, mut chronicle) = (g.clone(), c.clone());
            let mut energy = kind.cost() - 1;
            let before = (graph.clone(), chronicle.clone(), energy);
            assert_eq!(
                chronicle.resolve(&mut graph, &mut energy, 12, 0, CrisisChoice::Protect),
                Err(ChronicleError::InsufficientEnergy)
            );
            assert_eq!((graph, chronicle, energy), before);
        }
    }
    #[test]
    fn specialisations_require_tech_and_credits_and_complete_once() {
        let graph = generate(71, 16).unwrap();
        let timeline = Timeline::with_difficulty(&graph, 71, Difficulty::Story);
        let mut c = Chronicle::new(71, &timeline);
        let mut research = crate::Research::new(&graph);
        let mut civic = crate::Civilisations::new(&graph);
        for (id, i) in c.identities().iter().enumerate() {
            assert_eq!(c.specialisation_effects(id), crate::TechEffects::default());
            for &tech in i.culture.affinity() {
                research.unlock_for_test(id, tech);
            }
        }
        civic.societies_mut()[0].credits = 1;
        assert!(c
            .advance_specialisations(&graph, &mut civic, &research)
            .is_empty());
        assert_eq!(c.identities()[0].specialisation_progress, 0);
        civic.societies_mut()[0].credits = 100;
        let mut events = Vec::new();
        for _ in 0..40 {
            events.extend(c.advance_specialisations(&graph, &mut civic, &research));
        }
        assert_eq!(events.len(), graph.universes().len());
        for (id, i) in c.identities().iter().enumerate() {
            assert_eq!(i.specialisation_progress, SPECIALISATION_COST);
            assert_ne!(c.specialisation_effects(id), crate::TechEffects::default());
        }
        let before = civic.clone();
        assert!(c
            .advance_specialisations(&graph, &mut civic, &research)
            .is_empty());
        assert_eq!(before, civic);
    }
    #[test]
    fn expiry_route_loss_and_campaign_end_are_distinct_and_one_shot() {
        let (g, c) = fixture(IncidentKind::PhaseStorm);
        let (mut graph, mut chronicle) = (g.clone(), c.clone());
        assert!(chronicle.before_tick(&mut graph, 16).is_empty());
        assert_eq!(
            chronicle.before_tick(&mut graph, 17),
            vec![ChronicleEvent::Expired { id: 0 }]
        );
        assert_eq!(graph.links[0].pressure, 550);
        assert!(chronicle.before_tick(&mut graph, 18).is_empty());
        assert_eq!(graph.links[0].pressure, 550);
        let (mut graph, mut chronicle) = (g.clone(), c.clone());
        graph.links[0].separated = true;
        graph.links[0].pressure = 0;
        assert_eq!(
            chronicle.before_tick(&mut graph, 17),
            vec![ChronicleEvent::LostRoute { id: 0 }]
        );
        assert_eq!(graph.links[0].pressure, 0);
        let (mut graph, mut chronicle) = (g, c);
        assert_eq!(
            chronicle.after_tick(&mut graph, 14, true),
            vec![ChronicleEvent::CampaignEnded { id: 0 }]
        );
        assert_eq!(graph.links[0].pressure, 500);
    }
}
