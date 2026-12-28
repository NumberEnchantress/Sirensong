//! The picker window: where Move to folder and Add to playlist choose, as a
//! list or on the map in any of its layouts, with a search box above and
//! the views below.

use egui::{CornerRadius, Frame, Margin, Stroke, vec2};

use crate::app::App;
use crate::folders::{FolderEdit, Place, Row};
use crate::i18n::gettext;
use crate::model::{Action, Page, PickTarget, PickView};
use crate::settings::MapLayout;
use crate::theme::{self, Icon};

use super::playlist_map::Kind;

/// How tall the choices are, list or map.
const BODY_HEIGHT: f32 = 440.0;

/// What a picker can choose.
enum Choices {
    /// Folders for a row, with the place that takes it out of its folder.
    Folders {
        row: Row,
        out: Option<Place>,
        folders: Vec<crate::folders::Folder>,
    },
    /// Playlists that can take songs, by id and name.
    Playlists(Vec<(String, String)>),
}

/// What was chosen.
enum Chosen {
    Place(Place),
    Playlist(String, String),
}

impl Choices {
    fn of(app: &App, target: &PickTarget) -> Option<Self> {
        match target {
            PickTarget::Folder(row) => {
                let (out, folders) = super::sidebar::folder_targets(app.shown_tree(), row)?;
                Some(Self::Folders {
                    row: row.clone(),
                    out,
                    folders,
                })
            }
            PickTarget::AddItems(_) | PickTarget::AddAlbum { .. } => {
                Some(Self::Playlists(app.editable_playlists()))
            }
            PickTarget::AddPlaylist(from) => {
                let mut playlists = app.editable_playlists();
                playlists.retain(|(id, _)| id != from);
                Some(Self::Playlists(playlists))
            }
        }
    }

    /// Whether the map's node `kind` can be chosen.
    fn takes(&self, kind: &Kind) -> bool {
        match (self, kind) {
            (Self::Folders { folders, .. }, Kind::Folder(id)) => {
                folders.iter().any(|folder| &folder.id == id)
            }
            (Self::Folders { out, .. }, Kind::Library) => out.is_some(),
            (Self::Playlists(playlists), Kind::Item(Page::Playlist(id))) => {
                playlists.iter().any(|(held, _)| held == id)
            }
            _ => false,
        }
    }

    /// The choice the map's node `kind` makes.
    fn chosen(&self, kind: &Kind) -> Option<Chosen> {
        if !self.takes(kind) {
            return None;
        }
        match (self, kind) {
            (Self::Folders { .. }, Kind::Folder(id)) => {
                Some(Chosen::Place(Place::InFolder(id.clone())))
            }
            (Self::Folders { out, .. }, Kind::Library) => out.clone().map(Chosen::Place),
            (Self::Playlists(playlists), Kind::Item(Page::Playlist(id))) => playlists
                .iter()
                .find(|(held, _)| held == id)
                .map(|(id, name)| Chosen::Playlist(id.clone(), name.clone())),
            _ => None,
        }
    }
}

/// The action a choice makes for `target`.
fn action(app: &App, target: &PickTarget, choices: &Choices, chosen: Chosen) -> Option<Action> {
    match (chosen, choices, target) {
        (Chosen::Place(place), Choices::Folders { row, .. }, _) => {
            let edit = match row {
                Row::Playlist(uri) => FolderEdit::MovePlaylist {
                    uri: uri.clone(),
                    place,
                },
                Row::Folder(id) => FolderEdit::MoveFolder {
                    id: id.clone(),
                    place,
                },
            };
            Some(super::sidebar::tree_action(app, edit))
        }
        (Chosen::Playlist(id, name), _, PickTarget::AddItems(items)) => {
            Some(super::widgets::Adding::Items(items).action(&id, &name))
        }
        (Chosen::Playlist(id, name), _, PickTarget::AddPlaylist(from)) => {
            Some(super::widgets::Adding::Playlist(from).action(&id, &name))
        }
        (Chosen::Playlist(id, playlist), _, PickTarget::AddAlbum { id: album, name }) => Some(
            super::widgets::Adding::Album {
                id: &album,
                name: &name,
            }
            .action(&id, &playlist),
        ),
        _ => None,
    }
}

