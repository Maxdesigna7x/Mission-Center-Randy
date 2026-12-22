/* table_view/columns/label_cell.rs
 *
 * Copyright 2025 Mission Center Developers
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

use std::cell::Cell;

use adw::subclass::prelude::*;
use gtk::{glib, prelude::*};

use crate::table_view::row_model::{ContentType, RowModel};

fn heat_class(process: bool, property: &str, value: f64) -> Option<&'static str> {
    const MIB: f64 = 1048576.;
    let threshold = match property {
        "cpu-usage" | "gpu-usage" => 10.,
        "memory-usage" => 1024. * MIB,
        "gpu-memory-usage" | "swap-usage" => 256. * MIB,
        "disk-usage" => 10. * MIB,
        "network-usage" => MIB,
        _ => return None,
    };
    // An application can include dozens of processes. Keep the same
    // three intensities but use smaller cutoffs for individual PIDs.
    let threshold = if process {
        match property {
            "memory-usage" => threshold / 4.,
            _ => threshold / 2.,
        }
    } else {
        threshold
    };
    if !value.is_finite() || value < threshold {
        None
    } else if value >= 4. * threshold {
        Some("heat-high")
    } else if value >= 2. * threshold {
        Some("heat-mid")
    } else {
        Some("heat-low")
    }
}

#[test]
fn selective_heat() {
    assert_eq!(heat_class(false, "cpu-usage", 9.99), None);
    assert_eq!(heat_class(false, "cpu-usage", 10.), Some("heat-low"));
    assert_eq!(
        heat_class(false, "memory-usage", 2147483648.),
        Some("heat-mid")
    );
    assert_eq!(
        heat_class(false, "memory-usage", 4294967296.),
        Some("heat-high")
    );
    assert_eq!(heat_class(false, "network-usage", 4096.), None);
    assert_eq!(heat_class(false, "pid", 999999.), None);
}

#[test]
fn process_thresholds() {
    let mib = 1048576.;
    assert_eq!(heat_class(true, "memory-usage", 255. * mib), None);
    assert_eq!(
        heat_class(true, "memory-usage", 256. * mib),
        Some("heat-low")
    );
    assert_eq!(heat_class(false, "memory-usage", 256. * mib), None);
    assert_eq!(heat_class(true, "cpu-usage", 5.), Some("heat-low"));
    assert_eq!(heat_class(true, "gpu-usage", 10.), Some("heat-mid"));
    assert_eq!(heat_class(true, "disk-usage", 20. * mib), Some("heat-high"));
    assert_eq!(heat_class(true, "network-usage", 4096.), None);
}

mod imp {
    use super::*;
    use adw::prelude::BinExt;

    pub struct LabelCell {
        pub label: gtk::Label,

        sig_handler: Cell<Option<glib::SignalHandlerId>>,
        model: Cell<glib::WeakRef<RowModel>>,
    }

    impl Default for LabelCell {
        fn default() -> Self {
            Self {
                label: gtk::Label::new(None),

                sig_handler: Cell::new(None),
                model: Cell::new(glib::WeakRef::default()),
            }
        }
    }

    impl LabelCell {
        pub fn bind(
            &self,
            model: &RowModel,
            property: &'static str,
            handler: impl Fn(&super::LabelCell, glib::Value) + 'static,
        ) {
            let this = self.obj().downgrade();

            self.model.set(model.downgrade());
            self.obj().paint_heat(model, property);

            let sig_handler = model.connect_notify_local(Some(property), {
                let this = this.clone();
                move |model, _| {
                    let Some(this) = this.upgrade() else {
                        return;
                    };
                    handler(&this, model.property_value(property));
                    this.paint_heat(model, property);
                }
            });
            self.sig_handler.set(Some(sig_handler));
        }

        pub fn unbind(&self) {
            self.obj().set_heat(None);
            self.obj().set_opacity(1.0);
            let Some(model) = self.model.take().upgrade() else {
                return;
            };

            if let Some(sig_id) = self.sig_handler.take() {
                model.disconnect(sig_id);
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for LabelCell {
        const NAME: &'static str = "LabelCell";
        type Type = super::LabelCell;
        type ParentType = adw::Bin;

        fn class_init(_klass: &mut Self::Class) {}

        fn instance_init(_obj: &glib::subclass::InitializingObject<Self>) {}
    }

    impl ObjectImpl for LabelCell {
        fn constructed(&self) {
            self.parent_constructed();

            self.label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            self.label.set_hexpand(true);
            self.label.set_halign(gtk::Align::End);
            self.label.set_margin_end(4);

            self.obj().set_child(Some(&self.label));
        }
    }

    impl WidgetImpl for LabelCell {
        fn realize(&self) {
            self.parent_realize();
        }
    }

    impl BinImpl for LabelCell {}
}

glib::wrapper! {
    pub struct LabelCell(ObjectSubclass<imp::LabelCell>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl LabelCell {
    fn set_heat(&self, class: Option<&str>) {
        for name in ["heat-low", "heat-mid", "heat-high"] {
            let enabled = Some(name) == class;
            if self.has_css_class(name) != enabled {
                if enabled {
                    self.add_css_class(name);
                } else {
                    self.remove_css_class(name);
                }
            }
        }
    }

    fn paint_heat(&self, model: &RowModel, property: &str) {
        if !matches!(
            model.content_type(),
            ContentType::App | ContentType::Process
        ) {
            return;
        }
        let value = match property {
            "cpu-usage" => model.cpu_usage() as f64,
            "gpu-usage" => model.gpu_usage() as f64,
            "memory-usage" => model.memory_usage() as f64,
            "gpu-memory-usage" => model.gpu_memory_usage() as f64,
            "swap-usage" => model.swap_usage() as f64,
            "disk-usage" => model.disk_usage() as f64,
            "network-usage" => model.network_usage() as f64,
            _ => return,
        };
        let process = model.content_type() == ContentType::Process;
        let class = heat_class(process, property, value);
        self.set_heat(class);
        if process && class.is_some() && std::env::var_os("MC_CHECK").is_some() {
            eprintln!("PID {} {} {} {:?}", model.pid(), property, value, class);
        }
    }

    pub fn new() -> Self {
        glib::Object::builder().build()
    }

    pub fn set_label(&self, label: &str) {
        self.imp().label.set_label(label);
    }

    pub fn bind(
        &self,
        model: &RowModel,
        property: &'static str,
        handler: impl Fn(&Self, glib::Value) + 'static,
    ) {
        self.imp().bind(model, property, handler);
    }

    pub fn unbind(&self) {
        self.imp().unbind();
    }
}
