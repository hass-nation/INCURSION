//! Procedural cultural values, governments, ideologies and civilisation-specific
//! innovation traditions (ruleset 12). Pure integer definitions with no state.
use crate::{Culture, TechEffects, Technology};

pub const VALUE_LIMIT: i16 = 100;
pub const INNOVATION_TIERS: u8 = 3;

/// Four opposed cultural axes, each in [-100, 100].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Values {
    /// Collective obligation (+) against personal enterprise (-).
    pub solidarity: i16,
    /// Hierarchy and discipline (+) against self-rule (-).
    pub order: i16,
    /// Contact with other realities (+) against seclusion (-).
    pub openness: i16,
    /// Experiment (+) against custom (-).
    pub progress: i16,
}
const fn values(solidarity: i16, order: i16, openness: i16, progress: i16) -> Values {
    Values {
        solidarity,
        order,
        openness,
        progress,
    }
}
impl Values {
    pub const fn axes(self) -> [i16; 4] {
        [self.solidarity, self.order, self.openness, self.progress]
    }
    fn from_axes(a: [i32; 4]) -> Self {
        let c = |v: i32| v.clamp(-i32::from(VALUE_LIMIT), i32::from(VALUE_LIMIT)) as i16;
        values(c(a[0]), c(a[1]), c(a[2]), c(a[3]))
    }
    fn map(self, other: Self, f: impl Fn(i32, i32) -> i32) -> Self {
        let (a, b) = (self.axes(), other.axes());
        Self::from_axes(std::array::from_fn(|i| f(i32::from(a[i]), i32::from(b[i]))))
    }
    /// A stable world signature supplies the variation; its Chronicle culture
    /// supplies the lean, so archives and politics describe the same society.
    pub(crate) fn generate(signature: u64, culture: Culture) -> Self {
        let lean = match culture {
            Culture::Assembly => values(35, -10, 20, 0),
            Culture::Exchange => values(-35, 0, 30, 10),
            Culture::Enclave => values(10, 35, -35, -10),
            Culture::Observatory => values(0, 0, 5, 40),
        };
        let l = lean.axes();
        Self::from_axes(std::array::from_fn(|i| {
            i32::from(l[i]) + ((signature >> (8 + i * 12)) % 121) as i32 - 60
        }))
    }
    /// A divergent timeline or remote settlement inherits, then departs from, its parent.
    pub(crate) fn diverge(self, signature: u64) -> Self {
        let a = self.axes();
        Self::from_axes(std::array::from_fn(|i| {
            i32::from(a[i]) + ((signature >> (5 + i * 11)) % 51) as i32 - 25
        }))
    }
    pub(crate) fn blend(self, other: Self, weight: i32, other_weight: i32) -> Self {
        let total = (weight + other_weight).max(1);
        self.map(other, |a, b| (a * weight + b * other_weight) / total)
    }
    /// Move every axis at most one point towards a dominant neighbour or capital.
    pub(crate) fn approach(self, other: Self) -> Self {
        self.map(other, |a, b| a + (b - a).signum())
    }
    /// 0 (identical) to 100 (opposed on every axis).
    pub fn distance(self, other: Self) -> i32 {
        let (a, b) = (self.axes(), other.axes());
        (0..4)
            .map(|i| i32::from(a[i] - b[i]).abs())
            .sum::<i32>()
            / 8
    }
    /// Weighted agreement with an ideal, in [-100, 100].
    pub fn fit(self, ideal: Self) -> i32 {
        let (a, b) = (self.axes(), ideal.axes());
        let weight: i32 = b.iter().map(|&v| i32::from(v).abs()).sum();
        (0..4)
            .map(|i| i32::from(a[i]) * i32::from(b[i]))
            .sum::<i32>()
            / weight.max(1)
    }
    pub fn tradition(self) -> Tradition {
        let a = self.axes();
        let axis = (0..4)
            .max_by_key(|&i| (a[i].abs(), std::cmp::Reverse(i)))
            .unwrap();
        match (axis, a[axis] >= 0) {
            (0, true) => Tradition::Hearthbound,
            (0, false) => Tradition::Guildwright,
            (1, true) => Tradition::Bulwark,
            (1, false) | (2, true) => Tradition::Wayfarer,
            (3, true) => Tradition::Lumenist,
            _ => Tradition::Rootkeeper,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Government {
    Assembly,
    Directorate,
    Dominion,
    Consortium,
    Communion,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GovernmentEffects {
    pub production: u64,
    pub research: u16,
    /// Credits taken from each solvent member world per tick.
    pub tax: u32,
    pub base_legitimacy: i32,
    /// Worlds administered before overextension creates unrest.
    pub reach: usize,
    /// Added to the state's side of every civil-war exchange.
    pub coercion: i32,
}
impl Government {
    pub const ALL: [Self; 5] = [
        Self::Assembly,
        Self::Directorate,
        Self::Dominion,
        Self::Consortium,
        Self::Communion,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Assembly => "assembly",
            Self::Directorate => "directorate",
            Self::Dominion => "dominion",
            Self::Consortium => "consortium",
            Self::Communion => "communion",
        }
    }
    pub const fn title(self) -> &'static str {
        match self {
            Self::Assembly => "Assembly",
            Self::Directorate => "Directorate",
            Self::Dominion => "Dominion",
            Self::Consortium => "Consortium",
            Self::Communion => "Communion",
        }
    }
    pub const fn description(self) -> &'static str {
        match self {
            Self::Assembly => "Elected councils. High legitimacy, regular elections",
            Self::Directorate => "Rule by examined experts. Faster research",
            Self::Dominion => "Command hierarchy. Wide reach, coercive, brittle consent",
            Self::Consortium => "Shareholder rule. High output and taxes, elections",
            Self::Communion => "Custodians of shared rite. Cohesive, slow to tax",
        }
    }
    pub const fn ideal(self) -> Values {
        match self {
            Self::Assembly => values(50, -70, 40, 0),
            Self::Directorate => values(0, 50, 0, 80),
            Self::Dominion => values(0, 90, -40, 0),
            Self::Consortium => values(-80, 0, 50, 30),
            Self::Communion => values(70, 20, -30, -60),
        }
    }
    pub const fn effects(self) -> GovernmentEffects {
        let e = |production, research, tax, base_legitimacy, reach, coercion| GovernmentEffects {
            production,
            research,
            tax,
            base_legitimacy,
            reach,
            coercion,
        };
        match self {
            Self::Assembly => e(0, 0, 2, 600, 7, 0),
            Self::Directorate => e(0, 1, 2, 540, 8, 2),
            Self::Dominion => e(0, 0, 3, 480, 11, 6),
            Self::Consortium => e(8, 0, 3, 520, 7, 0),
            Self::Communion => e(4, 0, 1, 590, 6, 3),
        }
    }
    pub const fn holds_elections(self) -> bool {
        matches!(self, Self::Assembly | Self::Consortium)
    }
    /// Deterministic best institution for a society, optionally barring the
    /// regime that has just been overthrown.
    pub fn best_for(v: Values, except: Option<Self>) -> Self {
        Self::ALL
            .into_iter()
            .filter(|&g| Some(g) != except)
            .max_by_key(|g| (v.fit(g.ideal()), std::cmp::Reverse(*g as u8)))
            .unwrap()
    }
}
impl std::str::FromStr for Government {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|g| g.name() == s)
            .ok_or("expected assembly, directorate, dominion, consortium or communion")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ideology {
    Stewardship,
    Ascendancy,
    Concord,
    Inquiry,
    Seclusion,
}
impl Ideology {
    pub const ALL: [Self; 5] = [
        Self::Stewardship,
        Self::Ascendancy,
        Self::Concord,
        Self::Inquiry,
        Self::Seclusion,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Stewardship => "Stewardship",
            Self::Ascendancy => "Ascendancy",
            Self::Concord => "Concord",
            Self::Inquiry => "Inquiry",
            Self::Seclusion => "Seclusion",
        }
    }
    pub const fn creed(self) -> &'static str {
        match self {
            Self::Stewardship => "Hold the fault lines; everything else waits",
            Self::Ascendancy => "Only a single power can outlast collapse",
            Self::Concord => "Realities survive in company",
            Self::Inquiry => "What is understood can be repaired",
            Self::Seclusion => "Every open gate is a wound",
        }
    }
    pub const fn ideal(self) -> Values {
        match self {
            Self::Stewardship => values(70, 20, 0, -10),
            Self::Ascendancy => values(-20, 80, 10, 10),
            Self::Concord => values(20, -30, 80, 0),
            Self::Inquiry => values(0, 0, 30, 90),
            Self::Seclusion => values(20, 20, -80, -30),
        }
    }
    /// Symmetric ideological disposition used by the diplomatic baseline.
    pub fn compatibility(self, other: Self) -> i32 {
        use Ideology::*;
        if self == other {
            return if self == Ascendancy { -10 } else { 30 };
        }
        match (self, other) {
            (Ascendancy, Seclusion) | (Seclusion, Ascendancy) => -20,
            (Ascendancy, _) | (_, Ascendancy) => -30,
            (Seclusion, Concord) | (Concord, Seclusion) => -20,
            (Seclusion, _) | (_, Seclusion) => -5,
            (Stewardship, Concord) | (Concord, Stewardship) => 25,
            _ => 15,
        }
    }
}

