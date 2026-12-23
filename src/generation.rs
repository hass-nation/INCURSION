use crate::{Graph, GraphError, Link, Universe, MAX_UNIVERSES};

/// SplitMix64: explicit wrapping arithmetic makes each seed reproducible.
struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn distance(a: &Universe, b: &Universe) -> i64 {
    let dx = i64::from(a.position[0] - b.position[0]);
    let dy = i64::from(a.position[1] - b.position[1]);
    dx * dx + dy * dy
}

/// Seeded positions and characteristics; nearest-prior spanning backbone plus local chords.
pub fn generate(seed: u64, count: usize) -> Result<Graph, GraphError> {
    if !(2..=MAX_UNIVERSES).contains(&count) {
        return Err(GraphError::Size);
    }
    let mut rng = Random(seed);
    let prefixes = [
        "Aster", "Vesper", "Cinder", "Halcyon", "Ilex", "Orison", "Sable", "Tern",
    ];
    let mut universes = Vec::with_capacity(count);
    for id in 0..count {
        universes.push(Universe {
            id,
            name: format!(
                "{}-{:03}",
                prefixes[rng.below(prefixes.len() as u64) as usize],
                id
            ),
            position: [rng.below(1801) as i32 - 900, rng.below(1801) as i32 - 900],
            phase: rng.below(1000) as i32,
            drift: rng.below(25) as i32 - 12,
            stability: 650 + rng.below(351) as u16,
            population_millions: 500 + rng.below(12000) as u32,
            collapsed: false,
        });
    }
    let mut pairs = std::collections::BTreeSet::new();
    for i in 1..count {
        let j = (0..i)
            .min_by_key(|&j| (distance(&universes[i], &universes[j]), j))
            .unwrap();
        pairs.insert((j, i));
    }
    for i in 0..count {
        let mut nearest: Vec<_> = (0..count).filter(|&j| i != j).collect();
        nearest.sort_by_key(|&j| (distance(&universes[i], &universes[j]), j));
        for j in nearest.into_iter().take(2) {
            pairs.insert((i.min(j), i.max(j)));
        }
    }
    let mut links: Vec<_> = pairs
        .into_iter()
        .map(|(a, b)| {
            let d = distance(&universes[a], &universes[b]);
            Link {
                a,
                b,
                weight: (900 - d / 3500).clamp(180, 900) as u16,
                pressure: rng.below(240) as u16,
                separated: false,
            }
        })
        .collect();
    // Ensure each campaign opens with an actionable fault, not just idle simulation.
    let index = rng.below(links.len() as u64) as usize;
    links[index].pressure = 720;
    Graph::new(universes, links)
}
