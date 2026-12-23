//! Suggested campaign progression, not forced unlocks. A new campaign is only
//! created after the player explicitly launches the selected scenario.
use crate::{Campaign, CampaignStatus, Scenario};
pub fn next_scenario(c: &Campaign) -> Option<Scenario> {
    let s = c.simulation();
    let victory = s
        .timeline()
        .is_some_and(|t| t.status() == CampaignStatus::Victory);
    match c.scenario() {
        Scenario::Academy if s.story().is_some_and(|st| st.completed() == 4) => {
            Some(Scenario::Fracture)
        }
        Scenario::Fracture if victory => Some(Scenario::Exodus),
        Scenario::Exodus if victory => Some(Scenario::ColdWar),
        Scenario::ColdWar if victory => Some(Scenario::Sandbox),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{advisor::advise, BalanceProfile, Difficulty};
    #[test]
    fn academy_unlock_is_readonly_and_requires_all_four_lessons() {
        let mut c = Campaign::with_profile(
            42,
            16,
            Difficulty::Story,
            false,
            Scenario::Academy,
            BalanceProfile::Alpha,
        )
        .unwrap();
        assert_eq!(next_scenario(&c), None);
        for _ in 0..3 {
            c.intervene(advise(c.simulation()).unwrap().action).unwrap();
        }
        assert_eq!(next_scenario(&c), None);
        for _ in 0..5 {
            c.step();
        }
        let before = c.clone();
        assert_eq!(next_scenario(&c), Some(Scenario::Fracture));
        assert_eq!(c, before);
    }
}
