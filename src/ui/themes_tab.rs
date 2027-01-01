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
                &[("count", &selected_queries(&self.themes).len())],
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

        ui.add(
            egui::TextEdit::singleline(&mut self.theme_search)
                .hint_text(lang.search_themes)
                .char_limit(MAX_QUERY_LEN),
        );
        let needle = self.theme_search.trim().to_lowercase();
        let matches = |name: &str| {
            name.to_lowercase().contains(&needle)
                || lang.theme_name(name).to_lowercase().contains(&needle)
        };

        ui.separator();

        let mut delete_theme = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                for (index, theme) in self.themes.iter_mut().enumerate() {
                    let whole = matches(&theme.name);
                    if !whole && !theme.subs.iter().any(|sub| matches(&sub.name)) {
                        continue;
                    }
                    // Results are unfolded, without touching what was folded before.
                    let searching = !needle.is_empty();
                    let id = ui.make_persistent_id(("theme", theme.name.as_str(), searching));
                    egui::collapsing_header::CollapsingState::load_with_default_open(
                        ui.ctx(),
                        id,
                        searching,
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
                            if !whole && !matches(&sub.name) {
                                continue;
                            }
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
