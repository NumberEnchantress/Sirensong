//! Modal dialogs: playlist details, confirmations, shortcuts.

use egui::{Align, CornerRadius, Frame, Layout, Margin, Stroke};

use crate::app::App;
use crate::i18n::{Locale, gettext, ngettext};
use crate::model::{Action, Dialog};
use crate::theme;

pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(dialog) = app.dialog.clone() else {
        return;
    };
    if let Dialog::CoverArt { url, shown, title } = &dialog {
        cover_art(app, ctx, url, shown.as_deref(), title);
        return;
    }
    let palette = app.palette;
    let locale = app.locale;
    let frame = Frame::new()
        .fill(palette.overlay)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(theme::RADIUS + 4))
        .inner_margin(Margin::same(24))
        .shadow(egui::epaint::Shadow {
            offset: [0, 10],
            blur: 40,
            spread: 0,
            color: palette.shadow,
        });
    let response = egui::Modal::new(egui::Id::new("dialog"))
        .frame(frame)
        .backdrop_color(egui::Color32::from_black_alpha(if palette.dark {
            150
        } else {
            80
        }))
        .show(ctx, |ui| {
            ui.set_width(dialog_width(ui.ctx(), 420.0));
            match dialog {
                // Drawn by cover_art above.
                Dialog::CoverArt { .. } => {}
                Dialog::PersonalAppIntro => {
                    theme::text(ui, gettext(locale, "Register Sirensong with Spotify"), theme::bold(20.0), palette.text);
                    ui.add_space(12.0);
                    ui.add(egui::Label::new(egui::RichText::new(gettext(locale, "You're on the shared sign-in Sirensong used before. Sirensong no longer offers it, and Spotify can stop accepting it at any time. Register Sirensong so nothing stops your music. It takes about two minutes.")).font(theme::regular(14.0)).color(palette.secondary)).wrap());
                    ui.add_space(10.0);
                    ui.add_space(8.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Register Sirensong"), true).clicked() {
                            app.actions.push(Action::OpenPersonalAppSetup);
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Not now"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::LastCrash { report } => last_crash(app, ui, &report),
                Dialog::CreatePlaylist { .. } => create_playlist(app, ui),
                Dialog::EditPlaylist { .. } => edit_playlist(app, ui),
                Dialog::NameFolder { .. } => name_folder(app, ui),
                Dialog::ConfirmRemoveFolder { id, name, local } => {
                    theme::text(ui, gettext(locale, "Remove folder?"), theme::bold(20.0), palette.text);
                    ui.add_space(8.0);
                    // Only in Sirensong custom order, unless it is kept in step.
                    let body = if local && !app.settings.library_sync {
                        // Translators: {name} is a folder name in Sirensong custom order.
                        gettext(locale, "“{name}” will be removed from Sirensong custom order. What it holds stays where it is.")
                    } else {
                        // Translators: {name} is a folder name.
                        gettext(locale, "“{name}” will be removed from Your Library on Spotify. The playlists in it stay where they are.")
                    }
                    .replace("{name}", &name);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(body)
                                .font(theme::regular(14.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Remove"), true).clicked() {
                            let edit = crate::folders::FolderEdit::Remove { id: id.clone() };
                            app.actions.push(if local {
                                Action::EditLibraryTree(edit)
                            } else {
                                Action::EditFolders(edit)
                            });
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::LibraryConflict { spotify, local } => {
                    // Translators: Sirensong custom order and the Spotify library were both rearranged while apart.
                    theme::text(ui, gettext(locale, "Both orders changed"), theme::bold(20.0), palette.text);
                    ui.add_space(8.0);
                    let body = gettext(locale, "Sirensong custom order and your Spotify library were rearranged apart. Choose which to keep: the other follows it. What only Sirensong arranges stays either way.");
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(body)
                                .font(theme::regular(14.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(12.0);
                    for (title, lines) in [
                        // Translators: Heading over what changed in the Spotify library.
                        (gettext(locale, "On Spotify"), &spotify),
                        // Translators: Heading over what changed in Sirensong custom order.
                        (gettext(locale, "In Sirensong"), &local),
                    ] {
                        theme::text(ui, title, theme::medium(13.0), palette.secondary);
                        ui.add_space(4.0);
                        if lines.is_empty() {
                            theme::text(ui, gettext(locale, "No changes"), theme::regular(14.0), palette.text);
                        }
                        for line in lines.iter().take(8) {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!("\u{2022} {line}"))
                                        .font(theme::regular(14.0))
                                        .color(palette.text),
                                )
                                .truncate(),
                            );
                        }
                        if lines.len() > 8 {
                            let more = lines.len() - 8;
                            theme::text(
                                ui,
                                crate::i18n::ngettext(
                                    locale,
                                    // Translators: {count} is a number of further changes not listed.
                                    "and {count} more",
                                    "and {count} more",
                                    u32::try_from(more).unwrap_or(u32::MAX),
                                )
                                .replace("{count}", &more.to_string()),
                                theme::regular(13.0),
                                palette.secondary,
                            );
                        }
                        ui.add_space(10.0);
                    }
                    buttons(ui, |ui| {
                        // Translators: Keep Sirensong custom order and send it to Spotify.
                        if theme::pill_button(ui, &palette, &gettext(locale, "Keep mine"), true).clicked() {
                            app.actions.push(Action::ResolveLibraryConflict(true));
                        }
                        // Translators: Take the Spotify library's arrangement into Sirensong custom order.
                        if theme::pill_button(ui, &palette, &gettext(locale, "Use Spotify's"), false).clicked() {
                            app.actions.push(Action::ResolveLibraryConflict(false));
                        }
                    });
                }
                Dialog::SearchLog { open, clearing } => search_log(app, ui, open, clearing),
                Dialog::ConfirmClearHistory => {
                    theme::text(ui, gettext(locale, "Clear play history?"), theme::bold(20.0), palette.text);
                    ui.add_space(8.0);
                    let body = gettext(locale, "Every play Sirensong has kept will be deleted, along with the listening time the map is sized by. This cannot be undone.");
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(body)
                                .font(theme::regular(14.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Clear history"), true).clicked() {
                            app.actions.push(Action::ClearPlayHistory);
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::ConfirmSignOutKept => {
                    // Translators: Title of a dialog when signing out with Ask on sign-out on.
                    theme::text(ui, gettext(locale, "Clear the kept song details and likes?"), theme::bold(20.0), palette.text);
                    ui.add_space(8.0);
                    // Translators: Body of the dialog asked on signing out.
                    let body = gettext(locale, "Song details and likes are kept on this computer for this account. Clear them now, or keep them for when you sign in again.");
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(body)
                                .font(theme::regular(14.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        // Translators: Button: delete the kept song details and likes, then sign out.
                        if theme::pill_button(ui, &palette, &gettext(locale, "Clear and sign out"), true).clicked() {
                            app.actions.push(Action::SignOutKept { clear: true });
                        }
                        // Translators: Button: sign out and keep the song details and likes.
                        if theme::pill_button(ui, &palette, &gettext(locale, "Keep and sign out"), false).clicked() {
                            app.actions.push(Action::SignOutKept { clear: false });
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::ConfirmHeavyRead {
                    read,
                    playlists,
                    requests,
                    never_ask,
                } => {
                    // Translators: Title of a dialog asking before Relations reads the songs of many playlists.
                    theme::text(ui, gettext(locale, "Read every playlist's songs?"), theme::bold(20.0), palette.text);
                    ui.add_space(8.0);
                    let body = crate::i18n::ngettext(
                        locale,
                        // Translators: {count} is a number of playlists; {requests} a number of requests to Spotify.
                        "Relations places playlists by the songs they share, so it reads the songs of {count} playlist: about {requests} requests to Spotify.",
                        "Relations places playlists by the songs they share, so it reads the songs of {count} playlists: about {requests} requests to Spotify.",
                        playlists,
                    )
                    .replace("{count}", &playlists.to_string())
                    .replace("{requests}", &requests.to_string());
                    let quota = gettext(locale, "It may take fewer: a playlist saved on this computer and unchanged since is read from there. Reading your own playlists uses your Client ID and counts against its quota; other people's are read through the player's connection. What is read is saved, and read again only when a playlist changes.");
                    for text in [body.as_ref(), quota.as_ref()] {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(text)
                                    .font(theme::regular(14.0))
                                    .color(palette.secondary),
                            )
                            .wrap(),
                        );
                        ui.add_space(8.0);
                    }
                    let mut never = never_ask;
                    if ui
                        .checkbox(&mut never, gettext(locale, "Don't ask again").as_ref())
                        .changed()
                        && let Some(Dialog::ConfirmHeavyRead { never_ask, .. }) = &mut app.dialog
                    {
                        *never_ask = never;
                    }
                    ui.add_space(12.0);
                    buttons(ui, |ui| {
                        // Translators: Button: go ahead and read the playlists' songs.
                        if theme::pill_button(ui, &palette, &gettext(locale, "Read them"), true).clicked() {
                            app.actions.push(Action::AllowHeavyRead {
                                read: read.clone(),
                                never_ask: never,
                            });
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Not now"), false).clicked() {
                            app.actions.push(Action::DeclineHeavyRead);
                        }
                    });
                }
                Dialog::ConfirmDeletePlaylist { id, name, owned } => {
                    theme::text(
                        ui,
                        if owned {
                            gettext(locale, "Delete playlist?")
                        } else {
                            gettext(locale, "Remove from Your Library?")
                        },
                        theme::bold(20.0),
                        palette.text,
                    );
                    ui.add_space(8.0);
                    let body = if owned {
                        // Translators: {name} is a playlist name. The recycling bin is
                        // Sirensong's own, listed in Settings, where it can be put back.
                        gettext(locale, "Delete “{name}”? It goes to Sirensong's recycling bin, where you can restore it.")
                    } else {
                        // Translators: {name} is a playlist name.
                        gettext(locale, "“{name}” will no longer appear in Your Library.")
                    }
                    .replace("{name}", &crate::vacuum::gate::playlist(&id, None, &name));
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(body)
                                .font(theme::regular(14.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(
                            ui,
                            &palette,
                            &if owned {
                                gettext(locale, "Delete")
                            } else {
                                gettext(locale, "Remove")
                            },
                            true,
                        )
                        .clicked()
                        {
                            app.actions.push(Action::DeletePlaylist(id.clone()));
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::ConfirmDeleteFromBin { key, id, name } => {
                    // Translators: Title of a dialog: take one playlist out of the recycling bin for good.
                    theme::text(ui, gettext(locale, "Delete from the recycling bin?"), theme::bold(20.0), palette.text);
                    ui.add_space(8.0);
                    // Translators: {name} is a playlist name.
                    let body = gettext(locale, "Sirensong's copy of “{name}” will be deleted. This cannot be undone.")
                        .replace("{name}", &crate::vacuum::gate::playlist(&id, None, &name));
                    body_text(ui, &palette, body);
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Delete"), true).clicked() {
                            app.actions.push(Action::DeleteFromBin(vec![key.clone()]));
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::ConfirmEmptyBin { keys, restoring } => {
                    let count = keys.len();
                    // Copies being put back stay; the question counts only
                    // what goes, and says what stays (round 178).
                    let staying = (restoring > 0).then(|| {
                        // Translators: In the dialog emptying the recycling bin: a playlist
                        // being restored is not deleted.
                        gettext(locale, "Any playlist being restored stays in the recycling bin.").into_owned()
                    });
                    if count == 0 {
                        // Translators: Title of a dialog: Empty recycling bin was pressed while
                        // every playlist in it is being restored, so nothing is deleted.
                        theme::text(ui, gettext(locale, "Nothing to empty yet"), theme::bold(20.0), palette.text);
                        ui.add_space(8.0);
                        body_text(
                            ui,
                            &palette,
                            gettext(
                                locale,
                                // Translators: In the dialog shown when Empty recycling bin is
                                // pressed while every playlist in it is being restored.
                                "Every playlist in the recycling bin is being restored, so there is nothing to delete yet.",
                            )
                            .into_owned(),
                        );
                        ui.add_space(20.0);
                        buttons(ui, |ui| {
                            if theme::pill_button(ui, &palette, &gettext(locale, "OK"), true).clicked() {
                                app.actions.push(Action::CloseDialog);
                            }
                        });
                    } else {
                        // Translators: Title of a dialog: delete every playlist in the recycling bin for good.
                        theme::text(ui, gettext(locale, "Empty the recycling bin?"), theme::bold(20.0), palette.text);
                        ui.add_space(8.0);
                        let mut body = ngettext(
                            locale,
                            // Translators: {count} is how many playlists the recycling bin holds.
                            "Sirensong's copy of {count} playlist will be deleted. This cannot be undone.",
                            "Sirensong's copies of {count} playlists will be deleted. This cannot be undone.",
                            u32::try_from(count).unwrap_or(u32::MAX),
                        )
                        .replace("{count}", &count.to_string());
                        if let Some(staying) = staying {
                            body.push(' ');
                            body.push_str(&staying);
                        }
                        body_text(ui, &palette, body);
                        ui.add_space(20.0);
                        buttons(ui, |ui| {
                            // Translators: Button: delete every playlist in the recycling bin.
                            if theme::pill_button(ui, &palette, &gettext(locale, "Empty recycling bin"), true).clicked() {
                                // The copies listed when this was asked, and no
                                // copy that came in since.
                                app.actions.push(Action::DeleteFromBin(keys.clone()));
                            }
                            if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                                app.actions.push(Action::CloseDialog);
                            }
                        });
                    }
                }
                Dialog::ConfirmBinPrune { count } => {
                    // Translators: Title of a dialog shown when turning off the switch Keep
                    // deleted playlists forever would delete old copies at once.
                    theme::text(ui, gettext(locale, "Stop keeping deleted playlists forever?"), theme::bold(20.0), palette.text);
                    ui.add_space(8.0);
                    let body = ngettext(
                        locale,
                        // Translators: {count} is how many playlists in the recycling bin are
                        // older than the 90 days it keeps them when not kept forever.
                        "{count} playlist deleted more than 90 days ago will be removed from the recycling bin. This cannot be undone.",
                        "{count} playlists deleted more than 90 days ago will be removed from the recycling bin. This cannot be undone.",
                        u32::try_from(count).unwrap_or(u32::MAX),
                    )
                    .replace("{count}", &count.to_string());
                    body_text(ui, &palette, body);
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Turn off"), true).clicked() {
                            app.actions.push(Action::SetRecycleBinForever {
                                forever: false,
                                confirmed: true,
                            });
                        }
                        // Cancel keeps them kept forever.
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::RestoreAsNew { key, id, name, local } => {
                    // Translators: Title of a dialog shown when Spotify no longer has a
                    // playlist from the recycling bin, so it can come back only as a new one.
                    theme::text(ui, gettext(locale, "Restore as a new playlist?"), theme::bold(20.0), palette.text);
                    ui.add_space(8.0);
                    // Translators: {name} is a playlist name.
                    let mut body = gettext(locale, "Spotify no longer has “{name}”, so it can come back only as a new playlist. It gets a new link, its followers are lost, and every song's added date becomes today.")
                        .replace("{name}", &crate::vacuum::gate::playlist(&id, None, &name));
                    if local > 0 {
                        body.push(' ');
                        body.push_str(
                            &ngettext(
                                locale,
                                // Translators: Local files are songs on a computer, which Spotify playlists made here can't hold. {count} is a number.
                                "{count} local file can't be added.",
                                "{count} local files can't be added.",
                                u32::try_from(local).unwrap_or(u32::MAX),
                            )
                            .replace("{count}", &local.to_string()),
                        );
                    }
                    body_text(ui, &palette, body);
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        // Translators: Button: make a playlist from the recycling bin again as a new playlist.
                        if theme::pill_button(ui, &palette, &gettext(locale, "Restore as new"), true).clicked() {
                            app.actions.push(Action::RecreateFromBin(key.clone()));
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::ConfirmPlaylistDuplicates {
                    playlist_id,
                    playlist_name,
                    items,
                    position,
                    duplicate_uris,
                } => {
                    let multiple = items.len() > 1;
                    theme::text(
                        ui,
                        if multiple {
                            gettext(locale, "Songs already in this playlist")
                        } else {
                            gettext(locale, "Song already in this playlist")
                        },
                        theme::bold(20.0),
                        palette.text,
                    );
                    ui.add_space(8.0);
                    let body = duplicate_message(locale, &playlist_name, &items, &duplicate_uris);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(body)
                                .font(theme::regular(14.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Add anyway"), true).clicked() {
                            app.actions.push(Action::ConfirmAddToPlaylist {
                                playlist_id: playlist_id.clone(),
                                playlist_name: playlist_name.clone(),
                                items: items.clone(),
                                position,
                            });
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::Shortcuts => {
                    theme::text(ui, gettext(locale, "Keyboard shortcuts"), theme::bold(20.0), palette.text);
                    ui.add_space(12.0);
                    // `theme::text` truncates, which in a grid makes each cell
                    // claim almost no width and turns "Ctrl+Shift+A" into
                    // "Ctrl…". A shortcut is unusable when abbreviated, so
                    // these cells are sized to their content.
                    let cell = |ui: &mut egui::Ui, text: &str, font: egui::FontId, color| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(text).font(font).color(color))
                                .extend()
                                .selectable(false),
                        );
                    };
                    // The list is longer than a small screen is tall, so it
                    // scrolls inside the dialog rather than running off the
                    // bottom with the Done button beyond reach.
                    let room = ui.ctx().content_rect().height() - 190.0;
                    crate::autoscroll::show(
                        ui,
                        egui::ScrollArea::vertical()
                        .max_height(room.max(120.0))
                        .auto_shrink([false, true]),
                        egui::Vec2b::new(false, true),
                        |ui| {
                            egui::Grid::new("shortcuts")
                                .num_columns(2)
                                .spacing([24.0, 8.0])
                                .show(ui, |ui| {
                                    for (keys, description) in super::keys::shortcuts(locale) {
                                        cell(ui, &keys, theme::semibold(13.0), palette.text);
                                        cell(
                                            ui,
                                            &description,
                                            theme::regular(13.5),
                                            palette.secondary,
                                        );
                                        ui.end_row();
                                    }
                                });
                        },
                    );
                    ui.add_space(16.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Done"), true).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::PlaybackNotice => {
                    theme::text(
                        ui,
                        // Translators: Title of the note shown before music first plays on a phone itself.
                        gettext(locale, "Play on this phone?"),
                        theme::bold(20.0),
                        palette.text,
                    );
                    ui.add_space(8.0);
                    // What is sent, one line each, as a list.
                    let told = [
                        // Translators: In the list of what playing on a phone tells Spotify. Client ID is the name of a Spotify developer setting.
                        gettext(locale, "Spotify's own app IDs, not your Client ID"),
                        // Translators: In the list of what playing on a phone tells Spotify: it says it is the official Android app, on a Pixel phone that is not real. Pixel is a phone's name.
                        gettext(locale, "the official Android app's version, and a made-up Pixel phone"),
                        // Translators: In the list of what playing on a phone tells Spotify: it also says plainly that it is librespot. librespot is a name.
                        gettext(locale, "also, openly, that it is librespot"),
                        // Translators: In the list of what playing on a phone tells Spotify.
                        gettext(locale, "your Android version, this device's name, and what you play"),
                    ]
                    .map(|line| format!("\u{2022} {line}"))
                    .join("\n");
                    for text in [
                        // Translators: In the note before music first plays on a phone itself.
                        gettext(locale, "You don't need this to browse, or to play on your other devices."),
                        // Translators: In the note before music first plays on a phone itself; a list of what it tells Spotify follows. librespot is a name.
                        gettext(locale, "Playing here is a second Spotify sign-in, made through librespot, which is not an official player. It tells Spotify:"),
                        told.into(),
                        // Translators: The end of the note before music first plays on a phone itself; Continue is the button under it.
                        gettext(locale, "Nobody can promise how Spotify treats that. Nothing is sent unless you continue."),
                    ] {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(text)
                                    .font(theme::regular(14.0))
                                    .color(palette.secondary),
                            )
                            .wrap(),
                        );
                        ui.add_space(8.0);
                    }
                    // A try that failed while the browser was in front told
                    // it in a toast nobody saw: say it here, where it is read.
                    if let Some((text, failed)) = playback_notice_status(&app.local_playback) {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(text)
                                    .font(theme::regular(14.0))
                                    .color(if failed { palette.danger } else { palette.text }),
                            )
                            .wrap(),
                        );
                        ui.add_space(8.0);
                    }
                    ui.add_space(12.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Not now"), true)
                            .clicked()
                        {
                            app.actions.push(Action::CloseDialog);
                        }
                        // Translators: Button under the note before music first plays on a phone itself: it goes on and signs in to play.
                        if theme::pill_button(ui, &palette, &gettext(locale, "Continue"), false)
                            .clicked()
                        {
                            app.actions.push(Action::ConfirmPlayback);
                        }
                    });
                }
                Dialog::PremiumNeeded => {
                    theme::text(
                        ui,
                        gettext(locale, "This account cannot play music here"),
                        theme::bold(20.0),
                        palette.text,
                    );
                    ui.add_space(8.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(gettext(
                                locale,
                                "Playback needs Spotify Premium. Free accounts can browse and search, but cannot play music through Sirensong.",
                            ))
                            .font(theme::regular(14.0))
                            .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "OK"), true).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
            }
        });
    app.dialog_rect = Some(response.response.rect);
    if response.should_close() {
        app.actions.push(Action::CloseDialog);
    }
}

// Keep button rows content-sized when the shared modal area last held a taller dialog.
/// The search log: each search kept, newest first, one line each; one
/// opened shows what it found, a click on which opens it. Names pass through
/// Vacuum's gate as everywhere else.
fn search_log(app: &mut App, ui: &mut egui::Ui, open: Option<usize>, clearing: bool) {
    use crate::vacuum::gate::name;
    let palette = app.palette;
    let locale = app.locale;
    ui.set_width(dialog_width(ui.ctx(), 520.0));
    let path = app.dirs.search_log_file();
    let mut actions = Vec::new();
    // Translators: The title of the list of searches Sirensong kept, and the button on Home that opens it.
    theme::text(
        ui,
        gettext(locale, "Search log"),
        theme::bold(20.0),
        palette.text,
    );
    ui.add_space(10.0);
    let entries = app.search_log.entries(&path);
    let groups = crate::search_log::groups(entries);
    let row_height = 34.0;
    let when_of = |at: &str| {
        at.parse::<jiff::Timestamp>()
            .map(|at| {
                at.to_zoned(jiff::tz::TimeZone::system())
                    .strftime("%Y-%m-%d %H:%M")
                    .to_string()
            })
            .unwrap_or_default()
    };
    // Translators: How many times a query in the search log was searched. {count} is a number.
    let searched =
        |count: usize| gettext(locale, "Searches: {count}").replace("{count}", &count.to_string());
    if clearing {
        // Translators: Asked before the search log is emptied.
        let body = gettext(
            locale,
            "Every search kept will be deleted. This cannot be undone.",
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(body)
                    .font(theme::regular(14.0))
                    .color(palette.secondary),
            )
            .wrap(),
        );
    } else if let Some(entry) = open.and_then(|index| groups.get(index)) {
        if theme::soft_button(
            ui,
            &palette,
            Some(theme::Icon::ArrowLeft),
            &gettext(locale, "Back"),
            false,
        )
        .clicked()
        {
            actions.push(Action::ShowDialog(Dialog::SearchLog {
                open: None,
                clearing: false,
            }));
        }
        ui.add_space(6.0);
        theme::text(
            ui,
            name(&entry.query).into_owned(),
            theme::medium(15.0),
            palette.text,
        );
        theme::text(
            ui,
            format!("{}   {}", when_of(&entry.last_at), searched(entry.searches)),
            theme::regular(12.5),
            palette.secondary,
        );
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .max_height(420.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for found in &entry.results {
                    let icon = match found.kind.as_str() {
                        "song" => theme::Icon::Music,
                        "artist" => theme::Icon::User,
                        "album" => theme::Icon::Disc,
                        "playlist" => theme::Icon::ListMusic,
                        "podcast" => theme::Icon::Mic,
                        _ => theme::Icon::Headphones,
                    };
                    let label = if found.by.is_empty() {
                        name(&found.name).into_owned()
                    } else {
                        format!("{} \u{00b7} {}", name(&found.name), name(&found.by))
                    };
                    if super::widgets::menu_item(ui, &palette, Some(icon), &label) {
                        actions.push(Action::CloseDialog);
                        actions.push(Action::OpenLink(found.uri.clone()));
                    }
                }
            });
    } else if groups.is_empty() {
        theme::subtle(ui, &palette, &gettext(locale, "No searches kept yet."));
        if !app.settings.search_log {
            ui.add_space(4.0);
            // Translators: In the empty search log, while Keep a search log is off.
            theme::subtle(
                ui,
                &palette,
                &gettext(locale, "Keep a search log is off, in Settings > Search."),
            );
        }
    } else {
        // One line a search, drawn only where it can be seen.
        egui::ScrollArea::vertical()
            .max_height(420.0)
            .auto_shrink([false, true])
            .show_rows(ui, row_height, groups.len(), |ui, rows| {
                for index in rows {
                    let entry = &groups[index];
                    let when = when_of(&entry.last_at);
                    let count = entry.results.len();
                    // Translators: How many results a search in the search log found. {count} is a number.
                    let found =
                        gettext(locale, "Results: {count}").replace("{count}", &count.to_string());
                    let searches = searched(entry.searches);
                    let label = format!("{}   {when}   {searches}   {found}", name(&entry.query));
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), row_height),
                        egui::Sense::click(),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &label)
                    });
                    if response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette.surface_hover,
                        );
                    }
                    let text = rect.shrink2(egui::vec2(8.0, 0.0));
                    ui.painter().text(
                        text.left_center(),
                        egui::Align2::LEFT_CENTER,
                        name(&entry.query),
                        theme::regular(14.0),
                        palette.text,
                    );
                    ui.painter().text(
                        text.right_center(),
                        egui::Align2::RIGHT_CENTER,
                        format!("{when}   {searches}   {found}"),
                        theme::regular(12.5),
                        palette.secondary,
                    );
                    if response.clicked() {
                        actions.push(Action::ShowDialog(Dialog::SearchLog {
                            open: Some(index),
                            clearing: false,
                        }));
                    }
                }
            });
    }
    let any = !groups.is_empty();
    ui.add_space(16.0);
    buttons(ui, |ui| {
        if clearing {
            // Translators: The button that empties the search log.
            if theme::pill_button(ui, &palette, &gettext(locale, "Clear search log"), true)
                .clicked()
            {
                actions.push(Action::ClearSearchLog);
            }
            if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                actions.push(Action::ShowDialog(Dialog::SearchLog {
                    open: None,
                    clearing: false,
                }));
            }
        } else {
            if theme::pill_button(ui, &palette, &gettext(locale, "Close"), true).clicked() {
                actions.push(Action::CloseDialog);
            }
            if any
                && theme::pill_button(ui, &palette, &gettext(locale, "Clear search log"), false)
                    .clicked()
            {
                actions.push(Action::ShowDialog(Dialog::SearchLog {
                    open: None,
                    clearing: true,
                }));
            }
        }
    });
    app.actions.extend(actions);
}

