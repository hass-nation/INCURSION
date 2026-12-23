//! Deterministic, optional political and economic layer. All units are abstract
//! game values except population, which is measured in millions.
use crate::{Graph, Research, UniverseId, MAX_STABILITY};

pub const STOCK_CAP: u32 = 5_000;
pub const AID_COST: u32 = 20;
pub const MEDIATE_COST: u32 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doctrine {
    Custodian,
    Mercantile,
    Isolationist,
}
impl Doctrine {
    fn repair_threshold(self) -> u16 {
        match self {
            Self::Custodian => 780,
            Self::Mercantile => 580,
            Self::Isolationist => 680,
        }
    }
    fn treaty_threshold(self) -> i16 {
        match self {
            Self::Custodian => 20,
            Self::Mercantile => 10,
            Self::Isolationist => 55,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Civilisation {
    pub doctrine: Doctrine,
    pub supplies: u32,
    pub credits: u32,
    pub cohesion: u16,
    pub capacity_millions: u32,
    pub received_millions: u64,
    pub evacuated_millions: u64,
    pub shortages: u64,
    pub repairs: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    Closed,
    Neutral,
    Accord,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diplomacy {
    pub trust: i16,
    pub relation: Relation,
    pub traded: u64,
    pub migrated: u64,
    pub joint_repairs: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CivilEvent {
    Shortage {
        universe: UniverseId,
        missing: u32,
    },
    LocalRepair {
        universe: UniverseId,
        restored: u16,
    },
    RelationChanged {
        link: usize,
        relation: Relation,
    },
    Trade {
        from: UniverseId,
        to: UniverseId,
        supplies: u32,
        credits: u32,
    },
    JointRepair {
        link: usize,
        reduced: u16,
    },
    Evacuation {
        from: UniverseId,
        to: UniverseId,
        millions: u32,
    },
    Aid {
        universe: UniverseId,
        supplies: u32,
    },
    Mediation {
        link: usize,
        trust: i16,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Civilisations {
    societies: Vec<Civilisation>,
    diplomacy: Vec<Diplomacy>,
    total_migrated: u64,
    total_traded: u64,
}

fn demand(population: u32) -> u32 {
    population.div_ceil(120).max(1)
}

impl Civilisations {
    pub(crate) fn new(graph: &Graph) -> Self {
        let societies = graph
            .universes()
            .iter()
            .map(|u| {
                let doctrine = match (u.phase as usize + u.id) % 3 {
                    0 => Doctrine::Custodian,
                    1 => Doctrine::Mercantile,
                    _ => Doctrine::Isolationist,
                };
                let d = demand(u.population_millions);
                Civilisation {
                    doctrine,
                    supplies: d.saturating_mul(5).min(STOCK_CAP),
                    credits: 90 + (u.phase as u32 % 50),
                    cohesion: 800,
                    capacity_millions: u
                        .population_millions
                        .saturating_add(u.population_millions / 2)
                        .saturating_add(100),
                    received_millions: 0,
                    evacuated_millions: 0,
                    shortages: 0,
                    repairs: 0,
                }
            })
            .collect();
        let diplomacy = graph
            .links()
            .iter()
            .map(|l| Diplomacy {
                trust: (l.weight as i16 / 30).clamp(0, 32),
                relation: if l.separated
                    || graph.universes()[l.a].collapsed
                    || graph.universes()[l.b].collapsed
                {
                    Relation::Closed
                } else {
                    Relation::Neutral
                },
                traded: 0,
                migrated: 0,
                joint_repairs: 0,
            })
            .collect();
        Self {
            societies,
            diplomacy,
            total_migrated: 0,
            total_traded: 0,
        }
    }
    pub(crate) fn split_world(&mut self, parent: UniverseId) {
        let p = &mut self.societies[parent];
        let child = Civilisation {
            doctrine: p.doctrine,
            supplies: p.supplies / 4,
            credits: p.credits / 4,
            cohesion: p.cohesion.saturating_sub(50),
            capacity_millions: p.capacity_millions / 4,
            received_millions: 0,
            evacuated_millions: 0,
            shortages: 0,
            repairs: 0,
        };
        p.supplies -= child.supplies;
        p.credits -= child.credits;
        p.capacity_millions -= child.capacity_millions;
        self.societies.push(child);
    }
    pub(crate) fn merge_worlds(
        &mut self,
        into: UniverseId,
        source: UniverseId,
        target_pop: u32,
        source_pop: u32,
    ) {
        let archived = self.societies[source].clone();
        let target = &mut self.societies[into];
        target.supplies = (target.supplies + archived.supplies).min(STOCK_CAP);
        target.credits = (target.credits + archived.credits).min(STOCK_CAP);
        target.capacity_millions = target
            .capacity_millions
            .saturating_add(archived.capacity_millions);
        let weighted = (u64::from(target.cohesion) * u64::from(target_pop)
            + u64::from(archived.cohesion) * u64::from(source_pop))
            / u64::from(target_pop + source_pop);
        target.cohesion = (weighted as u16).saturating_sub(80);
        // Keep historical counters at their original identities for audit/ledger reconciliation.
        let source = &mut self.societies[source];
        source.supplies = 0;
        source.credits = 0;
        source.capacity_millions = 0;
        source.cohesion = 0;
    }
    pub(crate) fn extend_links(&mut self, graph: &Graph) {
        for l in &graph.links()[self.diplomacy.len()..] {
            self.diplomacy.push(Diplomacy {
                trust: (l.weight as i16 / 30).clamp(0, 32),
                relation: Relation::Neutral,
                traded: 0,
                migrated: 0,
                joint_repairs: 0,
            });
        }
    }
    pub fn societies(&self) -> &[Civilisation] {
        &self.societies
    }
    pub(crate) fn societies_mut(&mut self) -> &mut [Civilisation] {
        &mut self.societies
    }
    pub fn diplomacy(&self) -> &[Diplomacy] {
        &self.diplomacy
    }
    pub fn total_migrated(&self) -> u64 {
        self.total_migrated
    }
    pub fn total_traded(&self) -> u64 {
        self.total_traded
    }

    pub(crate) fn aid(&mut self, id: UniverseId) -> Option<CivilEvent> {
        let c = self.societies.get_mut(id)?;
        let amount = (STOCK_CAP - c.supplies).min(200);
        if amount == 0 && c.cohesion == 1000 {
            return None;
        }
        c.supplies += amount;
        c.cohesion = (c.cohesion + 70).min(1000);
        Some(CivilEvent::Aid {
            universe: id,
            supplies: amount,
        })
    }

    pub(crate) fn mediate(&mut self, index: usize) -> Option<CivilEvent> {
        let d = self.diplomacy.get_mut(index)?;
        if d.trust == 100 {
            return None;
        }
        d.trust = (d.trust + 35).min(100);
        Some(CivilEvent::Mediation {
            link: index,
            trust: d.trust,
        })
    }

    // Physical separation or collapse invalidates any treaty immediately.
    pub(crate) fn close_inactive(&mut self, graph: &Graph) -> Vec<CivilEvent> {
        let mut events = Vec::new();
        for (idx, l) in graph.links().iter().enumerate() {
            if (l.separated || graph.universes()[l.a].collapsed || graph.universes()[l.b].collapsed)
                && self.diplomacy[idx].relation != Relation::Closed
            {
                self.diplomacy[idx].relation = Relation::Closed;
                events.push(CivilEvent::RelationChanged {
                    link: idx,
                    relation: Relation::Closed,
                });
            }
        }
        events
    }

    /// Ordered economic phases: production/consumption, local decisions,
    /// relations, reciprocal trading/repair, then simultaneous migration.
    #[cfg(test)]
    pub(crate) fn step(&mut self, graph: &mut Graph, tick: u64) -> Vec<CivilEvent> {
        self.step_with_research(graph, tick, None)
    }
    pub(crate) fn step_with_research(
        &mut self,
        graph: &mut Graph,
        tick: u64,
        research: Option<&Research>,
    ) -> Vec<CivilEvent> {
        self.step_with_chronicle(graph, tick, research, None)
    }
    pub(crate) fn step_with_chronicle(
        &mut self,
        graph: &mut Graph,
        tick: u64,
        research: Option<&Research>,
        chronicle: Option<&crate::Chronicle>,
    ) -> Vec<CivilEvent> {
        let mut events = Vec::new();
        for (i, u) in graph.universes.iter_mut().enumerate() {
            if u.collapsed {
                continue;
            }
            let c = &mut self.societies[i];
            let d = demand(u.population_millions);
            // Healthy worlds produce a surplus; fragile worlds struggle to sustain themselves.
            let efficiency = match c.doctrine {
                Doctrine::Custodian => 115,
                Doctrine::Mercantile => 145,
                Doctrine::Isolationist => 125,
            };
            let efficiency = efficiency
                + research.map_or(0, |r| r.effects(i).production_bonus)
                + chronicle.map_or(0, |c| c.specialisation_effects(i).production_bonus);
            let production = (u64::from(d) * efficiency * u64::from(u.stability) / 100_000)
                .min(u64::from(STOCK_CAP)) as u32;
            c.supplies = (c.supplies + production).min(STOCK_CAP);
            c.credits = (c.credits + 3 + u32::from(u.stability) / 250).min(STOCK_CAP);
            if c.supplies < d {
                let missing = d - c.supplies;
                c.supplies = 0;
                c.shortages = c.shortages.saturating_add(1);
                c.cohesion = c.cohesion.saturating_sub(45);
                events.push(CivilEvent::Shortage {
                    universe: i,
                    missing,
                });
            } else {
                c.supplies -= d;
                c.cohesion = (c.cohesion + 6).min(1000);
            }
            // Factions spend their own credits, never the player's shared energy.
            if u.stability < c.doctrine.repair_threshold() && c.credits >= 32 && c.cohesion >= 200 {
                c.credits -= 32;
                let restored = (MAX_STABILITY - u.stability).min(65);
                u.stability += restored;
                c.repairs = c.repairs.saturating_add(1);
                events.push(CivilEvent::LocalRepair {
                    universe: i,
                    restored,
                });
            }
        }

        // Recalculate relations from post-economy state, before any exchanges.
        for (idx, l) in graph.links.iter().enumerate() {
            if l.separated || graph.universes[l.a].collapsed || graph.universes[l.b].collapsed {
                continue;
            }
            let d = &mut self.diplomacy[idx];
            let a = &self.societies[l.a];
            let b = &self.societies[l.b];
            let stress = a.cohesion.min(b.cohesion);
            let change = if stress < 250 {
                -4
            } else if l.pressure >= 850 {
                -2
            } else if l.pressure >= 500 {
                2
            } else {
                1
            };
            d.trust = (d.trust + change + chronicle.map_or(0, |c| c.trust_bias(l.a, l.b)))
                .clamp(-100, 100);
            let threshold = a
                .doctrine
                .treaty_threshold()
                .max(b.doctrine.treaty_threshold());
            // Hysteresis avoids constant treaty oscillation near a threshold.
            let next = if d.trust < -20 || stress < 100 {
                Relation::Closed
            } else if d.trust >= threshold
                || (d.relation == Relation::Accord && d.trust >= threshold - 15)
            {
                Relation::Accord
            } else {
                Relation::Neutral
            };
            if next != d.relation {
                d.relation = next;
                events.push(CivilEvent::RelationChanged {
                    link: idx,
                    relation: next,
                });
            }
        }

        // Rotate the first eligible link each tick to mitigate starvation for high indices.
        let edge_count = graph.links.len();
        for offset in 0..edge_count {
            let idx = ((tick % edge_count as u64) as usize + offset) % edge_count;
            let l = &mut graph.links[idx];
            if l.separated
                || graph.universes[l.a].collapsed
                || graph.universes[l.b].collapsed
                || self.diplomacy[idx].relation != Relation::Accord
            {
                continue;
            }
            let (a, b) = self.societies.split_at_mut(l.b);
            let ca = &mut a[l.a];
            let cb = &mut b[0];
            let da = demand(graph.universes[l.a].population_millions);
            let db = demand(graph.universes[l.b].population_millions);
            // Higher-than-two-tick reserve may be exported to a world below one tick.
            let trade = |seller: &mut Civilisation,
                         buyer: &mut Civilisation,
                         seller_d: u32,
                         buyer_d: u32| {
                let qty = seller
                    .supplies
                    .saturating_sub(seller_d.saturating_mul(2))
                    .min(buyer_d.saturating_sub(buyer.supplies))
                    .min(STOCK_CAP - buyer.supplies)
                    .min(100)
                    .min(buyer.credits.saturating_mul(5))
                    .min((STOCK_CAP - seller.credits).saturating_mul(5));
                let price = qty.div_ceil(5);
                seller.supplies -= qty;
                buyer.supplies += qty;
                seller.credits += price;
                buyer.credits -= price;
                (qty, price)
            };
            let (qty, price) = trade(ca, cb, da, db);
            let (from, to, qty, price) = if qty > 0 {
                (l.a, l.b, qty, price)
            } else {
                let (q, p) = trade(cb, ca, db, da);
                (l.b, l.a, q, p)
            };
            let d = &mut self.diplomacy[idx];
            if qty > 0 {
                d.traded = d.traded.saturating_add(u64::from(qty));
                self.total_traded = self.total_traded.saturating_add(u64::from(qty));
                d.trust = (d.trust + 2).min(100);
                events.push(CivilEvent::Trade {
                    from,
                    to,
                    supplies: qty,
                    credits: price,
                });
            }
            if l.pressure >= 500 && ca.credits >= 18 && cb.credits >= 18 {
                ca.credits -= 18;
                cb.credits -= 18;
                let reduced = l.pressure.min(70);
                l.pressure -= reduced;
                d.joint_repairs = d.joint_repairs.saturating_add(1);
                events.push(CivilEvent::JointRepair { link: idx, reduced });
            }
        }

        // Each source chooses a single safer partner from a frozen population/risk snapshot.
        // Capacity is reserved in descending urgency order, then transfers are committed.
        let mut plans = Vec::new();
        for u in graph.universes() {
            if u.collapsed || u.stability >= 450 || u.population_millions < 2 {
                continue;
            }
            let mut candidates = graph.adjacent[u.id].iter().filter_map(|&idx| {
                let l = &graph.links[idx];
                let other = if l.a == u.id { l.b } else { l.a };
                let target = &graph.universes[other];
                let c = &self.societies[other];
                if l.separated
                    || l.pressure >= 900
                    || target.collapsed
                    || self.diplomacy[idx].relation != Relation::Accord
                    || target.stability < 650
                    || c.cohesion < 350
                    || c.capacity_millions <= target.population_millions
                {
                    return None;
                }
                Some((target.stability, c.cohesion, std::cmp::Reverse(other), idx))
            });
            if let Some((_, _, std::cmp::Reverse(to), idx)) = candidates.by_ref().max() {
                plans.push((u.stability, u.id, to, idx));
            }
        }
        plans.sort_unstable();
        let mut room: Vec<_> = graph
            .universes()
            .iter()
            .zip(&self.societies)
            .map(|(u, c)| c.capacity_millions.saturating_sub(u.population_millions))
            .collect();
        let mut transfers = Vec::new();
        for (_, from, to, idx) in plans {
            let u = &graph.universes[from];
            let limit = u.population_millions.saturating_sub(1);
            let bonus = research.map_or(0, |r| r.effects(from).evacuation_bonus)
                + chronicle.map_or(0, |c| c.specialisation_effects(from).evacuation_bonus);
            let divisor = if bonus > 0 { 8 } else { 12 };
            let qty = (u.population_millions / divisor)
                .max(1)
                .min(limit)
                .min(500 + bonus)
                .min(room[to])
                .min(self.societies[from].credits.saturating_mul(25));
            if qty == 0 {
                continue;
            }
            self.societies[from].credits -= qty.div_ceil(25);
            room[to] -= qty;
            transfers.push((from, to, idx, qty));
        }
        for (from, to, idx, qty) in transfers {
            graph.universes[from].population_millions -= qty;
            graph.universes[to].population_millions += qty;
            self.societies[from].evacuated_millions = self.societies[from]
                .evacuated_millions
                .saturating_add(u64::from(qty));
            self.societies[to].received_millions = self.societies[to]
                .received_millions
                .saturating_add(u64::from(qty));
            self.societies[to].cohesion = self.societies[to].cohesion.saturating_sub(10);
            self.diplomacy[idx].migrated =
                self.diplomacy[idx].migrated.saturating_add(u64::from(qty));
            self.total_migrated = self.total_migrated.saturating_add(u64::from(qty));
            events.push(CivilEvent::Evacuation {
                from,
                to,
                millions: qty,
            });
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Link, Universe};

    fn fixture(stabilities: &[u16], populations: &[u32], pairs: &[(usize, usize, u16)]) -> Graph {
        Graph::new(
            stabilities
                .iter()
                .zip(populations)
                .enumerate()
                .map(|(id, (&stability, &population_millions))| Universe {
                    id,
                    name: format!("R-{id}"),
                    position: [id as i32, 0],
                    phase: 0,
                    drift: 0,
                    stability,
                    population_millions,
                    collapsed: stability == 0,
                })
                .collect(),
            pairs
                .iter()
                .map(|&(a, b, pressure)| Link {
                    a,
                    b,
                    pressure,
                    weight: 800,
                    separated: false,
                })
                .collect(),
        )
        .unwrap()
    }
    fn friendly(graph: &Graph) -> Civilisations {
        let mut c = Civilisations::new(graph);
        for d in &mut c.diplomacy {
            d.trust = 100;
            d.relation = Relation::Accord;
        }
        c
    }

    #[test]
    fn supply_trade_conserves_stock_and_credits_after_production() {
        let mut g = fixture(&[1000, 1000], &[1200, 1200], &[(0, 1, 0)]);
        let mut c = friendly(&g);
        c.societies[0].supplies = 500;
        c.societies[0].capacity_millions = 1200; // isolate the trade phase from migration
        c.societies[1].supplies = 0;
        // Force a shortage after production: the receiving world has no stock and a
        // low production efficiency due to instability, but remains a treaty partner.
        g.universes[1].stability = 100;
        c.societies[1].credits = 0; // income of +3 permits at most 15 supply.
        let events = c.step(&mut g, 1);
        let (qty, paid) = events
            .iter()
            .find_map(|e| match e {
                CivilEvent::Trade {
                    from: 0,
                    to: 1,
                    supplies,
                    credits,
                } => Some((*supplies, *credits)),
                _ => None,
            })
            .expect("surplus traded");
        assert_eq!(qty, 10);
        assert_eq!(paid, 2);
        // Custodian produces 11, consumes 10, and transfers 10.
        assert_eq!(c.societies[0].supplies, 491);
        assert_eq!(c.societies[1].supplies, 10);
        assert_eq!(c.societies[0].credits, 99);
        assert_eq!(c.societies[1].credits, 1);
        assert_eq!(c.total_traded(), 10);
    }
    #[test]
    fn treaty_joint_repair_spends_both_budgets() {
        let mut g = fixture(&[900, 900], &[1200, 1200], &[(0, 1, 600)]);
        let mut c = friendly(&g);
        let before: Vec<_> = c.societies.iter().map(|s| s.credits).collect();
        let events = c.step(&mut g, 1);
        assert_eq!(g.links()[0].pressure, 530);
        assert_eq!(c.societies[0].credits, before[0] + 6 - 18);
        assert_eq!(c.societies[1].credits, before[1] + 6 - 18);
        assert!(events.contains(&CivilEvent::JointRepair {
            link: 0,
            reduced: 70
        }));
    }
    #[test]
    fn evacuation_reserves_capacity_by_urgency() {
        let mut g = fixture(
            &[100, 200, 900],
            &[1200, 1200, 1000],
            &[(0, 2, 0), (1, 2, 0)],
        );
        let mut c = friendly(&g);
        c.societies[2].capacity_millions = 1100;
        let events = c.step(&mut g, 1);
        assert_eq!(g.universes[2].population_millions, 1100);
        assert_eq!(g.universes[0].population_millions, 1100);
        assert_eq!(g.universes[1].population_millions, 1200);
        assert_eq!(c.total_migrated(), 100);
        assert_eq!(c.societies[2].received_millions, 100);
        assert!(events.contains(&CivilEvent::Evacuation {
            from: 0,
            to: 2,
            millions: 100
        }));
    }
    #[test]
    fn isolationist_requires_higher_trust_and_closed_links_stay_closed() {
        let mut g = fixture(&[950, 950], &[1200, 1200], &[(0, 1, 0)]);
        let mut c = Civilisations::new(&g);
        c.societies[0].doctrine = Doctrine::Isolationist;
        c.diplomacy[0].trust = 30;
        c.step(&mut g, 1);
        assert_eq!(c.diplomacy[0].relation, Relation::Neutral);
        c.mediate(0).unwrap();
        c.step(&mut g, 2);
        assert_eq!(c.diplomacy[0].relation, Relation::Accord);
        g.links[0].separated = true;
        assert_eq!(
            c.close_inactive(&g),
            vec![CivilEvent::RelationChanged {
                link: 0,
                relation: Relation::Closed
            }]
        );
        assert!(c.close_inactive(&g).is_empty());
        c.step(&mut g, 3);
        assert_eq!(c.diplomacy[0].relation, Relation::Closed);
    }
}
