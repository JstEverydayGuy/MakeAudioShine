use crate::design::{self, Icon, Palette};
use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Ui};
use std::{
    cell::Cell,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::windows::process::CommandExt,
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
    sync::mpsc::{self, Receiver},
    thread,
};

const PAYLOAD: &[u8] = include_bytes!("../dist/native-setup-payload.exe");
const CABLE_URL: &str = "https://vb-audio.com/Cable/";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const STEPS: [&str; 4] = ["Welcome", "Components", "Install folder", "Finish"];
const CABLE_GUIDANCE: &str =
    "Make sure CABLE Output is selected as the input device in Discord or your voice app.";

enum Install {
    Idle,
    Running(Receiver<Result<bool, String>>),
    Done { cable_ready: bool },
    Failed(String),
}

struct Setup {
    step: usize,
    reached: usize,
    transition: usize,
    folder: String,
    cable: bool,
    install: Install,
    error: String,
    confirm_exit: bool,
    allow_exit: bool,
    reduced_motion: bool,
    preview: bool,
}

pub fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let preview = args.iter().any(|arg| arg == "--preview");
    let software = args.iter().any(|arg| arg == "--software");
    if !preview && args.iter().any(|arg| arg == "--classic") {
        return run_classic_setup();
    }

    let opened = Rc::new(Cell::new(false));
    let result = catch_unwind(AssertUnwindSafe(|| {
        run_wizard(preview, software, Rc::clone(&opened))
    }));
    match result {
        Ok(Ok(())) => Ok(()),
        failure => {
            let error = match failure {
                Ok(Err(error)) => error.to_string(),
                _ => "The setup window encountered a graphics error.".into(),
            };
            if preview || opened.get() {
                return Err(error);
            }
            run_classic_setup().map_err(|fallback| format!("{error}\n\nClassic setup: {fallback}"))
        }
    }
}

fn run_wizard(preview: bool, software: bool, opened: Rc<Cell<bool>>) -> eframe::Result<()> {
    let viewport = egui::ViewportBuilder::default()
        .with_title("Make Audio Shine Setup")
        .with_inner_size([880.0, 530.0])
        .with_resizable(false)
        .with_maximize_button(false)
        .with_decorations(false)
        .with_icon(design::window_icon());
    eframe::run_native(
        "Make Audio Shine Setup",
        crate::windows_graphics::options(viewport, software),
        Box::new(move |cc| {
            design::install_fonts(&cc.egui_ctx);
            let folder = std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join("Programs")
                .join("LetMemeShine");
            opened.set(true);
            Ok(Box::new(Setup::new(
                folder.to_string_lossy().into_owned(),
                preview,
            )))
        }),
    )
}

impl Setup {
    fn new(folder: String, preview: bool) -> Self {
        Self {
            step: 0,
            reached: 0,
            transition: 0,
            folder,
            cable: true,
            install: Install::Idle,
            error: String::new(),
            confirm_exit: false,
            allow_exit: false,
            reduced_motion: false,
            preview,
        }
    }

