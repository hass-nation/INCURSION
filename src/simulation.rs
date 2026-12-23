use crate::{BalanceProfile, BalanceTuning, CrisisChoice, Scenario, Story, StoryError, StoryEvent};
use crate::{
    CampaignStatus, CivilEvent, Civilisations, Difficulty, FactionId, Graph, Research,
    ResearchError, ResearchEvent, Stage, Stance, Technology, Timeline, TimelineError,
    TimelineEvent, UniverseId, WarError, WarEvent, Warfare, AID_COST, AUTHORITY, BRANCH_COST,
    DEPLOY_ENERGY, DIPLOMACY_ENERGY, EXPEDITION_COST, MAX_PRESSURE, MAX_STABILITY, MEDIATE_COST,
    MERGE_COST, PURGE_COST, RECRUIT_ENERGY, RESEARCH_GRANT_COST,
};
use std::collections::VecDeque;

pub const ENERGY_CAP: u32 = 150;
pub const STABILISE_COST: u32 = 28;
pub const SEPARATE_COST: u32 = 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Civil(CivilEvent),
    Chronicle(crate::ChronicleEvent),
    Infrastructure(crate::InfrastructureEvent),
    Exploration(crate::ExplorationEvent),
    War(WarEvent),
    Story(StoryEvent),
    Research(ResearchEvent),
    Timeline(TimelineEvent),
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
    Branch(UniverseId),
    Merge(UniverseId, usize),
    PurgeEntropy(UniverseId),
    Recruit(UniverseId),
    Deploy(UniverseId, usize, u32),
    Diplomacy(FactionId, Stance),
    ResolveCrisis(usize, CrisisChoice),
    ResolveIncident(usize, CrisisChoice),
    Build(UniverseId, crate::InstallationKind),
    Upgrade(UniverseId, crate::InstallationKind),
    RepairInstallation(UniverseId, crate::InstallationKind),
    CancelConstruction(UniverseId, crate::InstallationKind),
    Explore(UniverseId, usize, crate::ExplorationMission),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionError {
    UnknownTarget,
    InactiveTarget,
    InsufficientEnergy,
    CivilisationsDisabled,
    Research(ResearchError),
    Timeline(TimelineError),
    War(WarError),
    Story(StoryError),
    Chronicle(crate::ChronicleError),
    Infrastructure(crate::InfrastructureError),
    Exploration(crate::ExplorationError),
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
    timeline: Option<Timeline>,
    warfare: Option<Warfare>,
    story: Option<Story>,
    balance: BalanceProfile,
    chronicle: Option<crate::Chronicle>,
    infrastructure: Option<crate::Infrastructure>,
    exploration: Option<crate::Exploration>,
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
            timeline: None,
            warfare: None,
            story: None,
            balance: BalanceProfile::Classic,
            chronicle: None,
            infrastructure: None,
            exploration: None,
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
    pub fn with_timelines(graph: Graph, seed: u64) -> Self {
        Self::with_difficulty(graph, seed, Difficulty::Standard)
    }
    pub fn with_difficulty(graph: Graph, seed: u64, difficulty: Difficulty) -> Self {
        let timeline = Timeline::with_difficulty(&graph, seed, difficulty);
        let mut sim = Self::with_research(graph);
        sim.timeline = Some(timeline);
        let events = sim.timeline.as_mut().unwrap().after_tick(&sim.graph, 0);
        for e in events {
            sim.log(Event::Timeline(e));
        }
        sim
    }
    pub fn with_warfare(graph: Graph, seed: u64, difficulty: Difficulty) -> Self {
        let warfare = Warfare::new(&graph, seed);
        let mut sim = Self::with_difficulty(graph, seed, difficulty);
        sim.warfare = Some(warfare);
        sim
    }
    pub(crate) fn with_scenario(
        mut graph: Graph,
        seed: u64,
        difficulty: Difficulty,
        warfare: bool,
        scenario: Scenario,
        profile: BalanceProfile,
    ) -> Self {
        scenario.prepare(&mut graph, seed);
        let mut sim = if warfare {
            Self::with_warfare(graph, seed, difficulty)
        } else {
            Self::with_difficulty(graph, seed, difficulty)
        };
        sim.balance = profile;
        if matches!(
            profile,
            BalanceProfile::Chronicles
                | BalanceProfile::Infrastructure
                | BalanceProfile::Exploration
        ) {
            sim.chronicle = Some(crate::Chronicle::new(seed, sim.timeline.as_ref().unwrap()));
        }
        if matches!(
            profile,
            BalanceProfile::Infrastructure | BalanceProfile::Exploration
        ) {
            sim.infrastructure = Some(crate::Infrastructure::new(&sim.graph));
        }
        if profile == BalanceProfile::Exploration {
            sim.exploration = Some(crate::Exploration::new(seed, sim.graph.universes().len()));
        }
        if scenario != Scenario::Sandbox {
            sim.story = Some(Story::new(scenario, seed));
            sim.update_story(None);
        }
        sim
    }
    pub fn exploration(&self) -> Option<&crate::Exploration> {
        self.exploration.as_ref()
    }
    pub fn infrastructure(&self) -> Option<&crate::Infrastructure> {
        self.infrastructure.as_ref()
    }
    fn sync_infrastructure(&mut self) {
        if let Some(i) = &mut self.infrastructure {
            for e in i.sync(&self.graph) {
                self.log(Event::Infrastructure(e));
            }
        }
    }
    pub fn chronicle(&self) -> Option<&crate::Chronicle> {
        self.chronicle.as_ref()
    }
    fn sync_chronicle(&mut self) {
        let ended = self.campaign_finished();
        if let (Some(c), Some(t)) = (&mut self.chronicle, &self.timeline) {
            c.sync_identities(t);
            for e in c.sync_routes(&self.graph, self.tick, ended) {
                self.log(Event::Chronicle(e));
            }
        }
    }
    pub fn balance_profile(&self) -> BalanceProfile {
        self.balance
    }
    pub fn tuning(&self) -> BalanceTuning {
        self.timeline.as_ref().map_or_else(
            || BalanceProfile::Classic.tuning(Difficulty::Standard, self.graph.universes.len()),
            |t| self.balance.tuning(t.difficulty(), t.initial_count()),
        )
    }
    pub fn story(&self) -> Option<&Story> {
        self.story.as_ref()
    }
    fn update_story(&mut self, action: Option<&Intervention>) {
        if let Some(mut story) = self.story.take() {
            let (events, reward) = story.observe(self, action);
            self.story = Some(story);
            self.energy = (self.energy + reward).min(ENERGY_CAP);
            for e in events {
                self.log(Event::Story(e));
            }
        }
    }
    pub fn warfare(&self) -> Option<&Warfare> {
        self.warfare.as_ref()
    }
    fn sync_warfare(&mut self) {
        if let (Some(w), Some(t)) = (&mut self.warfare, &self.timeline) {
            let events = w.sync(&self.graph, t);
            for e in events {
                self.log(Event::War(e));
            }
        }
    }
    pub fn timeline(&self) -> Option<&Timeline> {
        self.timeline.as_ref()
    }
    pub fn campaign_finished(&self) -> bool {
        self.timeline
            .as_ref()
            .is_some_and(|t| t.status() != CampaignStatus::Ongoing)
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
        if self.campaign_finished() {
            return Err(ActionError::Timeline(TimelineError::Finished));
        }
        if let Intervention::Explore(origin, id, mission) = action {
            let e = self
                .exploration
                .as_mut()
                .ok_or(ActionError::Exploration(crate::ExplorationError::Disabled))?
                .launch(
                    &self.graph,
                    self.civilisations.as_mut().unwrap(),
                    &mut self.energy,
                    self.tick,
                    self.warfare.as_ref(),
                    origin,
                    id,
                    mission,
                )
                .map_err(ActionError::Exploration)?;
            self.log(Event::Exploration(e));
            self.update_story(Some(&action));
            return Ok(());
        }
        if let Intervention::Build(id, kind)
        | Intervention::Upgrade(id, kind)
        | Intervention::RepairInstallation(id, kind)
        | Intervention::CancelConstruction(id, kind) = action
        {
            let infra = self
                .infrastructure
                .as_mut()
                .ok_or(ActionError::Infrastructure(
                    crate::InfrastructureError::Disabled,
                ))?;
            let civic = self.civilisations.as_mut().unwrap();
            let result = match action {
                Intervention::Build(..) | Intervention::Upgrade(..) => infra.enqueue(
                    &self.graph,
                    self.research.as_ref().unwrap(),
                    civic,
                    &mut self.energy,
                    id,
                    kind,
                    matches!(action, Intervention::Upgrade(..)),
                ),
                Intervention::RepairInstallation(..) => {
                    infra.repair(&self.graph, civic, &mut self.energy, id, kind)
                }
                Intervention::CancelConstruction(..) => infra.cancel(&self.graph, civic, id, kind),
                _ => unreachable!(),
            };
            let e = result.map_err(ActionError::Infrastructure)?;
            self.log(Event::Infrastructure(e));
            self.update_story(Some(&action));
            return Ok(());
        }
        if let Intervention::ResolveIncident(id, choice) = action {
            let c = self
                .chronicle
                .as_mut()
                .ok_or(ActionError::Chronicle(crate::ChronicleError::Disabled))?;
            let (event, kind, world) = c
                .resolve(&mut self.graph, &mut self.energy, self.tick, id, choice)
                .map_err(ActionError::Chronicle)?;
            if choice == CrisisChoice::Protect {
                let society = &mut self.civilisations.as_mut().unwrap().societies_mut()[world];
                if kind == crate::IncidentKind::RefugeCorridor {
                    society.supplies = (society.supplies + 180).min(crate::STOCK_CAP);
                    society.cohesion = (society.cohesion + 80).min(1000);
                }
                self.research
                    .as_mut()
                    .unwrap()
                    .bonus_insight(world, kind.insight());
            } else if kind == crate::IncidentKind::RefugeCorridor {
                let society = &mut self.civilisations.as_mut().unwrap().societies_mut()[world];
                society.supplies = society.supplies.saturating_sub(100);
                society.cohesion = society.cohesion.saturating_sub(80);
            }
            self.log(Event::Chronicle(event));
            self.update_story(Some(&action));
            return Ok(());
        }
        if let Intervention::ResolveCrisis(id, choice) = action {
            let story = self
                .story
                .as_mut()
                .ok_or(ActionError::Story(StoryError::Disabled))?;
            let event = story
                .resolve(&mut self.graph, &mut self.energy, self.tick, id, choice)
                .map_err(ActionError::Story)?;
            self.log(Event::Story(event));
            self.update_story(Some(&action));
            return Ok(());
        }
        let war_cost = match action {
            Intervention::Recruit(_) => Some(RECRUIT_ENERGY),
            Intervention::Deploy(..) => Some(DEPLOY_ENERGY),
            Intervention::Diplomacy(..) => Some(DIPLOMACY_ENERGY),
            _ => None,
        };
        if let Some(cost) = war_cost {
            let w = self
                .warfare
                .as_mut()
                .ok_or(ActionError::War(WarError::Disabled))?;
            if self.energy < cost {
                return Err(ActionError::InsufficientEnergy);
            }
            let event = match action {
                Intervention::Recruit(id) => w.recruit(&self.graph, AUTHORITY, id),
                Intervention::Deploy(id, link, units) => {
                    w.deploy(&self.graph, AUTHORITY, id, link, units, self.tick)
                }
                Intervention::Diplomacy(f, stance) => w.diplomacy(AUTHORITY, f, stance, self.tick),
                _ => unreachable!(),
            }
            .map_err(ActionError::War)?;
            self.energy -= cost;
            self.log(Event::War(event));
            self.sync_warfare();
            self.update_story(Some(&action));
            return Ok(());
        }
        let timeline_action = match action {
            Intervention::Branch(_) => Some(BRANCH_COST),
            Intervention::Merge(_, _) => Some(MERGE_COST),
            Intervention::PurgeEntropy(_) => Some(PURGE_COST),
            _ => None,
        };
        if let Some(cost) = timeline_action {
            let t = self
                .timeline
                .as_mut()
                .ok_or(ActionError::Timeline(TimelineError::Disabled))?;
            if self.energy < cost {
                return Err(ActionError::InsufficientEnergy);
            }
            let c = self
                .civilisations
                .as_mut()
                .expect("timeline requires civic mode");
            let r = self
                .research
                .as_mut()
                .expect("timeline requires research mode");
            let events = match action {
                Intervention::Branch(id) => t.branch(&mut self.graph, c, r, id, self.tick, false),
                Intervention::Merge(id, link) => {
                    t.merge(&mut self.graph, c, r, id, link, self.tick)
                }
                Intervention::PurgeEntropy(id) => t.purge(&self.graph, id),
                _ => unreachable!(),
            }
            .map_err(ActionError::Timeline)?;
            self.energy -= cost;
            for e in events {
                self.log(Event::Timeline(e));
            }
            self.close_inactive_treaties();
            self.sync_chronicle();
            self.sync_infrastructure();
            self.sync_warfare();
            self.update_story(Some(&action));
            return Ok(());
        }
        let event = match action {
            Intervention::ResolveCrisis(..)
            | Intervention::ResolveIncident(..)
            | Intervention::Build(..)
            | Intervention::Upgrade(..)
            | Intervention::RepairInstallation(..)
            | Intervention::CancelConstruction(..)
            | Intervention::Explore(..)
            | Intervention::Recruit(_)
            | Intervention::Deploy(..)
            | Intervention::Diplomacy(..)
            | Intervention::Branch(_)
            | Intervention::Merge(_, _)
            | Intervention::PurgeEntropy(_) => {
                unreachable!()
            }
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
        self.sync_chronicle();
        self.sync_warfare();
        self.update_story(Some(&action));
        Ok(())
    }

    /// One discrete tick: phase drift, edge pressure, simultaneous damage, then cascade waves.
    pub fn step(&mut self) {
        if self.living() == 0 || self.campaign_finished() {
            return;
        }
        self.tick = self.tick.saturating_add(1);
        let tuning = self.tuning();
        self.energy = (self.energy + tuning.rules.energy_regen).min(ENERGY_CAP);
        if let (Some(t), Some(c), Some(r)) = (
            &mut self.timeline,
            &mut self.civilisations,
            &mut self.research,
        ) {
            let events = t.before_tick(&mut self.graph, c, r, self.tick, tuning);
            for e in events {
                self.log(Event::Timeline(e));
            }
        }
        self.sync_chronicle();
        self.sync_infrastructure();
        if let Some(c) = &mut self.chronicle {
            for e in c.before_tick(&mut self.graph, self.tick) {
                self.log(Event::Chronicle(e));
            }
        }
        self.sync_warfare();
        if let Some(story) = &mut self.story {
            let events = story.before_tick(&mut self.graph, self.tick);
            for e in events {
                self.log(Event::Story(e));
            }
        }
        if let (Some(i), Some(c), Some(r)) = (
            &mut self.infrastructure,
            &mut self.civilisations,
            &mut self.research,
        ) {
            let mut events = i.advance(&self.graph, c, r);
            events.extend(i.logistics(&self.graph, c, self.warfare.as_ref(), self.tick));
            for e in events {
                self.log(Event::Infrastructure(e));
            }
        }
        for u in &mut self.graph.universes {
            if !u.collapsed {
                u.phase = (u.phase + u.drift).rem_euclid(1000);
            }
        }
        if let Some(c) = &mut self.civilisations {
            let events = if self.chronicle.is_some() {
                c.step_with_chronicle(
                    &mut self.graph,
                    self.tick,
                    self.research.as_ref(),
                    self.chronicle.as_ref(),
                )
            } else {
                c.step_with_research(&mut self.graph, self.tick, self.research.as_ref())
            };
            for e in events {
                self.log(Event::Civil(e));
            }
        }
        if let (Some(r), Some(c)) = (&mut self.research, &mut self.civilisations) {
            let events = if self.chronicle.is_some() {
                r.step_with_chronicle(&self.graph, c, self.tick, self.chronicle.as_ref())
            } else {
                r.step(&self.graph, c, self.tick)
            };
            for e in events {
                self.log(Event::Research(e));
            }
        }
        if let (Some(ch), Some(c), Some(r)) =
            (&mut self.chronicle, &mut self.civilisations, &self.research)
        {
            for e in ch.advance_specialisations(&self.graph, c, r) {
                self.log(Event::Chronicle(e));
            }
        }
        let effects: Vec<_> = self
            .graph
            .universes
            .iter()
            .map(|u| {
                let mut e = self
                    .research
                    .as_ref()
                    .map_or_else(crate::TechEffects::default, |r| r.effects(u.id));
                if let Some(c) = &self.chronicle {
                    let bonus = c.specialisation_effects(u.id);
                    e.pressure_damping += bonus.pressure_damping;
                }
                if let Some(i) = &self.infrastructure {
                    let bonus = i.effects(u.id);
                    e.pressure_damping += bonus.pressure_damping;
                    e.damage_reduction_percent += bonus.damage_reduction_percent;
                }
                e
            })
            .collect();
        let n = self.graph.universes.len();
        let mut damage = if let Some(w) = &mut self.warfare {
            let (events, damage) = if self.chronicle.is_some() {
                w.step_with_personalities(&self.graph, self.tick, true)
            } else {
                w.step(&self.graph, self.tick)
            };
            for e in events {
                self.log(Event::War(e));
            }
            damage
        } else {
            vec![0u32; n]
        };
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
                - tuning.pressure_relief
                - effects[l.a].pressure_damping
                - effects[l.b].pressure_damping
                + self
                    .timeline
                    .as_ref()
                    .map_or(0, |t| t.pressure_bias(l.a, l.b))
                + self
                    .warfare
                    .as_ref()
                    .map_or(0, |w| w.pressure_bias(l.a, l.b, index))
                + self
                    .story
                    .as_ref()
                    .map_or(0, |s| s.pressure_bias(index, self.tick))
                + self
                    .chronicle
                    .as_ref()
                    .map_or(0, |c| c.pressure_bias(index, self.tick));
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
            let harm = (harm * tuning.damage_percent).div_ceil(100);
            damage[l.a] += harm * (100 - effects[l.a].damage_reduction_percent) / 100;
            damage[l.b] += harm * (100 - effects[l.b].damage_reduction_percent) / 100;
        }
        for e in stages {
            self.log(e);
        }
        // Infrastructure receives the same aggregated physical harm, plus
        // military damage; damage is applied only after the snapshot's effects.
        if let Some(i) = &mut self.infrastructure {
            let mut events = Vec::new();
            for (id, &harm) in damage.iter().enumerate() {
                events.extend(i.damage(id, harm));
            }
            for e in events {
                self.log(Event::Infrastructure(e));
            }
        }
        for (u, harm) in self.graph.universes.iter_mut().zip(damage) {
            if u.collapsed {
                continue;
            }
            if harm == 0 {
                u.stability = (u.stability + tuning.repair).min(MAX_STABILITY);
            } else {
                u.stability = u
                    .stability
                    .saturating_sub(harm.min(u32::from(MAX_STABILITY)) as u16);
            }
        }
        self.resolve_cascades();
        if let Some(e) = &mut self.exploration {
            for event in e.advance(
                &mut self.graph,
                self.civilisations.as_mut().unwrap(),
                self.research.as_mut().unwrap(),
                self.timeline.as_mut().unwrap(),
                &mut self.energy,
                self.tick,
                self.warfare.as_ref(),
            ) {
                self.log(Event::Exploration(event));
            }
            self.sync_chronicle();
        }
        self.sync_infrastructure();
        self.close_inactive_treaties();
        if let Some(t) = &mut self.timeline {
            let events = t.after_tick_tuned(&self.graph, self.tick, tuning);
            for e in events {
                self.log(Event::Timeline(e));
            }
        }
        self.sync_warfare();
        let ended = self.campaign_finished();
        if let Some(c) = &mut self.chronicle {
            for e in c.after_tick(&mut self.graph, self.tick, ended) {
                self.log(Event::Chronicle(e));
            }
        }
        self.update_story(None);
    }

    /// Each frontier collapses simultaneously. Each severed edge shocks a still-live
    /// endpoint exactly once, and damage is accumulated before detecting the next wave.
    fn resolve_cascades(&mut self) {
        let tuning = self.tuning();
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
                            .map_or(0, |r| r.effects(other).shock_reduction_percent)
                            + self.chronicle.as_ref().map_or(0, |c| {
                                c.specialisation_effects(other).shock_reduction_percent
                            })
                            + self
                                .infrastructure
                                .as_ref()
                                .map_or(0, |i| i.effects(other).shock_reduction_percent);
                        let harm = (u32::from(harm) * (100 - reduction) / 100) as u16;
                        let harm = (u32::from(harm) * tuning.shock_percent).div_ceil(100) as u16;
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
            if let Some(i) = &mut self.infrastructure {
                let mut events = Vec::new();
                for (id, &harm) in shock.iter().enumerate() {
                    events.extend(i.damage(id, harm));
                }
                for e in events {
                    self.log(Event::Infrastructure(e));
                }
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

#[cfg(test)]
mod timeline_integration_tests {
    use super::*;
    use crate::{Fate, Link, Universe};
    #[test]
    fn public_merge_spends_energy_once_and_does_not_count_deaths() {
        let g = Graph::new(
            (0..3)
                .map(|id| Universe {
                    id,
                    name: format!("T{id}"),
                    position: [id as i32, 0],
                    phase: 0,
                    drift: 0,
                    stability: 1000,
                    population_millions: 1000,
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
        .unwrap();
        for warfare in [false, true] {
            let mut sim = if warfare {
                Simulation::with_warfare(g.clone(), 42, Difficulty::Standard)
            } else {
                Simulation::with_timelines(g.clone(), 42)
            };
            let archived = sim.warfare().map(|w| w.territories()[1]);
            sim.research
                .as_mut()
                .unwrap()
                .unlock_for_test(0, Technology::PhaseAnchors);
            let c = sim.civilisations.as_mut().unwrap();
            c.mediate(0);
            c.mediate(0);
            c.step(&mut sim.graph, 1);
            sim.intervene(Intervention::Merge(0, 0)).unwrap();
            assert_eq!(sim.energy(), 90 - MERGE_COST);
            assert_eq!(sim.lost_millions(), 0);
            if let Some(old) = archived {
                let w = sim.warfare().unwrap();
                assert_eq!(w.territories()[1].owner, None);
                assert_eq!(w.territories()[1].garrison, 0);
                assert_eq!(
                    w.factions()[old.owner.unwrap()].lost,
                    u64::from(old.garrison)
                );
                for (f, p) in w.factions().iter().enumerate() {
                    assert_eq!(p.commissioned, p.lost + w.strength(f));
                }
            }
            assert_eq!(sim.living(), 2);
            assert_eq!(sim.graph().universes()[1].population_millions, 0);
            assert_eq!(
                sim.timeline().unwrap().records()[1].fate,
                Fate::Merged { tick: 0, into: 0 }
            );
            sim.step();
            assert_eq!(sim.lost_millions(), 0);
            assert_eq!(
                sim.timeline().unwrap().survivor_population(sim.graph()),
                3000
            );
            let old = sim.clone();
            assert_eq!(
                sim.intervene(Intervention::Merge(0, 0)),
                Err(ActionError::InsufficientEnergy)
            );
            assert_eq!(sim, old);
        }
    }
}
