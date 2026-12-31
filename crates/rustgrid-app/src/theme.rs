use gpui::WindowAppearance;
use rustgrid_config::ThemeSetting;

/// A per-connection environment colour, picked from the connection's right-click menu (参考
/// Navicat). It tints the connection's subtree in the tree and its tabs so a production
/// environment is hard to miss.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionColor {
    Red,
    Yellow,
    Green,
}

impl ConnectionColor {
    /// Every colour offered by the menu, in display order.
    pub const ALL: [ConnectionColor; 3] = [Self::Red, Self::Yellow, Self::Green];

    /// The stable id persisted in `settings.json`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Yellow => "yellow",
            Self::Green => "green",
        }
    }

    /// Parse a persisted colour id; an unknown value means "no colour".
    pub fn from_id(value: &str) -> Option<Self> {
        match value {
            "red" => Some(Self::Red),
            "yellow" => Some(Self::Yellow),
            "green" => Some(Self::Green),
            _ => None,
        }
    }

    /// The solid accent for this colour, resolved against the active theme so it reads correctly
    /// in both light and dark mode. The hues are a true red / yellow / green (not the amber
    /// "warning" tone), so the environment colour is unambiguous.
    pub fn accent(self, theme: Theme) -> u32 {
        let dark = theme.is_dark();
        match self {
            Self::Red if dark => 0xf87171,
            Self::Red => 0xdc2626,
            Self::Yellow if dark => 0xfacc15,
            Self::Yellow => 0xeab308,
            Self::Green if dark => 0x4ade80,
            Self::Green => 0x16a34a,
        }
    }

    /// A translucent background of this colour, as an `rgba` value (`0xRRGGBBAA`). Laid over the
    /// theme's own background it gives the pastel Navicat paints behind a connection.
    pub fn tint(self, theme: Theme, alpha: u32) -> u32 {
        (self.accent(theme) << 8) | (alpha & 0xff)
    }

    /// The i18n key of this colour's label.
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Red => "color.red",
            Self::Yellow => "color.yellow",
            Self::Green => "color.green",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub window_bg: u32,
    pub titlebar_bg: u32,
    pub sidebar_bg: u32,
    pub editor_bg: u32,
    pub toolbar_bg: u32,
    pub header_bg: u32,
    pub row_alt_bg: u32,
    pub cell_edit_bg: u32,
    /// The fill behind a text match while the table grid's find bar is open.
    pub find_match_bg: u32,
    /// The fill behind the match the find bar currently points at.
    pub find_active_bg: u32,
    /// The fill of selected cells in the data and designer grids: a tint, because whole columns
    /// and rows are selected at once and their text keeps its own colours.
    pub cell_selected_bg: u32,
    /// The strong selection colour, for highlighted menu items and (translucent) selected text.
    pub grid_selection_bg: u32,
    pub grid_selection_text: u32,
    pub dialog_bg: u32,
    pub dialog_face: u32,
    pub input_bg: u32,
    pub border: u32,
    pub grid_line: u32,
    pub text: u32,
    pub text_muted: u32,
    pub text_null: u32,
    pub button_bg: u32,
    pub button_hover_bg: u32,
    pub button_border: u32,
    pub button_default_border: u32,
    pub scroll_track: u32,
    pub scroll_thumb: u32,
    pub primary: u32,
    pub on_primary: u32,
    pub primary_hover: u32,
    pub primary_pressed: u32,
    /// Brand accent used to brighten active state (selected main tab icon + label).
    pub brand: u32,
    /// Restrained brand tint used as the active main-tab background.
    pub brand_muted: u32,
    pub overlay: u32,
    pub tree_hover_bg: u32,
    pub tree_selected_bg: u32,
    pub tree_selected_text: u32,
    /// The connection tree's selected-row fill and text. More saturated than
    /// [`Theme::tree_selected_bg`] (which doubles as a subtle hover fill elsewhere), so a
    /// selected connection or database stays obvious over an environment-colour tint and while
    /// the pointer rests on the row.
    pub tree_active_bg: u32,
    pub tree_active_text: u32,
    pub chevron: u32,
    pub icon_connection: u32,
    pub icon_database: u32,
    pub icon_database_active: u32,
    pub icon_tables: u32,
    pub icon_views: u32,
    pub icon_functions: u32,
    /// Tint of the stored-procedure icon (the function icon reuses [`Theme::icon_functions`]).
    pub icon_procedure: u32,
    pub icon_sequences: u32,
    pub icon_queries: u32,
    pub icon_backups: u32,
    pub icon_users: u32,
    /// Tint of a connection-tree group's folder icon.
    pub icon_group: u32,
    /// A single table object (object list, table tabs, info pane). Kept in step with the
    /// connection tree's [`Theme::icon_tables`] so the same table keeps one colour everywhere.
    pub icon_table: u32,
    /// A single view object; kept in step with the connection tree's [`Theme::icon_views`].
    pub icon_view: u32,
    pub warning: u32,
    pub danger: u32,
    pub neutral: u32,
    /// SQL colors for the 选项 editor preview and other SQL snippets. They mirror gpui-kit's
    /// default highlight palette, which is also what the SQL editor and the DDL view paint with,
    /// so every SQL surface shares one set of colors.
    pub sql_keyword: u32,
    pub sql_string: u32,
    pub sql_number: u32,
    pub sql_comment: u32,
}