    fn go_to(&mut self, step: usize) {
        if self.step != step {
            self.step = step;
            self.reached = self.reached.max(step);
            self.transition += 1;
            self.error.clear();
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, p: Palette) {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let (mark, _) = ui.allocate_exact_size(egui::vec2(54.0, 64.0), egui::Sense::hover());
            Icon::Wave.paint(ui, mark.center(), 52.0, p.accent);
            ui.label(
                RichText::new("Make\nAudio\nShine")
                    .size(21.0)
                    .color(p.accent),
            );
        });
        ui.add_space(36.0);
        let editable = !matches!(self.install, Install::Running(_) | Install::Done { .. });
        for (index, label) in STEPS.iter().enumerate() {
            ui.push_id(index, |ui| {
                let active = self.step == index;
                let fade = if self.reduced_motion {
                    if active {
                        1.0
                    } else {
                        0.0
                    }
                } else {
                    ui.ctx()
                        .animate_bool_with_time(ui.id().with("active"), active, 0.23)
                };
                let can_visit = editable && index < 3 && index <= self.reached;
                let (row, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 36.0),
                    egui::Sense::hover(),
                );
                let clicked = if can_visit {
                    design::hit(ui, row, "step", label).clicked()
                } else {
                    false
                };
                let ink = design::mix(p.muted, p.accent, fade);
                let font = design::font(15.0, design::Weight::Regular);
                design::text(
                    ui,
                    row.with_min_x(row.left() + 8.0),
                    egui::Align2::LEFT_CENTER,
                    &(index + 1).to_string(),
                    font.clone(),
                    ink,
                );
                design::text(
                    ui,
                    row.with_min_x(row.left() + 34.0),
                    egui::Align2::LEFT_CENTER,
                    label,
                    font,
                    ink,
                );
                design::line(
                    ui,
                    row.left(),
                    row.right(),
                    row.bottom() - 0.5,
                    design::mix(p.side, p.accent, fade),
                );
                if clicked {
                    self.go_to(index);
                }
            });
            ui.add_space(8.0);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.label(
                RichText::new(format!("Version {VERSION}"))
                    .small()
                    .color(p.muted),
            );
            ui.checkbox(&mut self.reduced_motion, "Reduce motion");
        });
    }

    fn content(&mut self, ui: &mut Ui, p: Palette) {
        match self.step {
            0 => {
                heading(ui, "Welcome to\nMake Audio Shine");
                ui.label("Play sounds and tracks with global hotkeys and send clips to voice chat through VB-Cable.");
                ui.add_space(22.0);
                ui.separator();
                ui.label("Windows 10 or 11 (64-bit)");
            }
            1 => {
                heading(ui, "Choose what to install");
                component(ui, p, |ui| {
                    ui.label(RichText::new("Make Audio Shine").strong());
                    ui.label(
                        RichText::new("Required · Soundboard and Start menu shortcut")
                            .size(13.0)
                            .color(p.muted),
                    );
                });
                ui.add_space(10.0);
                component(ui, p, |ui| {
                    ui.checkbox(&mut self.cable, "Set up VB-Cable for voice chat");
                    if self.cable {
                        ui.label(RichText::new("Setup checks for VB-Cable and links to the official download if needed.").size(13.0).color(p.muted));
                    }
                });
            }
            2 => {
                heading(ui, "Choose an install folder");
                ui.label("The default folder also supports upgrades from previous versions.");
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - 94.0).max(100.0);
                    ui.add_sized(
                        [width, 34.0],
                        egui::TextEdit::singleline(&mut self.folder)
                            .hint_text(r"C:\Apps\Make Audio Shine")
                            .desired_width(width),
                    );
                    if ui
                        .add_sized([86.0, 34.0], egui::Button::new("Browse…"))
                        .clicked()
                    {
                        let picker =
                            rfd::FileDialog::new().set_title("Choose an installation folder");
                        if let Some(path) = picker.pick_folder() {
                            self.folder = path.to_string_lossy().into_owned();
                            self.error.clear();
                        }
                    }
                });
                if !self.error.is_empty() {
                    ui.label(RichText::new(&self.error).color(Color32::LIGHT_RED));
                }
            }
            _ => match &self.install {
                Install::Running(_) => {
                    heading(ui, "Installing Make Audio Shine");
                    ui.label("Setup is copying the application and creating its shortcuts.");
                    if !self.reduced_motion {
                        ui.spinner();
                    }
                }
                Install::Done { cable_ready } => {
                    heading(
                        ui,
                        if self.preview {
                            "Setup preview complete"
                        } else {
                            "Make Audio Shine is ready"
                        },
                    );
                    ui.label(RichText::new(&self.folder).small().color(p.muted));
                    ui.add_space(20.0);
                    if self.cable {
                        component(ui, p, |ui| {
                            if !cable_ready {
                                ui.label("VB-Cable is needed for voice chat. After installing it, restart Windows if prompted.");
                                ui.hyperlink_to("Download VB-Cable from VB-Audio", CABLE_URL);
                                ui.add_space(6.0);
                            }
                            ui.label(CABLE_GUIDANCE);
                        });
                    }
                }
                Install::Failed(error) => {
                    heading(ui, "Setup could not finish");
                    ui.label(error);
                }
                Install::Idle => {}
            },
        }
    }

    fn start_install(&mut self, ctx: &egui::Context) {
        self.folder = self.folder.trim().to_owned();
        if let Err(error) = validate_folder(&self.folder) {
            self.error = error;
            return;
        }
        if self.preview {
            self.install = Install::Done { cable_ready: false };
            self.go_to(3);
            return;
        }
        let folder = self.folder.clone();
        let cable = self.cable;
        let ctx = ctx.clone();
        let (sender, receiver) = mpsc::channel();
        match thread::Builder::new()
            .name("installer".into())
            .spawn(move || {
                let _ = sender.send(install(&folder, cable));
                ctx.request_repaint();
            }) {
            Ok(_) => self.install = Install::Running(receiver),
            Err(error) => self.install = Install::Failed(error.to_string()),
        }
        self.go_to(3);
    }

    fn footer(&mut self, ui: &mut Ui, p: Palette) {
        let line = ui.available_rect_before_wrap();
        design::line(ui, line.left(), line.right(), line.top(), p.line);
        ui.add_space(12.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (label, enabled) = match &self.install {
                Install::Running(_) => ("Installing…", false),
                Install::Done { .. } => ("Finish", true),
                Install::Failed(_) => ("Back", true),
                Install::Idle if self.step == 2 => ("Install", true),
                Install::Idle => ("Next", true),
            };
            let next = egui::Button::new(RichText::new(label).strong().color(p.bg))
                .fill(p.accent)
                .min_size(egui::vec2(108.0, 36.0));
            if ui.add_enabled(enabled, next).clicked() {
                match &self.install {
                    Install::Failed(_) => {
                        self.install = Install::Idle;
                        self.go_to(2);
                    }
                    Install::Done { .. } => self.close(ui.ctx()),
                    _ if self.step == 2 => self.start_install(ui.ctx()),
                    _ => self.go_to(self.step + 1),
                }
            }
            if matches!(self.install, Install::Idle) {
                if self.step > 0 && footer_button(ui, "Back", p).clicked() {
                    self.go_to(self.step - 1);
                }
                if footer_button(ui, "Cancel", p).clicked() {
                    self.confirm_exit = true;
                }
            }
            if self.preview {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label(RichText::new("Setup preview").small().color(p.muted));
                });
            }
        });
    }

    fn close(&mut self, ctx: &egui::Context) {
        self.allow_exit = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn title_bar(&mut self, ui: &mut Ui, p: Palette) {
        let (bar, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 29.0), egui::Sense::hover());
        let close = bar.with_min_x(bar.right() - 29.0);
        let minimize = close.translate(egui::vec2(-36.0, 0.0));
        let handle = bar.with_max_x(minimize.left() - 6.0);
        if ui
            .interact(handle, ui.id().with("drag-setup"), egui::Sense::drag())
            .drag_started_by(egui::PointerButton::Primary)
        {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        design::text(
            ui,
            handle,
            egui::Align2::LEFT_CENTER,
            "Make Audio Shine Setup",
            egui::FontId::proportional(12.0),
            p.muted,
        );
        if design::tool(ui, minimize, Icon::Minimize, "Minimize", p.bg, p.muted).clicked() {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        if !matches!(self.install, Install::Running(_))
            && design::tool(ui, close, Icon::Close, "Close setup", p.bg, p.muted).clicked()
        {
            if matches!(self.install, Install::Done { .. }) {
                self.close(ui.ctx());
            } else {
                self.confirm_exit = true;
            }
        }
    }
}

impl eframe::App for Setup {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        Palette::new(crate::storage::OCEAN)
            .bg
            .to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let p = Palette::new(crate::storage::OCEAN);
        p.apply(ctx);
        if let Install::Running(receiver) = &self.install {
            match receiver.try_recv() {
                Ok(Ok(cable_ready)) => {
                    self.install = Install::Done { cable_ready };
                    self.transition += 1;
                }
                Ok(Err(error)) => self.install = Install::Failed(error),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.install = Install::Failed("The setup process ended unexpectedly.".into())
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_exit {
            match self.install {
                Install::Running(_) => ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose),
                Install::Done { .. } => {}
                _ => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    self.confirm_exit = true;
                }
            }
        }
        egui::SidePanel::left("steps")
            .exact_width(212.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(p.side)
                    .inner_margin(Margin::same(22))
                    .corner_radius(CornerRadius {
                        ne: 25,
                        se: 25,
                        ..Default::default()
                    }),
            )
            .show(ctx, |ui| self.sidebar(ui, p));
        egui::TopBottomPanel::bottom("wizard-actions")
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(26, 17)),
            )
            .show(ctx, |ui| self.footer(ui, p));
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(29, 22)),
            )
            .show(ctx, |ui| {
                self.title_bar(ui, p);
                ui.add_space(18.0);
                ui.label(RichText::new(STEPS[self.step]).color(p.accent));
                let opacity = if self.reduced_motion {
                    1.0
                } else {
                    let id = egui::Id::new(("wizard-screen", self.transition));
                    let time = ctx.input(|input| input.time);
                    let start = ctx.data_mut(|data| {
                        if let Some(start) = data.get_temp::<f64>(id) {
                            start
                        } else {
                            data.insert_temp(id, time);
                            time
                        }
                    });
                    let fraction = ((time - start) / 0.24).clamp(0.0, 1.0) as f32;
                    if fraction < 1.0 {
                        ctx.request_repaint();
                    }
                    1.0 - (1.0 - fraction).powi(3)
                };
                ui.add_space(11.0 + (1.0 - opacity) * 7.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_opacity(0.35 + opacity * 0.65);
                    self.content(ui, p);
                });
            });
        if self.confirm_exit {
            let modal = egui::Modal::new(egui::Id::new("cancel-setup")).show(ctx, |ui| {
                ui.heading("Cancel setup?");
                ui.label("Your current setup choices will be lost.");
                ui.horizontal(|ui| {
                    if ui.button("Continue setup").clicked() {
                        self.confirm_exit = false;
                    }
                    if ui.button("Exit setup").clicked() {
                        self.close(ctx);
                    }
                });
            });
            if modal.should_close() {
                self.confirm_exit = false;
            }
        }
    }
}

