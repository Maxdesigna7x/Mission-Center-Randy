/* table_view/cached_icon.rs
 *
 * Copyright 2026 Mission Center Developers
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

use std::collections::HashMap;
use std::hash::Hash;

use adw::glib::Bytes;
use adw::{gdk, gio};
use gtk::gdk_pixbuf::Pixbuf;
use gtk::prelude::*;
use std::{cell::RefCell, rc::Rc};
use gtk::Image;

use magpie_types::apps::icon::Icon;

use crate::app;

#[derive(Default)]
pub struct ImageCache {
    decoded: HashMap<i32, Option<Pixbuf>>,
    pending: HashMap<i32, Vec<(gtk::glib::WeakRef<Image>, gio::ThemedIcon)>>,
}

#[derive(Default, Clone)]
pub enum CachedIcon {
    #[default]
    Empty,
    Id(String),
    CachedData((Bytes, Rc<RefCell<ImageCache>>)),
}

/// A light-weight version of CachedIcon that tells you where to find the real icon rather than
/// passing around a heavy raw img
#[derive(Clone, Default, Eq, PartialEq)]
pub enum LightCachedIcon {
    #[default]
    Empty,
    /// This contains the actual img, use `set_icon_from_stringlike`
    StringPayload(String),
    /// This value is the key in the apps_cache in the apps obj
    AppCachedKey(String, i32),
}

impl From<Icon> for CachedIcon {
    fn from(icon: Icon) -> Self {
        match icon {
            Icon::Empty(_) => Self::Empty,
            Icon::Id(id) => Self::Id(id),
            Icon::Data(v8) => Self::CachedData((Bytes::from(&v8), Default::default())),
        }
    }
}

impl From<Vec<u8>> for CachedIcon {
    fn from(icon: Vec<u8>) -> Self {
        CachedIcon::CachedData((Bytes::from(&icon), Default::default()))
    }
}

impl CachedIcon {
    #[inline]
    pub fn apply_blank(image: &Image) -> bool {
        image.set_icon_name(Some("application-x-executable"));

        false
    }

    pub fn set_icon_from_stringlike(image: &Image, icon_name: &str) -> bool {
        let display = gdk::Display::default().unwrap();
        let icon_theme = gtk::IconTheme::for_display(&display);

        if icon_theme.has_icon(icon_name) {
            image.set_icon_name(Some(icon_name));

            true
        } else {
            Self::apply_blank(image);

            false
        }
    }

    pub fn apply_to_image(&mut self, image: &Image, width: i32) -> bool {
        #[allow(deprecated)]
        fn apply_buf(image: &Image, buf: Option<&Pixbuf>) -> bool {
            image.set_from_pixbuf(buf);

            true
        }

        match self {
            Self::Empty => Self::apply_blank(image),
            Self::Id(id) => Self::set_icon_from_stringlike(image, &id),
            Self::CachedData((img, caches)) => {
                let width = width * image.scale_factor().max(1);
                if let Some(buf) = caches.borrow().decoded.get(&width).cloned() {
                    return match buf {
                        Some(buf) => apply_buf(image, Some(&buf)),
                        None => Self::apply_blank(image),
                    };
                }

                // A row may have been recycled before its icon finishes decoding.
                // Compare GObject identity with this request's placeholder.
                let placeholder = gio::ThemedIcon::new("application-x-executable");
                image.set_from_gicon(&placeholder);
                let cache = caches.clone();
                {
                    let mut state = cache.borrow_mut();
                    let pending = state.pending.entry(width).or_default();
                    pending.push((image.downgrade(), placeholder));
                    if pending.len() > 1 { return true; }
                }
                let stream = gio::MemoryInputStream::from_bytes(img);
                Pixbuf::from_stream_at_scale_async(&stream, width, -1, true,
                    None::<&gio::Cancellable>, move |result| {
                        let buf = result.ok();
                        let pending = {
                            let mut state = cache.borrow_mut();
                            state.decoded.insert(width, buf.clone());
                            state.pending.remove(&width).unwrap_or_default()
                        };
                        for (weak, token) in pending {
                            if let Some(image) = weak.upgrade() {
                                if image.gicon().as_ref() == Some(token.upcast_ref()) {
                                    if let Some(buf) = buf.as_ref() { apply_buf(&image, Some(buf)); }
                                }
                            }
                        }
                    });
                true
            }
        }
    }

    pub fn convert_hash_map<K>(mut map: HashMap<K, Icon>) -> HashMap<K, CachedIcon>
    where
        K: Hash + Eq + Clone,
    {
        map.drain().map(|(k, v)| (k, CachedIcon::from(v))).collect()
    }

    pub fn get_light_icon(&self, payload: Option<(String, i32)>) -> LightCachedIcon {
        match self {
            CachedIcon::Empty => LightCachedIcon::Empty,
            CachedIcon::Id(s) => LightCachedIcon::StringPayload(s.clone()),
            // todo warn?
            CachedIcon::CachedData(_) => payload
                .map(|(key, size)| LightCachedIcon::AppCachedKey(key, size))
                .unwrap_or_default(),
        }
    }
}

impl LightCachedIcon {
    pub fn apply_to_image(&self, image: &Image) -> bool {
        match self {
            LightCachedIcon::Empty => CachedIcon::apply_blank(image),
            LightCachedIcon::StringPayload(p) => CachedIcon::set_icon_from_stringlike(image, p),
            LightCachedIcon::AppCachedKey(k, v) => {
                app!().apply_app_icon(image, k.clone(), v.clone())
            }
        }
    }

    pub fn apply_to_image_custom_size(&self, image: &Image, w: i32) -> bool {
        match self {
            LightCachedIcon::Empty => CachedIcon::apply_blank(image),
            LightCachedIcon::StringPayload(p) => CachedIcon::set_icon_from_stringlike(image, p),
            LightCachedIcon::AppCachedKey(k, _) => app!().apply_app_icon(image, k.clone(), w),
        }
    }
}
