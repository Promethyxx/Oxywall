use super::OxywallApp;
use super::apply_fonts;
#[cfg(not(target_os = "android"))]
use super::dialog::{DialogKind, path_row};
use crate::config::Unit;
use crate::lang::{self, Language};
use crate::sources::{KeyKind, Source};
use eframe::egui;

impl OxywallApp {
    pub(super) fn config_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::both()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                self.language_group(ui);
                #[cfg(not(target_os = "android"))]
                self.env_group(ui);
                self.sources_group(ui);
                #[cfg(not(target_os = "android"))]
                if !crate::wallpaper::supported() {
                    return;
                }
                self.rotation_group(ui);
            });
    }

    fn language_group(&mut self, ui: &mut egui::Ui) {
        let lang = self.language.text();
        let previous = self.language;
        let previous_auto = self.lang_auto;
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.language).strong());
            egui::ComboBox::from_id_salt("language")
                .selected_text(if self.lang_auto {
                    lang.lang_auto.to_string()
                } else {
                    self.language.label()
                })
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(self.lang_auto, lang.lang_auto)
                        .clicked()
                    {
                        self.lang_auto = true;
                        self.language = lang::detect();
                    }
                    for language in Language::ALL {
                        if ui
                            .selectable_label(
                                !self.lang_auto && self.language == language,
                                language.label(),
                            )
                            .clicked()
                        {
                            self.language = language;
                            self.lang_auto = false;
                        }
                    }
                });
        });
        if self.language != previous || self.lang_auto != previous_auto {
            apply_fonts(ui.ctx(), self.language);
            self.persist_config();
        }
    }

    #[cfg(not(target_os = "android"))]
    fn env_group(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let idle = self.dialog.is_none();
        let lang = self.language.text();

        ui.group(|ui| {
            ui.label(egui::RichText::new(lang.env_title).strong());
            let (_, browse) = path_row(ui, &mut self.env_path, lang.env_hint, lang.browse, idle);
            if browse {
                self.open_dialog(DialogKind::EnvFile, &ctx);
            }
        });
    }

    /// The interval picker. Returns whether it was edited.
    fn interval(&mut self, ui: &mut egui::Ui) -> bool {
        let lang = self.language.text();
        let rotation = &mut self.rotation;
        let every =
            ui.add(egui::DragValue::new(&mut rotation.every).range(1..=rotation.unit.max()));
        let mut edited = every.drag_stopped() || every.lost_focus();
        let names = [
            (Unit::Minutes, lang.unit_minutes),
            (Unit::Hours, lang.unit_hours),
            (Unit::Days, lang.unit_days),
        ];
        let current = names
            .iter()
            .find(|(unit, _)| *unit == rotation.unit)
            .map_or("", |(_, name)| name);
        egui::ComboBox::from_id_salt("rotation_unit")
            .selected_text(current)
            .show_ui(ui, |ui| {
                for (unit, name) in names {
                    edited |= ui
                        .selectable_value(&mut rotation.unit, unit, name)
                        .changed();
                }
            });
        rotation.every = rotation.every.clamp(1, rotation.unit.max());
        if let Some(at) = rotation.time_of_day() {
            ui.label(lang.rotation_at);
            let (mut hour, mut minute) = (at / 60, at % 60);
            for (value, max) in [(&mut hour, 23), (&mut minute, 59)] {
                let field = ui.add(
                    egui::DragValue::new(value)
                        .range(0..=max)
                        .custom_formatter(|v, _| format!("{v:02}")),
                );
                edited |= field.drag_stopped() || field.lost_focus();
            }
            rotation.at = hour * 60 + minute;
        }
        edited
    }

    #[cfg(target_os = "android")]
    fn rotation_group(&mut self, ui: &mut egui::Ui) {
        let lang = self.language.text();

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.rotation_title).strong());
            let edited = ui
                .horizontal_wrapped(|ui| {
                    ui.label(lang.rotation_enable);
                    self.interval(ui)
                })
                .inner;
            if edited {
                self.persist_config();
            }
            ui.label(lang.rotation_folder);
            ui.horizontal_wrapped(|ui| {
                if ui.button(lang.browse).clicked() {
                    crate::android::pick_folder();
                }
                if !self.rotation.folder.is_empty() {
                    let name = self.rotation.folder.rsplit('/').next().unwrap_or_default();
                    ui.label(name.replace("%3A", ":").replace("%2F", "/"));
                    if ui.button("✖").clicked() {
                        self.rotation.folder.clear();
                        self.persist_config();
                    }
                }
            });
            if ui.button(lang.live_wallpaper).clicked() {
                self.persist_config();
                if let Some(e) = crate::android::open_live_wallpaper() {
                    self.android_status = crate::lang::fill(lang.wallpaper_failed, &[&e]);
                }
            }
            if ui.button(lang.set_wallpaper).clicked() {
                crate::android::pick_wallpaper();
            }
            ui.label(&self.android_status);
        });
    }

    #[cfg(not(target_os = "android"))]
    fn rotation_group(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let idle = self.dialog.is_none() && self.applying.is_none();
        let lang = self.language.text();

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.rotation_title).strong());
            let mut reschedule = false;
            ui.add_enabled_ui(idle, |ui| {
                ui.horizontal_wrapped(|ui| {
                    reschedule |= ui
                        .checkbox(&mut self.rotation.enabled, lang.rotation_enable)
                        .changed();
                    let edited = self.interval(ui);
                    reschedule |= edited && self.rotation.enabled;
                });
            });
            if reschedule {
                self.schedule_rotation(&ctx);
            }

            ui.label(lang.rotation_folder);
            let (edit, browse) = path_row(
                ui,
                &mut self.rotation.folder,
                &self.output_dir,
                lang.browse,
                idle,
            );
            if edit.lost_focus() {
                self.persist_config();
            }
            if browse {
                self.open_dialog(DialogKind::RotationFolder, &ctx);
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(idle, egui::Button::new(lang.rotation_now))
                    .clicked()
                {
                    self.rotate_now(&ctx);
                }
                ui.label(&self.rotation_status);
            });
        });
    }

    fn sources_group(&mut self, ui: &mut egui::Ui) {
        let lang = self.language.text();
        let mut changed = false;
        let mut edited = Vec::new();

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.sources_title).strong());
            let field_width = (ui.available_width() - 360.0).clamp(100.0, 280.0);
            egui::Grid::new("sources_grid")
                .num_columns(4)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    for source in Source::ALL {
                        let mut enabled = self.is_enabled(source);
                        if ui.checkbox(&mut enabled, source.name()).changed() {
                            self.enabled.insert(source.id().to_string(), enabled);
                            changed = true;
                        }
                        let hint = match source.key() {
                            KeyKind::Required(var) => Some(var.to_string()),
                            KeyKind::Optional(var) => Some(format!("{} ({})", var, lang.optional)),
                            KeyKind::None => None,
                        };
                        match hint {
                            Some(hint) => {
                                let key = self.keys.entry(source).or_default();
                                let field = ui.add_enabled(
                                    enabled,
                                    egui::TextEdit::singleline(key)
                                        .hint_text(hint)
                                        .password(true)
                                        .desired_width(field_width),
                                );
                                if field.lost_focus() {
                                    edited.push(source);
                                }
                                #[cfg(not(target_os = "android"))]
                                if ui
                                    .add_enabled(enabled, egui::Button::new(lang.copy))
                                    .clicked()
                                {
                                    ui.ctx().copy_text(key.clone());
                                }
                                #[cfg(target_os = "android")]
                                if ui
                                    .add_enabled(enabled, egui::Button::new(lang.paste))
                                    .clicked()
                                    && let Some(text) = crate::android::clipboard_text()
                                {
                                    *key = text.trim().to_string();
                                    edited.push(source);
                                }
                            }
                            None => {
                                ui.add_enabled(enabled, egui::Label::new(lang.no_key));
                                ui.label("");
                            }
                        }
                        let unit = if source.window() == 60 {
                            lang.per_minute
                        } else {
                            lang.per_hour
                        };
                        let limit = self.limits.get_mut(source.id(), source.default_limit());
                        changed |= ui
                            .add_enabled(
                                enabled,
                                egui::DragValue::new(limit).range(1..=100_000).suffix(unit),
                            )
                            .changed();
                        ui.end_row();
                    }
                });
            ui.label(lang.limits_hint);
            #[cfg(not(target_os = "android"))]
            if self.has_keys() {
                let label = if self.env_path.is_empty() {
                    lang.env_save
                } else {
                    lang.env_update
                };
                if ui
                    .add_enabled(self.dialog.is_none(), egui::Button::new(label))
                    .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.open_dialog(DialogKind::SaveEnv, &ctx);
                }
            }
        });

        if changed {
            self.persist_config();
        }
        #[cfg(target_os = "android")]
        if !edited.is_empty() {
            self.save_keys();
        }
        #[cfg(not(target_os = "android"))]
        if self.keyring {
            for source in edited {
                self.store_key(source);
            }
        }
    }
}