/// The views a picker offers, with their icons and names.
fn views(locale: crate::i18n::Locale) -> [(PickView, Icon, std::borrow::Cow<'static, str>); 4] {
    [
        // Translators: A picker window's view: the choices as a list.
        (PickView::List, Icon::LayoutList, gettext(locale, "List")),
        (
            PickView::Map(MapLayout::Tree),
            Icon::MapTree,
            gettext(locale, "Tree"),
        ),
        (
            PickView::Map(MapLayout::Circles),
            Icon::MapCircles,
            gettext(locale, "Circles"),
        ),
        (
            PickView::Map(MapLayout::Graph),
            Icon::Network,
            gettext(locale, "Relations"),
        ),
    ]
}

/// The open picker window, if any.
pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(picker) = app.picker.clone() else {
        return;
    };
    let Some(choices) = Choices::of(app, &picker.target) else {
        app.actions.push(Action::ClosePicker);
        return;
    };
    let palette = app.palette;
    let locale = app.locale;
    let title = match picker.target {
        PickTarget::Folder(_) => gettext(locale, "Move to folder"),
        _ => gettext(locale, "Add to playlist"),
    };
    let mut query = picker.query.clone();
    let mut chosen: Option<Chosen> = None;
    let frame = Frame::new()
        .fill(palette.overlay)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(theme::RADIUS + 4))
        .inner_margin(Margin::same(20));
    let width = (ctx.content_rect().width() - 64.0).clamp(320.0, 720.0);
    let response = egui::Modal::new(egui::Id::new("picker"))
        .frame(frame)
        .backdrop_color(egui::Color32::from_black_alpha(if palette.dark {
            150
        } else {
            80
        }))
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                theme::text(ui, &*title, theme::bold(18.0), palette.text);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::icon_button(
                        ui,
                        Icon::X,
                        18.0,
                        palette.secondary,
                        palette.text,
                        &gettext(locale, "Close"),
                    )
                    .clicked()
                    {
                        app.actions.push(Action::ClosePicker);
                    }
                });
            });
            ui.add_space(10.0);
            let hint = match picker.target {
                // Translators: The search box of the picker that moves a playlist or folder into a folder.
                PickTarget::Folder(_) => gettext(locale, "Search folders"),
                // Translators: The search box of the picker that adds songs to a playlist.
                _ => gettext(locale, "Search playlists"),
            };
            let field = super::widgets::search_field(
                ui,
                &palette,
                locale,
                egui::Id::new("picker-search"),
                &mut query,
                &hint,
                width,
            );
            if picker.query.is_empty() && query.is_empty() && !field.has_focus() {
                field.request_focus();
            }
            ui.add_space(10.0);
            let body = vec2(
                width,
                BODY_HEIGHT
                    .min(ctx.content_rect().height() - 220.0)
                    .max(200.0),
            );
            ui.allocate_ui(body, |ui| {
                ui.set_min_size(body);
                match picker.view {
                    PickView::List => chosen = list(app, ui, &choices, &query),
                    PickView::Map(layout) => {
                        let takes = |kind: &Kind| choices.takes(kind);
                        chosen = super::playlist_map::pick(
                            app,
                            ui,
                            super::playlist_map::Pick {
                                layout,
                                eligible: &takes,
                                query: &query,
                            },
                        )
                        .and_then(|kind| choices.chosen(&kind));
                    }
                }
            });
            ui.add_space(10.0);
            // The views, the chosen one filled: the list, or the map in
            // any of its layouts.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                // Relations places playlists alone, so it has no folder to
                // move into.
                let folders = matches!(picker.target, PickTarget::Folder(_));
                for (view, icon, label) in views(locale) {
                    if folders && view == PickView::Map(MapLayout::Graph) {
                        continue;
                    }
                    let selected = picker.view == view;
                    let response = theme::soft_button(ui, &palette, Some(icon), &label, selected);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::RadioButton,
                            true,
                            selected,
                            label.as_ref(),
                        )
                    });
                    if response.clicked() && !selected {
                        app.actions.push(Action::SetPickerView(view));
                    }
                }
            });
        });
    if let Some(open) = &mut app.picker {
        open.query = query;
    }
    if response.should_close() {
        app.actions.push(Action::ClosePicker);
    }
    if let Some(chosen) = chosen
        && let Some(action) = action(app, &picker.target, &choices, chosen)
    {
        app.actions.push(action);
        app.actions.push(Action::ClosePicker);
    }
}

/// The choices as a list, those matching `query`; Enter takes the first.
fn list(app: &mut App, ui: &mut egui::Ui, choices: &Choices, query: &str) -> Option<Chosen> {
    let palette = app.palette;
    let locale = app.locale;
    let needle = query.trim().to_lowercase();
    let matches = |name: &str| needle.is_empty() || name.to_lowercase().contains(&needle);
    let mut rows: Vec<(String, Chosen)> = Vec::new();
    match choices {
        Choices::Folders { out, folders, .. } => {
            if let Some(place) = out
                && needle.is_empty()
            {
                rows.push((
                    gettext(locale, "Remove from folder").into_owned(),
                    Chosen::Place(place.clone()),
                ));
            }
            for crate::folders::Folder { id, name, depth } in folders {
                let name = if name.is_empty() {
                    gettext(locale, "Folder").into_owned()
                } else {
                    name.clone()
                };
                if matches(&name) {
                    let indent = if needle.is_empty() { *depth } else { 0 };
                    rows.push((
                        format!("{}{name}", "\u{2003}".repeat(indent)),
                        Chosen::Place(Place::InFolder(id.clone())),
                    ));
                }
            }
        }
        Choices::Playlists(playlists) => {
            for (id, name) in playlists {
                if matches(name) {
                    rows.push((name.clone(), Chosen::Playlist(id.clone(), name.clone())));
                }
            }
        }
    }
    if rows.is_empty() {
        // Translators: A picker's list when its search finds nothing.
        theme::text(
            ui,
            gettext(locale, "Nothing matches"),
            theme::regular(13.0),
            palette.dim,
        );
        return None;
    }
    let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
    let mut picked = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (index, (label, choice)) in rows.into_iter().enumerate() {
                if super::widgets::menu_item(ui, &palette, None, &label)
                    || (index == 0 && enter && !needle.is_empty())
                {
                    picked.get_or_insert(choice);
                }
            }
        });
    picked
}
