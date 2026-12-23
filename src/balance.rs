//! Immutable, versioned campaign balance profiles. Classic preserves the v0.9
//! deterministic rules; Alpha is selected at creation and never changes in play.
use crate::{CampaignRules, Difficulty};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BalanceProfile {
    #[default]
    Classic,
    Alpha,
    Chronicles,
    Infrastructure,
    Exploration,
}
impl BalanceProfile {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Alpha => "alpha",
            Self::Chronicles => "chronicles",
            Self::Infrastructure => "infrastructure",
            Self::Exploration => "exploration",
        }
    }
    pub const fn ruleset(self) -> u32 {
        match self {
            Self::Classic => 7,
            Self::Alpha => 8,
            Self::Chronicles => 9,
            Self::Infrastructure => 10,
            Self::Exploration => 11,
        }
    }
    pub fn tuning(self, difficulty: Difficulty, initial_worlds: usize) -> BalanceTuning {
        let mut rules = difficulty.rules();
        if self == Self::Classic {
            return BalanceTuning {
                rules,
                pressure_relief: 0,
                damage_percent: 100,
                shock_percent: 100,
                repair: 3,
                entropy_scale: 16,
                network_size: 16,
            };
        }
        let size = initial_worlds.max(16) as u32;
        let (regen, relief, damage, shock, repair) = match difficulty {
            Difficulty::Story => (8, 6, 80, 70, 3),
            Difficulty::Standard => (6, 5, 80, 80, 4),
            Difficulty::Expert => (5, 3, 85, 90, 3),
        };
        rules.energy_regen = (regen * size).div_ceil(16).min(60);
        rules.critical_limit = (rules.critical_limit * size as usize).div_ceil(16);
        BalanceTuning {
            rules,
            pressure_relief: relief,
            damage_percent: damage,
            shock_percent: shock,
            repair,
            entropy_scale: 16,
            network_size: size,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BalanceTuning {
    pub rules: CampaignRules,
    pub pressure_relief: i32,
    pub damage_percent: u32,
    pub shock_percent: u32,
    pub repair: u16,
    entropy_scale: u32,
    network_size: u32,
}
impl BalanceTuning {
    pub fn scaled_entropy(self, amount: u16) -> u16 {
        // Round death spikes up, preserving consequences even on large maps.
        (u32::from(amount) * self.entropy_scale).div_ceil(self.network_size) as u16
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_keeps_classic_and_scales_alpha_budget_and_limits() {
        for d in Difficulty::ALL {
            let legacy = BalanceProfile::Classic.tuning(d, 64);
            assert_eq!(legacy.rules, d.rules());
            assert_eq!(legacy.scaled_entropy(45), 45);
            let a = BalanceProfile::Alpha.tuning(d, 16);
            let b = BalanceProfile::Alpha.tuning(d, 64);
            assert_eq!(b.rules.energy_regen, a.rules.energy_regen * 4);
            assert_eq!(b.rules.critical_limit, a.rules.critical_limit * 4);
            assert_eq!(b.scaled_entropy(45), 12);
            assert!(a.damage_percent < 100);
        }
    }
}
