use std::fmt;

pub type UniverseId = usize;
pub const MAX_STABILITY: u16 = 1000;
pub const MAX_PRESSURE: u16 = 1000;
pub const INCURSION_THRESHOLD: u16 = 300;
pub const MAX_UNIVERSES: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Universe {
    pub id: UniverseId,
    pub name: String,
    pub position: [i32; 2],
    pub phase: i32,
    pub drift: i32,
    pub stability: u16,
    pub population_millions: u32,
    pub collapsed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Quiet,
    Anomaly,
    Contact,
    Convergence,
    Critical,
}

impl Stage {
    pub fn from_pressure(pressure: u16) -> Self {
        match pressure {
            0..=299 => Self::Quiet,
            300..=499 => Self::Anomaly,
            500..=699 => Self::Contact,
            700..=899 => Self::Convergence,
            _ => Self::Critical,
        }
    }

    pub fn damage(self) -> u16 {
        match self {
            Self::Quiet => 0,
            Self::Anomaly => 2,
            Self::Contact => 6,
            Self::Convergence => 14,
            Self::Critical => 35,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub a: UniverseId,
    pub b: UniverseId,
    /// Coupling strength in thousandths, 1..=1000.
    pub weight: u16,
    pub pressure: u16,
    pub separated: bool,
}

impl Link {
    pub fn stage(&self) -> Stage {
        Stage::from_pressure(self.pressure)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Graph {
    pub(crate) universes: Vec<Universe>,
    pub(crate) links: Vec<Link>,
    pub(crate) adjacent: Vec<Vec<usize>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphError {
    Size,
    InvalidUniverse,
    InvalidLink,
    DuplicateLink,
    Disconnected,
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid universe graph: {self:?}")
    }
}
impl std::error::Error for GraphError {}

impl Graph {
    pub fn new(universes: Vec<Universe>, mut links: Vec<Link>) -> Result<Self, GraphError> {
        let n = universes.len();
        if !(2..=MAX_UNIVERSES).contains(&n) {
            return Err(GraphError::Size);
        }
        for (i, u) in universes.iter().enumerate() {
            if u.id != i
                || u.stability > MAX_STABILITY
                || u.collapsed != (u.stability == 0)
                || !(0..1000).contains(&u.phase)
                || !(-20..=20).contains(&u.drift)
                || u.position.iter().any(|&p| !(-1000..=1000).contains(&p))
                || u.population_millions == 0
            {
                return Err(GraphError::InvalidUniverse);
            }
        }
        for l in &mut links {
            if l.a >= n
                || l.b >= n
                || l.a == l.b
                || l.weight == 0
                || l.weight > 1000
                || l.pressure > MAX_PRESSURE
                || (l.separated && l.pressure != 0)
                || ((universes[l.a].collapsed || universes[l.b].collapsed) && l.pressure != 0)
            {
                return Err(GraphError::InvalidLink);
            }
            if l.a > l.b {
                std::mem::swap(&mut l.a, &mut l.b);
            }
        }
        links.sort_by_key(|l| (l.a, l.b));
        let mut adjacent = vec![Vec::new(); n];
        let mut previous = None;
        for (index, l) in links.iter().enumerate() {
            if previous == Some((l.a, l.b)) {
                return Err(GraphError::DuplicateLink);
            }
            previous = Some((l.a, l.b));
            adjacent[l.a].push(index);
            adjacent[l.b].push(index);
        }
        let mut seen = vec![false; n];
        let mut queue = std::collections::VecDeque::from([0]);
        seen[0] = true;
        while let Some(id) = queue.pop_front() {
            for &idx in &adjacent[id] {
                let l = &links[idx];
                let other = if l.a == id { l.b } else { l.a };
                if !seen[other] {
                    seen[other] = true;
                    queue.push_back(other);
                }
            }
        }
        if seen.contains(&false) {
            return Err(GraphError::Disconnected);
        }
        Ok(Self {
            universes,
            links,
            adjacent,
        })
    }

    // Only the timeline engine may mutate topology; prior IDs and link indices are never reordered.
    pub(crate) fn append_universe(&mut self, u: Universe) {
        assert_eq!(u.id, self.universes.len());
        assert!(self.universes.len() < MAX_UNIVERSES);
        self.universes.push(u);
        self.adjacent.push(Vec::new());
    }
    pub(crate) fn append_link(&mut self, mut l: Link) {
        if l.a > l.b {
            std::mem::swap(&mut l.a, &mut l.b);
        }
        assert!(l.a < l.b && l.b < self.universes.len());
        debug_assert!(!self.adjacent[l.a]
            .iter()
            .any(|&i| self.links[i].a == l.a && self.links[i].b == l.b));
        let idx = self.links.len();
        self.adjacent[l.a].push(idx);
        self.adjacent[l.b].push(idx);
        self.links.push(l);
    }
    pub fn universes(&self) -> &[Universe] {
        &self.universes
    }
    pub fn links(&self) -> &[Link] {
        &self.links
    }
    pub fn incident_links(&self, id: UniverseId) -> Option<&[usize]> {
        self.adjacent.get(id).map(Vec::as_slice)
    }
}
