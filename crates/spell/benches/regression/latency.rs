use spell::Engine;
use std::hint::black_box;
use std::time::{Duration, Instant};

pub struct Latency {
    pub median: Duration,
    pub p95: Duration,
}

impl Latency {
    pub fn measure(engine: &Engine, cases: &[(&str, &str)], passes: usize) -> Self {
        for &(input, _) in cases {
            black_box(engine.suggest(input, 5));
        }
        let mut samples = Vec::with_capacity(passes * cases.len());
        for pass in 0..passes {
            let (head, tail) = cases.split_at(pass * cases.len() / passes);
            for &(input, _) in tail.iter().chain(head) {
                let start = Instant::now();
                black_box(engine.suggest(input, 5));
                samples.push(start.elapsed());
            }
        }
        samples.sort_unstable();
        Self {
            median: samples[samples.len().div_ceil(2) - 1],
            p95: samples[(samples.len() * 95).div_ceil(100) - 1],
        }
    }
}
