use crate::lang::{Lang, fill};
use crate::library;
use eframe::egui;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

const PAGE: usize = 24;
const THUMB: (u32, u32) = (240, 135);

#[derive(Default)]
pub(super) struct Gallery {
    /// The folder listed, until something makes the list outdated.
    listed: Option<String>,
    pictures: Vec<PathBuf>,
    page: usize,
    /// `None` for a picture that cannot be shown.
    thumbs: HashMap<PathBuf, Option<egui::TextureHandle>>,
    loading: Option<mpsc::Receiver<(PathBuf, Option<egui::ColorImage>)>>,
    /// The picture whose deletion waits for a second click.
    armed: Option<PathBuf>,
}

impl Gallery {
    pub(super) fn outdate(&mut self) {
        self.listed = None;
    }

    fn list(&mut self, folder: &str) {
        self.pictures = library::newest_first(Path::new(folder));
        self.listed = Some(folder.to_string());
        self.armed = None;
        self.show_page(self.page.min(self.pages() - 1));
    }

    fn pages(&self) -> usize {
        self.pictures.len().div_ceil(PAGE).max(1)
    }

    fn show_page(&mut self, page: usize) {
        self.page = page;
        self.thumbs.clear();
        self.loading = None;
    }

    fn shown(&self) -> Vec<PathBuf> {
        let start = self.page * PAGE;
        self.pictures
            .iter()
            .skip(start)
            .take(PAGE)
            .cloned()
            .collect()
    }

    /// Decodes the pictures of the page in the background, one after the other.
    fn load(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.loading {
            loop {
                match rx.try_recv() {
                    Ok((path, image)) => {
                        let texture = image.map(|image| {
                            let name = path.to_string_lossy().into_owned();
                            ctx.load_texture(name, image, egui::TextureOptions::LINEAR)
                        });
                        self.thumbs.insert(path, texture);
                    }
                    Err(mpsc::TryRecvError::Empty) => return,
                    Err(mpsc::TryRecvError::Disconnected) => break,
                }
            }
            self.loading = None;
        }
        let missing: Vec<PathBuf> = self
            .shown()
            .into_iter()
            .filter(|path| !self.thumbs.contains_key(path))
            .collect();
        if missing.is_empty() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.loading = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for path in missing {
                let image = thumbnail(&path);
                // The page changed: nobody waits for the rest.
                if tx.send((path, image)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
    }
}

fn thumbnail(path: &Path) -> Option<egui::ColorImage> {
    let image = image::open(path)
        .ok()?
        .thumbnail(THUMB.0, THUMB.1)
        .to_rgba8();
    let (width, height) = image.dimensions();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [width as usize, height as usize],
        image.as_raw(),
    ))
}

/// What the gallery shows besides its own pictures.
pub(super) struct View<'a> {
    pub(super) lang: &'a Lang,
    pub(super) folder: &'a str,
    pub(super) can_set: bool,
    pub(super) status: &'a str,
}

/// What the gallery asks the application to do.
pub(super) enum Request {
    SetWallpaper(PathBuf),
    Log(String),
}

enum Action {
    Set(PathBuf),
    Arm(PathBuf),
    Delete(PathBuf),
}

impl Gallery {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, view: View<'_>) -> Option<Request> {
        let View {
            lang,
            folder,
            can_set,
            status,
        } = view;
        if self.listed.as_deref() != Some(folder) {
            self.list(folder);
        }
        self.load(ui.ctx());

        let pages = self.pages();
        let mut page = self.page;
        ui.horizontal_wrapped(|ui| {
            if ui.button(lang.refresh).clicked() {
                self.outdate();
            }
            if ui.add_enabled(page > 0, egui::Button::new("◀")).clicked() {
                page -= 1;
            }
            ui.label(format!("{}/{}", page + 1, pages));
            if ui
                .add_enabled(page + 1 < pages, egui::Button::new("▶"))
                .clicked()
            {
                page += 1;
            }
            ui.label(status);
        });
        if page != self.page {
            self.show_page(page);
        }
        ui.separator();

        if self.pictures.is_empty() {
            ui.label(lang.gallery_empty);
            return None;
        }

        let size = egui::vec2(THUMB.0 as f32, THUMB.1 as f32);
        let mut action = None;
        egui::ScrollArea::vertical()
            .id_salt(("gallery", self.page))
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for path in self.shown() {
                        let name = path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned();
                        ui.allocate_ui(egui::vec2(size.x, size.y + 28.0), |ui| {
                            ui.vertical(|ui| {
                                let (area, hover) =
                                    ui.allocate_exact_size(size, egui::Sense::hover());
                                match self.thumbs.get(&path) {
                                    Some(Some(texture)) => {
                                        let fit = texture.resolution_vec2();
                                        egui::Image::new(texture).paint_at(
                                            ui,
                                            egui::Rect::from_center_size(area.center(), fit),
                                        );
                                    }
                                    Some(None) => {
                                        ui.put(area, egui::Label::new(&name).wrap());
                                    }
                                    None => {
                                        ui.put(area, egui::Spinner::new());
                                    }
                                }
                                hover.on_hover_text(&name);
                                ui.horizontal(|ui| {
                                    if can_set
                                        && ui
                                            .button("🖼")
                                            .on_hover_text(lang.set_wallpaper)
                                            .clicked()
                                    {
                                        action = Some(Action::Set(path.clone()));
                                    }
                                    if self.armed.as_ref() == Some(&path) {
                                        if ui.button(lang.confirm_delete).clicked() {
                                            action = Some(Action::Delete(path.clone()));
                                        }
                                    } else if ui.button(lang.delete).clicked() {
                                        action = Some(Action::Arm(path.clone()));
                                    }
                                });
                            });
                        });
                    }
                });
            });

        match action? {
            Action::Set(path) => return Some(Request::SetWallpaper(path)),
            Action::Arm(path) => self.armed = Some(path),
            Action::Delete(path) => match library::delete(&path) {
                Ok(()) => self.outdate(),
                Err(e) => {
                    return Some(Request::Log(fill(
                        lang.delete_failed,
                        &[("path", &path.display()), ("error", &e)],
                    )));
                }
            },
        }
        None
    }
}
