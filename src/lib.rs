pub mod clipboard;
pub mod core;
pub mod diagnostics;
pub mod frame;
#[cfg(target_os = "windows")]
mod host;
pub mod label_cache;
pub mod params;
pub mod presets;

#[cfg(target_os = "windows")]
pub mod win_text;
#[cfg(target_os = "windows")]
mod win_theme;

pub mod controls;
pub mod preset_library;
#[cfg(target_os = "windows")]
pub mod win_presets;

pub mod dialog_template;

pub mod temporal;
pub mod typography;

pub mod text_looks;

pub mod motion;
pub mod templates;

pub mod analysis;

pub mod coordinate_export;
pub mod coordinate_file;

#[cfg(target_os = "windows")]
pub mod win_export;

pub mod style_editor;
#[cfg(target_os = "windows")]
pub mod win_color;
#[cfg(target_os = "windows")]
pub mod win_font;
#[cfg(target_os = "windows")]
pub mod win_snapshot;
#[cfg(target_os = "windows")]
pub mod win_style;

pub mod deferred_action;
#[cfg(target_os = "windows")]
mod win_nulls;

pub mod tracking;
#[cfg(windows)]
mod win_progress;
#[cfg(windows)]
mod win_tracking;

#[cfg(any(windows, test))]
mod pixels;

#[cfg(any(windows, test))]
mod host_value;
