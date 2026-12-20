use super::OxywallApp;
use super::apply_fonts;
#[cfg(not(target_os = "android"))]
use super::dialog::{DialogKind, path_row};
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

    fn sources_group(&mut self, ui: &mut egui::Ui) {
        let lang = self.language.text();
        let mut changed = false;
        #[cfg(target_os = "android")]
        let mut edited = false;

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
                                let _field = ui.add_enabled(
                                    enabled,
                                    egui::TextEdit::singleline(key)
                                        .hint_text(hint)
                                        .password(true)
                                        .desired_width(field_width),
                                );
                                #[cfg(not(target_os = "android"))]
                                if ui
                                    .add_enabled(enabled, egui::Button::new(lang.copy))
                                    .clicked()
                                {
                                    ui.ctx().copy_text(key.clone());
                                }
                                #[cfg(target_os = "android")]
                                {
                                    edited |= _field.lost_focus();
                                    if ui
                                        .add_enabled(enabled, egui::Button::new(lang.paste))
                                        .clicked()
                                        && let Some(text) = crate::android::clipboard_text()
                                    {
                                        *key = text.trim().to_string();
                                        edited = true;
                                    }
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
        if edited {
            self.save_keys();
        }
    }
}
