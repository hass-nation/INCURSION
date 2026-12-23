//! Deterministic authored scenario rules over procedural targets. The story
//! never replaces the physical survival objective or the population ledger.
use crate::{CampaignStatus, Defeat, Graph, Intervention, Simulation, AUTHORITY, ENERGY_CAP};
use std::{cmp::Reverse, fmt};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scenario {
    #[default]
    Sandbox,
    Academy,
    Fracture,
    Exodus,
    ColdWar,
}
impl Scenario {
    pub const ALL: [Self; 5] = [
        Self::Sandbox,
        Self::Academy,
        Self::Fracture,
        Self::Exodus,
        Self::ColdWar,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sandbox => "sandbox",
            Self::Academy => "academy",
            Self::Fracture => "fracture",
            Self::Exodus => "exodus",
            Self::ColdWar => "cold-war",
        }
    }
    pub const fn briefing(self) -> &'static str {
        match self {
            Self::Sandbox => "Unrestricted survival simulation.",
            Self::Academy => "Learn the Authority's tools before the first major breach.",
            Self::Fracture => {
                "A wave of resonance fractures the network. Restore the threatened realities."
            }
            Self::Exodus => {
                "Fragile worlds are running out of time. Preserve their people through cooperation."
            }
            Self::ColdWar => {
                "Rival powers contest the network. Secure territory without sacrificing continuity."
            }
        }
    }
    pub fn chapter(self, id: usize) -> &'static str {
        let chapters = match self {
            Self::Sandbox => ["", "", "", ""],
            Self::Academy => [
                "The Stabiliser",
                "Shared Borders",
                "The Laboratory",
                "First Watch",
            ],
            Self::Fracture => [
                "The Fault Line",
                "Resonance Loop",
                "Pattern in the Noise",
                "Last Light",
            ],
            Self::Exodus => [
                "The Living Corridor",
                "A Common Supply",
                "Sanctuary Science",
                "The Long Crossing",
            ],
            Self::ColdWar => [
                "A Contested Frontier",
                "The Quiet Border",
                "Balance of Power",
                "A Fragile Armistice",
            ],
        };
        chapters.get(id).copied().unwrap_or("")
    }
    pub fn next(self) -> Self {
        Self::ALL[(Self::ALL.iter().position(|&x| x == self).unwrap() + 1) % Self::ALL.len()]
    }
    pub fn valid_mode(self, warfare: bool) -> bool {
        match self {
            Self::Academy => !warfare,
            Self::ColdWar => warfare,
            _ => true,
        }
    }
    pub(crate) fn prepare(self, g: &mut Graph, seed: u64) {
        let mut ids: Vec<_> = g
            .universes()
            .iter()
            .filter(|u| !u.collapsed)
            .map(|u| u.id)
            .collect();
        ids.sort_by_key(|&i| (g.universes()[i].stability, i));
        match self {
            Self::Academy => {
                if let Some(&id) = ids.first() {
                    g.universes[id].stability = 550;
                }
            }
            Self::Fracture | Self::Exodus => {
                let count = (ids.len() / 4).max(1);
                for &id in ids.iter().take(count) {
                    g.universes[id].stability = g.universes[id]
                        .stability
                        .min(if self == Self::Fracture { 630 } else { 460 });
                }
                let mut links: Vec<_> = g
                    .links()
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| {
                        !l.separated
                            && !g.universes()[l.a].collapsed
                            && !g.universes()[l.b].collapsed
                    })
                    .map(|(i, _)| i)
                    .collect();
                links.sort_by_key(|&i| (Reverse(g.links()[i].weight), i));
                if !links.is_empty() {
                    let shift = (seed % links.len() as u64) as usize;
                    links.rotate_left(shift);
                    for &i in links.iter().take(count) {
                        g.links[i].pressure =
                            g.links[i]
                                .pressure
                                .max(if self == Self::Fracture { 540 } else { 420 });
                    }
                }
            }
            _ => {}
        }
    }
}
impl std::str::FromStr for Scenario {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|v| v.name() == s)
            .ok_or("expected sandbox, academy, fracture, exodus or cold-war")
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesson {
    Stabilise(usize),
    Mediate(usize),
    Fund(usize),
    Advance(u64),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    Lesson(Lesson),
    Restore { world: usize, minimum: u16 },
    Relieve { link: usize, maximum: u16 },
    Discover { total: usize },
    Migrate { total: u64 },
    Trade { total: u64 },
    Hold { worlds: usize },
    Preserve { millions: u64 },
}
impl Goal {
    pub fn progress(&self, s: &Simulation) -> String {
        match *self {
            Self::Lesson(_) => "Follow the command above".into(),
            Self::Restore { world, minimum } => {
                format!("{}/{}", s.graph().universes()[world].stability, minimum)
            }
            Self::Relieve { link, maximum } => format!(
                "{} / target <= {}",
                s.graph().links()[link].pressure,
                maximum
            ),
            Self::Discover { total } => format!("{}/{}", discoveries(s), total),
            Self::Migrate { total } => {
                format!("{}/{}M", s.civilisations().unwrap().total_migrated(), total)
            }
            Self::Trade { total } => {
                format!("{}/{}", s.civilisations().unwrap().total_traded(), total)
            }
            Self::Hold { worlds } => format!(
                "{}/{}",
                s.warfare().map_or(0, |w| w.controlled(AUTHORITY)),
                worlds
            ),
            Self::Preserve { millions } => format!(
                "{}/{}M",
                s.timeline().unwrap().survivor_population(s.graph()),
                millions
            ),
        }
    }
}
impl fmt::Display for Goal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lesson(Lesson::Stabilise(i)) => write!(f, "Stabilise reality #{i} (S)"),
            Self::Lesson(Lesson::Mediate(i)) => write!(f, "Mediate link #{i} (M)"),
            Self::Lesson(Lesson::Fund(i)) => write!(f, "Fund research at #{i} (G)"),
            Self::Lesson(Lesson::Advance(t)) => write!(f, "Advance to tick {t} (N)"),
            Self::Restore { world, minimum } => {
                write!(f, "Reality #{world}: stability >= {minimum}")
            }
            Self::Relieve { link, maximum } => write!(f, "Link #{link}: pressure <= {maximum}"),
            Self::Discover { total } => write!(f, "Complete {total} discoveries"),
            Self::Migrate { total } => write!(f, "Evacuate {total}M cumulatively"),
            Self::Trade { total } => write!(f, "Trade {total} supplies cumulatively"),
            Self::Hold { worlds } => write!(f, "Authority controls {worlds} realities"),
            Self::Preserve { millions } => write!(f, "Preserve {millions}M people at deadline"),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionState {
    Active,
    Completed { tick: u64 },
    Failed { tick: u64 },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mission {
    pub id: usize,
    pub goal: Goal,
    pub opened: u64,
    pub deadline: u64,
    pub state: MissionState,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrisisKind {
    Resonance,
    RefugeeCorridor,
    ArchiveSignal,
}
impl CrisisKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Resonance => "Resonance storm",
            Self::RefugeeCorridor => "Refugee corridor",
            Self::ArchiveSignal => "Lost archive signal",
        }
    }
    pub fn dilemma(self) -> &'static str {
        match self {
            Self::Resonance => "Divert power to damp the storm, or harvest its resonance.",
            Self::RefugeeCorridor => {
                "Shield the civilian crossing, or divert its power to command reserves."
            }
            Self::ArchiveSignal => "Preserve the fragile archive, or extract its remaining energy.",
        }
    }
    pub fn cost(self) -> u32 {
        match self {
            Self::Resonance => 25,
            Self::RefugeeCorridor => 30,
            Self::ArchiveSignal => 20,
        }
    }
    /// (Protected pressure relief, repair; exploited pressure surge, damage).
    pub fn effects(self) -> (u16, u16, u16, u16) {
        match self {
            Self::Resonance => (240, 70, 180, 65),
            Self::RefugeeCorridor => (150, 130, 120, 100),
            Self::ArchiveSignal => (190, 90, 220, 45),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrisisChoice {
    Protect,
    Exploit,
}
impl CrisisChoice {
    pub fn name(self) -> &'static str {
        match self {
            Self::Protect => "protect",
            Self::Exploit => "exploit",
        }
    }
}
impl std::str::FromStr for CrisisChoice {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "protect" => Ok(Self::Protect),
            "exploit" => Ok(Self::Exploit),
            _ => Err("expected protect or exploit"),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrisisState {
    Pending,
    Protected { tick: u64 },
    Exploited { tick: u64 },
    Expired { tick: u64 },
    Lost { tick: u64 },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crisis {
    pub id: usize,
    pub kind: CrisisKind,
    pub world: usize,
    pub link: usize,
    pub opened: u64,
    pub deadline: u64,
    pub state: CrisisState,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Concord,
    Continuity,
    IronMandate,
    PopulationLost,
    EntropyLost,
    IncursionLost,
}
impl Ending {
    pub fn epilogue(self) -> &'static str {
        match self {
            Self::Concord => {
                "The surviving realities carry the Authority's promise into a shared future."
            }
            Self::Continuity => {
                "The network survives, but its unfinished promises will haunt the next generation."
            }
            Self::IronMandate => {
                "The network endures under an Authority whose bargains fractured its trust."
            }
            Self::PopulationLost => {
                "Too many realities fell silent. The surviving enclaves cannot sustain continuity."
            }
            Self::EntropyLost => {
                "The deadline arrived with the dimensional lattice beyond its entropy margin."
            }
            Self::IncursionLost => {
                "Too many convergences remain unresolved. The network cannot declare continuity."
            }
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoryError {
    Disabled,
    UnknownCrisis,
    AlreadyResolved,
    TargetLost,
    InsufficientEnergy,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoryEvent {
    MissionOpened { mission: usize },
    MissionCompleted { mission: usize, reward: u32 },
    MissionFailed { mission: usize },
    CrisisOpened { crisis: usize },
    CrisisResolved { crisis: usize, state: CrisisState },
    Ended { ending: Ending },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Story {
    scenario: Scenario,
    seed: u64,
    missions: Vec<Mission>,
    crises: Vec<Crisis>,
    crisis_windows: usize,
    solidarity: i32,
    ending: Option<Ending>,
}
const MISSION_WINDOWS: [u64; 4] = [0, 30, 65, 100];
const CRISIS_WINDOWS: [u64; 4] = [12, 45, 82, 119];
fn active_link(g: &Graph, i: usize) -> bool {
    g.links().get(i).is_some_and(|l| {
        !l.separated && !g.universes()[l.a].collapsed && !g.universes()[l.b].collapsed
    })
}
fn live(g: &Graph, i: usize) -> bool {
    g.universes().get(i).is_some_and(|u| !u.collapsed)
}
fn weak(g: &Graph) -> Option<usize> {
    g.universes()
        .iter()
        .filter(|u| !u.collapsed)
        .min_by_key(|u| (u.stability, u.id))
        .map(|u| u.id)
}
fn danger(g: &Graph) -> Option<usize> {
    g.links()
        .iter()
        .enumerate()
        .filter(|(i, _)| active_link(g, *i))
        .max_by_key(|(i, l)| (l.pressure, l.weight, Reverse(*i)))
        .map(|(i, _)| i)
}
fn discoveries(s: &Simulation) -> usize {
    s.research()
        .unwrap()
        .labs()
        .iter()
        .map(|l| l.completed())
        .sum()
}
impl Story {
    pub(crate) fn new(scenario: Scenario, seed: u64) -> Self {
        Self {
            scenario,
            seed,
            missions: vec![],
            crises: vec![],
            crisis_windows: 0,
            solidarity: 0,
            ending: None,
        }
    }
    pub fn scenario(&self) -> Scenario {
        self.scenario
    }
    pub fn missions(&self) -> &[Mission] {
        &self.missions
    }
    pub fn crises(&self) -> &[Crisis] {
        &self.crises
    }
    pub fn solidarity(&self) -> i32 {
        self.solidarity
    }
    pub fn ending(&self) -> Option<Ending> {
        self.ending
    }
    pub fn active_mission(&self) -> Option<&Mission> {
        self.missions
            .last()
            .filter(|m| m.state == MissionState::Active)
    }
    pub fn pending_crisis(&self) -> Option<&Crisis> {
        self.crises.iter().find(|c| c.state == CrisisState::Pending)
    }
    pub fn completed(&self) -> usize {
        self.missions
            .iter()
            .filter(|m| matches!(m.state, MissionState::Completed { .. }))
            .count()
    }
    fn goal(&self, s: &Simulation, id: usize) -> Goal {
        let g = s.graph();
        let c = s.civilisations().unwrap();
        let preserve = || Goal::Preserve {
            millions: s.timeline().unwrap().survivor_population(g) * 9 / 10,
        };
        let restore = || {
            weak(g)
                .map(|world| Goal::Restore {
                    world,
                    minimum: (g.universes()[world].stability + 120).min(1000),
                })
                .unwrap_or_else(preserve)
        };
        let relieve = || {
            danger(g)
                .filter(|&link| g.links()[link].pressure >= 130)
                .map(|link| Goal::Relieve {
                    link,
                    maximum: g.links()[link].pressure.saturating_sub(130),
                })
                .unwrap_or_else(preserve)
        };
        match (self.scenario, id) {
            (Scenario::Academy, 0) => weak(g)
                .map(|i| Goal::Lesson(Lesson::Stabilise(i)))
                .unwrap_or_else(preserve),
            (Scenario::Academy, 1) => danger(g)
                .map(|i| Goal::Lesson(Lesson::Mediate(i)))
                .unwrap_or_else(preserve),
            (Scenario::Academy, 2) => weak(g)
                .map(|i| Goal::Lesson(Lesson::Fund(i)))
                .unwrap_or_else(preserve),
            (Scenario::Academy, _) => Goal::Lesson(Lesson::Advance(s.tick() + 5)),
            (Scenario::Fracture, 0) => restore(),
            (Scenario::Fracture, 1) => relieve(),
            (Scenario::Exodus, 0) => Goal::Migrate {
                total: c.total_migrated() + 100,
            },
            (Scenario::Exodus, 1) => Goal::Trade {
                total: c.total_traded() + 100,
            },
            (Scenario::ColdWar, 0 | 2) => Goal::Hold {
                worlds: s.warfare().unwrap().controlled(AUTHORITY) + 1,
            },
            (Scenario::ColdWar, 1) => relieve(),
            (_, 2) => Goal::Discover {
                total: discoveries(s) + 4,
            },
            _ => preserve(),
        }
    }
    fn met(m: &Mission, s: &Simulation, action: Option<&Intervention>) -> bool {
        match m.goal {
            Goal::Lesson(Lesson::Stabilise(i)) => {
                matches!(action,Some(Intervention::Stabilise(j)) if *j==i)
            }
            Goal::Lesson(Lesson::Mediate(i)) => {
                matches!(action,Some(Intervention::Mediate(j)) if *j==i)
            }
            Goal::Lesson(Lesson::Fund(i)) => {
                matches!(action,Some(Intervention::FundResearch(j)) if *j==i)
            }
            Goal::Lesson(Lesson::Advance(t)) => s.tick() >= t,
            Goal::Restore { world, minimum } => {
                live(s.graph(), world) && s.graph().universes()[world].stability >= minimum
            }
            Goal::Relieve { link, maximum } => {
                active_link(s.graph(), link) && s.graph().links()[link].pressure <= maximum
            }
            Goal::Discover { total } => discoveries(s) >= total,
            Goal::Migrate { total } => s.civilisations().unwrap().total_migrated() >= total,
            Goal::Trade { total } => s.civilisations().unwrap().total_traded() >= total,
            Goal::Hold { worlds } => s.warfare().unwrap().controlled(AUTHORITY) >= worlds,
            Goal::Preserve { millions } => {
                s.tick() >= m.deadline
                    && s.timeline().unwrap().survivor_population(s.graph()) >= millions
            }
        }
    }
    fn impossible(m: &Mission, g: &Graph) -> bool {
        match m.goal {
            Goal::Restore { world, .. }
            | Goal::Lesson(Lesson::Stabilise(world) | Lesson::Fund(world)) => !live(g, world),
            Goal::Relieve { link, .. } | Goal::Lesson(Lesson::Mediate(link)) => {
                !active_link(g, link)
            }
            _ => false,
        }
    }
    pub(crate) fn observe(
        &mut self,
        s: &Simulation,
        action: Option<&Intervention>,
    ) -> (Vec<StoryEvent>, u32) {
        let mut events = vec![];
        let mut reward = 0;
        let tick = s.tick();
        if let Some(m) = self
            .missions
            .last_mut()
            .filter(|m| m.state == MissionState::Active)
        {
            if Self::met(m, s, action) {
                m.state = MissionState::Completed { tick };
                reward = 20;
                events.push(StoryEvent::MissionCompleted {
                    mission: m.id,
                    reward,
                });
            } else if tick >= m.deadline || Self::impossible(m, s.graph()) || s.campaign_finished()
            {
                m.state = MissionState::Failed { tick };
                events.push(StoryEvent::MissionFailed { mission: m.id });
            }
        }
        let id = self.missions.len();
        if !s.campaign_finished()
            && id < MISSION_WINDOWS.len()
            && self.active_mission().is_none()
            && (if self.scenario == Scenario::Academy {
                id == 0 || matches!(self.missions[id - 1].state, MissionState::Completed { .. })
            } else {
                tick >= MISSION_WINDOWS[id]
            })
        {
            self.missions.push(Mission {
                id,
                goal: self.goal(s, id),
                opened: tick,
                deadline: if self.scenario == Scenario::Academy {
                    (tick + 25).min(150)
                } else {
                    (tick + 22).min(150)
                },
                state: MissionState::Active,
            });
            events.push(StoryEvent::MissionOpened { mission: id });
        }
        // Routes may be lost after the physical pass or an immediate command.
        for c in self
            .crises
            .iter_mut()
            .filter(|c| c.state == CrisisState::Pending)
        {
            if !active_link(s.graph(), c.link) || !live(s.graph(), c.world) || s.campaign_finished()
            {
                c.state = CrisisState::Lost { tick };
                events.push(StoryEvent::CrisisResolved {
                    crisis: c.id,
                    state: c.state,
                });
            }
        }
        if self.ending.is_none() {
            self.ending = match s.timeline().unwrap().status() {
                CampaignStatus::Ongoing => None,
                CampaignStatus::Victory => Some(if self.solidarity < 0 {
                    Ending::IronMandate
                } else if self.completed() >= 3
                    && (self.solidarity >= 2 || self.scenario == Scenario::Academy)
                {
                    Ending::Concord
                } else {
                    Ending::Continuity
                }),
                CampaignStatus::Defeat(Defeat::Population) => Some(Ending::PopulationLost),
                CampaignStatus::Defeat(Defeat::Entropy) => Some(Ending::EntropyLost),
                CampaignStatus::Defeat(Defeat::CriticalIncursions) => Some(Ending::IncursionLost),
            };
            if let Some(ending) = self.ending {
                events.push(StoryEvent::Ended { ending });
            }
        }
        (events, reward)
    }
    pub(crate) fn before_tick(&mut self, g: &mut Graph, tick: u64) -> Vec<StoryEvent> {
        let mut events = vec![];
        for c in self
            .crises
            .iter_mut()
            .filter(|c| c.state == CrisisState::Pending)
        {
            if !active_link(g, c.link) || !live(g, c.world) {
                c.state = CrisisState::Lost { tick };
            } else if tick >= c.deadline {
                c.state = CrisisState::Expired { tick };
                self.solidarity -= 1;
                g.links[c.link].pressure = (g.links[c.link].pressure + 100).min(1000);
                g.universes[c.world].stability =
                    g.universes[c.world].stability.saturating_sub(45).max(1);
            }
            if c.state != CrisisState::Pending {
                events.push(StoryEvent::CrisisResolved {
                    crisis: c.id,
                    state: c.state,
                });
            }
        }
        if self.scenario != Scenario::Academy
            && self.crisis_windows < CRISIS_WINDOWS.len()
            && tick >= CRISIS_WINDOWS[self.crisis_windows]
        {
            let slot = self.crisis_windows;
            self.crisis_windows += 1;
            if let Some(link) = danger(g) {
                let l = &g.links()[link];
                let world = [l.a, l.b]
                    .into_iter()
                    .min_by_key(|&i| (g.universes()[i].stability, i))
                    .unwrap();
                let kind = match (self.seed.wrapping_add(slot as u64) % 3, self.scenario, slot) {
                    (_, Scenario::Exodus, 0) => CrisisKind::RefugeeCorridor,
                    (_, Scenario::Fracture, 0) => CrisisKind::Resonance,
                    (0, _, _) => CrisisKind::Resonance,
                    (1, _, _) => CrisisKind::RefugeeCorridor,
                    _ => CrisisKind::ArchiveSignal,
                };
                let id = self.crises.len();
                self.crises.push(Crisis {
                    id,
                    kind,
                    world,
                    link,
                    opened: tick,
                    deadline: tick + 8,
                    state: CrisisState::Pending,
                });
                events.push(StoryEvent::CrisisOpened { crisis: id });
            }
        }
        events
    }
    pub fn pressure_bias(&self, link: usize, tick: u64) -> i32 {
        self.crises
            .iter()
            .filter(|c| c.link == link)
            .map(|c| match c.state {
                CrisisState::Pending => 6,
                CrisisState::Protected { tick: t } if tick < t + 12 => -8,
                CrisisState::Exploited { tick: t } if tick < t + 12 => 12,
                CrisisState::Expired { tick: t } if tick < t + 8 => 5,
                _ => 0,
            })
            .sum()
    }
    pub(crate) fn resolve(
        &mut self,
        g: &mut Graph,
        energy: &mut u32,
        tick: u64,
        id: usize,
        choice: CrisisChoice,
    ) -> Result<StoryEvent, StoryError> {
        let c = self.crises.get_mut(id).ok_or(StoryError::UnknownCrisis)?;
        if c.state != CrisisState::Pending {
            return Err(StoryError::AlreadyResolved);
        }
        if !active_link(g, c.link) || !live(g, c.world) {
            return Err(StoryError::TargetLost);
        }
        let (relief, repair, surge, harm) = c.kind.effects();
        match choice {
            CrisisChoice::Protect => {
                let cost = c.kind.cost();
                if *energy < cost {
                    return Err(StoryError::InsufficientEnergy);
                }
                *energy -= cost;
                self.solidarity += 2;
                g.links[c.link].pressure = g.links[c.link].pressure.saturating_sub(relief);
                g.universes[c.world].stability =
                    (g.universes[c.world].stability + repair).min(1000);
                c.state = CrisisState::Protected { tick };
            }
            CrisisChoice::Exploit => {
                *energy = (*energy + 20).min(ENERGY_CAP);
                self.solidarity -= 2;
                g.links[c.link].pressure = (g.links[c.link].pressure + surge).min(1000);
                g.universes[c.world].stability =
                    g.universes[c.world].stability.saturating_sub(harm).max(1);
                c.state = CrisisState::Exploited { tick };
            }
        }
        Ok(StoryEvent::CrisisResolved {
            crisis: id,
            state: c.state,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Difficulty, Link, Universe};
    fn fixture() -> Graph {
        Graph::new(
            (0..2)
                .map(|id| Universe {
                    id,
                    name: format!("R{id}"),
                    position: [id as i32 * 100, 0],
                    phase: 500 * id as i32,
                    drift: 0,
                    stability: 950,
                    population_millions: 1000,
                    collapsed: false,
                })
                .collect(),
            vec![Link {
                a: 0,
                b: 1,
                weight: 300,
                pressure: 300,
                separated: false,
            }],
        )
        .unwrap()
    }
    #[test]
    fn deadline_and_lost_routes_are_distinct() {
        let mut g = fixture();
        let mut s = Story::new(Scenario::Fracture, 42);
        s.before_tick(&mut g, 12);
        assert!(s.pending_crisis().is_some());
        assert_eq!(s.pressure_bias(0, 19), 6);
        s.before_tick(&mut g, 20);
        assert_eq!(s.crises()[0].state, CrisisState::Expired { tick: 20 });
        assert_eq!(s.solidarity(), -1);
        assert_eq!(g.links()[0].pressure, 400);
        assert_eq!(s.pressure_bias(0, 27), 5);
        assert_eq!(s.pressure_bias(0, 28), 0);
        s.before_tick(&mut g, 45);
        g.links[0].separated = true;
        g.links[0].pressure = 0;
        s.before_tick(&mut g, 46);
        assert_eq!(s.crises()[1].state, CrisisState::Lost { tick: 46 });
        assert_eq!(s.solidarity(), -1);
    }
    #[test]
    fn insufficient_energy_rejects_without_any_mutation() {
        let mut g = fixture();
        let mut s = Story::new(Scenario::Fracture, 42);
        s.before_tick(&mut g, 12);
        let old = s.clone();
        let old_graph = g.clone();
        let mut energy = 0;
        assert_eq!(
            s.resolve(&mut g, &mut energy, 12, 0, CrisisChoice::Protect),
            Err(StoryError::InsufficientEnergy)
        );
        assert_eq!(s, old);
        assert_eq!(g, old_graph);
        assert_eq!(energy, 0);
        s.resolve(&mut g, &mut energy, 12, 0, CrisisChoice::Exploit)
            .unwrap();
        assert_eq!(energy, 20);
    }
    #[test]
    fn narrative_ending_uses_physical_victory_and_decisions() {
        let mut g = fixture();
        g.links[0].weight = 100;
        g.links[0].pressure = 0;
        for u in &mut g.universes {
            u.stability = 1000;
            u.population_millions = 50;
        }
        let mut sim = Simulation::with_difficulty(g, 42, Difficulty::Story);
        for _ in 0..150 {
            sim.step();
        }
        assert_eq!(sim.timeline().unwrap().status(), CampaignStatus::Victory);
        for (solidarity, completed, ending) in [
            (-2, 0, Ending::IronMandate),
            (0, 0, Ending::Continuity),
            (2, 3, Ending::Concord),
        ] {
            let mut s = Story::new(Scenario::Fracture, 42);
            s.solidarity = solidarity;
            for id in 0..completed {
                s.missions.push(Mission {
                    id,
                    goal: Goal::Discover { total: 1 },
                    opened: 0,
                    deadline: 22,
                    state: MissionState::Completed { tick: 1 },
                });
            }
            assert!(s
                .observe(&sim, None)
                .0
                .contains(&StoryEvent::Ended { ending }));
            assert_eq!(s.ending(), Some(ending));
            assert!(s.observe(&sim, None).0.is_empty());
        }
    }
}
