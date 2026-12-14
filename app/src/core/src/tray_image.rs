//! The tray icon's image: the app icon, or the battery level as digits
//! while a device that reports one streams (issue #807). The resident tray
//! and the agent's tray both use it.

use tray_icon::{Icon, TrayIcon};

/// The app icon at the tray's size: its image from the .ico, not the large
/// one shrunk (issue #86)
pub(crate) fn app_icon(size: u32) -> Option<Icon> {
    Icon::from_resource(101, Some((size, size))).ok()
}

/// What a tray icon shows now
pub(crate) struct TrayImage {
    size: u32,
    /// The level and taskbar theme drawn; None: the app icon
    shown: Option<(u8, bool)>,
}

impl TrayImage {
    pub(crate) fn new() -> TrayImage {
        TrayImage { size: win_sys::app_icon::tray_icon_size(), shown: None }
    }

    pub(crate) fn size(&self) -> u32 {
        self.size
    }

    /// A new tray icon starts with the app icon
    pub(crate) fn reset(&mut self) {
        self.shown = None;
    }

    /// Shows `battery` (None: the app icon); redrawn only when the level or
    /// the taskbar's theme changed
    pub(crate) fn show(&mut self, tray: &TrayIcon, battery: Option<u8>) {
        let want = battery.map(|b| (b.min(100), win_sys::tray_badge::taskbar_is_light()));
        if want == self.shown {
            return;
        }
        let icon = match want {
            Some((level, light)) => win_sys::tray_badge::battery_rgba(self.size, level, light)
                .and_then(|rgba| Icon::from_rgba(rgba, self.size, self.size).ok()),
            None => app_icon(self.size),
        };
        let Some(icon) = icon else {
            tracing::warn!("tray: cannot draw the icon");
            return;
        };
        match tray.set_icon(Some(icon)) {
            Ok(()) => self.shown = want,
            Err(e) => tracing::warn!("tray: icon: {e}"),
        }
    }
}
