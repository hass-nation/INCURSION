use crate::{
    CivilEvent, Civilisations, Graph, Research, ResearchError, ResearchEvent, Stage, Technology,
    UniverseId, AID_COST, EXPEDITION_COST, MAX_PRESSURE, MAX_STABILITY, MEDIATE_COST,
    RESEARCH_GRANT_COST,
};
use std::collections::VecDeque;

pub const ENERGY_CAP: u32 = 150;
pub const STABILISE_COST: u32 = 28;
pub const SEPARATE_COST: u32 = 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Civil(CivilEvent),
    Research(ResearchEvent),
    StageChanged {
        link: usize,
        from: Stage,
        to: Stage,
    },
    Collapsed {
        universe: UniverseId,
        wave: u16,
    },
    Shock {
        from: UniverseId,
        to: UniverseId,
        damage: u16,
    },
    Stabilised {
        universe: UniverseId,
    },
    Separated {
        link: usize,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intervention {
    Stabilise(UniverseId),
    Separate(usize),
    Aid(UniverseId),
    Mediate(usize),
    DirectResearch(UniverseId, Technology),
    AutoResearch(UniverseId),
    FundResearch(UniverseId),
    LaunchExpedition(UniverseId, usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionError {
    UnknownTarget,
    InactiveTarget,
    InsufficientEnergy,
    CivilisationsDisabled,
    Research(ResearchError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Simulation {
    graph: Graph,
    tick: u64,
    energy: u32,
    lost_millions: u64,
    events: VecDeque<Event>,
    civilisations: Option<Civilisations>,
    research: Option<Research>,
}

impl Simulation {
    pub fn new(graph: Graph) -> Self {
        let lost_millions = graph
            .universes
            .iter()
            .filter(|u| u.collapsed)
            .map(|u| u64::from(u.population_millions))
            .sum();
        Self {
            graph,
            tick: 0,
            energy: 90,
            lost_millions,
            events: VecDeque::new(),
            civilisations: None,
            research: None,
        }
    }
    /// Enable the political/economic layer while retaining the same physics.
    pub fn with_civilisations(graph: Graph) -> Self {
        let civic = Civilisations::new(&graph);
        let mut sim = Self::new(graph);
        sim.civilisations = Some(civic);
        sim
    }
    pub fn with_research(graph: Graph) -> Self {
        let research = Research::new(&graph);
        let mut sim = Self::with_civilisations(graph);
        sim.research = Some(research);
        sim
    }
    pub fn research(&self) -> Option<&Research> {
        self.research.as_ref()
    }
    pub fn civilisations(&self) -> Option<&Civilisations> {
        self.civilisations.as_ref()
    }
    fn close_inactive_treaties(&mut self) {
        if let Some(c) = &mut self.civilisations {
            let events = c.close_inactive(&self.graph);
            for e in events {
                self.log(Event::Civil(e));
            }
        }
        if let (Some(r), Some(c)) = (&mut self.research, &self.civilisations) {
            let events = r.cancel_inactive(&self.graph, c, self.tick);
            for e in events {
                self.log(Event::Research(e));
            }
        }
    }
    pub fn graph(&self) -> &Graph {
        &self.graph
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn energy(&self) -> u32 {
        self.energy
    }
    pub fn lost_millions(&self) -> u64 {
        self.lost_millions
    }
    pub fn events(&self) -> &VecDeque<Event> {
        &self.events
    }
    pub fn living(&self) -> usize {
        self.graph.universes.iter().filter(|u| !u.collapsed).count()
    }
    pub fn active_incursions(&self) -> usize {
        self.graph
            .links
            .iter()
            .filter(|l| l.stage() != Stage::Quiet)
            .count()
    }
    fn log(&mut self, e: Event) {
        if self.events.len() == 256 {
            self.events.pop_front();
        }
        self.events.push_back(e);
    }
    /// Atomic checks before mutation; a rejected intervention leaves the entire state unchanged.
    pub fn intervene(&mut self, action: Intervention) -> Result<(), ActionError> {
        let event = match action {
            Intervention::AutoResearch(id) => {
                let r = self
                    .research
                    .as_mut()
                    .ok_or(ActionError::Research(ResearchError::ResearchDisabled))?;
                Event::Research(
                    r.automatic(&self.graph, id)
                        .map_err(ActionError::Research)?,
                )
            }
            Intervention::DirectResearch(id, tech) => {
                let r = self
                    .research
                    .as_mut()
                    .ok_or(ActionError::Research(ResearchError::ResearchDisabled))?;
                Event::Research(
                    r.direct(&self.graph, id, tech)
                        .map_err(ActionError::Research)?,
                )
            }
            Intervention::FundResearch(id) => {
                let r = self
                    .research
                    .as_mut()
                    .ok_or(ActionError::Research(ResearchError::ResearchDisabled))?;
                if self.energy < RESEARCH_GRANT_COST {
                    return Err(ActionError::InsufficientEnergy);
                }
                let event = r.grant(&self.graph, id).map_err(ActionError::Research)?;
                self.energy -= RESEARCH_GRANT_COST;
                Event::Research(event)
            }
            Intervention::LaunchExpedition(id, link) => {
                let r = self
                    .research
                    .as_mut()
                    .ok_or(ActionError::Research(ResearchError::ResearchDisabled))?;
                let c = self
                    .civilisations
                    .as_ref()
                    .ok_or(ActionError::CivilisationsDisabled)?;
                if self.energy < EXPEDITION_COST {
                    return Err(ActionError::InsufficientEnergy);
                }
                let event = r
                    .launch(&self.graph, c, id, link, self.tick, true)
                    .map_err(ActionError::Research)?;
                self.energy -= EXPEDITION_COST;
                Event::Research(event)
            }
            Intervention::Aid(id) => {
                let c = self
                    .civilisations
                    .as_mut()
                    .ok_or(ActionError::CivilisationsDisabled)?;
                let u = self
                    .graph
                    .universes
                    .get(id)
                    .ok_or(ActionError::UnknownTarget)?;
                if u.collapsed {
                    return Err(ActionError::InactiveTarget);
                }
                if self.energy < AID_COST {
                    return Err(ActionError::InsufficientEnergy);
                }
                let event = c.aid(id).ok_or(ActionError::InactiveTarget)?;
                self.energy -= AID_COST;
                Event::Civil(event)
            }
            Intervention::Mediate(idx) => {
                let c = self
                    .civilisations
                    .as_mut()
                    .ok_or(ActionError::CivilisationsDisabled)?;
                let l = self
                    .graph
                    .links
                    .get(idx)
                    .ok_or(ActionError::UnknownTarget)?;
                if l.separated
                    || self.graph.universes[l.a].collapsed
                    || self.graph.universes[l.b].collapsed
                {
                    return Err(ActionError::InactiveTarget);
                }
                if self.energy < MEDIATE_COST {
                    return Err(ActionError::InsufficientEnergy);
                }
                let event = c.mediate(idx).ok_or(ActionError::InactiveTarget)?;
                self.energy -= MEDIATE_COST;
                Event::Civil(event)
            }
            Intervention::Stabilise(id) => {
                let u = self
                    .graph
                    .universes
                    .get_mut(id)
                    .ok_or(ActionError::UnknownTarget)?;
                if u.collapsed || u.stability == MAX_STABILITY {
                    return Err(ActionError::InactiveTarget);
                }
                if self.energy < STABILISE_COST {
                    return Err(ActionError::InsufficientEnergy);
                }
                self.energy -= STABILISE_COST;
                u.stability = u.stability.saturating_add(220).min(MAX_STABILITY);
                Event::Stabilised { universe: id }
            }
            Intervention::Separate(idx) => {
                let l = self
                    .graph
                    .links
                    .get_mut(idx)
                    .ok_or(ActionError::UnknownTarget)?;
                if l.separated
                    || l.stage() == Stage::Quiet
                    || self.graph.universes[l.a].collapsed
                    || self.graph.universes[l.b].collapsed
                {
                    return Err(ActionError::InactiveTarget);
                }
                if self.energy < SEPARATE_COST {
                    return Err(ActionError::InsufficientEnergy);
                }
                self.energy -= SEPARATE_COST;
                l.separated = true;
                l.pressure = 0;
                Event::Separated { link: idx }
            }
        };
        self.log(event);
        self.close_inactive_treaties();
        Ok(())
    }

    /// One discrete tick: phase drift, edge pressure, simultaneous damage, then cascade waves.
    pub fn step(&mut self) {
        if self.living() == 0 {
            return;
        }
        self.tick = self.tick.saturating_add(1);
        self.energy = (self.energy + 3).min(ENERGY_CAP);
        for u in &mut self.graph.universes {
            if !u.collapsed {
                u.phase = (u.phase + u.drift).rem_euclid(1000);
            }
        }
        if let Some(c) = &mut self.civilisations {
            let events = c.step_with_research(&mut self.graph, self.tick, self.research.as_ref());
            for e in events {
                self.log(Event::Civil(e));
            }
        }
        if let (Some(r), Some(c)) = (&mut self.research, &mut self.civilisations) {
            let events = r.step(&self.graph, c, self.tick);
            for e in events {
                self.log(Event::Research(e));
            }
        }
        let effects: Vec<_> = self
            .graph
            .universes
            .iter()
            .map(|u| {
                self.research
                    .as_ref()
                    .map_or_else(crate::TechEffects::default, |r| r.effects(u.id))
            })
            .collect();
        let n = self.graph.universes.len();
        let mut damage = vec![0u32; n];
        let mut stages = Vec::new();
        for (index, l) in self.graph.links.iter_mut().enumerate() {
            let a = &self.graph.universes[l.a];
            let b = &self.graph.universes[l.b];
            if l.separated || a.collapsed || b.collapsed {
                l.pressure = 0;
                continue;
            }
            let old = l.stage();
            let delta = (a.phase - b.phase).abs();
            let distance = delta.min(1000 - delta);
            let fragility = i32::from(2000 - a.stability - b.stability) / 85;
            let change = (260 - distance) * i32::from(l.weight) / 5000 + fragility
                - 12
                - effects[l.a].pressure_damping
                - effects[l.b].pressure_damping;
            l.pressure = (i32::from(l.pressure) + change).clamp(0, i32::from(MAX_PRESSURE)) as u16;
            let new = l.stage();
            if old != new {
                stages.push(Event::StageChanged {
                    link: index,
                    from: old,
                    to: new,
                });
            }
            let harm = u32::from(new.damage()) * u32::from(l.weight).div_ceil(250);
            damage[l.a] += harm * (100 - effects[l.a].damage_reduction_percent) / 100;
            damage[l.b] += harm * (100 - effects[l.b].damage_reduction_percent) / 100;
        }
        for e in stages {
            self.log(e);
        }
        for (u, harm) in self.graph.universes.iter_mut().zip(damage) {
            if u.collapsed {
                continue;
            }
            if harm == 0 {
                u.stability = (u.stability + 3).min(MAX_STABILITY);
            } else {
                u.stability = u
                    .stability
                    .saturating_sub(harm.min(u32::from(MAX_STABILITY)) as u16);
            }
        }
        self.resolve_cascades();
        self.close_inactive_treaties();
    }

    /// Each frontier collapses simultaneously. Each severed edge shocks a still-live
    /// endpoint exactly once, and damage is accumulated before detecting the next wave.
    fn resolve_cascades(&mut self) {
        let n = self.graph.universes.len();
        let mut wave = 0;
        loop {
            let frontier: Vec<_> = self
                .graph
                .universes
                .iter()
                .filter(|u| !u.collapsed && u.stability == 0)
                .map(|u| u.id)
                .collect();
            if frontier.is_empty() {
                break;
            }
            for &id in &frontier {
                let u = &mut self.graph.universes[id];
                u.collapsed = true;
                self.lost_millions += u64::from(u.population_millions);
                self.log(Event::Collapsed { universe: id, wave });
            }
            let mut shock = vec![0u32; n];
            let mut events = Vec::new();
            for id in frontier {
                for &idx in &self.graph.adjacent[id] {
                    let l = &mut self.graph.links[idx];
                    let other = if l.a == id { l.b } else { l.a };
                    if !l.separated && !self.graph.universes[other].collapsed {
                        let harm =
                            (u32::from(l.weight) * 300 / 1000 + u32::from(l.pressure) / 5) as u16;
                        let reduction = self
                            .research
                            .as_ref()
                            .map_or(0, |r| r.effects(other).shock_reduction_percent);
                        let harm = (u32::from(harm) * (100 - reduction) / 100) as u16;
                        shock[other] += u32::from(harm);
                        events.push(Event::Shock {
                            from: id,
                            to: other,
                            damage: harm,
                        });
                    }
                    l.pressure = 0;
                }
            }
            for e in events {
                self.log(e);
            }
            for (u, harm) in self.graph.universes.iter_mut().zip(shock) {
                if !u.collapsed {
                    u.stability = u
                        .stability
                        .saturating_sub(harm.min(u32::from(MAX_STABILITY)) as u16);
                }
            }
            wave += 1;
        }
    }
}