fn heading(ui: &mut Ui, title: &str) {
    ui.label(
        RichText::new(title)
            .size(if ui.available_width() < 430.0 {
                28.0
            } else {
                38.0
            })
            .strong(),
    );
    ui.add_space(10.0);
}

fn component(ui: &mut Ui, p: Palette, content: impl FnOnce(&mut Ui)) {
    ui.add_space(10.0);
    content(ui);
    ui.add_space(12.0);
    let line = ui.available_rect_before_wrap();
    design::line(ui, line.left(), line.right(), line.top(), p.line);
}

fn footer_button(ui: &mut Ui, label: &str, p: Palette) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(p.text))
            .fill(p.side)
            .min_size(egui::vec2(88.0, 36.0)),
    )
}

fn validate_folder(folder: &str) -> Result<(), String> {
    let bytes = folder.as_bytes();
    if bytes.len() < 4
        || !bytes[0].is_ascii_alphabetic()
        || &bytes[1..3] != b":\\"
        || folder[3..].split('\\').any(|part| {
            part.is_empty()
                || part.ends_with(['.', ' '])
                || part
                    .chars()
                    .any(|c| c.is_control() || "<>:\"/|?*".contains(c))
        })
    {
        return Err(r"Enter a folder path such as C:\Apps\Make Audio Shine.".into());
    }
    Ok(())
}

