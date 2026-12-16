pub mod registry;
pub mod session;

pub fn score(points: u32, elapsed_ms: u64, limit_ms: u64) -> u32 {
    let remaining = limit_ms.saturating_sub(elapsed_ms) as f64 / limit_ms as f64;
    (points as f64 * (0.5 + 0.5 * remaining)).round() as u32
}
