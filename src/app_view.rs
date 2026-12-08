use super::*;
use crate::design::{
    action, button_response, font, hit, line, mix, range, region, text, tool, Icon, Palette,
    Weight::*,
};
use eframe::egui::{self, pos2, vec2, Align, Align2, Rect, Response, Stroke, StrokeKind, Ui};
use std::time::Duration;

#[path = "dialogs.rs"]
mod dialogs;
#[path = "settings_view.rs"]
mod settings;

pub(super) struct ClipDrag {
    collection: String,
    id: String,
    name: String,
    kind: Kind,
    origin: egui::Pos2,
    moved: bool,
}

fn primary_pointer_event(ui: &Ui, pressed: bool) -> Option<egui::Pos2> {
    ui.input(|input| {
        input.events.iter().rev().find_map(|event| match event {
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: down,
                ..
            } if *down == pressed => Some(*pos),
            _ => None,
        })
    })
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(0.0), h.max(0.0)))
}

fn timestamp(duration: Duration) -> String {
    format!("{}:{:02}", duration.as_secs() / 60, duration.as_secs() % 60)
}

fn menu_item(ui: &mut Ui, p: Palette, icon: Icon, label: &str, enabled: bool) -> bool {
    let (area, _) = ui.allocate_exact_size(vec2(190.0, 29.0), egui::Sense::hover());
    ui.add_enabled_ui(enabled, |ui| {
        let response = hit(ui, area, label, label);
        if response.hovered() {
            ui.painter().rect_filled(area, 5, p.card);
        }
        let danger = Color32::from_rgb(255, 181, 181);
        let (ink, tint) = match icon {
            Icon::Delete => (danger, danger),
            _ => (p.side_ink, p.accent),
        };
        Icon::paint(
            icon,
            ui,
            pos2(area.left() + 16.0, area.center().y),
            16.0,
            tint,
        );
        text(
            ui,
            area.with_min_x(area.left() + 31.0),
            Align2::LEFT_CENTER,
            label,
            font(12.0, Regular),
            ink,
        );
        if response.clicked() {
            ui.close_menu();
            true
        } else {
            false
        }
    })
    .inner
}

fn menu_title(ui: &mut Ui, p: Palette, name: &str) {
    let (area, _) = ui.allocate_exact_size(vec2(190.0, 23.0), egui::Sense::hover());
    text(
        ui,
        area.shrink2(vec2(8.0, 0.0)),
        Align2::LEFT_CENTER,
        name,
        font(11.0, Medium),
        p.side_ink,
    );
    line(ui, area.left(), area.right(), area.bottom(), p.line);
}

fn side_button(
    ui: &Ui,
    area: Rect,
    id: &str,
    name: &str,
    icon: Icon,
    selected: bool,
    p: Palette,
) -> Response {
    let res = hit(ui, area, id, name);
    if selected || res.hovered() {
        ui.painter().rect_filled(area, 12, p.card);
    }
    if selected {
        let selected_line = rect(
            area.left() + 1.0,
            area.top() + 6.0,
            3.0,
            area.height() - 12.0,
        );
        ui.painter().rect_filled(selected_line, 2, p.accent);
    }
    icon.paint(
        ui,
        pos2(area.center().x, area.center().y - 10.0),
        23.0,
        p.accent,
    );
    text(
        ui,
        area.shrink2(vec2(4.0, 0.0))
            .with_min_y(area.center().y + 6.0),
        Align2::CENTER_TOP,
        name,
        font(11.0, Regular),
        if selected || res.hovered() {
            p.card_ink
        } else {
            p.side_ink
        },
    );
    res.on_hover_text(name)
}