/// The width of a dialog's content: `wanted`, or what a narrower screen, such
/// as a phone's, has left beside the frame and a little room around it.
fn dialog_width(ctx: &egui::Context, wanted: f32) -> f32 {
    wanted.min(ctx.content_rect().width() - 72.0).max(0.0)
}

/// What the last try at playing on this phone came to, for the notice that
/// opens before the next one; `true` when it failed. The reason is the
/// app's own words or Spotify's error, never a code or a token.
fn playback_notice_status(state: &crate::backend::LocalPlayback) -> Option<(String, bool)> {
    use crate::backend::LocalPlayback;
    match state {
        LocalPlayback::Failed(reason) => {
            Some((format!("The last try didn't finish: {reason}"), true))
        }
        LocalPlayback::Authorizing => Some((
            "The last try is still waiting for Spotify's answer from the browser.".into(),
            false,
        )),
        LocalPlayback::Connecting => Some((
            "The last try is still connecting this phone's player to Spotify.".into(),
            false,
        )),
        LocalPlayback::WaitingForNetwork => Some((
            "The last try is waiting for the network to come back.".into(),
            false,
        )),
        LocalPlayback::Unavailable | LocalPlayback::Ready { .. } => None,
    }
}

/// The last run ended in a crash: the report, which holds nothing private
/// ([`crate::crash_report`]), and a button that copies it to send on.
fn last_crash(app: &mut App, ui: &mut egui::Ui, report: &str) {
    let palette = app.palette;
    let locale = app.locale;
    // Translators: Title of the dialog shown at start after the app crashed.
    theme::text(ui, gettext(locale, "Sirensong stopped last time"), theme::bold(20.0), palette.text);
    ui.add_space(8.0);
    // Translators: Body of the dialog shown at start after the app crashed.
    let body = gettext(locale, "Sorry about that. Copy this report and send it on with a word about what you were doing. It holds no account details or links.");
    ui.add(
        egui::Label::new(
            egui::RichText::new(body)
                .font(theme::regular(14.0))
                .color(palette.secondary),
        )
        .wrap(),
    );
    ui.add_space(12.0);
    egui::ScrollArea::vertical()
        .id_salt("last-crash")
        .max_height(220.0)
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(report)
                        .monospace()
                        .size(12.0)
                        .color(palette.text),
                )
                .wrap(),
            );
        });
    ui.add_space(20.0);
    buttons(ui, |ui| {
        // Translators: Button: copy the crash report to the clipboard.
        if theme::pill_button(ui, &palette, &gettext(locale, "Copy report"), true).clicked() {
            app.actions.push(Action::CopyText(report.to_owned()));
        }
        if theme::pill_button(ui, &palette, &gettext(locale, "Close"), false).clicked() {
            app.actions.push(Action::CloseDialog);
        }
    });
}

