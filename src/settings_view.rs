use super::*;
use crate::{devices::DeviceList, storage::DeviceChoice};

const TABS: [&str; 5] = ["General", "Interface", "Audio", "Hotkeys", "About"];

fn group(ui: &mut Ui, title: &str, p: Palette) {
    ui.add_space(16.0);
    ui.label(
        egui::RichText::new(title)
            .font(font(14.0, SemiBold))
            .color(p.accent),
    );
}

fn preference<R>(
    ui: &mut Ui,
    label: &str,
    description: &str,
    p: Palette,
    draw_control: impl FnOnce(&mut Ui, Rect) -> R,
) -> R {
    let width = ui.available_width();
    let control_width = (width * 0.44).min(260.0);
    let mut job = egui::text::LayoutJob::simple(
        description.to_owned(),
        font(11.0, Regular),
        p.muted,
        (width - control_width - 20.0).max(0.0),
    );
    job.wrap.max_rows = 3;
    let galley = ui.fonts(|fonts| fonts.layout_job(job));
    let height = (galley.size().y + 31.0).max(58.0);
    let (row, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
    let control = rect(
        row.right() - control_width,
        row.center().y - 16.0,
        control_width,
        32.0,
    );
    let copy = row.with_max_x(control.left() - 20.0);
    let top = row.center().y - (galley.size().y + 19.0) / 2.0;
    text(
        ui,
        copy.with_min_y(top).with_max_y(top + 16.0),
        Align2::LEFT_CENTER,
        label,
        font(13.0, SemiBold),
        p.text,
    );
    ui.painter()
        .galley(pos2(copy.left(), top + 19.0), galley, p.muted);
    line(ui, row.left(), row.right(), row.bottom(), p.line);
    region(ui, label, control, |ui| draw_control(ui, control))
}

fn toggle(ui: &mut Ui, label: &str, description: &str, value: &mut bool, p: Palette) {
    preference(ui, label, description, p, |ui, area| {
        let pill = rect(area.right() - 38.0, area.center().y - 11.0, 38.0, 22.0);
        let response = ui.interact(pill, ui.make_persistent_id("switch"), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *value, label)
        });
        if response.clicked() {
            *value = !*value;
        }
        let fill = if *value { p.accent } else { p.card };
        ui.painter().rect_filled(
            pill,
            11,
            if response.hovered() {
                mix(fill, p.text, 0.14)
            } else {
                fill
            },
        );
        if response.has_focus() {
            ui.painter().rect_stroke(
                pill.expand(2.0),
                12,
                Stroke::new(1.0_f32, p.accent),
                StrokeKind::Outside,
            );
        }
        let x = if *value {
            pill.right() - 11.0
        } else {
            pill.left() + 11.0
        };
        ui.painter().circle_filled(
            pos2(x, pill.center().y),
            7.0,
            if *value { p.accent_ink } else { p.card_ink },
        );
    });
}

fn choices(
    ui: &mut Ui,
    label: &str,
    description: &str,
    value: &mut bool,
    options: [(Icon, &str); 2],
    p: Palette,
) {
    preference(ui, label, description, p, |ui, area| {
        let w = (area.width() - 5.0) / 2.0;
        for (i, (icon, name)) in options.into_iter().enumerate() {
            let item = rect(
                area.left() + i as f32 * (w + 5.0),
                area.top(),
                w,
                area.height(),
            );
            let selected = i == usize::from(*value);
            let response = hit(ui, item, name, name);
            let fill = if selected {
                mix(p.side, p.accent, 0.20)
            } else if response.hovered() {
                p.side
            } else {
                p.bg
            };
            let ink = if selected { p.accent } else { p.text };
            ui.painter().rect(
                item,
                7,
                fill,
                Stroke::new(1.0_f32, if selected { p.accent } else { p.line }),
                StrokeKind::Inside,
            );
            let f = font(11.0, Medium);
            let name_width = ui
                .painter()
                .layout_no_wrap(name.to_owned(), f.clone(), ink)
                .size()
                .x;
            let x = item.center().x - (name_width + 21.0) / 2.0;
            icon.paint(ui, pos2(x + 7.5, item.center().y), 15.0, ink);
            text(
                ui,
                item.with_min_x(x + 21.0),
                Align2::LEFT_CENTER,
                name,
                f,
                ink,
            );
            if response.clicked() {
                *value = i == 1;
            }
        }
    });
}