impl App {
    fn sidebar(&mut self, ui: &mut Ui, area: Rect, p: Palette) {
        let short = area.height() <= 500.0;
        ui.painter().rect_filled(area, 0, p.side);
        ui.painter().vline(
            area.right() - 0.5,
            area.y_range(),
            Stroke::new(1.0_f32, p.line),
        );
        let center = area.center().x;
        let x = area.left() + 10.0;
        let w = area.width() - 20.0;
        let inset = area.top() + if short { 10.0 } else { 24.0 };
        let icon = if short { 28.0 } else { 44.0 };
        Icon::Wave.paint(ui, pos2(center, inset + icon / 2.0), icon, p.accent);
        if !short {
            for (i, title) in ["Make", "Audio", "Shine"].iter().enumerate() {
                text(
                    ui,
                    rect(x, inset + 51.0 + i as f32 * 13.5, w, 16.0),
                    Align2::CENTER_CENTER,
                    title,
                    font(13.0, SemiBold),
                    p.accent,
                );
            }
        }
        let first = inset + if short { 35.0 } else { 105.0 };
        let button_h = if short { 50.0 } else { 59.0 };
        let gap = if short { 6.0 } else { 14.0 };
        line(ui, center - 25.0, center + 25.0, first, p.line);
        if side_button(
            ui,
            rect(x, first + gap, w, button_h),
            "settings",
            "Settings",
            Icon::Settings,
            false,
            p,
        )
        .clicked()
        {
            self.settings_open = true;
        }
        let second = first + gap * 2.0 + button_h;
        line(ui, center - 25.0, center + 25.0, second, p.line);
        let new_top = area.bottom() - if short { 75.0 } else { 93.0 };
        let cs: Vec<_> = self
            .lib
            .collections
            .iter()
            .map(|c| (c.id.clone(), c.name.clone(), c.kind))
            .collect();
        let scroll = rect(x, second + gap, w, new_top - second - 2.0 * gap);
        region(ui, "collections-view", scroll, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            egui::ScrollArea::vertical()
                .id_salt("collections")
                .auto_shrink(false)
                .show_rows(ui, button_h, cs.len(), |ui, rows| {
                    for (id, name, kind) in &cs[rows] {
                        let (row, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), button_h),
                            egui::Sense::hover(),
                        );
                        let icon = match kind {
                            CollectionType::Sounds => Icon::Volume,
                            CollectionType::Tracks => Icon::Music,
                            CollectionType::Both => Icon::Folder,
                        };
                        let res = side_button(ui, row, id, name, icon, *id == self.selected, p);
                        if res.clicked() {
                            self.select(id.clone());
                        }
                        res.context_menu(|ui| {
                            menu_title(ui, p, name);
                            if menu_item(ui, p, Icon::Folder, "Open collection", true) {
                                self.select(id.clone());
                            }
                            if menu_item(ui, p, Icon::Plus, "Add audio", !self.blocked) {
                                self.select(id.clone());
                                self.import_dialog(if *kind == CollectionType::Tracks {
                                    Kind::Track
                                } else {
                                    Kind::Sound
                                });
                            }
                            if menu_item(ui, p, Icon::Edit, "Rename / change type", !self.blocked) {
                                self.dialog = Some(Dialog::Collection {
                                    target: Some(id.clone()),
                                    name: name.clone(),
                                    kind: *kind,
                                });
                            }
                            if menu_item(ui, p, Icon::Delete, "Delete collection", !self.blocked) {
                                if self.settings.confirm_delete {
                                    self.dialog = Some(Dialog::DeleteCollection(id.clone()));
                                } else {
                                    self.remove_collection(id);
                                }
                            }
                        });
                    }
                });
        });
        let add = rect(center - 18.5, new_top, 37.0, 37.0);
        let response = hit(
            ui,
            rect(x, new_top, w, 55.0),
            "new-collection",
            "New collection",
        )
        .on_hover_text("New collection");
        ui.painter().circle_filled(
            add.center(),
            18.5,
            if response.hovered() {
                mix(p.card, p.accent, 0.2)
            } else {
                p.card
            },
        );
        Icon::Plus.paint(ui, add.center(), 21.0, p.accent);
        text(
            ui,
            rect(x, new_top + 42.0, w, 14.0),
            Align2::CENTER_CENTER,
            "New",
            font(11.0, Regular),
            p.side_ink,
        );
        if response.clicked() && !self.blocked {
            self.dialog = Some(Dialog::Collection {
                target: None,
                name: String::new(),
                kind: CollectionType::Both,
            });
        }
        text(
            ui,
            rect(x - 5.0, area.bottom() - 28.0, w + 10.0, 15.0),
            Align2::CENTER_CENTER,
            concat!("v", env!("CARGO_PKG_VERSION"), " · native"),
            font(10.0, Regular),
            p.side_ink,
        );
    }

    fn header(&mut self, ui: &mut Ui, area: Rect, inset: f32, stacked: bool, p: Palette) {
        let content = area.shrink2(vec2(inset, 0.0));
        let controls_y = if stacked {
            area.bottom() - 49.0
        } else {
            area.center().y - 19.5
        };
        let add = rect(content.right() - 128.0, controls_y, 128.0, 39.0);
        let open_width = (area.width() * 0.19).clamp(105.0, 210.0);
        let search_width = ui.ctx().animate_bool_with_time(
            ui.make_persistent_id("expand-search"),
            self.search_open,
            0.18,
        ) * open_width;
        let search = rect(
            add.left() - 9.0 - search_width - 36.0,
            controls_y + 1.5,
            36.0,
            36.0,
        );
        let clicked = tool(ui, search, Icon::Search, "Search", p.bg, p.muted).clicked();
        if clicked {
            self.search_open = !self.search_open;
            if !self.search_open {
                self.search.clear();
            }
        }
        if search_width >= 8.0 {
            let field = rect(
                search.right() + 4.0,
                controls_y + 3.0,
                search_width - 4.0,
                33.0,
            );
            region(ui, "search-field", field, |ui| {
                let id = ui.make_persistent_id("query");
                let r = ui.add_sized(
                    field.size(),
                    egui::TextEdit::singleline(&mut self.search)
                        .id(id)
                        .frame(false)
                        .font(font(14.0, Regular))
                        .margin(vec2(0.0, 7.0))
                        .hint_text("Search…"),
                );
                if self.search_open
                    && self.search.is_empty()
                    && ui.ctx().data(|d| d.get_temp::<bool>(id)) != Some(true)
                {
                    r.request_focus();
                    ui.ctx().data_mut(|d| d.insert_temp(id, true));
                }
                if !self.search_open {
                    r.surrender_focus();
                    ui.ctx().data_mut(|d| d.insert_temp(id, false));
                }
            });
            line(ui, field.left(), field.right(), field.bottom(), p.accent);
        }
        if action(
            ui,
            add,
            "Add audio",
            Some(Icon::Plus),
            p.accent,
            p.accent_ink,
        )
        .clicked()
            && !self.blocked
        {
            if self.current().kind == CollectionType::Both {
                ui.ctx()
                    .memory_mut(|mem| mem.toggle_popup(ui.make_persistent_id("import-kind")));
            } else {
                self.import_dialog(if self.current().kind == CollectionType::Tracks {
                    Kind::Track
                } else {
                    Kind::Sound
                });
            }
        }
        let add_response = ui.interact(
            add,
            ui.make_persistent_id("add-popup-anchor"),
            egui::Sense::hover(),
        );
        egui::popup::popup_below_widget(
            ui,
            ui.make_persistent_id("import-kind"),
            &add_response,
            egui::PopupCloseBehavior::CloseOnClick,
            |ui: &mut Ui| {
                if menu_item(ui, p, Icon::Volume, "Add sounds", true) {
                    self.import_dialog(Kind::Sound);
                }
                if menu_item(ui, p, Icon::Music, "Add tracks", true) {
                    self.import_dialog(Kind::Track);
                }
            },
        );
        let title_right = if stacked {
            content.right()
        } else {
            search.left() - 13.0
        };
        let title_y = if stacked {
            area.top() + 9.0
        } else {
            area.center().y - 19.0
        };
        let title = rect(content.left(), title_y, title_right - content.left(), 38.0);
        let name = &self.current().name;
        let subtitle = format!("Collection · {}", label(self.current().kind));
        let subtitle_font = font(22.0, Regular);
        let name_font = font(26.0, Bold);
        let name_width = ui
            .painter()
            .layout_no_wrap(name.clone(), name_font.clone(), p.accent)
            .size()
            .x;
        let subtitle_width = ui
            .painter()
            .layout_no_wrap(subtitle.clone(), subtitle_font.clone(), p.muted)
            .size()
            .x;
        let subtitle_reserve = (subtitle_width + 10.0).min(title.width() * 0.64);
        let name_width = name_width.min(title.width() - subtitle_reserve);
        text(
            ui,
            title.with_max_x(title.left() + name_width + 1.0),
            Align2::LEFT_CENTER,
            name,
            name_font,
            p.accent,
        );
        text(
            ui,
            title
                .with_min_x(title.left() + name_width + 10.0)
                .translate(vec2(0.0, 1.0)),
            Align2::LEFT_CENTER,
            &subtitle,
            subtitle_font,
            p.muted,
        );
        line(ui, area.left(), area.right(), area.bottom() - 0.5, p.line);
    }

    fn section(&mut self, ui: &mut Ui, area: Rect, kind: Kind, p: Palette) {
        let is_sound = kind == Kind::Sound;
        let tiles = if is_sound {
            self.settings.sound_tiles
        } else {
            self.settings.track_tiles
        };
        let filters = self.search.trim().to_lowercase();
        let clips: Vec<_> = self
            .current()
            .clips
            .iter()
            .filter(|clip| clip.kind == kind && clip.name.to_lowercase().contains(&filters))
            .cloned()
            .collect();
        let head = area.with_max_y(area.top() + 25.0);
        let title = kind_label(kind);
        let heading = font(17.0, SemiBold);
        let title_width = ui
            .painter()
            .layout_no_wrap(title.to_owned(), heading.clone(), p.accent)
            .size()
            .x;
        text(ui, head, Align2::LEFT_CENTER, title, heading, p.accent);
        text(
            ui,
            head.with_min_x(head.left() + title_width + 8.0),
            Align2::LEFT_CENTER,
            &format!("({})", clips.len()),
            font(12.0, Medium),
            p.muted,
        );
        if area.width() > 270.0 {
            let hint = if self.current().kind == CollectionType::Both {
                if is_sound {
                    "Drag a card to Tracks"
                } else {
                    "Drag a card to Sounds"
                }
            } else if is_sound {
                "Click to play · Right-click to edit"
            } else {
                "Music & longer audio"
            };
            text(
                ui,
                head,
                Align2::RIGHT_CENTER,
                hint,
                font(11.0, Regular),
                p.muted,
            );
        }
        let body = area.with_min_y(head.bottom() + 12.0);
        let id = ("clip-grid", self.selected.clone(), title);
        let drag_origin = if self.current().kind == CollectionType::Both
            && !self.settings_open
            && self.dialog.is_none()
        {
            primary_pointer_event(ui, true).filter(|pos| {
                body.contains(*pos) && ui.ctx().layer_id_at(*pos) == Some(ui.layer_id())
            })
        } else {
            None
        };
        region(ui, &id, body, |ui| {
            if clips.is_empty() {
                let empty = rect(body.left(), body.top(), body.width() - 8.0, 63.0);
                let outline = egui::Shape::dashed_line(
                    &[
                        empty.left_top(),
                        empty.right_top(),
                        empty.right_bottom(),
                        empty.left_bottom(),
                        empty.left_top(),
                    ],
                    Stroke::new(1.0_f32, p.line),
                    4.0,
                    3.0,
                );
                ui.painter().extend(outline);
                let message = if filters.is_empty() {
                    "No audio here yet. Use Add audio to import files."
                } else {
                    "No matching audio."
                };
                text(
                    ui,
                    empty.shrink(8.0),
                    Align2::CENTER_CENTER,
                    message,
                    font(12.0, Regular),
                    p.muted,
                );
                return;
            }
            let gap = if tiles { 10.0 } else { 9.0 };
            ui.spacing_mut().item_spacing.y = gap;
            let grid_w = (body.width() - 8.0).max(1.0);
            let min = if tiles { 98.0 } else { 190.0 };
            let columns = ((grid_w + gap) / (min + gap)).floor().max(1.0) as usize;
            let card_w = (grid_w + gap) / columns as f32 - gap;
            let card_h = if tiles { card_w } else { 62.0 };
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(
                ui,
                card_h,
                clips.len().div_ceil(columns),
                |ui, rows| {
                    for row_index in rows {
                        let (row, _) =
                            ui.allocate_exact_size(vec2(grid_w, card_h), egui::Sense::hover());
                        let start = row_index * columns;
                        for (column, clip) in clips[start..(start + columns).min(clips.len())]
                            .iter()
                            .enumerate()
                        {
                            let card = rect(
                                row.left() + column as f32 * (card_w + gap),
                                row.top(),
                                card_w,
                                card_h,
                            );
                            if let Some(origin) = drag_origin
                                .filter(|point| card.intersect(ui.clip_rect()).contains(*point))
                            {
                                self.clip_drag = Some(ClipDrag {
                                    collection: self.selected.clone(),
                                    id: clip.id.clone(),
                                    name: clip.name.clone(),
                                    kind: clip.kind,
                                    origin,
                                    moved: false,
                                });
                            }
                            let response = self.card(ui, card, clip, tiles, p);
                            if response.clicked() {
                                self.play(clip);
                            }
                            response.context_menu(|ui| self.clip_menu(ui, clip, p));
                        }
                    }
                },
            );
        });
    }

    fn card(&mut self, ui: &Ui, area: Rect, clip: &Clip, tiles: bool, p: Palette) -> Response {
        let is_sound = clip.kind == Kind::Sound;
        let active = self.audio.active(&clip.id);
        let track = if !is_sound && self.audio.track_id() == Some(&clip.id) {
            self.audio.track()
        } else {
            None
        };
        let icon = if is_sound {
            Icon::Volume
        } else if track.is_some_and(|(_, paused)| !paused) {
            Icon::Pause
        } else {
            Icon::Music
        };
        let green = Color32::from_rgb(101, 223, 145);
        let can_drag = self.current().kind == CollectionType::Both;
        let sense = if can_drag {
            egui::Sense::click_and_drag()
        } else {
            egui::Sense::click()
        };
        let response = button_response(ui, area, &clip.id, &clip.name, sense);
        let hover = ui.ctx().animate_bool_with_time(
            response.id.with("outline"),
            track.is_some() || response.hovered(),
            0.13,
        );
        ui.painter().rect(
            area,
            10,
            mix(p.card, p.card_ink, hover * 0.05),
            Stroke::new(1.0_f32, p.accent.gamma_multiply(hover)),
            StrokeKind::Inside,
        );
        let secondary = mix(p.card_ink, p.card, 0.20);
        let card_name = font(12.0, SemiBold);
        let (key, key_w) = self.key_badge(ui, area, &clip.shortcut, tiles, p);
        if tiles {
            let center = area.center();
            let icon_y =
                (center.y - 10.0 - if is_sound { 0.0 } else { 8.0 }).max(area.top() + 18.0);
            icon.paint(
                ui,
                pos2(center.x, icon_y),
                32.0,
                if is_sound && active {
                    green
                } else {
                    p.card_ink
                },
            );
            text(
                ui,
                rect(area.left() + 7.0, icon_y + 22.0, area.width() - 14.0, 16.0),
                Align2::CENTER_CENTER,
                &clip.name,
                card_name,
                p.card_ink,
            );
            if !is_sound {
                text(
                    ui,
                    rect(area.left() + 7.0, icon_y + 40.0, area.width() - 14.0, 14.0),
                    Align2::CENTER_CENTER,
                    "Local audio",
                    font(10.0, Regular),
                    secondary,
                );
            }
        } else {
            let cover = rect(area.left() + 9.0, area.center().y - 20.5, 41.0, 41.0);
            ui.painter().rect_filled(cover, 5, p.side);
            icon.paint(
                ui,
                cover.center(),
                23.0,
                if is_sound && active {
                    green
                } else {
                    p.side_ink
                },
            );
            let duration = if is_sound {
                None
            } else {
                let root = &self.settings.root;
                *self.durations.entry(clip.file.clone()).or_insert_with(|| {
                    storage::clip_path(root, clip)
                        .ok()
                        .and_then(|path| Audio::probe(&path).ok().flatten())
                })
            };
            let info_right = key.left() - if key_w > 0.0 { 9.0 } else { 0.0 };
            let duration_width = if duration.is_some() { 38.0 } else { 0.0 };
            if let Some(duration) = duration {
                text(
                    ui,
                    rect(info_right - 31.0, area.top(), 31.0, area.height()),
                    Align2::RIGHT_CENTER,
                    &timestamp(duration),
                    font(10.0, Regular),
                    secondary,
                );
            }
            let info = rect(
                cover.right() + 10.0,
                area.top(),
                info_right - duration_width - cover.right() - 10.0,
                area.height(),
            );
            if is_sound {
                text(
                    ui,
                    info,
                    Align2::LEFT_CENTER,
                    &clip.name,
                    card_name,
                    p.card_ink,
                );
            } else {
                text(
                    ui,
                    info.with_max_y(info.center().y),
                    Align2::LEFT_BOTTOM,
                    &clip.name,
                    card_name,
                    p.card_ink,
                );
                text(
                    ui,
                    info.with_min_y(info.center().y + 3.0),
                    Align2::LEFT_TOP,
                    "Local audio",
                    font(10.0, Regular),
                    secondary,
                );
            }
        }
        if let Some((pos, _)) = track {
            if let Some(d) = self.audio.track_duration() {
                let fraction = (pos.as_secs_f32() / d.as_secs_f32().max(0.01)).clamp(0.0, 1.0);
                ui.painter().rect_filled(
                    rect(
                        area.left() + 2.0,
                        area.bottom() - 4.0,
                        (area.width() - 4.0) * fraction,
                        3.0,
                    ),
                    2,
                    p.accent,
                );
            }
        }
        response.on_hover_text(&clip.name)
    }

    fn key_badge(
        &self,
        ui: &Ui,
        area: Rect,
        shortcut: &str,
        tiles: bool,
        p: Palette,
    ) -> (Rect, f32) {
        let key_font = font(10.0, Medium);
        let key_w = if shortcut.is_empty() {
            0.0
        } else {
            (ui.painter()
                .layout_no_wrap(shortcut.to_owned(), key_font.clone(), p.side_ink)
                .size()
                .x
                + 10.0)
                .min(35.0)
        };
        let key = rect(
            area.right() - key_w - if tiles { 6.0 } else { 9.0 },
            if tiles {
                area.top() + 6.0
            } else {
                area.center().y - 9.0
            },
            key_w,
            18.0,
        );
        if key_w > 0.0 {
            ui.painter().rect_filled(key, 4, p.side);
            text(
                ui,
                key.shrink2(vec2(2.0, 0.0)),
                Align2::CENTER_CENTER,
                shortcut,
                key_font,
                p.side_ink,
            );
        }
        (key, key_w)
    }

    fn clip_menu(&mut self, ui: &mut Ui, clip: &Clip, p: Palette) {
        menu_title(ui, p, &clip.name);
        let play_label = if clip.kind == Kind::Sound {
            "Play sound"
        } else {
            "Play / pause track"
        };
        if menu_item(ui, p, Icon::Play, play_label, true) {
            self.play(clip);
        }
        if menu_item(ui, p, Icon::Stop, "Stop audio", self.audio.active(&clip.id)) {
            self.audio.stop(&clip.id);
        }
        if menu_item(ui, p, Icon::Edit, "Edit / shortcut", true) {
            self.dialog = Some(Dialog::Clip(clip.clone()));
        }
        if self.current().kind == CollectionType::Both {
            let (kind, icon, label) = match clip.kind {
                Kind::Sound => (Kind::Track, Icon::Music, "Move to Tracks"),
                Kind::Track => (Kind::Sound, Icon::Volume, "Move to Sounds"),
            };
            if menu_item(ui, p, icon, label, true) {
                self.change_clip_kind(&clip.id, kind);
            }
        }
        let destinations = self
            .lib
            .collections
            .iter()
            .any(|c| c.id != self.selected && c.kind.accepts(clip.kind));
        if menu_item(ui, p, Icon::Move, "Move to collection", destinations) {
            self.dialog = Some(Dialog::Move(clip.clone()));
        }
        if menu_item(ui, p, Icon::Plus, "Duplicate", true) {
            let mut copy = clip.clone();
            copy.id = storage::id();
            copy.name.push_str(" (copy)");
            copy.shortcut.clear();
            self.current_mut().clips.push(copy);
            self.dirty = true;
        }
        let clips = &self.current().clips;
        if let Some(index) = clips.iter().position(|v| v.id == clip.id) {
            for (target, icon, name) in [
                (index.checked_sub(1), Icon::Up, "Move up"),
                (
                    (index + 1 < clips.len()).then_some(index + 1),
                    Icon::Down,
                    "Move down",
                ),
            ] {
                if menu_item(ui, p, icon, name, target.is_some()) {
                    if let Some(target) = target {
                        self.current_mut().clips.swap(index, target);
                        self.dirty = true;
                    }
                }
            }
        }
        if menu_item(ui, p, Icon::Delete, "Delete", true) {
            if self.settings.confirm_delete {
                self.dialog = Some(Dialog::DeleteClip(clip.id.clone()));
            } else {
                self.remove_clip(&clip.id);
            }
        }
    }

    fn find_clip(&self, id: &str) -> Option<Clip> {
        self.lib
            .collections
            .iter()
            .flat_map(|c| &c.clips)
            .find(|clip| clip.id == id)
            .cloned()
    }

    fn footer(&mut self, ui: &mut Ui, area: Rect, p: Palette) {
        ui.painter().rect_filled(area, 0, p.side);
        line(ui, area.left(), area.right(), area.top() + 0.5, p.line);
        let xpad = if area.width() < 746.0 { 16.0 } else { 28.0 };
        let row = area.shrink2(vec2(xpad, 0.0));
        let y = row.center().y;
        let transport_w = (row.width() * 0.39).clamp(174.0, 420.0);
        let transport = Rect::from_center_size(row.center(), vec2(transport_w, row.height()));
        let cover = rect(row.left(), y - 21.5, 43.0, 43.0);
        let track = self.audio.track();
        let latest_sound = self.audio.latest_sound();
        let name = if track.is_some() {
            self.audio.track_name().unwrap_or("Track")
        } else {
            latest_sound.unwrap_or("Nothing playing")
        };
        let status = match track {
            Some((_, true)) => "Paused",
            Some(_) => "Playing track",
            None if latest_sound.is_some() => "Playing sound",
            None => "Ready to play",
        };
        let details = rect(
            cover.right() + 10.0,
            y - 19.0,
            transport.left() - cover.right() - 23.0,
            38.0,
        );
        ui.painter().rect_filled(cover, 5, p.card);
        Icon::Wave.paint(ui, cover.center(), 23.0, p.card_ink);
        text(
            ui,
            details.with_max_y(y + 1.0),
            Align2::LEFT_CENTER,
            name,
            font(12.0, Bold),
            p.side_ink,
        );
        text(
            ui,
            details.with_min_y(y + 2.0),
            Align2::LEFT_CENTER,
            status,
            font(10.0, Regular),
            mix(p.side_ink, p.side, 0.23),
        );

        let cx = transport.center().x;
        let control_y = y - 25.0;
        let control_ink = mix(p.side_ink, p.side, 0.23);
        if tool(
            ui,
            rect(cx - 51.0, control_y + 3.0, 26.0, 26.0),
            Icon::Stop,
            "Stop all",
            p.side,
            control_ink,
        )
        .clicked()
        {
            self.audio.stop_all();
        }
        let playing = track.is_some_and(|(_, paused)| !paused);
        if tool(
            ui,
            rect(cx - 16.0, control_y, 32.0, 32.0),
            if playing { Icon::Pause } else { Icon::Play },
            if playing { "Pause track" } else { "Play audio" },
            p.accent,
            p.accent_ink,
        )
        .clicked()
        {
            if track.is_some() {
                self.audio.toggle_track(&self.settings);
            } else if let Some(clip) = self
                .last_clip
                .as_deref()
                .and_then(|id| self.find_clip(id))
                .or_else(|| self.current().clips.first().cloned())
            {
                self.play(&clip);
            }
        }
        let repeat_color = if self.settings.repeat_tracks {
            p.accent
        } else {
            control_ink
        };
        if tool(
            ui,
            rect(cx + 25.0, control_y + 3.0, 26.0, 26.0),
            Icon::Repeat,
            "Repeat tracks",
            p.side,
            repeat_color,
        )
        .clicked()
        {
            self.settings.repeat_tracks = !self.settings.repeat_tracks;
            self.prefs_dirty = true;
        }

        let (position, _) = track.unwrap_or_default();
        let total = track.and(self.audio.track_duration()).unwrap_or_default();
        let seekable = total > Duration::ZERO;
        let seek_id = ui.make_persistent_id("seek-preview");
        let preview = ui.ctx().data(|d| d.get_temp::<f32>(seek_id));
        let mut fraction = preview.unwrap_or_else(|| {
            (position.as_secs_f32() / total.as_secs_f32().max(0.01)).clamp(0.0, 1.0)
        });
        let progress = rect(transport.left(), control_y + 37.0, transport.width(), 16.0);
        let seek = range(
            ui,
            progress.shrink2(vec2(38.0, 0.0)),
            "Playback position",
            &mut fraction,
            seekable,
            p,
        );
        if seek.dragged() && seek.changed() {
            ui.ctx().data_mut(|d| d.insert_temp(seek_id, fraction));
        }
        if seekable
            && (seek.drag_stopped()
                || seek.clicked()
                || (seek.changed() && !seek.is_pointer_button_down_on()))
        {
            if let Err(error) = self.audio.seek(total.mul_f32(fraction)) {
                self.status = error;
            }
        }
        if !seek.is_pointer_button_down_on() || !seekable {
            ui.ctx().data_mut(|d| d.remove::<f32>(seek_id));
        }
        let displayed_position = if seek.is_pointer_button_down_on() {
            total.mul_f32(fraction)
        } else {
            position
        };
        text(
            ui,
            progress.with_max_x(progress.left() + 31.0),
            Align2::RIGHT_CENTER,
            &timestamp(displayed_position),
            font(10.0, Regular),
            control_ink,
        );
        text(
            ui,
            progress.with_min_x(progress.right() - 31.0),
            Align2::LEFT_CENTER,
            &timestamp(total),
            font(10.0, Regular),
            control_ink,
        );

        let vol_w = (row.right() - transport.right() - 116.0).clamp(32.0, 110.0);
        let vol_x = row.right() - vol_w - 35.0;
        let monitor_y = y - 22.0;
        let send_y = y;
        let mic_y = y + 22.0;
        if tool(
            ui,
            rect(vol_x - 77.0, monitor_y - 10.0, 20.0, 20.0),
            if self.muted { Icon::Mute } else { Icon::Volume },
            if self.muted {
                "Unmute monitor"
            } else {
                "Mute monitor"
            },
            p.side,
            control_ink,
        )
        .clicked()
        {
            self.muted = !self.muted;
            self.audio.update_volume(&self.settings, self.muted);
        }
        if range(
            ui,
            rect(vol_x, monitor_y - 9.0, vol_w, 18.0),
            "Monitor volume",
            &mut self.settings.master,
            true,
            p,
        )
        .changed()
        {
            self.muted = false;
            self.audio.update_volume(&self.settings, false);
            self.prefs_dirty = true;
        }
        let mic_route = self.settings.send_device.is_some();
        if tool(
            ui,
            rect(vol_x - 77.0, send_y - 10.0, 20.0, 20.0),
            if mic_route { Icon::Mic } else { Icon::MicOff },
            "Mic send settings",
            p.side,
            if mic_route { p.accent } else { control_ink },
        )
        .clicked()
        {
            self.settings_open = true;
            self.tab = 2;
        }
        if range(
            ui,
            rect(vol_x, send_y - 9.0, vol_w, 18.0),
            "Mic send clip volume",
            &mut self.settings.send_volume,
            true,
            p,
        )
        .changed()
        {
            self.audio.update_volume(&self.settings, self.muted);
            self.prefs_dirty = true;
        }
        let mic_active = self.audio.mic_active();
        let auto_muted = mic_active && self.audio.mic_muted_for_playback(&self.settings);
        let mic_live =
            mic_active && !self.settings.mic_muted && !auto_muted && self.settings.mic_volume > 0.0;
        let mic_hint = if !mic_active {
            "Set up microphone"
        } else if self.settings.mic_muted {
            "Unmute microphone"
        } else if auto_muted {
            "Microphone auto-muted. Click to keep it muted."
        } else {
            "Mute microphone"
        };
        let mic_light =
            ui.ctx()
                .animate_bool_with_time(ui.make_persistent_id("mic-live"), mic_live, 0.16);
        if tool(
            ui,
            rect(vol_x - 77.0, mic_y - 10.0, 20.0, 20.0),
            if mic_live { Icon::Mic } else { Icon::MicOff },
            mic_hint,
            p.side,
            mix(control_ink, p.accent, mic_light),
        )
        .clicked()
        {
            if mic_active {
                self.settings.mic_muted = !self.settings.mic_muted;
                self.audio.update_mic_level(&self.settings);
                self.prefs_dirty = true;
            } else {
                self.settings_open = true;
                self.tab = 2;
            }
        }
        if range(
            ui,
            rect(vol_x, mic_y - 9.0, vol_w, 18.0),
            "Microphone volume",
            &mut self.settings.mic_volume,
            true,
            p,
        )
        .changed()
        {
            self.audio.update_mic_level(&self.settings);
            self.prefs_dirty = true;
        }
        let monitor_volume = if self.muted {
            0.0
        } else {
            self.settings.master
        };
        for (center, label, volume) in [
            (monitor_y, "Monitor", monitor_volume),
            (send_y, "Mic send", self.settings.send_volume),
            (mic_y, "Voice", self.settings.mic_volume),
        ] {
            text(
                ui,
                rect(vol_x - 53.0, center - 10.0, 48.0, 20.0),
                Align2::LEFT_CENTER,
                label,
                font(10.0, Medium),
                control_ink,
            );
            text(
                ui,
                rect(row.right() - 32.0, center - 10.0, 32.0, 20.0),
                Align2::RIGHT_CENTER,
                &format!("{:.0}%", volume * 100.0),
                font(11.0, Medium),
                control_ink,
            );
        }
    }

    fn board(&mut self, ui: &mut Ui, p: Palette) {
        let area = ui.max_rect();
        let side = area.with_max_x(area.left() + 104.0);
        let main = area.with_min_x(side.right());
        let short = area.height() <= 500.0;
        let stacked_header = main.width() <= 746.0 && !short;
        let header_height = if short {
            60.0
        } else if stacked_header {
            98.0
        } else {
            87.0
        };
        let footer_height = if short { 62.0 } else { 82.0 };
        let inset = if main.width() <= 746.0 { 20.0 } else { 32.0 };
        let titlebar = main.with_max_y(main.top() + 28.0);
        let header = main
            .with_min_y(titlebar.bottom())
            .with_max_y(titlebar.bottom() + header_height);
        let footer = main.with_min_y(main.bottom() - footer_height);
        let body = rect(
            main.left() + inset,
            header.bottom() + if short { 10.0 } else { 23.0 },
            main.width() - 2.0 * inset,
            footer.top() - header.bottom() - if short { 20.0 } else { 43.0 },
        );
        region(ui, "sidebar", side, |ui| self.sidebar(ui, side, p));
        region(ui, "titlebar", titlebar, |ui| {
            crate::window::title_controls(ui, titlebar, p)
        });
        region(ui, "header", header, |ui| {
            self.header(ui, header, inset, stacked_header, p)
        });
        region(ui, "footer", footer, |ui| self.footer(ui, footer, p));
        if self.blocked {
            text(
                ui,
                body.with_max_y(body.top() + 30.0),
                Align2::LEFT_CENTER,
                "Storage could not be loaded. Choose a library folder in Settings.",
                font(13.0, Medium),
                p.accent,
            );
        } else {
            match self.current().kind {
                CollectionType::Sounds => self.section(ui, body, Kind::Sound, p),
                CollectionType::Tracks => self.section(ui, body, Kind::Track, p),
                CollectionType::Both => {
                    let (sounds, tracks) = if self.settings.split && area.width() > 650.0 {
                        (
                            body.with_max_x(body.center().x - 10.0),
                            body.with_min_x(body.center().x + 10.0),
                        )
                    } else {
                        (
                            body.with_max_y(body.center().y - 10.0),
                            body.with_min_y(body.center().y + 10.0),
                        )
                    };
                    self.section(ui, sounds, Kind::Sound, p);
                    self.section(ui, tracks, Kind::Track, p);
                    self.clip_drop(ui, sounds, tracks, p);
                }
            }
        }
        if !self.status.is_empty() {
            let toast = rect(main.right() - 352.0, footer.top() - 60.0, 330.0, 46.0);
            ui.painter().rect(
                toast,
                9,
                p.side,
                Stroke::new(1.0_f32, p.accent),
                StrokeKind::Inside,
            );
            let mut job = egui::text::LayoutJob::simple(
                self.status.clone(),
                font(12.0, Regular),
                p.side_ink,
                toast.width() - 24.0,
            );
            job.wrap.max_rows = 2;
            let galley = ui.fonts(|fonts| fonts.layout_job(job));
            ui.painter().galley(
                pos2(
                    toast.left() + 12.0,
                    toast.center().y - galley.size().y / 2.0,
                ),
                galley,
                p.side_ink,
            );
            if hit(ui, toast, "dismiss-status", "Dismiss message")
                .on_hover_text("Dismiss message")
                .clicked()
            {
                self.status.clear();
            }
        }
        crate::window::resize_edges(ui, area);
    }

    fn clip_drop(&mut self, ui: &Ui, sounds: Rect, tracks: Rect, p: Palette) {
        let Some(mut drag) = self.clip_drag.take() else {
            return;
        };
        if self.settings_open || self.dialog.is_some() || drag.collection != self.selected {
            return;
        }
        let (target, kind) = match drag.kind {
            Kind::Sound => (tracks, Kind::Track),
            Kind::Track => (sounds, Kind::Sound),
        };
        // Use event coordinates so a fast press and release can share one egui frame.
        let released = primary_pointer_event(ui, false);
        let pointer = released.or_else(|| ui.input(|input| input.pointer.interact_pos()));
        let Some(pointer) = pointer else {
            return;
        };
        drag.moved |= drag.origin.distance(pointer) >= 6.0;
        let over_target =
            target.contains(pointer) && ui.ctx().layer_id_at(pointer) == Some(ui.layer_id());
        if released.is_some() {
            if drag.moved && over_target {
                self.change_clip_kind(&drag.id, kind);
                ui.ctx().request_repaint();
            }
            return;
        }
        if !ui.input(|input| input.pointer.primary_down()) {
            return;
        }
        if !drag.moved {
            self.clip_drag = Some(drag);
            return;
        }
        let color = if over_target {
            p.accent
        } else {
            mix(p.line, p.accent, 0.62)
        };
        ui.painter().rect_stroke(
            target.expand(4.0),
            10,
            Stroke::new(1.5_f32, color),
            StrokeKind::Inside,
        );
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("clip-drag-preview"),
        ));
        let label = if over_target {
            format!("Move {} to {}", drag.name, kind_label(kind))
        } else {
            drag.name.clone()
        };
        let mut job =
            egui::text::LayoutJob::simple_singleline(label, font(12.0, SemiBold), p.side_ink);
        job.wrap.max_width = 210.0;
        job.wrap.max_rows = 1;
        let galley = ui.fonts(|fonts| fonts.layout_job(job));
        let size = galley.size() + vec2(20.0, 12.0);
        let max = ui.ctx().screen_rect().max - size - vec2(2.0, 2.0);
        let tag = Rect::from_min_size((pointer + vec2(14.0, 15.0)).min(max), size);
        painter.rect(
            tag,
            8,
            p.side,
            Stroke::new(1.0_f32, color),
            StrokeKind::Inside,
        );
        painter.galley(tag.min + vec2(10.0, 6.0), galley, p.side_ink);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        self.clip_drag = Some(drag);
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.settings_open || self.dialog.is_some() {
            return;
        }
        if self.clip_drag.is_some()
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.clip_drag = None;
            return;
        }
        if self.search_open
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.search_open = false;
            self.search.clear();
            return;
        }
        if !self.settings.hotkeys || ctx.wants_keyboard_input() {
            return;
        }
        let keys = ctx.input(|input| {
            input
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } if !modifiers.ctrl && !modifiers.alt && !modifiers.command => Some(*key),
                    _ => None,
                })
                .collect::<Vec<_>>()
        });
        for key in keys {
            if key == egui::Key::Escape {
                self.audio.stop_all();
                continue;
            }
            let name = format!("{key:?}");
            let key = name.strip_prefix("Num").unwrap_or(&name);
            self.play_shortcut(key);
        }
    }

    fn play_shortcut(&mut self, key: &str) {
        if let Some(clip) = self
            .current()
            .clips
            .iter()
            .find(|c| c.shortcut == key)
            .cloned()
        {
            self.play(&clip);
        }
    }

    #[cfg(windows)]
    fn handle_global_hotkeys(&mut self, ctx: &egui::Context) {
        use crate::global_hotkeys::{Binding, Event};
        let Some(hotkeys) = self.global_hotkeys.as_ref() else {
            return;
        };
        let mut keys = std::collections::BTreeSet::new();
        if self.settings.hotkeys {
            keys.extend(self.current().clips.iter().filter_map(|clip| {
                Binding::new(&clip.shortcut, self.settings.global_hotkey_modifiers)
            }));
        }
        let mut pressed = Vec::new();
        for event in hotkeys.events() {
            match event {
                Event::Pressed(key) if keys.contains(&key) => pressed.push(key),
                Event::Pressed(_) => {}
                Event::Registration {
                    requested,
                    unavailable,
                } if requested == keys => {
                    self.hotkey_status = if unavailable.is_empty() {
                        String::new()
                    } else {
                        let labels = unavailable
                            .into_iter()
                            .map(Binding::label)
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!("Windows could not register: {labels}. Another app may be using these shortcuts.")
                    };
                }
                Event::Registration { .. } => {}
            }
        }
        if keys != self.registered_shortcuts {
            self.hotkey_status.clear();
            hotkeys.register(keys.clone());
            self.registered_shortcuts = keys;
        }
        let editing = ctx.input(|input| input.focused)
            && (self.settings_open || self.dialog.is_some() || ctx.wants_keyboard_input());
        if !editing {
            for key in pressed {
                let mut text = [0; 4];
                self.play_shortcut(char::from(key.key).encode_utf8(&mut text));
            }
        }
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.restore_windows_input();
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let p = Palette::new(self.settings.colors);
        p.apply(ctx);
        if let Some(error) = self.audio.device_error() {
            self.status = error.clone();
            if self.settings_open {
                self.devices_status = error;
            }
        }
        let finished = self.audio.cleanup();
        if self.settings.repeat_tracks {
            if let Some(clip) = finished.as_deref().and_then(|id| self.find_clip(id)) {
                self.play(&clip);
            }
        }
        self.shortcuts(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg))
            .show(ctx, |ui| self.board(ui, p));
        if self.settings_open {
            self.settings_view(ctx, p);
        }
        if !self.settings_open || self.tab != 2 {
            self.input_meter = None;
            self.device_lists = None;
            self.devices_status.clear();
        }
        self.dialog_ui(ctx, p);
        let can_drop = !self.blocked && !self.settings_open && self.dialog.is_none();
        if can_drop && ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop-overlay"),
            ));
            let area = ctx.screen_rect().shrink(10.0);
            painter.rect(
                area,
                18,
                p.bg.gamma_multiply(0.93),
                Stroke::new(2.0_f32, p.accent),
                StrokeKind::Inside,
            );
            painter.text(
                area.center(),
                Align2::CENTER_CENTER,
                "Drop audio to import",
                font(22.0, SemiBold),
                p.accent,
            );
        }
        if can_drop {
            let drops = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect::<Vec<_>>()
            });
            if !drops.is_empty() {
                let kind = if self.current().kind == CollectionType::Tracks {
                    Kind::Track
                } else {
                    Kind::Sound
                };
                self.import_paths(drops, kind);
            }
        }
        self.audio.update_mic_level(&self.settings);
        #[cfg(windows)]
        self.handle_global_hotkeys(ctx);
        self.save();
        if self.audio.busy() {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }
}
