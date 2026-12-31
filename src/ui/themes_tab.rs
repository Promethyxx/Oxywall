use super::OxywallApp;
use crate::lang::fill;
use crate::themes::{add_sub, add_theme, restore_defaults, selected_queries};
use eframe::egui;

const MAX_QUERY_LEN: usize = 100;

impl OxywallApp {
    pub(super) fn themes_tab(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.language.text();
        let mut changed = false;

        ui.horizontal_wrapped(|ui| {
            if ui.button(lang.check_all).clicked() {
                self.themes
                    .iter_mut()
                    .flat_map(|t| &mut t.subs)
                    .for_each(|s| s.enabled = true);
                changed = true;
            }
            if ui.button(lang.uncheck_all).clicked() {
                self.themes
                    .iter_mut()
                    .flat_map(|t| &mut t.subs)
                    .for_each(|s| s.enabled = false);
                changed = true;
            }
            if ui.button(lang.restore_defaults).clicked() {
                restore_defaults(&mut self.themes);
                changed = true;
            }
            ui.label(fill(
                lang.checked_count,
                &[&selected_queries(&self.themes).len()],
            ));
        });

        ui.horizontal(|ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.new_theme)
                    .hint_text(lang.new_theme)
                    .char_limit(MAX_QUERY_LEN),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button(lang.add_theme).clicked() || enter)
                && add_theme(&mut self.themes, &self.new_theme)
            {
                self.new_theme.clear();
                changed = true;
            }
        });

        ui.separator();

        let total: usize = self.themes.iter().map(|t| t.subs.len()).sum();
        let checked_total: usize = self
            .themes
            .iter()
            .flat_map(|t| &t.subs)
            .filter(|s| s.enabled)
            .count();
        let mut all_checked = total > 0 && checked_total == total;
        let partial = checked_total > 0 && checked_total < total;
        let indent = ui.spacing().indent;
        let master_changed = ui
            .horizontal(|ui| {
                let spacing = ui.spacing().item_spacing.x;
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(indent);
                ui.spacing_mut().item_spacing.x = spacing;
                ui.add(egui::Checkbox::new(&mut all_checked, lang.check_all).indeterminate(partial))
                    .changed()
            })
            .inner;
        if master_changed {
            self.themes
                .iter_mut()
                .flat_map(|t| &mut t.subs)
                .for_each(|s| s.enabled = all_checked);
            changed = true;
        }

        let mut delete_theme = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                for (index, theme) in self.themes.iter_mut().enumerate() {
                    let id = ui.make_persistent_id(("theme", theme.name.as_str()));
                    egui::collapsing_header::CollapsingState::load_with_default_open(
                        ui.ctx(),
                        id,
                        false,
                    )
                    .show_header(ui, |ui| {
                        let checked = theme.subs.iter().filter(|s| s.enabled).count();
                        let mut all = checked > 0 && checked == theme.subs.len();
                        let label = format!(
                            "{} ({}/{})",
                            lang.theme_name(&theme.name),
                            checked,
                            theme.subs.len()
                        );
                        let checkbox = egui::Checkbox::new(&mut all, label)
                            .indeterminate(checked > 0 && checked < theme.subs.len());
                        if ui.add(checkbox).changed() {
                            theme.subs.iter_mut().for_each(|s| s.enabled = all);
                            changed = true;
                        }
                    })
                    .body(|ui| {
                        let mut delete_sub = None;
                        for (sub_index, sub) in theme.subs.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                if ui
                                    .small_button("✖")
                                    .on_hover_text(lang.delete_sub)
                                    .clicked()
                                {
                                    delete_sub = Some(sub_index);
                                }
                                changed |= ui
                                    .checkbox(&mut sub.enabled, lang.theme_name(&sub.name))
                                    .changed();
                            });
                        }
                        if let Some(i) = delete_sub {
                            theme.subs.remove(i);
                            changed = true;
                        }
                        ui.horizontal(|ui| {
                            let input = self.new_subs.entry(theme.name.clone()).or_default();
                            let edit = ui.add(
                                egui::TextEdit::singleline(input)
                                    .hint_text(lang.new_sub)
                                    .char_limit(MAX_QUERY_LEN),
                            );
                            let enter =
                                edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if (ui.button(lang.add).clicked() || enter) && add_sub(theme, input) {
                                input.clear();
                                changed = true;
                            }
                        });
                        if ui.button(lang.delete_theme).clicked() {
                            delete_theme = Some(index);
                        }
                    });
                }
            });

        if let Some(i) = delete_theme {
            self.themes.remove(i);
            changed = true;
        }
        if changed {
            self.persist_themes();
        }
    }
}
