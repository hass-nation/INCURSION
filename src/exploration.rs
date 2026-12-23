//! Off-network signals, committed expedition fleets and one-shot archaeological caches.
//! All outcomes are integer-only and independent of processing/wall-clock order.
use crate::{
    Civilisations, Graph, Link, Research, Timeline, Universe, UniverseId, MAX_UNIVERSES, STOCK_CAP,
};

pub const SCOUT_COST: u32 = 16;
pub const COLONISE_COST: u32 = 38;
pub const EXCAVATE_COST: u32 = 20;
pub const FLEET_SUPPLIES: u32 = 90;
pub const MAX_FLEETS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cache {
    Archive,
    CrystalVault,
    DerelictStation,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Survey {
    pub position: [i32; 2],
    pub hazard: u16,
    pub phase: i32,
    pub cache: Cache,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplorationMission {
    Scout,
    Colonise,
    Excavate,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalState {
    Unknown,
    Surveyed,
    Integrated {
        world: UniverseId,
    },
    Recovered {
        world: UniverseId,
    },
    Fleet {
        mission: ExplorationMission,
        origin: UniverseId,
        due: u64,
    },
    Lost,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signal {
    pub id: usize,
    pub bearing: u8,
    pub strength: u16,
    pub state: SignalState,
    survey: Survey,
    revealed: bool,
    signature: u64,
}
impl Signal {
    /// The actual coordinates, hazard and cache are unavailable before a successful survey.
    pub fn survey(&self) -> Option<Survey> {
        self.revealed.then_some(self.survey)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplorationError {
    Disabled,
    UnknownSignal,
    InvalidStage,
    UnknownOrigin,
    InactiveOrigin,
    HostileOrigin,
    Unstable,
    FleetLimit,
    OriginBusy,
    NoEnergy,
    NoSupplies,
    NoPopulation,
    GraphLimit,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExplorationEvent {
    Departed {
        signal: usize,
        mission: ExplorationMission,
        origin: UniverseId,
        due: u64,
    },
    Surveyed {
        signal: usize,
    },
    Integrated {
        signal: usize,
        origin: UniverseId,
        world: UniverseId,
        population: u32,
    },
    Recovered {
        signal: usize,
        world: UniverseId,
        cache: Cache,
        amount: u32,
    },
    Failed {
        signal: usize,
        mission: ExplorationMission,
        reason: ExplorationError,
    },
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExplorationLedger {
    pub launched: u32,
    pub surveyed: u32,
    pub integrated: u32,
    pub recovered: u32,
    pub lost: u32,
    pub energy_spent: u32,
    pub supplies_spent: u32,
    pub archive_insight: u32,
    pub archive_relics: u32,
    pub crystals_extracted: u32,
    pub station_supplies: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exploration {
    signals: Vec<Signal>,
    ledger: ExplorationLedger,
}
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
impl Exploration {
    pub(crate) fn new(seed: u64, count: usize) -> Self {
        let signals = (0..(count / 2).clamp(4, 12))
            .map(|id| {
                let x = mix(seed ^ (id as u64 + 1).wrapping_mul(0x9e3779b97f4a7c15));
                let position = [
                    ((x & 2047) % 1801) as i32 - 900,
                    (((x >> 11) & 2047) % 1801) as i32 - 900,
                ];
                let hazard = 150 + ((x >> 22) % 550) as u16;
                Signal {
                    id,
                    bearing: (((position[0] + 1000) / 500) + 4 * ((position[1] + 1000) / 500))
                        as u8,
                    strength: 300 + ((x >> 40) % 650) as u16,
                    state: SignalState::Unknown,
                    revealed: false,
                    signature: x,
                    survey: Survey {
                        position,
                        hazard,
                        phase: ((x >> 32) % 1000) as i32,
                        cache: match (x >> 48) % 3 {
                            0 => Cache::Archive,
                            1 => Cache::CrystalVault,
                            _ => Cache::DerelictStation,
                        },
                    },
                }
            })
            .collect();
        Self {
            signals,
            ledger: ExplorationLedger::default(),
        }
    }
    pub fn signals(&self) -> &[Signal] {
        &self.signals
    }
    pub fn ledger(&self) -> &ExplorationLedger {
        &self.ledger
    }
    /// Validate authoritative state against the append-only graph and mission ledger.
    pub fn valid(&self, graph: &Graph) -> bool {
        let mut origins = std::collections::BTreeSet::new();
        let mut integrated = 0;
        let mut active = 0;
        let mut lost = 0;
        let mut recovered = 0;
        for (id, s) in self.signals.iter().enumerate() {
            if s.id != id {
                return false;
            }
            match s.state {
                SignalState::Unknown if s.revealed => return false,
                SignalState::Surveyed if !s.revealed => return false,
                SignalState::Fleet {
                    mission, origin, ..
                } => {
                    active += 1;
                    if !origins.insert(origin)
                        || origin >= graph.universes().len()
                        || (mission == ExplorationMission::Scout) == s.revealed
                    {
                        return false;
                    }
                    if mission == ExplorationMission::Excavate {
                        integrated += 1;
                    }
                }
                SignalState::Integrated { world } | SignalState::Recovered { world } => {
                    if world >= graph.universes().len() || !s.revealed {
                        return false;
                    }
                    integrated += 1;
                    if matches!(s.state, SignalState::Recovered { .. }) {
                        recovered += 1;
                    }
                }
                SignalState::Lost => lost += 1,
                _ => {}
            }
        }
        active <= MAX_FLEETS
            && self.ledger.lost == lost
            && self.ledger.recovered == recovered
            && self.ledger.integrated >= integrated
            && self.ledger.surveyed == self.signals.iter().filter(|s| s.revealed).count() as u32
            && self.ledger.launched
                >= self.ledger.surveyed + self.ledger.recovered + self.ledger.lost
            && self.ledger.supplies_spent == self.ledger.launched * FLEET_SUPPLIES
    }
    pub fn cost(mission: ExplorationMission) -> (u32, u32) {
        (
            match mission {
                ExplorationMission::Scout => SCOUT_COST,
                ExplorationMission::Colonise => COLONISE_COST,
                ExplorationMission::Excavate => EXCAVATE_COST,
            },
            FLEET_SUPPLIES,
        )
    }
    pub(crate) fn launch(
        &mut self,
        graph: &Graph,
        civic: &mut Civilisations,
        energy: &mut u32,
        tick: u64,
        warfare: Option<&crate::Warfare>,
        origin: UniverseId,
        id: usize,
        mission: ExplorationMission,
    ) -> Result<ExplorationEvent, ExplorationError> {
        use ExplorationError::*;
        let s = self.signals.get(id).ok_or(UnknownSignal)?;
        let u = graph.universes().get(origin).ok_or(UnknownOrigin)?;
        if u.collapsed {
            return Err(InactiveOrigin);
        }
        let eligible = matches!(
            (s.state, mission),
            (SignalState::Unknown, ExplorationMission::Scout)
                | (SignalState::Surveyed, ExplorationMission::Colonise)
        ) || matches!((s.state, mission), (SignalState::Integrated { world }, ExplorationMission::Excavate) if world == origin);
        if !eligible {
            return Err(InvalidStage);
        }
        if warfare.is_some_and(|w| w.territories()[origin].owner != Some(crate::AUTHORITY)) {
            return Err(HostileOrigin);
        }
        if u.stability < 500 {
            return Err(Unstable);
        }
        if mission == ExplorationMission::Colonise {
            if u.population_millions < 100 {
                return Err(NoPopulation);
            }
            if graph.universes().len() >= MAX_UNIVERSES {
                return Err(GraphLimit);
            }
        }
        if self
            .signals
            .iter()
            .any(|s| matches!(s.state, SignalState::Fleet { origin: o, .. } if o == origin))
        {
            return Err(OriginBusy);
        }
        if self
            .signals
            .iter()
            .filter(|s| matches!(s.state, SignalState::Fleet { .. }))
            .count()
            >= MAX_FLEETS
        {
            return Err(FleetLimit);
        }
        let (ec, sc) = Self::cost(mission);
        if *energy < ec {
            return Err(NoEnergy);
        }
        if civic.societies()[origin].supplies < sc {
            return Err(NoSupplies);
        }
        let duration = match mission {
            ExplorationMission::Scout => 3,
            ExplorationMission::Colonise => 5,
            ExplorationMission::Excavate => 4,
        } + s.survey.hazard as u64 / 250;
        let due = tick.saturating_add(duration);
        *energy -= ec;
        civic.societies_mut()[origin].supplies -= sc;
        self.ledger.launched += 1;
        self.ledger.energy_spent += ec;
        self.ledger.supplies_spent += sc;
        self.signals[id].state = SignalState::Fleet {
            mission,
            origin,
            due,
        };
        Ok(ExplorationEvent::Departed {
            signal: id,
            mission,
            origin,
            due,
        })
    }
    pub(crate) fn advance(
        &mut self,
        graph: &mut Graph,
        civic: &mut Civilisations,
        research: &mut Research,
        timeline: &mut Timeline,
        energy: &mut u32,
        tick: u64,
        warfare: Option<&crate::Warfare>,
    ) -> Vec<ExplorationEvent> {
        use ExplorationError::*;
        let mut events = Vec::new();
        for s in &mut self.signals {
            let SignalState::Fleet {
                mission,
                origin,
                due,
            } = s.state
            else {
                continue;
            };
            let u = &graph.universes()[origin];
            // A destroyed origin terminates immediately, not just at the due tick.
            let hostile =
                warfare.is_some_and(|w| w.territories()[origin].owner != Some(crate::AUTHORITY));
            if !u.collapsed && !hostile && tick < due {
                continue;
            }
            let risk_floor = 220 + s.survey.hazard / 3;
            let reason = if u.collapsed {
                Some(InactiveOrigin)
            } else if hostile {
                Some(HostileOrigin)
            } else if u.stability < risk_floor {
                Some(Unstable)
            } else if mission == ExplorationMission::Colonise && u.population_millions < 100 {
                Some(NoPopulation)
            } else if mission == ExplorationMission::Colonise
                && graph.universes().len() >= MAX_UNIVERSES
            {
                Some(GraphLimit)
            } else {
                None
            };
            if let Some(reason) = reason {
                s.state = SignalState::Lost;
                self.ledger.lost += 1;
                events.push(ExplorationEvent::Failed {
                    signal: s.id,
                    mission,
                    reason,
                });
                continue;
            }
            match mission {
                ExplorationMission::Scout => {
                    s.revealed = true;
                    s.state = SignalState::Surveyed;
                    self.ledger.surveyed += 1;
                    events.push(ExplorationEvent::Surveyed { signal: s.id });
                }
                ExplorationMission::Colonise => {
                    let world = graph.universes().len();
                    let population = u.population_millions / 4;
                    let new = Universe {
                        id: world,
                        name: format!("Vestige-{:02}", s.id),
                        position: s.survey.position,
                        phase: s.survey.phase,
                        drift: ((s.signature >> 55) % 19) as i32 - 9,
                        stability: 950 - s.survey.hazard / 2,
                        collapsed: false,
                        population_millions: population,
                    };
                    graph.universes[origin].population_millions -= population;
                    graph.append_universe(new);
                    graph.append_link(Link {
                        a: origin,
                        b: world,
                        weight: 300 + s.survey.hazard / 2,
                        pressure: 100 + s.survey.hazard / 3,
                        separated: false,
                    });
                    civic.split_world(origin);
                    civic.extend_links(graph);
                    research.extend_graph(graph);
                    timeline.record_discovery(origin, tick);
                    s.state = SignalState::Integrated { world };
                    self.ledger.integrated += 1;
                    events.push(ExplorationEvent::Integrated {
                        signal: s.id,
                        origin,
                        world,
                        population,
                    });
                }
                ExplorationMission::Excavate => {
                    let amount = match s.survey.cache {
                        Cache::Archive => {
                            let n = research.recover_archive(origin);
                            self.ledger.archive_relics += 1;
                            self.ledger.archive_insight += u32::from(n);
                            u32::from(n)
                        }
                        Cache::CrystalVault => {
                            let n = 50.min(crate::ENERGY_CAP - *energy);
                            *energy += n;
                            self.ledger.crystals_extracted += n;
                            n
                        }
                        Cache::DerelictStation => {
                            let stock = &mut civic.societies_mut()[origin].supplies;
                            let n = 420.min(STOCK_CAP - *stock);
                            *stock += n;
                            self.ledger.station_supplies += n;
                            n
                        }
                    };
                    self.ledger.recovered += 1;
                    s.state = SignalState::Recovered { world: origin };
                    events.push(ExplorationEvent::Recovered {
                        signal: s.id,
                        world: origin,
                        cache: s.survey.cache,
                        amount,
                    });
                }
            }
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate, Difficulty};
    #[test]
    fn collapse_terminates_fleet_without_refund_or_discovery() {
        let mut g = generate(42, 16).unwrap();
        let mut c = Civilisations::new(&g);
        let mut r = Research::new(&g);
        let mut t = Timeline::with_difficulty(&g, 42, Difficulty::Story);
        let mut e = Exploration::new(42, 16);
        let mut energy = 100;
        g.universes[0].stability = 900;
        c.societies_mut()[0].supplies = 1000;
        e.launch(
            &g,
            &mut c,
            &mut energy,
            0,
            None,
            0,
            0,
            ExplorationMission::Scout,
        )
        .unwrap();
        g.universes[0].collapsed = true;
        g.universes[0].stability = 0;
        let events = e.advance(&mut g, &mut c, &mut r, &mut t, &mut energy, 1, None);
        assert!(matches!(
            events.as_slice(),
            [ExplorationEvent::Failed {
                reason: ExplorationError::InactiveOrigin,
                ..
            }]
        ));
        assert_eq!(e.signals()[0].state, SignalState::Lost);
        assert!(e.signals()[0].survey().is_none());
        assert_eq!(energy, 100 - SCOUT_COST);
        assert_eq!(c.societies()[0].supplies, 1000 - FLEET_SUPPLIES);
        assert!(e
            .advance(&mut g, &mut c, &mut r, &mut t, &mut energy, 20, None)
            .is_empty());
        assert_eq!(e.ledger().lost, 1);
    }
    #[test]
    fn three_caches_reward_actual_systems_and_cap_stock() {
        let mut g = generate(42, 16).unwrap();
        let mut c = Civilisations::new(&g);
        let mut r = Research::new(&g);
        let mut t = Timeline::with_difficulty(&g, 42, Difficulty::Story);
        let mut e = Exploration::new(42, 16);
        let mut energy = 150;
        for (id, cache) in [Cache::Archive, Cache::CrystalVault, Cache::DerelictStation]
            .into_iter()
            .enumerate()
        {
            e.signals[id].state = SignalState::Integrated { world: id };
            e.signals[id].revealed = true;
            e.signals[id].survey.cache = cache;
            g.universes[id].stability = 900;
            c.societies_mut()[id].supplies = if id == 2 { STOCK_CAP } else { 1000 };
            e.launch(
                &g,
                &mut c,
                &mut energy,
                0,
                None,
                id,
                id,
                ExplorationMission::Excavate,
            )
            .unwrap();
        }
        let prior_insight = r.labs()[0].insight;
        energy = 140;
        let events = e.advance(&mut g, &mut c, &mut r, &mut t, &mut energy, 10, None);
        assert_eq!(events.len(), 3);
        assert_eq!(r.labs()[0].relics, 1);
        assert_eq!(r.labs()[0].insight, prior_insight + 45);
        assert_eq!(energy, 150);
        assert_eq!(c.societies()[2].supplies, STOCK_CAP);
        assert_eq!(e.ledger().archive_relics, 1);
        assert_eq!(e.ledger().crystals_extracted, 10);
        assert_eq!(e.ledger().station_supplies, FLEET_SUPPLIES);
        assert!(e
            .advance(&mut g, &mut c, &mut r, &mut t, &mut energy, 20, None)
            .is_empty());
    }
    #[test]
    fn fleet_cap_and_invalid_origins_are_atomic() {
        let mut g = generate(42, 16).unwrap();
        let mut c = Civilisations::new(&g);
        let mut e = Exploration::new(42, 16);
        let mut energy = 150;
        for id in 0..4 {
            g.universes[id].stability = 900;
            c.societies_mut()[id].supplies = 1000;
        }
        for id in 0..MAX_FLEETS {
            e.launch(
                &g,
                &mut c,
                &mut energy,
                0,
                None,
                id,
                id,
                ExplorationMission::Scout,
            )
            .unwrap();
        }
        let prior = (e.clone(), c.clone(), energy);
        assert_eq!(
            e.launch(
                &g,
                &mut c,
                &mut energy,
                0,
                None,
                3,
                3,
                ExplorationMission::Scout
            ),
            Err(ExplorationError::FleetLimit)
        );
        assert_eq!(
            e.launch(
                &g,
                &mut c,
                &mut energy,
                0,
                None,
                100,
                3,
                ExplorationMission::Scout
            ),
            Err(ExplorationError::UnknownOrigin)
        );
        assert_eq!((e, c, energy), prior);
    }
}