/// A dialog's body text, wrapped.
fn body_text(ui: &mut egui::Ui, palette: &theme::Palette, body: String) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(body)
                .font(theme::regular(14.0))
                .color(palette.secondary),
        )
        .wrap(),
    );
}

fn buttons(ui: &mut egui::Ui, add_buttons: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
        Layout::right_to_left(Align::Center),
        add_buttons,
    );
}

fn duplicate_message(
    locale: Locale,
    playlist_name: &str,
    items: &[crate::api::models::PlayableItem],
    duplicate_uris: &[String],
) -> String {
    let mut seen = std::collections::HashSet::new();
    // As the rows show them: Vacuum's stand-ins while it is on.
    let names: Vec<String> = items
        .iter()
        .filter(|item| duplicate_uris.iter().any(|uri| uri == item.uri()))
        .filter(|item| seen.insert(item.name()))
        .map(|item| item.shown_name().into_owned())
        .collect();
    let one_item = items.len() == 1;
    let message = match names.as_slice() {
        [] if one_item => {
            // Translators: {playlist} is a playlist name.
            gettext(
                locale,
                "This song is already in “{playlist}”. Add it again?",
            )
        }
        [] => {
            // Translators: {playlist} is a playlist name.
            gettext(
                locale,
                "This song is already in “{playlist}”. Add them anyway?",
            )
        }
        [name] if one_item => {
            // Translators: {name} is a song name and {playlist} a playlist name.
            gettext(locale, "“{name}” is already in “{playlist}”. Add it again?")
                .replace("{name}", name)
                .into()
        }
        [name] => {
            // Translators: {name} is a song name and {playlist} a playlist name.
            gettext(
                locale,
                "“{name}” is already in “{playlist}”. Add them anyway?",
            )
            .replace("{name}", name)
            .into()
        }
        [first, second] => {
            // Translators: {first} and {second} are song names, {playlist} a playlist name.
            gettext(
                locale,
                "“{first}” and “{second}” are already in “{playlist}”. Add them anyway?",
            )
            .replace("{first}", first)
            .replace("{second}", second)
            .into()
        }
        [first, second, rest @ ..] => ngettext(
            locale,
            // Translators: {first} and {second} are song names, {count} is how many more songs are already in the playlist, and {playlist} is a playlist name.
            "“{first}”, “{second}”, and {count} more are already in “{playlist}”. Add them anyway?",
            "“{first}”, “{second}”, and {count} more are already in “{playlist}”. Add them anyway?",
            rest.len() as u32,
        )
        .replace("{first}", first)
        .replace("{second}", second)
        .replace("{count}", &rest.len().to_string())
        .into(),
    };
    // The playlist's name comes as the picker showed it.
    message.replace("{playlist}", playlist_name)
}