fn volume(ui: &mut Ui, label: &str, description: &str, value: &mut f32, p: Palette) {
    preference(ui, label, description, p, |ui, area| {
        range(
            ui,
            area.shrink2(vec2(0.0, 7.0)).with_max_x(area.right() - 49.0),
            label,
            value,
            true,
            p,
        );
        text(
            ui,
            area.with_min_x(area.right() - 43.0),
            Align2::RIGHT_CENTER,
            &format!("{:.0}%", *value * 100.0),
            font(12.0, Medium),
            p.muted,
        );
    });
}

fn select_device(
    ui: &mut Ui,
    title: &str,
    description: &str,
    list: &DeviceList,
    selected: &Option<DeviceChoice>,
    disabled_label: Option<&str>,
    p: Palette,
) -> Option<Option<DeviceChoice>> {
    let mut choice = selected.clone();
    let default = disabled_label
        .map(str::to_owned)
        .unwrap_or_else(|| list.default_label());
    let label = if selected.is_none() {
        default.clone()
    } else {
        list.label(selected.as_ref())
    };
    preference(ui, title, description, p, |ui, area| {
        egui::ComboBox::from_id_salt(title)
            .width(area.width() - 8.0)
            .selected_text(&label)
            .truncate()
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut choice, None, &default);
                if let Ok(choices) = &list.choices {
                    for device in choices {
                        ui.selectable_value(&mut choice, Some(device.clone()), device.label());
                    }
                }
            })
            .response
            .on_hover_text(label);
    });
    (choice != *selected).then_some(choice)
}

impl App {
    pub(in crate::app::view) fn settings_view(&mut self, ctx: &egui::Context, p: Palette) {
        let before = serde_json::to_string(&self.settings).ok();
        let screen = ctx.screen_rect();
        let size = vec2(
            (screen.width() * 0.94).min(820.0),
            (screen.height() * 0.88).min(640.0),
        );
        let modal = egui::Modal::new(egui::Id::new("settings-modal"))
            .backdrop_color(Color32::from_rgba_unmultiplied(5, 10, 23, 176))
            .frame(
                egui::Frame::new()
                    .fill(p.bg)
                    .corner_radius(13)
                    .stroke(Stroke::new(1.0_f32, p.line)),
            )
            .show(ctx, |ui| {
                let (area, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let header = rect(
                    area.left() + 28.0,
                    area.top() + 20.0,
                    area.width() - 56.0,
                    34.0,
                );
                text(
                    ui,
                    header,
                    Align2::LEFT_CENTER,
                    "Settings",
                    font(23.0, Bold),
                    p.accent,
                );
                let close = tool(
                    ui,
                    rect(header.right() - 32.0, header.top(), 32.0, 32.0),
                    Icon::Close,
                    "Close settings",
                    p.bg,
                    p.muted,
                )
                .clicked();
                let tabs = rect(
                    area.left() + 24.0,
                    area.top() + 62.0,
                    area.width() - 48.0,
                    43.0,
                );
                line(ui, area.left(), area.right(), tabs.bottom(), p.line);
                let mut x = tabs.left();
                for (index, name) in TABS.into_iter().enumerate() {
                    let f = font(13.0, Medium);
                    let w = ui
                        .painter()
                        .layout_no_wrap(name.to_owned(), f.clone(), p.text)
                        .size()
                        .x
                        + 26.0;
                    let tab = rect(x, tabs.top(), w, tabs.height());
                    let res = hit(ui, tab, name, name);
                    if res.clicked() {
                        self.tab = index;
                    }
                    let active = self.tab == index;
                    text(
                        ui,
                        tab,
                        Align2::CENTER_CENTER,
                        name,
                        f,
                        if active || res.hovered() {
                            p.accent
                        } else {
                            p.muted
                        },
                    );
                    if active {
                        ui.painter()
                            .rect_filled(tab.with_min_y(tab.bottom() - 2.0), 0, p.accent);
                    }
                    x += w + 12.0;
                }
                let page = rect(
                    area.left() + 28.0,
                    tabs.bottom() + 6.0,
                    area.width() - 56.0,
                    area.bottom() - tabs.bottom() - 28.0,
                );
                region(ui, "settings-page", page, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    egui::ScrollArea::vertical()
                        .id_salt(self.tab)
                        .auto_shrink(false)
                        .show(ui, |ui| match self.tab {
                            0 => self.general_settings(ui, p),
                            1 => self.interface_settings(ui, p),
                            2 => self.audio_settings(ui, p),
                            3 => self.hotkey_settings(ui, p),
                            _ => self.about_settings(ui, p),
                        });
                });
                close
            });
        if modal.inner || modal.should_close() {
            self.settings_open = false;
        }
        if serde_json::to_string(&self.settings).ok() != before {
            self.audio.update_volume(&self.settings, self.muted);
            self.prefs_dirty = true;
        }
    }

