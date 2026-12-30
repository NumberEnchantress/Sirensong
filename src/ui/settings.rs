//! The Settings page.

use egui::{Align, CornerRadius, Frame, Layout, Margin, Stroke, Vec2, vec2};

use crate::app::App;
use crate::i18n::{gettext, ngettext, pgettext};
use crate::model::{Action, Dialog, SettingsCategory};
use crate::settings::{LanguageChoice, ProxyMode, ThemeChoice};
use crate::theme::{self, Icon, Palette};
use crate::winamp::SkinKind;

use super::widgets;

const PLAYBACK_DIRTY_ID: &str = "playback-settings-dirty";
pub(crate) const PERSONAL_APP_FOCUS_ID: &str = "focus-personal-app-setup";
/// Set by the Shuffle button's menu: the page scrolls to the Shuffle section.
pub(crate) const SHUFFLE_FOCUS_ID: &str = "focus-shuffle-settings";
const SETTINGS_FILTER_ID: &str = "settings-filter";
/// How wide Vacuum's field for a seed of your own is.
const SEED_FIELD_WIDTH: f32 = 240.0;
/// The page at least this wide lists the categories beside the settings;
/// narrower, above them.
const CATEGORY_LIST_WIDE: f32 = 700.0;
/// How wide the list of categories is beside the settings.
const CATEGORY_LIST_WIDTH: f32 = 180.0;
/// The space above and below the list while it stays at the top.
const STUCK_PADDING: f32 = 8.0;

/// While a search shows every category, each one's name above its first
/// match.
struct CategoryHeading {
    searching: bool,
    last: Option<SettingsCategory>,
}

impl CategoryHeading {
    fn show(
        &mut self,
        ui: &mut egui::Ui,
        palette: &Palette,
        locale: crate::i18n::Locale,
        category: SettingsCategory,
    ) {
        if !self.searching || self.last == Some(category) {
            return;
        }
        self.last = Some(category);
        ui.add_space(12.0);
        theme::text(
            ui,
            category.label(locale),
            theme::medium(13.0),
            palette.secondary,
        );
    }
}

fn category_icon(category: SettingsCategory) -> Icon {
    match category {
        SettingsCategory::Listening => Icon::Headphones,
        SettingsCategory::LibraryHome => Icon::Library,
        SettingsCategory::Search => Icon::Search,
        SettingsCategory::Look => Icon::Brush,
        SettingsCategory::Colors => Icon::Palette,
        SettingsCategory::Privacy => Icon::EyeOff,
        SettingsCategory::System => Icon::Monitor,
        SettingsCategory::RecyclingBin => Icon::Trash,
    }
}

/// The categories, the one shown filled: a column beside the settings when
/// `wide`, which stays at the top of the view once the page scrolls, or a
/// wrapping row above them. Choosing one while searching ends the search.
fn category_list(app: &mut App, ui: &mut egui::Ui, wide: bool, searching: bool) {
    let palette = app.palette;
    let locale = app.locale;
    let current = app.settings_category;
    let mut chosen = None;
    let mut draw = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for category in SettingsCategory::ALL {
            let label = category.label(locale);
            let selected = !searching && category == current;
            let response = if wide {
                // A row the list's width: its icon and name, the one shown
                // filled, as the sidebar's Home and Search are.
                let (rect, response) =
                    ui.allocate_exact_size(vec2(CATEGORY_LIST_WIDTH, 34.0), egui::Sense::click());
                if ui.is_rect_visible(rect) {
                    let fill = if selected {
                        palette.surface
                    } else if response.hovered() {
                        palette.surface_hover.gamma_multiply(0.6)
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
                    let colour = if selected || response.hovered() {
                        palette.text
                    } else {
                        palette.secondary
                    };
                    let icon = egui::Rect::from_center_size(
                        egui::pos2(rect.left() + 20.0, rect.center().y),
                        vec2(16.0, 16.0),
                    );
                    category_icon(category)
                        .image(colour, 16.0)
                        .paint_at(ui, icon);
                    ui.painter().text(
                        egui::pos2(rect.left() + 38.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        label.as_ref(),
                        if selected {
                            theme::bold(14.0)
                        } else {
                            theme::medium(14.0)
                        },
                        colour,
                    );
                }
                theme::focus_ring(ui, &response);
                response
            } else {
                theme::soft_button(
                    ui,
                    &palette,
                    Some(category_icon(category)),
                    &label,
                    selected,
                )
            };
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::RadioButton,
                    true,
                    selected,
                    label.as_ref(),
                )
            });
            if response.clicked() {
                chosen = Some(category);
            }
        }
    };
    if wide {
        let list = ui
            .allocate_ui_with_layout(
                vec2(CATEGORY_LIST_WIDTH, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(CATEGORY_LIST_WIDTH);
                    draw(ui);
                },
            )
            .response
            .rect;
        // Once the page scrolls past it, the list stays at the top of the
        // page's view, beside the settings.
        let view = ui.clip_rect();
        if list.top() < view.top() {
            let ctx = ui.ctx().clone();
            egui::Area::new(egui::Id::new("settings-categories-stuck"))
                .fixed_pos(egui::pos2(list.left(), view.top()))
                .order(egui::Order::Middle)
                .constrain(false)
                .show(&ctx, |ui| {
                    Frame::new()
                        .fill(palette.window)
                        .inner_margin(Margin::symmetric(0, STUCK_PADDING as i8))
                        .show(ui, |ui| {
                            ui.set_width(CATEGORY_LIST_WIDTH);
                            ui.with_layout(Layout::top_down(Align::Min), |ui| draw(ui));
                        });
                });
        }
    } else {
        ui.horizontal_wrapped(|ui| draw(ui));
        ui.add_space(4.0);
    }
    if let Some(category) = chosen {
        if searching {
            clear_search(ui.ctx());
        }
        app.actions.push(Action::SetSettingsCategory(category));
    }
}

/// Takes the row at `index` for another section, leaving one that never
/// shows or matches in its place.
fn take<'a>(rows: &mut [RowText<'a>], index: usize) -> RowText<'a> {
    std::mem::replace(&mut rows[index], RowText::new("", "").when(false))
}

/// Where the settings search text is kept, for the top bar to edit when it
/// searches the settings.
pub(crate) fn settings_filter_id() -> egui::Id {
    egui::Id::new(SETTINGS_FILTER_ID)
}

use super::skin_cards::{self, Card};
use crate::skin_previews::BUILT_IN;

/// Whether a settings row matches the filter query (case-insensitive).
/// An empty query matches everything, so the page reads exactly as
/// before when the search field is empty.
pub(crate) fn row_matches(needle: &str, title: &str, description: &str) -> bool {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() {
        return true;
    }
    title.to_lowercase().contains(&needle) || description.to_lowercase().contains(&needle)
}

/// Text shared by section selection and the rendered row. Conditional rows
/// participate only on the platforms and account states where they exist.
pub(super) struct RowText<'a> {
    title: std::borrow::Cow<'a, str>,
    description: std::borrow::Cow<'a, str>,
    available: bool,
    /// Why another setting leaves this one nothing to do: the row is
    /// greyed out with this under its description.
    needs: Option<std::borrow::Cow<'a, str>>,
}

impl<'a> RowText<'a> {
    pub(super) fn new(
        title: impl Into<std::borrow::Cow<'a, str>>,
        description: impl Into<std::borrow::Cow<'a, str>>,
    ) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
            available: true,
            needs: None,
        }
    }

    pub(super) fn when(mut self, available: bool) -> Self {
        self.available = available;
        self
    }

    fn matches(&self, needle: &str, section: &str) -> bool {
        self.available
            && (needle.is_empty()
                || section.to_lowercase().contains(needle)
                || row_matches(needle, &self.title, &self.description))
    }
}

/// The guide to writing a palette file for the themes folder.
/// The Funnel browser extension's page, linked under the Funnel settings.
const FUNNEL_EXTENSION_URL: &str = "https://github.com/NumberEnchantress/Funnel-ext";
const THEMES_GUIDE_URL: &str = "https://spotifast.rocks/settings-and-files/#custom-themes";
/// A chip of the equalizer's presets, by its group and place there.
#[derive(Clone, Copy, PartialEq)]
enum EqChip {
    BuiltIn(usize),
    Spotify(usize),
    Yours(usize),
    None,
}

/// Saving the equalizer as a named preset, deleting the saved preset
/// that is in use (#702), and importing Spotify's.
fn eq_preset_controls(app: &mut App, ui: &mut egui::Ui, current: Option<&str>) {
    let palette = app.palette;
    let locale = app.locale;
    let name_id = ui.make_persistent_id("eq-preset-name");
    let mut name = ui.data(|data| data.get_temp::<String>(name_id).unwrap_or_default());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        let field = Frame::new()
            .fill(palette.surface)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                widgets::text_edit(
                    ui,
                    locale,
                    egui::TextEdit::singleline(&mut name)
                        .hint_text(gettext(locale, "Preset name"))
                        .font(theme::regular(14.0))
                        .frame(egui::Frame::NONE)
                        .desired_width(160.0),
                )
            })
            .inner;
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let ready = !name.trim().is_empty();
        let saved = ui
            .add_enabled_ui(ready, |ui| {
                theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Plus),
                    &gettext(locale, "Save preset"),
                    false,
                )
            })
            .inner
            .clicked();
        if ready && (saved || entered) {
            app.actions
                .push(Action::SaveEqPreset(name.trim().to_string()));
            name.clear();
        }
        if let Some(current) = current
            && theme::soft_button(
                ui,
                &palette,
                Some(Icon::Trash),
                // Translators: {name} is the name of an equalizer preset the user saved.
                &gettext(locale, "Delete “{name}”").replace("{name}", current),
                false,
            )
            .clicked()
        {
            app.actions
                .push(Action::DeleteEqPreset(current.to_string()));
        }
        // Reads Spotify's app only when asked, for the signed-in account.
        // A direct child of the row, so it wraps below when the row is full.
        if app.user_id().is_some()
            && theme::soft_button(
                ui,
                &palette,
                Some(Icon::Refresh),
                // Translators: Reads the equalizer presets saved in Spotify's desktop app on this computer.
                &gettext(locale, "Import from Spotify"),
                false,
            )
            .clicked()
        {
            app.actions.push(Action::ImportSpotifyEqPresets);
        }
    });
    ui.data_mut(|data| data.insert_temp(name_id, name));
}

/// The GitHub release page of the running version, opened by About's
/// Release notes button. Every release is tagged `v` and its version.
fn release_notes_url() -> String {
    format!(
        "{}/releases/tag/v{}",
        crate::updates::REPOSITORY,
        crate::updates::VERSION
    )
}

/// A shuffle mode's name, in Settings and the Shuffle button's menu.
pub(crate) fn shuffle_mode_label(
    locale: crate::i18n::Locale,
    mode: crate::settings::ShuffleMode,
) -> String {
    use crate::settings::ShuffleMode;
    match mode {
        // Translators: A shuffle mode: Spotify's own way of shuffling.
        ShuffleMode::Spotify => pgettext(locale, "shuffle mode", "Spotify").into_owned(),
        // Translators: A shuffle mode: every order of the songs is as likely as any other.
        ShuffleMode::Even => pgettext(locale, "shuffle mode", "Even").into_owned(),
        // Translators: A shuffle mode: by rules the listener sets.
        ShuffleMode::Custom => pgettext(locale, "shuffle mode", "Custom").into_owned(),
    }
}

/// Said where the shuffle modes are offered while another device plays.
pub(crate) fn shuffle_elsewhere_note(locale: crate::i18n::Locale) -> String {
    // Translators: Under the shuffle modes, while another device plays. Even and Custom are shuffle modes.
    gettext(
        locale,
        "Even and Custom work when playing on this computer. Other devices shuffle their own way.",
    )
    .into_owned()
}

/// `shuffle_elsewhere_note`, wrapped to the room there is.
pub(crate) fn shuffle_elsewhere(ui: &mut egui::Ui, palette: &Palette, locale: crate::i18n::Locale) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(shuffle_elsewhere_note(locale))
                .font(theme::regular(13.0))
                .color(palette.secondary),
        )
        .wrap()
        .selectable(false),
    );
}

/// A row of choices laid out as soft buttons, right to left as the other
/// choice rows are. Returns the choice clicked, if any.
fn choice_buttons<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    palette: &Palette,
    choices: &[(T, String)],
    current: T,
) -> Option<T> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (value, label) in choices.iter().rev() {
            let selected = current == *value;
            let response = theme::soft_button(ui, palette, None, label, selected);
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, &**label)
            });
            if response.clicked() && !selected {
                picked = Some(*value);
            }
        }
    });
    picked
}

fn choices_width<T>(ui: &egui::Ui, choices: &[(T, String)]) -> f32 {
    choices
        .iter()
        .map(|(_, label)| theme::soft_button_width(ui, label))
        .sum::<f32>()
        + 6.0 * choices.len().saturating_sub(1) as f32
}

/// A reason a row is greyed out: it needs `setting` on.
fn needs_on(locale: crate::i18n::Locale, setting: &str) -> std::borrow::Cow<'static, str> {
    // Translators: Under a greyed-out setting. {setting} is the name of the setting it depends on.
    gettext(locale, "Needs {setting}.")
        .replace("{setting}", setting)
        .into()
}

/// A reason a row is greyed out: `setting` being on turns it off.
fn off_while(locale: crate::i18n::Locale, setting: &str) -> std::borrow::Cow<'static, str> {
    // Translators: Under a greyed-out setting. {setting} is the name of the setting that turns it off.
    gettext(locale, "Off while {setting} is on.")
        .replace("{setting}", setting)
        .into()
}

/// A reason a row is greyed out: it needs `setting` set to `choice`.
fn needs_choice(
    locale: crate::i18n::Locale,
    setting: &str,
    choice: &str,
) -> std::borrow::Cow<'static, str> {
    // Translators: Under a greyed-out setting. {setting} is a setting's name and {choice} one of its choices.
    gettext(locale, "Needs {setting} set to {choice}.")
        .replace("{setting}", setting)
        .replace("{choice}", choice)
        .into()
}

/// Draws a row with `add`, given the description to show: as it is, or
/// greyed out and out of reach with the reason after it while another
/// setting leaves it nothing to do.
fn row_body<R>(
    ui: &mut egui::Ui,
    row: &RowText<'_>,
    add: impl FnOnce(&mut egui::Ui, &str) -> R,
) -> R {
    let Some(reason) = &row.needs else {
        return add(ui, &row.description);
    };
    let description = if row.description.is_empty() {
        reason.to_string()
    } else {
        format!("{} {reason}", row.description)
    };
    ui.scope(|ui| {
        ui.disable();
        ui.multiply_opacity(0.6);
        add(ui, &description)
    })
    .inner
}

fn section_matches(needle: &str, title: &str, rows: &[RowText<'_>]) -> bool {
    let needle = needle.trim().to_lowercase();
    rows.iter().any(|row| row.matches(&needle, title))
}

pub(super) fn filtered_row(
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
    control: impl FnOnce(&mut egui::Ui),
) {
    if row.matches(needle, section) {
        row_body(ui, row, |ui, description| {
            widgets::setting_row(ui, palette, &row.title, description, control);
        });
    }
}

/// `filtered_row` for a row with no control.
pub(super) fn filtered_note(
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
) {
    if row.matches(needle, section) {
        row_body(ui, row, |ui, description| {
            widgets::setting_note(ui, palette, &row.title, description);
        });
    }
}

/// `filtered_row` for a control that needs `control_width` points.
fn filtered_row_sized(
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
    control_width: f32,
    control: impl FnOnce(&mut egui::Ui),
) {
    if row.matches(needle, section) {
        row_body(ui, row, |ui, description| {
            widgets::setting_row_sized(
                ui,
                palette,
                &row.title,
                description,
                control_width,
                control,
            );
        });
    }
}

/// Fills a settings slider's rail up to the handle with the accent. The
/// rail keeps the theme's colours and rounding: egui carries that fill past
/// the handle's centre by the widgets' corner radius, so a pill radius here
/// would show the accent beyond the handle.
fn slider_rail_style(style: &mut egui::Style, palette: &Palette) {
    style.visuals.selection.bg_fill = palette.accent;
    style.visuals.slider_trailing_fill = true;
}

/// Shapes a settings slider's value box like the pill-shaped buttons in the
/// other settings rows.
fn slider_value_style(style: &mut egui::Style, palette: &Palette) {
    style.visuals.widgets.inactive.bg_fill = palette.surface;
    style.visuals.widgets.hovered.bg_fill = palette.surface_hover;
    style.visuals.widgets.active.bg_fill = palette.surface_active;
    let pill = CornerRadius::same(14);
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        widget.corner_radius = pill;
    }
    style
        .text_styles
        .insert(egui::TextStyle::Button, theme::medium(13.0));
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
}

/// A settings slider with its value box beside it, where egui's own slider
/// would put it. The two are drawn apart so each keeps its own rounding;
/// `slider` and `value` set up each part for `number` over `range`.
fn setting_slider<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    palette: &Palette,
    number: &mut N,
    range: std::ops::RangeInclusive<N>,
    slider: impl FnOnce(egui::Slider<'_>) -> egui::Slider<'_>,
    value: impl FnOnce(egui::DragValue<'_>) -> egui::DragValue<'_>,
) -> egui::Response {
    ui.horizontal(|ui| {
        let moved = ui
            .scope(|ui| {
                slider_rail_style(ui.style_mut(), palette);
                ui.add(slider(egui::Slider::new(number, range.clone())).show_value(false))
            })
            .inner;
        crate::ui::phone::panes::keeps_sideways(ui.ctx(), moved.rect);
        let typed = ui
            .scope(|ui| {
                slider_value_style(ui.style_mut(), palette);
                ui.add(value(egui::DragValue::new(number).range(range)))
            })
            .inner;
        moved | typed
    })
    .inner
}

/// Forget the search text, so a flow that lands on a specific row (like
/// the Personal App setup) always finds that row visible and focusable.
pub(crate) fn clear_search(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<String>(egui::Id::new(SETTINGS_FILTER_ID)));
}
const PROXY_DIRTY_ID: &str = "proxy-settings-dirty";

/// A frame-rate dial: 30, 60, the screen's rate once known, the current rate
/// and Uncapped. Returns the rate a move lands on.
fn frame_rate_dial(
    ui: &mut egui::Ui,
    palette: &Palette,
    locale: crate::i18n::Locale,
    screen_hz: u32,
    fps: u32,
) -> Option<u32> {
    // The dial stops at the rates worth having and passes
    // through nothing in between, the way a gear lever does.
    let stops = crate::milkdrop::fps_stops(screen_hz, fps);
    let last = stops.len().saturating_sub(1);
    let mut at = stops.iter().position(|rate| *rate == fps).unwrap_or(1);
    let labels: Vec<String> = stops
        .iter()
        .map(|rate| crate::milkdrop::fps_label(locale, *rate, screen_hz))
        .collect();
    let shown = labels.clone();
    let typed = stops.clone();
    let changed = setting_slider(
        ui,
        palette,
        &mut at,
        0..=last,
        |slider| slider.step_by(1.0),
        // A drag moves one stop every twenty points.
        |value| {
            value
                .speed(0.05)
                .custom_formatter(move |value, _| {
                    shown
                        .get((value.round().max(0.0) as usize).min(shown.len() - 1))
                        .cloned()
                        .unwrap_or_default()
                })
                .custom_parser(move |text| {
                    // A rate typed in lands on the nearest stop, since
                    // the stops are all this dial can hold.
                    let text = text.trim().to_lowercase();
                    if text.starts_with("un") {
                        return Some(typed.len().saturating_sub(1) as f64);
                    }
                    let wanted: u32 = text
                        .trim_end_matches("fps")
                        .trim()
                        .split(',')
                        .next()?
                        .trim()
                        .parse()
                        .ok()?;
                    typed
                        .iter()
                        .enumerate()
                        .filter(|(_, rate)| **rate > 0)
                        .min_by_key(|(_, rate)| rate.abs_diff(wanted))
                        .map(|(index, _)| index as f64)
                })
        },
    )
    .changed();
    if changed {
        stops.get(at).copied()
    } else {
        None
    }
}

/// A line of explanation under a skin part's title, wrapped to the width
/// like a setting row's description.
fn skin_note(ui: &mut egui::Ui, palette: &Palette, text: &str) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .font(theme::regular(12.5))
                .color(palette.secondary),
        )
        .wrap(),
    );
}

/// One kind of skin inside the mini player's section: a title that stands
/// out, and what belongs to it underneath.
fn skin_part(
    ui: &mut egui::Ui,
    palette: &Palette,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        let (bar, _) = ui.allocate_exact_size(vec2(4.0, 22.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), palette.accent);
        theme::text(ui, title, theme::bold(18.0), palette.text);
    });
    ui.add_space(6.0);
    add_contents(ui);
    ui.add_space(14.0);
}

fn section(
    ui: &mut egui::Ui,
    palette: &Palette,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.add_space(10.0);
    theme::text(ui, title, theme::bold(18.0), palette.text);
    ui.add_space(8.0);
    Frame::new()
        .fill(
            palette
                .surface
                .gamma_multiply(if palette.dark { 0.7 } else { 1.0 }),
        )
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(theme::RADIUS + 2))
        // Every row leaves 10 points below itself for the next one, so the
        // bottom margin is that much less than the top one (#1037).
        .inner_margin(Margin {
            left: 20,
            right: 20,
            top: 16,
            bottom: 6,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(760.0));
            add_contents(ui);
        });
    ui.add_space(8.0);
}

/// What the local files row says: how many songs it found, or what local
/// files are for.
fn local_files_detail(app: &App) -> String {
    let locale = app.locale;
    if app.local_sources().is_empty() {
        return gettext(
            locale,
            "Play songs from folders and files on this computer, and the local files your playlists list.",
        )
        .into_owned();
    }
    match &app.local_files {
        Some((_, uris)) => ngettext(
            locale,
            // Translators: Keep {count} exactly as written. It becomes a number of songs found in local files.
            "{count} song on this computer",
            "{count} songs on this computer",
            uris.len() as u32,
        )
        .replace("{count}", &uris.len().to_string()),
        None => gettext(locale, "Looking for songs…").into_owned(),
    }
}

/// The places local files play from, under their row: each folder, which
/// can be opened or removed, and the copies of the songs added one at a
/// time, which can be opened.
fn local_files_sources(app: &mut App, ui: &mut egui::Ui, open_folder: &str) {
    let palette = app.palette;
    let locale = app.locale;
    let folders = app.settings.local_files_folders();
    let added = app
        .settings
        .local_files_added
        .then(|| app.dirs.added_songs_dir());
    let places = folders
        .into_iter()
        .map(|folder| (folder, true))
        .chain(added.map(|songs| (songs, false)));
    for (place, removable) in places {
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            theme::icon(
                ui,
                if removable {
                    Icon::Library
                } else {
                    Icon::Music
                },
                16.0,
                palette.secondary,
            );
            let name = if removable {
                place.display().to_string()
            } else {
                // Translators: The copies of the songs added to local files one at a time.
                gettext(locale, "Songs you added").into_owned()
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if removable
                    && theme::icon_button(
                        ui,
                        Icon::CircleX,
                        16.0,
                        palette.secondary,
                        palette.text,
                        // Translators: {folder} is a folder local files play from.
                        &gettext(locale, "Remove {folder}").replace("{folder}", &name),
                    )
                    .clicked()
                {
                    app.actions
                        .push(Action::RemoveLocalFilesFolder(place.clone()));
                }
                if theme::icon_button(
                    ui,
                    Icon::ExternalLink,
                    16.0,
                    palette.secondary,
                    palette.text,
                    open_folder,
                )
                .clicked()
                {
                    app.actions
                        .push(Action::OpenLocalFilesFolder(place.clone()));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(name)
                                .font(theme::regular(13.0))
                                .color(palette.secondary),
                        )
                        .truncate(),
                    );
                });
            });
        });
    }
}

