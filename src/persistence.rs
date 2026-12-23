//! Versioned, dependency-free event-sourced campaigns. Snapshots are regenerated
//! from a seed and accepted player commands; arbitrary graph state is never deserialised.
use crate::{
    generate, ActionError, Difficulty, GraphError, Intervention, Simulation, Stance, Technology,
    MAX_UNIVERSES,
};
use crate::{BalanceProfile, CrisisChoice, Scenario};
use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub const SAVE_VERSION: u32 = 1;
pub const RULESET_VERSION: u32 = 11;
pub const MAX_SAVE_BYTES: usize = 256 * 1024;
pub const MAX_DECISIONS: usize = 4096;
static TEMP_NONCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub tick: u64,
    pub action: Intervention,
}
#[derive(Debug)]
pub enum SaveError {
    Io(io::Error),
    Graph(GraphError),
    Format(&'static str),
    UnsupportedVersion,
    TooLarge,
    JournalFull,
    ChecksumMismatch,
    StateMismatch,
    ReplayRejected {
        index: usize,
        tick: u64,
        error: ActionError,
    },
    TickOutOfRange,
}
impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Graph(e) => write!(f, "generation error: {e}"),
            Self::Format(e) => write!(f, "invalid save: {e}"),
            Self::UnsupportedVersion => write!(f, "unsupported save format or ruleset"),
            Self::TooLarge => write!(f, "save exceeds size limit"),
            Self::JournalFull => write!(f, "decision journal full"),
            Self::ChecksumMismatch => write!(f, "save integrity checksum mismatch"),
            Self::StateMismatch => write!(f, "reconstructed state fingerprint mismatch"),
            Self::ReplayRejected { index, tick, error } => {
                write!(f, "decision {index} at tick {tick} rejected: {error:?}")
            }
            Self::TickOutOfRange => write!(f, "replay tick outside campaign history"),
        }
    }
}
impl std::error::Error for SaveError {}
impl From<io::Error> for SaveError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<GraphError> for SaveError {
    fn from(e: GraphError) -> Self {
        Self::Graph(e)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CampaignActionError {
    Rejected(ActionError),
    JournalFull,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Campaign {
    seed: u64,
    count: usize,
    difficulty: Difficulty,
    warfare: bool,
    scenario: Scenario,
    sim: Simulation,
    decisions: Vec<Decision>,
}
impl Campaign {
    pub fn new(seed: u64, count: usize, difficulty: Difficulty) -> Result<Self, SaveError> {
        Self::with_mode(seed, count, difficulty, false)
    }
    pub fn with_mode(
        seed: u64,
        count: usize,
        difficulty: Difficulty,
        warfare: bool,
    ) -> Result<Self, SaveError> {
        Self::with_scenario(seed, count, difficulty, warfare, Scenario::Sandbox)
    }
    pub fn with_scenario(
        seed: u64,
        count: usize,
        difficulty: Difficulty,
        warfare: bool,
        scenario: Scenario,
    ) -> Result<Self, SaveError> {
        Self::with_profile(
            seed,
            count,
            difficulty,
            warfare,
            scenario,
            BalanceProfile::Classic,
        )
    }
    pub fn with_profile(
        seed: u64,
        count: usize,
        difficulty: Difficulty,
        warfare: bool,
        scenario: Scenario,
        profile: BalanceProfile,
    ) -> Result<Self, SaveError> {
        if !scenario.valid_mode(warfare) {
            return Err(SaveError::Format("scenario incompatible with warfare mode"));
        }
        let graph = generate(seed, count)?;
        Ok(Self {
            seed,
            count,
            difficulty,
            warfare,
            scenario,
            sim: Simulation::with_scenario(graph, seed, difficulty, warfare, scenario, profile),
            decisions: Vec::new(),
        })
    }
    pub fn balance_profile(&self) -> BalanceProfile {
        self.sim.balance_profile()
    }
    pub fn scenario(&self) -> Scenario {
        self.scenario
    }
    pub fn warfare_enabled(&self) -> bool {
        self.warfare
    }
    pub fn seed(&self) -> u64 {
        self.seed
    }
    pub fn original_count(&self) -> usize {
        self.count
    }
    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
    }
    pub fn simulation(&self) -> &Simulation {
        &self.sim
    }
    pub fn decisions(&self) -> &[Decision] {
        &self.decisions
    }
    pub fn step(&mut self) {
        self.sim.step();
    }
    pub fn intervene(&mut self, action: Intervention) -> Result<(), CampaignActionError> {
        if self.decisions.len() >= MAX_DECISIONS {
            return Err(CampaignActionError::JournalFull);
        }
        let tick = self.sim.tick();
        self.sim
            .intervene(action.clone())
            .map_err(CampaignActionError::Rejected)?;
        self.decisions.push(Decision { tick, action });
        Ok(())
    }
    /// Historical state includes all accepted commands at the requested tick,
    /// even multiple commands issued while the simulation was paused.
    pub fn snapshot_at(&self, tick: u64) -> Result<Simulation, SaveError> {
        if tick > self.sim.tick() {
            return Err(SaveError::TickOutOfRange);
        }
        let cutoff = self.decisions.partition_point(|d| d.tick <= tick);
        Self::reconstruct(
            self.seed,
            self.count,
            self.difficulty,
            self.warfare,
            self.scenario,
            self.balance_profile(),
            tick,
            &self.decisions[..cutoff],
        )
    }
    fn reconstruct(
        seed: u64,
        count: usize,
        difficulty: Difficulty,
        warfare: bool,
        scenario: Scenario,
        profile: BalanceProfile,
        end: u64,
        decisions: &[Decision],
    ) -> Result<Simulation, SaveError> {
        if end > difficulty.rules().ticks || decisions.len() > MAX_DECISIONS {
            return Err(SaveError::TickOutOfRange);
        }
        let mut sim = Self::with_profile(seed, count, difficulty, warfare, scenario, profile)?.sim;
        for (index, d) in decisions.iter().enumerate() {
            if d.tick < sim.tick() || d.tick > end {
                return Err(SaveError::Format("decision ordering or tick"));
            }
            while sim.tick() < d.tick {
                let before = sim.tick();
                sim.step();
                if sim.tick() == before {
                    return Err(SaveError::Format("decision beyond terminal state"));
                }
            }
            sim.intervene(d.action.clone())
                .map_err(|error| SaveError::ReplayRejected {
                    index,
                    tick: d.tick,
                    error,
                })?;
        }
        while sim.tick() < end {
            let before = sim.tick();
            sim.step();
            if sim.tick() == before {
                return Err(SaveError::Format("tick beyond terminal state"));
            }
        }
        Ok(sim)
    }
    pub fn fingerprint(&self) -> u64 {
        fingerprint(&self.sim)
    }
    pub fn encode(&self) -> Result<String, SaveError> {
        if self.decisions.len() > MAX_DECISIONS {
            return Err(SaveError::JournalFull);
        }
        let ruleset = self.balance_profile().ruleset();
        let mut body=format!("INCURSION-SAVE {SAVE_VERSION} {ruleset}\nseed {}\ncount {}\ndifficulty {}\nwarfare {}\nscenario {}\ntick {}\ndecisions {}\n",self.seed,self.count,self.difficulty.name(),if self.warfare{ "on" }else{ "off" },self.scenario.name(),self.sim.tick(),self.decisions.len());
        for d in &self.decisions {
            body.push_str(&format!("{} {}\n", d.tick, encode_action(&d.action)));
        }
        body.push_str(&format!("state {:016x}\n", self.fingerprint()));
        let check = checksum(body.as_bytes());
        body.push_str(&format!("checksum {check:016x}\n"));
        if body.len() > MAX_SAVE_BYTES {
            return Err(SaveError::TooLarge);
        }
        Ok(body)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, SaveError> {
        if bytes.len() > MAX_SAVE_BYTES {
            return Err(SaveError::TooLarge);
        }
        let s = std::str::from_utf8(bytes).map_err(|_| SaveError::Format("invalid UTF-8"))?;
        // Exact LF wire format; ignore no trailing garbage and do not accept alternate schemas.
        if !s.ends_with('\n') || s.contains('\r') {
            return Err(SaveError::Format("line endings"));
        }
        let (body, last) = s
            .strip_suffix('\n')
            .unwrap()
            .rsplit_once('\n')
            .ok_or(SaveError::Format("checksum line"))?;
        let checksum_text = field(last, "checksum")?;
        let expected = parse_hex(checksum_text)?;
        let body = &s[..body.len() + 1];
        if checksum(body.as_bytes()) != expected {
            return Err(SaveError::ChecksumMismatch);
        }
        let mut lines = body.lines();
        let header = lines.next().ok_or(SaveError::Format("header"))?;
        let legacy = header == "INCURSION-SAVE 1 5";
        let v6 = header == "INCURSION-SAVE 1 6";
        let profile = match header {
            "INCURSION-SAVE 1 5" | "INCURSION-SAVE 1 6" | "INCURSION-SAVE 1 7" => {
                BalanceProfile::Classic
            }
            "INCURSION-SAVE 1 8" => BalanceProfile::Alpha,
            "INCURSION-SAVE 1 9" => BalanceProfile::Chronicles,
            "INCURSION-SAVE 1 10" => BalanceProfile::Infrastructure,
            "INCURSION-SAVE 1 11" => BalanceProfile::Exploration,
            _ => return Err(SaveError::UnsupportedVersion),
        };
        let seed = parse_num(field(next(&mut lines)?, "seed")?)?;
        let count: usize = parse_num(field(next(&mut lines)?, "count")?)?;
        if !(2..=MAX_UNIVERSES).contains(&count) {
            return Err(SaveError::Format("universe count"));
        }
        let difficulty = field(next(&mut lines)?, "difficulty")?
            .parse::<Difficulty>()
            .map_err(|_| SaveError::Format("difficulty"))?;
        let warfare = if legacy {
            false
        } else {
            match field(next(&mut lines)?, "warfare")? {
                "on" => true,
                "off" => false,
                _ => return Err(SaveError::Format("warfare mode")),
            }
        };
        let scenario = if legacy || v6 {
            Scenario::Sandbox
        } else {
            field(next(&mut lines)?, "scenario")?
                .parse::<Scenario>()
                .map_err(|_| SaveError::Format("scenario"))?
        };
        let end: u64 = parse_num(field(next(&mut lines)?, "tick")?)?;
        if end > difficulty.rules().ticks {
            return Err(SaveError::TickOutOfRange);
        }
        let count_decisions: usize = parse_num(field(next(&mut lines)?, "decisions")?)?;
        if count_decisions > MAX_DECISIONS {
            return Err(SaveError::JournalFull);
        }
        let mut decisions = Vec::with_capacity(count_decisions);
        for _ in 0..count_decisions {
            let line = next(&mut lines)?;
            let (tick, action) = line
                .split_once(' ')
                .ok_or(SaveError::Format("decision line"))?;
            decisions.push(Decision {
                tick: parse_num(tick)?,
                action: decode_action(action)?,
            });
        }
        let expected_state = parse_hex(field(next(&mut lines)?, "state")?)?;
        if lines.next().is_some() {
            return Err(SaveError::Format("extra lines"));
        }
        let sim = Self::reconstruct(
            seed, count, difficulty, warfare, scenario, profile, end, &decisions,
        )?;
        let actual = if legacy || v6 {
            let debug = classic_debug(&sim);
            let prefix = debug
                .strip_suffix(", story: None }")
                .ok_or(SaveError::StateMismatch)?;
            let prefix = if legacy {
                prefix
                    .strip_suffix(", warfare: None")
                    .ok_or(SaveError::StateMismatch)?
            } else {
                prefix
            };
            checksum(format!("{prefix} }}").as_bytes())
        } else {
            fingerprint(&sim)
        };
        if actual != expected_state {
            return Err(SaveError::StateMismatch);
        }
        Ok(Self {
            seed,
            count,
            difficulty,
            warfare,
            scenario,
            sim,
            decisions,
        })
    }
    /// Serialize, fsync a sibling temporary file and atomically replace the destination.
    /// Existing destination is untouched on encode/write/rename error.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), SaveError> {
        let data = self.encode()?;
        atomic_write(path.as_ref(), data.as_bytes())
    }
    pub fn load(path: impl AsRef<Path>) -> Result<Self, SaveError> {
        let f = File::open(path)?;
        let mut bytes = Vec::new();
        f.take(MAX_SAVE_BYTES as u64 + 1).read_to_end(&mut bytes)?;
        Self::decode(&bytes)
    }
}
fn next<'a>(lines: &mut impl Iterator<Item = &'a str>) -> Result<&'a str, SaveError> {
    lines.next().ok_or(SaveError::Format("truncated"))
}
fn field<'a>(line: &'a str, key: &str) -> Result<&'a str, SaveError> {
    let (name, value) = line
        .split_once(' ')
        .ok_or(SaveError::Format("missing field"))?;
    if name != key || value.is_empty() {
        return Err(SaveError::Format("unexpected field"));
    }
    Ok(value)
}
fn parse_num<T: std::str::FromStr>(s: &str) -> Result<T, SaveError> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(SaveError::Format("integer"));
    }
    s.parse().map_err(|_| SaveError::Format("integer overflow"))
}
fn parse_hex(s: &str) -> Result<u64, SaveError> {
    if s.len() != 16 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(SaveError::Format("hex checksum"));
    }
    u64::from_str_radix(s, 16).map_err(|_| SaveError::Format("hex checksum"))
}
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}
/// Full authoritative state (including ledgers, event ring, private research
/// progress and mission rolls). Debug representation is version-scoped, not
/// an interchange protocol; bump RULESET_VERSION on any change to it.
fn classic_debug(sim: &Simulation) -> String {
    let debug = format!("{sim:?}");
    let prefix = debug
        .strip_suffix(
            ", balance: Classic, chronicle: None, infrastructure: None, exploration: None }",
        )
        .expect("classic profile encoding");
    format!("{prefix} }}")
}
fn fingerprint(sim: &Simulation) -> u64 {
    if sim.balance_profile() == BalanceProfile::Classic {
        checksum(classic_debug(sim).as_bytes())
    } else if sim.balance_profile() == BalanceProfile::Alpha {
        let debug = format!("{sim:?}");
        let prefix = debug
            .strip_suffix(", chronicle: None, infrastructure: None, exploration: None }")
            .expect("alpha profile encoding");
        checksum(format!("{prefix} }}").as_bytes())
    } else if sim.balance_profile() == BalanceProfile::Chronicles {
        let debug = format!("{sim:?}");
        let prefix = debug
            .strip_suffix(", infrastructure: None, exploration: None }")
            .expect("chronicles projection");
        checksum(format!("{prefix} }}").as_bytes())
    } else if sim.balance_profile() == BalanceProfile::Infrastructure {
        let debug = format!("{sim:?}");
        let prefix = debug
            .strip_suffix(", exploration: None }")
            .expect("infrastructure projection");
        checksum(format!("{prefix} }}").as_bytes())
    } else {
        checksum(format!("{sim:?}").as_bytes())
    }
}
fn tech_code(t: Technology) -> usize {
    Technology::ALL
        .iter()
        .position(|&x| x == t)
        .expect("technology enum")
}
fn encode_action(action: &Intervention) -> String {
    match *action {
        Intervention::Explore(id, signal, mission) => format!(
            "{} {id} {signal}",
            match mission {
                crate::ExplorationMission::Scout => "scout",
                crate::ExplorationMission::Colonise => "colonise",
                crate::ExplorationMission::Excavate => "excavate",
            }
        ),
        Intervention::Stabilise(id) => format!("stabilise {id}"),
        Intervention::Separate(i) => format!("separate {i}"),
        Intervention::Aid(id) => format!("aid {id}"),
        Intervention::Mediate(i) => format!("mediate {i}"),
        Intervention::DirectResearch(id, t) => format!("direct {id} {}", tech_code(t)),
        Intervention::AutoResearch(id) => format!("auto {id}"),
        Intervention::FundResearch(id) => format!("fund {id}"),
        Intervention::LaunchExpedition(id, i) => format!("survey {id} {i}"),
        Intervention::Branch(id) => format!("branch {id}"),
        Intervention::Merge(id, i) => format!("merge {id} {i}"),
        Intervention::PurgeEntropy(id) => format!("purge {id}"),
        Intervention::Recruit(id) => format!("recruit {id}"),
        Intervention::Deploy(id, link, units) => format!("deploy {id} {link} {units}"),
        Intervention::Diplomacy(f, stance) => format!("diplomacy {f} {}", stance.name()),
        Intervention::ResolveCrisis(id, choice) => format!("crisis {id} {}", choice.name()),
        Intervention::ResolveIncident(id, choice) => format!("incident {id} {}", choice.name()),
        Intervention::Build(id, k) => format!("build {id} {}", k.name()),
        Intervention::Upgrade(id, k) => format!("upgrade {id} {}", k.name()),
        Intervention::RepairInstallation(id, k) => format!("repair-installation {id} {}", k.name()),
        Intervention::CancelConstruction(id, k) => format!("cancel-construction {id} {}", k.name()),
    }
}
fn decode_action(s: &str) -> Result<Intervention, SaveError> {
    let mut tokens = s.split(' ');
    let op = next(&mut tokens)?;
    let first: usize = parse_num(next(&mut tokens)?)?;
    let a = match op {
        "scout" | "colonise" | "excavate" => Intervention::Explore(
            first,
            parse_num(next(&mut tokens)?)?,
            match op {
                "scout" => crate::ExplorationMission::Scout,
                "colonise" => crate::ExplorationMission::Colonise,
                _ => crate::ExplorationMission::Excavate,
            },
        ),
        "stabilise" => Intervention::Stabilise(first),
        "separate" => Intervention::Separate(first),
        "aid" => Intervention::Aid(first),
        "mediate" => Intervention::Mediate(first),
        "direct" => {
            let i: usize = parse_num(next(&mut tokens)?)?;
            Intervention::DirectResearch(
                first,
                *Technology::ALL
                    .get(i)
                    .ok_or(SaveError::Format("technology code"))?,
            )
        }
        "auto" => Intervention::AutoResearch(first),
        "fund" => Intervention::FundResearch(first),
        "survey" => Intervention::LaunchExpedition(first, parse_num(next(&mut tokens)?)?),
        "branch" => Intervention::Branch(first),
        "merge" => Intervention::Merge(first, parse_num(next(&mut tokens)?)?),
        "purge" => Intervention::PurgeEntropy(first),
        "recruit" => Intervention::Recruit(first),
        "deploy" => Intervention::Deploy(
            first,
            parse_num(next(&mut tokens)?)?,
            parse_num(next(&mut tokens)?)?,
        ),
        "build" | "upgrade" | "repair-installation" | "cancel-construction" => {
            let k = next(&mut tokens)?
                .parse::<crate::InstallationKind>()
                .map_err(|_| SaveError::Format("installation kind"))?;
            match op {
                "build" => Intervention::Build(first, k),
                "upgrade" => Intervention::Upgrade(first, k),
                "repair-installation" => Intervention::RepairInstallation(first, k),
                _ => Intervention::CancelConstruction(first, k),
            }
        }
        "incident" => Intervention::ResolveIncident(
            first,
            next(&mut tokens)?
                .parse::<CrisisChoice>()
                .map_err(|_| SaveError::Format("choice"))?,
        ),
        "crisis" => Intervention::ResolveCrisis(
            first,
            next(&mut tokens)?
                .parse::<CrisisChoice>()
                .map_err(|_| SaveError::Format("choice"))?,
        ),
        "diplomacy" => Intervention::Diplomacy(
            first,
            next(&mut tokens)?
                .parse::<Stance>()
                .map_err(|_| SaveError::Format("stance"))?,
        ),
        _ => return Err(SaveError::Format("unknown command")),
    };
    if tokens.next().is_some() {
        return Err(SaveError::Format("extra command arguments"));
    }
    Ok(a)
}
fn atomic_write(path: &Path, data: &[u8]) -> Result<(), SaveError> {
    let name = path
        .file_name()
        .ok_or(SaveError::Format("missing filename"))?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temp: Option<(PathBuf, File)> = None;
    for _ in 0..32 {
        let nonce = TEMP_NONCE.fetch_add(1, Ordering::Relaxed);
        let mut suffix = name.to_os_string();
        suffix.push(format!(".tmp.{}.{nonce}", std::process::id()));
        let candidate = parent.join(suffix);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                temp = Some((candidate, file));
                break;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    let (tmp, mut file) = temp
        .ok_or_else(|| io::Error::new(io::ErrorKind::AlreadyExists, "temporary save collision"))?;
    let result = (|| -> io::Result<()> {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result.map_err(SaveError::Io)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn resign(s: &str) -> String {
        let (body, _) = s.rsplit_once("checksum ").unwrap();
        format!("{body}checksum {:016x}\n", checksum(body.as_bytes()))
    }
    #[test]
    fn all_commands_round_trip() {
        let mut actions = vec![
            Intervention::Stabilise(4),
            Intervention::Separate(3),
            Intervention::Aid(2),
            Intervention::Mediate(1),
            Intervention::AutoResearch(6),
            Intervention::FundResearch(7),
            Intervention::LaunchExpedition(8, 9),
            Intervention::Branch(10),
            Intervention::Merge(11, 12),
            Intervention::PurgeEntropy(13),
            Intervention::Recruit(1),
            Intervention::Deploy(1, 2, 30),
            Intervention::Diplomacy(1, Stance::War),
            Intervention::Diplomacy(2, Stance::Alliance),
            Intervention::Diplomacy(2, Stance::Peace),
            Intervention::ResolveCrisis(1, CrisisChoice::Protect),
            Intervention::ResolveCrisis(2, CrisisChoice::Exploit),
            Intervention::ResolveIncident(3, CrisisChoice::Protect),
            Intervention::ResolveIncident(4, CrisisChoice::Exploit),
            Intervention::Build(1, crate::InstallationKind::Anchor),
            Intervention::Upgrade(2, crate::InstallationKind::Bastion),
            Intervention::RepairInstallation(3, crate::InstallationKind::Laboratory),
            Intervention::CancelConstruction(4, crate::InstallationKind::Relay),
        ];
        actions.extend(Technology::ALL.map(|t| Intervention::DirectResearch(14, t)));
        for a in actions {
            assert_eq!(decode_action(&encode_action(&a)).unwrap(), a);
        }
        for invalid in [
            "",
            "unknown 1",
            "branch -1",
            "branch 1 2",
            "direct 1 9999",
            "survey 0",
            "merge 1  2",
            "deploy 1 2 4294967296",
            "diplomacy 1 neutral",
            "crisis 1 ignore",
            "crisis 1 protect 2",
            "incident 1 ignore",
            "incident 1 protect 2",
            "build 1 unknown",
            "upgrade 1 relay 2",
        ] {
            assert!(decode_action(invalid).is_err());
        }
    }
    #[test]
    fn corruption_and_valid_checksum_tampering_are_rejected() {
        let mut c = Campaign::new(42, 16, Difficulty::Standard).unwrap();
        let id = c
            .simulation()
            .graph()
            .universes()
            .iter()
            .find(|u| u.stability >= 700)
            .unwrap()
            .id;
        c.intervene(Intervention::Branch(id)).unwrap();
        c.step();
        let good = c.encode().unwrap();
        assert!(matches!(
            Campaign::decode(good.replace("seed 42", "seed 43").as_bytes()),
            Err(SaveError::ChecksumMismatch)
        ));
        assert!(matches!(
            Campaign::decode(resign(&good.replace("seed 42", "seed 43")).as_bytes()),
            Err(SaveError::StateMismatch) | Err(SaveError::ReplayRejected { .. })
        ));
        assert!(matches!(
            Campaign::decode(resign(&good.replace("SAVE 1 7", "SAVE 1 99")).as_bytes()),
            Err(SaveError::UnsupportedVersion)
        ));
        assert!(matches!(
            Campaign::decode(
                resign(&good.replace(&format!("branch {id}"), "branch 999")).as_bytes()
            ),
            Err(SaveError::ReplayRejected { .. })
        ));
        assert!(matches!(
            Campaign::decode(resign(&good.replace("0 branch", "2 branch")).as_bytes()),
            Err(SaveError::Format(_))
        ));
        assert!(matches!(
            Campaign::decode(&vec![b'x'; MAX_SAVE_BYTES + 1]),
            Err(SaveError::TooLarge)
        ));
        assert!(Campaign::decode(&good.as_bytes()[..good.len() - 1]).is_err());
    }
}