    fn general_settings(&mut self, ui: &mut Ui, p: Palette) {
        group(ui, "Collections", p);
        toggle(
            ui,
            "Remember last collection",
            "Restore the last opened collection when the app is reopened.",
            &mut self.settings.remember,
            p,
        );
        toggle(
            ui,
            "Stop playback on collection switch",
            "Stop current audio before opening a different collection.",
            &mut self.settings.stop_on_switch,
            p,
        );
        toggle(
            ui,
            "Confirm deletions",
            "Ask before removing an audio entry or collection.",
            &mut self.settings.confirm_delete,
            p,
        );
        group(ui, "Local storage", p);
        let root = self.settings.root.display().to_string();
        preference(ui, "Collection storage", &root, p, |ui, area| {
            let button = area.with_min_x(area.right() - 160.0);
            if action(
                ui,
                button,
                "Choose library folder",
                None,
                p.side,
                p.side_ink,
            )
            .on_hover_text(&root)
            .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .set_directory(&self.settings.root)
                    .pick_folder()
                {
                    self.open_root(path);
                }
            }
        });
    }

    fn interface_settings(&mut self, ui: &mut Ui, p: Palette) {
        group(ui, "Color palette", p);
        ui.add_space(10.0);
        let (row, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 54.0), egui::Sense::hover());
        let w = ((row.width() - 32.0) / 5.0).min(88.0);
        for (i, (name, colors)) in THEMES.into_iter().enumerate() {
            let item = rect(
                row.left() + i as f32 * (w + 8.0),
                row.top(),
                w,
                row.height(),
            );
            let response = hit(ui, item, name, name);
            let edge = if self.settings.colors == colors || response.hovered() {
                p.accent
            } else {
                p.line
            };
            ui.painter()
                .rect_stroke(item, 8, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
            let swatches = rect(item.left() + 8.0, item.top() + 8.0, w - 16.0, 22.0);
            for (j, c) in colors.into_iter().enumerate() {
                let sw = swatches.width() / 4.0;
                ui.painter().rect_filled(
                    rect(
                        swatches.left() + sw * j as f32,
                        swatches.top(),
                        sw,
                        swatches.height(),
                    ),
                    0,
                    color(c),
                );
            }
            text(
                ui,
                item.with_min_y(item.top() + 32.0),
                Align2::CENTER_CENTER,
                name,
                font(11.0, Medium),
                p.text,
            );
            if response.clicked() {
                self.settings.colors = colors;
            }
        }
        ui.add_space(12.0);
        ui.columns(4, |cols| {
            for ((i, name), col) in ["Background", "Sidebar", "Cards", "Accent"]
                .into_iter()
                .enumerate()
                .zip(cols)
            {
                col.label(
                    egui::RichText::new(name)
                        .font(font(11.0, Regular))
                        .color(p.muted),
                );
                col.add_space(5.0);
                col.spacing_mut().interact_size = vec2(col.available_width(), 30.0);
                let rgb = &mut self.settings.colors[i];
                col.color_edit_button_srgb(rgb).on_hover_text(name);
                col.add_space(4.0);
                col.label(
                    egui::RichText::new(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]))
                        .font(font(10.0, Medium))
                        .color(p.muted),
                );
            }
        });
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new("Colors are previewed live and saved locally.")
                .font(font(11.0, Regular))
                .color(p.muted),
        );
        group(ui, "Layout", p);
        choices(
            ui,
            "Section layout",
            "Arrange Sounds and Tracks vertically or side by side.",
            &mut self.settings.split,
            [(Icon::Stacked, "Stacked"), (Icon::Split, "Side by side")],
            p,
        );
        choices(
            ui,
            "Sounds appearance",
            "Choose a shape for sound effects.",
            &mut self.settings.sound_tiles,
            [(Icon::Row, "Horizontal"), (Icon::Tile, "Squares")],
            p,
        );
        choices(
            ui,
            "Tracks appearance",
            "Choose a shape for music and longer audio.",
            &mut self.settings.track_tiles,
            [(Icon::Row, "Horizontal"), (Icon::Tile, "Squares")],
            p,
        );
    }

    fn audio_settings(&mut self, ui: &mut Ui, p: Palette) {
        self.audio_devices(ui, p);
        group(ui, "Volume", p);
        volume(
            ui,
            "Monitor volume",
            "How loudly you hear clips on your monitor output.",
            &mut self.settings.master,
            p,
        );
        volume(
            ui,
            "Mic send volume",
            "How loudly other people hear the clips.",
            &mut self.settings.send_volume,
            p,
        );
        volume(
            ui,
            "Microphone volume",
            "How loudly other people hear your voice.",
            &mut self.settings.mic_volume,
            p,
        );
        toggle(
            ui,
            "Mute microphone during playback",
            "Mute your voice while a sound or track plays and restore it when playback stops.",
            &mut self.settings.mute_mic_during_playback,
            p,
        );
        volume(
            ui,
            "Sounds volume",
            "Relative volume of short sound effects.",
            &mut self.settings.sounds,
            p,
        );
        volume(
            ui,
            "Tracks volume",
            "Relative volume of music and long audio.",
            &mut self.settings.tracks,
            p,
        );
        group(ui, "Playback", p);
        preference(
            ui,
            "Maximum overlapping effects",
            "Limit how many sound effects can play at once.",
            p,
            |ui, _| {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.add(
                        egui::DragValue::new(&mut self.settings.max_voices)
                            .range(1..=64)
                            .speed(0.25),
                    );
                });
            },
        );
        toggle(
            ui,
            "Overlap repeated sound effects",
            "Play a new instance when the same sound is triggered again.",
            &mut self.settings.overlap,
            p,
        );
        toggle(
            ui,
            "Repeat tracks",
            "Restart a track when it reaches the end.",
            &mut self.settings.repeat_tracks,
            p,
        );
    }

    fn audio_devices(&mut self, ui: &mut Ui, p: Palette) {
        group(ui, "Audio devices", p);
        if self.device_lists.is_none() {
            self.refresh_devices();
        }
        let Some((inputs, outputs)) = &self.device_lists else {
            return;
        };
        let mut cables = outputs.clone();
        if let Ok(choices) = &mut cables.choices {
            choices.retain(|device| crate::devices::is_vb_cable_input(&device.name));
        }
        let cable_missing = cables.choices.as_ref().is_ok_and(Vec::is_empty);
        let output = select_device(
            ui,
            "Monitor output",
            "Choose the headphones or speakers where you hear clips.",
            outputs,
            &self.settings.output_device,
            None,
            p,
        );
        let send = select_device(
            ui,
            "VB-Cable",
            "In Discord or another voice app, choose CABLE Output as the microphone.",
            &cables,
            &self.settings.send_device,
            Some(if cable_missing { "Unavailable" } else { "Off" }),
            p,
        );
        let input = select_device(
            ui,
            "Input device",
            "Choose your physical microphone for voice passthrough and level testing.",
            inputs,
            &self.settings.input_device,
            None,
            p,
        );
        for error in [&outputs.choices, &inputs.choices]
            .into_iter()
            .filter_map(|list| list.as_ref().err())
        {
            ui.label(
                egui::RichText::new(error)
                    .font(font(11.0, Regular))
                    .color(p.muted),
            );
        }
        if let Some(output) = output {
            match self.audio.change_output(output.as_ref(), &self.settings) {
                Ok(()) => {
                    self.settings.output_device = output;
                    self.devices_status = "Monitor output updated.".into();
                }
                Err(error) => self.devices_status = error,
            }
        }
        if let Some(send) = send {
            match self.audio.change_send(send.as_ref(), &self.settings) {
                Ok(()) => {
                    self.restore_windows_input();
                    self.settings.vb_cable_disabled = send.is_none();
                    self.settings.send_device = send;
                    self.devices_status = match self.settings.send_device {
                        Some(_) => "Mic send is ready for clip playback.".into(),
                        None => "Mic send is off.".into(),
                    };
                    self.connect_voice_passthrough();
                }
                Err(error) => self.devices_status = error,
            }
        }
        if let Some(input) = input {
            self.input_meter = None;
            self.audio.stop_mic();
            self.settings.input_device = input;
            self.devices_status.clear();
            self.connect_voice_passthrough();
        }
        let active = self.audio.mic_active();
        let relay = preference(
            ui,
            "Voice passthrough",
            "Mix your microphone with the clips sent to the voice app.",
            p,
            |ui, area| {
                let button = area.with_min_x(area.right() - 150.0);
                let label = if active {
                    "Stop sending voice"
                } else {
                    "Send my voice"
                };
                if self.settings.send_device.is_none() {
                    return ui
                        .add_enabled_ui(false, |ui| {
                            action(ui, button, label, None, p.side, p.side_ink)
                        })
                        .inner
                        .on_hover_text("Choose a Mic send device first.")
                        .clicked();
                }
                action(
                    ui,
                    button,
                    label,
                    None,
                    if active { p.accent } else { p.side },
                    if active { p.accent_ink } else { p.side_ink },
                )
                .clicked()
            },
        );
        if relay {
            self.settings.voice_passthrough = !active;
            if active {
                self.audio.stop_mic();
                self.devices_status = "Voice passthrough is off.".into();
            } else {
                self.input_meter = None;
                self.connect_voice_passthrough();
            }
        }
        #[cfg(windows)]
        {
            let previous = self.settings.switch_windows_mic;
            preference(ui, "Use CABLE Output on startup",
                "Make it the Windows default input and restore your previous microphone on exit. Set Discord input to Default.",
                p, |ui, _| {
                    ui.checkbox(&mut self.settings.switch_windows_mic, "Enable");
                });
            if previous != self.settings.switch_windows_mic {
                self.devices_status.clear();
                if self.settings.switch_windows_mic {
                    self.connect_voice_passthrough();
                } else {
                    self.restore_windows_input();
                }
            }
        }
        if self
            .input_meter
            .as_ref()
            .is_some_and(|meter| meter.interrupted())
        {
            self.input_meter = None;
            self.devices_status =
                "Microphone test interrupted. Refresh devices and try again.".into();
        }
        let output_test = preference(
            ui,
            "Output test",
            "Play a quiet test tone on the selected output.",
            p,
            |ui, area| {
                let button = area.with_min_x(area.right() - 126.0);
                action(ui, button, "Play test tone", None, p.side, p.side_ink).clicked()
            },
        );
        if output_test {
            self.devices_status = if self.muted || self.settings.master <= 0.0 {
                "Unmute playback and raise master volume to hear the test tone.".into()
            } else {
                match self.audio.test_output(&self.settings) {
                    Ok(()) => "Playing a test tone on the selected output.".into(),
                    Err(error) => error,
                }
            };
        }
        let testing = self.input_meter.is_some();
        let level = self.input_meter.as_ref().map_or(0.0, |meter| meter.peak());
        let mic_test = preference(
            ui,
            "Microphone test",
            "Speak into the microphone to check its input level.",
            p,
            |ui, area| {
                let button = area.with_min_x(area.right() - 126.0);
                let meter_w = (button.left() - area.left() - 12.0).max(0.0);
                let meter = rect(area.left(), area.center().y - 4.0, meter_w, 8.0);
                ui.painter().rect_filled(meter, 4, p.line);
                if level > 0.0 {
                    ui.painter().rect_filled(
                        meter.with_max_x(meter.left() + meter_w * level),
                        4,
                        p.accent,
                    );
                }
                let label = if testing {
                    "Stop microphone"
                } else {
                    "Test microphone"
                };
                action(
                    ui,
                    button,
                    label,
                    None,
                    if testing { p.accent } else { p.side },
                    if testing { p.accent_ink } else { p.side_ink },
                )
                .clicked()
            },
        );
        if mic_test {
            if testing {
                self.input_meter = None;
                self.devices_status.clear();
            } else {
                match crate::devices::InputMeter::start(self.settings.input_device.as_ref()) {
                    Ok(meter) => {
                        self.input_meter = Some(meter);
                        self.devices_status = "Microphone test is active.".into();
                    }
                    Err(error) => self.devices_status = error,
                }
            }
        }
        ui.add_space(10.0);
        if cable_missing {
            ui.label("VB-Cable is required to send clips to a voice app.");
            ui.hyperlink_to("Get VB-Cable from VB-Audio", "https://vb-audio.com/Cable/");
            ui.label("After installing the driver and restarting Windows, refresh devices.");
        }
        ui.label("You can change your microphone and monitor output here at any time.");
        if ui.button("Refresh devices").clicked() {
            self.devices_status = "Audio devices refreshed.".into();
            self.refresh_devices();
        }
        if !self.devices_status.is_empty() {
            ui.add_space(5.0);
            ui.label(
                egui::RichText::new(&self.devices_status)
                    .font(font(11.0, Regular))
                    .color(p.muted),
            );
        }
        if self.input_meter.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
    }

    fn hotkey_settings(&mut self, ui: &mut Ui, p: Palette) {
        group(ui, "Keyboard controls", p);
        toggle(
            ui,
            "Enable hotkeys",
            "Play audio using the shortcuts assigned to the current collection.",
            &mut self.settings.hotkeys,
            p,
        );
        #[cfg(windows)]
        {
            group(ui, "Background hotkey modifiers", p);
            let modifiers = &mut self.settings.global_hotkey_modifiers;
            ui.horizontal(|ui| {
                ui.checkbox(&mut modifiers.ctrl, "Ctrl");
                ui.checkbox(&mut modifiers.alt, "Alt");
                ui.checkbox(&mut modifiers.shift, "Shift");
            });
            let prefix = modifiers.prefix();
            if prefix.is_empty() {
                ui.label("Select at least one modifier to enable background hotkeys.");
            } else {
                ui.label(format!(
                    "Hold {prefix} and press the clip’s assigned letter or digit."
                ));
            }
            if self.settings.hotkeys && !self.hotkey_status.is_empty() {
                ui.label(&self.hotkey_status);
            }
        }
        self.hotkey_rows(ui, p);
    }

    fn hotkey_rows(&self, ui: &mut Ui, p: Palette) {
        group(ui, "Assigned shortcuts", p);
        ui.label(
            "Right-click a sound or track to assign one letter or digit. Esc stops all audio.",
        );
        for collection in &self.lib.collections {
            if collection.clips.iter().all(|clip| clip.shortcut.is_empty()) {
                continue;
            }
            group(ui, &collection.name, p);
            for clip in collection
                .clips
                .iter()
                .filter(|clip| !clip.shortcut.is_empty())
            {
                ui.label(format!("{}  {}", clip.shortcut, clip.name));
            }
        }
    }

    fn about_settings(&self, ui: &mut Ui, p: Palette) {
        group(ui, "Make Audio Shine", p);
        ui.label(concat!(
            "v",
            env!("CARGO_PKG_VERSION"),
            " · Native Rust / egui / Rodio"
        ));
        group(ui, "Local storage", p);
        ui.label(self.settings.root.display().to_string());
        group(ui, "Third-party assets", p);
        ui.label("Encode Sans Semi Expanded · SIL Open Font License 1.1");
        ui.label("Lucide icons · ISC and MIT");
        ui.label("Full asset notices are included with the project.");
    }
}