/// Soloist supplies audio, while this separate Spotify approval supplies
/// library features. Reuse the existing grant without changing players.
pub(super) fn spotify_access_control(app: &mut App, ui: &mut egui::Ui) {
    use crate::backend::LocalPlayback;
    let locale = app.locale;
    let palette = app.palette;
    let (status, busy, action) = match &app.local_playback {
        LocalPlayback::Ready { .. } => (gettext(locale, "Connected"), false, None),
        LocalPlayback::Authorizing => (
            gettext(locale, "Finish authorizing in your browser."),
            true,
            None,
        ),
        LocalPlayback::Connecting => (gettext(locale, "Connecting to Spotify…"), true, None),
        LocalPlayback::WaitingForNetwork => (gettext(locale, "Waiting for network…"), true, None),
        LocalPlayback::Unavailable => ("".into(), false, Some(gettext(locale, "Authorize"))),
        LocalPlayback::Failed(_) => ("".into(), false, Some(gettext(locale, "Try again"))),
    };
    if let Some(action) = action {
        let mut response = theme::pill_button(ui, &palette, &action, true);
        if let LocalPlayback::Failed(error) = &app.local_playback {
            response = response.on_hover_text(error);
        }
        if response.clicked() {
            app.actions.push(Action::EnablePlayback);
        }
    } else {
        ui.horizontal_wrapped(|ui| {
            if busy {
                ui.add(egui::Spinner::new().size(14.0).color(palette.secondary));
            }
            let galley = crate::bidi::layout(
                ui.painter(),
                &status,
                theme::regular(13.0),
                palette.secondary,
                ui.available_width(),
                usize::MAX,
                None,
            );
            ui.add(egui::Label::new(galley));
        });
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    ui.add_space(8.0);
    theme::text(
        ui,
        gettext(locale, "Settings"),
        theme::bold(28.0),
        palette.text,
    );
    ui.add_space(4.0);
    #[cfg(feature = "demo")]
    if let Some(filter) = app.winamp.demo_settings_filter.take() {
        ui.data_mut(|data| data.insert_temp(egui::Id::new(SETTINGS_FILTER_ID), filter));
    }
    let mut filter = ui
        .data(|data| data.get_temp::<String>(egui::Id::new(SETTINGS_FILTER_ID)))
        .unwrap_or_default();
    // With the top bar searching the settings, the page needs no box of
    // its own.
    if !app.settings.settings_search_in_topbar {
        widgets::search_field(
            ui,
            &palette,
            app.locale,
            egui::Id::new("settings-search-field"),
            &mut filter,
            &gettext(locale, "Search settings"),
            ui.available_width().min(400.0),
        );
    }
    let needle = filter.trim().to_lowercase();
    ui.data_mut(|data| data.insert_temp(egui::Id::new(SETTINGS_FILTER_ID), filter));
    ui.add_space(4.0);
    let dirty_id = egui::Id::new(PLAYBACK_DIRTY_ID);
    let mut playback_dirty = ui
        .data(|data| data.get_temp::<bool>(dirty_id))
        .unwrap_or(false);
    let proxy_dirty_id = egui::Id::new(PROXY_DIRTY_ID);
    let mut proxy_dirty = ui
        .data(|data| data.get_temp::<bool>(proxy_dirty_id))
        .unwrap_or(false);
    let mut changed = false;
    let mut any_visible = false;
    let soloist = gettext(locale, "Spotify Soloist");
    let soloist_rows = super::soloist::rows(app);
    let soloist_keywords = row_matches(
        &needle,
        &soloist,
        &gettext(locale, "Playback lossless setup key download updates"),
    );

    let open_folder = gettext(locale, "Open folder");

    let wanted = app
        .settings
        .web_client_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string);
    let in_use = wanted
        .as_deref()
        .is_some_and(|wanted| app.web_app.as_deref() == Some(wanted));
    let account = gettext(locale, "Account");
    let sign_out = gettext(locale, "Sign out");
    // Translators: A setting: ask first before a read that takes many requests to Spotify.
    let ask_heavy = gettext(locale, "Ask before reading a lot from Spotify");
    // Translators: A setting: read more of the account over the built-in player's own connection to Spotify.
    let more_reads = gettext(locale, "Read more through the player's connection");
    let account_rows = [
        RowText::new(
            gettext(locale, "Spotify registration"),
            if app.shared_grant && !in_use {
                gettext(
                    locale,
                    "You're still on the shared sign-in Sirensong used before, which Spotify can stop accepting at any time. Register Sirensong to keep listening.",
                )
            } else {
                gettext(
                    locale,
                    "Sirensong connects with the Client ID you registered with Spotify.",
                )
            },
        ),
        RowText::new(
            gettext(locale, "Register Sirensong"),
            gettext(
                locale,
                "It takes about two minutes in Spotify's developer dashboard.",
            ),
        )
        .when(!in_use),
        RowText::new(
            gettext(locale, "Sirensong registered"),
            if app.shared_grant {
                gettext(
                    locale,
                    "Supported requests use your Client ID. Other requests use the shared sign-in.",
                )
            } else {
                gettext(
                    locale,
                    "Sirensong uses your Client ID for Spotify's Web API.",
                )
            },
        )
        .when(in_use),
        RowText::new(
            gettext(locale, "Authorize your Client ID"),
            gettext(
                locale,
                "Spotify opens in your browser to verify the account.",
            ),
        )
        .when(!in_use && wanted.is_some()),
        RowText::new(sign_out.clone(), account.clone()),
        RowText::new(
            ask_heavy.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Ask before reading a lot from Spotify.
                "Before something reads many pages from Spotify at once, such as Relations reading every playlist's songs, Sirensong says about how many requests it takes and asks first.",
            ),
        ),
        RowText::new(
            more_reads.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Read more through the player's connection.
                "The player's connection uses Spotify's own app ID, not yours. When Spotify refuses: a kind of read is moved there only after Spotify says your Client ID's allowance for it is used up, and only until Spotify takes it again; your playlists' saved songs come first. Of all Sirensong does, this is the closest to working around a limit. Always: the queue, whether songs are saved, song details and your playlist list are read there all the time, and the rest when Spotify refuses it. Off by default. Sirensong never changes this by itself.",
            ),
        ),
    ];

    let (status, detail, action) = match &app.local_playback {
        crate::backend::LocalPlayback::Ready { .. } => (
            pgettext(locale, "playback status", "Ready"),
            if app.phone {
                // Translators: Under the playback status Ready, on a phone.
                gettext(locale, "This phone is a Spotify Connect device.")
            } else {
                gettext(locale, "This computer is a Spotify Connect device.")
            },
            None,
        ),
        crate::backend::LocalPlayback::Authorizing => (
            pgettext(locale, "playback status", "Setting up"),
            gettext(locale, "Finish authorizing in your browser."),
            None,
        ),
        crate::backend::LocalPlayback::Connecting => (
            pgettext(locale, "playback status", "Connecting"),
            gettext(locale, "Connecting to Spotify…"),
            None,
        ),
        crate::backend::LocalPlayback::WaitingForNetwork => (
            pgettext(locale, "playback status", "Waiting for network"),
            gettext(
                locale,
                "Waiting for network connectivity to resume playback.",
            ),
            None,
        ),
        crate::backend::LocalPlayback::Failed(message) => (
            pgettext(locale, "playback status", "Unavailable"),
            message.clone().into(),
            Some(gettext(locale, "Try again")),
        ),
        crate::backend::LocalPlayback::Unavailable => (
            pgettext(locale, "playback status", "Not set up"),
            gettext(
                locale,
                "Requires Spotify Premium and a one-time browser sign-in.",
            ),
            Some(gettext(locale, "Enable playback here")),
        ),
    };
    let built_in = !app.settings.soloist_enabled;
    let audio_processing = app.audio_processing_available();
    let visualizers = app.visualizers_available();
    // Translators: A settings section: how songs play, on this computer or through Spotify Soloist.
    let playback = gettext(locale, "Playback");
    let normalize_volume = gettext(locale, "Normalize volume");
    let autoplay = gettext(locale, "Autoplay");
    let gapless = gettext(locale, "Gapless playback");
    let keep_playing = gettext(locale, "Keep music playing when the window closes");
    let update_checks = gettext(locale, "Automatic update checks");
    let audio_cache = gettext(locale, "Audio cache");
    let apply_playback = gettext(locale, "Apply and restart playback");
    let apply_playback_note = gettext(locale, "Restart local playback to apply these settings.");
    // Translators: A setting: when a downloaded update installs, which restarts the app.
    let install_updates = gettext(locale, "Install updates");
    let show_in_dock = gettext(locale, "Show in Dock");
    let start_with_computer = gettext(locale, "Start with your computer");
    let start_choice = app.start_with_computer();
    let start_detail = start_with_computer_detail(
        locale,
        app.autostart,
        start_choice,
        app.settings.keep_playing_in_background,
    );
    // A phone app has no login to start with: Android never opens it at start.
    let start_available = !cfg!(target_os = "android")
        && app
            .autostart
            .is_some_and(|state| state != fastframe_autostart::State::Unsupported);
    let mut playback_rows = [
        RowText::new(
            // Translators: {status} is a playback state such as Ready or Not set up.
            gettext(locale, "Status: {status}").replace("{status}", &status),
            detail,
        ),
        RowText::new(
            gettext(locale, "Device name"),
            if app.phone {
                // Translators: What the setting Device name is, on a phone.
                gettext(locale, "How this phone appears in Spotify Connect.")
            } else {
                gettext(locale, "How this computer appears in Spotify Connect.")
            },
        ),
        RowText::new(
            gettext(locale, "Audio quality"),
            gettext(locale, "Higher bitrates use more data and cache space."),
        ),
        RowText::new(
            normalize_volume.clone(),
            gettext(locale, "Keep loud and quiet tracks at a similar level."),
        ),
        RowText::new(
            autoplay.clone(),
            gettext(locale, "Keep playing similar songs when your music ends."),
        ),
        RowText::new(
            gapless.clone(),
            gettext(locale, "Play tracks without silence between them."),
        ),
        RowText::new(
            keep_playing.clone(),
            super::keys::platform_shortcut(
                &gettext(
                    locale,
                    "Sirensong hides to the system tray. Quit from the tray menu or with Ctrl+Q.",
                ),
                // macOS has a menu bar where the others have a tray (#1006).
                &gettext(
                    locale,
                    "Sirensong hides to the menu bar. Quit from its menu-bar icon or with Cmd+Q.",
                ),
            )
            .to_owned(),
        )
        // A phone has no tray and no window to close.
        .when(!cfg!(target_os = "android")),
        RowText::new(
            update_checks.clone(),
            if crate::updates::OFFERS_UPDATES {
                gettext(locale, "Checks GitHub once a day. No personal data is sent.")
            } else {
                gettext(locale, "Updates start once Sirensong's releases are signed.")
            },
        )
        // An Android build can't install desktop releases.
        .when(!cfg!(target_os = "android")),
        RowText::new(
            gettext(locale, "Output buffer"),
            gettext(
                locale,
                "More buffering can prevent clicks on busy computers. Less buffering makes controls respond sooner.",
            ),
        )
        .when(cfg!(windows)),
        RowText::new(
            audio_cache.clone(),
            gettext(locale, "Save downloaded audio for later playback."),
        ),
        RowText::new(apply_playback.clone(), apply_playback_note.clone()).when(playback_dirty),
        RowText::new(gettext(locale, "Playback settings applied"), "").when(!playback_dirty),
        RowText::new(
            install_updates.clone(),
            gettext(
                locale,
                "Downloads new releases in the background, then restarts Sirensong to install them at the moment you choose, or the next time it starts.",
            ),
        )
        .when(!cfg!(target_os = "android")),
        RowText::new(
            gettext(locale, "MacBook notch widget"),
            gettext(
                locale,
                "Show interactive Now Playing widget when hovering over the notch.",
            ),
        )
        .when(cfg!(target_os = "macos")),
        RowText::new(gettext(locale, "Local files"), local_files_detail(app)),
        RowText::new(
            show_in_dock.clone(),
            gettext(
                locale,
                "When off, Sirensong lives in the menu bar and leaves Cmd+Tab. Open it from its menu-bar icon.",
            ),
        )
        .when(cfg!(target_os = "macos")),
        // The macOS menu bar already draws its icon black or white to match.
        RowText::new(
            gettext(locale, "Tray icon"),
            gettext(locale, "White or black can match your panel or taskbar."),
        )
        .when(!cfg!(target_os = "macos") && !cfg!(target_os = "android")),
        RowText::new(start_with_computer.clone(), start_detail).when(start_available),
    ];
    // The built-in player's own rows show only while it plays: Soloist
    // offers none of them, so none is shown as if it could apply.
    for index in [0, 1, 2, 3, 4, 5, 8, 9, 10, 11, 14] {
        playback_rows[index].available &= built_in;
    }

    let appearance = gettext(locale, "Appearance");
    // Translators: A setting that shows the playlists on Home as an interactive map.
    let playlist_map = gettext(locale, "Playlist map on Home");
    // Translators: A setting: on the Settings page, the top bar's search box searches the settings.
    let topbar_search = gettext(locale, "Search settings from the top bar");
    let theme_title = gettext(locale, "Theme");
    let theme_guide = gettext(locale, "How to make a theme");
    let themes_folder = gettext(locale, "Open themes folder");
    let accent_from_art = gettext(locale, "Color from album art");
    let sidebar_compact = gettext(locale, "Compact library list");
    let tracklist_compact = gettext(locale, "Compact track list");
    let middle_click = gettext(locale, "Middle-click autoscroll");
    let custom_titlebar = gettext(locale, "Custom title bar");
    // Translators: A setting: with Spotifast's own title bar, show the app's version in the top bar.
    let show_version = gettext(locale, "Show version");
    // Translators: A setting: show in the top bar how many requests were sent to Spotify this quarter hour.
    let request_counter = gettext(locale, "Request counter");
    // Translators: A setting: the Queue, Lyrics and Listening activity panels may stay open side by side instead of one closing the others.
    let stack_panels = gettext(locale, "Side panels side by side");
    // Translators: A setting: more pages may stand side by side in the middle of the window, as many as fit.
    let more_panes = gettext(locale, "Allow as many panes as can fit");
    // Translators: A setting under "Allow as many panes as can fit": no limit, the panes that do not fit scroll sideways.
    let any_number_of_panes = gettext(locale, "Allow any number of panes");
    // Translators: A setting: a click in the Library opens the page in the other pane, beside the Library, instead of in the Library's own pane.
    let library_opens_beside = gettext(locale, "Library opens pages beside it");
    // Translators: A setting: turn the queue panel the other way up, the playing song on top of the queue.
    let queue_flipped = gettext(locale, "Queue the other way up");
    // Translators: A setting: ask LRCLIB, a lyrics service not run by Spotify, for lyrics Spotify does not have. LRCLIB is a name.
    let lyrics_from_lrclib = gettext(locale, "Lyrics from LRCLIB");
    // Translators: A setting: the line of lyrics being sung fills with colour word by word, as in karaoke.
    let lyrics_word_fill = gettext(locale, "Lyrics fill word by word");
    // Translators: A setting of the lyrics editor: after a lyric line's time is moved by dragging its marker on the seek bar, the song plays from a moment before that new time.
    let lyrics_play_from_moved = gettext(locale, "Play from a line's new time after moving it");
    // Translators: A setting: whether menus offer Pin to top and Unpin.
    let menu_pin = gettext(locale, "Pin in menus");
    // Translators: A setting: whether menus offer to go to a song's, playlist's, album's or artist's radio.
    let menu_radio = gettext(locale, "Radio in menus");
    // Translators: A setting: whether menus offer Open in Spotify.
    let menu_open = gettext(locale, "Open in Spotify in menus");
    let show_custom_titlebar = cfg!(target_os = "linux") || app.windows_controls_visible();
    let player_bar_vis = gettext(locale, "Player bar visualizer");
    // Translators: A setting: choosing Tree or Circles for the playlist map chooses it on Home and in the Library both.
    let same_map_layout = gettext(locale, "Same map view on Home and in the Library");
    // Translators: A setting: while Home shows the playlist map, the Library shows its list or grid instead of a second map.
    let one_map = gettext(locale, "One map at a time");
    // Translators: A setting: which results a new search shows first, all mixed or one kind.
    let search_default = gettext(locale, "Search opens on");
    // Translators: A setting: keep the results of every search on this computer.
    let search_log = gettext(locale, "Keep a search log");
    // Translators: A setting: a button on Home that opens the search log.
    let search_log_button = gettext(locale, "Search log button on Home");
    // Translators: A setting: while the playlist map is open, the Library's search box sits above the map.
    let map_search = gettext(locale, "Search box above the map");
    // Translators: A setting: searching marks what matches on the playlist map instead of filtering it.
    let map_highlight = gettext(locale, "Search marks matches on the map");
    // Translators: A setting: the playlist map turns about the pointer, and about its middle with Alt held.
    let turn_at_pointer = gettext(locale, "Turn the map about the pointer");
    // Translators: A setting: Ctrl and the scroll wheel turn the playlist map clockwise, and Shift counter-clockwise.
    let turn_reversed = gettext(locale, "Ctrl turns the map clockwise");
    // Translators: A setting: the Alt key chooses what the playlist map turns about only while it is held, instead of each press switching.
    let alt_hold = gettext(locale, "Hold Alt to turn about the pointer");
    // Translators: A setting: on the playlist map, nodes nearer the centre are drawn larger.
    let bigger_centre = gettext(locale, "Bigger nodes near the center");
    // Translators: A setting: on the playlist map, folders are drawn as coloured parts of the map, each with its own share of the rainbow, instead of plain nodes.
    let folder_bands = gettext(locale, "Folders in color on the map");
    // Translators: A setting: the playlist map's folder colours start from the top of the Library instead of from the open folder.
    let absolute_colours = gettext(locale, "Colors from the top of the Library");
    // Translators: A setting: on the playlist map, each coloured folder's part of the map is filled in behind it, not only its branches.
    let folder_backgrounds = gettext(locale, "Folder colors behind the map");
    // Translators: A setting: on the playlist map, each folder's colour stops just past what is in the folder instead of running to the edge.
    let folder_fit = gettext(locale, "Folder colors end with the folder");
    // Translators: A setting: on the playlist map's tree, a white or black box is drawn behind the playlists outside any folder.
    let loose_box = gettext(locale, "A box behind Uncategorized");
    // Translators: A setting: on the playlist map's tree, playlists outside any folder get a branch of their own.
    let loose_branch = gettext(locale, "A branch for Uncategorized");
    // Translators: A setting: on the playlist map's tree, the branch for playlists outside any folder is shorter, nearer the centre.
    let loose_near = gettext(locale, "Shorter branch for Uncategorized");
    // Translators: A setting: how the playlist map's tree lays out the playlists in a folder.
    let map_leaves = gettext(locale, "Playlists in a folder on the map");
    // Translators: A setting: the shape of the playlists and folders on the playlist map.
    let node_shape = gettext(locale, "Shape on the map");
    // Translators: A setting: folders in the Library list are marked in the same colours as on the playlist map.
    let sidebar_colours = gettext(locale, "Folder colors in the Library");
    let player_bar_vis_click = if cfg!(target_os = "android") {
        gettext(locale, "Tap player bar to change visualizer")
    } else {
        gettext(locale, "Click player bar to change visualizer")
    };
    // Translators: A setting: the seek bar under the player's buttons is drawn as the song's waveform, like SoundCloud's.
    let waveform_seek = gettext(locale, "Waveform seek bar");
    // Translators: A setting: the waveform seek bar is drawn in rainbow colours instead of the visualizers' colours.
    let waveform_rainbow = gettext(locale, "Waveform in rainbow colors");
    // Translators: A setting: the waveform seek bar spans all the room between the song and the volume, instead of a third of it.
    let waveform_full_width = gettext(locale, "Full-width waveform");
    // Translators: A setting: soft boxes of the player bar's colour stand behind its groups of controls, so they read over the visualizer.
    let player_bar_boxes = gettext(locale, "Boxes behind the player bar's controls");
    // Translators: A setting: how the player bar's visualizer and the waveform seek bar share the bar.
    let vis_with_wave = gettext(locale, "Visualizer with the waveform");
    // Translators: A setting: which end of the player bar the play, pause, previous and next buttons sit at.
    let play_buttons = gettext(locale, "Play buttons");
    // Translators: A setting: clicking or dragging the player bar's volume settles on 10 %, 20 %, 30 % and so on.
    let volume_snap = gettext(locale, "Snap the volume to tens");
    // Translators: A setting: a small box beside the player bar's volume shows its percent and takes a typed one.
    let volume_box = gettext(locale, "Volume percent box");
    // Translators: A setting: where the waveform seek bar stands in its room when it takes a third of it: at the left, in the middle or at the right.
    let waveform_place = gettext(locale, "Small waveform's place");
    // Translators: A setting: the player bar's buttons, waveform and volume take the playing album cover's colour instead of the theme's.
    let song_colours = gettext(locale, "Player bar in the song's colors");
    // Translators: A setting: the visualizers keep their full frame rate while another window has focus.
    let full_rate_unfocused = gettext(locale, "Full frame rate when unfocused");
    // Translators: A setting: the music glows as a thin moving skyline along the player bar's top edge.
    let horizon_glow = gettext(locale, "Horizon glow");
    // Translators: A setting: once the mouse has been still a while, the player bar dims and the music fills it as moving bars.
    let idle_stage = gettext(locale, "Idle stage");
    // Follow system's own light and dark palettes. Omarchy's palette already
    // follows the desktop, so they are offered only without it.
    let show_pair = app.settings.custom_theme.is_none()
        && app.settings.theme == ThemeChoice::System
        && !app.custom_themes.follows_omarchy();
    let pair_row = |base: fastframe_theme::Base| {
        let (title, usage) = match base {
            fastframe_theme::Base::Light => (
                gettext(locale, "Light mode theme"),
                gettext(
                    locale,
                    "Used while your computer is in light mode. Only light themes are listed.",
                ),
            ),
            fastframe_theme::Base::Dark => (
                gettext(locale, "Dark mode theme"),
                gettext(
                    locale,
                    "Used while your computer is in dark mode. Only dark themes are listed.",
                ),
            ),
        };
        let detail = theme::pair_detail(&app.custom_themes, locale, &app.settings.theme_pair, base);
        RowText::new(title, if detail.is_empty() { usage } else { detail })
            .when(!app.custom_themes.follows_omarchy())
    };
    let mut appearance_rows = [
        RowText::new(theme_title.clone(), {
            let detail = theme::catalog_detail(
                &app.custom_themes,
                locale,
                app.settings.custom_theme.as_deref(),
            );
            if !detail.is_empty() {
                detail
            } else if app.custom_themes.follows_omarchy() {
                gettext(locale, "Follow system uses your Omarchy colors.")
            } else {
                gettext(
                    locale,
                    "Follow system uses your desktop's light or dark appearance.",
                )
            }
        }),
        RowText::new(
            gettext(locale, "Language"),
            gettext(
                locale,
                "System follows your computer's language. Untranslated text stays in English.",
            ),
        ),
        RowText::new(
            accent_from_art.clone(),
            gettext(
                locale,
                "Use the current cover's color on pages and the player bar.",
            ),
        ),
        RowText::new(
            sidebar_compact.clone(),
            gettext(locale, "Show names without covers in the Library."),
        ),
        RowText::new(
            tracklist_compact.clone(),
            gettext(locale, "Show each track on one line without a cover."),
        ),
        RowText::new(
            gettext(locale, "Interface zoom"),
            // A phone has no keys to zoom with.
            if cfg!(target_os = "android") {
                String::new()
            } else {
                super::keys::platform_shortcut(
                    &gettext(
                        locale,
                        "Ctrl+Plus and Ctrl+Minus work anywhere; Ctrl+0 resets.",
                    ),
                    &gettext(
                        locale,
                        "Cmd+Plus and Cmd+Minus work anywhere; Cmd+0 resets.",
                    ),
                )
                .to_owned()
            },
        ),
        RowText::new(
            middle_click.clone(),
            gettext(
                locale,
                "Middle-click a list, then move the pointer to scroll it. Off by default, because a middle click usually pastes on Linux.",
            ),
        )
        .when(cfg!(target_os = "linux")),
        RowText::new(
            custom_titlebar.clone(),
            gettext(
                locale,
                "Draw Sirensong's own title bar and window buttons instead of the desktop's.",
            ),
        )
        .when(show_custom_titlebar),
        RowText::new(
            player_bar_vis.clone(),
            gettext(
                locale,
                "Show the song moving behind the player bar's controls while it plays here.",
            ),
        ),
        RowText::new(
            player_bar_vis_click.clone(),
            if cfg!(target_os = "android") {
                gettext(locale, "Allow taps on empty player bar space to cycle the visualizer.")
            } else {
                gettext(locale, "Allow clicks on empty player bar space to cycle the visualizer.")
            },
        ),
        RowText::new(
            gettext(locale, "Frame rate"),
            // A phone has neither the mini player nor MilkDrop.
            if cfg!(target_os = "android") {
                gettext(
                    locale,
                    "Lower rates use fewer resources. Uncapped draws as fast as possible.",
                )
            } else {
                gettext(
                    locale,
                    "How often the player bar and mini player visualizers draw. Lower rates use fewer resources. MilkDrop has its own.",
                )
            },
        ),
        pair_row(fastframe_theme::Base::Light),
        pair_row(fastframe_theme::Base::Dark),
        RowText::new(
            gettext(locale, "Customize colors"),
            gettext(
                locale,
                "Change any color with a picker or a hex value, see it at once, and save it as a theme of your own.",
            ),
        ),
        RowText::new(
            topbar_search.clone(),
            gettext(
                locale,
                "On this page, the search box at the top searches the settings instead of Spotify.",
            ),
        ),
        RowText::new(
            playlist_map.clone(),
            if cfg!(target_os = "android") {
                gettext(
                    locale,
                    "Show your playlists on Home as a map: each sized by its songs, linked by folder, opened with a tap.",
                )
            } else {
                gettext(
                    locale,
                    "Show your playlists on Home as a map: each sized by its songs, linked by folder, opened with a click.",
                )
            },
        ),
        RowText::new(
            show_version.clone(),
            gettext(
                locale,
                "With the custom title bar, show Spotifast's version and this fork's at the end of the top bar.",
            ),
        )
        .when(show_custom_titlebar),
        RowText::new(
            same_map_layout.clone(),
            gettext(
                locale,
                "Off, Home's map and the Library's each keep their own choice of Tree or Circles.",
            ),
        ),
        RowText::new(
            one_map.clone(),
            gettext(
                locale,
                "While Home shows the map, the Library shows its list or grid.",
            ),
        ),
        RowText::new(
            search_default.clone(),
            gettext(
                locale,
                "The results a new search shows first: all of them, or one kind.",
            ),
        ),
        RowText::new(
            map_search.clone(),
            gettext(
                locale,
                "While a map is open, the Library's search box sits above it.",
            ),
        ),
        RowText::new(
            map_highlight.clone(),
            gettext(
                locale,
                "Searching rings what matches and leaves the rest in place. Off, the search is a filter, as Zoom in and Only selected treat the others.",
            ),
        ),
        RowText::new(
            stack_panels.clone(),
            gettext(
                locale,
                "The Queue, Lyrics and Listening activity can stay open together. Drag a panel's grip to move it to the other side of the window or beside another. Off, opening one closes the others.",
            ),
        )
        // A phone shows one pane at a time.
        .when(!cfg!(target_os = "android")),
        RowText::new(
            menu_pin.clone(),
            gettext(locale, "Menus offer Pin to top and Unpin. Off, they leave them out."),
        ),
        RowText::new(
            menu_radio.clone(),
            gettext(locale, "Menus offer to go to a song's, playlist's, album's or artist's radio. Off, they leave it out."),
        ),
        RowText::new(
            menu_open.clone(),
            gettext(locale, "Menus offer Open in Spotify. Off, they leave it out."),
        ),
        RowText::new(
            lyrics_from_lrclib.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Lyrics from LRCLIB. LRCLIB is a name.
                "When Spotify has no lyrics for a song, its artist, title, album and length are sent to LRCLIB, a third-party lyrics service. Sirensong asks only while lyrics are open, in the panel or full screen, or while the guessing game plays, which times a song by its lyrics.",
            ),
        ),
        RowText::new(
            request_counter.clone(),
            gettext(
                locale,
                "Show in the top bar how many requests Sirensong has sent Spotify this quarter hour. Spotify doesn't say its limit, so 100% is how many had been sent in a quarter hour when Spotify last refused one; until then the counter shows a plain count.",
            ),
        ),
        RowText::new(
            queue_flipped.clone(),
            gettext(
                locale,
                "Play runs up the queue panel instead of down: the playing song on top of Queue with what comes next below it, under Recent's history, and in Both what played above it and what comes next below. Off, the next song sits just above the playing one and what played lies below it.",
            ),
        ),
        RowText::new(
            more_panes.clone(),
            gettext(
                locale,
                "Menus offer Open in a new pane: the page stands beside the others in the middle, each with its own back, forward and width. As many fit as the window holds at their narrowest with the Library open; the Queue, Lyrics and Listening activity don't count. Turning this off closes no pane.",
            ),
        )
        // A phone shows one pane at a time.
        .when(!cfg!(target_os = "android") && !super::phone::panes::enabled()),
        RowText::new(
            any_number_of_panes.clone(),
            gettext(
                locale,
                "No limit on panes: those that don't fit scroll sideways.",
            ),
        )
        .when(!cfg!(target_os = "android") && !super::phone::panes::enabled()),
        RowText::new(
            library_opens_beside.clone(),
            gettext(
                locale,
                "A click in the Library opens the page in the other pane, so the Library stays in view. Off, a click opens the page where you clicked, as everywhere else. Ctrl+click opens in another pane, Ctrl+Shift+click in a new one.",
            ),
        )
        .when(!cfg!(target_os = "android") && !super::phone::panes::enabled()),
        RowText::new(
            lyrics_word_fill.clone(),
            gettext(
                locale,
                "The line being sung fills with color word by word, as in karaoke: by each word's time where the lyrics give one, or else spread over the line by the length of its words. Off, the whole line lights at once.",
            ),
        ),
        RowText::new(
            lyrics_play_from_moved.clone(),
            gettext(
                locale,
                "In the lyrics editor, letting go of a line's marker on the seek bar goes back to a moment before the line's new time, to hear it. A paused song stays paused.",
            ),
        )
        .when(!cfg!(target_os = "android")),
    ];
    for index in [8, 9, 10] {
        appearance_rows[index].available &= visualizers;
    }

    let proxy = gettext(locale, "Proxy");
    let proxy_rows = [RowText::new(
        gettext(locale, "Mode, host, port, username and password"),
        gettext(
            locale,
            "Off, System, HTTP or SOCKS5 proxy for network requests.",
        ),
    )];

    let skins_folder = app.dirs.skins_dir();
    app.winamp.poll_choices();
    app.winamp.refresh_choices(&skins_folder, ui.ctx());
    let mini_player = gettext(locale, "Mini player");
    let always_on_top = gettext(locale, "Always on top");
    let show_in_taskbar = gettext(locale, "Show the mini player in taskbar");
    let random_skin = gettext(locale, "Random skin");
    // Translators: A setting of the mini player: it opens beside the main window, which stays open.
    let mini_beside = gettext(locale, "Keep the main window open");
    let winamp_title = gettext(locale, "Winamp");
    let player_title = gettext(locale, "Windows Media Player");
    let names_of = |kind: SkinKind| {
        app.winamp
            .choices
            .iter()
            .filter(|choice| choice.kind == kind)
            .map(|choice| choice.name.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mini_rows = [
        RowText::new(
            gettext(locale, "Show the mini player"),
            super::keys::platform_shortcut(
                &gettext(
                    locale,
                    "Use a Winamp or Windows Media Player skin. Press Ctrl+M to return. Drop a skin on either window to add it.",
                ),
                &gettext(
                    locale,
                    "Use a Winamp or Windows Media Player skin. Press Cmd+Shift+M to return. Drop a skin on either window to add it.",
                ),
            )
            .to_owned(),
        ),
        RowText::new(
            winamp_title.clone(),
            format!(
                "{} {}",
                gettext(
                    locale,
                    "Classic .wsz skins. Find more at the Winamp Skin Museum.",
                ),
                names_of(SkinKind::Winamp)
            ),
        ),
        RowText::new(
            player_title.clone(),
            format!(
                "{} {}",
                gettext(
                    locale,
                    "Windows Media Player .wmz skins. Find more in the Internet Archive's collection.",
                ),
                names_of(SkinKind::WindowsMediaPlayer)
            ),
        ),
        RowText::new(
            random_skin.clone(),
            gettext(locale, "Pick another skin each time the mini player opens."),
        ),
        RowText::new(
            gettext(locale, "Size"),
            gettext(locale, "Whole-number scaling keeps skin pixels sharp."),
        ),
        RowText::new(
            always_on_top.clone(),
            if app.window_level_supported {
                gettext(locale, "Keep the mini player above everything else.")
            } else {
                crate::window::on_top_unavailable(locale)
            },
        ),
        RowText::new(
            gettext(locale, "Show in taskbar"),
            gettext(
                locale,
                "Keep a taskbar button for the mini player. The tray icon stays available when hidden.",
            ),
        )
        .when(app.taskbar_setting_visible()),
        RowText::new(
            gettext(locale, "Skins folder"),
            gettext(
                locale,
                "Winamp and Windows Media Player skins are both kept here.",
            ),
        ),
        RowText::new(
            mini_beside.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Keep the main window open.
                "The mini player opens beside the main window. Off, it opens in its place.",
            ),
        ),
    ];

    let presets_folder = app.dirs.milkdrop_dir();
    app.winamp
        .presets
        .refresh(&presets_folder, Some(ui.ctx().clone()));
    let count = app.winamp.presets.count();
    let screen_hz = app.settings.milkdrop_screen_hz;
    let milkdrop_window = gettext(locale, "MilkDrop window");
    let folder = presets_folder.display().to_string();
    let milkdrop_rows = [
        RowText::new(
            milkdrop_window.clone(),
            super::keys::platform_shortcut(
                &gettext(
                    locale,
                    "A projectM visualizer for local playback. Open it here, from the top bar, with Ctrl+Shift+K, or from the mini player's V menu. Press ? or F1 for its shortcuts.",
                ),
                &gettext(
                    locale,
                    "A projectM visualizer for local playback. Open it here, from the top bar, with Cmd+Shift+K, or from the mini player's V menu. Press ? or F1 for its shortcuts.",
                ),
            )
            .to_owned(),
        ),
        RowText::new(
            gettext(locale, "Presets"),
            match count {
                0 => gettext(
                    locale,
                    // Translators: {folder} is the path of the MilkDrop presets folder.
                    "None yet in {folder}. Add .milk files here. Sirensong downloads presets when MilkDrop first opens with an empty folder.",
                )
                .replace("{folder}", &folder),
                1 => gettext(
                    locale,
                    // Translators: {folder} is the path of the MilkDrop presets folder.
                    "One preset in {folder}. Add .milk files here. Sirensong downloads presets when MilkDrop first opens with an empty folder.",
                )
                .replace("{folder}", &folder),
                n => ngettext(
                    locale,
                    // Translators: {count} is the number of presets, {folder} the path of the MilkDrop presets folder.
                    "{count} preset in {folder}. Add .milk files here. Sirensong downloads presets when MilkDrop first opens with an empty folder.",
                    "{count} presets in {folder}. Add .milk files here. Sirensong downloads presets when MilkDrop first opens with an empty folder.",
                    u32::try_from(n).unwrap_or(u32::MAX),
                )
                .replace("{count}", &n.to_string())
                .replace("{folder}", &folder),
            },
        ),
        RowText::new(
            gettext(locale, "Time per preset"),
            gettext(
                locale,
                "How long each preset plays before the next fades in.",
            ),
        ),
        RowText::new(
            gettext(locale, "Frame rate"),
            match screen_hz {
                hz if !crate::milkdrop::is_screen_rate(hz) => gettext(
                    locale,
                    "Lower rates use fewer resources. Uncapped draws as fast as possible.",
                ),
                hz => gettext(
                    locale,
                    // Translators: {hz} is the screen's refresh rate in hertz.
                    "Your screen refreshes at {hz} Hz. Higher rates do not add visible frames. Uncapped draws as fast as possible.",
                )
                .replace("{hz}", &hz.to_string())
                .into(),
            },
        ),
        RowText::new(
            gettext(locale, "Resolution"),
            gettext(
                locale,
                "Half and Quarter use fewer resources and scale the image back up.",
            ),
        ),
        RowText::new(
            format!(
                "{} {}",
                // Translators: search keywords for the MilkDrop preset download buttons.
                gettext(locale, "Get presets"),
                open_folder
            ),
            crate::milkdrop::PACKS
                .iter()
                .map(|pack| pack.name)
                .collect::<Vec<_>>()
                .join(" "),
        ),
    ];

    let equalizer = gettext(locale, "Equalizer");
    let equalizer_rows = [
        RowText::new(
            equalizer.clone(),
            gettext(
                locale,
                "A ten-band equalizer for playback on this computer. It does not affect other devices.",
            ),
        ),
        RowText::new(
            format!(
                "{} {} {} dB",
                gettext(locale, "Presets"),
                // Translators: a search keyword for the equalizer's preamplifier slider.
                gettext(locale, "Preamp"),
                // Translators: a search keyword for the equalizer's frequency band sliders.
                gettext(locale, "Bands"),
            ),
            crate::eq::PRESETS
                .iter()
                .map(|preset| preset.name)
                .chain(
                    app.settings
                        .eq_spotify_presets
                        .iter()
                        .chain(&app.settings.eq_user_presets)
                        .map(|preset| preset.name.as_str()),
                )
                .chain([
                    // Translators: a search keyword for saving equalizer presets.
                    gettext(locale, "Save preset").as_ref(),
                    gettext(locale, "Import from Spotify").as_ref(),
                ])
                .collect::<Vec<_>>()
                .join(" "),
        ),
    ];
    // Translators: A setting: show only what you look for, click or open, none of Spotify's suggestions.
    let only_asked = gettext(locale, "Only what I ask for");
    let mut suggestion_rows = [RowText::new(
        only_asked.clone(),
        gettext(
            locale,
            "Hide what Spotify suggests: Made for you, top mixes, new releases, Recommended for you, Fans also like, and Autoplay.",
        ),
    )];

    // Sirensong custom order and Spotify's library, kept in step.
    let library = gettext(locale, "Library");
    // Translators: A setting: what Sirensong custom order arranges of playlists and folders also moves in the Spotify library, both ways.
    let keep_in_step = gettext(locale, "Keep in step with Spotify");
    // Translators: A setting: what happens when Sirensong custom order and the Spotify library were both rearranged while apart.
    let both_changed = gettext(locale, "When both changed");
    // Translators: A setting: when Sirensong opens, the Library starts inside a chosen folder instead of at the top.
    let start_in = gettext(locale, "Start in a folder");
    // Translators: A setting: the folder the Library starts in when Sirensong opens.
    let start_folder = gettext(locale, "Folder to start in");
    let mut library_rows = [
        RowText::new(
            keep_in_step.clone(),
            gettext(
                locale,
                "Moving a playlist or folder in Sirensong custom order moves it in your Spotify library too, and changes made in Spotify's apps come here. Albums, artists, podcasts, Liked Songs and Local Files are arranged only in Sirensong.",
            ),
        ),
        RowText::new(
            both_changed.clone(),
            gettext(
                locale,
                "When Sirensong custom order and your Spotify library were both rearranged apart: show both and choose, take Spotify's, or keep this computer's and send it to Spotify.",
            ),
        ),
        RowText::new(
            start_in.clone(),
            gettext(
                locale,
                "When Sirensong opens, the Library starts inside the folder chosen below instead of at the top. If that folder is gone, it starts at the top.",
            ),
        ),
        RowText::new(
            start_folder.clone(),
            gettext(locale, "The Library folder Sirensong opens in."),
        ),
    ];

    // Vacuum: the Unfamiliar Sounds extension's choices.
    let vacuum = gettext(locale, "Vacuum");
    // Translators: Vacuum's main switch.
    let vacuum_on = gettext(locale, "Listen in a vacuum");
    let hide_artist = gettext(locale, "Hide artist descriptions");
    let hide_playlist = gettext(locale, "Hide playlist descriptions");
    let theme_titles = gettext(locale, "Show titles of Spotify's theme playlists");
    let own_profile = gettext(locale, "Replace my own name and picture");
    let own_playlists = gettext(locale, "Replace my own playlists");
    let hide_pages = gettext(locale, "Hide pages about a person or popularity");
    // Translators: A Vacuum setting: also hide play counts, follower counts, monthly listeners and an artist's Popular songs.
    let hide_popularity = gettext(
        locale,
        "Hide popularity (play and follower counts, monthly listeners)",
    );
    let pictures_title = gettext(locale, "Pictures");
    let seed_title = gettext(locale, "Seed");
    let mut vacuum_rows = [
        RowText::new(
            vacuum_on.clone(),
            if cfg!(target_os = "android") {
                // Translators: Explains the setting Vacuum, on a phone.
                gettext(
                    locale,
                    "Every song, album, artist, playlist and person gets a stand-in name and picture, the same everywhere, and what centers on people and popularity is hidden.",
                )
            } else {
                gettext(
                    locale,
                    "Every song, album, artist, playlist and person gets a stand-in name and picture, the same everywhere, and what centers on people and popularity is hidden. Alt+Shift+D switches it.",
                )
            },
        ),
        RowText::new(
            hide_artist.clone(),
            gettext(
                locale,
                "Artist biographies show ???. Off, they show with the names Vacuum knows swapped.",
            ),
        ),
        RowText::new(
            hide_playlist.clone(),
            gettext(
                locale,
                "Playlist and podcast descriptions show ???. Off, they show with the names Vacuum knows swapped.",
            ),
        ),
        RowText::new(
            theme_titles.clone(),
            gettext(
                locale,
                "Spotify's own playlists about a mood, genre or activity keep their real titles.",
            ),
        ),
        RowText::new(
            own_profile.clone(),
            gettext(locale, "Off, your own name and picture stay as they are."),
        ),
        RowText::new(
            own_playlists.clone(),
            gettext(
                locale,
                "Off, your own playlists keep their titles, descriptions and the covers you gave them.",
            ),
        ),
        RowText::new(
            hide_pages.clone(),
            gettext(
                locale,
                "Playlists about one artist or a chart, your top songs and radio stations show a notice, with Show anyway.",
            ),
        ),
        RowText::new(
            pictures_title.clone(),
            gettext(
                locale,
                "Public-domain artworks from The Met, the Art Institute of Chicago and the Cleveland Museum of Art, shapes drawn offline, or a list of picture addresses of your own.",
            ),
        ),
        RowText::new(
            seed_title.clone(),
            gettext(
                locale,
                "Stand-ins come from a seed. Everyone shares one by default, so the same name has the same stand-in for everyone, here and in the Unfamiliar Sounds extension.",
            ),
        ),
        RowText::new(
            hide_popularity.clone(),
            gettext(
                locale,
                "Also hides how often songs were played, follower counts, monthly listeners and an artist's Popular songs. Off, they show with Vacuum on.",
            ),
        ),
    ];

    let storage = gettext(locale, "Storage");
    let mut storage_rows = [
        RowText::new(
            gettext(locale, "Artwork cache"),
            // Translators: {folder} is the path of a cache folder.
            gettext(locale, "Stored in {folder}")
                .replace("{folder}", &app.dirs.art_cache_dir().display().to_string()),
        ),
        RowText::new(
            audio_cache.clone(),
            // Translators: {folder} is the path of a cache folder.
            gettext(locale, "Stored in {folder}").replace(
                "{folder}",
                &app.dirs.audio_cache_dir().display().to_string(),
            ),
        )
        .when(built_in),
        RowText::new(
            gettext(locale, "Play history"),
            gettext(
                locale,
                // Translators: {file} is the path of the play history file.
                "Tracks played here are stored in {file}. This file is never uploaded.",
            )
            .replace("{file}", &app.dirs.history_file().display().to_string()),
        ),
        RowText::new(
            gettext(locale, "Keep every play"),
            gettext(
                locale,
                // Translators: {folder} is the path of the folder older plays are kept in.
                "Off, the newest 500 plays are kept. On, older plays move to {folder} instead of being deleted, each with how long you listened and where it was played from.",
            )
            .replace("{folder}", &app.dirs.plays_dir().display().to_string()),
        ),
        RowText::new(
            gettext(locale, "Sign-in"),
            gettext(
                locale,
                "Sign-ins are saved in the system credential store when available.",
            ),
        ),
        RowText::new(
            // Translators: A row under Storage on a phone: full copies of playlists are read on Wi-Fi only.
            gettext(locale, "Full copies on Wi-Fi only"),
            gettext(
                locale,
                // Translators: Explains the row Full copies on Wi-Fi only, and the one thing Android lets Sirensong see for it.
                "Sirensong sees only whether the phone is on Wi-Fi or mobile data, so playlists kept as a full copy are read on Wi-Fi and never use your mobile data.",
            ),
        )
        .when(crate::ui::phone::panes::enabled()),
    ];
    // Translators: A setting under Storage: how long unused artwork, lyrics and playlists' songs stay on this computer.
    let keep_title = gettext(locale, "Keep on this computer");
    let keep_unused = {
        let kept = app.keep.kept.unwrap_or_default();
        let filled = |text: std::borrow::Cow<'static, str>| {
            text.replace("{count}", &kept.unused.to_string())
                .replace("{size}", &crate::storage::format_bytes(kept.unused_bytes))
        };
        if app.settings.keep_level.unused_for().is_none() {
            // Translators: Under Unused copies, with the choice Everything.
            gettext(locale, "Nothing is deleted: everything is kept.").into_owned()
        } else if app.settings.keep_delete_unused {
            // Translators: Under Unused copies, once they are deleted by themselves. {count} is how many there are now and {size} their size, such as 12 MB.
            filled(gettext(
                locale,
                "Deleted by themselves. {count} now, {size}.",
            ))
        } else if kept.unused == 0 {
            // Translators: Under Unused copies, when there are none.
            gettext(locale, "Nothing has gone unused that long.").into_owned()
        } else {
            // Translators: Under Unused copies. {count} is how many there are and {size} their size, such as 12 MB.
            filled(gettext(
                locale,
                "{count} unused copies, {size}. Deleting them once lets Sirensong do it by itself from then on.",
            ))
        }
    };
    let mut keep_rows = [
        RowText::new(
            keep_title.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Keep on this computer and its three choices.
                "How long artwork, lyrics and playlists' songs stay here once you stop using them. Standard: 60 days. Keep more: 180 days. Everything: for good. Spotify's terms say apps should store its content temporarily. Audio has its own limit.",
            ),
        ),
        // Translators: A row under Storage: copies of artwork, lyrics and playlists' songs that went unused.
        RowText::new(gettext(locale, "Unused copies"), keep_unused),
        RowText::new(
            // Translators: A row under Storage: what is kept from Spotify apart from artwork and audio.
            gettext(locale, "Saved from Spotify"),
            gettext(
                locale,
                // Translators: Explains the row Saved from Spotify.
                "The songs of playlists you opened, Liked Songs, your Library, Home and lyrics. Clearing them deletes nothing on Spotify; they are read again when needed.",
            ),
        ),
        RowText::new(
            // Translators: A row under Storage: song details and likes kept by Keep on this computer.
            gettext(locale, "Song details and likes"),
            format!(
                "{} {}",
                gettext(
                    locale,
                    // Translators: Explains the row Song details and likes.
                    "With Keep more or Everything, a song's details and whether you like it are kept here and not asked again. Keep more asks again after 30 days. Everything asks again only after Refresh, and likes after 30 days.",
                ),
                gettext(
                    locale,
                    // Translators: Follows the explanation of Song details and likes.
                    "Album, artist and podcast pages are kept the same way, but not an artist's top songs or a podcast's episodes, which change.",
                ),
            ),
        ),
        RowText::new(
            // Translators: A switch under Song details and likes.
            gettext(locale, "Show when details were read"),
            gettext(
                locale,
                // Translators: Explains the switch Show when details were read.
                "The player bar's song shows, when hovered, the date its kept details were read.",
            ),
        ),
        RowText::new(
            // Translators: A switch under Song details and likes.
            gettext(locale, "Ask on sign-out"),
            gettext(
                locale,
                // Translators: Explains the switch Ask on sign-out.
                "Signing out asks whether to clear the kept song details and likes. Off, they are kept.",
            ),
        ),
        RowText::new(
            // Translators: A switch under Song details and likes.
            gettext(locale, "Likes only on Refresh"),
            gettext(
                locale,
                // Translators: Explains the switch Likes only on Refresh.
                "With Everything, kept likes are asked again only after Refresh, not after 30 days.",
            ),
        ),
    ];

    let about = gettext(locale, "About");
    let built_with = gettext(
        locale,
        "Built with Rust, egui, and librespot. Not affiliated with Spotify.",
    );
    let check_for_updates = gettext(locale, "Check for updates");
    let checking = gettext(locale, "Checking…");
    let keyboard_shortcuts = gettext(locale, "Keyboard shortcuts");
    let release_notes = gettext(locale, "Release notes");
    let source_code = gettext(locale, "Source code");
    // Translators: The line under the app's name in About: what Sirensong is.
    let tagline = gettext(
        locale,
        "A small, fast Spotify player, with a map of your library, lyrics and visualizers.",
    );
    let credit_text = widgets::credit_sentence(locale).replace("{name}", widgets::AUTHOR_NAME);
    let about_rows = [
        RowText::new(
            format!("Sirensong {}", crate::app::FORK_VERSION),
            format!(
                "{tagline} {built_with} {credit_text} {}",
                gettext(locale, "Read the license")
            ),
        ),
        RowText::new(
            // A phone offers no update to check for (round 179): a search
            // for one doesn't stop at About there.
            if cfg!(target_os = "android") {
                release_notes.to_string()
            } else {
                format!("{check_for_updates} {checking} {release_notes}")
            },
            format!("{keyboard_shortcuts} {source_code}"),
        ),
    ];

    // Translators: A settings section: the equalizer, which shapes the sound.
    let sound = gettext(locale, "Sound");
    // Translators: A settings section: the playlist map on Home and in the Library, and what Home suggests.
    let home_map = gettext(locale, "Home and map");
    // Translators: A settings section named for the Funnel projects (one thing at a time, nothing suggested), of which Sirensong's "Only what I ask for" is a part. Funnel is a name: keep it as it is.
    let funnel = gettext(locale, "Funnel");
    // Translators: A settings section: how searching works.
    let search_title = gettext(locale, "Search");
    // Translators: A settings section: the player bar visualizer and MilkDrop.
    let visualizers_title = gettext(locale, "Visualizers");
    // Translators: A settings section: the window, the tray, starting with the computer, and updates.
    let system = gettext(locale, "Window and system");
    // Translators: A settings section: the proxy for network requests.
    let network = gettext(locale, "Network");

    // Rows another setting leaves nothing to do: greyed out, saying which.
    if app.settings.only_what_i_ask_for {
        playback_rows[4].needs = Some(off_while(locale, &only_asked));
    }
    if !app.settings.library_sync {
        library_rows[1].needs = Some(needs_on(locale, &keep_in_step));
        library_rows[3].needs = Some(needs_on(locale, &start_in));
    }
    if !app.settings.custom_titlebar {
        appearance_rows[16].needs = Some(needs_on(locale, &custom_titlebar));
    }
    if !app.settings.home.playlist_map {
        appearance_rows[18].needs = Some(needs_on(locale, &playlist_map));
    }
    if !app.settings.more_panes {
        appearance_rows[30].needs = Some(needs_on(locale, &more_panes));
    }
    if !show_pair {
        let follow = ThemeChoice::System.label(locale);
        for index in [11, 12] {
            appearance_rows[index].needs = Some(needs_choice(locale, &theme_title, &follow));
        }
    }
    if !app.settings.vacuum.on {
        for row in &mut vacuum_rows[1..] {
            row.needs = Some(needs_on(locale, &vacuum_on));
        }
    }
    {
        use crate::settings::KeepLevel;
        let level = app.settings.keep_level;
        if level == KeepLevel::Standard {
            let more = KeepLevel::More.label(locale);
            for row in &mut keep_rows[3..6] {
                row.needs = Some(needs_choice(locale, &keep_title, &more));
            }
        }
        if level != KeepLevel::Everything {
            let everything = KeepLevel::Everything.label(locale);
            keep_rows[6].needs = Some(needs_choice(locale, &keep_title, &everything));
        }
    }

    // Rows that moved to the section they belong with, each taken from
    // where its text is made and leaving nothing behind there.
    let library_more = [take(&mut playback_rows, 14), take(&mut appearance_rows, 3)];
    // Translators: A setting: playlist changes Spotify has not confirmed yet show at once, marked.
    let show_waiting = gettext(locale, "Show changes waiting for Spotify");
    let mut library_sync_rows = [
        RowText::new(
            show_waiting.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Show changes waiting for Spotify.
                "A song added to or removed from a playlist stays dimmed until Spotify confirms it, and a change Spotify refused stays marked until you retry or dismiss it.",
            ),
        ),
        RowText::new(
            // Translators: A setting: a song being added to or removed from a playlist shows a + or a − before its name.
            gettext(locale, "Show + or − on songs being added or removed"),
            gettext(
                locale,
                // Translators: Explains the setting Show + or − on songs being added or removed.
                "A dimmed song shows a + while it is being added and a − while it is being removed.",
            ),
        ),
        RowText::new(
            // Translators: A setting: a playlist can scroll on past its last song.
            gettext(locale, "Room past the end of a playlist"),
            gettext(
                locale,
                // Translators: Explains the setting Room past the end of a playlist.
                "A playlist scrolls on half a pane past its last song, so songs are easy to drop at its end.",
            ),
        ),
    ];
    if !app.settings.show_pending_sync {
        library_sync_rows[1].needs = Some(needs_on(locale, &show_waiting));
    }
    let home_rows = [
        take(&mut appearance_rows, 15),
        take(&mut appearance_rows, 17),
        take(&mut appearance_rows, 18),
        take(&mut appearance_rows, 20),
        take(&mut appearance_rows, 21),
        RowText::new(
            turn_at_pointer.clone(),
            // A phone has no Alt: only a twist of two fingers turns the map.
            if cfg!(target_os = "android") {
                gettext(
                    locale,
                    // Translators: Explains the setting Turn the map about the pointer, on a phone.
                    "A two-finger twist turns the map about your fingers. Off, about the center node.",
                )
            } else {
                gettext(
                    locale,
                    "The map turns about the pointer, and Alt switches it to the center node. Off, the other way round.",
                )
            },
        ),
        RowText::new(
            turn_reversed.clone(),
            gettext(
                locale,
                "Ctrl and the wheel turn the map clockwise, and Shift counter-clockwise. Off, Shift turns it clockwise.",
            ),
        )
        // A phone has no Ctrl, Shift or Alt to hold.
        .when(!cfg!(target_os = "android")),
        RowText::new(
            alt_hold.clone(),
            gettext(
                locale,
                "Alt changes what the map turns about only while held. Off, each press of Alt over the map switches between the center and the pointer, and the map's corner says which.",
            ),
        )
        .when(!cfg!(target_os = "android")),
        RowText::new(
            bigger_centre.clone(),
            gettext(
                locale,
                "In Tree and Circles, playlists and folders grow the nearer the center they sit, so the map fills its room. Off, they keep the size their songs give them.",
            ),
        ),
        RowText::new(
            folder_bands.clone(),
            if cfg!(target_os = "android") {
                gettext(
                    locale,
                    "In Tree and Circles, each folder is a colored band with its name, and a tap on the band opens it. The folders in the open folder share the rainbow between them, and each shares its own part again among the folders inside it; what lies loose is white on a dark theme and black on a light one.",
                )
            } else {
                gettext(
                    locale,
                    "In Tree and Circles, each folder is a colored band with its name, and a click on the band opens it. The folders in the open folder share the rainbow between them, and each shares its own part again among the folders inside it; what lies loose is white on a dark theme and black on a light one.",
                )
            },
        ),
        RowText::new(
            absolute_colours.clone(),
            gettext(
                locale,
                "Every folder keeps one color, shared out from the top of the Library, wherever you open. Off, the colors start again from the open folder.",
            ),
        ),
        RowText::new(
            sidebar_colours.clone(),
            gettext(
                locale,
                "Folders in the Library list and grid show the color they have on the map.",
            ),
        ),
        RowText::new(
            folder_backgrounds.clone(),
            gettext(
                locale,
                "With folders in color, each folder's slice of the tree is filled in its color out to the edge. Off, only its branches and name take the color.",
            ),
        ),
        RowText::new(
            loose_branch.clone(),
            gettext(
                locale,
                "In Tree, what lies beside folders but in none of them takes a branch of its own, with no name, rather than gathering round the folder that holds it.",
            ),
        ),
        RowText::new(
            loose_near.clone(),
            gettext(
                locale,
                "That branch ends halfway out to the folders beside it, nearer the center.",
            ),
        ),
        RowText::new(
            map_leaves.clone(),
            gettext(
                locale,
                "In Tree: in a line from the center out, in the order the Library is sorted by, a long one filling the folder's slice; in rows across the slice, fewer and wider; or packed close together.",
            ),
        ),
        RowText::new(
            folder_fit.clone(),
            gettext(
                locale,
                "In Tree, each folder's color stops just past the last thing in it, with its subfolders and names inside. Off, it runs out to the edge.",
            ),
        ),
        RowText::new(
            loose_box.clone(),
            gettext(
                locale,
                "White on a dark theme and black on a light one, behind the Uncategorized branch. It stops or runs out to the edge as the folders' colors do.",
            ),
        ),
        RowText::new(
            node_shape.clone(),
            gettext(
                locale,
                "Playlists and folders on the map as circles, as squares, or as squares with rounded corners. In the Circles layout a folder stays a circle, since it holds the rest.",
            ),
        ),
    ];
    let funnel_rows = [take(&mut suggestion_rows, 0)];
    let mut search_rows = [
        take(&mut appearance_rows, 19),
        take(&mut appearance_rows, 14),
        RowText::new(
            search_log.clone(),
            gettext(
                locale,
                "Keeps what every search showed, on this computer only, until you clear it. Nothing is uploaded.",
            ),
        ),
        RowText::new(
            search_log_button.clone(),
            gettext(
                locale,
                "A button on Home, beside the map's choices or under the greeting, opens the searches kept.",
            ),
        ),
    ];
    if !app.settings.search_log {
        search_rows[3].needs = Some(needs_on(locale, &search_log));
    }
    let visualizer_rows = [
        take(&mut appearance_rows, 8),
        take(&mut appearance_rows, 9),
        take(&mut appearance_rows, 10),
        RowText::new(
            full_rate_unfocused.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Full frame rate when unfocused.
                "Draw the visualizers at their full rate while another window has focus. Off halves it. They still stop while the window is hidden, the computer is locked or the display is off.",
            ),
        ),
        RowText::new(
            waveform_seek.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Waveform seek bar.
                "Draw the seek bar as the song's waveform: tall where it is loud, in your theme's accent color, deeper where it is bass and lighter where it is bright. A song fills in as it plays here the first time and shows whole after that. Kept on this computer only.",
            ),
        ),
        RowText::new(
            waveform_rainbow.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Waveform in rainbow colours.
                "Color the waveform seek bar as a rainbow instead: warm where it is bass, cool where it is bright.",
            ),
        ),
        RowText::new(
            play_buttons.clone(),
            if cfg!(target_os = "android") {
                gettext(
                    locale,
                    // Translators: Explains the setting Play buttons, on a phone. Drag the player bar's top edge to change its height.
                    "Which end of the player bar the play buttons sit at, beside the song on the left or on their own at the right. Drag the bar's top edge to make it taller or shorter; a double tap puts it back.",
                )
            } else {
                gettext(
                    locale,
                    // Translators: Explains the setting Play buttons. Drag the player bar's top edge to change its height.
                    "Which end of the player bar the play buttons sit at, beside the song on the left or on their own at the right. Drag the bar's top edge to make it taller or shorter; a double click puts it back.",
                )
            },
        ),
        RowText::new(
            gettext(locale, "Saved waveforms"),
            gettext(
                locale,
                // Translators: Explains the Saved waveforms row and its Clear waveforms button.
                "A song heard here shows its shape again whenever it plays, from any album, until you clear them. At most 200 MB is kept; past that, the longest unused go first.",
            ),
        ),
        RowText::new(
            volume_snap.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Snap the volume to tens.
                "Clicking or dragging the volume triangle settles on 10 %, 20 %, 30 % and so on; a drag moves only once it reaches the next ten. Hold Shift for any percent.",
            ),
        ),
        RowText::new(
            volume_box.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Volume percent box.
                "A box beside the volume shows its percent. Type any number from 0 to 100 and press Enter, or scroll over it. It stays when a narrow window has no room for the triangle.",
            ),
        ),
        RowText::new(
            song_colours.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Player bar in the song's colours.
                "The player bar's buttons, waveform and volume take the color of the playing cover instead of your theme's, made lighter or deeper as needed to stay readable. A cover with no color leaves the theme's.",
            ),
        ),
        RowText::new(
            vis_with_wave.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Visualizer with the waveform, and its two choices.
                "How the player bar's visualizer and the waveform seek bar share the bar. Fade: the visualizer fades out around the seek bar. Seek bar moves: no visualizer behind it; the seek bar's bars near the playhead move with the sound.",
            ),
        ),
        RowText::new(
            horizon_glow.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Horizon glow.
                "The music rises as a soft glow above the player bar's top edge, the bass in the middle and the treble out towards the ends. It rests while nothing plays, and while another window is in front or this one is hidden.",
            ),
        ),
        RowText::new(
            idle_stage.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Idle stage.
                "When the mouse has been still for a few seconds while a song plays, the player bar dims and the music fills it as moving bars. Move the mouse or press a key and the controls come straight back.",
            ),
        )
        .when(!cfg!(target_os = "android")),
        RowText::new(
            waveform_full_width.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Full-width waveform.
                "Stretch the seek bar across all the room between the song and the volume. Off, it takes a third of that room, centered, with the times beside it.",
            ),
        ),
        RowText::new(
            player_bar_boxes.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Boxes behind the player bar's controls.
                "While the visualizer moves behind the player bar, a soft box of the bar's color stands behind the play buttons, the song, the seek bar and the volume, so they stay easy to read.",
            ),
        ),
        RowText::new(
            waveform_place.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Small waveform's place.
                "Where the seek bar stands when it takes a third of its room: at the left end, in the middle, or at the right end, the times beside it.",
            ),
        )
        .when(!cfg!(target_os = "android")),
    ];
    // What Sirensong keeps of what you did, with Vacuum under Privacy.
    // Translators: A settings section under Privacy: the play history and the search log Sirensong keeps on this computer.
    let history_title = gettext(locale, "Your history");
    let history_rows = [
        take(&mut storage_rows, 2),
        take(&mut storage_rows, 3),
        RowText::new(
            gettext(locale, "Search log"),
            gettext(
                locale,
                // Translators: {file} is the path of the search log file.
                "The searches kept while Keep a search log is on, in {file}. This file is never uploaded.",
            )
            .replace("{file}", &app.dirs.search_log_file().display().to_string()),
        ),
        RowText::new(
            gettext(locale, "Count repeats in Recents"),
            gettext(
                locale,
                "Plays of the same song in a row show as one row in Recents, with how many times it played, such as ×3. The history still keeps every play.",
            ),
        ),
    ];
    let system_rows = [
        take(&mut playback_rows, 6),
        take(&mut playback_rows, 15),
        take(&mut playback_rows, 16),
        take(&mut playback_rows, 17),
        take(&mut playback_rows, 13),
        take(&mut playback_rows, 7),
        take(&mut playback_rows, 12),
    ];

    // Eight categories, one shown at a time, chosen from a list beside them
    // (above them in a narrow window). A search looks through every one, and
    // shows each match under its category's name.
    let category = app.settings_category;
    let searching = !needle.is_empty();
    let shows = |c: SettingsCategory| searching || c == category;
    let mut heading = CategoryHeading {
        searching,
        last: None,
    };
    let wide = ui.available_width() >= CATEGORY_LIST_WIDE;
    let layout = if wide {
        Layout::left_to_right(Align::Min)
    } else {
        Layout::top_down(Align::Min)
    };
    ui.with_layout(layout, |ui| {
        category_list(app, ui, wide, searching);
        if wide {
            ui.add_space(20.0);
        }
        ui.vertical(|ui| {

    if shows(SettingsCategory::Listening) && (section_matches(&needle, &account, &account_rows)) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::Listening);
        section(ui, &palette, &account, |ui| {
            if row_matches(&needle, &format!("{sign_out} {account}"), "") {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let avatar = app
                        .user
                        .as_ref()
                        .and_then(|user| user.shown_image(app.art_px(56.0)));
                    widgets::cover(ui, &palette, avatar.as_deref(), 56.0, 28.0, Icon::User);
                    ui.vertical(|ui| {
                        let name = app
                            .user
                            .as_ref()
                            .map(|user| user.shown_name().into_owned())
                            .unwrap_or_default();
                        theme::text(ui, name, theme::semibold(16.0), palette.text);
                        let product = app
                            .user
                            .as_ref()
                            .and_then(|user| user.product.clone())
                            .map(|product| match product.as_str() {
                                "premium" => "Spotify Premium".to_string(),
                                "free" | "open" => {
                                    gettext(locale, "Spotify Free, local playback needs Premium")
                                        .into_owned()
                                }
                                other => other.to_string(),
                            })
                            .unwrap_or_default();
                        theme::text(ui, product, theme::regular(13.0), palette.secondary);
                        if let Some(username) =
                            app.local.connected.then(|| app.local.username.clone())
                            && !username.is_empty()
                        {
                            theme::text(
                                ui,
                                // Translators: {username} is the Spotify account's user name.
                                gettext(locale, "Connected as {username}")
                                    .replace("{username}", &username),
                                theme::regular(12.0),
                                palette.dim,
                            );
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::pill_button(ui, &palette, &sign_out, false).clicked() {
                            app.actions.push(Action::SignOut);
                        }
                    });
                });
                ui.add_space(10.0);
            }
            // What is typed stays a draft while it is empty: clearing the
            // field must not forget the app the session signs in with.
            let draft_id = egui::Id::new("personal-web-client-id-draft");
            let mut client_id = ui
                .data(|data| data.get_temp::<String>(draft_id))
                .unwrap_or_else(|| app.settings.web_client_id.clone().unwrap_or_default());
            // Room for the field and, at its right, a button that copies the
            // Client ID for another device's setup, such as the phone's.
            filtered_row_sized(ui, &palette, &needle, &account, &account_rows[0], 300.0, |ui| {
                let saved = app.settings.web_client_id.clone().filter(|id| !id.is_empty());
                if theme::soft_button(ui, &palette, None, &gettext(locale, "Copy"), false)
                    .clicked()
                    && let Some(id) = saved
                {
                    ui.ctx().copy_text(id);
                }
                let response = Frame::new()
                    .fill(palette.surface)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        widgets::text_edit(
                            ui,
                            app.locale,
                            egui::TextEdit::singleline(&mut client_id)
                                .id(egui::Id::new("personal-web-client-id"))
                                .hint_text(
                                    egui::RichText::new(gettext(locale, "Client ID"))
                                        .color(palette.dim),
                                )
                                .font(theme::regular(13.0))
                                .frame(egui::Frame::NONE)
                                .desired_width(200.0),
                        )
                    })
                    .inner;
                if ui
                    .data_mut(|data| data.remove_temp::<bool>(egui::Id::new(PERSONAL_APP_FOCUS_ID)))
                    .unwrap_or(false)
                {
                    response.scroll_to_me(Some(Align::Center));
                    response.request_focus();
                }
                if response.changed() {
                    let trimmed = client_id.trim().to_string();
                    if trimmed.is_empty() {
                        ui.data_mut(|data| data.insert_temp(draft_id, client_id.clone()));
                    } else {
                        ui.data_mut(|data| data.remove_temp::<String>(draft_id));
                        app.settings.web_client_id = Some(trimmed);
                        changed = true;
                    }
                }
            });
            filtered_row(ui, &palette, &needle, &account, &account_rows[1], |ui| {
                if theme::pill_button(ui, &palette, &gettext(locale, "Setup guide"), false)
                    .clicked()
                {
                    app.actions.push(Action::OpenUrl(
                        "https://spotifast.rocks/getting-started/#make-a-spotify-app".into(),
                    ));
                }
            });
            if in_use {
                filtered_row(ui, &palette, &needle, &account, &account_rows[2], |_| {});
            } else if wanted.is_some() {
                filtered_row(ui, &palette, &needle, &account, &account_rows[3], |ui| {
                    if theme::pill_button(ui, &palette, &gettext(locale, "Authorize"), true)
                        .clicked()
                    {
                        app.actions.push(Action::ConfigurePersonalWebApp);
                    }
                });
            }
            filtered_row(ui, &palette, &needle, &account, &account_rows[5], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &ask_heavy,
                    &mut app.settings.ask_before_heavy_reads,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_note(ui, &palette, &needle, &account, &account_rows[6]);
            if account_rows[6].matches(&needle, &account)
                && let Some(choice) = more_reads_choices(app, ui, &palette)
            {
                app.settings.set_more_reads(choice);
                changed = true;
            }
        });
    }

    // Spotify Soloist first: which player plays here, then how.
    let playback_named = !needle.is_empty() && playback.to_lowercase().contains(needle.as_str());
    let soloist_shown =
        soloist_keywords || playback_named || section_matches(&needle, &soloist, &soloist_rows);
    if shows(SettingsCategory::Listening) && (soloist_shown || section_matches(&needle, &playback, &playback_rows)) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::Listening);
        section(ui, &palette, &playback, |ui| {
            if soloist_shown {
                // A word only the section knows shows it whole.
                let rows_needle = if soloist_keywords || playback_named {
                    ""
                } else {
                    needle.as_str()
                };
                super::soloist::settings(app, ui, rows_needle, &soloist, &soloist_rows);
            }
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[0], |ui| {
                if let Some(label) = action {
                    if theme::pill_button(ui, &palette, &label, true).clicked() {
                        app.actions.push(Action::EnablePlayback);
                    }
                } else if app.local_ready
                    && theme::soft_button(
                        ui,
                        &palette,
                        Some(Icon::Refresh),
                        &gettext(locale, "Reconnect"),
                        false,
                    )
                    .clicked()
                {
                    app.actions.push(Action::RestartEngine);
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[1], |ui| {
                let response = Frame::new()
                    .fill(palette.surface)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        widgets::text_edit(
                            ui,
                            locale,
                            egui::TextEdit::singleline(&mut app.settings.device_name)
                                .font(theme::regular(14.0))
                                .frame(egui::Frame::NONE)
                                .desired_width(200.0),
                        )
                    })
                    .inner;
                if response.changed() {
                    changed = true;
                    playback_dirty = true;
                }
            });
            // Normal to Very high, left to right when side by side and top
            // to bottom in a column.
            let choices = [
                (96u16, gettext(locale, "Normal · 96 kbps")),
                (160, gettext(locale, "High · 160 kbps")),
                (320, gettext(locale, "Very high · 320 kbps")),
            ];
            let choice_gap = 6.0;
            let choices_width = choices
                .iter()
                .map(|(_, label)| theme::soft_button_width(ui, label))
                .sum::<f32>()
                + choice_gap * (choices.len() - 1) as f32;
            filtered_row_sized(
                ui,
                &palette,
                &needle,
                &playback,
                &playback_rows[2],
                choices_width,
                |ui| {
                    let mut choose = |ui: &mut egui::Ui, kbps: u16, label: &str| {
                        if theme::soft_button(
                            ui,
                            &palette,
                            None,
                            label,
                            app.settings.bitrate == kbps,
                        )
                        .clicked()
                            && app.settings.bitrate != kbps
                        {
                            app.settings.bitrate = kbps;
                            changed = true;
                            playback_dirty = true;
                        }
                    };
                    if ui.available_width() >= choices_width {
                        // Laid right to left, so the last choice goes first.
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = choice_gap;
                            for (kbps, label) in choices.iter().rev() {
                                choose(ui, *kbps, label);
                            }
                        });
                    } else {
                        // Too narrow even for a line of their own: a column.
                        ui.with_layout(Layout::top_down(Align::Max), |ui| {
                            ui.spacing_mut().item_spacing.y = choice_gap;
                            for (kbps, label) in &choices {
                                choose(ui, *kbps, label);
                            }
                        });
                    }
                },
            );
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[3], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &normalize_volume,
                    &mut app.settings.normalisation,
                )
                .changed()
                {
                    changed = true;
                    playback_dirty = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[4], |ui| {
                // Off, and shown off, while only what was asked for plays.
                if app.settings.only_what_i_ask_for {
                    ui.add_enabled_ui(false, |ui| {
                        widgets::switch(ui, &palette, &autoplay, &mut false);
                    });
                } else if widgets::switch(ui, &palette, &autoplay, &mut app.settings.autoplay)
                    .changed()
                {
                    changed = true;
                    playback_dirty = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[5], |ui| {
                if widgets::switch(ui, &palette, &gapless, &mut app.settings.gapless).changed() {
                    changed = true;
                    playback_dirty = true;
                }
            });
            #[cfg(windows)]
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[8], |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let current = app.settings.audio_buffer_ms;
                    for ms in [50u32, 100, 200] {
                        let label = format!("{ms} ms");
                        if theme::soft_button(ui, &palette, None, &label, current == ms).clicked()
                            && current != ms
                        {
                            app.settings.audio_buffer_ms = ms;
                            changed = true;
                            playback_dirty = true;
                        }
                    }
                });
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[9], |ui| {
                // The control area lays out right-to-left: add the rightmost item first.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if widgets::switch(ui, &palette, &audio_cache, &mut app.settings.audio_cache)
                        .changed()
                    {
                        changed = true;
                        playback_dirty = true;
                    }
                    if app.settings.audio_cache {
                        ui.add_space(6.0);
                        for (mb, label) in [(4096u64, "4 GB"), (1024, "1 GB"), (512, "512 MB")] {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                label,
                                app.settings.audio_cache_mb == mb,
                            )
                            .clicked()
                                && app.settings.audio_cache_mb != mb
                            {
                                app.settings.audio_cache_mb = mb;
                                changed = true;
                                playback_dirty = true;
                            }
                        }
                    }
                });
            });
            ui.add_space(4.0);
            if built_in
                && (playback_dirty
                    || playback_rows[10].matches(&needle, &playback)
                    || playback_rows[11].matches(&needle, &playback))
            {
                let footer = ui
                    .horizontal(|ui| {
                        if playback_dirty {
                            if theme::pill_button(ui, &palette, &apply_playback, true).clicked() {
                                app.actions.push(Action::RestartEngine);
                                playback_dirty = false;
                            }
                            theme::subtle(ui, &palette, &apply_playback_note);
                        } else {
                            theme::subtle(ui, &palette, &gettext(locale, "Playback settings applied."));
                        }
                    })
                    .response
                    .rect;
                // While a change waits, its Apply stays at the foot of the
                // view wherever the page is scrolled to.
                let view = ui.clip_rect();
                if playback_dirty && !view.contains_rect(footer) {
                    let ctx = ui.ctx().clone();
                    egui::Area::new(egui::Id::new("settings-apply-stuck"))
                        .pivot(egui::Align2::LEFT_BOTTOM)
                        .fixed_pos(egui::pos2(footer.left(), view.bottom() - 12.0))
                        .order(egui::Order::Middle)
                        .constrain(false)
                        .show(&ctx, |ui| {
                            Frame::new()
                                .fill(palette.overlay)
                                .stroke(Stroke::new(1.0, palette.outline))
                                .corner_radius(CornerRadius::same(theme::RADIUS + 2))
                                .inner_margin(Margin::symmetric(14, 10))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        if theme::pill_button(ui, &palette, &apply_playback, true)
                                            .clicked()
                                        {
                                            app.actions.push(Action::RestartEngine);
                                            playback_dirty = false;
                                        }
                                        theme::subtle(ui, &palette, &apply_playback_note);
                                    });
                                });
                        });
                }
            }
        });
    }

    // How Shuffle orders the songs (#168). Shown whether or not the Shuffle
    // button's menu is on.
    {
        use crate::settings::{ShuffleFavour, ShuffleMode};
        let shuffle_title = gettext(locale, "Shuffle");
        // Translators: A setting: how the Shuffle button orders the songs.
        let shuffle_order = gettext(locale, "Shuffle order");
        // Translators: A setting of the Custom shuffle.
        let spread_artists = gettext(locale, "Spread out artists");
        // Translators: A setting of the Custom shuffle.
        let spread_albums = gettext(locale, "Spread out albums");
        // Translators: A setting of the Custom shuffle: songs played lately come later.
        let hold_back = gettext(locale, "Hold back songs played lately");
        // Translators: A setting of the Custom shuffle: which songs come up sooner.
        let favour = gettext(locale, "Favor");
        // Translators: A setting of the Custom shuffle.
        let albums_together = gettext(locale, "Keep albums together");
        // Translators: A setting of the Custom shuffle: the same songs always come in the same order.
        let repeatable = gettext(locale, "Same order every time");
        // Translators: A setting of the Custom shuffle: a number that picks which order the songs come in.
        let order_number = gettext(locale, "Order number");
        // Translators: A setting: the Shuffle button opens a menu of the shuffle modes.
        let shuffle_menu = gettext(locale, "Menu on the Shuffle button");
        let custom = app.settings.shuffle_mode == ShuffleMode::Custom;
        let repeatable_on = app.settings.shuffle_rules.repeatable;
        let shuffle_rows = [
            RowText::new(
                shuffle_order.clone(),
                gettext(
                    locale,
                    // Translators: Explains the setting Shuffle order. Spotify, Even and Custom are its choices.
                    "Spotify shuffles its own way. Even makes every order as likely as any other. Custom follows the rules below.",
                ),
            ),
            RowText::new(
                spread_artists.clone(),
                gettext(
                    locale,
                    // Translators: Explains the setting Spread out artists.
                    "No two songs by the same artist in a row, where it can be helped.",
                ),
            )
            .when(custom),
            RowText::new(
                spread_albums.clone(),
                gettext(
                    locale,
                    // Translators: Explains the setting Spread out albums.
                    "No two songs from the same album in a row, where it can be helped.",
                ),
            )
            .when(custom),
            RowText::new(
                hold_back.clone(),
                gettext(
                    locale,
                    // Translators: Explains the setting Hold back songs played lately.
                    "How strongly the songs you played lately wait towards the end. At 0 they take their chances with the rest.",
                ),
            )
            .when(custom),
            RowText::new(
                favour.clone(),
                gettext(
                    locale,
                    // Translators: Explains the setting Favour of the Custom shuffle.
                    "Which songs tend to come up sooner.",
                ),
            )
            .when(custom),
            RowText::new(
                albums_together.clone(),
                gettext(
                    locale,
                    // Translators: Explains the setting Keep albums together.
                    "An album's songs play one after another in the album's order, and the albums are shuffled.",
                ),
            )
            .when(custom),
            RowText::new(
                repeatable.clone(),
                gettext(
                    locale,
                    // Translators: Explains the setting Same order every time.
                    "The same songs come in the same order each time you shuffle them.",
                ),
            )
            .when(custom),
            RowText::new(
                order_number,
                gettext(
                    locale,
                    // Translators: Explains the setting Order number.
                    "Another number gives another order.",
                ),
            )
            .when(custom && repeatable_on),
            RowText::new(
                shuffle_menu.clone(),
                if app.phone {
                    gettext(
                        locale,
                        // Translators: Explains the setting Menu on the Shuffle button, on a phone.
                        "Touch and hold the Shuffle button to choose how it shuffles.",
                    )
                } else {
                    gettext(
                        locale,
                        // Translators: Explains the setting Menu on the Shuffle button.
                        "Right-click the Shuffle button to choose how it shuffles.",
                    )
                },
            ),
        ];
        let focus = ui
            .data_mut(|data| data.remove_temp::<bool>(egui::Id::new(SHUFFLE_FOCUS_ID)))
            .unwrap_or(false);
        if shows(SettingsCategory::Listening)
            && section_matches(&needle, &shuffle_title, &shuffle_rows)
        {
            any_visible = true;
            heading.show(ui, &palette, locale, SettingsCategory::Listening);
            let top = ui.cursor().min.y;
            section(ui, &palette, &shuffle_title, |ui| {
                let modes: Vec<(ShuffleMode, String)> =
                    [ShuffleMode::Spotify, ShuffleMode::Even, ShuffleMode::Custom]
                        .into_iter()
                        .map(|mode| (mode, shuffle_mode_label(locale, mode)))
                        .collect();
                let width = choices_width(ui, &modes);
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &shuffle_title,
                    &shuffle_rows[0],
                    width,
                    |ui| {
                        if let Some(mode) =
                            choice_buttons(ui, &palette, &modes, app.settings.shuffle_mode)
                        {
                            // Through the action, so that an order playing
                            // here changes behind the playing song.
                            app.actions.push(Action::SetShuffleMode(mode));
                        }
                    },
                );
                if !app.plays_on_this_computer() {
                    shuffle_elsewhere(ui, &palette, locale);
                    ui.add_space(10.0);
                }
                let rules = &mut app.settings.shuffle_rules;
                filtered_row(ui, &palette, &needle, &shuffle_title, &shuffle_rows[1], |ui| {
                    changed |= widgets::switch(ui, &palette, &spread_artists, &mut rules.spread_artists)
                        .changed();
                });
                filtered_row(ui, &palette, &needle, &shuffle_title, &shuffle_rows[2], |ui| {
                    changed |= widgets::switch(ui, &palette, &spread_albums, &mut rules.spread_albums)
                        .changed();
                });
                filtered_row(ui, &palette, &needle, &shuffle_title, &shuffle_rows[3], |ui| {
                    changed |= setting_slider(
                        ui,
                        &palette,
                        &mut rules.hold_back,
                        0..=100,
                        |slider| slider,
                        |value| value,
                    )
                    .changed();
                });
                let favours: Vec<(ShuffleFavour, String)> = vec![
                    (
                        ShuffleFavour::None,
                        // Translators: A choice of the Custom shuffle's Favour setting: no songs are favoured.
                        pgettext(locale, "shuffle favour", "None").into_owned(),
                    ),
                    (
                        ShuffleFavour::RarelyPlayed,
                        // Translators: A choice of the Custom shuffle's Favour setting.
                        pgettext(locale, "shuffle favour", "Rarely played").into_owned(),
                    ),
                    (
                        ShuffleFavour::LongAgoAdded,
                        // Translators: A choice of the Custom shuffle's Favour setting: songs added to the playlist long ago.
                        pgettext(locale, "shuffle favour", "Added long ago").into_owned(),
                    ),
                    (
                        ShuffleFavour::Liked,
                        // Translators: A choice of the Custom shuffle's Favour setting: songs in Liked Songs.
                        pgettext(locale, "shuffle favour", "Liked").into_owned(),
                    ),
                ];
                let width = choices_width(ui, &favours);
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &shuffle_title,
                    &shuffle_rows[4],
                    width,
                    |ui| {
                        if let Some(choice) = choice_buttons(ui, &palette, &favours, rules.favour) {
                            rules.favour = choice;
                            changed = true;
                        }
                    },
                );
                filtered_row(ui, &palette, &needle, &shuffle_title, &shuffle_rows[5], |ui| {
                    changed |=
                        widgets::switch(ui, &palette, &albums_together, &mut rules.albums_together)
                            .changed();
                });
                filtered_row(ui, &palette, &needle, &shuffle_title, &shuffle_rows[6], |ui| {
                    changed |=
                        widgets::switch(ui, &palette, &repeatable, &mut rules.repeatable).changed();
                });
                filtered_row(ui, &palette, &needle, &shuffle_title, &shuffle_rows[7], |ui| {
                    changed |= setting_slider(
                        ui,
                        &palette,
                        &mut rules.seed,
                        1..=999,
                        |slider| slider,
                        |value| value,
                    )
                    .changed();
                });
                filtered_row(ui, &palette, &needle, &shuffle_title, &shuffle_rows[8], |ui| {
                    changed |=
                        widgets::switch(ui, &palette, &shuffle_menu, &mut app.settings.shuffle_menu)
                            .changed();
                });
            });
            if focus {
                let rect = egui::Rect::from_min_max(
                    egui::pos2(ui.min_rect().left(), top),
                    egui::pos2(ui.min_rect().right(), ui.cursor().min.y),
                );
                ui.scroll_to_rect(rect, Some(Align::TOP));
            }
        }
    }

    // The queue's own, which decides how often Spotify is asked for it.
    // Translators: A setting: the queue is read from Spotify less often.
    let queue_spaced = gettext(locale, "Refresh the queue less often");
    // Translators: A setting: after how many songs the queue is read from Spotify again.
    let queue_songs = gettext(locale, "Songs between refreshes");
    let queue_title = gettext(locale, "Queue");
    let queue_rows = [
        RowText::new(
            queue_spaced.clone(),
            gettext(
                locale,
                // Translators: Explains the setting Refresh the queue less often.
                "While the same playlist or album plays untouched, the queue moves by itself and Spotify is asked only once in so many songs. Starting something else, shuffling, changing the queue, or a change from another device refreshes it at once.",
            ),
        ),
        RowText::new(
            queue_songs,
            gettext(
                locale,
                // Translators: Explains the setting Songs between refreshes.
                "How many songs play before the queue is asked for again.",
            ),
        ),
    ];
    if shows(SettingsCategory::Listening) && section_matches(&needle, &queue_title, &queue_rows) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::Listening);
        section(ui, &palette, &queue_title, |ui| {
            filtered_row(ui, &palette, &needle, &queue_title, &queue_rows[0], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &queue_spaced,
                    &mut app.settings.queue_refresh_spaced,
                )
                .changed()
                {
                    changed = true;
                }
            });
            if app.settings.queue_refresh_spaced {
                filtered_row(ui, &palette, &needle, &queue_title, &queue_rows[1], |ui| {
                    if setting_slider(
                        ui,
                        &palette,
                        &mut app.settings.queue_refresh_songs,
                        crate::settings::QUEUE_REFRESH_SONGS,
                        |slider| slider,
                        |value| value,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                });
            }
        });
    }

    if shows(SettingsCategory::Listening) && (audio_processing && section_matches(&needle, &equalizer, &equalizer_rows)) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::Listening);
        section(ui, &palette, &sound, |ui| {
            filtered_row(
                ui,
                &palette,
                &needle,
                &equalizer,
                &equalizer_rows[0],
                |ui| {
                    let mut on = app.settings.eq_on;
                    if widgets::switch(ui, &palette, &equalizer, &mut on).changed() {
                        app.actions.push(Action::ToggleEq);
                    }
                },
            );
            // Three paragraphs: the built-in presets, those imported from
            // Spotify's app, and the ones saved here (#702). The imported and
            // saved ones carry their preamp too, and are the current one when
            // they match as well as a built-in one does.
            let spotify_presets = app.settings.eq_spotify_presets.clone();
            let user_presets = app.settings.eq_user_presets.clone();
            let matches = |preset: &crate::settings::UserEqPreset| {
                preset.bands_db == app.settings.eq_bands_db
                    && preset.preamp_db == app.settings.eq_preamp_db
            };
            let current_user = user_presets.iter().position(matches);
            let current = current_user
                .map(EqChip::Yours)
                .or_else(|| {
                    spotify_presets
                        .iter()
                        .position(matches)
                        .map(EqChip::Spotify)
                })
                .or_else(|| {
                    crate::eq::PRESETS
                        .iter()
                        .position(|preset| preset.bands_db == app.settings.eq_bands_db)
                        .map(EqChip::BuiltIn)
                })
                .unwrap_or(EqChip::None);
            let groups = [
                crate::eq::PRESETS
                    .iter()
                    .enumerate()
                    .map(|(index, preset)| (EqChip::BuiltIn(index), preset.name))
                    .collect::<Vec<_>>(),
                spotify_presets
                    .iter()
                    .enumerate()
                    .map(|(index, preset)| (EqChip::Spotify(index), preset.name.as_str()))
                    .collect(),
                user_presets
                    .iter()
                    .enumerate()
                    .map(|(index, preset)| (EqChip::Yours(index), preset.name.as_str()))
                    .collect(),
            ];
            let eq_extra_visible = equalizer_rows[1].matches(&needle, &equalizer);
            if eq_extra_visible {
                match widgets::chip_groups(ui, &palette, &groups, current) {
                    Some(EqChip::BuiltIn(index)) => {
                        app.actions.push(Action::ApplyEqPreset(index));
                    }
                    Some(EqChip::Spotify(index)) => app.actions.push(Action::ApplySpotifyEqPreset(
                        spotify_presets[index].name.clone(),
                    )),
                    Some(EqChip::Yours(index)) => app
                        .actions
                        .push(Action::ApplyUserEqPreset(user_presets[index].name.clone())),
                    Some(EqChip::None) | None => {}
                }
                ui.add_space(8.0);
                eq_preset_controls(
                    app,
                    ui,
                    current_user.map(|index| user_presets[index].name.as_str()),
                );
                ui.add_space(10.0);
                eq_curve(ui, &palette, &crate::app::eq_settings(&app.settings));
                ui.add_space(10.0);
                // The preamplifier, then a slider a band: in one row as
                // wide as they fit, narrower on a phone, or in two rows
                // where even that is too wide (round 178).
                // Translators: short label under the equalizer's preamplifier slider.
                let labels: Vec<String> = std::iter::once(pgettext(locale, "equalizer", "Pre").into_owned())
                    .chain(crate::eq::BANDS.iter().map(|hz| hertz(*hz)))
                    .collect();
                let widest = labels
                    .iter()
                    .map(|label| {
                        crate::bidi::layout_line(ui.painter(), label, theme::regular(11.5), palette.secondary)
                            .size()
                            .x
                    })
                    .fold(0.0, f32::max);
                let fit = eq_fit(ui.available_width(), labels.len(), widest);
                let on = app.settings.eq_on;
                // On a phone a slider takes a drag only near its track, so
                // a swipe between them scrolls the page (round 178 review).
                let grab = if app.phone { EQ_PHONE_GRAB } else { fit.width };
                for (row, chunk) in labels.chunks(fit.per_row).enumerate() {
                    let first = row * fit.per_row;
                    // Their tops in line: a centered row would step each
                    // slider down from the one before.
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = fit.gap;
                        for (offset, label) in chunk.iter().enumerate() {
                            let slider = first + offset;
                            let look = EqLook { width: fit.width, grab, on };
                            if slider == 0 {
                                let mut preamp = app.settings.eq_preamp_db;
                                if eq_slider(ui, &palette, label, &mut preamp, look) {
                                    app.actions.push(Action::SetEqPreamp(preamp));
                                }
                            } else {
                                let band = slider - 1;
                                let mut gain = app.settings.eq_bands_db[band];
                                if eq_slider(ui, &palette, label, &mut gain, look) {
                                    app.actions.push(Action::SetEqBand(band, gain));
                                }
                            }
                        }
                    });
                }
            }
        });
    }

    if shows(SettingsCategory::LibraryHome)
        && (section_matches(&needle, &library, &library_rows)
            || section_matches(&needle, &library, &library_more)
            || section_matches(&needle, &library, &library_sync_rows))
    {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::LibraryHome);
        section(ui, &palette, &library, |ui| {
            filtered_row(ui, &palette, &needle, &library, &library_rows[0], |ui| {
                let mut on = app.settings.library_sync;
                if widgets::switch(ui, &palette, &keep_in_step, &mut on).changed() {
                    app.actions.push(Action::SetLibrarySync(on));
                }
            });
            filtered_row(ui, &palette, &needle, &library, &library_rows[1], |ui| {
                use crate::settings::LibraryConflicts;
                ui.horizontal_wrapped(|ui| {
                    for (choice, label) in [
                        // Translators: When both orders changed: show both and choose each time.
                        (LibraryConflicts::Ask, gettext(locale, "Ask me")),
                        // Translators: When both orders changed: take the Spotify library's.
                        (LibraryConflicts::Spotify, gettext(locale, "Spotify's")),
                        // Translators: When both orders changed: keep Sirensong custom order.
                        (LibraryConflicts::Local, gettext(locale, "Mine")),
                    ] {
                        let chosen = app.settings.library_conflicts == choice;
                        let response = theme::soft_button(ui, &palette, None, &label, chosen);
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::RadioButton,
                                true,
                                chosen,
                                label.as_ref(),
                            )
                        });
                        if response.clicked() && !chosen {
                            app.settings.library_conflicts = choice;
                            changed = true;
                        }
                    }
                });
            });
            filtered_row(ui, &palette, &needle, &library, &library_rows[2], |ui| {
                if widgets::switch(ui, &palette, &start_in, &mut app.settings.start_in_folder)
                    .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &library, &library_rows[3], |ui| {
                let folders = crate::folders::folders(app.shown_tree());
                // Translators: The folder setting before a folder is chosen, or after the chosen one was removed.
                let none = gettext(locale, "Choose a folder");
                let selected = app
                    .settings
                    .start_folder
                    .as_ref()
                    .and_then(|id| folders.iter().find(|folder| &folder.id == id))
                    .map_or_else(|| none.to_string(), |folder| folder.name.clone());
                ui.add_enabled_ui(app.settings.start_in_folder, |ui| {
                    ui.with_layout(Layout::top_down(Align::Max), |ui| {
                        let response = egui::ComboBox::from_id_salt("start_folder")
                            .selected_text(selected.as_str())
                            .width(200.0_f32.min(ui.available_width()))
                            .show_ui(ui, |ui| {
                                for folder in &folders {
                                    let chosen =
                                        app.settings.start_folder.as_ref() == Some(&folder.id);
                                    // Each level of folder a step further in.
                                    let label = format!(
                                        "{}{}",
                                        "    ".repeat(folder.depth),
                                        folder.name
                                    );
                                    if ui.selectable_label(chosen, label).clicked() && !chosen {
                                        app.settings.start_folder = Some(folder.id.clone());
                                        changed = true;
                                    }
                                }
                            });
                        response.response.widget_info(|| {
                            let mut info = egui::WidgetInfo::labeled(
                                egui::WidgetType::ComboBox,
                                ui.is_enabled(),
                                start_folder.as_ref(),
                            );
                            info.current_text_value = Some(selected.clone());
                            info
                        });
                    });
                });
            });
            // Translators: Adds a folder of songs to local files.
            let add_folder = gettext(locale, "Add folder");
            // Translators: Adds songs to local files one at a time, as copies.
            let add_files = gettext(locale, "Add files");
            // Pill buttons are a little wider than soft ones. Narrow windows
            // put them under the text.
            let pill_width = |label: &str| theme::soft_button_width(ui, label) + 16.0;
            let folder_controls_width = pill_width(&add_folder) + pill_width(&add_files) + 6.0;
            filtered_row_sized(
                ui,
                &palette,
                &needle,
                &library,
                &library_more[0],
                folder_controls_width,
                |ui| {
                    // The control area lays out right-to-left: add the rightmost item first.
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if theme::pill_button(ui, &palette, &add_files, false).clicked() {
                        app.actions.push(Action::AddLocalFiles);
                    }
                    if theme::pill_button(ui, &palette, &add_folder, false).clicked() {
                        app.actions.push(Action::ChooseLocalFilesFolder);
                    }
                },
            );
            if library_more[0].matches(&needle, &library) {
                row_body(ui, &library_more[0], |ui, _| {
                    local_files_sources(app, ui, &open_folder);
                });
            }
            filtered_row(ui, &palette, &needle, &library, &library_more[1], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &sidebar_compact,
                    &mut app.settings.sidebar_compact,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &library, &library_sync_rows[0], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &show_waiting,
                    &mut app.settings.show_pending_sync,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &library, &library_sync_rows[1], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &library_sync_rows[1].title,
                    &mut app.settings.show_change_signs,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &library, &library_sync_rows[2], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &library_sync_rows[2].title,
                    &mut app.settings.playlist_end_room,
                )
                .changed()
                {
                    changed = true;
                }
            });
        });
    }

    if shows(SettingsCategory::LibraryHome) && (section_matches(&needle, &home_map, &home_rows)) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::LibraryHome);
        section(ui, &palette, &home_map, |ui| {
            filtered_row(ui, &palette, &needle, &home_map, &home_rows[0], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &playlist_map,
                    &mut app.settings.home.playlist_map,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &home_map, &home_rows[1], |ui| {
                let home = &mut app.settings.home;
                let was = home.same_map_layout;
                if widgets::switch(ui, &palette, &same_map_layout, &mut home.same_map_layout)
                    .changed()
                {
                    // Turned on, the Library takes Home's choice.
                    if home.same_map_layout && !was {
                        home.sidebar_map_layout = Some(home.map_layout);
                    }
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &home_map, &home_rows[2], |ui| {
                let mut one = !app.settings.home.both_maps;
                if widgets::switch(ui, &palette, &one_map, &mut one).changed() {
                    app.settings.home.both_maps = !one;
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &home_map, &home_rows[3], |ui| {
                if widgets::switch(ui, &palette, &map_search, &mut app.settings.home.map_search)
                    .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &home_map, &home_rows[4], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &map_highlight,
                    &mut app.settings.home.map_highlight,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &home_map, &home_rows[5], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &turn_at_pointer,
                    &mut app.settings.home.map_turn_at_pointer,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &home_map, &home_rows[6], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &turn_reversed,
                    &mut app.settings.home.map_turn_reversed,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &home_map, &home_rows[7], |ui| {
                if widgets::switch(ui, &palette, &alt_hold, &mut app.settings.home.map_alt_hold)
                    .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &home_map, &home_rows[8], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &bigger_centre,
                    &mut app.settings.home.map_bigger_near_centre,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &home_map, &home_rows[9], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &folder_bands,
                    &mut app.settings.home.map_folder_bands,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &home_map, &home_rows[10], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &absolute_colours,
                    &mut app.settings.home.map_absolute_colours,
                )
                .changed()
                {
                    changed = true;
                }
            });
            let home = &mut app.settings.home;
            for (row, label, value) in [
                (12, &folder_backgrounds, &mut home.map_folder_backgrounds),
                (16, &folder_fit, &mut home.map_folder_fit),
                (13, &loose_branch, &mut home.map_loose_branch),
                (14, &loose_near, &mut home.map_loose_near),
                (17, &loose_box, &mut home.map_loose_box),
            ] {
                filtered_row(ui, &palette, &needle, &home_map, &home_rows[row], |ui| {
                    if widgets::switch(ui, &palette, label, value).changed() {
                        changed = true;
                    }
                });
            }
            {
                use crate::settings::MapLeaves;
                // Translators: How the playlist map lays out a folder's playlists: in a line from the centre out.
                let line = gettext(locale, "Line");
                // Translators: How the playlist map lays out a folder's playlists: in rows with room for their names.
                let grid = gettext(locale, "Grid");
                // Translators: How the playlist map lays out a folder's playlists: packed close together.
                let clump = gettext(locale, "Packed");
                let choices = [
                    (MapLeaves::Line, line),
                    (MapLeaves::Grid, grid),
                    (MapLeaves::Clump, clump),
                ];
                let choices_width = choices
                    .iter()
                    .map(|(_, label)| theme::soft_button_width(ui, label))
                    .sum::<f32>()
                    + 6.0 * (choices.len() - 1) as f32;
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &home_map,
                    &home_rows[15],
                    choices_width,
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            // Laid right to left, so the last choice goes first.
                            for (mode, label) in choices.iter().rev() {
                                let selected = app.settings.home.map_leaves == *mode;
                                let response =
                                    theme::soft_button(ui, &palette, None, label, selected);
                                response.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::WidgetType::RadioButton,
                                        true,
                                        selected,
                                        &**label,
                                    )
                                });
                                if response.clicked() && !selected {
                                    app.settings.home.map_leaves = *mode;
                                    changed = true;
                                }
                            }
                        });
                    },
                );
            }
            {
                use crate::settings::MapNodeShape;
                // Translators: The shape of the playlists and folders on the playlist map: round.
                let circle = gettext(locale, "Round");
                // Translators: The shape of the playlists and folders on the playlist map: square.
                let square = gettext(locale, "Square");
                // Translators: The shape of the playlists and folders on the playlist map: squares with rounded corners.
                let rounded = gettext(locale, "Rounded");
                let choices = [
                    (MapNodeShape::Circle, circle),
                    (MapNodeShape::Square, square),
                    (MapNodeShape::Rounded, rounded),
                ];
                let choices_width = choices
                    .iter()
                    .map(|(_, label)| theme::soft_button_width(ui, label))
                    .sum::<f32>()
                    + 6.0 * (choices.len() - 1) as f32;
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &home_map,
                    &home_rows[18],
                    choices_width,
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            // Laid right to left, so the last choice goes first.
                            for (shape, label) in choices.iter().rev() {
                                let selected = app.settings.home.map_node_shape == *shape;
                                let response =
                                    theme::soft_button(ui, &palette, None, label, selected);
                                response.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::WidgetType::RadioButton,
                                        true,
                                        selected,
                                        &**label,
                                    )
                                });
                                if response.clicked() && !selected {
                                    app.settings.home.map_node_shape = *shape;
                                    changed = true;
                                }
                            }
                        });
                    },
                );
            }
            filtered_row(ui, &palette, &needle, &home_map, &home_rows[11], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &sidebar_colours,
                    &mut app.settings.home.sidebar_folder_colours,
                )
                .changed()
                {
                    changed = true;
                }
            });
        });
    }

    // Funnel: only what you ask for, as in the Funnel browser extension and
    // app, with a small way to each of them.
    if shows(SettingsCategory::LibraryHome) && (section_matches(&needle, &funnel, &funnel_rows)) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::LibraryHome);
        section(ui, &palette, &funnel, |ui| {
            filtered_row(ui, &palette, &needle, &funnel, &funnel_rows[0], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &only_asked,
                    &mut app.settings.only_what_i_ask_for,
                )
                .changed()
                {
                    changed = true;
                    // Autoplay is part of playback, set when it starts.
                    if app.settings.autoplay {
                        playback_dirty = true;
                    }
                    // Turned off, Home asks for the suggestions again.
                    if !app.settings.only_what_i_ask_for {
                        app.actions.push(Action::Reload(crate::model::Page::Home));
                    }
                }
            });
            if funnel_rows[0].matches(&needle, &funnel) {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    // Translators: A small link under the Funnel settings: the Funnel browser extension. Funnel is a name.
                    let extension = gettext(locale, "Funnel for Firefox");
                    let response = ui
                        .add(egui::Link::new(
                            egui::RichText::new(extension.as_ref())
                                .font(theme::regular(12.0))
                                .color(palette.secondary),
                        ))
                        .on_hover_text(FUNNEL_EXTENSION_URL);
                    if response.clicked() {
                        app.actions
                            .push(Action::OpenUrl(FUNNEL_EXTENSION_URL.to_owned()));
                    }
                    theme::text(ui, "\u{00b7}", theme::regular(12.0), palette.dim);
                    // Translators: A small label under the Funnel settings: the Funnel Android app, which has no page to link to yet. Funnel is a name.
                    theme::text(
                        ui,
                        gettext(locale, "Funnel for Android"),
                        theme::regular(12.0),
                        palette.dim,
                    );
                });
                ui.add_space(6.0);
            }
        });
    }

    if shows(SettingsCategory::Search) && (section_matches(&needle, &search_title, &search_rows)) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::Search);
        section(ui, &palette, &search_title, |ui| {
            filtered_row(
                ui,
                &palette,
                &needle,
                &search_title,
                &search_rows[0],
                |ui| {
                    use crate::model::SearchFilter;
                    ui.with_layout(Layout::top_down(Align::Max), |ui| {
                        let current = app.settings.search_default;
                        let selected = current.label(locale);
                        let response = egui::ComboBox::from_id_salt("search_default")
                            .selected_text(selected.as_ref())
                            .width(160.0_f32.min(ui.available_width()))
                            .show_ui(ui, |ui| {
                                for filter in SearchFilter::ALL {
                                    if ui
                                        .selectable_label(
                                            current == filter,
                                            filter.label(locale).as_ref(),
                                        )
                                        .clicked()
                                        && current != filter
                                    {
                                        app.actions.push(Action::SetSearchDefault(filter));
                                    }
                                }
                            });
                        response.response.widget_info(|| {
                            let mut info = egui::WidgetInfo::labeled(
                                egui::WidgetType::ComboBox,
                                ui.is_enabled(),
                                search_default.as_ref(),
                            );
                            info.current_text_value = Some(selected.to_string());
                            info
                        });
                    });
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &search_title,
                &search_rows[1],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &topbar_search,
                        &mut app.settings.settings_search_in_topbar,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &search_title,
                &search_rows[2],
                |ui| {
                    if widgets::switch(ui, &palette, &search_log, &mut app.settings.search_log)
                        .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &search_title,
                &search_rows[3],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &search_log_button,
                        &mut app.settings.search_log_button,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
        });
    }

    if shows(SettingsCategory::Look) && (section_matches(&needle, &appearance, &appearance_rows)) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::Look);
        section(ui, &palette, &appearance, |ui| {
            // A phone's folders are private to the app: nothing can open
            // the themes folder there.
            let folder_button = !cfg!(target_os = "android");
            // Wide enough for the theme's two buttons side by side.
            let theme_buttons_width = theme::soft_button_width(ui, &theme_guide)
                + if folder_button {
                    theme::soft_button_width(ui, &themes_folder) + 6.0
                } else {
                    0.0
                };
            filtered_row_sized(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[0],
                theme_buttons_width,
                |ui| {
                    ui.with_layout(Layout::top_down(Align::Max), |ui| {
                        let selected = app
                            .settings
                            .custom_theme
                            .as_deref()
                            .map(|filename| fastframe_theme::display_name(filename).into())
                            .unwrap_or_else(|| app.settings.theme.label(locale));
                        let response = egui::ComboBox::from_id_salt("appearance_theme")
                            .selected_text(selected.as_ref())
                            .width(200.0_f32.min(ui.available_width()))
                            .show_ui(ui, |ui| {
                                for choice in ThemeChoice::ALL {
                                    if ui
                                        .selectable_label(
                                            app.settings.custom_theme.is_none()
                                                && app.settings.theme == choice,
                                            choice.label(locale).as_ref(),
                                        )
                                        .clicked()
                                    {
                                        app.actions.push(Action::SetTheme(choice));
                                    }
                                }
                                if app.custom_themes.picker_themes().next().is_some() {
                                    ui.separator();
                                }
                                for theme in app.custom_themes.picker_themes() {
                                    if ui
                                        .selectable_label(
                                            app.settings.custom_theme.as_deref()
                                                == Some(theme.filename.as_str()),
                                            fastframe_theme::display_name(&theme.filename),
                                        )
                                        .clicked()
                                    {
                                        app.actions
                                            .push(Action::SetCustomTheme(theme.filename.clone()));
                                    }
                                }
                            });
                        response.response.widget_info(|| {
                            let mut info = egui::WidgetInfo::labeled(
                                egui::WidgetType::ComboBox,
                                ui.is_enabled(),
                                theme_title.as_ref(),
                            );
                            info.current_text_value = Some(selected.to_string());
                            info
                        });
                        // The guide to writing a theme sits beside the folder
                        // it goes in, and above it when both do not fit.
                        let (guide, folder) = (&theme_guide, &themes_folder);
                        let gap = 6.0;
                        let mut buttons = |ui: &mut egui::Ui| {
                            if theme::soft_button(ui, &palette, Some(Icon::Globe), guide, false)
                                .clicked()
                            {
                                app.actions.push(Action::OpenUrl(THEMES_GUIDE_URL.into()));
                            }
                            if folder_button
                                && theme::soft_button(
                                    ui,
                                    &palette,
                                    Some(Icon::ExternalLink),
                                    folder,
                                    false,
                                )
                                .clicked()
                            {
                                app.actions.push(Action::OpenThemesFolder);
                            }
                        };
                        let both = theme::soft_button_width(ui, guide)
                            + if folder_button {
                                theme::soft_button_width(ui, folder) + gap
                            } else {
                                0.0
                            };
                        if ui.available_width() >= both {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                buttons(ui);
                            });
                        } else {
                            ui.spacing_mut().item_spacing.y = gap;
                            buttons(ui);
                        }
                    });
                },
            );
            for (row, base) in [
                (&appearance_rows[11], fastframe_theme::Base::Light),
                (&appearance_rows[12], fastframe_theme::Base::Dark),
            ] {
                filtered_row(ui, &palette, &needle, &appearance, row, |ui| {
                    pair_picker(app, ui, base, &row.title);
                });
            }
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[13],
                |ui| super::theme_editor::start_button(app, ui),
            );
            if appearance_rows[13].matches(&needle, &appearance) {
                super::theme_editor::show(app, ui);
            }
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[1],
                |ui| language_picker(app, ui),
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[2],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &accent_from_art,
                        &mut app.settings.accent_from_art,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[4],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &tracklist_compact,
                        &mut app.settings.tracklist_compact,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[5],
                |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let mut zoom = app.settings.zoom;
                        if theme::soft_button(ui, &palette, None, "+", false).clicked() {
                            zoom = (zoom + 0.1).min(2.5);
                        }
                        theme::text(
                            ui,
                            format!("{:.0}%", zoom * 100.0),
                            theme::medium(13.5),
                            palette.text,
                        );
                        if theme::soft_button(ui, &palette, None, "-", false).clicked() {
                            zoom = (zoom - 0.1).max(0.5);
                        }
                        if (zoom - app.settings.zoom).abs() > 0.001 {
                            app.settings.zoom = zoom;
                            ui.ctx().set_zoom_factor(zoom);
                            app.mark_settings_dirty();
                        }
                    });
                },
            );
            for (index, label) in [(23, &menu_pin), (24, &menu_radio), (25, &menu_open)] {
                filtered_row(ui, &palette, &needle, &appearance, &appearance_rows[index], |ui| {
                    let items = &mut app.settings.menu_items;
                    let value = match index {
                        23 => &mut items.pin,
                        24 => &mut items.radio,
                        _ => &mut items.open_in_spotify,
                    };
                    if widgets::switch(ui, &palette, label, value).changed() {
                        changed = true;
                    }
                });
            }
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[22],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &stack_panels,
                        &mut app.settings.stack_side_panels,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            for (index, label) in [
                (29, &more_panes),
                (30, &any_number_of_panes),
                (31, &library_opens_beside),
            ] {
                filtered_row(ui, &palette, &needle, &appearance, &appearance_rows[index], |ui| {
                    let value = match index {
                        29 => &mut app.settings.more_panes,
                        30 => &mut app.settings.any_number_of_panes,
                        _ => &mut app.settings.library_opens_beside,
                    };
                    if widgets::switch(ui, &palette, label, value).changed() {
                        changed = true;
                    }
                });
            }
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[28],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &queue_flipped,
                        &mut app.settings.queue_flipped,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[26],
                |ui| {
                    let mut on = app.settings.lyrics_from_lrclib;
                    if widgets::switch(ui, &palette, &lyrics_from_lrclib, &mut on).changed() {
                        app.actions.push(Action::SetLyricsFromLrclib(on));
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[32],
                |ui| {
                    let mut on = app.settings.lyrics_word_fill;
                    if widgets::switch(ui, &palette, &lyrics_word_fill, &mut on).changed() {
                        app.actions.push(Action::SetLyricsWordFill(on));
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[33],
                |ui| {
                    let mut on = app.settings.lyrics_play_from_moved;
                    if widgets::switch(ui, &palette, &lyrics_play_from_moved, &mut on).changed() {
                        app.actions.push(Action::SetLyricsPlayFromMoved(on));
                    }
                },
            );
            if cfg!(target_os = "linux") {
                filtered_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[6],
                    |ui| {
                        if widgets::switch(
                            ui,
                            &palette,
                            &middle_click,
                            &mut app.settings.middle_click_autoscroll,
                        )
                        .changed()
                        {
                            changed = true;
                        }
                    },
                );
            }
            if show_custom_titlebar {
                filtered_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[7],
                    |ui| {
                        let mut custom = app.settings.custom_titlebar;
                        if widgets::switch(ui, &palette, &custom_titlebar, &mut custom).changed() {
                            app.actions.push(Action::SetCustomTitlebar(custom));
                        }
                    },
                );
                filtered_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[16],
                    |ui| {
                        // It shows only in the window without a title.
                        ui.add_enabled_ui(app.settings.custom_titlebar, |ui| {
                            if widgets::switch(
                                ui,
                                &palette,
                                &show_version,
                                &mut app.settings.show_version,
                            )
                            .changed()
                            {
                                changed = true;
                            }
                        });
                    },
                );
            }
            {
                use crate::settings::RequestCounter;
                let choices = [
                    (RequestCounter::Off, gettext(locale, "Off")),
                    // Translators: Request counter: shown as a percentage.
                    (RequestCounter::Percent, gettext(locale, "Percent")),
                    // Translators: Request counter: shown as a percentage on a small progress bar.
                    (RequestCounter::Bar, gettext(locale, "Bar")),
                ];
                let choice_gap = 6.0;
                let choices_width = choices
                    .iter()
                    .map(|(_, label)| theme::soft_button_width(ui, label))
                    .sum::<f32>()
                    + choice_gap * (choices.len() - 1) as f32;
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[27],
                    choices_width,
                    |ui| {
                        let mut choose = |ui: &mut egui::Ui, mode: RequestCounter, label: &str| {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                label,
                                app.settings.request_counter == mode,
                            )
                            .clicked()
                                && app.settings.request_counter != mode
                            {
                                app.settings.request_counter = mode;
                                changed = true;
                            }
                        };
                        if ui.available_width() >= choices_width {
                            // Laid right to left, so the last choice goes first.
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = choice_gap;
                                for (mode, label) in choices.iter().rev() {
                                    choose(ui, *mode, label);
                                }
                            });
                        } else {
                            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                                ui.spacing_mut().item_spacing.y = choice_gap;
                                for (mode, label) in &choices {
                                    choose(ui, *mode, label);
                                }
                            });
                        }
                    },
                );
            }
        });
    }

    // A computer's player bar, its parts shown and arranged (round 179). A
    // phone's stacked bar keeps its own.
    // Translators: A section of Settings: the parts of the player bar along the window's foot, which can be hidden and moved.
    let play_bar = gettext(locale, "Play bar");
    let play_bar_rows = [
        RowText::new(
            // Translators: A setting: which parts of the player bar show, ticked in a list under it.
            gettext(locale, "Parts shown"),
            // Translators: Explains the setting Parts shown.
            gettext(
                locale,
                "Untick a part to hide it; the others close up to take its room. The percent box is the same as Volume percent box.",
            ),
        ),
        RowText::new(
            crate::ui::player_bar::snap_label(locale),
            // Translators: Explains the setting Snap to places.
            gettext(
                locale,
                "A part dragged along the bar lands in the nearest gap between the others. Off, it stays just where you drop it, and the others close up.",
            ),
        ),
        RowText::new(
            // Translators: A setting's title: the player bar's parts are dragged along the bar itself.
            gettext(locale, "Arrange in the bar"),
            // Translators: Explains the setting Arrange in the bar and its Arrange button.
            gettext(
                locale,
                "Outlines the bar's parts so you can drag them along it. Meanwhile its buttons do nothing. Done or Esc finishes.",
            ),
        ),
        RowText::new(
            crate::ui::player_bar::reset_label(locale),
            // Translators: Explains the setting Reset play bar and its Reset button.
            gettext(locale, "Shows every part again, in its usual place."),
        ),
        RowText::new(
            // Translators: A setting's title: which lines about the playing song show beside its cover in the player bar, ticked in a list under it.
            gettext(locale, "Lines beside the cover"),
            // Translators: Explains the setting Lines beside the cover. The title and the artists always show.
            gettext(
                locale,
                "Where the song plays from stands over the title, and its album under it. In a short bar they move beside the title and the artists, or leave room for them.",
            ),
        ),
    ];
    if !cfg!(target_os = "android")
        && shows(SettingsCategory::Look)
        && section_matches(&needle, &play_bar, &play_bar_rows)
    {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::Look);
        section(ui, &palette, &play_bar, |ui| {
            filtered_note(ui, &palette, &needle, &play_bar, &play_bar_rows[0]);
            if play_bar_rows[0].matches(&needle, &play_bar) {
                if crate::ui::player_bar::parts_checklist(app, ui) {
                    changed = true;
                }
                ui.add_space(10.0);
            }
            filtered_row(ui, &palette, &needle, &play_bar, &play_bar_rows[1], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &play_bar_rows[1].title,
                    &mut app.settings.player_bar_snap,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &play_bar, &play_bar_rows[2], |ui| {
                // A narrow window's bar is stacked and keeps its own layout.
                let narrow = crate::ui::player_bar::stacked(ui.ctx().content_rect().width());
                let arrange = ui
                    .add_enabled_ui(!narrow, |ui| {
                        // Translators: A button: the player bar's parts are outlined to be dragged along it.
                        theme::pill_button(ui, &palette, &gettext(locale, "Arrange"), true)
                    })
                    .inner
                    .on_disabled_hover_text(gettext(
                        locale,
                        // Translators: Hover note on the greyed Arrange button in Settings when the window is too narrow: a narrow window's player bar is stacked in two rows and can't be arranged.
                        "Widen the window to arrange the bar. A narrow window's bar keeps its own layout.",
                    ));
                if arrange.clicked() {
                    crate::ui::player_bar::set_arranging(ui.ctx(), true);
                }
            });
            filtered_row(ui, &palette, &needle, &play_bar, &play_bar_rows[3], |ui| {
                // Translators: A button: puts the player bar back as it came.
                if theme::soft_button(ui, &palette, None, &gettext(locale, "Reset"), false)
                    .clicked()
                {
                    crate::ui::player_bar::reset_arrangement(&mut app.settings);
                    changed = true;
                }
            });
            filtered_note(ui, &palette, &needle, &play_bar, &play_bar_rows[4]);
            if play_bar_rows[4].matches(&needle, &play_bar)
                && crate::ui::player_bar::song_lines_checklist(app, ui)
            {
                changed = true;
            }
        });
    }

    // A phone lays the app out as panes: their order, and which show.
    if crate::ui::phone::panes::enabled()
        && shows(SettingsCategory::Look)
        && section_matches(
            &needle,
            "Panes",
            &[RowText::new("Panes", "The order of the panes, and which show")],
        )
    {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::Look);
        section(ui, &palette, "Panes", |ui| {
            if crate::ui::phone::panes::order_editor(app, ui) {
                changed = true;
            }
        });
    }

    // A phone's build leaves MilkDrop out.
    let milkdrop_shown =
        !cfg!(target_os = "android") && section_matches(&needle, "MilkDrop", &milkdrop_rows);
    if shows(SettingsCategory::Look)
        && visualizers
        && (milkdrop_shown || section_matches(&needle, &visualizers_title, &visualizer_rows))
    {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::Look);
        section(ui, &palette, &visualizers_title, |ui| {
            {
                use crate::settings::PlayerBarVis;
                let choices = [
                    (PlayerBarVis::Off, gettext(locale, "Off")),
                    (PlayerBarVis::Spectrum, gettext(locale, "Spectrum")),
                    (PlayerBarVis::Waveform, gettext(locale, "Waveform")),
                    // Translators: Player bar visualizer: the spectrum and the waveform together.
                    (PlayerBarVis::Both, gettext(locale, "Both")),
                ];
                let choice_gap = 6.0;
                let choices_width = choices
                    .iter()
                    .map(|(_, label)| theme::soft_button_width(ui, label))
                    .sum::<f32>()
                    + choice_gap * (choices.len() - 1) as f32;
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &visualizers_title,
                    &visualizer_rows[0],
                    choices_width,
                    |ui| {
                        let mut choose = |ui: &mut egui::Ui, mode: PlayerBarVis, label: &str| {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                label,
                                app.settings.player_bar_vis == mode,
                            )
                            .clicked()
                                && app.settings.player_bar_vis != mode
                            {
                                app.settings.player_bar_vis = mode;
                                changed = true;
                            }
                        };
                        if ui.available_width() >= choices_width {
                            // Laid right to left, so the last choice goes first.
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = choice_gap;
                                for (mode, label) in choices.iter().rev() {
                                    choose(ui, *mode, label);
                                }
                            });
                        } else {
                            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                                ui.spacing_mut().item_spacing.y = choice_gap;
                                for (mode, label) in &choices {
                                    choose(ui, *mode, label);
                                }
                            });
                        }
                    },
                );
            }
            filtered_row(
                ui,
                &palette,
                &needle,
                &visualizers_title,
                &visualizer_rows[1],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &player_bar_vis_click,
                        &mut app.settings.player_bar_vis_click,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &visualizers_title,
                &visualizer_rows[12],
                |ui| {
                    if widgets::switch(ui, &palette, &horizon_glow, &mut app.settings.horizon_glow)
                        .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &visualizers_title,
                &visualizer_rows[13],
                |ui| {
                    if widgets::switch(ui, &palette, &idle_stage, &mut app.settings.idle_stage)
                        .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &visualizers_title,
                &visualizer_rows[15],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &player_bar_boxes,
                        &mut app.settings.player_bar_boxes,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &visualizers_title,
                &visualizer_rows[4],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &waveform_seek,
                        &mut app.settings.waveform_seek,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            if app.settings.waveform_seek {
                filtered_row(
                    ui,
                    &palette,
                    &needle,
                    &visualizers_title,
                    &visualizer_rows[5],
                    |ui| {
                        if widgets::switch(
                            ui,
                            &palette,
                            &waveform_rainbow,
                            &mut app.settings.waveform_rainbow,
                        )
                        .changed()
                        {
                            changed = true;
                        }
                    },
                );
                filtered_row(
                    ui,
                    &palette,
                    &needle,
                    &visualizers_title,
                    &visualizer_rows[14],
                    |ui| {
                        if widgets::switch(
                            ui,
                            &palette,
                            &waveform_full_width,
                            &mut app.settings.waveform_full_width,
                        )
                        .changed()
                        {
                            changed = true;
                        }
                    },
                );
                // Only a computer's bar has the narrow seek bar to place.
                if !app.settings.waveform_full_width && !cfg!(target_os = "android") {
                    use crate::settings::WaveformPlace;
                    let places = [
                        // Translators: Small waveform's place: at the left end of its room.
                        (WaveformPlace::Left, pgettext(locale, "waveform place", "Left")),
                        // Translators: Small waveform's place: in the middle of its room.
                        (WaveformPlace::Center, pgettext(locale, "waveform place", "Center")),
                        // Translators: Small waveform's place: at the right end of its room.
                        (WaveformPlace::Right, pgettext(locale, "waveform place", "Right")),
                    ];
                    let gap = 6.0;
                    let width = places
                        .iter()
                        .map(|(_, label)| theme::soft_button_width(ui, label))
                        .sum::<f32>()
                        + gap * (places.len() - 1) as f32;
                    filtered_row_sized(
                        ui,
                        &palette,
                        &needle,
                        &visualizers_title,
                        &visualizer_rows[16],
                        width,
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                // Laid right to left, so the last choice goes first.
                                for (place, label) in places.iter().rev() {
                                    if theme::soft_button(
                                        ui,
                                        &palette,
                                        None,
                                        label,
                                        app.settings.waveform_place == *place,
                                    )
                                    .clicked()
                                        && app.settings.waveform_place != *place
                                    {
                                        app.settings.waveform_place = *place;
                                        changed = true;
                                    }
                                }
                            });
                        },
                    );
                }
                use crate::settings::VisWithWave;
                let ways = [
                    // Translators: Visualizer with the waveform: the visualizer fades out around the seek bar.
                    (VisWithWave::Fade, pgettext(locale, "visualizer with the waveform", "Fade")),
                    // Translators: Visualizer with the waveform: no visualizer behind the seek bar, which moves with the sound instead.
                    (VisWithWave::Strip, pgettext(locale, "visualizer with the waveform", "Seek bar moves")),
                ];
                let way_gap = 6.0;
                let ways_width = ways
                    .iter()
                    .map(|(_, label)| theme::soft_button_width(ui, label))
                    .sum::<f32>()
                    + way_gap * (ways.len() - 1) as f32;
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &visualizers_title,
                    &visualizer_rows[11],
                    ways_width,
                    |ui| {
                        let mut choose = |ui: &mut egui::Ui, way: VisWithWave, label: &str| {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                label,
                                app.settings.vis_with_wave == way,
                            )
                            .clicked()
                                && app.settings.vis_with_wave != way
                            {
                                app.settings.vis_with_wave = way;
                                changed = true;
                            }
                        };
                        if ui.available_width() >= ways_width {
                            // Laid right to left, so the last choice goes first.
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = way_gap;
                                for (way, label) in ways.iter().rev() {
                                    choose(ui, *way, label);
                                }
                            });
                        } else {
                            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                                ui.spacing_mut().item_spacing.y = way_gap;
                                for (way, label) in &ways {
                                    choose(ui, *way, label);
                                }
                            });
                        }
                    },
                );
                filtered_row(
                    ui,
                    &palette,
                    &needle,
                    &visualizers_title,
                    &visualizer_rows[7],
                    |ui| {
                        if theme::soft_button(
                            ui,
                            &palette,
                            Some(Icon::Trash),
                            &gettext(locale, "Clear waveforms"),
                            false,
                        )
                        .clicked()
                        {
                            app.actions.push(Action::ClearWaveforms);
                        }
                    },
                );
            }
            {
                use crate::settings::TransportSide;
                let sides = [
                    // Translators: The Play buttons setting: at the left end of the player bar.
                    (TransportSide::Left, pgettext(locale, "play buttons", "Left")),
                    // Translators: The Play buttons setting: at the right end of the player bar.
                    (TransportSide::Right, pgettext(locale, "play buttons", "Right")),
                ];
                let gap = 6.0;
                let width = sides
                    .iter()
                    .map(|(_, label)| theme::soft_button_width(ui, label))
                    .sum::<f32>()
                    + gap;
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &visualizers_title,
                    &visualizer_rows[6],
                    width,
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            // Laid right to left, so the last choice goes first.
                            for (side, label) in sides.iter().rev() {
                                if theme::soft_button(
                                    ui,
                                    &palette,
                                    None,
                                    label,
                                    app.settings.transport_side == *side,
                                )
                                .clicked()
                                    && app.settings.transport_side != *side
                                {
                                    app.settings.transport_side = *side;
                                    // The bar goes back as it stands with
                                    // the play buttons at that end.
                                    app.settings.player_bar_layout = None;
                                    changed = true;
                                }
                            }
                        });
                    },
                );
            }
            // A phone's bar has its thin slider, which neither changes.
            let volume_rows = !cfg!(target_os = "android");
            for (row, label, value) in [
                (&visualizer_rows[8], &volume_snap, &mut app.settings.volume_snap),
                (&visualizer_rows[9], &volume_box, &mut app.settings.volume_box),
                (&visualizer_rows[10], &song_colours, &mut app.settings.song_colours),
            ]
            .into_iter()
            .enumerate()
            .filter(|(index, _)| volume_rows || *index == 2)
            .map(|(_, row)| row)
            {
                filtered_row(ui, &palette, &needle, &visualizers_title, row, |ui| {
                    if widgets::switch(ui, &palette, label, value).changed() {
                        changed = true;
                    }
                });
            }
            filtered_row(
                ui,
                &palette,
                &needle,
                &visualizers_title,
                &visualizer_rows[2],
                |ui| {
                    if let Some(rate) = frame_rate_dial(
                        ui,
                        &palette,
                        locale,
                        app.visualiser_screen_hz(),
                        app.settings.visualizer_fps,
                    ) {
                        app.settings.visualizer_fps = rate;
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &visualizers_title,
                &visualizer_rows[3],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &full_rate_unfocused,
                        &mut app.settings.full_rate_unfocused,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            if milkdrop_shown {
                skin_part(ui, &palette, "MilkDrop", |ui| {
                    filtered_row(ui, &palette, &needle, "MilkDrop", &milkdrop_rows[0], |ui| {
                        let mut open = app.settings.milkdrop_open;
                        if widgets::switch(ui, &palette, &milkdrop_window, &mut open).changed() {
                            app.actions.push(Action::ToggleWinampMilkdrop);
                        }
                    });
                    let downloading = app.winamp.presets.downloading();
                    filtered_row(
                        ui,
                        &palette,
                        &needle,
                        "MilkDrop",
                        &milkdrop_rows[1],
                        |_ui| {},
                    );
                    // Three buttons are wider than a row's control slot; they get a
                    // line of their own under the words.
                    if milkdrop_rows[1].matches(&needle, "MilkDrop")
                        || milkdrop_rows[5].matches(&needle, "MilkDrop")
                    {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (index, pack) in crate::milkdrop::PACKS.iter().enumerate() {
                                let label = match downloading {
                                    Some(name) if name == pack.name => {
                                        gettext(locale, "Fetching...").into_owned()
                                    }
                                    // Translators: {pack} is the name of a MilkDrop preset pack.
                                    _ => gettext(locale, "Get {pack}").replace("{pack}", pack.name),
                                };
                                if theme::soft_button(
                                    ui,
                                    &palette,
                                    Some(Icon::Globe),
                                    &label,
                                    false,
                                )
                                .on_hover_text(pack.note)
                                .clicked()
                                    && downloading.is_none()
                                {
                                    app.actions.push(Action::DownloadMilkdropPack(index));
                                }
                            }
                            if theme::soft_button(
                                ui,
                                &palette,
                                Some(Icon::ExternalLink),
                                &open_folder,
                                false,
                            )
                            .clicked()
                            {
                                app.actions.push(Action::OpenMilkdropFolder);
                            }
                        });
                        ui.add_space(10.0);
                    }
                    filtered_row(ui, &palette, &needle, "MilkDrop", &milkdrop_rows[2], |ui| {
                        let mut seconds = app.settings.milkdrop_seconds.clamp(2, 300);
                        let changed = setting_slider(
                            ui,
                            &palette,
                            &mut seconds,
                            2..=300,
                            |slider| slider.logarithmic(true),
                            |value| value.suffix(" s"),
                        )
                        .changed();
                        if changed {
                            app.actions.push(Action::SetMilkdropSeconds(seconds));
                        }
                    });
                    filtered_row(ui, &palette, &needle, "MilkDrop", &milkdrop_rows[3], |ui| {
                        if let Some(rate) = frame_rate_dial(
                            ui,
                            &palette,
                            locale,
                            screen_hz,
                            app.settings.milkdrop_fps,
                        ) {
                            app.actions.push(Action::SetMilkdropFps(rate));
                        }
                    });
                    filtered_row(ui, &palette, &needle, "MilkDrop", &milkdrop_rows[4], |ui| {
                        let current = app.settings.milkdrop_scale.max(1);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (scale, label) in [
                                (1u32, pgettext(locale, "resolution", "Full")),
                                (2, pgettext(locale, "resolution", "Half")),
                                (4, pgettext(locale, "resolution", "Quarter")),
                            ] {
                                if theme::soft_button(ui, &palette, None, &label, scale == current)
                                    .clicked()
                                    && scale != current
                                {
                                    app.actions.push(Action::SetMilkdropScale(scale));
                                }
                            }
                        });
                    });
                });
            }
        });
    }

    // A phone has one window and no mini player.
    if !cfg!(target_os = "android")
        && shows(SettingsCategory::Look)
        && (section_matches(&needle, &mini_player, &mini_rows))
    {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::Look);
        section(ui, &palette, &mini_player, |ui| {
            filtered_row(ui, &palette, &needle, &mini_player, &mini_rows[0], |ui| {
                if theme::pill_button(ui, &palette, &gettext(locale, "Switch to it"), true)
                    .clicked()
                {
                    app.actions.push(Action::ToggleWinampWindow);
                }
            });
            filtered_row(ui, &palette, &needle, &mini_player, &mini_rows[8], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &mini_beside,
                    &mut app.settings.mini_player_beside,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &mini_player, &mini_rows[7], |ui| {
                if theme::soft_button(ui, &palette, Some(Icon::ExternalLink), &open_folder, false)
                    .clicked()
                {
                    app.actions.push(Action::OpenSkinsFolder);
                }
            });
            let choices = app.winamp.choices.clone();
            let generation = app.winamp.choices_generation();
            let listed = app.winamp.choices_known();
            app.winamp.previews.begin(
                ui.ctx(),
                &app.dirs.skin_preview_dir(),
                &choices,
                generation,
                listed,
            );
            let showing = app
                .settings
                .skin
                .as_deref()
                .and_then(|name| choices.iter().position(|choice| choice.name == name));
            if mini_rows[1].matches(&needle, &mini_player) {
                skin_part(ui, &palette, &winamp_title, |ui| {
                    skin_note(
                        ui,
                        &palette,
                        &gettext(
                            locale,
                            "Classic .wsz skins. Find more at the Winamp Skin Museum.",
                        ),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if theme::soft_button(
                            ui,
                            &palette,
                            Some(Icon::Globe),
                            &gettext(locale, "Skin Museum"),
                            false,
                        )
                        .clicked()
                        {
                            app.actions
                                .push(Action::OpenUrl("https://skins.webamp.org/".into()));
                        }
                    });
                    ui.add_space(6.0);
                    let kept: Vec<usize> = (0..choices.len())
                        .filter(|index| choices[*index].kind == SkinKind::Winamp)
                        .collect();
                    let mut cards = vec![Card {
                        key: BUILT_IN,
                        label: "Sirensong",
                    }];
                    cards.extend(kept.iter().map(|index| Card {
                        key: &choices[*index].name,
                        label: choices[*index].label(),
                    }));
                    // With a Windows Media Player skin on, nothing here is.
                    let current = match showing {
                        None => Some(0),
                        Some(index) => kept.iter().position(|kept| *kept == index).map(|at| at + 1),
                    };
                    let picked =
                        skin_cards::grid(ui, &palette, &mut app.winamp.previews, &cards, current);
                    if let Some(picked) = picked {
                        app.actions.push(Action::SetSkin(
                            picked
                                .checked_sub(1)
                                .map(|at| choices[kept[at]].name.clone()),
                        ));
                    }
                });
            }
            if mini_rows[2].matches(&needle, &mini_player) {
                skin_part(ui, &palette, &player_title, |ui| {
                    skin_note(
                        ui,
                        &palette,
                        &gettext(
                            locale,
                            "Windows Media Player .wmz skins. Find more in the Internet Archive's collection.",
                        ),
                    );
                    ui.add_space(6.0);
                    if theme::soft_button(
                        ui,
                        &palette,
                        Some(Icon::Globe),
                        &gettext(locale, "Windows Media Player Skins Collection"),
                        false,
                    )
                    .clicked()
                    {
                        app.actions.push(Action::OpenUrl(
                            "https://archive.org/details/windowsmediaplayerskinscollection".into(),
                        ));
                    }
                    let kept: Vec<usize> = (0..choices.len())
                        .filter(|index| choices[*index].kind == SkinKind::WindowsMediaPlayer)
                        .collect();
                    ui.add_space(6.0);
                    // What comes with the app is not an installed skin.
                    if kept
                        .iter()
                        .all(|index| crate::skin::SHIPPED.contains(&choices[*index].name.as_str()))
                    {
                        skin_note(
                            ui,
                            &palette,
                            &gettext(
                                locale,
                                "Installed skins are in {folder}. None of this kind yet.",
                            )
                            .replace("{folder}", &skins_folder.display().to_string()),
                        );
                    }
                    if !kept.is_empty() {
                        let cards: Vec<Card> = kept
                            .iter()
                            .map(|index| Card {
                                key: &choices[*index].name,
                                label: choices[*index].label(),
                            })
                            .collect();
                        let current =
                            showing.and_then(|index| kept.iter().position(|kept| *kept == index));
                        let picked = skin_cards::grid(
                            ui,
                            &palette,
                            &mut app.winamp.previews,
                            &cards,
                            current,
                        );
                        if let Some(picked) = picked {
                            app.actions
                                .push(Action::SetSkin(Some(choices[kept[picked]].name.clone())));
                        }
                    }
                });
            }
            app.winamp.previews.finish();
            filtered_row(ui, &palette, &needle, &mini_player, &mini_rows[3], |ui| {
                let mut random = app.settings.random_skin;
                if widgets::switch(ui, &palette, &random_skin, &mut random).changed() {
                    app.actions.push(Action::SetRandomSkin(random));
                }
            });
            filtered_row(ui, &palette, &needle, &mini_player, &mini_rows[4], |ui| {
                let scale = crate::winamp::WinampState::scale(
                    &app.settings,
                    ui.ctx().pixels_per_point(),
                    &app.winamp.skin,
                );
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for candidate in 1..=crate::winamp::MAX_SCALE {
                        let label = format!("{candidate}x");
                        if theme::soft_button(ui, &palette, None, &label, candidate == scale)
                            .clicked()
                            && candidate != scale
                        {
                            app.actions.push(Action::SetSkinScale(candidate as u8));
                        }
                    }
                });
            });
            filtered_row(ui, &palette, &needle, &mini_player, &mini_rows[5], |ui| {
                ui.add_enabled_ui(app.window_level_supported, |ui| {
                    let mut on_top = app.settings.winamp_on_top && app.window_level_supported;
                    if widgets::switch(ui, &palette, &always_on_top, &mut on_top).changed() {
                        app.actions.push(Action::ToggleWinampOnTop);
                    }
                });
            });
            if app.taskbar_setting_visible() {
                filtered_row(ui, &palette, &needle, &mini_player, &mini_rows[6], |ui| {
                    let mut visible = app.settings.winamp_show_taskbar;
                    let response = widgets::switch(ui, &palette, &show_in_taskbar, &mut visible);
                    if response.changed() {
                        app.actions.push(Action::SetWinampTaskbar(visible));
                    }
                    #[cfg(any(test, feature = "demo"))]
                    if app.demo_windows_controls {
                        let id = egui::Id::new("demo-winamp-taskbar-focus");
                        if !ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false) {
                            response.scroll_to_me(Some(Align::Center));
                            ui.data_mut(|data| data.insert_temp(id, true));
                        }
                    }
                });
            }
        });
    }

    // The Colors page (round 173): every folder and playlist, and palettes.
    // Translators: A section on the Colors page in Settings: every folder
    // and playlist of the Library, with its color.
    let colour_items = gettext(locale, "Folders and playlists");
    let colour_items_rows = [RowText::new(
        colour_items.clone(),
        gettext(
            locale,
            // Translators: What the section Folders and playlists on the Colors page holds.
            "Every folder and playlist in the Library, with its color: its own, or the automatic one from the map's rainbow. Press a color to change it, or tick several to color them at once.",
        ),
    )];
    // Translators: A section on the Colors page in Settings: whole colorings
    // of the Library, kept to switch between and share.
    let palettes_title = gettext(locale, "Palettes");
    let palettes_rows = [RowText::new(
        palettes_title.clone(),
        // A phone has no dialogs to choose files with.
        if cfg!(target_os = "android") {
            gettext(
                locale,
                // Translators: What the section Palettes on the Colors page
                // holds, on a phone, which has no palette files.
                "A palette is a whole coloring of the Library. Press one to use it; the colors in use are kept first, so nothing is lost. Save the colors as a new palette.",
            )
        } else {
            gettext(
                locale,
                // Translators: What the section Palettes on the Colors page holds.
                "A palette is a whole coloring of the Library. Press one to use it; the colors in use are kept first, so nothing is lost. Save the colors as a new palette, or import and export palettes as files.",
            )
        },
    )];
    let colours_shown = shows(SettingsCategory::Colors)
        && (section_matches(&needle, &colour_items, &colour_items_rows)
            || section_matches(&needle, &palettes_title, &palettes_rows));
    if colours_shown {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::Colors);
        let rows = super::colours::page_rows(app, ui.ctx());
        if section_matches(&needle, &colour_items, &colour_items_rows) {
            section(ui, &palette, &colour_items, |ui| {
                super::colours::items(app, ui, &rows);
            });
        }
        if section_matches(&needle, &palettes_title, &palettes_rows) {
            section(ui, &palette, &palettes_title, |ui| {
                super::colours::palettes(app, ui, &rows);
            });
        }
    }

    if shows(SettingsCategory::Privacy) && section_matches(&needle, &history_title, &history_rows) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::Privacy);
        app.storage_usage.update(&app.dirs, ui.ctx());
        let size = |size: crate::storage::Size| match size {
            crate::storage::Size::Checking => gettext(locale, "Checking…").into_owned(),
            crate::storage::Size::Bytes(bytes) => crate::storage::format_bytes(bytes),
            crate::storage::Size::Unavailable => gettext(locale, "Unavailable").into_owned(),
        };
        let mut history_rows = history_rows;
        history_rows[0].title = format!("{} · {}", history_rows[0].title, size(app.storage_usage.sizes[2])).into();
        // The search log is one small file, read where it is.
        let log_size = std::fs::metadata(app.dirs.search_log_file()).map_or(0, |file| file.len());
        history_rows[2].title = format!(
            "{} · {}",
            history_rows[2].title,
            crate::storage::format_bytes(log_size)
        )
        .into();
        section(ui, &palette, &history_title, |ui| {
            filtered_row(ui, &palette, &needle, &history_title, &history_rows[0], |ui| {
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Trash),
                    &gettext(locale, "Clear history"),
                    false,
                )
                .clicked()
                {
                    app.actions.push(Action::ShowDialog(
                        crate::model::Dialog::ConfirmClearHistory,
                    ));
                }
            });
            filtered_row(ui, &palette, &needle, &history_title, &history_rows[1], |ui| {
                let keep = gettext(locale, "Keep every play");
                if widgets::switch(ui, &palette, &keep, &mut app.settings.keep_every_play).changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &history_title, &history_rows[2], |ui| {
                // Asks first, in the search log's own window.
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Trash),
                    &gettext(locale, "Clear search log"),
                    false,
                )
                .clicked()
                {
                    app.actions.push(Action::ShowDialog(crate::model::Dialog::SearchLog {
                        open: None,
                        clearing: true,
                    }));
                }
            });
            filtered_row(ui, &palette, &needle, &history_title, &history_rows[3], |ui| {
                let fold = gettext(locale, "Count repeats in Recents");
                if widgets::switch(ui, &palette, &fold, &mut app.settings.fold_repeats).changed() {
                    changed = true;
                    app.actions.push(Action::RebuildRecents);
                }
            });
        });
    }

    if shows(SettingsCategory::Privacy) && (section_matches(&needle, &vacuum, &vacuum_rows)) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::Privacy);
        section(ui, &palette, &vacuum, |ui| {
            let switches = [
                (0, vacuum_on.clone()),
                (1, hide_artist.clone()),
                (2, hide_playlist.clone()),
                (3, theme_titles.clone()),
                (4, own_profile.clone()),
                (5, own_playlists.clone()),
                (6, hide_pages.clone()),
                (9, hide_popularity.clone()),
            ];
            for (index, label) in switches {
                filtered_row(ui, &palette, &needle, &vacuum, &vacuum_rows[index], |ui| {
                    let settings = &mut app.settings.vacuum;
                    let value = match index {
                        0 => &mut settings.on,
                        1 => &mut settings.hide_artist_descriptions,
                        2 => &mut settings.hide_playlist_descriptions,
                        3 => &mut settings.show_theme_titles,
                        4 => &mut settings.replace_own_profile,
                        5 => &mut settings.replace_own_playlists,
                        9 => &mut settings.hide_popularity,
                        _ => &mut settings.hide_pages,
                    };
                    if widgets::switch(ui, &palette, &label, value).changed() {
                        changed = true;
                    }
                });
            }
            filtered_row(ui, &palette, &needle, &vacuum, &vacuum_rows[7], |ui| {
                use crate::vacuum::gate::Pictures;
                ui.horizontal_wrapped(|ui| {
                    for (pictures, label) in [
                        (Pictures::Museums, gettext(locale, "Museums")),
                        // Translators: Vacuum's pictures: shapes and rings drawn from each name.
                        (Pictures::Generated, gettext(locale, "Shapes")),
                        (Pictures::Custom, gettext(locale, "My list")),
                    ] {
                        let chosen = app.settings.vacuum.pictures == pictures;
                        if theme::soft_button(ui, &palette, None, &label, chosen).clicked()
                            && !chosen
                        {
                            app.settings.vacuum.pictures = pictures;
                            changed = true;
                        }
                    }
                    if app.settings.vacuum.pictures == Pictures::Custom {
                        let count = app.vacuum_picture_list().len();
                        theme::text(
                            ui,
                            // Translators: {count} is how many picture addresses the list of your own holds.
                            gettext(locale, "{count} pictures")
                                .replace("{count}", &count.to_string()),
                            theme::regular(12.5),
                            palette.secondary,
                        );
                        if theme::soft_button(
                            ui,
                            &palette,
                            None,
                            &gettext(locale, "Load a list…"),
                            false,
                        )
                        .clicked()
                        {
                            app.backend
                                .choose_vacuum_pictures(app.vacuum_picture_file());
                        }
                    }
                });
            });
            // The seed's field and button side by side, so the text wraps
            // before them and a narrow card puts them under it, rather than
            // the card growing wider than the others.
            let use_seed = gettext(locale, "Use this seed");
            let seed_width = SEED_FIELD_WIDTH + 6.0 + theme::soft_button_width(ui, &use_seed);
            filtered_row_sized(
                ui,
                &palette,
                &needle,
                &vacuum,
                &vacuum_rows[8],
                seed_width,
                |ui| {
                    let entry_id = egui::Id::new("vacuum-seed-entry");
                    let shown_id = egui::Id::new("vacuum-seed-shown");
                    ui.vertical(|ui| {
                        match app.settings.vacuum.seed.clone() {
                            None => {
                                theme::text(
                                    ui,
                                    gettext(locale, "Using the shared seed"),
                                    theme::regular(12.5),
                                    palette.secondary,
                                );
                            }
                            Some(seed) => {
                                let shown = ui
                                    .data(|data| data.get_temp::<bool>(shown_id))
                                    .unwrap_or(false);
                                theme::text(
                                    ui,
                                    if shown {
                                        seed.clone()
                                    } else {
                                        gettext(locale, "Using your own seed").into_owned()
                                    },
                                    theme::regular(12.5),
                                    palette.secondary,
                                );
                                ui.horizontal_wrapped(|ui| {
                                    let label = if shown {
                                        gettext(locale, "Hide")
                                    } else {
                                        gettext(locale, "Show")
                                    };
                                    if theme::soft_button(ui, &palette, None, &label, false)
                                        .clicked()
                                    {
                                        ui.data_mut(|data| data.insert_temp(shown_id, !shown));
                                    }
                                    if theme::soft_button(
                                        ui,
                                        &palette,
                                        None,
                                        &gettext(locale, "Copy"),
                                        false,
                                    )
                                    .clicked()
                                    {
                                        ui.ctx().copy_text(seed.clone());
                                    }
                                    if theme::soft_button(
                                        ui,
                                        &palette,
                                        None,
                                        &gettext(locale, "Save…"),
                                        false,
                                    )
                                    .clicked()
                                    {
                                        app.backend.save_vacuum_seed(seed.clone());
                                    }
                                    if theme::soft_button(
                                        ui,
                                        &palette,
                                        None,
                                        &gettext(locale, "Use the shared seed"),
                                        false,
                                    )
                                    .clicked()
                                    {
                                        app.settings.vacuum.seed = None;
                                        changed = true;
                                    }
                                });
                            }
                        }
                        let mut entry = ui
                            .data(|data| data.get_temp::<String>(entry_id))
                            .unwrap_or_default();
                        ui.horizontal_wrapped(|ui| {
                            let edit = ui.add(
                                egui::TextEdit::singleline(&mut entry)
                                    .hint_text(gettext(
                                        locale,
                                        "A seed of your own, 8 to 500 characters",
                                    ))
                                    .desired_width(SEED_FIELD_WIDTH),
                            );
                            if edit.changed() {
                                ui.data_mut(|data| data.insert_temp(entry_id, entry.clone()));
                            }
                            let valid = crate::vacuum::Seed::custom(&entry).is_some();
                            if ui
                                .add_enabled_ui(valid, |ui| {
                                    theme::soft_button(ui, &palette, None, &use_seed, false)
                                })
                                .inner
                                .clicked()
                            {
                                app.settings.vacuum.seed = Some(entry.clone());
                                ui.data_mut(|data| data.remove::<String>(entry_id));
                                changed = true;
                            }
                        });
                    });
                },
            );
        });
    }

    if shows(SettingsCategory::System) && (section_matches(&needle, &system, &system_rows)) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::System);
        section(ui, &palette, &system, |ui| {
            filtered_row(ui, &palette, &needle, &system, &system_rows[0], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &keep_playing,
                    &mut app.settings.keep_playing_in_background,
                )
                .changed()
                {
                    changed = true;
                }
            });
            // Applied by the app's next pass (App::sync_dock_icon).
            #[cfg(target_os = "macos")]
            filtered_row(ui, &palette, &needle, &system, &system_rows[1], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &show_in_dock,
                    &mut app.settings.mac_show_in_dock,
                )
                .changed()
                {
                    changed = true;
                }
            });
            {
                use crate::settings::TrayIcon;
                let choices = [
                    (TrayIcon::Colour, pgettext(locale, "tray icon", "Color")),
                    (TrayIcon::White, pgettext(locale, "tray icon", "White")),
                    (TrayIcon::Black, pgettext(locale, "tray icon", "Black")),
                ];
                let choice_gap = 6.0;
                let choices_width = choices
                    .iter()
                    .map(|(_, label)| theme::soft_button_width(ui, label))
                    .sum::<f32>()
                    + choice_gap * (choices.len() - 1) as f32;
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &system,
                    &system_rows[2],
                    choices_width,
                    |ui| {
                        let mut choose = |ui: &mut egui::Ui, icon: TrayIcon, label: &str| {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                label,
                                app.settings.tray_icon == icon,
                            )
                            .clicked()
                                && app.settings.tray_icon != icon
                            {
                                app.settings.tray_icon = icon;
                                changed = true;
                            }
                        };
                        if ui.available_width() >= choices_width {
                            // Laid right to left, so the last choice goes first.
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = choice_gap;
                                for (icon, label) in choices.iter().rev() {
                                    choose(ui, *icon, label);
                                }
                            });
                        } else {
                            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                                ui.spacing_mut().item_spacing.y = choice_gap;
                                for (icon, label) in &choices {
                                    choose(ui, *icon, label);
                                }
                            });
                        }
                    },
                );
            }
            if start_available {
                start_with_computer_row(
                    app,
                    ui,
                    &palette,
                    &needle,
                    &system,
                    &system_rows[3],
                    start_choice,
                );
            }
            #[cfg(target_os = "macos")]
            filtered_row(ui, &palette, &needle, &system, &system_rows[4], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &gettext(locale, "MacBook notch widget"),
                    &mut app.settings.mac_notch_widget,
                )
                .changed()
                {
                    changed = true;
                }
            });
            // An Android build can't install desktop releases: no update rows.
            if !cfg!(target_os = "android") {
                filtered_row(ui, &palette, &needle, &system, &system_rows[5], |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &update_checks,
                        &mut app.settings.check_for_updates,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                });
                filtered_note(ui, &palette, &needle, &system, &system_rows[6]);
                if system_rows[6].matches(&needle, &system)
                    && let Some(choice) = update_when_choices(app, ui, &palette)
                {
                    app.settings.set_update_when(choice);
                    changed = true;
                }
            }
        });
    }

    if shows(SettingsCategory::System) && (section_matches(&needle, &proxy, &proxy_rows)) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::System);
        ui.push_id("proxy-settings", |ui| {
    section(ui, &palette, &network, |ui| {
        widgets::setting_row(
            ui,
            &palette,
            &pgettext(locale, "proxy", "Mode"),
            &gettext(
                locale,
                "Off ignores environment variables. System uses them, and the OS proxy on macOS and Windows.",
            ),
            |_| {},
        );
        // The row's control slot is right-to-left and too narrow for four
        // choices; they sit on this line so they read Off, System, HTTP, SOCKS5.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for choice in ProxyMode::ALL {
                if theme::soft_button(
                    ui,
                    &palette,
                    None,
                    &choice.label(locale),
                    app.settings.proxy_mode == choice,
                )
                .clicked()
                    && app.settings.proxy_mode != choice
                {
                    app.settings.proxy_mode = choice;
                    changed = true;
                    app.actions.push(Action::ProxyEdited);
                    if choice.is_manual() {
                        proxy_dirty = true;
                    } else {
                        proxy_dirty = false;
                        app.actions.push(Action::ApplyProxy);
                    }
                }
            }
        });
        ui.add_space(10.0);
        if app.settings.proxy_mode.is_manual() {
            if widgets::proxy_manual_form(
                ui,
                &palette,
                app.locale,
                &mut app.settings.proxy_host,
                &mut app.settings.proxy_port,
                &mut app.settings.proxy_username,
                &mut app.settings.proxy_password,
            ) {
                changed = true;
                app.actions.push(Action::ProxyEdited);
                proxy_dirty = true;
            }
            ui.add_space(6.0);
            widgets::proxy_scope_note(ui, &palette, app.locale, app.settings.proxy_mode);
            ui.add_space(10.0);
        }
        if app.settings.proxy_mode.is_manual() {
            ui.horizontal(|ui| {
                if theme::pill_button(ui, &palette, &gettext(locale, "Apply settings"), true).clicked() {
                    app.actions.push(Action::ApplyProxy);
                    if app.settings.proxy_config().is_ok() {
                        proxy_dirty = false;
                    }
                }
            });
        } else {
            theme::subtle(
                ui,
                &palette,
                &match app.settings.proxy_mode {
                    ProxyMode::Off => gettext(locale, "Not using a proxy."),
                    ProxyMode::System => gettext(locale, "Using the system proxy."),
                    ProxyMode::Http | ProxyMode::Socks => "".into(),
                },
            );
        }
    });
        });
    }

    if shows(SettingsCategory::System)
        && (section_matches(&needle, &storage, &storage_rows)
            || section_matches(&needle, &storage, &keep_rows))
    {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::System);
        app.storage_usage.update(&app.dirs, ui.ctx());
        for (row, size) in storage_rows.iter_mut().zip(app.storage_usage.sizes) {
            let size = match size {
                crate::storage::Size::Checking => gettext(locale, "Checking…").into_owned(),
                crate::storage::Size::Bytes(bytes) => crate::storage::format_bytes(bytes),
                crate::storage::Size::Unavailable => gettext(locale, "Unavailable").into_owned(),
            };
            row.title = format!("{} · {size}", row.title).into();
        }
        section(ui, &palette, &storage, |ui| {
            filtered_row(ui, &palette, &needle, &storage, &storage_rows[0], |ui| {
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Trash),
                    &gettext(locale, "Clear artwork"),
                    false,
                )
                .clicked()
                {
                    app.actions.push(Action::ClearArtCache);
                }
            });
            filtered_row(ui, &palette, &needle, &storage, &storage_rows[1], |ui| {
                let label = if app.clearing_audio_cache {
                    gettext(locale, "Clearing…")
                } else {
                    gettext(locale, "Clear audio")
                };
                if ui
                    .add_enabled_ui(!app.clearing_audio_cache, |ui| {
                        theme::soft_button(ui, &palette, Some(Icon::Trash), &label, false)
                    })
                    .inner
                    .clicked()
                {
                    app.actions.push(Action::ClearAudioCache);
                }
            });
            app.keep.update(
                &app.dirs,
                app.settings.keep_level,
                app.settings.keep_since,
                ui.ctx(),
            );
            filtered_note(ui, &palette, &needle, &storage, &keep_rows[0]);
            if keep_rows[0].matches(&needle, &storage) {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for level in crate::settings::KeepLevel::ALL {
                        let current = app.settings.keep_level == level;
                        if theme::soft_button(ui, &palette, None, &level.label(locale), current)
                            .clicked()
                            && !current
                        {
                            app.actions.push(Action::SetKeepLevel(level));
                        }
                    }
                });
                ui.add_space(10.0);
            }
            let unused = app.keep.kept.map_or(0, |kept| kept.unused);
            filtered_row(ui, &palette, &needle, &storage, &keep_rows[1], |ui| {
                if unused > 0
                    && theme::soft_button(
                        ui,
                        &palette,
                        Some(Icon::Trash),
                        // Translators: A button beside Unused copies.
                        &gettext(locale, "Delete them"),
                        false,
                    )
                    .clicked()
                {
                    app.actions.push(Action::DeleteUnusedCopies);
                }
            });
            if let Some(kept) = app.keep.kept {
                keep_rows[2].title = format!(
                    "{} · {}",
                    keep_rows[2].title,
                    crate::storage::format_bytes(kept.saved)
                )
                .into();
            }
            filtered_row(ui, &palette, &needle, &storage, &keep_rows[2], |ui| {
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Trash),
                    // Translators: A button beside Saved from Spotify.
                    &gettext(locale, "Clear saved"),
                    false,
                )
                .clicked()
                {
                    app.actions.push(Action::ClearSaved);
                }
            });
            if let Some((songs, likes, bytes)) = app.kept.size() {
                keep_rows[3].description = format!(
                    "{} {} {}",
                    // Translators: Under Song details and likes. {songs} and {likes} are numbers; {size} a size such as 12 MB.
                    gettext(locale, "Songs: {songs} · Likes: {likes} · {size}.")
                        .replace("{songs}", &songs.to_string())
                        .replace("{likes}", &likes.to_string())
                        .replace("{size}", &crate::storage::format_bytes(bytes)),
                    // Translators: Under Song details and likes. {pages} is a number.
                    gettext(locale, "Album, artist and podcast pages: {pages}.")
                        .replace("{pages}", &app.kept.pages().unwrap_or(0).to_string()),
                    keep_rows[3].description,
                )
                .into();
            }
            let open = app.kept.size().is_some();
            filtered_row(ui, &palette, &needle, &storage, &keep_rows[3], |ui| {
                ui.add_enabled_ui(open, |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if theme::soft_button(ui, &palette, Some(Icon::Trash), &gettext(locale, "Clear"), false)
                        .clicked()
                    {
                        app.actions.push(Action::ClearKept);
                    }
                    if theme::soft_button(ui, &palette, None, &gettext(locale, "Refresh"), false)
                        .clicked()
                    {
                        app.actions.push(Action::RefreshKept);
                    }
                });
            });
            for (row, on) in keep_rows[4..].iter().zip([
                &mut app.settings.keep_show_as_of,
                &mut app.settings.keep_ask_on_sign_out,
                &mut app.settings.keep_likes_on_refresh,
            ]) {
                filtered_row(ui, &palette, &needle, &storage, row, |ui| {
                    if widgets::switch(ui, &palette, &row.title, on).changed() {
                        changed = true;
                    }
                });
            }
            filtered_row(ui, &palette, &needle, &storage, &storage_rows[4], |_| {});
            filtered_row(ui, &palette, &needle, &storage, &storage_rows[5], |_| {});
        });
    }

    if shows(SettingsCategory::System) && (section_matches(&needle, &about, &about_rows)) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::System);
        section(ui, &palette, &about, |ui| {
            ui.horizontal(|ui| {
                let (logo, _) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
                theme::logo(ui, logo.center(), 40.0);
                ui.vertical(|ui| {
                    theme::text(
                        ui,
                        format!("Sirensong {}", crate::app::FORK_VERSION),
                        theme::semibold(15.0),
                        palette.text,
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(tagline.as_ref())
                                .font(theme::regular(13.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                });
            });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                // An Android build can't install desktop releases: it shows
                // neither a check for updates nor one to install.
                let updates_here = !cfg!(target_os = "android");
                if updates_here
                    && let crate::updates::DownloadState::Ready(prepared) = &app.update_download
                {
                    // Translators: {version} is a version such as v111. Restarts the app to install it.
                    let label = gettext(locale, "Update to {version}").replace(
                        "{version}",
                        &crate::updates::label(prepared.version()),
                    );
                    if theme::soft_button(ui, &palette, Some(Icon::Refresh), &label, true)
                        .clicked()
                    {
                        app.actions.push(Action::InstallUpdate);
                    }
                } else if crate::updates::OFFERS_UPDATES && updates_here {
                    let check_label = if app.update_checking {
                        &checking
                    } else {
                        &check_for_updates
                    };
                    if theme::soft_button(ui, &palette, Some(Icon::Refresh), check_label, false)
                        .clicked()
                        && !app.update_checking
                    {
                        app.actions.push(Action::CheckForUpdates);
                    }
                }
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::ExternalLink),
                    &release_notes,
                    false,
                )
                .clicked()
                {
                    app.actions.push(Action::OpenUrl(release_notes_url()));
                }
                if theme::soft_button(ui, &palette, Some(Icon::Info), &keyboard_shortcuts, false)
                    .clicked()
                {
                    app.actions.push(Action::ShowDialog(Dialog::Shortcuts));
                }
                if theme::soft_button(ui, &palette, Some(Icon::ExternalLink), &source_code, false)
                    .clicked()
                {
                    ui.ctx()
                        .open_url(egui::OpenUrl::new_tab(crate::updates::REPOSITORY));
                }
            });
            // The original's credit and license stay readable, small, below
            // Sirensong's own name and what it is.
            ui.add_space(14.0);
            match widgets::credit(ui, &palette, locale) {
                Some(widgets::CreditLink::Author) => app
                    .actions
                    .push(Action::OpenUrl(widgets::AUTHOR_URL.to_owned())),
                Some(widgets::CreditLink::License) => {
                    app.actions.push(Action::OpenUrl(widgets::license_url()))
                }
                None => {}
            }
            ui.add(
                egui::Label::new(
                    egui::RichText::new(built_with.as_ref())
                        .font(theme::regular(12.5))
                        .color(palette.secondary),
                )
                .wrap(),
            );
        });
    }

    // The Recycling bin page (round 176): playlists deleted or taken out of
    // the Library, kept on this computer to put back.
    // Translators: A section on the Recycling bin page in Settings: the
    // playlists deleted or taken out of the Library, kept to put back.
    let bin_title = gettext(locale, "Deleted playlists");
    let bin_count = app.recycle_bin.len();
    let mut bin_rows = vec![
        RowText::new(
            // Translators: A switch on the Recycling bin page in Settings.
            gettext(locale, "Keep deleted playlists forever"),
            if app.phone {
                gettext(
                    locale,
                    // Translators: What the switch Keep deleted playlists forever does, on a phone.
                    "Playlists you delete or take out of the Library are kept on this phone, to restore later. Off, each is deleted from the recycling bin 90 days after it went in.",
                )
            } else {
                gettext(
                    locale,
                    // Translators: What the switch Keep deleted playlists forever does.
                    "Playlists you delete or take out of the Library are kept on this computer, to restore later. Off, each is deleted from the recycling bin 90 days after it went in.",
                )
            },
        ),
        RowText::new(
            // Translators: Button and row on the Recycling bin page in Settings.
            gettext(locale, "Empty recycling bin"),
            // Translators: What the Empty recycling bin button does.
            gettext(locale, "Delete every playlist in the recycling bin for good."),
        )
        .when(bin_count > 0),
    ];
    bin_rows.extend(
        app.recycle_bin
            .iter()
            .map(|shown| RowText::new(shown.name.clone(), String::new())),
    );
    if shows(SettingsCategory::RecyclingBin) && section_matches(&needle, &bin_title, &bin_rows) {
        any_visible = true;
        heading.show(ui, &palette, locale, SettingsCategory::RecyclingBin);
        section(ui, &palette, &bin_title, |ui| {
            filtered_row(ui, &palette, &needle, &bin_title, &bin_rows[0], |ui| {
                let keep = gettext(locale, "Keep deleted playlists forever");
                let mut forever = app.settings.recycle_bin_forever;
                if widgets::switch(ui, &palette, &keep, &mut forever).changed() {
                    // Off, copies older than 90 days go now: asked first
                    // when there are any.
                    app.actions.push(Action::SetRecycleBinForever {
                        forever,
                        confirmed: false,
                    });
                }
            });
            filtered_row(ui, &palette, &needle, &bin_title, &bin_rows[1], |ui| {
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Trash),
                    &gettext(locale, "Empty recycling bin"),
                    false,
                )
                .clicked()
                {
                    // The copies listed now, but none being put back:
                    // those are counted apart, so the question says what
                    // goes and what stays (round 178).
                    let (restoring, listed): (Vec<_>, Vec<_>) = app
                        .recycle_bin
                        .iter()
                        .partition(|shown| app.restoring.contains_key(&shown.key));
                    let keys = listed.into_iter().map(|shown| shown.key.clone()).collect();
                    let restoring = restoring.len();
                    app.actions
                        .push(Action::ShowDialog(Dialog::ConfirmEmptyBin { keys, restoring }));
                }
            });
            if bin_count == 0 && needle.is_empty() {
                widgets::setting_note(
                    ui,
                    &palette,
                    // Translators: Shown on the Recycling bin page in Settings when it holds nothing.
                    &gettext(locale, "The recycling bin is empty"),
                    // Translators: Under The recycling bin is empty.
                    &gettext(
                        locale,
                        "Playlists you delete or take out of the Library show up here.",
                    ),
                );
            }
            for (index, row) in bin_rows.iter().enumerate().skip(2) {
                if row.matches(&needle, &bin_title) {
                    bin_entry(app, ui, &palette, index - 2);
                }
            }
        });
    }

    if !needle.is_empty() && !any_visible {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Search,
            // Translators: {query} is the text typed into the settings search field.
            &gettext(locale, "No settings for “{query}”").replace("{query}", &needle),
            &gettext(locale, "Try fewer words, or check the spelling."),
        );
    }

        });
    });

    ui.data_mut(|data| data.insert_temp(dirty_id, playback_dirty));
    ui.data_mut(|data| data.insert_temp(proxy_dirty_id, proxy_dirty));
    if changed {
        app.actions.push(Action::SettingsChanged);
    }
}

