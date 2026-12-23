//! Authority installations, local construction economics and deterministic
//! supply corridors. Indexed by stable world ID; no renderer or real time.
use crate::{
    Civilisations, Graph, Relation, Research, Stance, Technology, UniverseId, Warfare, STOCK_CAP,
};
use std::collections::VecDeque;

pub const MAX_LEVEL: u8 = 3;
pub const MAX_QUEUE: usize = 2;
pub const MAX_INTEGRITY: u16 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum InstallationKind {
    Anchor,
    Bastion,
    Laboratory,
    Relay,
}
impl InstallationKind {
    pub const ALL: [Self; 4] = [Self::Anchor, Self::Bastion, Self::Laboratory, Self::Relay];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Anchor => "anchor",
            Self::Bastion => "bastion",
            Self::Laboratory => "laboratory",
            Self::Relay => "relay",
        }
    }
    pub const fn description(self) -> &'static str {
        match self {
            Self::Anchor => "Pressure damping +4 per level on incident links",
            Self::Bastion => "Incursion damage -5% and cascade shock -8% per level",
            Self::Laboratory => "+3 research insight per level each powered tick",
            Self::Relay => "Supply corridor throughput +40 per level per route",
        }
    }
    pub const fn prerequisite(self) -> Technology {
        match self {
            Self::Anchor => Technology::PhaseAnchors,
            Self::Bastion => Technology::CascadeShields,
            Self::Laboratory => Technology::SurveyProbes,
            Self::Relay => Technology::GateLogistics,
        }
    }
    pub fn cost(self, target_level: u8) -> BuildCost {
        let (energy, supplies, credits, ticks) = match self {
            Self::Anchor => (24, 75, 40, 4),
            Self::Bastion => (28, 90, 48, 5),
            Self::Laboratory => (20, 65, 36, 4),
            Self::Relay => (18, 60, 32, 3),
        };
        let target_level = target_level.clamp(1, MAX_LEVEL);
        let level = u32::from(target_level);
        BuildCost {
            energy: energy + 8 * (level - 1),
            supplies: supplies + 40 * (level - 1),
            credits: credits + 22 * (level - 1),
            ticks: ticks + 2 * (target_level - 1),
        }
    }
    fn index(self) -> usize {
        self as usize
    }
}
impl std::str::FromStr for InstallationKind {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|k| k.name() == s)
            .ok_or("expected anchor, bastion, laboratory or relay")
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildCost {
    pub energy: u32,
    pub supplies: u32,
    pub credits: u32,
    pub ticks: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Installation {
    pub level: u8,
    pub integrity: u16,
    /// Whether upkeep was paid for the current tick.
    pub powered: bool,
}
impl Installation {
    pub fn active_level(self) -> u8 {
        if self.powered && self.integrity > 0 {
            self.level
        } else {
            0
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Project {
    pub kind: InstallationKind,
    pub target_level: u8,
    pub remaining: u8,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Site {
    slots: [Option<Installation>; 4],
    queue: VecDeque<Project>,
}
impl Site {
    pub fn installation(&self, kind: InstallationKind) -> Option<Installation> {
        self.slots[kind.index()]
    }
    pub fn queue(&self) -> &VecDeque<Project> {
        &self.queue
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfrastructureError {
    Disabled,
    UnknownWorld,
    InactiveWorld,
    UnstableWorld,
    QueueFull,
    AlreadyQueued,
    AlreadyBuilt,
    MissingInstallation,
    MaximumLevel,
    Prerequisites,
    InsufficientEnergy,
    InsufficientMaterials,
    InsufficientCredits,
    Undamaged,
    NoProject,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InfrastructureEvent {
    Queued {
        world: UniverseId,
        kind: InstallationKind,
        level: u8,
    },
    Completed {
        world: UniverseId,
        kind: InstallationKind,
        level: u8,
    },
    Cancelled {
        world: UniverseId,
        kind: InstallationKind,
        refund_supplies: u32,
        refund_credits: u32,
    },
    Repaired {
        world: UniverseId,
        kind: InstallationKind,
        integrity: u16,
    },
    Destroyed {
        world: UniverseId,
        kind: InstallationKind,
    },
    SupplyTransfer {
        link: usize,
        from: UniverseId,
        to: UniverseId,
        amount: u32,
    },
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InfrastructureLedger {
    pub queued: u64,
    pub construction_energy: u64,
    pub construction_supplies: u64,
    pub construction_credits: u64,
    pub refund_supplies: u64,
    pub refund_credits: u64,
    pub upkeep_credits: u64,
    pub repair_energy: u64,
    pub repair_supplies: u64,
    pub repair_credits: u64,
    pub completed: u64,
    pub cancelled: u64,
    pub destroyed: u64,
    pub delivered: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Infrastructure {
    sites: Vec<Site>,
    ledger: InfrastructureLedger,
}
const REPAIR_ENERGY: u32 = 12;
const REPAIR_SUPPLIES: u32 = 30;
const REPAIR_CREDITS: u32 = 15;

impl Infrastructure {
    pub(crate) fn new(graph: &Graph) -> Self {
        Self {
            sites: vec![Site::default(); graph.universes().len()],
            ledger: InfrastructureLedger::default(),
        }
    }
    pub fn sites(&self) -> &[Site] {
        &self.sites
    }
    pub fn ledger(&self) -> &InfrastructureLedger {
        &self.ledger
    }
    pub fn repair_cost() -> BuildCost {
        BuildCost {
            energy: REPAIR_ENERGY,
            supplies: REPAIR_SUPPLIES,
            credits: REPAIR_CREDITS,
            ticks: 0,
        }
    }
    fn living(graph: &Graph, id: usize) -> Result<(), InfrastructureError> {
        let u = graph
            .universes()
            .get(id)
            .ok_or(InfrastructureError::UnknownWorld)?;
        if u.collapsed {
            return Err(InfrastructureError::InactiveWorld);
        }
        Ok(())
    }
    pub fn quote(
        &self,
        graph: &Graph,
        research: &Research,
        id: usize,
        kind: InstallationKind,
        upgrade: bool,
    ) -> Result<(u8, BuildCost), InfrastructureError> {
        Self::living(graph, id)?;
        if graph.universes()[id].stability < 400 {
            return Err(InfrastructureError::UnstableWorld);
        }
        let site = &self.sites[id];
        if site.queue.iter().any(|p| p.kind == kind) {
            return Err(InfrastructureError::AlreadyQueued);
        }
        if site.queue.len() >= MAX_QUEUE {
            return Err(InfrastructureError::QueueFull);
        }
        let existing = site.installation(kind).filter(|s| s.integrity > 0);
        let level = if upgrade {
            let s = existing.ok_or(InfrastructureError::MissingInstallation)?;
            if s.level == MAX_LEVEL {
                return Err(InfrastructureError::MaximumLevel);
            }
            if !research.labs()[id].knows(kind.prerequisite()) {
                return Err(InfrastructureError::Prerequisites);
            }
            s.level + 1
        } else {
            if existing.is_some() {
                return Err(InfrastructureError::AlreadyBuilt);
            }
            1
        };
        Ok((level, kind.cost(level)))
    }
    fn pay(
        civic: &mut Civilisations,
        energy: &mut u32,
        id: usize,
        cost: BuildCost,
    ) -> Result<(), InfrastructureError> {
        let c = &mut civic.societies_mut()[id];
        if *energy < cost.energy {
            return Err(InfrastructureError::InsufficientEnergy);
        }
        if c.supplies < cost.supplies {
            return Err(InfrastructureError::InsufficientMaterials);
        }
        if c.credits < cost.credits {
            return Err(InfrastructureError::InsufficientCredits);
        }
        *energy -= cost.energy;
        c.supplies -= cost.supplies;
        c.credits -= cost.credits;
        Ok(())
    }
    pub(crate) fn enqueue(
        &mut self,
        graph: &Graph,
        research: &Research,
        civic: &mut Civilisations,
        energy: &mut u32,
        id: usize,
        kind: InstallationKind,
        upgrade: bool,
    ) -> Result<InfrastructureEvent, InfrastructureError> {
        let (level, cost) = self.quote(graph, research, id, kind, upgrade)?;
        Self::pay(civic, energy, id, cost)?;
        self.sites[id].queue.push_back(Project {
            kind,
            target_level: level,
            remaining: cost.ticks,
        });
        self.ledger.queued += 1;
        self.ledger.construction_energy += u64::from(cost.energy);
        self.ledger.construction_supplies += u64::from(cost.supplies);
        self.ledger.construction_credits += u64::from(cost.credits);
        Ok(InfrastructureEvent::Queued {
            world: id,
            kind,
            level,
        })
    }
    pub(crate) fn cancel(
        &mut self,
        graph: &Graph,
        civic: &mut Civilisations,
        id: usize,
        kind: InstallationKind,
    ) -> Result<InfrastructureEvent, InfrastructureError> {
        Self::living(graph, id)?;
        let queue = &mut self.sites[id].queue;
        let pos = queue
            .iter()
            .position(|p| p.kind == kind)
            .ok_or(InfrastructureError::NoProject)?;
        let job = queue.remove(pos).unwrap();
        let cost = kind.cost(job.target_level);
        // Refund half the unworked materials, rounded down. Energy is never refunded.
        let c = &mut civic.societies_mut()[id];
        let supplies = (cost.supplies * u32::from(job.remaining) / u32::from(cost.ticks) / 2)
            .min(STOCK_CAP - c.supplies);
        let credits = (cost.credits * u32::from(job.remaining) / u32::from(cost.ticks) / 2)
            .min(STOCK_CAP - c.credits);
        c.supplies += supplies;
        c.credits += credits;
        self.ledger.refund_supplies += u64::from(supplies);
        self.ledger.refund_credits += u64::from(credits);
        self.ledger.cancelled += 1;
        Ok(InfrastructureEvent::Cancelled {
            world: id,
            kind,
            refund_supplies: supplies,
            refund_credits: credits,
        })
    }
    pub(crate) fn repair(
        &mut self,
        graph: &Graph,
        civic: &mut Civilisations,
        energy: &mut u32,
        id: usize,
        kind: InstallationKind,
    ) -> Result<InfrastructureEvent, InfrastructureError> {
        Self::living(graph, id)?;
        let s = self.sites[id]
            .installation(kind)
            .filter(|s| s.integrity > 0)
            .ok_or(InfrastructureError::MissingInstallation)?;
        if s.integrity == MAX_INTEGRITY {
            return Err(InfrastructureError::Undamaged);
        }
        Self::pay(civic, energy, id, Self::repair_cost())?;
        let s = self.sites[id].slots[kind.index()].as_mut().unwrap();
        s.integrity = (s.integrity + 350).min(MAX_INTEGRITY);
        self.ledger.repair_energy += u64::from(REPAIR_ENERGY);
        self.ledger.repair_supplies += u64::from(REPAIR_SUPPLIES);
        self.ledger.repair_credits += u64::from(REPAIR_CREDITS);
        Ok(InfrastructureEvent::Repaired {
            world: id,
            kind,
            integrity: s.integrity,
        })
    }
    pub fn level(&self, id: usize, kind: InstallationKind) -> u8 {
        self.sites
            .get(id)
            .and_then(|s| s.installation(kind))
            .map_or(0, Installation::active_level)
    }
    pub fn effects(&self, id: usize) -> crate::TechEffects {
        let anchor = self.level(id, InstallationKind::Anchor);
        let bastion = self.level(id, InstallationKind::Bastion);
        crate::TechEffects {
            pressure_damping: i32::from(anchor) * 4,
            damage_reduction_percent: u32::from(bastion) * 5,
            shock_reduction_percent: u32::from(bastion) * 8,
            ..Default::default()
        }
    }
    /// Extend for branches; tombstones keep their destroyed slots. A retirement
    /// cancels queued work without refund and never transfers assets to successors.
    pub(crate) fn sync(&mut self, graph: &Graph) -> Vec<InfrastructureEvent> {
        self.sites
            .resize_with(graph.universes().len(), Site::default);
        let mut events = Vec::new();
        for u in graph.universes().iter().filter(|u| u.collapsed) {
            events.extend(self.damage(u.id, u32::from(MAX_INTEGRITY)));
            for p in self.sites[u.id].queue.drain(..) {
                self.ledger.cancelled += 1;
                events.push(InfrastructureEvent::Cancelled {
                    world: u.id,
                    kind: p.kind,
                    refund_supplies: 0,
                    refund_credits: 0,
                });
            }
        }
        events
    }
    pub(crate) fn damage(&mut self, id: usize, amount: u32) -> Vec<InfrastructureEvent> {
        if amount == 0 {
            return Vec::new();
        }
        let site = &mut self.sites[id];
        let mut events = Vec::new();
        for kind in InstallationKind::ALL {
            let Some(s) = site.slots[kind.index()].as_mut() else {
                continue;
            };
            if s.integrity == 0 {
                continue;
            }
            s.integrity = s
                .integrity
                .saturating_sub(amount.min(u32::from(MAX_INTEGRITY)) as u16);
            if s.integrity == 0 {
                s.powered = false;
                self.ledger.destroyed += 1;
                events.push(InfrastructureEvent::Destroyed { world: id, kind });
                if let Some(pos) = site
                    .queue
                    .iter()
                    .position(|p| p.kind == kind && p.target_level > 1)
                {
                    site.queue.remove(pos);
                    self.ledger.cancelled += 1;
                    events.push(InfrastructureEvent::Cancelled {
                        world: id,
                        kind,
                        refund_supplies: 0,
                        refund_credits: 0,
                    });
                }
            }
        }
        events
    }
    /// Construction precedes the economy and power draw. Only the front job
    /// advances each tick, and only on a stable, cohesive world.
    pub(crate) fn advance(
        &mut self,
        graph: &Graph,
        civic: &mut Civilisations,
        research: &mut Research,
    ) -> Vec<InfrastructureEvent> {
        let mut events = Vec::new();
        for u in graph.universes().iter().filter(|u| !u.collapsed) {
            let site = &mut self.sites[u.id];
            let c = &mut civic.societies_mut()[u.id];
            if u.stability >= 350 && c.cohesion >= 200 {
                if let Some(p) = site.queue.front_mut() {
                    p.remaining -= 1;
                    if p.remaining == 0 {
                        let p = site.queue.pop_front().unwrap();
                        site.slots[p.kind.index()] = Some(Installation {
                            level: p.target_level,
                            integrity: MAX_INTEGRITY,
                            powered: false,
                        });
                        self.ledger.completed += 1;
                        events.push(InfrastructureEvent::Completed {
                            world: u.id,
                            kind: p.kind,
                            level: p.target_level,
                        });
                    }
                }
            }
            // Stable kind order determines local credit allocation if short.
            for kind in InstallationKind::ALL {
                if let Some(s) = site.slots[kind.index()].as_mut() {
                    let cost = u32::from(s.level);
                    s.powered = s.integrity > 0 && c.credits >= cost && c.cohesion >= 200;
                    if s.powered {
                        c.credits -= cost;
                        self.ledger.upkeep_credits += u64::from(cost);
                        if kind == InstallationKind::Laboratory {
                            research.bonus_insight(u.id, u16::from(s.level) * 3);
                        }
                    }
                }
            }
        }
        events
    }
    /// Maximum corridor throughput before stock/demand constraints. Zero
    /// for physically, diplomatically or militarily closed connections.
    pub fn route_capacity(
        &self,
        graph: &Graph,
        civic: &Civilisations,
        warfare: Option<&Warfare>,
        index: usize,
    ) -> u32 {
        let Some(l) = graph.links().get(index) else {
            return 0;
        };
        if l.separated
            || l.pressure > 750
            || graph.universes()[l.a].collapsed
            || graph.universes()[l.b].collapsed
            || civic.diplomacy()[index].relation != Relation::Accord
        {
            return 0;
        }
        if warfare.is_some_and(|w| {
            let a=w.territories()[l.a].owner;let b=w.territories()[l.b].owner;
            matches!((a,b),(Some(a),Some(b)) if a!=b && w.pact(a,b).is_some_and(|p|p.stance==Stance::War))
        }) {return 0;}
        40 * (u32::from(self.level(l.a, InstallationKind::Relay))
            + u32::from(self.level(l.b, InstallationKind::Relay)))
    }
    /// Conservative one-hop supply flow from frozen starting balances. No
    /// imports are re-exported in the same tick; rotated edge order gives
    /// competing corridors deterministic fair priority over time.
    pub(crate) fn logistics(
        &mut self,
        graph: &Graph,
        civic: &mut Civilisations,
        warfare: Option<&Warfare>,
        tick: u64,
    ) -> Vec<InfrastructureEvent> {
        let mut surplus = Vec::new();
        let mut deficit = Vec::new();
        for u in graph.universes() {
            let supply = civic.societies()[u.id].supplies;
            let demand = u.population_millions.div_ceil(120).max(1);
            surplus.push(if u.collapsed {
                0
            } else {
                supply.saturating_sub(demand * 3)
            });
            deficit.push(if u.collapsed {
                0
            } else {
                (demand * 2).min(STOCK_CAP).saturating_sub(supply)
            });
        }
        let mut moves = Vec::new();
        let count = graph.links().len();
        for offset in 0..count {
            let i = (tick as usize % count + offset) % count;
            let l = &graph.links()[i];
            let capacity = self.route_capacity(graph, civic, warfare, i);
            if capacity == 0 {
                continue;
            }
            for (from, to) in [(l.a, l.b), (l.b, l.a)] {
                let amount = capacity.min(surplus[from]).min(deficit[to]);
                if amount > 0 {
                    surplus[from] -= amount;
                    deficit[to] -= amount;
                    moves.push((i, from, to, amount));
                }
            }
        }
        let mut events = Vec::new();
        for (link, from, to, amount) in moves {
            civic.societies_mut()[from].supplies -= amount;
            civic.societies_mut()[to].supplies += amount;
            self.ledger.delivered += u64::from(amount);
            events.push(InfrastructureEvent::SupplyTransfer {
                link,
                from,
                to,
                amount,
            });
        }
        events
    }
    pub fn valid(&self, graph: &Graph) -> bool {
        self.sites.len() == graph.universes().len()
            && self.sites.iter().zip(graph.universes()).all(|(s, u)| {
                s.queue.len() <= MAX_QUEUE
                    && s.slots.iter().flatten().all(|t| {
                        (1..=MAX_LEVEL).contains(&t.level)
                            && t.integrity <= MAX_INTEGRITY
                            && (!t.powered || t.integrity > 0)
                            && (!u.collapsed || t.integrity == 0)
                    })
                    && (!u.collapsed || s.queue.is_empty())
                    && s.queue.iter().all(|p| {
                        (1..=MAX_LEVEL).contains(&p.target_level)
                            && p.remaining > 0
                            && p.remaining <= p.kind.cost(p.target_level).ticks
                            && if p.target_level == 1 {
                                s.installation(p.kind).is_none_or(|t| t.integrity == 0)
                            } else {
                                s.installation(p.kind).is_some_and(|t| {
                                    t.integrity > 0 && t.level + 1 == p.target_level
                                })
                            }
                    })
                    && s.queue
                        .iter()
                        .all(|p| s.queue.iter().filter(|q| q.kind == p.kind).count() == 1)
            })
            && self.ledger.queued
                == self.ledger.completed
                    + self.ledger.cancelled
                    + self.sites.iter().map(|s| s.queue.len() as u64).sum::<u64>()
            && self.ledger.refund_supplies <= self.ledger.construction_supplies
            && self.ledger.refund_credits <= self.ledger.construction_credits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Link, Universe};
    fn setup() -> (Graph, Infrastructure, Civilisations, Research) {
        let graph = Graph::new(
            (0..3)
                .map(|id| Universe {
                    id,
                    name: format!("T{id}"),
                    position: [id as i32, 0],
                    phase: 0,
                    drift: 0,
                    stability: 1000,
                    population_millions: 12000,
                    collapsed: false,
                })
                .collect(),
            vec![
                Link {
                    a: 0,
                    b: 1,
                    weight: 800,
                    pressure: 0,
                    separated: false,
                },
                Link {
                    a: 1,
                    b: 2,
                    weight: 800,
                    pressure: 0,
                    separated: false,
                },
            ],
        )
        .unwrap();
        let mut civic = Civilisations::new(&graph);
        for c in civic.societies_mut() {
            c.credits = 500;
            c.supplies = 500;
        }
        let infrastructure = Infrastructure::new(&graph);
        let research = Research::new(&graph);
        (graph, infrastructure, civic, research)
    }
    #[test]
    fn queue_is_fifo_paid_once_pauses_and_cancels_proportionally() {
        let (mut g, mut i, mut c, mut r) = setup();
        let mut energy = 150;
        let a = InstallationKind::Anchor;
        let b = InstallationKind::Bastion;
        let cost = a.cost(1);
        i.enqueue(&g, &r, &mut c, &mut energy, 0, a, false).unwrap();
        assert_eq!(energy, 150 - cost.energy);
        assert_eq!(c.societies()[0].supplies, 500 - cost.supplies);
        assert_eq!(c.societies()[0].credits, 500 - cost.credits);
        i.enqueue(&g, &r, &mut c, &mut energy, 0, b, false).unwrap();
        let before = (i.clone(), c.clone(), energy);
        assert_eq!(
            i.enqueue(&g, &r, &mut c, &mut energy, 0, a, false),
            Err(InfrastructureError::AlreadyQueued)
        );
        assert_eq!(
            i.enqueue(
                &g,
                &r,
                &mut c,
                &mut energy,
                0,
                InstallationKind::Relay,
                false
            ),
            Err(InfrastructureError::QueueFull)
        );
        assert_eq!((i.clone(), c.clone(), energy), before);
        g.universes[0].stability = 349;
        i.advance(&g, &mut c, &mut r);
        assert_eq!(i.sites()[0].queue()[0].remaining, cost.ticks);
        g.universes[0].stability = 1000;
        for _ in 0..cost.ticks - 1 {
            assert!(i.advance(&g, &mut c, &mut r).is_empty());
        }
        assert_eq!(i.sites()[0].queue()[1].remaining, b.cost(1).ticks);
        assert_eq!(i.level(0, a), 0);
        assert_eq!(
            i.advance(&g, &mut c, &mut r),
            vec![InfrastructureEvent::Completed {
                world: 0,
                kind: a,
                level: 1
            }]
        );
        assert_eq!(i.effects(0).pressure_damping, 4);
        assert_eq!(i.sites()[0].queue()[0].remaining, b.cost(1).ticks);
        i.advance(&g, &mut c, &mut r);
        let before = c.societies()[0].clone();
        let expected = b.cost(1).supplies * 4 / 5 / 2;
        assert!(
            matches!(i.cancel(&g,&mut c,0,b).unwrap(),InfrastructureEvent::Cancelled{refund_supplies,..} if refund_supplies==expected)
        );
        assert_eq!(c.societies()[0].supplies, before.supplies + expected);
        assert_eq!(i.ledger.queued, 2);
        assert_eq!(i.ledger.completed, 1);
        assert_eq!(i.ledger.cancelled, 1);
        assert!(i.valid(&g));
    }
    #[test]
    fn upgrade_tech_gate_power_damage_repair_and_destroyed_upgrade() {
        let (g, mut i, mut c, mut r) = setup();
        let mut energy = 150;
        let k = InstallationKind::Bastion;
        let before = (i.clone(), c.clone(), energy);
        assert_eq!(
            i.enqueue(&g, &r, &mut c, &mut energy, 0, k, true),
            Err(InfrastructureError::MissingInstallation)
        );
        assert_eq!((i.clone(), c.clone(), energy), before);
        i.enqueue(&g, &r, &mut c, &mut energy, 0, k, false).unwrap();
        for _ in 0..k.cost(1).ticks {
            i.advance(&g, &mut c, &mut r);
        }
        assert_eq!(i.effects(0).shock_reduction_percent, 8);
        assert_eq!(
            i.quote(&g, &r, 0, k, true),
            Err(InfrastructureError::Prerequisites)
        );
        r.unlock_for_test(0, k.prerequisite());
        i.enqueue(&g, &r, &mut c, &mut energy, 0, k, true).unwrap();
        assert_eq!(i.effects(0).damage_reduction_percent, 5);
        i.damage(0, 450);
        assert_eq!(i.sites()[0].installation(k).unwrap().integrity, 550);
        i.repair(&g, &mut c, &mut energy, 0, k).unwrap();
        assert_eq!(i.sites()[0].installation(k).unwrap().integrity, 900);
        for _ in 0..k.cost(2).ticks {
            i.advance(&g, &mut c, &mut r);
        }
        assert_eq!(i.effects(0).shock_reduction_percent, 16);
        assert_eq!(i.sites()[0].installation(k).unwrap().integrity, 1000);
        i.enqueue(&g, &r, &mut c, &mut energy, 0, k, true).unwrap();
        let old = c.societies()[0].credits;
        c.societies_mut()[0].credits = 0;
        i.advance(&g, &mut c, &mut r);
        assert_eq!(i.effects(0).shock_reduction_percent, 0);
        c.societies_mut()[0].credits = old;
        i.advance(&g, &mut c, &mut r);
        assert_eq!(i.effects(0).shock_reduction_percent, 16);
        let events = i.damage(0, 1000);
        assert_eq!(events.len(), 2);
        assert_eq!(i.ledger.destroyed, 1);
        assert!(i.sites()[0].queue().is_empty());
        assert_eq!(i.level(0, k), 0);
        assert!(i.damage(0, 1000).is_empty());
        assert_eq!(i.quote(&g, &r, 0, k, false).unwrap().0, 1);
        assert!(i.valid(&g));
    }
    #[test]
    fn scarce_resources_are_atomic_and_laboratories_use_real_credit_upkeep() {
        let (g, mut i, mut c, mut r) = setup();
        let k = InstallationKind::Laboratory;
        let mut energy = 0;
        let before = (i.clone(), c.clone(), energy);
        assert_eq!(
            i.enqueue(&g, &r, &mut c, &mut energy, 0, k, false),
            Err(InfrastructureError::InsufficientEnergy)
        );
        assert_eq!((i.clone(), c.clone(), energy), before);
        energy = 150;
        c.societies_mut()[0].supplies = 0;
        let before = (i.clone(), c.clone(), energy);
        assert_eq!(
            i.enqueue(&g, &r, &mut c, &mut energy, 0, k, false),
            Err(InfrastructureError::InsufficientMaterials)
        );
        assert_eq!((i.clone(), c.clone(), energy), before);
        c.societies_mut()[0].supplies = 500;
        c.societies_mut()[0].credits = 0;
        let before = (i.clone(), c.clone(), energy);
        assert_eq!(
            i.enqueue(&g, &r, &mut c, &mut energy, 0, k, false),
            Err(InfrastructureError::InsufficientCredits)
        );
        assert_eq!((i.clone(), c.clone(), energy), before);
        c.societies_mut()[0].credits = 500;
        i.enqueue(&g, &r, &mut c, &mut energy, 0, k, false).unwrap();
        for _ in 0..k.cost(1).ticks {
            i.advance(&g, &mut c, &mut r);
        }
        assert_eq!(r.labs()[0].insight, 3);
        assert_eq!(i.ledger.upkeep_credits, 1);
        c.societies_mut()[0].credits = 0;
        i.advance(&g, &mut c, &mut r);
        assert_eq!(r.labs()[0].insight, 3);
        assert_eq!(i.level(0, k), 0);
    }
    #[test]
    fn logistics_reserves_frozen_stocks_and_respects_treaties_and_war() {
        let (mut g, mut i, mut c, mut r) = setup();
        let k = InstallationKind::Relay;
        let mut energy = 150;
        i.enqueue(&g, &r, &mut c, &mut energy, 1, k, false).unwrap();
        for _ in 0..k.cost(1).ticks {
            i.advance(&g, &mut c, &mut r);
        }
        for id in 0..2 {
            c.mediate(id);
            c.mediate(id);
        }
        c.step(&mut g, 1);
        assert!(c.diplomacy().iter().all(|d| d.relation == Relation::Accord));
        for (id, stock) in [(0, 350), (1, 0), (2, 500)] {
            c.societies_mut()[id].supplies = stock;
        }
        let total = c.societies().iter().map(|s| s.supplies).sum::<u32>();
        let events = i.logistics(&g, &mut c, None, 2);
        assert_eq!(events.len(), 2);
        assert_eq!(c.societies()[1].supplies, 80);
        assert_eq!(c.societies().iter().map(|s| s.supplies).sum::<u32>(), total);
        assert_eq!(i.ledger.delivered, 80);
        let mut war = Warfare::new(&g, 1);
        let a = war.territories()[0].owner.unwrap();
        let b = war.territories()[1].owner.unwrap();
        if war.pact(a, b).unwrap().stance != Stance::War {
            war.diplomacy(a, b, Stance::War, 0).unwrap();
        }
        g.links[1].pressure = 751;
        c.societies_mut()[1].supplies = 0;
        let before = c.clone();
        assert!(i.logistics(&g, &mut c, Some(&war), 3).is_empty());
        assert_eq!(c, before);
        g.links[0].separated = true;
        assert!(i.logistics(&g, &mut c, None, 4).is_empty());
        assert_eq!(i.ledger.delivered, 80);
    }
    #[test]
    fn retirement_cancels_jobs_destroys_once_and_sync_is_idempotent() {
        let (mut g, mut i, mut c, mut r) = setup();
        let mut energy = 150;
        let k = InstallationKind::Anchor;
        i.enqueue(&g, &r, &mut c, &mut energy, 0, k, false).unwrap();
        for _ in 0..k.cost(1).ticks {
            i.advance(&g, &mut c, &mut r);
        }
        i.enqueue(
            &g,
            &r,
            &mut c,
            &mut energy,
            0,
            InstallationKind::Relay,
            false,
        )
        .unwrap();
        g.universes[0].collapsed = true;
        g.universes[0].stability = 0;
        assert_eq!(i.sync(&g).len(), 2);
        assert!(i.sync(&g).is_empty());
        assert!(i.valid(&g));
        assert_eq!(i.ledger.destroyed, 1);
        assert_eq!(i.ledger.cancelled, 1);
        assert_eq!(i.ledger.refund_supplies, 0);
    }
}