/// Research heritage of a civilisation. Its three innovations can only be
/// originated by polities of that tradition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tradition {
    Hearthbound,
    Guildwright,
    Bulwark,
    Wayfarer,
    Lumenist,
    Rootkeeper,
}
impl Tradition {
    pub const ALL: [Self; 6] = [
        Self::Hearthbound,
        Self::Guildwright,
        Self::Bulwark,
        Self::Wayfarer,
        Self::Lumenist,
        Self::Rootkeeper,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hearthbound => "Hearthbound",
            Self::Guildwright => "Guildwright",
            Self::Bulwark => "Bulwark",
            Self::Wayfarer => "Wayfarer",
            Self::Lumenist => "Lumenist",
            Self::Rootkeeper => "Rootkeeper",
        }
    }
    /// Shared physical technologies pursued first by laboratories in this tradition.
    pub const fn focus(self) -> &'static [Technology] {
        use Technology::*;
        match self {
            Self::Hearthbound => &[GateLogistics, SanctuaryNetworks],
            Self::Guildwright => &[GateLogistics, SupplySynthesis],
            Self::Bulwark => &[ResonanceMapping, PhaseAnchors, CascadeShields],
            Self::Wayfarer => &[GateLogistics, ResonanceMapping, SurveyProbes],
            Self::Lumenist => &[ResonanceMapping, SurveyProbes, NullLattice],
            Self::Rootkeeper => &[GateLogistics, SupplySynthesis, PhaseAnchors],
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Innovation {
    pub tradition: Tradition,
    /// 1 to [`INNOVATION_TIERS`].
    pub tier: u8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InnovationEffects {
    pub tech: TechEffects,
    pub research: u16,
    pub unrest_relief: i32,
    pub tax: u32,
}
impl Innovation {
    pub const fn cost(self) -> u32 {
        match self.tier {
            1 => 130,
            2 => 260,
            _ => 430,
        }
    }
    pub const fn name(self) -> &'static str {
        match (self.tradition, self.tier) {
            (Tradition::Hearthbound, 1) => "Mutual granaries",
            (Tradition::Hearthbound, 2) => "Open-door statutes",
            (Tradition::Hearthbound, _) => "The long table",
            (Tradition::Guildwright, 1) => "Transit bonds",
            (Tradition::Guildwright, 2) => "Phase-forged tooling",
            (Tradition::Guildwright, _) => "Futures exchange",
            (Tradition::Bulwark, 1) => "Fault-line cadres",
            (Tradition::Bulwark, 2) => "Tessellated wards",
            (Tradition::Bulwark, _) => "Unbroken watch",
            (Tradition::Wayfarer, 1) => "Pilot confraternities",
            (Tradition::Wayfarer, 2) => "Braided corridors",
            (Tradition::Wayfarer, _) => "Diaspora charter",
            (Tradition::Lumenist, 1) => "Public instruments",
            (Tradition::Lumenist, 2) => "Dissonance calculus",
            (Tradition::Lumenist, _) => "Harmonic census",
            (Tradition::Rootkeeper, 1) => "Seed vaults",
            (Tradition::Rootkeeper, 2) => "Quiet disciplines",
            (Tradition::Rootkeeper, _) => "Deep-rooted settlements",
        }
    }
    pub fn effects(self) -> InnovationEffects {
        let mut e = InnovationEffects::default();
        match (self.tradition, self.tier) {
            (Tradition::Hearthbound, 1) => e.unrest_relief = 2,
            (Tradition::Hearthbound, 2) => e.tech.evacuation_bonus = 150,
            (Tradition::Hearthbound, _) => {
                e.unrest_relief = 3;
                e.tech.production_bonus = 5;
            }
            (Tradition::Guildwright, 1) => e.tax = 1,
            (Tradition::Guildwright, 2) => e.tech.production_bonus = 12,
            (Tradition::Guildwright, _) => {
                e.tax = 1;
                e.tech.production_bonus = 8;
            }
            (Tradition::Bulwark, 1) => e.tech.damage_reduction_percent = 5,
            (Tradition::Bulwark, 2) => e.tech.pressure_damping = 2,
            (Tradition::Bulwark, _) => e.tech.shock_reduction_percent = 10,
            (Tradition::Wayfarer, 1) => e.tech.evacuation_bonus = 100,
            (Tradition::Wayfarer, 2) => e.tech.pressure_damping = 2,
            (Tradition::Wayfarer, _) => {
                e.tech.evacuation_bonus = 150;
                e.unrest_relief = 1;
            }
            (Tradition::Lumenist, 1) => e.research = 1,
            (Tradition::Lumenist, 2) => e.tech.pressure_damping = 2,
            (Tradition::Lumenist, _) => {
                e.research = 1;
                e.tech.damage_reduction_percent = 5;
            }
            (Tradition::Rootkeeper, 1) => e.tech.production_bonus = 10,
            (Tradition::Rootkeeper, 2) => e.unrest_relief = 2,
            (Tradition::Rootkeeper, _) => {
                e.tech.production_bonus = 5;
                e.tech.shock_reduction_percent = 5;
            }
        }
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn values_metrics_are_bounded_symmetric_and_deterministic() {
        for s in 0..2000u64 {
            let sig = s.wrapping_mul(0x9e3779b97f4a7c15);
            let a = Values::generate(sig, Culture::Assembly);
            let b = Values::generate(!sig, Culture::Enclave).diverge(sig);
            assert_eq!(a, Values::generate(sig, Culture::Assembly));
            for v in a.axes().into_iter().chain(b.axes()) {
                assert!((-VALUE_LIMIT..=VALUE_LIMIT).contains(&v));
            }
            assert_eq!(a.distance(b), b.distance(a));
            assert_eq!(a.distance(a), 0);
            assert!((0..=100).contains(&a.distance(b)));
            for g in Government::ALL {
                assert!((-100..=100).contains(&a.fit(g.ideal())));
                assert_ne!(Government::best_for(a, Some(g)), g);
            }
            if a != b {
                assert!(a.approach(b).distance(b) <= a.distance(b));
            }
            assert_eq!(a.blend(b, 1, 0), a);
        }
    }
    #[test]
    fn every_society_axis_reaches_a_tradition_and_a_regime() {
        let mut traditions = std::collections::BTreeSet::new();
        let mut regimes = std::collections::BTreeSet::new();
        for s in 0..400u64 {
            let v = Values::generate(s.wrapping_mul(0x9e3779b97f4a7c15), Culture::Exchange)
                .diverge(s.wrapping_mul(0xbf58476d1ce4e5b9));
            traditions.insert(v.tradition());
            regimes.insert(Government::best_for(v, None) as u8);
        }
        assert_eq!(traditions.len(), Tradition::ALL.len());
        assert_eq!(regimes.len(), Government::ALL.len());
    }
    #[test]
    fn ideology_compatibility_is_symmetric_and_names_are_unique() {
        for a in Ideology::ALL {
            for b in Ideology::ALL {
                assert_eq!(a.compatibility(b), b.compatibility(a));
            }
        }
        let names: std::collections::BTreeSet<_> = Tradition::ALL
            .into_iter()
            .flat_map(|tradition| {
                (1..=INNOVATION_TIERS).map(move |tier| Innovation { tradition, tier }.name())
            })
            .collect();
        assert_eq!(names.len(), 18);
    }
}