/// A recycling bin row's cover, square.
const BIN_COVER: f32 = 44.0;
/// What a soft button's icon adds to its width.
const BIN_BUTTON_ICON: f32 = 21.0;
/// The least room a recycling bin row's words keep beside its buttons;
/// with less, the buttons go under the words.
const BIN_WORDS_MIN: f32 = 160.0;

/// One playlist in the recycling bin: its cover, name and what it held,
/// with Restore and Delete from bin.
fn bin_entry(app: &mut App, ui: &mut egui::Ui, palette: &Palette, index: usize) {
    let locale = app.locale;
    let Some(shown) = app.recycle_bin.get(index).cloned() else {
        return;
    };
    let restoring = app.restoring.contains_key(&shown.key);
    let deleted = jiff::Timestamp::from_second(shown.deleted_at)
        .map(|at| {
            at.to_zoned(jiff::tz::TimeZone::system())
                .strftime("%Y-%m-%d")
                .to_string()
        })
        .unwrap_or_default();
    let mut details = vec![
        locale.song_count(u32::try_from(shown.songs).unwrap_or(u32::MAX)),
        // Translators: When a playlist went into the recycling bin. {date} is a date.
        gettext(locale, "Deleted {date}").replace("{date}", &deleted),
    ];
    if let Some(folder) = &shown.place.folder_name {
        // Translators: The folder a playlist in the recycling bin was in. {folder} is a folder name.
        details.push(gettext(locale, "In {folder}").replace("{folder}", folder));
    }
    let name = crate::vacuum::gate::playlist(&shown.id, None, &shown.name).into_owned();
    // Translators: Button on a playlist in the recycling bin: delete Sirensong's copy for good.
    let delete = gettext(locale, "Delete from bin");
    let restore = if restoring {
        // Translators: On a playlist in the recycling bin while it is put back.
        gettext(locale, "Restoring…")
    } else {
        // Translators: Button on a playlist in the recycling bin: put it back in the Library.
        pgettext(locale, "recycling bin", "Restore")
    };
    // Round 178: the buttons keep their own room beside the words, and go
    // under them where the row is too narrow for both (a phone).
    let gap = ui.spacing().item_spacing.x;
    let buttons_width = theme::soft_button_width(ui, &restore)
        + theme::soft_button_width(ui, &delete)
        + 2.0 * BIN_BUTTON_ICON
        + gap;
    let words_width = ui.available_width() - BIN_COVER - buttons_width - 2.0 * gap;
    let stacked = words_width < BIN_WORDS_MIN;
    let mut buttons = |ui: &mut egui::Ui| {
        if theme::soft_button(ui, palette, Some(Icon::Undo), &restore, restoring).clicked()
            && !restoring
        {
            app.actions.push(Action::RestoreFromBin(shown.key.clone()));
        }
        // A copy being put back stays until that is done, also one whose
        // answer is late (round 178 review).
        let deleting = ui
            .add_enabled_ui(!restoring, |ui| {
                theme::soft_button(ui, palette, Some(Icon::Trash), &delete, false)
            })
            .inner
            .on_disabled_hover_text(
                // Translators: Why Delete from bin can't be chosen for a playlist
                // in the recycling bin while it is being restored.
                gettext(
                    locale,
                    "Any playlist being restored stays in the recycling bin.",
                )
                .as_ref(),
            );
        if deleting.clicked() && !restoring {
            app.actions
                .push(Action::ShowDialog(Dialog::ConfirmDeleteFromBin {
                    key: shown.key.clone(),
                    id: shown.id.clone(),
                    name: shown.name.clone(),
                }));
        }
    };
    let words = |ui: &mut egui::Ui| {
        theme::text(ui, &name, theme::medium(14.0), palette.text);
        ui.add(
            egui::Label::new(
                egui::RichText::new(details.join(" · "))
                    .font(theme::regular(12.5))
                    .color(palette.secondary),
            )
            .wrap(),
        );
    };
    ui.horizontal(|ui| {
        let size = vec2(BIN_COVER, BIN_COVER);
        match &shown.cover {
            Some((uri, bytes)) => {
                ui.ctx().include_bytes(uri.clone(), bytes.clone());
                ui.add(
                    egui::Image::new(uri.clone())
                        .texture_options(crate::images::COVER_TEXTURE)
                        .fit_to_exact_size(size)
                        .corner_radius(CornerRadius::same(4))
                        .alt_text(name.clone()),
                );
            }
            None => {
                widgets::cover(ui, palette, None, size.x, 4.0, Icon::ListMusic);
            }
        }
        if stacked {
            ui.vertical(words);
        } else {
            ui.allocate_ui_with_layout(
                vec2(words_width, BIN_COVER),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(words_width);
                    words(ui);
                },
            );
            // At the right edge.
            let spare = ui.available_width() - buttons_width;
            if spare > 0.0 {
                ui.add_space(spare);
            }
            buttons(ui);
        }
    });
    if stacked {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(BIN_COVER + gap);
            buttons(ui);
        });
    }
    ui.add_space(10.0);
}

