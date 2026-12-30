//! The Colors page in Settings (round 173): every folder and playlist of
//! the Library with its color, several colored at once, and palettes, each
//! a whole coloring of the Library, saved, swapped and shared as a file.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use egui::{Color32, CornerRadius, Rect, Sense, Stroke, vec2};

use crate::app::App;
use crate::i18n::{gettext, pgettext};
use crate::model::{Action, PaletteChoice};
use crate::settings::SavedPalette;
use crate::theme::{self, Icon};

use super::{item_colour, widgets};

/// The built-in palette Sunset: its colors go in turn to what lies in no
/// folder.
pub(crate) const SUNSET: [&str; 5] = ["#FF5F6D", "#FFC371", "#F47B20", "#E8435A", "#8E2C80"];

/// The built-in palette Sea glass, given out as Sunset's are.
pub(crate) const SEA_GLASS: [&str; 5] = ["#2BBBD8", "#E8EFC7", "#6AA6FF", "#8EF6F8", "#A9C9F9"];

/// What the card of Automatic (the rainbow) shows: no colors of their own,
/// so the map's rainbow.
const RAINBOW: [&str; 5] = ["#D92B2B", "#B5D923", "#25D07A", "#2B6CD9", "#B02BD9"];

/// The largest palette file read, in bytes.
pub(crate) const FILE_MOST: usize = 256 * 1024;

/// The longest palette name, in characters.
pub(crate) const NAME_MOST: usize = 60;

/// The most colors a palette file may hold.
pub(crate) const ENTRIES_MOST: usize = 5000;

/// What marks a palette file, with its version.
const FILE_MARK: &str = "sirensong_palette";

/// How tall a folder's or a playlist's row is.
const ROW_HEIGHT: f32 = 36.0;

/// How many swatches a palette's card shows at most.
const CARD_SWATCHES: usize = 6;

/// A folder or a playlist on the page.
#[derive(Clone, Debug)]
pub(crate) struct ColourRow {
    /// Where its color is kept in the settings: `folder:` and the folder's
    /// id, or the playlist's URI.
    pub(crate) key: String,
    pub(crate) name: String,
    /// How many folders it lies in.
    pub(crate) nesting: usize,
    /// The color the map draws it in: its own, or the automatic one.
    pub(crate) colour: Option<Color32>,
}

/// The page's rows, kept a while: building them goes through the whole
/// Library.
#[derive(Clone, Debug, Default)]
pub(crate) struct PageRows {
    pub(crate) rows: Vec<ColourRow>,
    /// Where each key's row is in `rows`.
    places: HashMap<String, usize>,
}

/// The page's rows, built again when a color changes, or half a second
/// after they were, as the sidebar keeps its folders' colors. Called once a
/// frame while the page is shown.
pub(crate) fn page_rows(app: &App, ctx: &egui::Context) -> Arc<PageRows> {
    // Coming back to the page, what was ticked and typed before is gone.
    if !page_drawn(ctx) {
        forget_page(ctx);
    }
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|data| data.insert_temp(drawn_id(), frame));
    let id = egui::Id::new("colours-page-rows");
    let key = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        app.palette.dark.hash(&mut hasher);
        app.settings.item_colours.hash(&mut hasher);
        hasher.finish()
    };
    let now = ctx.input(|input| input.time);
    if let Some((when, held, page)) =
        ctx.data(|data| data.get_temp::<(f64, u64, Arc<PageRows>)>(id))
        && held == key
        && now - when < 0.5
    {
        return page;
    }
    let rows = rows(app);
    let places = rows
        .iter()
        .enumerate()
        .map(|(at, row)| (row.key.clone(), at))
        .collect();
    let page = Arc::new(PageRows { rows, places });
    ctx.data_mut(|data| data.insert_temp(id, (now, key, page.clone())));
    page
}

/// Every folder and playlist of the Library, in its order, each once,
/// whatever the Library's filter. Albums, artists and podcasts take no
/// color, nor do Liked Songs and Local Files, nor a kind's own branch.
pub(crate) fn rows(app: &App) -> Vec<ColourRow> {
    let rows = super::sidebar::map_rows_matching(app, "");
    let colours = super::playlist_map::row_colours(app, &rows);
    // What each row lies in: its depth, and whether it is a folder.
    let mut inside: Vec<(u8, bool)> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for (row, colour) in rows.into_iter().zip(colours) {
        while inside.last().is_some_and(|(depth, _)| *depth >= row.depth) {
            inside.pop();
        }
        let folder = row.folder.as_deref().is_some_and(|id| !id.is_empty());
        let nesting = inside.iter().filter(|(_, folder)| *folder).count();
        inside.push((row.depth, folder));
        if row.group.is_some()
            || !(folder || item_colour::takes_colour(&row.key))
            || !seen.insert(row.key.clone())
        {
            continue;
        }
        found.push(ColourRow {
            key: row.key,
            name: row.name,
            nesting,
            colour,
        });
    }
    found
}