impl Theme {
    /// MoMo Component Kits neutral scale with deep blue actions.
    /// Keep SQL syntax, database objects and environment markers distinct.
    pub const fn light() -> Self {
        Self {
            window_bg: 0xffffff,
            titlebar_bg: 0xffffff,
            sidebar_bg: 0xf9f9f9,
            editor_bg: 0xffffff,
            toolbar_bg: 0xffffff,
            header_bg: 0xf0f0f0,
            row_alt_bg: 0xf9f9f9,
            cell_edit_bg: 0xfef9c3,
            find_match_bg: 0xfde68a,
            find_active_bg: 0xfbbf24,
            cell_selected_bg: 0xdbeafe,
            grid_selection_bg: 0x1e40af,
            grid_selection_text: 0xffffff,
            dialog_bg: 0xffffff,
            dialog_face: 0xf9f9f9,
            input_bg: 0xffffff,
            border: 0xd8d8d8,
            grid_line: 0xe8e8e8,
            text: 0x18191a,
            text_muted: 0x565656,
            text_null: 0x646464,
            button_bg: 0xf0f0f0,
            button_hover_bg: 0xe8e8e8,
            button_border: 0xcccccc,
            button_default_border: 0x1e40af,
            scroll_track: 0xf0f0f0,
            scroll_thumb: 0xa0a0a0,
            primary: 0x1e40af,
            on_primary: 0xffffff,
            primary_hover: 0x1e3a8a,
            primary_pressed: 0x172554,
            brand: 0x1e40af,
            brand_muted: 0xdbeafe,
            overlay: 0x0000004d,
            tree_hover_bg: 0xeff6ff,
            tree_selected_bg: 0xdbeafe,
            tree_selected_text: 0x172554,
            tree_active_bg: 0xbfdbfe,
            tree_active_text: 0x172554,
            chevron: 0x646464,
            icon_connection: 0x16a34a,
            icon_database: 0x71717a,
            icon_database_active: 0x16a34a,
            icon_tables: 0x16a34a,
            icon_views: 0x3b82f6,
            icon_functions: 0xd97706,
            icon_procedure: 0x7c3aed,
            icon_sequences: 0x0ea5e9,
            icon_queries: 0x0d9488,
            icon_backups: 0xca8a04,
            icon_users: 0xd97706,
            icon_group: 0x71717a,
            icon_table: 0x16a34a,
            icon_view: 0x3b82f6,
            warning: 0xd97706,
            danger: 0xef4444,
            neutral: 0xa1a1aa,
            sql_keyword: 0x0433ff,
            sql_string: 0x036a07,
            sql_number: 0x0433ff,
            sql_comment: 0x007fff,
        }
    }

    /// Reverse the primary contrast while keeping body text below full white.
    pub const fn dark() -> Self {
        Self {
            window_bg: 0x09090b,
            titlebar_bg: 0x09090b,
            sidebar_bg: 0x18191a,
            editor_bg: 0x09090b,
            toolbar_bg: 0x09090b,
            header_bg: 0x242424,
            row_alt_bg: 0x18191a,
            cell_edit_bg: 0x4a3f1c,
            find_match_bg: 0xca8a04,
            find_active_bg: 0xfacc15,
            cell_selected_bg: 0x172d55,
            grid_selection_bg: 0x1e3a8a,
            grid_selection_text: 0xffffff,
            dialog_bg: 0x18191a,
            dialog_face: 0x242424,
            input_bg: 0x09090b,
            border: 0x404040,
            grid_line: 0x303233,
            text: 0xd8d8d8,
            text_muted: 0xb9b9b9,
            text_null: 0xa0a0a0,
            button_bg: 0x242424,
            button_hover_bg: 0x404040,
            button_border: 0x565656,
            button_default_border: 0x93c5fd,
            scroll_track: 0x18191a,
            scroll_thumb: 0x565656,
            primary: 0x93c5fd,
            on_primary: 0x000000,
            primary_hover: 0x60a5fa,
            primary_pressed: 0x3b82f6,
            brand: 0x93c5fd,
            brand_muted: 0x172d55,
            overlay: 0x000000a6,
            tree_hover_bg: 0x152339,
            tree_selected_bg: 0x172d55,
            tree_selected_text: 0xdbeafe,
            tree_active_bg: 0x1e3a8a,
            tree_active_text: 0xeff6ff,
            chevron: 0xb9b9b9,
            icon_connection: 0x4ade80,
            icon_database: 0xa1a1aa,
            icon_database_active: 0x4ade80,
            icon_tables: 0x4ade80,
            icon_views: 0x60a5fa,
            icon_functions: 0xfbbf24,
            icon_procedure: 0xa78bfa,
            icon_sequences: 0x38bdf8,
            icon_queries: 0x2dd4bf,
            icon_backups: 0xfacc15,
            icon_users: 0xfbbf24,
            icon_group: 0xa1a1aa,
            icon_table: 0x4ade80,
            icon_view: 0x60a5fa,
            warning: 0xfbbf24,
            danger: 0xef4444,
            neutral: 0x52525b,
            sql_keyword: 0x87b1f6,
            sql_string: 0xa3e09f,
            sql_number: 0xcc9e00,
            sql_comment: 0x9d9d9d,
        }
    }

    pub fn resolve(setting: ThemeSetting, appearance: WindowAppearance) -> Self {
        match setting {
            ThemeSetting::Light => Self::light(),
            ThemeSetting::Dark => Self::dark(),
            ThemeSetting::System => match appearance {
                WindowAppearance::Light | WindowAppearance::VibrantLight => Self::light(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
            },
        }
    }

    /// Whether this palette is the dark one, used to keep gpui-kit's theme in lockstep.
    pub fn is_dark(&self) -> bool {
        self.window_bg == Self::dark().window_bg
    }
}