/// The choices for starting with the computer, left to right when side by
/// side and top to bottom in a column.
fn start_with_computer_choices(
    locale: crate::i18n::Locale,
) -> [(
    Option<fastframe_autostart::Start>,
    std::borrow::Cow<'static, str>,
); 3] {
    use fastframe_autostart::Start;
    [
        (None, pgettext(locale, "start with your computer", "Off")),
        (Some(Start::Window), gettext(locale, "With the window")),
        (
            Some(Start::Hidden),
            if cfg!(target_os = "macos") {
                gettext(locale, "In the menu bar")
            } else {
                gettext(locale, "In the tray")
            },
        ),
    ]
}

/// What the row says under its title: how to finish a registration the
/// system holds for approval, why a start in the tray opens the window
/// while nothing keeps Spotifast there, or what the choices do.
fn start_with_computer_detail(
    locale: crate::i18n::Locale,
    state: Option<fastframe_autostart::State>,
    choice: Option<fastframe_autostart::Start>,
    keeps_running: bool,
) -> std::borrow::Cow<'static, str> {
    use fastframe_autostart::{Start, State};
    if matches!(state, Some(State::NeedsApproval(_))) && choice.is_some() {
        gettext(
            locale,
            "Allow Sirensong in System Settings, General, Login Items.",
        )
    } else if choice == Some(Start::Hidden) && !keeps_running {
        if cfg!(target_os = "macos") {
            gettext(
                locale,
                "Starting in the menu bar needs Keep music playing when the window closes. Until then, the window opens.",
            )
        } else {
            gettext(
                locale,
                "Starting in the tray needs Keep music playing when the window closes. Until then, the window opens.",
            )
        }
    } else if cfg!(target_os = "macos") {
        gettext(
            locale,
            "Open Sirensong when you log in, with its window or in the menu bar.",
        )
    } else {
        gettext(
            locale,
            "Open Sirensong when you log in, with its window or in the tray.",
        )
    }
}

