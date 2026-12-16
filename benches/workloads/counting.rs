use std::collections::HashMap;

fn main() {
    let mut counts: HashMap<i64, i64> = HashMap::new();
    let mut seed = 1_i64;
    for _ in 0..1_000_000 {
        seed = seed * 48_271 % 2_147_483_647;
        *counts.entry(seed % 1000).or_insert(0) += 1;
    }
    for key in [0, 500, 999] {
        println!("{}", counts.get(&key).copied().unwrap_or(0));
    }
}