/// A built-in palette's colors: `set`'s, given in turn to what lies in no
/// folder; everything inside a folder follows its folder.
pub(crate) fn built_in_colours(rows: &[ColourRow], set: &[&str]) -> BTreeMap<String, String> {
    rows.iter()
        .filter(|row| row.nesting == 0)
        .zip(set.iter().cycle())
        .map(|(row, colour)| (row.key.clone(), (*colour).to_string()))
        .collect()
}

/// The name a palette's card goes by.
pub(crate) fn choice_name(locale: crate::i18n::Locale, choice: &PaletteChoice) -> String {
    match choice {
        // Its name is on its card; a number alone says nothing.
        PaletteChoice::Saved(id) => format!("#{id}"),
        // Translators: A built-in palette of warm colors on the Colors page.
        PaletteChoice::Sunset => gettext(locale, "Sunset").into_owned(),
        // Translators: A built-in palette of pale blues and greens on the Colors page.
        PaletteChoice::SeaGlass => gettext(locale, "Sea glass").into_owned(),
        // Translators: A palette on the Colors page that takes every color of
        // its own away, so the map's rainbow colors everything.
        PaletteChoice::Automatic => gettext(locale, "Automatic (the rainbow)").into_owned(),
    }
}

/// `wanted`, or with a number after it when a palette has that name,
/// shortened first so it stays within [`NAME_MOST`].
pub(crate) fn unique_name(palettes: &[SavedPalette], wanted: &str) -> String {
    let taken = |name: &str| palettes.iter().any(|palette| palette.name == name);
    if !taken(wanted) {
        return wanted.to_string();
    }
    (2..)
        .map(|number: usize| {
            let after = format!(" {number}");
            let room = NAME_MOST.saturating_sub(after.chars().count());
            let base: String = wanted.chars().take(room).collect();
            format!("{}{after}", base.trim_end())
        })
        .find(|name| !taken(name))
        .unwrap_or_default()
}

/// A palette's name as typed: trimmed, no control characters, and no
/// longer than [`NAME_MOST`].
pub(crate) fn clean_name(text: &str) -> String {
    text.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(NAME_MOST)
        .collect::<String>()
        .trim()
        .to_string()
}

/// The name a new palette is offered: "Palette" and the first number free.
fn new_name(app: &App) -> String {
    let palettes = &app.settings.colour_palettes;
    // Translators: The name offered for a palette saved on the Colors page.
    // {number} counts the palettes.
    let name = |number: usize| {
        gettext(app.locale, "Palette {number}").replace("{number}", &number.to_string())
    };
    (palettes.len() + 1..)
        .map(name)
        .find(|wanted| !palettes.iter().any(|palette| &palette.name == wanted))
        .unwrap_or_default()
}

/// The colors a saved palette holds: those in the Library now while it is
/// in use, as it keeps them when another is chosen.
pub(crate) fn held<'a>(
    settings: &'a crate::settings::Settings,
    palette: &'a SavedPalette,
) -> &'a BTreeMap<String, String> {
    if settings.colour_palette_in_use == Some(palette.id) {
        &settings.item_colours
    } else {
        &palette.colours
    }
}

/// A palette as a file: `{"sirensong_palette":1,"name":…,"colours":{…}}`.
pub(crate) fn palette_file(name: &str, colours: &BTreeMap<String, String>) -> String {
    let file = serde_json::json!({
        FILE_MARK: 1,
        "name": name,
        "colours": colours,
    });
    serde_json::to_string_pretty(&file).unwrap_or_default()
}

/// A file name for a palette's file: its name, with only what any system
/// takes in a file's name.
pub(crate) fn file_name(name: &str) -> String {
    let stem: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let stem = stem.trim();
    format!("{}.json", if stem.is_empty() { "palette" } else { stem })
}

/// Why a palette's file was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileError {
    TooBig,
    NotAPalette,
    LongName,
    TooMany,
    BadKey,
    BadColour,
}

