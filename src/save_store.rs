//! Named campaign slots with an explicitly recoverable previous generation.
//! The journal format and simulation fingerprint are unchanged.
use crate::{BalanceProfile, Campaign, CampaignStatus, Difficulty, SaveError, Scenario};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    One,
    Two,
    Three,
    Auto,
}
impl Slot {
    pub const ALL: [Self; 4] = [Self::One, Self::Two, Self::Three, Self::Auto];
    pub const fn name(self) -> &'static str {
        match self {
            Self::One => "1",
            Self::Two => "2",
            Self::Three => "3",
            Self::Auto => "auto",
        }
    }
    pub fn next(self) -> Self {
        Self::ALL[(Self::ALL.iter().position(|&s| s == self).unwrap() + 1) % Self::ALL.len()]
    }
}
impl std::str::FromStr for Slot {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|slot| slot.name() == s)
            .ok_or("slot must be 1, 2, 3 or auto")
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotSummary {
    pub seed: u64,
    pub tick: u64,
    pub scenario: Scenario,
    pub difficulty: Difficulty,
    pub profile: BalanceProfile,
    pub status: CampaignStatus,
    pub decisions: usize,
}
impl From<&Campaign> for SlotSummary {
    fn from(c: &Campaign) -> Self {
        Self {
            seed: c.seed(),
            tick: c.simulation().tick(),
            scenario: c.scenario(),
            difficulty: c.difficulty(),
            profile: c.balance_profile(),
            status: c.simulation().timeline().expect("campaign").status(),
            decisions: c.decisions().len(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotState {
    Empty,
    Valid(SlotSummary),
    Invalid(String),
}

#[derive(Clone, Debug)]
pub struct SaveStore {
    root: PathBuf,
}
impl Default for SaveStore {
    fn default() -> Self {
        let root = env::var_os("INCURSION_DATA_DIR")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                if cfg!(target_os = "windows") {
                    env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("INCURSION"))
                } else if cfg!(target_os = "macos") {
                    env::var_os("HOME")
                        .map(|p| PathBuf::from(p).join("Library/Application Support/INCURSION"))
                } else {
                    env::var_os("XDG_DATA_HOME")
                        .filter(|p| !p.is_empty())
                        .map(PathBuf::from)
                        .or_else(|| {
                            env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share"))
                        })
                        .map(|p| p.join("incursion"))
                }
            })
            .unwrap_or_else(|| PathBuf::from("incursion-data"));
        Self::new(root)
    }
}
impl SaveStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn path(&self, slot: Slot, backup: bool) -> PathBuf {
        self.root.join(format!(
            "slot-{}.{}",
            slot.name(),
            if backup { "previous" } else { "save" }
        ))
    }
    pub fn load(&self, slot: Slot, backup: bool) -> Result<Campaign, SaveError> {
        Campaign::load(self.path(slot, backup))
    }
    pub fn inspect(&self, slot: Slot, backup: bool) -> SlotState {
        match self.load(slot, backup) {
            Ok(c) => SlotState::Valid(SlotSummary::from(&c)),
            Err(SaveError::Io(e)) if e.kind() == io::ErrorKind::NotFound => SlotState::Empty,
            Err(e) => SlotState::Invalid(e.to_string()),
        }
    }
    /// Rotate only a validated primary. Corrupt files never replace the last
    /// known-good backup. A failed backup write aborts the primary update.
    /// One writer per data directory is supported.
    pub fn save(&self, slot: Slot, c: &Campaign) -> Result<(), SaveError> {
        // Encode before touching either generation.
        c.encode()?;
        fs::create_dir_all(&self.root)?;
        match self.load(slot, false) {
            Ok(previous) if previous == *c => return Ok(()),
            Ok(previous) => previous.save(self.path(slot, true))?,
            Err(SaveError::Io(e)) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            Err(_) => {}
        }
        c.save(self.path(slot, false))
    }
    pub fn import(&self, slot: Slot, path: impl AsRef<Path>) -> Result<(), SaveError> {
        let c = Campaign::load(path)?;
        self.save(slot, &c)
    }
    pub fn export(
        &self,
        slot: Slot,
        backup: bool,
        path: impl AsRef<Path>,
    ) -> Result<(), SaveError> {
        self.load(slot, backup)?.save(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let path = env::temp_dir().join(format!(
                "incursion-slot-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn rotation_isolated_slots_and_corrupt_primary_recovery() {
        let tmp = Temp::new();
        let store = SaveStore::new(&tmp.0);
        let mut c = Campaign::new(42, 16, Difficulty::Story).unwrap();
        assert_eq!(store.inspect(Slot::One, false), SlotState::Empty);
        store.save(Slot::One, &c).unwrap();
        let old = c.clone();
        c.step();
        store.save(Slot::One, &c).unwrap();
        assert_eq!(store.load(Slot::One, true).unwrap(), old);
        assert_eq!(store.load(Slot::One, false).unwrap(), c);
        store.save(Slot::One, &c).unwrap(); // duplicate save cannot evict previous generation
        assert_eq!(store.load(Slot::One, true).unwrap(), old);
        assert_eq!(store.inspect(Slot::Two, false), SlotState::Empty);
        fs::write(store.path(Slot::One, false), b"corrupt").unwrap();
        assert!(matches!(
            store.inspect(Slot::One, false),
            SlotState::Invalid(_)
        ));
        assert_eq!(store.load(Slot::One, true).unwrap(), old);
        c.step();
        store.save(Slot::One, &c).unwrap();
        assert_eq!(store.load(Slot::One, true).unwrap(), old);
        assert_eq!(store.load(Slot::One, false).unwrap(), c);
    }
    #[test]
    fn failed_backup_write_leaves_primary_and_invalid_import_is_nonmutating() {
        let tmp = Temp::new();
        let store = SaveStore::new(&tmp.0);
        let c = Campaign::new(4, 8, Difficulty::Standard).unwrap();
        store.save(Slot::Two, &c).unwrap();
        fs::create_dir(store.path(Slot::Two, true)).unwrap();
        let mut later = c.clone();
        later.step();
        assert!(store.save(Slot::Two, &later).is_err());
        assert_eq!(store.load(Slot::Two, false).unwrap(), c);
        let invalid = tmp.0.join("bad");
        fs::write(&invalid, b"not a campaign").unwrap();
        assert!(store.import(Slot::Two, &invalid).is_err());
        assert_eq!(store.load(Slot::Two, false).unwrap(), c);
        let exported = tmp.0.join("export");
        store.export(Slot::Two, false, &exported).unwrap();
        store.import(Slot::Three, &exported).unwrap();
        assert_eq!(store.load(Slot::Three, false).unwrap(), c);
        assert!("../x".parse::<Slot>().is_err());
    }
}