/// Enter in `field` submits: as it lets go of the focus on a computer, and
/// while it keeps it, as a phone's keyboard may.
fn enter_in(ui: &egui::Ui, field: &egui::Response) -> bool {
    (field.lost_focus() || field.has_focus())
        && ui.input(|input| input.key_pressed(egui::Key::Enter))
}

/// A name field's note on what is missing, shown once Create was pressed
/// with no name and until one is typed.
struct NameMissing(egui::Id);

impl NameMissing {
    /// Create was pressed with no name: the note shows from the next frame.
    fn tried(&self, ui: &egui::Ui) {
        ui.data_mut(|data| data.insert_temp(self.0, true));
        ui.ctx().request_repaint();
    }
}

fn name_missing(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    id: &str,
    empty: bool,
    message: &str,
) -> NameMissing {
    let key = egui::Id::new((id, "name-missing"));
    if !empty {
        ui.data_mut(|data| data.remove::<bool>(key));
    } else if ui.data(|data| data.get_temp::<bool>(key)).unwrap_or(false) {
        ui.add_space(6.0);
        theme::text(ui, message, theme::regular(13.0), palette.danger);
    }
    NameMissing(key)
}

fn text_field(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    id: &str,
    text: &mut String,
    hint: &str,
    focus: bool,
) -> egui::Response {
    let response = Frame::new()
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            super::widgets::text_edit(
                ui,
                locale,
                egui::TextEdit::singleline(text)
                    .id(egui::Id::new(id))
                    .hint_text(egui::RichText::new(hint).color(palette.dim))
                    .font(theme::regular(14.0))
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY),
            )
        })
        .inner;
    if focus && ui.memory(|memory| memory.focused().is_none()) {
        response.request_focus();
    }
    response
}