impl FileError {
    pub(crate) fn message(self, locale: crate::i18n::Locale) -> String {
        match self {
            // Translators: A palette's file was refused. {size} is the most it
            // may be, such as 256 KB.
            Self::TooBig => gettext(
                locale,
                "That file is too big for a palette: {size} at most.",
            )
            .replace("{size}", &format!("{} KB", FILE_MOST / 1024)),
            // Translators: A file chosen with Import a file… on the Colors
            // page is not a palette saved by Sirensong.
            Self::NotAPalette => {
                gettext(locale, "That file isn't a Sirensong palette.").into_owned()
            }
            // Translators: A palette's file was refused. {count} is the most
            // characters its name may have, which is always 60.
            Self::LongName => gettext(
                locale,
                "That palette's name is too long: {count} characters at most.",
            )
            .replace("{count}", &NAME_MOST.to_string()),
            // Translators: A palette's file was refused. {count} is the most
            // colors it may hold.
            Self::TooMany => gettext(
                locale,
                "That palette holds too many colors: {count} at most.",
            )
            .replace("{count}", &ENTRIES_MOST.to_string()),
            // Translators: A palette's file was refused: it gives a color to
            // something that is neither a folder nor a playlist.
            Self::BadKey => gettext(
                locale,
                "That palette colors something that isn't a folder or a playlist.",
            )
            .into_owned(),
            // Translators: A palette's file was refused: a color in it is not
            // written as a hexadecimal code. Keep #E85AB4 as it is.
            Self::BadColour => gettext(
                locale,
                "That palette has a color that isn't a code such as #E85AB4.",
            )
            .into_owned(),
        }
    }
}

/// A palette read from a file's `bytes`, checked: no bigger than
/// [`FILE_MOST`], marked as a palette of version 1, a name of
/// [`NAME_MOST`] characters at most, at most [`ENTRIES_MOST`] colors, each
/// under a folder's or a playlist's key and written `#RRGGBB`. Its colors
/// come back in capitals; keys of what this Library doesn't hold are kept.
pub(crate) fn read_palette_file(bytes: &[u8]) -> Result<SavedPalette, FileError> {
    if bytes.len() > FILE_MOST {
        return Err(FileError::TooBig);
    }
    let file: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| FileError::NotAPalette)?;
    let file = file.as_object().ok_or(FileError::NotAPalette)?;
    if file.get(FILE_MARK).and_then(serde_json::Value::as_u64) != Some(1) {
        return Err(FileError::NotAPalette);
    }
    let name = match file.get("name") {
        None | Some(serde_json::Value::Null) => String::new(),
        Some(serde_json::Value::String(name)) => name.clone(),
        Some(_) => return Err(FileError::NotAPalette),
    };
    if name.trim().chars().count() > NAME_MOST {
        return Err(FileError::LongName);
    }
    let entries = file
        .get("colours")
        .and_then(serde_json::Value::as_object)
        .ok_or(FileError::NotAPalette)?;
    if entries.len() > ENTRIES_MOST {
        return Err(FileError::TooMany);
    }
    let mut colours = BTreeMap::new();
    for (key, colour) in entries {
        let named = ["folder:", "spotify:playlist:"].iter().any(|start| {
            key.strip_prefix(start)
                .is_some_and(|rest| !rest.is_empty() && !rest.chars().any(char::is_whitespace))
        });
        if !named {
            return Err(FileError::BadKey);
        }
        let digits = colour
            .as_str()
            .and_then(|colour| colour.strip_prefix('#'))
            .filter(|digits| digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit()))
            .ok_or(FileError::BadColour)?;
        colours.insert(key.clone(), format!("#{}", digits.to_ascii_uppercase()));
    }
    Ok(SavedPalette {
        id: 0,
        name: clean_name(&name),
        colours,
    })
}

/// Where the page keeps what is ticked.
fn selected_id() -> egui::Id {
    egui::Id::new("colours-page-selected")
}

/// Where the page keeps the name being typed for a palette.
fn naming_id() -> egui::Id {
    egui::Id::new("colours-page-naming")
}

/// Where the page keeps the palette whose Delete was pressed once.
fn deleting_id() -> egui::Id {
    egui::Id::new("colours-page-deleting")
}

/// Where the page keeps the frame it was last drawn in.
fn drawn_id() -> egui::Id {
    egui::Id::new("colours-page-drawn")
}

/// Whether the page was drawn in this frame or the one before.
pub(crate) fn page_drawn(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<u64>(drawn_id()))
        .is_some_and(|frame| frame + 1 >= ctx.cumulative_frame_nr())
}

/// Forgets what is ticked and a name being typed: after a palette
/// switch, and once the page is left.
pub(crate) fn forget_page(ctx: &egui::Context) {
    ctx.data_mut(|data| {
        data.remove::<HashSet<String>>(selected_id());
        data.remove::<Naming>(naming_id());
        data.remove::<u64>(deleting_id());
    });
}

