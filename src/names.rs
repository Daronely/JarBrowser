//! Random browser names: "Bolt9", "Ivory74", ... — adjective-ish short words,
//! always starting with a capital letter and safe as a Windows file name.

use rand::Rng;

const FIRST: [&str; 36] = [
    "Aero", "Alloy", "Amber", "Arrow", "Aurora", "Basalt", "Bloom", "Bolt", "Canyon", "Cedar",
    "Cinder", "Cobalt", "Comet", "Coral", "Crater", "Crystal", "Dune", "Eclipse", "Ember",
    "Falcon", "Flint", "Frost", "Garnet", "Glacier", "Granite", "Harbor", "Ion", "Ivory",
    "Jade", "Juniper", "Kestrel", "Lagoon", "Lunar", "Magma", "Maple", "Nova",
];
const SECOND: [&str; 30] = [
    "Nimbus", "Obsidian", "Onyx", "Orbit", "Osprey", "Peony", "Pilot", "Pixel", "Quartz",
    "Quasar", "Raven", "Ridge", "Sable", "Saffron", "Sequoia", "Shadow", "Solstice", "Summit",
    "Talon", "Teak", "Thistle", "Tidal", "Umber", "Vega", "Vertex", "Vesper", "Willow", "Wren",
    "Zenith", "Zephyr",
];

/// One random name (word + digits), max 3+5+2 = ~12 chars.
pub fn random_name(taken: &dyn Fn(&str) -> bool) -> String {
    let mut rng = rand::thread_rng();
    for _ in 0..80 {
        let a = FIRST[rng.gen_range(0..FIRST.len())];
        let b = SECOND[rng.gen_range(0..SECOND.len())];
        let n = rng.gen_range(2..99);
        let cand = format!("{}{}{}", a, b, n);
        if !taken(&cand) {
            return cand;
        }
    }
    // astronomically unlikely fallback
    format!("Jar{}", std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_and_unique() {
        let mut seen: Vec<String> = Vec::new();
        for _ in 0..50 {
            let n = random_name(&|c| seen.iter().any(|s| s == c));
            assert!(!n.is_empty());
            assert!(n.chars().next().unwrap().is_ascii_uppercase());
            assert!(n.chars().all(|c| c.is_ascii_alphanumeric()), "bad name {}", n);
            seen.push(n);
        }
        assert_eq!(seen.len(), 50);
    }
}
