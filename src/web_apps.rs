// SPDX-License-Identifier: GPL-3.0-or-later
use crate::magpie_client::{App, Readings};
use gtk::glib;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

pub fn shared(id: &str) -> bool {
    id.starts_with("web:chrome-")
}
fn valid(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| (b'a'..=b'p').contains(&b))
}
fn desktop_id(id: &str) -> bool {
    id.strip_prefix("chrome-")
        .and_then(|s| s.split_once('-'))
        .is_some_and(|(key, _)| valid(key))
}

// Chromium SNSS v3. Only read window app IDs and close events.
// Seek past navigation records without loading their contents.
fn windows(mut file: impl Read + Seek) -> std::io::Result<HashSet<String>> {
    let mut header = [0; 8];
    file.read_exact(&mut header)?;
    let mut open = HashMap::new();
    if &header != b"SNSS\x03\0\0\0" {
        return Ok(HashSet::new());
    }
    let mut record = [0; 3];
    while file.read_exact(&mut record).is_ok() {
        let size = u16::from_le_bytes([record[0], record[1]]) as usize;
        if size == 0 {
            break;
        }
        let mut skip = size - 1;
        match record[2] {
            15 if size == 53 => {
                let mut data = [0; 52];
                file.read_exact(&mut data)?;
                skip = 0;
                if &data[12..17] == b"_crx_" {
                    if let Ok(id) = std::str::from_utf8(&data[17..49]) {
                        if valid(id) {
                            open.insert(data[4..8].to_vec(), id.to_string());
                        }
                    }
                }
            }
            17 if size >= 5 => {
                let mut key = [0; 4];
                file.read_exact(&mut key)?;
                skip -= 4;
                open.remove(&key[..]);
            }
            _ => {}
        }
        if skip > 0 {
            file.seek(SeekFrom::Current(skip as i64))?;
        }
    }
    Ok(open.into_values().collect())
}

pub fn desktop(id: &str) -> Option<glib::KeyFile> {
    if id.contains('/') || id.is_empty() {
        return None;
    }
    let file = glib::KeyFile::new();
    file.load_from_file(
        glib::user_data_dir()
            .join("applications")
            .join(format!("{id}.desktop")),
        glib::KeyFileFlags::NONE,
    )
    .ok()?;
    Some(file)
}

pub fn refresh(r: &mut Readings) {
    // An app launcher may have started the entire browser. Never give a
    // web window ownership of the browser or its crash handlers.
    let mut browser_pids = Vec::new();
    r.running_apps.retain(|id, a| {
        if desktop_id(id) {
            browser_pids.append(&mut a.pids);
            false
        } else {
            true
        }
    });
    if let Some(browser) = r.running_apps.get_mut("google-chrome") {
        browser.pids.extend(browser_pids);
    }
    for p in r.running_processes.values() {
        if p.exe != "/opt/google/chrome/chrome"
            || p.cmd
                .iter()
                .flat_map(|s| s.split_ascii_whitespace())
                .any(|a| a.starts_with("--type="))
        {
            continue;
        }
        // Only use the live browser's open Apps_ file, never a previous session.
        let Ok(fds) = fs::read_dir(format!("/proc/{}/fd", p.pid)) else {
            continue;
        };
        for fd in fds.flatten() {
            let Ok(path) = fs::read_link(fd.path()) else {
                continue;
            };
            let Some(profile) = profile_for(&path) else {
                continue;
            };
            let Ok(file) = fs::File::open(&path) else {
                continue;
            };
            if !file
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= 32 * 1024 * 1024)
            {
                continue;
            }
            let Ok(ids) = windows(file) else { continue };
            for key in ids {
                let desktop_id = format!("chrome-{key}-{profile}");
                let Some(info) = desktop(&desktop_id) else {
                    continue;
                };
                let Ok(name) = info.string("Desktop Entry", "Name") else {
                    continue;
                };
                let id = format!("web:{desktop_id}");
                r.running_apps.insert(
                    id.clone(),
                    App {
                        id,
                        name: name.to_string(),
                        command: String::new(),
                        pids: vec![],
                    },
                );
            }
        }
    }
}
fn profile_for(path: &Path) -> Option<&str> {
    let stamp = path.file_name()?.to_str()?.strip_prefix("Apps_")?;
    if stamp.is_empty() || !stamp.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let dir = path.parent()?;
    if dir.file_name()? != "Sessions" {
        return None;
    }
    dir.parent()?.file_name()?.to_str()
}
#[test]
fn live_windows_only() {
    let mut data = b"SNSS\x03\0\0\0".to_vec();
    let id = "abcdefghijklmnopabcdefghijklmnop";
    for key in [1, 2] {
        data.extend([53, 0, 15, 48, 0, 0, 0, key, 0, 0, 0, 37, 0, 0, 0]);
        data.extend(format!("_crx_{id}").bytes());
        data.extend([0; 3]);
    }
    data.extend([5, 0, 17, 1, 0, 0, 0]);
    assert_eq!(
        windows(std::io::Cursor::new(&data)).unwrap(),
        HashSet::from([id.to_string()])
    );
    data.extend([5, 0, 17, 2, 0, 0, 0]);
    assert!(windows(std::io::Cursor::new(data)).unwrap().is_empty());
}