/// Escape on the Colors page with folders or playlists ticked unticks
/// them, before it ends paint mode or does anything else; not while a
/// text box, a menu, a dialog or the color panel has it.
pub(crate) fn escape_ticks(app: &App, ctx: &egui::Context) {
    if !page_drawn(ctx)
        || ctx.text_edit_focused()
        || app.dialog.is_some()
        || item_colour::shown(ctx)
        || egui::Popup::is_any_open(ctx)
        || ctx
            .data(|data| data.get_temp::<HashSet<String>>(selected_id()))
            .is_none_or(|selected| selected.is_empty())
    {
        return;
    }
    let pressed = ctx.input_mut(|input| {
        let before = input.events.len();
        input.events.retain(|event| {
            !matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::Escape,
                    pressed: true,
                    repeat: false,
                    ..
                }
            )
        });
        input.events.len() != before
    });
    if pressed {
        ctx.data_mut(|data| data.remove::<HashSet<String>>(selected_id()));
    }
}

/// A name being typed: for a new palette, or for the saved one numbered
/// `from`.
#[derive(Clone, Debug, PartialEq)]
struct Naming {
    from: Option<u64>,
    text: String,
    /// Whether the field has had the focus yet.
    focused: bool,
}

/// The section of every folder and playlist: a row each, indented as they
/// lie in folders, with a box to tick, its color, the color's code or
/// Automatic, and a menu; and, once some are ticked, a bar to color them
/// all at once.
pub(crate) fn items(app: &mut App, ui: &mut egui::Ui, page: &PageRows) {
    let palette = app.palette;
    let locale = app.locale;
    let ctx = ui.ctx().clone();
    let rows = &page.rows;
    let mut selected: HashSet<String> = ui
        .data(|data| data.get_temp(selected_id()))
        .unwrap_or_default();
    selected.retain(|key| page.places.contains_key(key));
    // The panel coloring several at once is for what was ticked as it
    // opened: it closes once that changes, or one of them is gone.
    if let Some(open) = item_colour::open_now(&ctx)
        && !open.keys.is_empty()
        && (open.keys.len() != selected.len()
            || open.keys.iter().any(|key| !selected.contains(key)))
    {
        item_colour::close_if_open(app, &ctx);
    }
    if rows.is_empty() {
        theme::text(
            ui,
            // Translators: On the Colors page, while the Library has no
            // folder or playlist to color.
            gettext(locale, "No folders or playlists yet."),
            theme::regular(13.0),
            palette.secondary,
        );
        ui.add_space(10.0);
        ui.data_mut(|data| data.remove::<HashSet<String>>(selected_id()));
        return;
    }
    if !selected.is_empty() {
        selection_bar(app, ui, &mut selected);
        ui.add_space(8.0);
    }
    ui.spacing_mut().item_spacing.y = 4.0;
    if app.phone {
        // A phone's page scrolls the rows itself (round 178): a list that
        // scrolled within it would keep a drag that starts on it, and the
        // page couldn't move. Only the rows in view are drawn.
        for row in rows {
            let at =
                egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ROW_HEIGHT));
            if ui.is_rect_visible(at) {
                item_row(app, ui, row, &mut selected);
            } else {
                ui.allocate_space(at.size());
            }
        }
    } else {
        egui::ScrollArea::vertical()
            .id_salt("colours-page-rows")
            .max_height(440.0)
            .auto_shrink([false, true])
            .show_rows(ui, ROW_HEIGHT, rows.len(), |ui, range| {
                for row in &rows[range] {
                    item_row(app, ui, row, &mut selected);
                }
            });
    }
    ui.add_space(10.0);
    ui.data_mut(|data| data.insert_temp(selected_id(), selected));
}

/// The bar over the rows while some are ticked: how many, Color selected…,
/// Automatic and Clear selection.
fn selection_bar(app: &mut App, ui: &mut egui::Ui, selected: &mut HashSet<String>) {
    let palette = app.palette;
    let locale = app.locale;
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.accent))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                // Translators: On the Colors page: how many folders and
                // playlists are ticked to color at once.
                let count = gettext(locale, "Selected: {count}")
                    .replace("{count}", &selected.len().to_string());
                theme::text(ui, count.as_str(), theme::semibold(13.0), palette.text);
                ui.add_space(4.0);
                let mut keys: Vec<String> = selected.iter().cloned().collect();
                keys.sort();
                // Translators: On the Colors page: opens the color panel, and
                // the color chosen there goes to every folder and playlist
                // ticked.
                let colour = gettext(locale, "Color selected…");
                let response = theme::soft_button(ui, &palette, Some(Icon::Brush), &colour, false);
                if response.clicked() {
                    item_colour::open_several(app, ui.ctx(), keys.clone(), count, response.rect);
                }
                // Translators: On the Colors page: gives every folder and
                // playlist ticked back the color the map gives it.
                let automatic = pgettext(locale, "color", "Automatic");
                if theme::soft_button(ui, &palette, None, &automatic, false).clicked() {
                    app.actions.push(Action::SetColours {
                        keys,
                        colour: None,
                        token: None,
                    });
                }
                // Translators: On the Colors page: unticks every folder and
                // playlist.
                let clear = gettext(locale, "Clear selection");
                if theme::soft_button(ui, &palette, None, &clear, false).clicked() {
                    selected.clear();
                }
            });
        });
}

