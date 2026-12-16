fn chain_length(seed: i64) -> i64 {
    let mut current = seed;
    let mut steps = 1;
    while current != 1 {
        if current % 2 == 0 {
            current /= 2;
        } else {
            current = 3 * current + 1;
        }
        steps += 1;
    }
    steps
}

fn main() {
    let mut longest = 0;
    let mut longest_seed = 0;
    for seed in 1..=1_000_000 {
        let steps = chain_length(seed);
        if longest < steps {
            longest = steps;
            longest_seed = seed;
        }
    }
    println!("{longest_seed}");
    println!("{longest}");
}
