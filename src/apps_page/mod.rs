/* apps_page/mod.rs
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

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::fmt::Write;

use adw::glib::g_critical;
use adw::prelude::*;
use arrayvec::ArrayString;
use gtk::{gio, glib, subclass::prelude::*};

use crate::i18n::{i18n, ni18n_f};
use crate::magpie_client::App;
use crate::table_view::cached_icon::LightCachedIcon;
use crate::table_view::{
    update_apps, update_processes, ContentType, ProcessActionBar, RowModel, RowModelBuilder,
    SectionType, SettingsNamespace, TableView,
};
use crate::widgets::Placeholder;

pub mod actions;
mod groups;

mod imp {
    use super::*;

    #[derive(gtk::CompositeTemplate)]
    #[template(resource = "/io/missioncenter/MissionCenter/ui/apps_page/page.ui")]
    pub struct AppsPage {
        #[template_child]
        pub h1: TemplateChild<gtk::Label>,
        #[template_child]
        pub h2: TemplateChild<gtk::Label>,

        #[template_child]
        pub collapse_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub content_stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub table_view: TemplateChild<TableView>,
        #[template_child]
        pub process_action_bar: TemplateChild<ProcessActionBar>,

        pub apps_section: RowModel,
        pub processes_section: RowModel,

        pub root_process: Cell<u32>,
        pub running_apps: RefCell<HashMap<String, App>>,

        pub row_sorter: OnceCell<gtk::TreeListRowSorter>,

        pub app_icons: RefCell<HashMap<u32, LightCachedIcon>>,
        pub selected_item: RefCell<RowModel>,

        pub has_loaded: Cell<bool>,
    }

    impl Default for AppsPage {
        fn default() -> Self {
            Self {
                h1: TemplateChild::default(),
                h2: TemplateChild::default(),
                collapse_label: TemplateChild::default(),
                content_stack: TemplateChild::default(),
                table_view: TemplateChild::default(),
                process_action_bar: TemplateChild::default(),

                apps_section: RowModelBuilder::new()
                    .id("total-apps")
                    .name(&i18n("Apps"))
                    .content_type(ContentType::SectionHeader)
                    .section_type(SectionType::FirstSection)
                    .build(),
                processes_section: RowModelBuilder::new()
                    .id("total-other")
                    .name(&i18n("Processes"))
                    .content_type(ContentType::SectionHeader)
                    .section_type(SectionType::SecondSection)
                    .build(),

                root_process: Cell::new(1),
                running_apps: RefCell::new(HashMap::new()),

                row_sorter: OnceCell::new(),

                app_icons: RefCell::new(HashMap::new()),
                selected_item: RefCell::new(RowModelBuilder::new().build()),

                has_loaded: Cell::new(false),
            }
        }
    }

    impl AppsPage {
        pub fn collapse(&self) {
            self.collapse_label.set_visible(false);

            self.h2.set_visible(false);

            self.process_action_bar.imp().collapse();
        }

        pub fn expand(&self) {
            self.collapse_label.set_visible(true);

            self.h2.set_visible(true);

            self.process_action_bar.imp().expand();
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AppsPage {
        const NAME: &'static str = "AppsPage";
        type Type = super::AppsPage;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            RowModel::ensure_type();
            Placeholder::ensure_type();

            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AppsPage {
        fn constructed(&self) {
            self.parent_constructed();

            let page_actions = gio::SimpleActionGroup::new();
            let heat = gtk::ToggleButton::with_label("Mapa de calor");
            heat.set_tooltip_text(Some("Resaltar el consumo alto de aplicaciones y procesos en azul"));
            heat.add_css_class("randy-heat-toggle");
            let toolbar = self
                .process_action_bar
                .parent()
                .unwrap()
                .downcast::<gtk::Box>()
                .unwrap();
            toolbar.prepend(&heat);
            let css = gtk::CssProvider::new();
            css.load_from_string("
                .randy-heat-toggle:checked { background-color: rgba(53,143,240,0.23); box-shadow: inset 0 0 0 1px rgba(53,143,240,0.40); }
                .randy-heat .heat-low { background-color: rgba(52,145,246,0.105); border-radius: 5px; }
                .randy-heat .heat-mid { background-color: rgba(52,145,246,0.175); border-radius: 5px; }
                .randy-heat .heat-high { background-color: rgba(52,145,246,0.26); border-radius: 5px; }
            ");
            gtk::style_context_add_provider_for_display(
                &self.obj().display(),
                &css,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
            let table = self.table_view.downgrade();
            heat.connect_toggled(move |button| {
                let Some(table) = table.upgrade() else { return };
                if button.is_active() {
                    table.add_css_class("randy-heat");
                } else {
                    table.remove_css_class("randy-heat");
                }
                if std::env::var_os("MC_CHECK").is_some() {
                    eprintln!("Heatmap {}", table.has_css_class("randy-heat"));
                }
            });
            gio::Settings::new(crate::config::APP_ID)
                .bind("apps-blue-heatmap", &heat, "active")
                .build();

            let action_collapse_all = gio::SimpleAction::new("collapse-all", None);
            action_collapse_all.connect_activate({
                let this = self.obj().downgrade();
                move |_action, _| {
                    let Some(this) = this.upgrade() else {
                        return;
                    };
                    let imp = this.imp();

                    let Some(selection_model) = imp
                        .table_view
                        .imp()
                        .column_view
                        .model()
                        .and_then(|model| model.downcast::<gtk::SingleSelection>().ok())
                    else {
                        g_critical!(
                            "MissionCenter::AppsPage",
                            "Failed to get model for `collapse-all` action"
                        );
                        return;
                    };

                    let mut count = 0;
                    for i in 0..selection_model.n_items() {
                        let Some(row) = selection_model
                            .item(i)
                            .and_then(|item| item.downcast::<gtk::TreeListRow>().ok())
                        else {
                            return;
                        };

                        let Some(row_model) =
                            row.item().and_then(|item| item.downcast::<RowModel>().ok())
                        else {
                            continue;
                        };

                        if row_model.content_type() != ContentType::SectionHeader {
                            continue;
                        }

                        row.set_expanded(false);
                        count += 1;

                        if count >= 2 {
                            break;
                        }
                    }
                }
            });

            page_actions.add_action(&action_collapse_all);
            self.obj()
                .insert_action_group("apps-page", Some(&page_actions));

            let process_actions = gio::SimpleActionGroup::new();
            process_actions.add_action(&actions::action_stop(&self.table_view));
            process_actions.add_action(&actions::action_force_stop(&self.table_view));
            process_actions.add_action(&actions::action_suspend(&self.table_view));
            process_actions.add_action(&actions::action_continue(&self.table_view));
            process_actions.add_action(&actions::action_hangup(&self.table_view));
            process_actions.add_action(&actions::action_interrupt(&self.table_view));
            process_actions.add_action(&actions::action_user_one(&self.table_view));
            process_actions.add_action(&actions::action_user_two(&self.table_view));
            process_actions.add_action(&actions::action_details(&self.table_view));
            self.obj()
                .insert_action_group("process", Some(&process_actions));

            self.table_view.imp().setup(
                SettingsNamespace::AppsPage,
                &self.apps_section,
                &self.processes_section,
                Some(&self.process_action_bar),
                None,
                None::<[_; 0]>,
            );
        }
    }

    impl WidgetImpl for AppsPage {
        fn realize(&self) {
            self.parent_realize();
        }
    }

    impl BoxImpl for AppsPage {}
}

glib::wrapper! {
    pub struct AppsPage(ObjectSubclass<imp::AppsPage>)
        @extends gtk::Box, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::ConstraintTarget, gtk::Accessible, gtk::Buildable;
}

impl AppsPage {
    pub fn update_readings(&self, readings: &mut crate::magpie_client::Readings) -> bool {
        let imp = self.imp();

        self.update_common(readings);

        if !imp.has_loaded.get() {
            glib::idle_add_local_once({
                let this = self.downgrade();
                move || {
                    let Some(this) = this.upgrade() else {
                        return;
                    };
                    let imp = this.imp();

                    imp.content_stack.set_visible_child_name("content");
                }
            });
            imp.has_loaded.set(true);
        }

        if let Some(row_sorter) = imp.table_view.imp().row_sorter.get() {
            row_sorter.changed(gtk::SorterChange::Different)
        }

        imp.table_view
            .imp()
            .network_usage_column
            .set_visible(readings.network_stats_error.is_none());
        if readings.mem_info.swap_total == 0 {
            imp.table_view.get().imp().swap_column.set_visible(false);
        }

        true
    }

    fn update_common(&self, readings: &mut crate::magpie_client::Readings) {
        let imp = self.imp();

        let mut buffer = ArrayString::<64>::new();
        let mut processes = readings.running_processes.clone();
        let other = groups::split(&mut readings.running_apps, &mut processes);
        let running_apps_len = readings.running_apps.len() as u32;
        let _ = write!(&mut buffer, "{}", running_apps_len);
        imp.h1.set_label(&ni18n_f(
            "{} Running App",
            "{} Running Apps",
            running_apps_len,
            &[buffer.as_str()],
        ));

        imp.table_view.imp().update_column_titles(readings);

        let mut apps_total = magpie_types::processes::ProcessUsageStats::default();
        let mut other_total = magpie_types::processes::ProcessUsageStats::default();
        for (pid, p) in &processes {
            if other.contains(pid) {
                other_total.merge(&p.usage_stats);
            } else {
                apps_total.merge(&p.usage_stats);
            }
        }
        crate::table_view::set_stats(&imp.apps_section, &apps_total);
        crate::table_view::set_stats(&imp.processes_section, &other_total);
        imp.apps_section.set_name(format!(
            "{} ({} PID)",
            i18n("Apps"),
            processes.len() - other.len()
        ));
        imp.processes_section
            .set_name(format!("{} ({})", i18n("Processes"), other.len()));
        let ram = crate::to_human_readable_nice(
            (apps_total.memory_usage + other_total.memory_usage) as f32,
            &crate::DataType::MemoryBytes,
        );
        imp.h2.set_label(&format!(
            "{} procesos · CPU {:.1}% · RAM {}",
            processes.len(),
            apps_total.cpu_usage + other_total.cpu_usage,
            ram
        ));
        imp.h2.set_tooltip_text(Some("Las filas Web comparten los recursos de Google Chrome. RAM proporcional (PSS) cuando está disponible. Los subtotales incluyen todos los PID, incluso al buscar. Red TCP suma envío y recepción de conexiones visibles. No incluye UDP ni conexiones fugaces."));
        if std::env::var_os("MC_CHECK").is_some() {
            eprintln!(
                "Total {} PID, apps {} MiB, otros {} PID {} MiB, TCP {} B/s",
                processes.len(),
                apps_total.memory_usage >> 20,
                other.len(),
                other_total.memory_usage >> 20,
                apps_total.network_usage + other_total.network_usage
            );
        }
        update_processes(
            &processes,
            other,
            &imp.processes_section.children(),
            &HashMap::new(),
            &Default::default(),
            false,
            SectionType::SecondSection,
            None,
            &mut HashMap::new(),
        );
        update_apps(
            &readings.running_apps,
            &processes,
            imp.table_view.imp().use_merged_stats.get(),
            &mut imp.app_icons.borrow_mut(),
            &imp.apps_section.children(),
        );

        let _ = std::mem::replace(
            &mut *imp.running_apps.borrow_mut(),
            std::mem::take(&mut readings.running_apps),
        );
    }

    #[inline]
    pub fn collapse(&self) {
        self.imp().collapse();
    }

    #[inline]
    pub fn expand(&self) {
        self.imp().expand();
    }

    pub fn running_apps(&self) -> HashMap<String, App> {
        self.imp().running_apps.borrow().clone()
    }

    pub fn activate_table_view_action(&self, name: &str) -> Result<(), glib::error::BoolError> {
        WidgetExt::activate_action(&*self.imp().table_view, name, None)
    }
}
