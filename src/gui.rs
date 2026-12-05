use eframe::egui;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

#[derive(Default)]
struct MeshMindApp {
    russian: bool,
    bind: String,
    share_dir: String,
    peer: String,
    file_name: String,
    download_dir: String,
    status: Arc<Mutex<String>>,
}

impl MeshMindApp {
    fn tr<'a>(&self, ru: &'a str, en: &'a str) -> &'a str {
        if self.russian { ru } else { en }
    }

    fn set_status(&self, message: impl Into<String>) {
        if let Ok(mut status) = self.status.lock() {
            *status = message.into();
        }
    }

    fn start_server(&self) {
        let bind = if self.bind.trim().is_empty() { "0.0.0.0:7000".to_owned() } else { self.bind.trim().to_owned() };
        let root = PathBuf::from(if self.share_dir.trim().is_empty() { "./store" } else { self.share_dir.trim() });
        let status = Arc::clone(&self.status);
        let status_for_thread = Arc::clone(&status);
        thread::spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
                Ok(rt) => rt,
                Err(err) => {
                    if let Ok(mut s) = status_for_thread.lock() { *s = format!("Could not start runtime: {err}"); }
                    return;
                }
            };
            if let Ok(mut s) = status_for_thread.lock() {
                *s = format!("Starting node at {bind}, sharing {}", root.display());
            }
            if let Err(err) = runtime.block_on(super::serve(&bind, &root)) {
                if let Ok(mut s) = status_for_thread.lock() { *s = format!("Node stopped: {err:#}"); }
            }
        });
        self.set_status(self.tr("Узел запускается…", "Starting node…"));
    }

    fn start_download(&self) {
        let peer = self.peer.trim().to_owned();
        let name = self.file_name.trim().to_owned();
        let out_dir = PathBuf::from(if self.download_dir.trim().is_empty() { "./downloads" } else { self.download_dir.trim() });
        if peer.is_empty() || name.is_empty() {
            self.set_status(self.tr("Укажи адрес узла и имя файла.", "Enter a peer address and file name."));
            return;
        }
        let status = Arc::clone(&self.status);
        thread::spawn(move || {
            if let Ok(mut s) = status.lock() { *s = format!("Downloading {name} from {peer}…"); }
            let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
                Ok(rt) => rt,
                Err(err) => {
                    if let Ok(mut s) = status.lock() { *s = format!("Could not start runtime: {err}"); }
                    return;
                }
            };
            match runtime.block_on(super::fetch(&peer, &name, &out_dir, 1024 * 1024)) {
                Ok(()) => if let Ok(mut s) = status.lock() { *s = format!("Download complete: {}", out_dir.join(&name).display()); },
                Err(err) => if let Ok(mut s) = status.lock() { *s = format!("Download failed: {err:#}"); },
            }
        });
        self.set_status(self.tr("Загрузка запущена…", "Download started…"));
    }
}

impl eframe::App for MeshMindApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(250));
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("MeshMind");
                ui.label(self.tr("P2P-распространение файлов и моделей", "P2P file and model distribution"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if self.russian { "Русский" } else { "English" };
                    if ui.button(label).clicked() { self.russian = !self.russian; }
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(8.0);
            ui.heading(self.tr("Управление узлом", "Node control"));
            ui.label(self.tr("Выбери папку, которую нужно раздавать другим устройствам.", "Choose a folder to share with other devices."));
            ui.horizontal(|ui| {
                ui.label(self.tr("Папка раздачи:", "Shared folder:"));
                ui.text_edit_singleline(&mut self.share_dir);
            });
            if self.share_dir.is_empty() { self.share_dir = "./store".to_owned(); }
            ui.horizontal(|ui| {
                ui.label(self.tr("Адрес и порт:", "Bind address:"));
                if self.bind.is_empty() { self.bind = "0.0.0.0:7000".to_owned(); }
                ui.text_edit_singleline(&mut self.bind);
            });
            if ui.button(self.tr("▶ Запустить узел", "▶ Start node")).clicked() {
                self.start_server();
            }

            ui.add_space(18.0);
            ui.separator();
            ui.heading(self.tr("Скачать файл с другого узла", "Download from another node"));
            ui.horizontal(|ui| {
                ui.label(self.tr("Адрес узла:", "Peer address:"));
                ui.text_edit_singleline(&mut self.peer);
            });
            ui.horizontal(|ui| {
                ui.label(self.tr("Имя файла:", "File name:"));
                ui.text_edit_singleline(&mut self.file_name);
            });
            ui.horizontal(|ui| {
                ui.label(self.tr("Сохранить в:", "Save to:"));
                if self.download_dir.is_empty() { self.download_dir = "./downloads".to_owned(); }
                ui.text_edit_singleline(&mut self.download_dir);
            });
            if ui.button(self.tr("⬇ Скачать файл", "⬇ Download file")).clicked() {
                self.start_download();
            }

            ui.add_space(18.0);
            ui.separator();
            ui.heading(self.tr("Статус", "Status"));
            let status = self.status.lock().map(|s| s.clone()).unwrap_or_else(|_| "Status unavailable".to_owned());
            ui.label(status);
            ui.add_space(8.0);
            ui.small(self.tr(
                "Важно: для связи с другими устройствами они должны быть в доступной сети. Не открывай порт в интернет без дополнительной защиты.",
                "Note: peers must be reachable over the network. Do not expose this port to the public internet without additional security.",
            ));
        });
    }
}

pub fn launch() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([720.0, 620.0])
            .with_min_inner_size([600.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "MeshMind",
        options,
        Box::new(|_creation_context| {
            let mut app = MeshMindApp::default();
            app.russian = true;
            Ok(Box::new(app))
        }),
    )
}
