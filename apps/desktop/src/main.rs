#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod editor;
mod theme;
mod workspace;

use api::{Request, Update};
use eframe::egui::{self, ColorImage, Context, RichText, TextureHandle, vec2};
use std::sync::mpsc::{self, Receiver, Sender};
use theme::{PAPER, RED, card, field, hint, primary};
use workspace::Dashboard;

const ICON: &[u8] = include_bytes!("../../web/icon-192.png");

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(ICON).expect("OpenOtter icon");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("OpenOtter")
            .with_inner_size([1380., 880.])
            .with_min_inner_size([880., 640.])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "OpenOtter",
        options,
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}

struct App {
    requests: Sender<Request>,
    results: Receiver<Result<Update, api::Error>>,
    logo: TextureHandle,
    font_loaded: bool,
    server: String,
    username: String,
    password: String,
    dashboard: Option<Dashboard>,
    notice: Option<String>,
    busy: bool,
}

impl App {
    fn new(ctx: &Context) -> Self {
        let (requests, inbox) = mpsc::channel();
        let (outbox, results) = mpsc::channel();
        let worker_ctx = ctx.clone();
        std::thread::spawn(move || api::worker(worker_ctx, inbox, outbox));
        let icon = eframe::icon_data::from_png_bytes(ICON).expect("OpenOtter icon");
        let image = ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        );
        Self {
            requests,
            results,
            logo: ctx.load_texture("logo", image, Default::default()),
            font_loaded: theme::install(ctx),
            server: std::env::var("OPENOTTER_SERVER")
                .unwrap_or_else(|_| "http://127.0.0.1:3000".into()),
            username: String::new(),
            password: String::new(),
            dashboard: None,
            notice: None,
            busy: false,
        }
    }

    fn login(&mut self, ctx: &Context) -> Option<Request> {
        let mut submit = false;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(PAPER)).show(ctx, |ui| {
            ui.add_space(((ui.available_height() - 510.) / 2.).max(0.));
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 430.) / 2.);
                card().inner_margin(30).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(370.);
                        ui.horizontal(|ui| {
                            ui.image((self.logo.id(), vec2(44., 44.)));
                            ui.label(RichText::new("OpenOtter").size(24.).strong());
                        });
                        if !self.font_loaded {
                            ui.label("A Chinese font is required. Install Noto Sans CJK or set OPENOTTER_FONT to the path of a Chinese TTF, TTC or OTF file, then restart OpenOtter.");
                            return;
                        }
                        ui.add_space(6.);
                        ui.heading("登录工作区");
                        ui.label(hint("使用管理员分配的账户连接到你的 OpenOtter 实例。"));
                        if self.busy { ui.disable(); }
                        field(ui, &mut self.server, "服务器地址", false);
                        field(ui, &mut self.username, "用户名", false);
                        let password = field(ui, &mut self.password, "密码", true);
                        if let Some(message) = &self.notice {
                            ui.colored_label(RED, message);
                        }
                        ui.add_space(4.);
                        let ready = !self.server.trim().is_empty() && !self.username.trim().is_empty() && !self.password.is_empty();
                        let text = if self.busy { "正在连接…" } else { "登录" };
                        let button = ui.add_enabled(ready, primary(text).min_size(vec2(370., 42.)));
                        submit = ready && (button.clicked() || (password.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))));
                    });
                });
            });
        });
        submit.then(|| Request::Login {
            server: self.server.clone(),
            username: self.username.clone(),
            password: std::mem::take(&mut self.password),
        })
    }

    fn apply(&mut self, result: Result<Update, api::Error>) {
        self.busy = false;
        match result {
            Ok(Update::LoggedOut) => self.dashboard = None,
            Ok(Update::PasswordChanged) => {
                self.dashboard = None;
                self.notice = Some("密码已修改，请重新登录".into());
            }
            Ok(Update::Synced(data)) if self.dashboard.is_none() => {
                self.dashboard = Some(Dashboard::new(data));
            }
            Ok(update) => {
                if let Some(dashboard) = &mut self.dashboard {
                    dashboard.apply(update);
                }
            }
            Err(error) => {
                if error.signed_out {
                    self.dashboard = None;
                }
                self.notice = Some(error.message);
            }
        }
    }

    fn draw(&mut self, ctx: &Context) {
        if self.busy {
            let signed_in = self.dashboard.is_some();
            match self.results.try_recv() {
                Ok(result) => self.apply(result),
                Err(mpsc::TryRecvError::Disconnected) => self.disconnected(),
                Err(mpsc::TryRecvError::Empty) => (),
            }
            if signed_in && self.dashboard.is_none() {
                // Clear draft undo history before another account signs in.
                ctx.data_mut(|data| data.clear());
            }
        }
        let request = match &mut self.dashboard {
            Some(workspace) => workspace.show(ctx, &self.logo, self.busy, &mut self.notice),
            None => self.login(ctx),
        };
        if !self.busy
            && let Some(request) = request
        {
            self.notice = None;
            self.busy = true;
            if self.requests.send(request).is_err() {
                self.disconnected();
            }
            ctx.request_repaint();
        }
    }

    fn disconnected(&mut self) {
        self.busy = false;
        self.dashboard = None;
        self.notice = Some("后台服务已断开，请重新启动客户端".into());
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.draw(ctx);
    }
}