/// One folder's or playlist's row.
fn item_row(app: &mut App, ui: &mut egui::Ui, row: &ColourRow, selected: &mut HashSet<String>) {
    let palette = app.palette;
    let locale = app.locale;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), palette.surface);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("colours-row", &row.key))
            .max_rect(rect.shrink2(vec2(10.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let ui = &mut child;
    ui.spacing_mut().item_spacing.x = 8.0;
    let ticked = selected.contains(&row.key);
    // Translators: For screen readers: the box that ticks a folder or a
    // playlist on the Colors page, to color several at once. {name} is its
    // name.
    let tick = gettext(locale, "Select {name}").replace("{name}", &row.name);
    if tick_box(ui, &palette, ticked, &tick).clicked() {
        if ticked {
            selected.remove(&row.key);
        } else {
            selected.insert(row.key.clone());
        }
    }
    ui.add_space(row.nesting as f32 * 20.0);
    let own = app.settings.item_colours.get(&row.key).cloned();
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let more = theme::icon_button(
            ui,
            Icon::Ellipsis,
            16.0,
            palette.secondary,
            palette.text,
            &gettext(locale, "More"),
        );
        egui::Popup::menu(&more)
            .frame(widgets::menu_frame(&palette))
            .show(|ui| {
                item_colour::menu_item(app, ui, &more, row.key.clone(), &row.name, false);
                // Translators: In a folder's or a playlist's menu on the
                // Colors page: drops its own color, so it takes the one the
                // map gives it.
                let automatic = pgettext(locale, "color", "Automatic");
                if own.is_some() && widgets::menu_item(ui, &palette, None, &automatic) {
                    app.actions.push(Action::ClearItemColour(row.key.clone()));
                }
            });
        // The code, or Automatic, as wide on every row, so the swatches
        // line up.
        ui.allocate_ui_with_layout(
            vec2(96.0, ROW_HEIGHT),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let code = own
                    .clone()
                    .unwrap_or_else(|| pgettext(locale, "color", "Automatic").into_owned());
                theme::text(ui, code, theme::regular(12.5), palette.secondary);
            },
        );
        let label = gettext(locale, "Color of {name}").replace("{name}", &row.name);
        let swatch = colour_button(ui, &palette, row.colour, &label);
        if swatch.clicked() {
            item_colour::open(
                app,
                ui.ctx(),
                row.key.clone(),
                row.name.clone(),
                swatch.rect,
            );
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let font = if row.nesting == 0 {
                theme::semibold(14.0)
            } else {
                theme::medium(14.0)
            };
            theme::text(ui, row.name.as_str(), font, palette.text);
        });
    });
}

/// A box to tick, named `label` for screen readers.
pub(crate) fn tick_box(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    ticked: bool,
    label: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), ticked, label)
    });
    if ui.is_rect_visible(rect) {
        let inner = rect.shrink(1.0);
        if ticked {
            ui.painter()
                .rect_filled(inner, CornerRadius::same(4), palette.accent);
            Icon::Check
                .image(palette.on_accent, 14.0)
                .paint_at(ui, inner.shrink(1.0));
        } else {
            let edge = if response.hovered() {
                palette.text
            } else {
                palette.secondary
            };
            ui.painter().rect_stroke(
                inner,
                CornerRadius::same(4),
                Stroke::new(1.5, edge),
                egui::StrokeKind::Inside,
            );
        }
    }
    theme::focus_ring(ui, &response);
    response
}