struct TemporaryPayload(PathBuf);
impl TemporaryPayload {
    fn extract() -> io::Result<Self> {
        let directory =
            std::env::temp_dir().join(format!("MakeAudioShine-setup-{}", crate::storage::id()));
        fs::create_dir(&directory)?;
        let payload = Self(directory);
        let mut file: File = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(payload.executable())?;
        file.write_all(PAYLOAD)?;
        Ok(payload)
    }

    fn executable(&self) -> PathBuf {
        self.0.join("install.exe")
    }
}
impl Drop for TemporaryPayload {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.executable());
        let _ = fs::remove_dir(&self.0);
    }
}

fn run_classic_setup() -> Result<(), String> {
    let payload = TemporaryPayload::extract().map_err(|error| error.to_string())?;
    let status = Command::new(payload.executable())
        .status()
        .map_err(|error| error.to_string())?;
    match status.code() {
        Some(0 | 1) => Ok(()), // NSIS uses 1 for user cancellation.
        _ => Err(format!("Windows setup returned {status}.")),
    }
}

fn install(folder: &str, check_cable: bool) -> Result<bool, String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let payload = TemporaryPayload::extract().map_err(|error| error.to_string())?;
    // NSIS requires /D to be the final argument with no surrounding quotes.
    let status = Command::new(payload.executable())
        .arg("/S")
        .raw_arg(format!("/D={folder}"))
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|error| error.to_string())?;
    if !status.success() {
        return Err(format!("Windows setup returned {status}. Close any running copy of Make Audio Shine and try again."));
    }
    let app = Path::new(folder).join("make-audio-shine.exe");
    if !app.is_file() || !Path::new(folder).join("Uninstall.exe").is_file() {
        return Err("Setup could not verify the installed files.".into());
    }
    Ok(check_cable
        && Command::new(app)
            .arg("--check-vb-cable")
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .is_ok_and(|status| status.success()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_wizard_blocks_invalid_path_and_finishes_without_installing() {
        let ctx = egui::Context::default();
        let mut setup = Setup::new("relative".into(), true);
        setup.go_to(1);
        setup.cable = false;
        setup.go_to(2);
        setup.start_install(&ctx);
        assert_eq!(setup.step, 2);
        assert!(!setup.error.is_empty());
        setup.go_to(1);
        assert!(!setup.cable);
        setup.go_to(2);
        setup.folder = r"C:\Apps\Make Audio Shine".into();
        setup.start_install(&ctx);
        assert_eq!(setup.step, 3);
        assert!(matches!(
            setup.install,
            Install::Done { cable_ready: false }
        ));
    }

    #[test]
    fn folder_argument_accepts_spaces_and_rejects_command_line_breaks() {
        assert!(validate_folder(r"C:\Apps\Make Audio Shine").is_ok());
        assert!(validate_folder("C:\\Apps\\\n/S").is_err());
        assert!(validate_folder("C:\\Apps\\\"").is_err());
        assert!(validate_folder(r"C:\Apps\..").is_err());
    }
}