fn start_with_computer_row(
    app: &mut App,
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
    current: Option<fastframe_autostart::Start>,
) {
    let choices = start_with_computer_choices(app.locale);
    let gap = 6.0;
    let width = choices
        .iter()
        .map(|(_, label)| theme::soft_button_width(ui, label))
        .sum::<f32>()
        + gap * (choices.len() - 1) as f32;
    filtered_row_sized(ui, palette, needle, section, row, width, |ui| {
        let mut choose =
            |ui: &mut egui::Ui, start: Option<fastframe_autostart::Start>, label: &str| {
                if theme::soft_button(ui, palette, None, label, current == start).clicked()
                    && current != start
                {
                    app.actions.push(Action::SetStartWithComputer(start));
                }
            };
        if ui.available_width() >= width {
            // Laid right to left, so the last choice goes first.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (start, label) in choices.iter().rev() {
                    choose(ui, *start, label);
                }
            });
        } else {
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                ui.spacing_mut().item_spacing.y = gap;
                for (start, label) in &choices {
                    choose(ui, *start, label);
                }
            });
        }
    });
}

/// A band's frequency the short way: 60, 170, 1K, 16K.
/// The interface language: System first, then each language by its own name,
/// so a reader can find theirs whatever language the app is showing.
/// Follow system's palette for light or dark mode: Spotifast's own, or a
/// palette file of that base.
fn pair_picker(app: &mut App, ui: &mut egui::Ui, base: fastframe_theme::Base, name: &str) {
    let locale = app.locale;
    let own = match base {
        fastframe_theme::Base::Light => ThemeChoice::Light,
        fastframe_theme::Base::Dark => ThemeChoice::Dark,
    }
    .label(locale);
    let current = app.settings.theme_pair.filename(base).map(str::to_owned);
    let selected = current.as_deref().map_or_else(
        || own.clone(),
        |filename| fastframe_theme::display_name(filename).to_owned().into(),
    );
    let salt = match base {
        fastframe_theme::Base::Light => "appearance_light_theme",
        fastframe_theme::Base::Dark => "appearance_dark_theme",
    };
    let response = egui::ComboBox::from_id_salt(salt)
        .selected_text(selected.as_ref())
        .width(200.0_f32.min(ui.available_width()))
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(current.is_none(), own.as_ref())
                .clicked()
                && current.is_some()
            {
                app.actions.push(Action::SetPairTheme(base, None));
            }
            let mut themes = app.custom_themes.pair_themes(base).peekable();
            if themes.peek().is_some() {
                ui.separator();
            }
            for theme in themes {
                let chosen = current.as_deref() == Some(theme.filename.as_str());
                if ui
                    .selectable_label(chosen, fastframe_theme::display_name(&theme.filename))
                    .clicked()
                    && !chosen
                {
                    app.actions
                        .push(Action::SetPairTheme(base, Some(theme.filename.clone())));
                }
            }
        });
    response.response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, ui.is_enabled(), name);
        info.current_text_value = Some(selected.to_string());
        info
    });
}