/// A square of a folder's or a playlist's color, pressed to choose
/// another; only an outline where it has none.
fn colour_button(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    colour: Option<Color32>,
    label: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    if ui.is_rect_visible(rect) {
        let square = rect.shrink(2.0);
        match colour {
            Some(colour) => {
                ui.painter()
                    .rect_filled(square, CornerRadius::same(5), colour);
            }
            None => {
                ui.painter().rect_stroke(
                    square,
                    CornerRadius::same(5),
                    Stroke::new(1.0, palette.outline),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if response.hovered() {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.5, palette.text),
                egui::StrokeKind::Inside,
            );
        }
    }
    theme::focus_ring(ui, &response);
    response
}

/// Up to [`CARD_SWATCHES`] of the colors in `colours`, each once, in the
/// Library's order first, then those of what isn't in it.
fn swatches(page: &PageRows, colours: &BTreeMap<String, String>) -> Vec<Color32> {
    let mut in_order: Vec<(usize, &String)> = colours
        .iter()
        .map(|(key, colour)| (page.places.get(key).copied().unwrap_or(usize::MAX), colour))
        .collect();
    in_order.sort_by_key(|(at, _)| *at);
    let mut found: Vec<Color32> = Vec::new();
    for colour in in_order
        .into_iter()
        .filter_map(|(_, colour)| item_colour::parse_colour(colour))
    {
        if found.len() == CARD_SWATCHES {
            break;
        }
        if !found.contains(&colour) {
            found.push(colour);
        }
    }
    found
}

/// A palette's card on the page.
struct Card {
    choice: PaletteChoice,
    name: String,
    swatches: Vec<Color32>,
    in_use: bool,
}

/// The palettes section: a card for each saved palette, the one in use
/// outlined, then the built-in ones; pressing one switches to it. Under
/// them, Save as new palette and Import a file….
pub(crate) fn palettes(app: &mut App, ui: &mut egui::Ui, page: &PageRows) {
    let locale = app.locale;
    let in_use = app.settings.colour_palette_in_use;
    let mut cards: Vec<Card> = app
        .settings
        .colour_palettes
        .iter()
        .map(|saved| Card {
            choice: PaletteChoice::Saved(saved.id),
            name: saved.name.clone(),
            swatches: swatches(page, held(&app.settings, saved)),
            in_use: in_use == Some(saved.id),
        })
        .collect();
    let set = |colours: &[&str]| -> Vec<Color32> {
        colours
            .iter()
            .filter_map(|colour| item_colour::parse_colour(colour))
            .collect()
    };
    for (choice, colours) in [
        (PaletteChoice::Sunset, set(&SUNSET)),
        (PaletteChoice::SeaGlass, set(&SEA_GLASS)),
        (PaletteChoice::Automatic, set(&RAINBOW)),
    ] {
        cards.push(Card {
            name: choice_name(locale, &choice),
            choice,
            swatches: colours,
            in_use: false,
        });
    }
    if !egui::Popup::is_any_open(ui.ctx()) {
        ui.data_mut(|data| data.remove::<u64>(deleting_id()));
    }
    // One under another, as wide as the section.
    let width = ui.available_width();
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 10.0;
        for card in &cards {
            palette_card(app, ui, card, width);
        }
    });
    ui.add_space(12.0);
    naming_line(app, ui);
    ui.add_space(10.0);
}

/// A palette's card: its name, "(in use)" on the one in use, which is
/// outlined, and its colors; a saved one has a menu with Rename, Export
/// this palette… and Delete.
fn palette_card(app: &mut App, ui: &mut egui::Ui, card: &Card, width: f32) {
    let palette = app.palette;
    let locale = app.locale;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 76.0), Sense::click());
    let title = if card.in_use {
        // Translators: On the Colors page: the card of the palette in use.
        // {name} is its name.
        gettext(locale, "{name} (in use)").replace("{name}", &card.name)
    } else {
        card.name.clone()
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &title));
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() {
            palette.surface_hover
        } else {
            palette.surface
        };
        let stroke = if card.in_use {
            Stroke::new(2.0, palette.accent)
        } else {
            Stroke::new(1.0, palette.outline)
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(10),
            fill,
            stroke,
            egui::StrokeKind::Inside,
        );
        let room = rect.width() - 28.0 - if card.saved() { 30.0 } else { 0.0 };
        let mut job = egui::text::LayoutJob::simple_singleline(
            title.clone(),
            theme::semibold(14.0),
            palette.text,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(10.0));
        let galley = ui.painter().layout_job(job);
        ui.painter()
            .galley(rect.left_top() + vec2(14.0, 12.0), galley, palette.text);
        for (at, colour) in card.swatches.iter().enumerate() {
            let square = Rect::from_min_size(
                rect.left_top() + vec2(14.0 + at as f32 * 28.0, 38.0),
                vec2(22.0, 22.0),
            );
            if square.right() > rect.right() - 10.0 {
                break;
            }
            ui.painter()
                .rect_filled(square, CornerRadius::same(5), *colour);
        }
    }
    theme::focus_ring(ui, &response);
    if response.clicked() {
        app.actions.push(Action::UsePalette(card.choice.clone()));
    }
    let PaletteChoice::Saved(id) = card.choice else {
        return;
    };
    let name = &card.name;
    let spot = Rect::from_min_size(rect.right_top() + vec2(-36.0, 6.0), vec2(30.0, 30.0));
    let more = ui
        .scope_builder(egui::UiBuilder::new().max_rect(spot), |ui| {
            theme::icon_button(
                ui,
                Icon::Ellipsis,
                16.0,
                palette.secondary,
                palette.text,
                &gettext(locale, "More"),
            )
        })
        .inner;
    let deleting = ui.data(|data| data.get_temp::<u64>(deleting_id())) == Some(id);
    egui::Popup::menu(&more)
        .frame(widgets::menu_frame(&palette))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            if widgets::menu_item(ui, &palette, Some(Icon::Pencil), &gettext(locale, "Rename")) {
                ui.data_mut(|data| {
                    data.insert_temp(
                        naming_id(),
                        Naming {
                            from: Some(id),
                            text: name.clone(),
                            focused: false,
                        },
                    );
                });
                ui.close();
            }
            // A phone has no dialogs to choose files with.
            // Translators: In a saved palette's menu on the Colors page:
            // saves it as a file, to keep or share.
            if !cfg!(target_os = "android")
                && widgets::menu_item(
                    ui,
                    &palette,
                    Some(Icon::ExternalLink),
                    &gettext(locale, "Export this palette…"),
                )
            {
                app.actions.push(Action::ExportPalette(id));
                ui.close();
            }
            let delete = if deleting {
                // Translators: In a saved palette's menu on the Colors page,
                // once Delete was pressed: pressed again, it deletes it.
                pgettext(locale, "palette", "Delete?")
            } else {
                gettext(locale, "Delete")
            };
            if widgets::menu_item(ui, &palette, Some(Icon::Trash), &delete) {
                if deleting {
                    app.actions.push(Action::DeletePalette(id));
                    ui.data_mut(|data| data.remove::<u64>(deleting_id()));
                    ui.close();
                } else {
                    ui.data_mut(|data| data.insert_temp(deleting_id(), id));
                }
            }
        });
}

