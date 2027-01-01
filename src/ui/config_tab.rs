use super::apply_fonts;
use super::state::Settings;
use super::{OxywallApp, PlatformUi};
use crate::config::Unit;
use crate::lang::{self, Language};
use crate::sources::{KeyKind, Source};
use eframe::egui;

impl OxywallApp {
    pub(super) fn config_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::both()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                if self.settings.language_group(ui) {
                    self.persist_config();
                }
                self.env_group(ui);
                self.sources_group(ui);
                if self.settings.storage_group(ui) {
                    self.persist_config();
                }
                if self.rotation_supported() {
                    self.rotation_group(ui);
                }
            });
    }

    fn sources_group(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.language.text();
        let mut changed = false;
        let mut edited = Vec::new();

        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.sources_title).strong());
            let field_width = (ui.available_width() - 460.0).clamp(170.0, 280.0);
            egui::Grid::new("sources_grid")
                .num_columns(5)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    for source in Source::ALL {
                        let mut enabled = source.is_enabled(&self.settings.enabled);
                        if ui.checkbox(&mut enabled, source.name()).changed() {
                            self.settings
                                .enabled
                                .insert(source.id().to_string(), enabled);
                            changed = true;
                        }
                        let hint = match source.key() {
                            KeyKind::Required(_) => Some(lang.api_key.to_string()),
                            KeyKind::Optional(_) => {
                                Some(format!("{} ({})", lang.api_key, lang.optional))
                            }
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
                                        .desired_width(field_width)
                                        .min_size(egui::vec2(field_width, 0.0)),
                                );
                                let field = match source.env_var() {
                                    Some(var) => field.on_hover_text(var),
                                    None => field,
                                };
                                if field.lost_focus() {
                                    edited.push(source);
                                }
                                let current = key.clone();
                                if let Some(pasted) = self.key_button(ui, enabled, &current) {
                                    self.keys.insert(source, pasted);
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
                        let limit = self
                            .settings
                            .limits
                            .get_mut(source.id(), source.default_limit());
                        changed |= ui
                            .add_enabled(
                                enabled,
                                egui::DragValue::new(limit).range(1..=100_000).suffix(unit),
                            )
                            .changed();
                        self.key_link(ui, source);
                        ui.end_row();
                    }
                });
            ui.label(lang.limits_hint);
            self.keys_footer(ui);
        });

        if changed {
            self.persist_config();
        }
        self.keys_edited(edited);
    }
}

impl Settings {
    /// Returns whether the choice changed.
    fn language_group(&mut self, ui: &mut egui::Ui) -> bool {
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
        let changed = self.language != previous || self.lang_auto != previous_auto;
        if changed {
            apply_fonts(ui.ctx(), self.language);
        }
        changed
    }

    /// Returns whether the limit changed.
    fn storage_group(&mut self, ui: &mut egui::Ui) -> bool {
        let lang = self.language.text();
        let mut changed = false;
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(lang.storage).strong());
            changed = ui
                .add(
                    egui::DragValue::new(&mut self.storage_gb)
                        .range(0..=10_000)
                        .suffix(" GB"),
                )
                .changed();
            ui.label(egui::RichText::new(lang.storage_hint).weak());
        });
        changed
    }

    /// The interval picker. Returns whether it was edited.
    pub(super) fn interval(&mut self, ui: &mut egui::Ui) -> bool {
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
}