/// The three choices of **Read more through the player's connection**, on a
/// line under its text, which is long; the one newly chosen, if any.
fn more_reads_choices(
    app: &App,
    ui: &mut egui::Ui,
    palette: &Palette,
) -> Option<crate::settings::MoreSessionReads> {
    let current = app.settings.more_reads();
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for choice in crate::settings::MoreSessionReads::ALL {
            let label = choice.label(app.locale);
            if theme::soft_button(ui, palette, None, &label, current == choice).clicked()
                && current != choice
            {
                chosen = Some(choice);
            }
        }
    });
    ui.add_space(10.0);
    chosen
}

/// The four choices of **Install updates**, on a line under its text; the
/// one newly chosen, if any.
fn update_when_choices(
    app: &App,
    ui: &mut egui::Ui,
    palette: &Palette,
) -> Option<crate::settings::UpdateWhen> {
    let current = app.settings.update_when();
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for choice in crate::settings::UpdateWhen::ALL {
            let label = choice.label(app.locale);
            if theme::soft_button(ui, palette, None, &label, current == choice).clicked()
                && current != choice
            {
                chosen = Some(choice);
            }
        }
    });
    ui.add_space(10.0);
    chosen
}

fn language_picker(app: &mut App, ui: &mut egui::Ui) {
    let locale = app.locale;
    let system = pgettext(locale, "language", "System");
    let current = app.settings.language;
    let selected = match current {
        LanguageChoice::System => system.clone(),
        LanguageChoice::Locale(chosen) => chosen.native_name().into(),
    };
    let response = egui::ComboBox::from_id_salt("interface_language")
        .selected_text(selected.as_ref())
        .width(200.0_f32.min(ui.available_width()))
        // As many languages as a menu holds before it scrolls, not five.
        .height(1000.0)
        .show_ui(ui, |ui| {
            let choices = std::iter::once((LanguageChoice::System, system.clone())).chain(
                crate::i18n::LOCALES
                    .iter()
                    .map(|&each| (LanguageChoice::Locale(each), each.native_name().into())),
            );
            for (choice, label) in choices {
                if ui
                    .selectable_label(current == choice, label.as_ref())
                    .clicked()
                    && current != choice
                {
                    app.actions.push(Action::SetLanguage(choice));
                }
            }
        });
    let name = gettext(locale, "Language");
    response.response.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, ui.is_enabled(), name.as_ref());
        info.current_text_value = Some(selected.to_string());
        info
    });
}

