use super::*;
use icon_buttons::{Icon, icon_buttons};

impl PlayerApp {
    pub(super) fn sidebar(&mut self, ui: &mut egui::Ui) {
        let version_height = self.version.map_or(0.0, |_| {
            ui.text_style_height(&egui::TextStyle::Small) + ui.spacing().item_spacing.y
        });
        let separator_height = ui.spacing().item_spacing.y;
        egui::Panel::bottom("navigation_footer")
            .exact_size(42.0 + version_height + separator_height)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                ui.separator();
                self.navigation_button(ui, View::Settings, "Settings");
                if let Some(version) = self.version {
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(version).small().weak());
                    });
                }
            });

        egui::ScrollArea::vertical()
            .id_salt("sidebar")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.navigation_button(ui, View::Library, "Media library");
                self.navigation_button(ui, View::ScanFolders, "Scan folders");
                self.navigation_button(ui, View::Playlists, "Playlists");
            });
    }

    fn navigation_button(&mut self, ui: &mut egui::Ui, view: View, label: &str) {
        if ui
            .add_sized(
                [ui.available_width(), 36.0],
                egui::Button::selectable(self.view == view, label),
            )
            .clicked()
        {
            self.view = view;
        }
    }

    pub(super) fn settings(&mut self, ui: &mut egui::Ui) {
        let settings = self.state.settings.borrow().clone();
        let mut remember = settings.remember_playqueue;
        let checkbox = ui.columns(2, |columns| {
            let label = columns[0]
                .horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("Remember play queue")
                                .color(ui.visuals().strong_text_color()),
                        )
                        .selectable(false)
                        .show_tooltip_when_elided(false),
                    )
                })
                .inner;
            columns[1]
                .horizontal(|ui| {
                    ui.add_enabled(
                        self.playback_available(),
                        egui::Checkbox::without_text(&mut remember),
                    )
                    .labelled_by(label.id)
                })
                .inner
        });
        if checkbox.changed() {
            self.submit(PlaybackCommand::SetRememberPlayqueue(remember));
            ui.ctx().request_repaint();
        }
        if let Some(error) = settings.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
    }

    pub(super) fn scan_folders(&mut self, ui: &mut egui::Ui, state: &AppSnapshot) {
        egui::Panel::bottom("scan_folder_actions")
            .exact_size(45.0)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let add = icon_buttons(
                        ui,
                        Icon::Add,
                        self.available() && !self.folders.is_open(),
                        "Add music folder",
                    );
                    #[cfg(test)]
                    {
                        self.scan_actions[0] = Some(add.rect);
                    }
                    if add.clicked() {
                        self.folders.open(state.roots.last().cloned(), ui.ctx());
                    }
                    let rescan = icon_buttons(
                        ui,
                        Icon::Rescan,
                        self.available() && !state.scan.running && !state.roots.is_empty(),
                        "Rescan all music folders",
                    );
                    #[cfg(test)]
                    {
                        self.scan_actions[1] = Some(rescan.rect);
                    }
                    if rescan.clicked() {
                        self.submit(LibraryCommand::Rescan);
                    }
                    if state.scan.running {
                        ui.spinner();
                        ui.label(
                            RichText::new(format!("{} files scanned", state.scan.processed))
                                .small()
                                .color(ui.visuals().weak_text_color()),
                        );
                        if ui.small_button("Cancel").clicked() {
                            self.submit(LibraryCommand::CancelScan);
                        }
                    } else {
                        ui.label(
                            RichText::new(format!("{} folders", state.roots.len()))
                                .small()
                                .color(ui.visuals().weak_text_color()),
                        );
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("scan_roots")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if state.roots.is_empty() {
                            ui.label(
                                RichText::new("Add a folder to find your music.")
                                    .color(ui.visuals().weak_text_color()),
                            );
                        }
                        for (index, path) in state.roots.iter().enumerate() {
                            ui.push_id(path, |ui| {
                                let rect = list_rows::allocate(ui, index, false);
                                let text_rect = egui::Rect::from_min_max(
                                    rect.min + egui::vec2(7.0, 7.0),
                                    rect.max - egui::vec2(42.0, 7.0),
                                );
                                list_rows::name(
                                    ui,
                                    text_rect,
                                    &path.display().to_string(),
                                    true,
                                    egui::Sense::hover(),
                                );
                                let mut buttons = ui.new_child(egui::UiBuilder::new().max_rect(
                                    egui::Rect::from_center_size(
                                        egui::pos2(rect.right() - 21.0, rect.center().y),
                                        egui::vec2(28.0, 28.0),
                                    ),
                                ));
                                let remove = icon_buttons(
                                    &mut buttons,
                                    Icon::Remove,
                                    self.available()
                                        && !state.scan.running
                                        && state.queued_imports == 0,
                                    "Remove folder from library and playlists; keep files on disk",
                                );
                                #[cfg(test)]
                                self.scan_remove.push(remove.rect);
                                if remove.clicked() {
                                    self.submit(LibraryCommand::RemoveScanFolder(path.clone()));
                                }
                            });
                        }
                        if state.queued_imports > 0 {
                            ui.label(
                                RichText::new(format!("{} paths queued", state.queued_imports))
                                    .small()
                                    .color(theme::accent(ui.visuals())),
                            );
                        }
                    });
            });
    }
}
