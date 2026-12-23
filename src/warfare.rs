//! Optional strategic layer. All fleet strengths are fictional formation units;
//! civilian population is tracked exclusively by the physical simulation.
use crate::{Fate, Graph, Timeline, UniverseId};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub type FactionId = usize;
pub const AUTHORITY: FactionId = 0;
pub const RECRUIT_COST: u32 = 24;
pub const RECRUIT_ENERGY: u32 = 12;
pub const DEPLOY_ENERGY: u32 = 8;
pub const DIPLOMACY_ENERGY: u32 = 15;
pub const TREASURY_CAP: u32 = 400;
pub const RECRUIT_LIMIT: u32 = 100;
const RECRUIT_UNITS: u32 = 12;
const DIPLOMACY_COOLDOWN: u64 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Peace,
    Alliance,
    War,
}
impl Stance {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Peace => "peace",
            Self::Alliance => "alliance",
            Self::War => "war",
        }
    }
}
impl std::str::FromStr for Stance {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "peace" => Ok(Self::Peace),
            "alliance" => Ok(Self::Alliance),
            "war" => Ok(Self::War),
            _ => Err("expected peace, alliance or war"),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pact {
    pub stance: Stance,
    pub changed: Option<u64>,
}
/// Personality is a ruleset-9 policy, derived from stable faction identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactionPersonality {
    Player,
    Expansionist,
    Protector,
}
impl FactionPersonality {
    pub fn for_id(id: FactionId) -> Self {
        match id {
            AUTHORITY => Self::Player,
            1 => Self::Expansionist,
            _ => Self::Protector,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Player => "Player command",
            Self::Expansionist => "Expansionist",
            Self::Protector => "Protector",
        }
    }
    fn risk_limit(self) -> u32 {
        match self {
            Self::Expansionist => 700,
            _ => 450,
        }
    }
    fn reserve(self) -> u32 {
        match self {
            Self::Expansionist => 8,
            _ => 24,
        }
    }
    fn attack_bias(self) -> i64 {
        match self {
            Self::Expansionist => 105,
            _ => 35,
        }
    }
    fn reinforcement_bias(self) -> i64 {
        match self {
            Self::Expansionist => 20,
            _ => 65,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Faction {
    pub name: &'static str,
    pub treasury: u32,
    pub commissioned: u64,
    pub lost: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Territory {
    pub owner: Option<FactionId>,
    pub garrison: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fleet {
    pub id: u64,
    pub faction: FactionId,
    pub from: UniverseId,
    pub to: UniverseId,
    pub link: usize,
    pub units: u32,
    pub launched: u64,
    pub arrives: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FleetEnd {
    RouteLost,
    Recalled,
    Stranded,
    Arrived,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WarEvent {
    Recruited {
        faction: FactionId,
        universe: UniverseId,
        units: u32,
    },
    Launched {
        fleet: u64,
        faction: FactionId,
        from: UniverseId,
        to: UniverseId,
        units: u32,
        arrives: u64,
    },
    FleetEnded {
        fleet: u64,
        result: FleetEnd,
        lost: u32,
    },
    Treaty {
        a: FactionId,
        b: FactionId,
        stance: Stance,
    },
    Battle {
        universe: UniverseId,
        defender: FactionId,
        winner: FactionId,
        lost: u32,
    },
    Inherited {
        universe: UniverseId,
        owner: Option<FactionId>,
    },
    Retired {
        universe: UniverseId,
        lost: u32,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarError {
    Disabled,
    UnknownTarget,
    InactiveTarget,
    NotControlled,
    Treasury,
    GarrisonLimit,
    InvalidStrength,
    InvalidRoute,
    ClosedRoute,
    Treaty,
    FleetInFlight,
    SameFaction,
    NoChange,
    Cooldown,
    AllianceRequiresCommonEnemy,
    Extinct,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warfare {
    factions: Vec<Faction>,
    territories: Vec<Territory>,
    pacts: Vec<Vec<Pact>>,
    fleets: Vec<Fleet>,
    next_fleet: u64,
    battles: u64,
    captures: u64,
}
impl Warfare {
    pub fn new(graph: &Graph, seed: u64) -> Self {
        let live: Vec<_> = graph
            .universes()
            .iter()
            .filter(|u| !u.collapsed)
            .map(|u| u.id)
            .collect();
        let n = graph.universes().len();
        let count = live.len().min(3);
        let mut factions: Vec<_> = [
            "Continuity Authority",
            "The Veylan Compact",
            "The Meridian Assembly",
        ]
        .into_iter()
        .take(count)
        .map(|name| Faction {
            name,
            treasury: 60,
            commissioned: 0,
            lost: 0,
        })
        .collect();
        // Far-apart capital seeds, then multi-source shortest paths. Weak dimensional
        // coupling costs more transit distance. Stable identity breaks every tie.
        let mut capitals = Vec::new();
        if count > 0 {
            capitals.push(live[(seed % live.len() as u64) as usize]);
        }
        while capitals.len() < count {
            let distance = distances(graph, &capitals);
            capitals.push(
                *live
                    .iter()
                    .filter(|id| !capitals.contains(id))
                    .max_by_key(|&&id| (distance[id].0, Reverse(id)))
                    .unwrap(),
            );
        }
        let distance = distances(graph, &capitals);
        let mut territories = vec![
            Territory {
                owner: None,
                garrison: 0
            };
            n
        ];
        for id in live {
            // Disconnected living components (custom graphs with inactive vertices)
            // deterministically fall back to a faction; generated worlds are connected.
            let owner = if distance[id].1 == usize::MAX {
                id % count
            } else {
                distance[id].1
            };
            let units = 24 + u32::from(graph.universes()[id].stability) / 50;
            territories[id] = Territory {
                owner: Some(owner),
                garrison: units,
            };
            factions[owner].commissioned += u64::from(units);
        }
        let mut pacts = vec![
            vec![
                Pact {
                    stance: Stance::Peace,
                    changed: None
                };
                count
            ];
            count
        ];
        if count == 3 {
            pacts[1][2].stance = Stance::War;
            pacts[2][1].stance = Stance::War;
        }
        Self {
            factions,
            territories,
            pacts,
            fleets: Vec::new(),
            next_fleet: 0,
            battles: 0,
            captures: 0,
        }
    }
    pub fn factions(&self) -> &[Faction] {
        &self.factions
    }
    pub fn territories(&self) -> &[Territory] {
        &self.territories
    }
    pub fn fleets(&self) -> &[Fleet] {
        &self.fleets
    }
    pub fn pact(&self, a: FactionId, b: FactionId) -> Option<Pact> {
        self.pacts.get(a)?.get(b).copied()
    }
    pub fn battles(&self) -> u64 {
        self.battles
    }
    pub fn captures(&self) -> u64 {
        self.captures
    }
    pub fn controlled(&self, f: FactionId) -> usize {
        self.territories
            .iter()
            .filter(|t| t.owner == Some(f))
            .count()
    }
    pub fn strength(&self, f: FactionId) -> u64 {
        self.territories
            .iter()
            .filter(|t| t.owner == Some(f))
            .map(|t| u64::from(t.garrison))
            .sum::<u64>()
            + self
                .fleets
                .iter()
                .filter(|v| v.faction == f)
                .map(|v| u64::from(v.units))
                .sum::<u64>()
    }
    fn owner(&self, id: usize) -> Option<FactionId> {
        self.territories.get(id)?.owner
    }
    fn controlled_world(&self, graph: &Graph, f: FactionId, id: usize) -> Result<(), WarError> {
        let u = graph.universes().get(id).ok_or(WarError::UnknownTarget)?;
        if u.collapsed {
            return Err(WarError::InactiveTarget);
        }
        if self.owner(id) != Some(f) {
            return Err(WarError::NotControlled);
        }
        Ok(())
    }
    pub fn recruit_eligibility(
        &self,
        graph: &Graph,
        f: FactionId,
        id: usize,
    ) -> Result<(), WarError> {
        self.controlled_world(graph, f, id)?;
        if self.factions[f].treasury < RECRUIT_COST {
            return Err(WarError::Treasury);
        }
        if self.territories[id].garrison + RECRUIT_UNITS > RECRUIT_LIMIT {
            return Err(WarError::GarrisonLimit);
        }
        Ok(())
    }
    pub(crate) fn recruit(
        &mut self,
        graph: &Graph,
        f: FactionId,
        id: usize,
    ) -> Result<WarEvent, WarError> {
        self.recruit_eligibility(graph, f, id)?;
        self.factions[f].treasury -= RECRUIT_COST;
        self.factions[f].commissioned += u64::from(RECRUIT_UNITS);
        self.territories[id].garrison += RECRUIT_UNITS;
        Ok(WarEvent::Recruited {
            faction: f,
            universe: id,
            units: RECRUIT_UNITS,
        })
    }
    pub fn deploy_eligibility(
        &self,
        graph: &Graph,
        f: FactionId,
        from: usize,
        link: usize,
        units: u32,
    ) -> Result<usize, WarError> {
        self.controlled_world(graph, f, from)?;
        let l = graph.links().get(link).ok_or(WarError::UnknownTarget)?;
        let to = if l.a == from {
            l.b
        } else if l.b == from {
            l.a
        } else {
            return Err(WarError::InvalidRoute);
        };
        if l.separated || graph.universes()[to].collapsed || l.pressure >= 900 {
            return Err(WarError::ClosedRoute);
        }
        if units == 0 || units > self.territories[from].garrison {
            return Err(WarError::InvalidStrength);
        }
        if self.fleets.iter().any(|v| v.from == from) {
            return Err(WarError::FleetInFlight);
        }
        let owner = self.owner(to).ok_or(WarError::InactiveTarget)?;
        if owner != f && self.pacts[f][owner].stance != Stance::War {
            return Err(WarError::Treaty);
        }
        Ok(to)
    }
    pub(crate) fn deploy(
        &mut self,
        graph: &Graph,
        f: FactionId,
        from: usize,
        link: usize,
        units: u32,
        tick: u64,
    ) -> Result<WarEvent, WarError> {
        let to = self.deploy_eligibility(graph, f, from, link, units)?;
        let l = &graph.links()[link];
        let arrives = tick + 2 + u64::from((1000 - l.weight) / 250) + u64::from(l.pressure / 300);
        let id = self.next_fleet;
        self.next_fleet += 1;
        self.territories[from].garrison -= units;
        self.fleets.push(Fleet {
            id,
            faction: f,
            from,
            to,
            link,
            units,
            launched: tick,
            arrives,
        });
        Ok(WarEvent::Launched {
            fleet: id,
            faction: f,
            from,
            to,
            units,
            arrives,
        })
    }
    pub fn diplomacy_eligibility(
        &self,
        a: FactionId,
        b: FactionId,
        stance: Stance,
        tick: u64,
    ) -> Result<(), WarError> {
        let p = self.pact(a, b).ok_or(WarError::UnknownTarget)?;
        if a == b {
            return Err(WarError::SameFaction);
        }
        if self.controlled(a) == 0 || self.controlled(b) == 0 {
            return Err(WarError::Extinct);
        }
        if p.stance == stance {
            return Err(WarError::NoChange);
        }
        if p.changed
            .is_some_and(|t| tick.saturating_sub(t) < DIPLOMACY_COOLDOWN)
        {
            return Err(WarError::Cooldown);
        }
        if stance == Stance::Alliance
            && (p.stance == Stance::War
                || !(0..self.factions.len()).any(|e| {
                    e != a
                        && e != b
                        && self.controlled(e) > 0
                        && self.pacts[a][e].stance == Stance::War
                        && self.pacts[b][e].stance == Stance::War
                }))
        {
            return Err(WarError::AllianceRequiresCommonEnemy);
        }
        Ok(())
    }
    pub(crate) fn diplomacy(
        &mut self,
        a: FactionId,
        b: FactionId,
        stance: Stance,
        tick: u64,
    ) -> Result<WarEvent, WarError> {
        self.diplomacy_eligibility(a, b, stance, tick)?;
        let p = Pact {
            stance,
            changed: Some(tick),
        };
        self.pacts[a][b] = p;
        self.pacts[b][a] = p;
        Ok(WarEvent::Treaty { a, b, stance })
    }
    fn lose(&mut self, f: FactionId, units: u32) {
        self.factions[f].lost += u64::from(units);
    }
    // Ensure appended and archived identities track the timeline before any movement.
    pub(crate) fn sync(&mut self, graph: &Graph, timeline: &Timeline) -> Vec<WarEvent> {
        let mut events = Vec::new();
        while self.territories.len() < graph.universes().len() {
            let id = self.territories.len();
            let parent = timeline.records()[id].parent;
            let mut new = Territory {
                owner: None,
                garrison: 0,
            };
            if let Some(p) = parent {
                let t = &mut self.territories[p];
                new.owner = t.owner;
                new.garrison = t.garrison / 4;
                t.garrison -= new.garrison;
            }
            self.territories.push(new);
            events.push(WarEvent::Inherited {
                universe: id,
                owner: new.owner,
            });
        }
        for u in graph.universes().iter().filter(|u| u.collapsed) {
            let old = self.territories[u.id];
            if let Some(f) = old.owner {
                self.territories[u.id] = Territory {
                    owner: None,
                    garrison: 0,
                };
                let transferred = if let Fate::Merged { into, .. } = timeline.records()[u.id].fate {
                    if self.owner(into) == Some(f) {
                        self.territories[into].garrison += old.garrison;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                let lost = if transferred { 0 } else { old.garrison };
                self.lose(f, lost);
                events.push(WarEvent::Retired {
                    universe: u.id,
                    lost,
                });
            }
        }
        events.extend(self.cancel_invalid(graph));
        events
    }
    fn cancel_invalid(&mut self, graph: &Graph) -> Vec<WarEvent> {
        let mut events = Vec::new();
        let fleets = std::mem::take(&mut self.fleets);
        for v in fleets {
            let l = &graph.links()[v.link];
            let route_lost = l.separated
                || graph.universes()[v.from].collapsed
                || graph.universes()[v.to].collapsed;
            let permitted = self
                .owner(v.to)
                .is_some_and(|o| o == v.faction || self.pacts[v.faction][o].stance == Stance::War);
            if route_lost || !permitted {
                let returned = !route_lost && self.owner(v.from) == Some(v.faction);
                let lost = if returned {
                    self.territories[v.from].garrison += v.units;
                    0
                } else {
                    v.units
                };
                self.lose(v.faction, lost);
                let result = if route_lost {
                    FleetEnd::RouteLost
                } else if returned {
                    FleetEnd::Recalled
                } else {
                    FleetEnd::Stranded
                };
                events.push(WarEvent::FleetEnded {
                    fleet: v.id,
                    result,
                    lost,
                });
            } else {
                self.fleets.push(v);
            }
        }
        events
    }
    /// Simultaneous arrivals: group by destination and faction using pre-battle
    /// ownership. Strongest uncontested majority wins; otherwise defenders retain
    /// control with zero formations. Every removed formation is ledgered once.
    fn arrive(&mut self, graph: &Graph, tick: u64, events: &mut Vec<WarEvent>) -> Vec<u32> {
        let mut arrivals = vec![vec![0u32; self.factions.len()]; self.territories.len()];
        let mut damage = vec![0u32; self.territories.len()];
        let fleets = std::mem::take(&mut self.fleets);
        for v in fleets {
            if v.arrives > tick {
                self.fleets.push(v);
                continue;
            }
            let pressure = u32::from(graph.links()[v.link].pressure);
            let lost = v.units * (pressure / 250) / 10;
            self.lose(v.faction, lost);
            arrivals[v.to][v.faction] += v.units - lost;
            events.push(WarEvent::FleetEnded {
                fleet: v.id,
                result: FleetEnd::Arrived,
                lost,
            });
        }
        for (id, mut forces) in arrivals.into_iter().enumerate() {
            if forces.iter().all(|&x| x == 0) {
                continue;
            }
            let defender = self.owner(id).expect("valid destination");
            if forces
                .iter()
                .enumerate()
                .all(|(f, &x)| f == defender || x == 0)
            {
                self.territories[id].garrison += forces[defender];
                continue;
            }
            forces[defender] += self.territories[id].garrison;
            let total: u32 = forces.iter().sum();
            let strongest = (0..forces.len())
                .max_by_key(|&f| (forces[f], f == defender, Reverse(f)))
                .unwrap();
            let survivors = forces[strongest].saturating_sub(total - forces[strongest]);
            let winner = if survivors > 0 { strongest } else { defender };
            for (f, &strength) in forces.iter().enumerate() {
                self.lose(f, strength - if f == winner { survivors } else { 0 });
            }
            self.territories[id] = Territory {
                owner: Some(winner),
                garrison: survivors,
            };
            self.battles += 1;
            if winner != defender {
                self.captures += 1;
            }
            let lost = total - survivors;
            damage[id] = (lost / 2 + 10).min(120);
            events.push(WarEvent::Battle {
                universe: id,
                defender,
                winner,
                lost,
            });
        }
        events.extend(self.cancel_invalid(graph));
        damage
    }
    fn border(&self, graph: &Graph, a: usize, b: usize) -> (usize, u32) {
        let mut count = 0;
        let mut pressure = 0;
        for l in graph.links().iter().filter(|l| !l.separated) {
            let (x, y) = (self.owner(l.a), self.owner(l.b));
            if (x == Some(a) && y == Some(b)) || (x == Some(b) && y == Some(a)) {
                count += 1;
                pressure += u32::from(l.pressure);
            }
        }
        (count, pressure)
    }
    pub fn pressure_bias(&self, a: usize, b: usize, link: usize) -> i32 {
        let (Some(a), Some(b)) = (self.owner(a), self.owner(b)) else {
            return 0;
        };
        let border = if a == b {
            0
        } else {
            match self.pacts[a][b].stance {
                Stance::War => 9,
                Stance::Alliance => -5,
                Stance::Peace => 0,
            }
        };
        border + (self.fleets.iter().filter(|v| v.link == link).count() as i32) * 4
    }
    pub(crate) fn step(&mut self, graph: &Graph, tick: u64) -> (Vec<WarEvent>, Vec<u32>) {
        self.step_with_personalities(graph, tick, false)
    }
    pub(crate) fn step_with_personalities(
        &mut self,
        graph: &Graph,
        tick: u64,
        personalities: bool,
    ) -> (Vec<WarEvent>, Vec<u32>) {
        let mut events = self.cancel_invalid(graph);
        let damage = self.arrive(graph, tick, &mut events);
        for (id, t) in self.territories.iter().enumerate() {
            if let Some(f) = t.owner {
                let u = &graph.universes()[id];
                let income =
                    (1 + (u.population_millions / 1000).min(8)) * u32::from(u.stability) / 1000;
                self.factions[f].treasury = (self.factions[f].treasury + income).min(TREASURY_CAP);
            }
        }
        // Rival leadership evaluates borders, relative strength and physical risk.
        // At most one diplomatic decision per pair per evaluation window.
        if tick % 8 == 0 {
            for a in 0..self.factions.len() {
                for b in a + 1..self.factions.len() {
                    let (borders, pressure) = self.border(graph, a, b);
                    if borders == 0 {
                        continue;
                    }
                    let p = self.pacts[a][b].stance;
                    let (sa, sb) = (self.strength(a), self.strength(b));
                    let risk_limit = if personalities {
                        // The less risk-tolerant rival drives diplomatic de-escalation.
                        if a == AUTHORITY {
                            FactionPersonality::for_id(b).risk_limit()
                        } else {
                            FactionPersonality::for_id(a)
                                .risk_limit()
                                .min(FactionPersonality::for_id(b).risk_limit())
                        }
                    } else {
                        550
                    };
                    let high = pressure / borders as u32 >= risk_limit;
                    let common = (0..self.factions.len()).any(|e| {
                        e != a
                            && e != b
                            && self.controlled(e) > 0
                            && self.pacts[a][e].stance == Stance::War
                            && self.pacts[b][e].stance == Stance::War
                    });
                    let next = match p {
                        Stance::War if high || sa.min(sb) * 3 < sa.max(sb) => Some(Stance::Peace),
                        Stance::Peace if common => Some(Stance::Alliance),
                        Stance::Peace
                            if !high
                                && (a != AUTHORITY || sb * 4 >= sa * 3)
                                && (!personalities
                                    || FactionPersonality::for_id(b)
                                        == FactionPersonality::Expansionist
                                    || (a != AUTHORITY
                                        && FactionPersonality::for_id(a)
                                            == FactionPersonality::Expansionist
                                        && sa >= sb)) =>
                        {
                            Some(Stance::War)
                        }
                        Stance::Alliance
                            if !common
                                && !high
                                && sa.max(sb) > sa.min(sb) * 2
                                && (!personalities
                                    || (FactionPersonality::for_id(a)
                                        == FactionPersonality::Expansionist
                                        && sa > sb)
                                    || (FactionPersonality::for_id(b)
                                        == FactionPersonality::Expansionist
                                        && sb > sa)) =>
                        {
                            Some(Stance::War)
                        }
                        _ => None,
                    };
                    if let Some(next) = next {
                        if let Ok(event) = self.diplomacy(a, b, next, tick) {
                            events.push(event);
                        }
                    }
                }
            }
            events.extend(self.cancel_invalid(graph));
        }
        for f in 1..self.factions.len() {
            let personality = FactionPersonality::for_id(f);
            // Allocate recruitment to exposed, depleted garrisons first.
            if tick % 3 == f as u64 % 3 {
                let target = (0..self.territories.len())
                    .filter(|&id| self.recruit_eligibility(graph, f, id).is_ok())
                    .max_by_key(|&id| {
                        let threats = graph
                            .incident_links(id)
                            .unwrap()
                            .iter()
                            .filter(|&&i| {
                                let l = &graph.links()[i];
                                let other = if l.a == id { l.b } else { l.a };
                                !l.separated
                                    && self.owner(other).is_some_and(|o| {
                                        o != f && self.pacts[f][o].stance == Stance::War
                                    })
                            })
                            .count();
                        (threats, Reverse(self.territories[id].garrison), Reverse(id))
                    });
                if let Some(id) = target {
                    events.push(self.recruit(graph, f, id).unwrap());
                }
            }
            if tick % 2 != f as u64 % 2 {
                continue;
            }
            let mut best = None;
            for (i, l) in graph.links().iter().enumerate() {
                for (from, to) in [(l.a, l.b), (l.b, l.a)] {
                    if self.owner(from) != Some(f) {
                        continue;
                    }
                    let units = self.territories[from]
                        .garrison
                        .saturating_sub(if personalities {
                            personality.reserve()
                        } else if f == 1 {
                            10
                        } else {
                            18
                        });
                    if units < 12 || self.deploy_eligibility(graph, f, from, i, units).is_err() {
                        continue;
                    }
                    let incoming: u32 = self
                        .fleets
                        .iter()
                        .filter(|v| v.to == to && v.faction == f)
                        .map(|v| v.units)
                        .sum();
                    let defender = self.territories[to].garrison;
                    let score = if self.owner(to) == Some(f) {
                        // Reinforce a weak frontier from a stronger interior.
                        let threat = graph
                            .incident_links(to)
                            .unwrap()
                            .iter()
                            .filter(|&&j| {
                                let e = &graph.links()[j];
                                let other = if e.a == to { e.b } else { e.a };
                                !e.separated
                                    && self.owner(other).is_some_and(|o| {
                                        o != f && self.pacts[f][o].stance == Stance::War
                                    })
                            })
                            .count();
                        if threat == 0 || defender + incoming >= 24 || units < defender {
                            continue;
                        }
                        (if personalities {
                            personality.reinforcement_bias()
                        } else {
                            30
                        }) + i64::from(units - defender)
                            - i64::from(l.pressure / 20)
                    } else {
                        if incoming > defender || units + incoming <= defender {
                            continue;
                        }
                        (if personalities {
                            personality.attack_bias()
                        } else if f == 1 {
                            85
                        } else {
                            55
                        }) + i64::from(units + incoming - defender)
                            - i64::from(l.pressure / 15)
                            + i64::from(graph.universes()[to].stability / 100)
                    };
                    let candidate = (score, Reverse(from), Reverse(i), units);
                    if best.is_none_or(|b| candidate > b) {
                        best = Some(candidate);
                    }
                }
            }
            if let Some((score, Reverse(from), Reverse(link), units)) = best {
                if score > 0 {
                    events.push(self.deploy(graph, f, from, link, units, tick).unwrap());
                }
            }
        }
        (events, damage)
    }
}
fn distances(graph: &Graph, capitals: &[usize]) -> Vec<(u32, usize)> {
    let mut d = vec![(u32::MAX, usize::MAX); graph.universes().len()];
    let mut heap = BinaryHeap::new();
    for (f, &id) in capitals.iter().enumerate() {
        d[id] = (0, f);
        heap.push(Reverse((0u32, f, id)));
    }
    while let Some(Reverse((dist, f, id))) = heap.pop() {
        if d[id] != (dist, f) {
            continue;
        }
        for &i in graph.incident_links(id).unwrap() {
            let l = &graph.links()[i];
            let to = if l.a == id { l.b } else { l.a };
            if l.separated || graph.universes()[to].collapsed {
                continue;
            }
            let candidate = (dist + 1001 - u32::from(l.weight), f);
            if candidate < d[to] {
                d[to] = candidate;
                heap.push(Reverse((candidate.0, f, to)));
            }
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Link, Universe};
    fn graph() -> Graph {
        Graph::new(
            (0..3)
                .map(|id| Universe {
                    id,
                    name: format!("R{id}"),
                    position: [id as i32 * 100, 0],
                    phase: 0,
                    drift: 0,
                    stability: 1000,
                    population_millions: 1000,
                    collapsed: false,
                })
                .collect(),
            [(0, 1), (0, 2), (1, 2)]
                .into_iter()
                .map(|(a, b)| Link {
                    a,
                    b,
                    weight: 1000,
                    pressure: 0,
                    separated: false,
                })
                .collect(),
        )
        .unwrap()
    }
    fn world(w: &Warfare, f: usize) -> usize {
        w.territories
            .iter()
            .position(|t| t.owner == Some(f))
            .unwrap()
    }
    fn link(g: &Graph, a: usize, b: usize) -> usize {
        g.links()
            .iter()
            .position(|l| (l.a == a && l.b == b) || (l.a == b && l.b == a))
            .unwrap()
    }
    fn set_units(w: &mut Warfare, f: usize, units: u32) {
        let id = world(w, f);
        w.territories[id].garrison = units;
        w.factions[f].commissioned = u64::from(units);
    }
    fn balanced(w: &Warfare) {
        for (f, p) in w.factions.iter().enumerate() {
            assert_eq!(p.lost + w.strength(f), p.commissioned);
        }
    }
    #[test]
    fn chronicles_rivals_apply_distinct_diplomatic_risk_thresholds() {
        let mut g = graph();
        let mut w = Warfare::new(&g, 0);
        for f in 0..3 {
            set_units(&mut w, f, 40);
        }
        for l in &mut g.links {
            l.pressure = 600;
        }
        w.diplomacy(0, 1, Stance::War, 0).unwrap();
        w.diplomacy(0, 2, Stance::War, 0).unwrap();
        let mut classic = w.clone();
        classic.step(&g, 8);
        w.step_with_personalities(&g, 8, true);
        assert_eq!(classic.pact(0, 1).unwrap().stance, Stance::Peace);
        assert_eq!(w.pact(0, 1).unwrap().stance, Stance::War);
        assert_eq!(w.pact(0, 2).unwrap().stance, Stance::Peace);
        balanced(&w);
        balanced(&classic);
    }
    #[test]
    fn simultaneous_three_way_arrival_is_order_independent() {
        let g = graph();
        let mut w = Warfare::new(&g, 0);
        let (a, b, c) = (world(&w, 0), world(&w, 1), world(&w, 2));
        set_units(&mut w, 0, 20);
        set_units(&mut w, 1, 60);
        set_units(&mut w, 2, 10);
        w.diplomacy(0, 1, Stance::War, 0).unwrap();
        w.diplomacy(0, 2, Stance::War, 0).unwrap();
        w.deploy(&g, 1, b, link(&g, b, a), 60, 0).unwrap();
        w.deploy(&g, 2, c, link(&g, c, a), 10, 0).unwrap();
        let mut other = w.clone();
        other.fleets.reverse();
        let harm = w.arrive(&g, 2, &mut Vec::new());
        let harm2 = other.arrive(&g, 2, &mut Vec::new());
        assert_eq!(harm, harm2);
        assert_eq!(w, other);
        assert_eq!(
            w.territories[a],
            Territory {
                owner: Some(1),
                garrison: 30
            }
        );
        assert_eq!(w.battles, 1);
        assert_eq!(w.captures, 1);
        assert_eq!(harm[a], 40);
        balanced(&w);
    }
    #[test]
    fn stalemate_retains_defender_with_empty_garrison() {
        let g = graph();
        let mut w = Warfare::new(&g, 0);
        let (a, b) = (world(&w, 0), world(&w, 1));
        set_units(&mut w, 0, 25);
        set_units(&mut w, 1, 25);
        w.diplomacy(0, 1, Stance::War, 0).unwrap();
        w.deploy(&g, 1, b, link(&g, b, a), 25, 0).unwrap();
        w.arrive(&g, 2, &mut Vec::new());
        assert_eq!(
            w.territories[a],
            Territory {
                owner: Some(0),
                garrison: 0
            }
        );
        assert_eq!(w.captures, 0);
        balanced(&w);
    }
    #[test]
    fn transit_pressure_causes_attrition_and_separation_loses_fleet() {
        let mut g = graph();
        let mut w = Warfare::new(&g, 0);
        let (a, b) = (world(&w, 0), world(&w, 1));
        let i = link(&g, a, b);
        set_units(&mut w, 0, 60);
        set_units(&mut w, 1, 5);
        w.diplomacy(0, 1, Stance::War, 0).unwrap();
        g.links[i].pressure = 600;
        w.deploy(&g, 0, a, i, 50, 0).unwrap();
        assert_eq!(w.fleets[0].arrives, 4);
        assert!(w.arrive(&g, 3, &mut Vec::new()).iter().all(|&x| x == 0));
        w.arrive(&g, 4, &mut Vec::new());
        assert_eq!(w.territories[b].garrison, 35);
        assert_eq!(w.factions[0].lost, 15);
        balanced(&w);
        w.deploy(&g, 0, b, i, 20, 5).unwrap();
        g.links[i].separated = true;
        g.links[i].pressure = 0;
        assert!(matches!(
            w.cancel_invalid(&g)[0],
            WarEvent::FleetEnded {
                result: FleetEnd::RouteLost,
                lost: 20,
                ..
            }
        ));
        assert!(w.fleets.is_empty());
        balanced(&w);
    }
    #[test]
    fn treaty_cooldown_recall_alliance_and_betrayal() {
        let g = graph();
        let mut w = Warfare::new(&g, 0);
        let (a, b) = (world(&w, 0), world(&w, 1));
        assert_eq!(
            w.diplomacy(0, 1, Stance::Alliance, 0),
            Err(WarError::AllianceRequiresCommonEnemy)
        );
        w.diplomacy(0, 2, Stance::War, 0).unwrap();
        w.diplomacy(0, 1, Stance::Alliance, 0).unwrap();
        assert_eq!(w.pact(0, 1), w.pact(1, 0));
        assert_eq!(w.diplomacy(0, 1, Stance::War, 7), Err(WarError::Cooldown));
        w.diplomacy(0, 1, Stance::War, 8).unwrap();
        w.deploy(&g, 0, a, link(&g, a, b), 10, 15).unwrap();
        w.diplomacy(0, 1, Stance::Peace, 16).unwrap();
        let events = w.cancel_invalid(&g);
        assert!(matches!(
            events[0],
            WarEvent::FleetEnded {
                result: FleetEnd::Recalled,
                lost: 0,
                ..
            }
        ));
        assert_eq!(w.territories[a].garrison, 44);
        balanced(&w);
    }
    #[test]
    fn war_pressure_and_alliance_damping_are_opposites() {
        let g = graph();
        let mut w = Warfare::new(&g, 0);
        let (a, b, c) = (world(&w, 0), world(&w, 1), world(&w, 2));
        assert_eq!(w.pressure_bias(b, c, link(&g, b, c)), 9);
        w.diplomacy(0, 2, Stance::War, 0).unwrap();
        w.diplomacy(0, 1, Stance::Alliance, 0).unwrap();
        assert_eq!(w.pressure_bias(a, b, link(&g, a, b)), -5);
        w.deploy(&g, 0, a, link(&g, a, c), 10, 0).unwrap();
        assert_eq!(w.pressure_bias(a, c, link(&g, a, c)), 13);
    }
}
