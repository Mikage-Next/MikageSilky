//! The window menu of the games that have one (なないろリンカネーション).
//!
//! The entries, their labels and their grey and check rules come from the
//! session; this file only puts them into the platform's own menu: on the
//! window on Windows, on the menu bar at the top of the screen on macOS.
//! Elsewhere a native menu would need GTK, which the player does not use,
//! so there is no menu bar there (the keys of the game's key table still
//! work).

use silky_runtime::Session;
use winit::window::Window;

/// The menu of one window. Without a native menu every method does
/// nothing.
pub struct WindowMenu {
    #[cfg(any(windows, target_os = "macos"))]
    native: native::Native,
}

impl WindowMenu {
    /// Builds the menu of the session's game and puts it on the window;
    /// `None` when the game has no menu or the platform no native one.
    pub fn new(session: &Session, window: &Window) -> Option<Self> {
        let entries = session.nanairo_menu()?;
        #[cfg(any(windows, target_os = "macos"))]
        {
            let title = session.nanairo_window_title().unwrap_or_default();
            let native = native::Native::new(&entries, &title, window)?;
            let menu = WindowMenu { native };
            menu.sync(session);
            Some(menu)
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let _ = (entries, window);
            None
        }
    }

    /// Greys and checks each command as the session says.
    pub fn sync(&self, session: &Session) {
        #[cfg(any(windows, target_os = "macos"))]
        self.native.sync(session);
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = session;
    }

    /// The commands chosen since the last call.
    pub fn chosen(&self) -> Vec<u16> {
        #[cfg(any(windows, target_os = "macos"))]
        return native::chosen();
        #[cfg(not(any(windows, target_os = "macos")))]
        Vec::new()
    }

    /// Shows or hides the menu bar (it is hidden in full screen on
    /// Windows; the macOS menu bar hides by itself).
    pub fn set_visible(&self, window: &Window, visible: bool) {
        #[cfg(any(windows, target_os = "macos"))]
        self.native.set_visible(window, visible);
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = (window, visible);
    }
}

#[cfg(any(windows, target_os = "macos"))]
mod native {
    use std::cell::Cell;

    use muda::{CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
    use silky_runtime::games::nanairo::menu::checkable;
    use silky_runtime::games::nanairo::program::MenuEntry;
    use silky_runtime::Session;
    use winit::window::Window;

    enum Item {
        Plain(MenuItem),
        Check(CheckMenuItem),
    }

    /// A command with its item and the state last given to it.
    type Command = (u16, Item, Cell<Option<(bool, bool)>>);

    pub struct Native {
        menu: Menu,
        items: Vec<Command>,
        /// The drop-down lists, kept alive with the menu.
        _subs: Vec<Submenu>,
    }

    /// The label as the platform shows it: the key text after the tab is
    /// kept on Windows, where the keys are the same; macOS has other keys.
    fn label(s: &str) -> String {
        if cfg!(target_os = "macos") {
            s.split('\t').next().unwrap_or("").to_string()
        } else {
            s.to_string()
        }
    }

    impl Native {
        pub fn new(entries: &[MenuEntry], title: &str, window: &Window) -> Option<Self> {
            let menu = Menu::new();
            let mut items = Vec::new();
            let mut subs = Vec::new();
            let make = |id: u16, text: &str, items: &mut Vec<Command>| -> Box<dyn IsMenuItem> {
                let key = id.to_string();
                if checkable(id) {
                    let c = CheckMenuItem::with_id(key, label(text), true, false, None);
                    items.push((id, Item::Check(c.clone()), Cell::new(None)));
                    Box::new(c)
                } else {
                    let m = MenuItem::with_id(key, label(text), true, None);
                    items.push((id, Item::Plain(m.clone()), Cell::new(None)));
                    Box::new(m)
                }
            };
            // On macOS the first list is the application's own and only
            // lists can be on the bar: the commands outside a list go in
            // that first one, under the game's title.
            let app = cfg!(target_os = "macos").then(|| Submenu::new(title, true));
            if let Some(app) = &app {
                menu.append(app).ok()?;
            }
            for e in entries {
                match e {
                    MenuEntry::Popup {
                        label: text,
                        items: list,
                    } => {
                        let sub = Submenu::new(label(text), true);
                        for e in list {
                            match e {
                                MenuEntry::Item { id, label: text } => {
                                    let it = make(*id, text, &mut items);
                                    sub.append(it.as_ref()).ok()?;
                                }
                                MenuEntry::Separator => {
                                    sub.append(&PredefinedMenuItem::separator()).ok()?;
                                }
                                // The program's menu has no deeper lists.
                                MenuEntry::Popup { .. } => {}
                            }
                        }
                        menu.append(&sub).ok()?;
                        subs.push(sub);
                    }
                    MenuEntry::Item { id, label: text } => {
                        let it = make(*id, text, &mut items);
                        match &app {
                            Some(app) => app.append(it.as_ref()).ok()?,
                            None => menu.append(it.as_ref()).ok()?,
                        }
                    }
                    MenuEntry::Separator => {}
                }
            }
            subs.extend(app);
            attach(&menu, window)?;
            Some(Native {
                menu,
                items,
                _subs: subs,
            })
        }

        pub fn sync(&self, session: &Session) {
            for (id, item, last) in &self.items {
                let s = session.nanairo_menu_item(*id);
                let now = (s.enabled, s.checked);
                if last.get() == Some(now) {
                    continue;
                }
                last.set(Some(now));
                match item {
                    Item::Plain(m) => m.set_enabled(s.enabled),
                    Item::Check(c) => {
                        c.set_enabled(s.enabled);
                        c.set_checked(s.checked);
                    }
                }
            }
        }

        pub fn set_visible(&self, window: &Window, visible: bool) {
            #[cfg(windows)]
            if let Some(hwnd) = hwnd(window) {
                // SAFETY: the window is alive and the menu was put on it.
                unsafe {
                    let _ = if visible {
                        self.menu.show_for_hwnd(hwnd)
                    } else {
                        self.menu.hide_for_hwnd(hwnd)
                    };
                }
            }
            #[cfg(not(windows))]
            let _ = (&self.menu, window, visible);
        }
    }

    /// The commands chosen since the last call.
    pub fn chosen() -> Vec<u16> {
        let mut out = Vec::new();
        while let Ok(e) = MenuEvent::receiver().try_recv() {
            if let Ok(id) = e.id.0.parse() {
                out.push(id);
            }
        }
        out
    }

    #[cfg(windows)]
    fn hwnd(window: &Window) -> Option<isize> {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        match window.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
            _ => None,
        }
    }

    #[cfg(windows)]
    fn attach(menu: &Menu, window: &Window) -> Option<()> {
        let hwnd = hwnd(window)?;
        // SAFETY: the window is alive; the menu outlives it in the player.
        unsafe { menu.init_for_hwnd(hwnd) }.ok()
    }

    #[cfg(target_os = "macos")]
    fn attach(menu: &Menu, _window: &Window) -> Option<()> {
        menu.init_for_nsapp();
        Some(())
    }
}