fn create_playlist(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let busy = app.playlist_busy;
    let Some(Dialog::CreatePlaylist {
        name,
        public,
        add_uris,
        ..
    }) = &mut app.dialog
    else {
        return;
    };
    theme::text(
        ui,
        gettext(locale, "New playlist"),
        theme::bold(20.0),
        palette.text,
    );
    ui.add_space(12.0);
    theme::text(
        ui,
        gettext(locale, "Name"),
        theme::medium(13.0),
        palette.secondary,
    );
    let field = text_field(
        ui,
        &palette,
        locale,
        "playlist-name",
        name,
        &gettext(locale, "My playlist"),
        true,
    );
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        super::widgets::switch(ui, &palette, &gettext(locale, "Public playlist"), public);
        theme::text(
            ui,
            gettext(locale, "Public playlist"),
            theme::regular(14.0),
            palette.text,
        );
    });
    if !add_uris.is_empty() {
        ui.add_space(6.0);
        let count = add_uris.len();
        theme::text(
            ui,
            ngettext(
                locale,
                // Translators: {count} is the number of songs.
                "{count} song will be added.",
                "{count} songs will be added.",
                count as u32,
            )
            .replace("{count}", &count.to_string()),
            theme::regular(13.0),
            palette.secondary,
        );
    }
    let missing = name_missing(
        ui,
        &palette,
        "playlist-name",
        name.trim().is_empty(),
        // Translators: Shown under the name field after Create was pressed with no name.
        &gettext(locale, "Type a name for the playlist."),
    );
    ui.add_space(20.0);
    let submit = enter_in(ui, &field);
    let name_value = name.trim().to_string();
    let public_value = *public;
    let uris = add_uris.clone();
    buttons(ui, |ui| {
        if busy {
            theme::spinner(ui, 18.0, palette.accent);
        } else {
            let create = theme::pill_button(ui, &palette, &gettext(locale, "Create"), true)
                .clicked()
                || submit;
            if create && name_value.is_empty() {
                missing.tried(ui);
            }
            if create && !name_value.is_empty() {
                app.actions.push(Action::CreatePlaylist {
                    name: name_value.clone(),
                    public: public_value,
                    add_uris: uris.clone(),
                });
            }
            if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                app.actions.push(Action::CloseDialog);
            }
        }
    });
}

