use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::path::PathBuf;

/// User configuration, loaded from `~/.config/mdview/config.toml` (or the
/// platform config dir). Every field has a default so a partial file is fine.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Maximum column paragraphs are reflowed to. The effective width is the
    /// smaller of this and the terminal width; 0 means "fill the terminal".
    pub wrap_width: usize,
    /// Columns of blank margin at the left edge of the pager and --dump
    /// output. Applied at print time; reflow width is computed so text still
    /// fits the terminal.
    pub left_margin: usize,
    /// "auto" (detect via OSC 11), "dark", or "light"; drives default code
    /// theme, link blue, and diagram colors.
    pub theme: String,
    /// Syntect theme for fenced code blocks. Unset picks a default matching
    /// the terminal theme.
    pub code_theme: Option<String>,
    /// How mermaid/latex blocks start out: "rendered" as diagrams, or as
    /// their "text" source (toggled in the pager with v).
    pub default_view: String,
    /// Re-read the file and re-render when it changes on disk, keeping the
    /// scroll position.
    pub hot_reload: bool,
    /// When the view is scrolled to the end and the document grows (hot
    /// reload, resize, a diagram finishing), stay pinned to the new end,
    /// like `tail -f`. Scrolled anywhere else, the position is kept.
    pub follow_bottom: bool,
    /// How table cells that don't fit start out: "wrap" onto extra lines, or
    /// "compact" (one line per row, cut with …). Toggled in the pager with w.
    pub table_view: String,
    /// Capture the mouse: click links and images, click rows in the
    /// directory tree, scroll with the wheel. Off leaves the mouse to the
    /// terminal (plain drag-to-select).
    pub mouse: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            wrap_width: 120,
            left_margin: 2,
            theme: "auto".to_string(),
            code_theme: None,
            default_view: "rendered".to_string(),
            hot_reload: true,
            follow_bottom: true,
            table_view: "wrap".to_string(),
            mouse: true,
        }
    }
}

/// `$XDG_CONFIG_HOME/mdview/config.toml`, defaulting to `~/.config` — the
/// terminal-tool convention even on macOS (where `dirs::config_dir()` would
/// point at `~/Library/Application Support`).
pub fn config_path() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| dirs::home_dir().map(|h| h.join(".config")))
        .map(|d| d.join("mdview").join("config.toml"))
}

pub fn load() -> Config {
    let Some(path) = config_path() else {
        return Config::default();
    };
    let Ok(contents) = std::fs::read_to_string(&path) else {
        return Config::default();
    };
    match toml::from_str(&contents) {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("mdview: ignoring invalid {}: {err}", path.display());
            Config::default()
        }
    }
}

/// Written when `--config` is used before any config file exists.
pub const TEMPLATE: &str = r#"# mdview configuration

# Paragraphs reflow to at most this many columns (capped at the terminal
# width). 0 wraps at the full terminal width and re-wraps on resize.
wrap_width = 120

# Blank columns at the left edge (shrinks to 0 on very narrow terminals).
left_margin = 2

# "auto" detects the terminal background (OSC 11); or force "dark" / "light".
theme = "auto"

# Theme for fenced code blocks; unset matches the terminal theme. One of:
#   base16-ocean.dark, base16-eighties.dark, base16-mocha.dark,
#   base16-ocean.light, InspiredGitHub, Solarized (dark), Solarized (light)
# code_theme = "base16-ocean.dark"

# How mermaid/latex blocks start out: "rendered" diagrams, or their "text"
# source (toggle with v).
default_view = "rendered"

# Re-read the file and re-render when it changes on disk (e.g. an editor or
# an agent writes it), keeping the scroll position.
hot_reload = true

# When scrolled to the very bottom and new content appears below, stay at
# the bottom (like tail -f). Scrolled anywhere else, the position is kept.
follow_bottom = true

# Table cells that don't fit: "wrap" onto extra lines, or "compact" (one
# line per row, cut with …). Toggle in the pager with w.
table_view = "wrap"

# Click links/images/tree rows, scroll with the wheel, and drag to select text.
# Selection copies automatically on release. Set false for terminal-native selection.
mouse = true
"#;

/// Validates the config file, returning an error message if it won't load
/// cleanly (bad TOML, unknown keys, or an unknown theme).
pub fn check(path: &std::path::Path) -> Result<Config> {
    let contents =
        std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    let cfg: Config = toml::from_str(&contents)?;
    if cfg.wrap_width != 0 && cfg.wrap_width < 20 {
        bail!("wrap_width must be 0 (fill the terminal) or at least 20");
    }
    if cfg.left_margin > 16 {
        bail!("left_margin must be at most 16");
    }
    if !["rendered", "text"].contains(&cfg.default_view.as_str()) {
        bail!("default_view must be \"rendered\" or \"text\"");
    }
    if !["wrap", "compact"].contains(&cfg.table_view.as_str()) {
        bail!("table_view must be \"wrap\" or \"compact\"");
    }
    if !["auto", "dark", "light"].contains(&cfg.theme.as_str()) {
        bail!("theme must be \"auto\", \"dark\", or \"light\"");
    }
    if let Some(code_theme) = &cfg.code_theme {
        let themes = syntect::highlighting::ThemeSet::load_defaults().themes;
        if !themes.contains_key(code_theme) {
            let known: Vec<&str> = themes.keys().map(String::as_str).collect();
            bail!("unknown code_theme `{code_theme}`; available: {}", known.join(", "));
        }
    }
    Ok(cfg)
}