impl Card {
    fn saved(&self) -> bool {
        matches!(self.choice, PaletteChoice::Saved(_))
    }
}

/// Under the cards: Save as new palette and Import a file…, or, while a
/// palette is being named or renamed, its name's field with Save and
/// Cancel.
fn naming_line(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let naming = ui.data(|data| data.get_temp::<Naming>(naming_id()));
    let Some(mut naming) = naming else {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            // Translators: On the Colors page: keeps the colors there are
            // now as a palette of their own, which is then in use.
            let save = gettext(locale, "Save as new palette");
            if theme::pill_button(ui, &palette, &save, true).clicked() {
                let text = new_name(app);
                ui.data_mut(|data| {
                    data.insert_temp(
                        naming_id(),
                        Naming {
                            from: None,
                            text,
                            focused: false,
                        },
                    );
                });
            }
            // A phone has no dialogs to choose files with.
            if !cfg!(target_os = "android") {
                // Translators: On the Colors page: adds a palette from a
                // file, without using it yet.
                let import = gettext(locale, "Import a file…");
                if theme::soft_button(ui, &palette, None, &import, false).clicked() {
                    app.actions.push(Action::ImportPalette);
                }
            }
        });
        return;
    };
    let (mut save, mut cancel) = (false, false);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        let label = theme::text(
            ui,
            gettext(locale, "Name"),
            theme::regular(13.0),
            palette.secondary,
        );
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut naming.text)
                    .char_limit(NAME_MOST)
                    .desired_width(220.0)
                    .font(theme::regular(13.0)),
            )
            .labelled_by(label.id);
        if !naming.focused {
            field.request_focus();
            naming.focused = true;
        }
        if field.lost_focus() {
            if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                save = true;
            } else if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                cancel = true;
            }
        }
        if theme::pill_button(ui, &palette, &gettext(locale, "Save"), true).clicked() {
            save = true;
        }
        if theme::soft_button(ui, &palette, None, &gettext(locale, "Cancel"), false).clicked() {
            cancel = true;
        }
    });
    if save && !clean_name(&naming.text).is_empty() {
        app.actions.push(match naming.from {
            Some(id) => Action::RenamePalette {
                id,
                to: naming.text,
            },
            None => Action::SavePaletteAs(naming.text),
        });
        ui.data_mut(|data| data.remove::<Naming>(naming_id()));
    } else if cancel {
        ui.data_mut(|data| data.remove::<Naming>(naming_id()));
    } else {
        ui.data_mut(|data| data.insert_temp(naming_id(), naming));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A palette's file round-trips: what is exported reads back the same.
    #[test]
    fn a_palette_file_reads_back_as_it_was_written() {
        let colours: BTreeMap<String, String> = [
            ("folder:f1".to_string(), "#E85AB4".to_string()),
            ("spotify:playlist:pl4".to_string(), "#3366FF".to_string()),
        ]
        .into();
        let text = palette_file("Mine \"best\"", &colours);
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["sirensong_palette"], 1);
        let read = read_palette_file(text.as_bytes()).unwrap();
        assert_eq!(read.name, "Mine \"best\"");
        assert_eq!(read.colours, colours);
        assert_eq!(file_name("Mine/best: 2"), "Mine-best- 2.json");
        assert_eq!(file_name("///"), "---.json");
        assert_eq!(file_name("  "), "palette.json");
    }

    /// A file that is too big, isn't a palette, or holds a bad key, a bad
    /// color, too long a name or too many colors is refused; a good one is
    /// read, its colors in capitals, keys this Library doesn't hold kept.
    #[test]
    fn a_palette_file_is_checked_before_it_is_added() {
        let file = |name: &str, entries: &str| {
            format!(r#"{{"sirensong_palette":1,"name":"{name}","colours":{{{entries}}}}}"#)
        };
        let good = file(
            "Night",
            r##""folder:gone":"#e85ab4","spotify:playlist:x":"#3366FF""##,
        );
        let read = read_palette_file(good.as_bytes()).unwrap();
        assert_eq!(read.name, "Night");
        assert_eq!(read.colours["folder:gone"], "#E85AB4");
        assert_eq!(read.colours["spotify:playlist:x"], "#3366FF");
        let bad = |text: &str| read_palette_file(text.as_bytes()).unwrap_err();
        assert_eq!(bad("not json"), FileError::NotAPalette);
        assert_eq!(bad("[]"), FileError::NotAPalette);
        assert_eq!(
            bad(r#"{"sirensong_palette":2,"colours":{}}"#),
            FileError::NotAPalette,
            "another version"
        );
        assert_eq!(bad(r#"{"name":"x","colours":{}}"#), FileError::NotAPalette);
        assert_eq!(bad(r#"{"sirensong_palette":1}"#), FileError::NotAPalette);
        for colour in ["#E85AB", "E85AB4", "#E85AB4FF", "#GGGGGG", "pink"] {
            let text = file("x", &format!(r#""folder:f1":"{colour}""#));
            assert_eq!(bad(&text), FileError::BadColour, "{colour}");
        }
        assert_eq!(
            bad(&file("x", r#""folder:f1":5"#)),
            FileError::BadColour,
            "a number"
        );
        for key in [
            "spotify:album:a",
            "folder:",
            "f1",
            "spotify:playlist:a b",
            "",
        ] {
            let text = file("x", &format!(r##""{key}":"#E85AB4""##));
            assert_eq!(bad(&text), FileError::BadKey, "{key}");
        }
        assert_eq!(bad(&file(&"n".repeat(61), "")), FileError::LongName);
        assert!(read_palette_file(file(&"n".repeat(60), "").as_bytes()).is_ok());
        let many = |count: usize| {
            (0..count)
                .map(|at| format!(r##""folder:f{at}":"#E85AB4""##))
                .collect::<Vec<_>>()
                .join(",")
        };
        assert!(read_palette_file(file("x", &many(ENTRIES_MOST)).as_bytes()).is_ok());
        assert_eq!(bad(&file("x", &many(ENTRIES_MOST + 1))), FileError::TooMany);
        let big = file("x", &" ".repeat(FILE_MOST));
        assert_eq!(bad(&big), FileError::TooBig);
        for error in [
            FileError::TooBig,
            FileError::NotAPalette,
            FileError::LongName,
            FileError::TooMany,
            FileError::BadKey,
            FileError::BadColour,
        ] {
            let message = error.message(crate::i18n::Locale::English);
            assert!(!message.contains('{'), "{message}");
        }
        assert!(
            FileError::TooBig
                .message(crate::i18n::Locale::English)
                .contains("256 KB")
        );
    }

    /// Names: a number goes after one already taken, and what is typed is
    /// trimmed and cut to the longest a name may be.
    #[test]
    fn palette_names_are_kept_apart_and_cleaned() {
        let saved = |name: &str| SavedPalette {
            id: 0,
            name: name.into(),
            colours: BTreeMap::new(),
        };
        let palettes = [saved("Mine"), saved("Mine 2")];
        assert_eq!(unique_name(&palettes, "Mine"), "Mine 3");
        assert_eq!(unique_name(&palettes, "Night"), "Night");
        // A name as long as a name may be stays so with its number.
        let long = "n".repeat(NAME_MOST);
        let palettes = [saved(&long)];
        let other = unique_name(&palettes, &long);
        assert_eq!(other.chars().count(), NAME_MOST);
        assert!(other.ends_with(" 2"), "{other}");
        assert_eq!(clean_name("  Night\n "), "Night");
        assert_eq!(clean_name(&"n".repeat(70)).chars().count(), NAME_MOST);
    }
}