fn name_folder(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let Some(Dialog::NameFolder {
        id,
        name,
        place,
        adopt,
        local,
    }) = &mut app.dialog
    else {
        return;
    };
    theme::text(
        ui,
        if id.is_some() {
            gettext(locale, "Rename folder")
        } else {
            gettext(locale, "New folder")
        },
        theme::bold(20.0),
        palette.text,
    );
    ui.add_space(12.0);
    theme::text(
        ui,
        gettext(locale, "Name"),
        theme::medium(13.0),
        palette.secondary,
    );
    let field = text_field(
        ui,
        &palette,
        locale,
        "folder-name",
        name,
        &gettext(locale, "My folder"),
        true,
    );
    let missing = name_missing(
        ui,
        &palette,
        "folder-name",
        crate::folders::folder_name(name).is_none(),
        // Translators: Shown under the name field after Create was pressed with no name.
        &gettext(locale, "Type a name for the folder."),
    );
    ui.add_space(20.0);
    let submit = enter_in(ui, &field);
    let local = *local;
    let edit = crate::folders::folder_name(name).map(|name| match id {
        Some(id) => crate::folders::FolderEdit::Rename {
            id: id.clone(),
            name,
        },
        None => crate::folders::FolderEdit::Create {
            id: crate::folders::new_id(),
            name,
            place: place.clone(),
            adopt: adopt.clone(),
        },
    });
    let label = if id.is_some() {
        gettext(locale, "Save")
    } else {
        gettext(locale, "Create")
    };
    buttons(ui, |ui| {
        if theme::pill_button(ui, &palette, &label, true).clicked() || submit {
            match edit {
                Some(edit) => app.actions.push(if local {
                    Action::EditLibraryTree(edit)
                } else {
                    Action::EditFolders(edit)
                }),
                None => missing.tried(ui),
            }
        }
        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
            app.actions.push(Action::CloseDialog);
        }
    });
}

