// SPDX-License-Identifier: GPL-3.0-or-later
use crate::magpie_client::{App, Process};
use std::collections::{HashMap, HashSet, VecDeque};

pub fn split(
    apps: &mut HashMap<String, App>,
    processes: &mut HashMap<u32, Process>,
) -> HashSet<u32> {
    // Explicit app membership wins over ancestry. Resolve overlaps deterministically.
    let mut ids: Vec<_> = apps.keys().cloned().collect();
    ids.sort();
    let mut owners = HashMap::new();
    let mut queue = VecDeque::new();
    for id in &ids {
        for pid in std::mem::take(&mut apps.get_mut(id).unwrap().pids) {
            if processes.contains_key(&pid) && !owners.contains_key(&pid) {
                owners.insert(pid, id);
                queue.push_back(pid);
            }
        }
    }
    while let Some(pid) = queue.pop_front() {
        let owner = owners[&pid];
        for child in &processes[&pid].children {
            if processes.contains_key(child) && !owners.contains_key(child) {
                owners.insert(*child, owner);
                queue.push_back(*child);
            }
        }
    }
    let mut other = HashSet::new();
    for (&pid, p) in processes {
        if let Some(id) = owners.get(&pid) {
            p.children.retain(|child| owners.get(child) == Some(id));
            apps.get_mut(*id).unwrap().pids.push(pid);
        } else {
            p.children.clear();
            other.insert(pid);
        }
    }
    apps.retain(|_, a| !a.pids.is_empty());
    other
}

#[test]
fn nested_apps_and_disconnected_processes() {
    let mut apps = HashMap::from([
        (
            "a".into(),
            App {
                pids: vec![2, 2],
                ..Default::default()
            },
        ),
        (
            "b".into(),
            App {
                pids: vec![3],
                ..Default::default()
            },
        ),
    ]);
    let mut processes: HashMap<_, _> = [
        (1, vec![2]),
        (2, vec![3, 4]),
        (3, vec![]),
        (4, vec![]),
        (8, vec![]),
    ]
    .into_iter()
    .map(|(pid, children)| {
        (
            pid,
            Process {
                pid,
                children,
                ..Default::default()
            },
        )
    })
    .collect();
    assert_eq!(split(&mut apps, &mut processes), HashSet::from([1, 8]));
    assert_eq!(processes[&2].children, vec![4]);
    assert_eq!(apps["a"].pids.len(), 2);
    assert_eq!(apps["b"].pids, vec![3]);
}
