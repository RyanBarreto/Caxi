//! System-tray icon. Lives on the engine thread, which already pumps Win32
//! messages, so it keeps working while the settings window is hidden.

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use caxi_core::i18n::{tr, tr_args};

use crate::engine::TrayIconImage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    OpenSettings,
    ToggleEnabled,
    Quit,
}

fn active_profile_text(name: &str) -> String {
    // `&` marks a keyboard mnemonic in Win32 menus.
    tr_args(
        "tray.active_profile",
        &[("profile", &name.replace('&', "&&"))],
    )
}

pub struct Tray {
    icon: TrayIcon,
    on: Icon,
    off: Icon,
    profile: MenuItem,
    open: MenuItem,
    toggle: CheckMenuItem,
    quit: MenuItem,
}

impl Tray {
    pub fn new(
        on: &TrayIconImage,
        off: &TrayIconImage,
        enabled: bool,
        tooltip: &str,
    ) -> Result<Self, String> {
        let to_icon = |i: &TrayIconImage| {
            Icon::from_rgba(i.rgba.clone(), i.width, i.height).map_err(|e| e.to_string())
        };
        let (on, off) = (to_icon(on)?, to_icon(off)?);

        let menu = Menu::new();
        // Information only, hence disabled.
        let profile = MenuItem::new(active_profile_text(tr("common.global")), false, None);
        let open = MenuItem::new(tr("tray.open"), true, None);
        let toggle = CheckMenuItem::new(tr("tray.enabled"), true, enabled, None);
        let quit = MenuItem::new(tr("tray.quit"), true, None);
        menu.append_items(&[
            &profile,
            &PredefinedMenuItem::separator(),
            &open,
            &toggle,
            &PredefinedMenuItem::separator(),
            &quit,
        ])
        .map_err(|e| e.to_string())?;

        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip(tooltip)
            .with_icon(if enabled { on.clone() } else { off.clone() })
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            icon,
            on,
            off,
            profile,
            open,
            toggle,
            quit,
        })
    }

    pub fn set_state(&self, enabled: bool, tooltip: &str) {
        self.toggle.set_checked(enabled);
        let _ = self.icon.set_icon(Some(if enabled {
            self.on.clone()
        } else {
            self.off.clone()
        }));
        let _ = self.icon.set_tooltip(Some(tooltip));
    }

    pub fn set_profile(&self, name: &str) {
        self.profile.set_text(active_profile_text(name));
    }

    /// Rewrites the fixed menu entries in the current language. The caller
    /// also refreshes the profile line and the tooltip.
    pub fn retranslate(&self) {
        self.open.set_text(tr("tray.open"));
        self.toggle.set_text(tr("tray.enabled"));
        self.quit.set_text(tr("tray.quit"));
    }

    /// Drains pending menu/click events. Call after each processed message.
    pub fn poll(&self) -> Vec<TrayAction> {
        let mut out = Vec::new();
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == *self.open.id() {
                out.push(TrayAction::OpenSettings);
            } else if ev.id == *self.toggle.id() {
                out.push(TrayAction::ToggleEnabled);
            } else if ev.id == *self.quit.id() {
                out.push(TrayAction::Quit);
            }
        }
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                out.push(TrayAction::OpenSettings);
            }
        }
        out
    }
}