fn edit_playlist(app: &mut App, ui: &mut egui::Ui) {
    let existing_image = if let Some(Dialog::EditPlaylist { id, .. }) = &app.dialog {
        app.library
            .playlists
            .get()
            .and_then(|playlists| playlists.iter().find(|playlist| &playlist.id == id))
            .and_then(|playlist| crate::api::models::pick_image(&playlist.images, 100))
            .map(str::to_owned)
    } else {
        None
    };
    let palette = app.palette;
    let locale = app.locale;
    let busy = app.playlist_busy;
    let Some(Dialog::EditPlaylist {
        cover,
        id,
        name,
        description,
        public,
    }) = &mut app.dialog
    else {
        return;
    };
    theme::text(
        ui,
        gettext(locale, "Edit details"),
        theme::bold(20.0),
        palette.text,
    );
    ui.add_space(12.0);
    egui::ScrollArea::vertical()
        .max_height((ui.ctx().content_rect().height() - 210.0).max(100.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(selected) = &cover.selection {
                    ui.ctx()
                        .include_bytes(selected.uri.clone(), selected.jpeg.clone());
                    ui.add(
                        egui::Image::new(selected.uri.clone())
                            .texture_options(crate::images::COVER_TEXTURE)
                            .fit_to_exact_size(egui::vec2(72.0, 72.0))
                            .alt_text(gettext(locale, "Selected playlist cover")),
                    );
                } else if let Some(url) = &existing_image {
                    ui.add(
                        egui::Image::new(url)
                            .texture_options(crate::images::COVER_TEXTURE)
                            .fit_to_exact_size(egui::vec2(72.0, 72.0))
                            .alt_text(gettext(locale, "Current playlist cover")),
                    );
                }
                ui.vertical(|ui| {
                    if cover.request.is_some() || cover.uploading.is_some() {
                        theme::spinner(ui, 18.0, palette.accent);
                        theme::text(
                            ui,
                            if cover.uploading.is_some() {
                                gettext(locale, "Uploading cover…")
                            } else {
                                gettext(locale, "Choosing cover…")
                            },
                            theme::regular(13.0),
                            palette.secondary,
                        );
                    } else {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Change cover"), false)
                            .clicked()
                        {
                            app.actions.push(Action::ChoosePlaylistCover(id.clone()));
                        }
                        if cover.selection.is_some()
                            && theme::pill_button(
                                ui,
                                &palette,
                                &gettext(locale, "Upload cover"),
                                true,
                            )
                            .clicked()
                        {
                            app.actions.push(Action::UploadPlaylistCover(id.clone()));
                        }
                    }
                });
            });
            if let Some(error) = &cover.error {
                ui.add(egui::Label::new(egui::RichText::new(error).color(palette.text)).wrap());
            }
            ui.add_space(10.0);
            theme::text(
                ui,
                gettext(locale, "Name"),
                theme::medium(13.0),
                palette.secondary,
            );
            text_field(
                ui,
                &palette,
                locale,
                "edit-name",
                name,
                &gettext(locale, "Playlist name"),
                true,
            );
            ui.add_space(10.0);
            theme::text(
                ui,
                gettext(locale, "Description"),
                theme::medium(13.0),
                palette.secondary,
            );
            Frame::new()
                .fill(palette.surface)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    super::widgets::text_edit(
                        ui,
                        locale,
                        egui::TextEdit::multiline(description)
                            .id(egui::Id::new("edit-description"))
                            .hint_text(
                                egui::RichText::new(gettext(locale, "Optional description"))
                                    .color(palette.dim),
                            )
                            .font(theme::regular(14.0))
                            .frame(egui::Frame::NONE)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    );
                });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                // Unknown shows as off; only a change of the switch is sent, so
                // a playlist nothing has described keeps whatever it was.
                let mut shown = public.unwrap_or(false);
                if super::widgets::switch(
                    ui,
                    &palette,
                    &gettext(locale, "Public playlist"),
                    &mut shown,
                )
                .changed()
                {
                    *public = Some(shown);
                }
                theme::text(
                    ui,
                    gettext(locale, "Public playlist"),
                    theme::regular(14.0),
                    palette.text,
                );
            });
        });
    ui.add_space(20.0);
    let id = id.clone();
    let busy = busy || cover.uploading.is_some() || cover.request.is_some();
    let name_value = name.trim().to_string();
    let description_value = description.trim().to_string();
    let public_value = *public;
    buttons(ui, |ui| {
        if busy {
            theme::spinner(ui, 18.0, palette.accent);
        } else {
            if theme::pill_button(ui, &palette, &gettext(locale, "Save"), true).clicked()
                && !name_value.is_empty()
            {
                app.actions.push(Action::UpdatePlaylist {
                    id: id.clone(),
                    name: name_value.clone(),
                    description: description_value.clone(),
                    public: public_value,
                });
            }
            if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                app.actions.push(Action::CloseDialog);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::duplicate_message;
    use crate::api::models::{PlayableItem, Track};
    use crate::i18n::Locale;

    fn song(uri: &str, name: &str) -> PlayableItem {
        PlayableItem::Track(Track {
            uri: uri.into(),
            name: name.into(),
            ..Default::default()
        })
    }

    /// A dialog wider than a phone would lose its buttons off the side.
    #[test]
    fn a_dialog_fits_a_phone() {
        for (width, content) in [(360.0, 288.0), (412.0, 340.0), (900.0, 420.0)] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let root = std::env::temp_dir().join(format!(
                "spotifast-phone-dialog-{width}-{}",
                std::process::id()
            ));
            let mut app = crate::app::App::new(
                &crate::backend::Waker::default(),
                crate::paths::AppDirs {
                    config: root.join("config"),
                    state: root.join("state"),
                    cache: root.join("cache"),
                },
                crate::settings::Settings::default(),
                crate::app::AppOptions {
                    media_controls: false,
                    restore_sign_in: false,
                    tray: false,
                    autostart: false,
                },
            );
            // A crash report runs long, with long lines: it scrolls and wraps.
            let report = format!("{}{}", "at src/backend.rs:1:2\n".repeat(80), "word".repeat(60));
            for dialog in [
                crate::model::Dialog::PlaybackNotice,
                crate::model::Dialog::LastCrash { report },
            ] {
                app.dialog = Some(dialog);
                app.dialog_rect = None;
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 800.0));
                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ui| super::show(&mut app, ui.ctx()),
                    );
                    output.textures_delta.clear();
                }
                let rect = app.dialog_rect.unwrap();
                assert!(screen.contains_rect(rect), "{rect:?} in {width}");
                assert!((rect.width() - content - 50.0).abs() < 2.0, "{rect:?}");
            }
        }
    }

    /// A playback try that failed while the browser was in front is told
    /// again in the notice before the next one, not only in a toast.
    #[test]
    fn the_playback_notice_says_how_the_last_try_ended() {
        use crate::backend::LocalPlayback;
        let (text, failed) = super::playback_notice_status(&LocalPlayback::Failed(
            "Connecting to Spotify timed out".into(),
        ))
        .unwrap();
        assert!(failed);
        assert!(text.ends_with("Connecting to Spotify timed out"), "{text}");
        for still_going in [
            LocalPlayback::Authorizing,
            LocalPlayback::Connecting,
            LocalPlayback::WaitingForNetwork,
        ] {
            let (_, failed) = super::playback_notice_status(&still_going).unwrap();
            assert!(!failed);
        }
        assert!(super::playback_notice_status(&LocalPlayback::Unavailable).is_none());
        assert!(
            super::playback_notice_status(&LocalPlayback::Ready {
                device_id: "phone".into()
            })
            .is_none()
        );
    }

    #[test]
    fn duplicate_dialog_names_the_song() {
        let items = vec![song("spotify:track:honey", "Honey")];
        let message = duplicate_message(
            Locale::English,
            "The best music ever",
            &items,
            &["spotify:track:honey".into()],
        );

        assert_eq!(
            message,
            "“Honey” is already in “The best music ever”. Add it again?"
        );
    }

    #[test]
    fn duplicate_dialog_names_only_the_duplicates_in_a_selection() {
        let items = vec![
            song("spotify:track:honey", "Honey"),
            song("spotify:track:new", "New song"),
        ];
        let message = duplicate_message(
            Locale::English,
            "The best music ever",
            &items,
            &["spotify:track:honey".into()],
        );

        assert_eq!(
            message,
            "“Honey” is already in “The best music ever”. Add them anyway?"
        );
    }
}

