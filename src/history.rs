// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional one-second samples from Resource Sidebar. Never wait for a producer.
use std::{
    io::Read,
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Debug, serde::Deserialize)]
pub struct Point {
    pub time: f64,
    pub cpu: Vec<Option<[f32; 2]>>,
    pub memory: [u64; 4],
    pub gpu: Option<f32>,
    pub name: String,
}
impl Point {
    pub fn cpu_for(&self, n: usize) -> Option<Vec<[f32; 2]>> {
        if n == 0 || self.cpu.len() != n + 1 {
            return None;
        }
        self.cpu
            .iter()
            .map(|pair| {
                pair.filter(|[busy, kernel]| {
                    (0.0..=100.0).contains(busy) && (0.0..=*busy).contains(kernel)
                })
            })
            .collect()
    }
}
fn parse(data: &[u8], now: f64) -> Option<Vec<Point>> {
    let points: Vec<Point> = serde_json::from_slice(data).ok()?;
    if points.len() > 60 || !(0.0..=3.).contains(&(now - points.last()?.time)) {
        return None;
    }
    if points
        .windows(2)
        .any(|p| !(0.5..=2.5).contains(&(p[1].time - p[0].time)))
    {
        return None;
    }
    Some(points)
}
pub fn read() -> Option<Vec<Point>> {
    let path = std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?)
        .join("randy-monitor-v1.json");
    if !path.is_absolute() || !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(512 * 1024)
        .read_to_end(&mut bytes)
        .ok()?;
    parse(
        &bytes,
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_secs_f64(),
    )
}
// Match the configured chart interval. Hold the most recent available sample.
pub fn slots(points: &[Point], interval: f64, capacity: usize) -> Vec<&Point> {
    let Some(last) = points.last() else {
        return Vec::new();
    };
    if interval <= 0. {
        return Vec::new();
    }
    (1..capacity.min(1201))
        .rev()
        .filter_map(|i| {
            let t = last.time - interval * i as f64;
            let n = points.partition_point(|p| p.time <= t + 0.01);
            points.get(n.checked_sub(1)?)
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    const EX:&[u8]=br#"[{"time":10,"cpu":[[40,10],[40,10]],"memory":[100,25,30,0],"gpu":null,"name":"GPU"},{"time":11,"cpu":[[50,10],[50,10]],"memory":[100,24,30,0],"gpu":null,"name":"GPU"}]"#;
    #[test]
    fn reject_stale_or_invalid() {
        assert!(parse(EX, 15.).is_none());
        assert!(parse(EX, 9.).is_none());
        assert!(parse(b"[]", 11.).is_none());
        assert!(parse(b"invalid", 11.).is_none());
    }
    #[test]
    fn chart_intervals() {
        let v = parse(EX, 11.5).unwrap();
        assert_eq!(slots(&v, 0.5, 60).len(), 2);
        assert_eq!(slots(&v, 1., 60).len(), 1);
        assert_eq!(slots(&v, 2., 60).len(), 0);
        assert!(v[0].cpu_for(8).is_none());
        assert_eq!(v[0].cpu_for(1).unwrap()[0], [40., 10.]);
    }
}
