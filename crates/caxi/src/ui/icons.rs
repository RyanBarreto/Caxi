//! Program icons, loaded on a worker thread only for rows on screen and kept
//! in a small bounded cache.

use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use caxi_core::BoundedCache;
use eframe::egui;

/// 32×32 RGBA icons: about 1 MiB at most.
const MAX_ICONS: usize = 256;
pub const ICON_SIZE: f32 = 24.0;

type Pixels = Option<(usize, usize, Vec<u8>)>;
/// Paths to load, and the pixels coming back.
type Worker = (Sender<String>, Receiver<(String, Pixels)>);

pub struct Icons {
    cache: BoundedCache<Option<egui::TextureHandle>>,
    pending: HashSet<String>,
    worker: Option<Worker>,
}

impl Default for Icons {
    fn default() -> Self {
        Self {
            cache: BoundedCache::new(MAX_ICONS),
            pending: HashSet::new(),
            worker: None,
        }
    }
}

impl Icons {
    fn start(ctx: &egui::Context) -> Worker {
        let (ask, asked) = mpsc::channel::<String>();
        let (answer, answers) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            while let Ok(path) = asked.recv() {
                let pixels = caxi_windows::apps::icon(&path);
                if answer.send((path, pixels)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        (ask, answers)
    }

    /// Draws the icon of `path`, or the first letter of `name` in its place.
    pub fn show(&mut self, ui: &mut egui::Ui, path: &str, name: &str) {
        if let Some((_, answers)) = &self.worker {
            while let Ok((done, pixels)) = answers.try_recv() {
                self.pending.remove(&done);
                let texture = pixels.map(|(w, h, rgba)| {
                    ui.ctx().load_texture(
                        "app-icon",
                        egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba),
                        egui::TextureOptions::LINEAR,
                    )
                });
                self.cache.insert(done, texture);
            }
        }
        let size = egui::vec2(ICON_SIZE, ICON_SIZE);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        match self.cache.get(path) {
            Some(Some(t)) => {
                egui::Image::new((t.id(), size)).paint_at(ui, rect);
                return;
            }
            Some(None) => {}
            None if !path.is_empty() && !self.pending.contains(path) => {
                let (ask, _) = self.worker.get_or_insert_with(|| Self::start(ui.ctx()));
                if ask.send(path.to_string()).is_ok() {
                    self.pending.insert(path.to_string());
                }
            }
            None => {}
        }
        let letter: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
        ui.painter()
            .rect_filled(rect, 5.0, ui.visuals().widgets.inactive.bg_fill);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            letter,
            egui::FontId::proportional(13.0),
            ui.visuals().text_color(),
        );
    }
}
