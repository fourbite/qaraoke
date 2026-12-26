//! What the examples share.

use std::time::{Duration, Instant};

/// Leaves out the first two seconds, while the window opens.
pub fn report_frames(frames: &[Instant]) {
    let steady = frames
        .iter()
        .skip_while(|at| **at < frames[0] + Duration::from_secs(2));
    let steady: Vec<_> = steady.collect();
    let mut gaps: Vec<_> = steady.windows(2).map(|pair| *pair[1] - *pair[0]).collect();
    gaps.sort();
    let part = |part: f64| gaps[((gaps.len() - 1) as f64 * part) as usize];
    let usual = part(0.5);
    let late = gaps.iter().filter(|gap| **gap > usual * 3 / 2).count();
    println!("frames: {}", gaps.len());
    println!(
        "median {usual:.2?}, 99% {:.2?}, longest {:.2?}",
        part(0.99),
        part(1.)
    );
    println!("later than one and a half frames: {late}");
}