fn hertz(hz: f32) -> String {
    if hz >= 1000.0 {
        format!("{}K", (hz / 1000.0).round() as u32)
    } else {
        format!("{}", hz.round() as u32)
    }
}

/// How wide an equalizer slider is where there is room.
const EQ_SLIDER_WIDTH: f32 = 30.0;
/// The room between equalizer sliders where there is room.
const EQ_SLIDER_GAP: f32 = 14.0;
/// The narrowest an equalizer slider goes before they take two rows: its
/// handle is 14 points across.
const EQ_SLIDER_LEAST: f32 = 22.0;
/// How wide the room around a slider's track that takes a drag is on a
/// phone: a little more than its handle, so a swipe beside it scrolls.
const EQ_PHONE_GRAB: f32 = 18.0;

/// How the equalizer's sliders fit a width.
#[derive(Clone, Copy, Debug, PartialEq)]
struct EqFit {
    /// Sliders a row.
    per_row: usize,
    /// Each slider's width, its label under it.
    width: f32,
    /// The room between them.
    gap: f32,
}

/// The equalizer's `count` sliders in `available` points: in one row as
/// usual where they fit, else in one row of narrower sliders side by side,
/// else in two rows, or more where even two won't fit. A slider is never
/// narrower than its `label` (the widest label's width), and a row never
/// wider than `available`, unless one slider alone is.
fn eq_fit(available: f32, count: usize, label: f32) -> EqFit {
    let count = count.max(1);
    let n = count as f32;
    let width = EQ_SLIDER_WIDTH.max(label);
    if n * width + (n - 1.0) * EQ_SLIDER_GAP <= available {
        return EqFit {
            per_row: count,
            width,
            gap: EQ_SLIDER_GAP,
        };
    }
    let least = EQ_SLIDER_LEAST.max(label + 2.0);
    if available / n >= least {
        return EqFit {
            per_row: count,
            width: (available / n).floor(),
            gap: 0.0,
        };
    }
    let fits = (available / least).floor().max(1.0) as usize;
    let per_row = count.div_ceil(2).min(fits);
    EqFit {
        per_row,
        width: (available / per_row as f32)
            .floor()
            .min(width + EQ_SLIDER_GAP)
            .max(least.min(available)),
        gap: 0.0,
    }
}

