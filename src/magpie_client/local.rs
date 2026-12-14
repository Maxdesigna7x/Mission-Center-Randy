// SPDX-License-Identifier: GPL-3.0-or-later
use super::Readings;
use std::{collections::HashMap, fs, process::Command, time::Instant};

#[derive(Default)]
pub struct Sample {
    previous: Option<(Instant, HashMap<(u32, u64), u64>)>,
}

fn sockets(text: &str) -> HashMap<(u32, u64), u64> {
    let mut result = HashMap::new();
    for line in text.lines() {
        let Some(pid) = line
            .split("pid=")
            .skip(1)
            .filter_map(|part| part.split(',').next()?.parse::<u32>().ok())
            .min()
        else {
            continue;
        };
        let field = |prefix: &str| {
            line.split_whitespace()
                .find_map(|v| v.strip_prefix(prefix)?.parse::<u64>().ok())
        };
        let Some(ino) = field("ino:") else { continue };
        let bytes = field("bytes_sent:").unwrap_or(0) + field("bytes_received:").unwrap_or(0);
        result.insert((pid, ino), bytes);
    }
    result
}

impl Sample {
    pub fn refresh(&mut self, r: &mut Readings) {
        for (&pid, p) in &mut r.running_processes {
            if let Ok(data) = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")) {
                if let Some(kb) = data.lines().find_map(|line| {
                    line.strip_prefix("Pss:")?
                        .split_whitespace()
                        .next()?
                        .parse::<u64>()
                        .ok()
                }) {
                    p.usage_stats.memory_usage = kb * 1024;
                }
            }
            p.usage_stats.network_usage = 0.;
        }
        let output = Command::new("/usr/bin/ss")
            .args(["-OtinpeH", "state", "established"])
            .env("LC_ALL", "C")
            .output();
        if let Some(out) = output.ok().filter(|o| o.status.success()) {
            let now = Instant::now();
            let current = sockets(&String::from_utf8_lossy(&out.stdout));
            if let Some((before, old)) = &self.previous {
                let elapsed = now.duration_since(*before).as_secs_f32().max(0.001);
                for (key, bytes) in &current {
                    if let Some(p) = r.running_processes.get_mut(&key.0) {
                        p.usage_stats.network_usage +=
                            bytes.saturating_sub(*old.get(key).unwrap_or(&0)) as f32 / elapsed;
                    }
                }
            }
            self.previous = Some((now, current));
            r.network_stats_error = None;
        } else {
            self.previous = None;
            r.network_stats_error =
                Some(super::NetworkStatsError::LibraryMissing(Default::default()));
        }
        // A launcher and an Electron browser may end up in different scopes.
        // Match the scope's launch PID only if its executable matches the desktop entry.
        for app in r.running_apps.values_mut() {
            let cmd = app
                .command
                .split_whitespace()
                .next()
                .unwrap_or("")
                .rsplit('/')
                .next()
                .unwrap_or("");
            let mut extra = Vec::new();
            for pid in &app.pids {
                let Ok(scope) = fs::read_to_string(format!("/proc/{pid}/cgroup")) else {
                    continue;
                };
                let Some(launch) = scope
                    .trim()
                    .strip_suffix(".scope")
                    .and_then(|s| s.rsplit('-').next())
                    .and_then(|s| s.parse::<u32>().ok())
                else {
                    continue;
                };
                if let Some(p) = r.running_processes.get(&launch) {
                    if !p.exe.is_empty()
                        && p.exe.rsplit('/').next().is_some_and(|n| {
                            n.eq_ignore_ascii_case(cmd) || n.eq_ignore_ascii_case(&app.name)
                        })
                    {
                        extra.push(launch);
                    }
                }
            }
            app.pids.extend(extra);
            app.pids.sort_unstable();
            app.pids.dedup();
            // A crash reporter alone says nothing about the browser tab's usage.
            if app.pids.iter().all(|pid| {
                r.running_processes.get(pid).is_some_and(|p| {
                    p.name.starts_with("browser_crash")
                        || p.exe.ends_with("/chrome_crashpad_handler")
                })
            }) {
                app.pids.clear();
            }
        }
    }
}

#[test]
fn shared_socket_counted_once() {
    let map = sockets("users:((a,pid=42,fd=1),(a,pid=40,fd=3)) ino:99 bytes_sent:123 bytes_received:456\nino:88 bytes_sent:5");
    assert_eq!(map, HashMap::from([((40, 99), 579)]));
}