/// A page's header cover, as large as the window allows, over the dimmed
/// page. A click anywhere, on the cover or around it, or Esc closes it.
fn cover_art(app: &mut App, ctx: &egui::Context, url: &str, shown: Option<&str>, title: &str) {
    let palette = app.palette;
    let side = cover_art_side(ctx.content_rect().size());
    let response = egui::Modal::new(egui::Id::new("cover-art"))
        .frame(Frame::new().shadow(egui::epaint::Shadow {
            offset: [0, 10],
            blur: 40,
            spread: 0,
            color: palette.shadow,
        }))
        .backdrop_color(egui::Color32::from_black_alpha(if palette.dark {
            190
        } else {
            150
        }))
        .show(ctx, |ui| {
            let (rect, cover) =
                ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::click());
            cover.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, title));
            super::widgets::paint_cover_with_thumbnail(
                ui,
                &palette,
                super::widgets::CoverSources {
                    requested: Some(url),
                    previous: shown,
                    ..Default::default()
                },
                rect,
                8.0,
                theme::Icon::Music,
                Some(app.backend.art()),
            );
            cover.clicked()
        });
    app.dialog_rect = Some(response.response.rect);
    if response.inner || response.should_close() {
        app.actions.push(Action::CloseDialog);
    }
}

/// The enlarged cover's side: as much of the window as leaves a margin
/// around it, and no larger than Spotify's largest artwork, 640 pixels wide.
fn cover_art_side(window: egui::Vec2) -> f32 {
    (window.x.min(window.y) - 96.0).clamp(120.0, 640.0)
}

#[cfg(test)]
mod cover_art_tests {
    use super::cover_art_side;

    #[test]
    fn the_enlarged_cover_fits_the_window_up_to_spotifys_largest_artwork() {
        assert_eq!(cover_art_side(egui::vec2(1240.0, 800.0)), 640.0);
        assert_eq!(cover_art_side(egui::vec2(760.0, 620.0)), 524.0);
        assert_eq!(cover_art_side(egui::vec2(100.0, 100.0)), 120.0);
    }
}