/// How an equalizer slider looks and takes a drag.
#[derive(Clone, Copy)]
struct EqLook {
    /// Its width, its label under it.
    width: f32,
    /// How wide the strip around its track that takes a drag is.
    grab: f32,
    /// Whether the equalizer is on.
    on: bool,
}

/// One vertical slider in the app's own style: the track filled from
/// 0 dB, the handle in the middle when flat, a double-click to put it
/// back there, its label centered under it. Returns whether it moved.
fn eq_slider(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    value: &mut f32,
    look: EqLook,
) -> bool {
    use egui::{Rect, Stroke, pos2, vec2};
    let range = crate::eq::RANGE_DB;
    let EqLook { width, grab, on } = look;
    ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Center), |ui| {
        ui.set_width(width);
        let narrow = grab < width;
        let sense = if narrow {
            egui::Sense::hover()
        } else {
            egui::Sense::click_and_drag()
        };
        let (rect, mut response) = ui.allocate_exact_size(vec2(width, 118.0), sense);
        if narrow {
            // egui gives a drag to a widget within its reach of the pointer
            // too, so the strip is that much narrower than what it takes.
            let reach = ui.style().interaction.interact_radius;
            let strip = Rect::from_center_size(
                rect.center(),
                vec2((grab - 2.0 * reach).max(2.0), rect.height()),
            );
            response = ui.interact(
                strip,
                response.id.with("grab"),
                egui::Sense::click_and_drag(),
            );
        }
        let track = Rect::from_center_size(rect.center(), vec2(4.0, rect.height() - 20.0));
        let y_of = |db: f32| track.bottom() - (db + range) / (2.0 * range) * track.height();
        let mut changed = false;
        if response.double_clicked() {
            *value = 0.0;
            changed = true;
        } else if (response.dragged() || response.clicked())
            && let Some(pos) = response.interact_pointer_pos()
        {
            let db = (track.bottom() - pos.y) / track.height() * 2.0 * range - range;
            let db = (db.clamp(-range, range) * 10.0).round() / 10.0;
            if db != *value {
                *value = db;
                changed = true;
            }
        }
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            painter.rect_filled(track, 2.0, palette.surface_active);
            let fill = if on { palette.accent } else { palette.dim };
            let (top, bottom) = (y_of(value.max(0.0)), y_of(value.min(0.0)));
            painter.rect_filled(
                Rect::from_min_max(pos2(track.left(), top), pos2(track.right(), bottom)),
                2.0,
                fill,
            );
            painter.hline(
                (track.left() - 3.0)..=(track.right() + 3.0),
                y_of(0.0),
                Stroke::new(1.0, palette.dim),
            );
            let handle = pos2(track.center().x, y_of(*value));
            painter.circle_filled(handle, 7.0, palette.text);
            if response.hovered() || response.dragged() {
                painter.text(
                    pos2(track.center().x, rect.top() + 2.0),
                    egui::Align2::CENTER_TOP,
                    format!("{value:+.1}"),
                    theme::regular(11.0),
                    palette.secondary,
                );
            }
        }
        theme::text(ui, label, theme::regular(11.5), palette.secondary);
        changed
    })
    .inner
}

/// The equalizer's response over the audible range, the bands marked on
/// it: the shape says what a row of numbers cannot.
fn eq_curve(ui: &mut egui::Ui, palette: &Palette, settings: &crate::eq::EqSettings) {
    use egui::{Shape, Stroke, pos2, vec2};
    let width = ui.available_width().min(720.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 120.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, theme::RADIUS as f32, palette.surface);
    let plot = rect.shrink2(vec2(10.0, 12.0));
    let (low, high) = (20f32.log10(), 20_000f32.log10());
    let x_of = |hz: f32| plot.left() + (hz.log10() - low) / (high - low) * plot.width();
    let y_of = |db: f32| {
        plot.center().y
            - db.clamp(-crate::eq::RANGE_DB, crate::eq::RANGE_DB) / crate::eq::RANGE_DB
                * plot.height()
                / 2.0
    };
    for db in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        let color = if db == 0.0 {
            palette.dim
        } else {
            palette.outline
        };
        painter.hline(plot.x_range(), y_of(db), Stroke::new(1.0, color));
    }
    for hz in crate::eq::BANDS {
        painter.vline(x_of(hz), plot.y_range(), Stroke::new(1.0, palette.outline));
    }
    let curve = settings.curve();
    let points: Vec<egui::Pos2> = (0..=240)
        .map(|step| {
            let t = step as f32 / 240.0;
            let hz = 10f32.powf(low + t * (high - low));
            pos2(plot.left() + t * plot.width(), y_of(curve.db_at(hz)))
        })
        .collect();
    let color = if settings.on {
        palette.accent
    } else {
        palette.dim
    };
    painter.add(Shape::line(points, Stroke::new(2.0, color)));
    for (hz, db) in crate::eq::BANDS.iter().zip(settings.bands_db) {
        painter.circle_filled(pos2(x_of(*hz), y_of(db + settings.preamp_db)), 3.0, color);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EQ_SLIDER_GAP, EQ_SLIDER_WIDTH, EqFit, RowText, eq_fit, release_notes_url, row_matches,
        section_matches,
    };

    /// Round 174's phone pictures: the equalizer's eleven sliders stay as
    /// they were where there's room, go narrower side by side on a phone,
    /// and take two rows where even that won't fit.
    #[test]
    fn the_equalizer_sliders_fit_the_width() {
        let wide = eq_fit(800.0, 11, 20.0);
        assert_eq!(
            wide,
            EqFit {
                per_row: 11,
                width: EQ_SLIDER_WIDTH,
                gap: EQ_SLIDER_GAP
            }
        );
        let phone = eq_fit(330.0, 11, 20.0);
        assert_eq!(phone.per_row, 11);
        assert!(
            phone.width >= 22.0 && 11.0 * phone.width <= 330.0,
            "{phone:?}"
        );
        let small = eq_fit(200.0, 11, 20.0);
        assert_eq!(small.per_row, 6);
        assert!(
            6.0 * small.width <= 200.0 && small.width >= 22.0,
            "{small:?}"
        );
        // A long label widens its slider; one that can't fit takes two rows.
        let long = eq_fit(330.0, 11, 40.0);
        assert_eq!(long.per_row, 6);
        assert!(long.width >= 42.0, "{long:?}");
        // Narrower than two rows of the narrowest sliders: more rows, none
        // wider than the room (round 178 review).
        let narrow = eq_fit(120.0, 11, 20.0);
        assert!(narrow.per_row < 6, "{narrow:?}");
        assert!(
            narrow.per_row as f32 * narrow.width <= 120.0 && narrow.width >= 22.0,
            "{narrow:?}"
        );
        for available in (10..=1400).map(|width| width as f32) {
            for label in [10.0, 20.0, 40.0] {
                let fit = eq_fit(available, 11, label);
                let row = fit.per_row as f32 * fit.width + (fit.per_row - 1) as f32 * fit.gap;
                assert!(row <= available, "{available} {label}: {fit:?}");
                assert!(
                    fit.width >= label.min(available),
                    "{available} {label}: {fit:?}"
                );
            }
        }
    }

    /// macOS has a menu bar where Linux and Windows have a tray, and the
    /// start-up choices say so (#1006).
    #[test]
    fn starting_hidden_names_the_menu_bar_on_macos_and_the_tray_elsewhere() {
        use fastframe_autostart::{Start, State};
        let locale = crate::i18n::Locale::English;
        let [_, _, (_, hidden)] = super::start_with_computer_choices(locale);
        let texts = [
            hidden.into_owned(),
            super::start_with_computer_detail(
                locale,
                Some(State::On(Start::Hidden)),
                Some(Start::Hidden),
                false,
            )
            .into_owned(),
            super::start_with_computer_detail(locale, Some(State::Off), None, true).into_owned(),
        ];
        for text in texts {
            if cfg!(target_os = "macos") {
                assert!(
                    text.contains("menu bar") && !text.contains("tray"),
                    "{text}"
                );
            } else {
                assert!(
                    text.contains("tray") && !text.contains("menu bar"),
                    "{text}"
                );
            }
        }
    }

    /// Save preset saves the typed name, and the saved preset in use offers
    /// its Delete (#702).
    #[test]
    fn equalizer_preset_controls_save_and_delete_by_name() {
        use crate::model::Action;
        use egui::accesskit::{Action as AccessibleAction, ActionRequest, TreeId};
        let root = std::env::temp_dir().join(format!(
            "spotifast-eq-presets-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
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
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let frame = |app: &mut crate::app::App, current: Option<&str>, events| {
            app.actions.clear();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 400.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| super::eq_preset_controls(app, ui, current),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let click = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let (id, node) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .unwrap_or_else(|| panic!("missing {label}"));
            assert!(!node.is_disabled(), "{label} is enabled");
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                target_tree: TreeId::ROOT,
                target_node: *id,
                action: AccessibleAction::Click,
                data: None,
            })]
        };
        let tree = frame(&mut app, None, vec![]);
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Save preset") && node.is_disabled()),
            "nothing to save without a name"
        );
        assert!(
            !tree.nodes.iter().any(|(_, node)| node
                .label()
                .is_some_and(|label| label.starts_with("Delete"))),
            "a built-in preset cannot be deleted"
        );
        // Type into the field: focus it first, then send the text.
        let field = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == egui::accesskit::Role::TextInput)
            .map(|(id, _)| *id)
            .expect("the name field");
        frame(
            &mut app,
            None,
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                target_tree: TreeId::ROOT,
                target_node: field,
                action: AccessibleAction::Focus,
                data: None,
            })],
        );
        frame(&mut app, None, vec![egui::Event::Text("AirPods".into())]);
        let tree = frame(&mut app, None, vec![]);
        frame(&mut app, None, click(&tree, "Save preset"));
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::SaveEqPreset(name) if name == "AirPods")),
            "{:?}",
            app.actions
        );
        let tree = frame(&mut app, Some("AirPods"), vec![]);
        frame(&mut app, Some("AirPods"), click(&tree, "Delete “AirPods”"));
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::DeleteEqPreset(name) if name == "AirPods"))
        );
        app.backend.shutdown();
    }

    #[test]
    fn release_notes_open_the_running_version_release_page() {
        assert_eq!(
            release_notes_url(),
            format!(
                "https://github.com/NumberEnchantress/sirensong/releases/tag/v{}",
                crate::updates::VERSION
            )
        );
    }

    #[test]
    fn empty_filter_matches_everything() {
        assert!(row_matches(
            "",
            "Normalize volume",
            "Keep loud tracks level"
        ));
        assert!(section_matches(
            "",
            "Playback on this computer",
            &[RowText::new("Status", "Spotify")]
        ));
    }

    #[test]
    fn row_matches_title_or_description_case_insensitively() {
        assert!(row_matches(
            "volume",
            "Normalize volume",
            "Keep loud tracks level"
        ));
        assert!(row_matches(
            "VOLUME",
            "Normalize volume",
            "Keep loud tracks level"
        ));
        assert!(row_matches(
            "quiet",
            "Normalize volume",
            "Keep loud and quiet tracks level"
        ));
        assert!(!row_matches(
            "theme",
            "Normalize volume",
            "Keep loud tracks level"
        ));
    }

    #[test]
    fn section_matches_title_or_any_row() {
        let rows = [
            RowText::new("Normalize volume", "Keep loud and quiet tracks level"),
            RowText::new("Autoplay", "Keep playing similar songs"),
        ];
        assert!(section_matches(
            "playback",
            "Playback on this computer",
            &rows
        ));
        assert!(section_matches(
            "autoplay",
            "Playback on this computer",
            &rows
        ));
        assert!(section_matches("quiet", "Playback on this computer", &rows));
        assert!(!section_matches(
            "theme",
            "Playback on this computer",
            &rows
        ));
    }

    #[test]
    fn the_slider_fill_stops_under_its_handle() {
        let ctx = egui::Context::default();
        let palette = crate::theme::Palette::dark();
        crate::theme::install(&ctx);
        crate::theme::apply(&ctx, &palette);
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let mut style = (**ui.style()).clone();
            super::slider_rail_style(&mut style, &palette);
            // egui paints the accent fill this far past the handle's centre,
            // and the handle's radius is at least this for a slider of the
            // settings' height.
            let overshoot = f32::from(style.visuals.widgets.inactive.corner_radius.nw);
            let handle = style.spacing.interact_size.y / 2.5;
            assert!(overshoot < handle, "{overshoot} >= {handle}");

            super::slider_value_style(&mut style, &palette);
            assert_eq!(
                style.visuals.widgets.inactive.corner_radius,
                egui::CornerRadius::same(14)
            );
        });
        output.textures_delta.clear();
    }

    #[test]
    fn a_setting_slider_draws_its_rail_and_value_box() {
        let ctx = egui::Context::default();
        let palette = crate::theme::Palette::dark();
        crate::theme::install(&ctx);
        crate::theme::apply(&ctx, &palette);
        let mut value = 42u32;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let response =
                super::setting_slider(ui, &palette, &mut value, 2..=300, |s| s, |v| v.suffix(" s"));
            // The rail and the box sit side by side, so together they are
            // wider than the rail alone.
            assert!(response.rect.width() > ui.spacing().slider_width);
        });
        output.textures_delta.clear();
    }
}
