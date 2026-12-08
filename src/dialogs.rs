use super::*;

impl App {
    pub(in crate::app) fn dialog_ui(&mut self, ctx: &egui::Context, p: Palette) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let (title, submit) = match &dialog {
            Dialog::Collection { target: None, .. } => ("New collection", "Create"),
            Dialog::Collection { .. } => ("Edit collection", "Save"),
            Dialog::Clip(_) => ("Edit audio", "Save"),
            Dialog::Move(_) => ("Move audio", "Move"),
            Dialog::DeleteCollection(_) => ("Delete collection?", "Delete"),
            Dialog::DeleteClip(_) => ("Delete audio?", "Delete"),
        };
        let id = egui::Id::new(("library-dialog", title));
        let modal = egui::Modal::new(id)
            .backdrop_color(Color32::from_rgba_unmultiplied(5, 10, 23, 176))
            .frame(egui::Frame::new().fill(p.side).stroke(Stroke::new(1.0_f32, p.card))
                .corner_radius(16).inner_margin(24))
            .show(ctx, |ui| {
                ui.set_width(372.0);
                ui.label(egui::RichText::new(title).font(font(17.0, SemiBold)).color(p.accent));
                ui.add_space(12.0);
                let mut valid = true;
                let mut destination = None;
                match &mut dialog {
                    Dialog::Collection { name, kind, .. } => {
                        field_label(ui, "Collection name", p);
                        ui.add(egui::TextEdit::singleline(name).hint_text("e.g. Favorites").desired_width(f32::INFINITY));
                        field_label(ui, "Collection type", p);
                        egui::ComboBox::from_id_salt("collection-type").width(ui.available_width())
                            .selected_text(label(*kind)).show_ui(ui, |ui| {
                                for choice in [CollectionType::Both, CollectionType::Sounds, CollectionType::Tracks] {
                                    ui.selectable_value(kind, choice, label(choice));
                                }
                            });
                        valid = !name.trim().is_empty();
                    }
                    Dialog::Clip(clip) => {
                        field_label(ui, "Name", p);
                        ui.add(egui::TextEdit::singleline(&mut clip.name).desired_width(f32::INFINITY));
                        field_label(ui, "Clip volume", p);
                        ui.horizontal(|ui| {
                            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width() - 50.0, 20.0), egui::Sense::hover());
                            range(ui, area, "Clip volume", &mut clip.volume, true, p);
                            ui.label(format!("{:.0}%", clip.volume * 100.0));
                        });
                        ui.checkbox(&mut clip.looping, "Loop audio");
                        field_label(ui, "Shortcut (one letter or number)", p);
                        ui.add(egui::TextEdit::singleline(&mut clip.shortcut).desired_width(f32::INFINITY));
                        #[cfg(windows)]
                        ui.label("Change the keys you hold for background playback in Settings → Hotkeys.");
                    }
                    Dialog::Move(clip) => {
                        let targets: Vec<_> = self.lib.collections.iter()
                            .filter(|collection| collection.id != self.selected && collection.kind.accepts(clip.kind))
                            .map(|collection| (&collection.id, &collection.name)).collect();
                        valid = !targets.is_empty();
                        if valid {
                            let pick = id.with("destination");
                            let saved = ui.ctx().data(|d| d.get_temp::<String>(pick));
                            let (first, _) = targets[0];
                            let mut chosen = saved.filter(|id| targets.iter().any(|(target, _)| *target == id))
                                .unwrap_or_else(|| first.clone());
                            let name = targets.iter().find(|(target, _)| **target == chosen).map(|(_, name)| name.as_str()).unwrap_or("");
                            field_label(ui, "Destination collection", p);
                            egui::ComboBox::from_id_salt(pick).width(ui.available_width()).selected_text(name)
                                .show_ui(ui, |ui| {
                                    for (target, name) in targets {
                                        ui.selectable_value(&mut chosen, target.clone(), name);
                                    }
                                });
                            destination = Some(chosen.clone());
                            ui.ctx().data_mut(|d| d.insert_temp(pick, chosen));
                        } else { ui.label("No compatible destination collections."); }
                    }
                    Dialog::DeleteCollection(_) => {
                        ui.label("Remove this collection and its entries? Audio files are retained for recovery.");
                    }
                    Dialog::DeleteClip(_) => {
                        ui.label("Remove this audio entry? Its stored file is retained for recovery.");
                    }
                }
                if !self.status.is_empty() {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(&self.status).color(p.accent));
                }
                ui.add_space(18.0);
                let (buttons, _) = ui.allocate_exact_size(vec2(ui.available_width(), 39.0), egui::Sense::hover());
                let cancel = action(ui, rect(buttons.right() - 176.0, buttons.top(), 80.0, 39.0),
                    "Cancel", None, p.bg, p.text).clicked();
                let save = ui.add_enabled_ui(valid, |ui| {
                    action(ui, rect(buttons.right() - 86.0, buttons.top(), 86.0, 39.0),
                        submit, None, p.accent, p.accent_ink).clicked()
                }).inner;
                cancel || (save && self.apply_dialog(&mut dialog, destination))
            });
        if !modal.inner && !modal.should_close() {
            self.dialog = Some(dialog);
        }
    }

    fn apply_dialog(&mut self, dialog: &mut Dialog, destination: Option<String>) -> bool {
        match dialog {
            Dialog::Collection { target, name, kind } => {
                if let Some(target) = target {
                    if let Some(collection) =
                        self.lib.collections.iter_mut().find(|c| c.id == *target)
                    {
                        if !collection.clips.iter().all(|clip| kind.accepts(clip.kind)) {
                            self.status =
                                "Move incompatible clips before changing collection type.".into();
                            return false;
                        }
                        collection.name = name.trim().into();
                        collection.kind = *kind;
                    }
                } else {
                    let id = storage::id();
                    self.lib.collections.push(Collection {
                        id: id.clone(),
                        name: name.trim().into(),
                        kind: *kind,
                        clips: Vec::new(),
                    });
                    self.select(id);
                }
                self.dirty = true;
            }
            Dialog::Clip(clip) => {
                let key = clip.shortcut.trim().to_ascii_uppercase();
                let valid =
                    key.is_empty() || (key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric());
                let conflict = self
                    .current()
                    .clips
                    .iter()
                    .any(|v| v.id != clip.id && !key.is_empty() && v.shortcut == key);
                if !valid || conflict {
                    self.status = "Use an unused single letter or digit in this collection.".into();
                    return false;
                }
                clip.shortcut = key;
                self.audio.stop(&clip.id);
                if let Some(existing) = self
                    .lib
                    .collections
                    .iter_mut()
                    .flat_map(|c| &mut c.clips)
                    .find(|v| v.id == clip.id)
                {
                    *existing = clip.clone();
                }
                self.dirty = true;
            }
            Dialog::DeleteCollection(id) => self.remove_collection(id),
            Dialog::DeleteClip(id) => self.remove_clip(id),
            Dialog::Move(clip) => {
                let Some(destination) = destination else {
                    return false;
                };
                let Some(index) = self
                    .lib
                    .collections
                    .iter()
                    .position(|c| c.id == destination && c.kind.accepts(clip.kind))
                else {
                    return false;
                };
                self.current_mut().clips.retain(|v| v.id != clip.id);
                let mut moved = clip.clone();
                if self.lib.collections[index]
                    .clips
                    .iter()
                    .any(|v| !moved.shortcut.is_empty() && v.shortcut == moved.shortcut)
                {
                    moved.shortcut.clear();
                }
                self.lib.collections[index].clips.push(moved);
                self.dirty = true;
            }
        }
        self.status.clear();
        true
    }
}

fn field_label(ui: &mut Ui, label: &str, p: Palette) {
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(label)
            .font(font(12.0, Regular))
            .color(mix(p.side_ink, p.side, 0.23)),
    );
}
