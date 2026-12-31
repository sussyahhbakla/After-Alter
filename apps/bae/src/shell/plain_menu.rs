//! The menus as data, where the system shows none (Linux and Android). The
//! names and what they do are those of `muda`, which shows them on macOS and
//! Windows: `menu.rs` builds the same menus with either, and
//! [`bae_ui::menu_bar`] draws these.

use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::rc::Rc;

pub type Result<T> = std::result::Result<T, std::convert::Infallible>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuId(String);

impl MenuId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

impl AsRef<str> for MenuId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// A line was chosen.
#[derive(Clone, Debug)]
pub struct MenuEvent {
    pub id: MenuId,
}

/// What a menu and its lines are made of; a clone is the same line.
#[derive(Debug, Default)]
pub struct Data {
    id: MenuId,
    text: RefCell<String>,
    enabled: Cell<bool>,
    checked: Cell<bool>,
    items: RefCell<Vec<MenuItemKind>>,
}

impl Data {
    fn new(id: impl Into<String>, text: impl AsRef<str>, enabled: bool) -> Self {
        Self {
            id: MenuId::new(id),
            text: RefCell::new(text.as_ref().to_owned()),
            enabled: Cell::new(enabled),
            ..Self::default()
        }
    }

    pub fn id(&self) -> &MenuId {
        &self.id
    }

    pub fn text(&self) -> String {
        self.text.borrow().clone()
    }

    pub fn set_text(&self, text: impl AsRef<str>) {
        *self.text.borrow_mut() = text.as_ref().to_owned();
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.get()
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.set(enabled);
    }

    pub fn items(&self) -> Vec<MenuItemKind> {
        self.items.borrow().clone()
    }

    pub fn append(&self, item: &impl IsMenuItem) -> Result<()> {
        self.items.borrow_mut().push(item.kind());
        Ok(())
    }

    pub fn remove_at(&self, at: usize) -> Option<MenuItemKind> {
        let mut items = self.items.borrow_mut();
        (at < items.len()).then(|| items.remove(at))
    }
}

pub trait IsMenuItem {
    fn kind(&self) -> MenuItemKind;
}

#[derive(Clone, Debug)]
pub enum MenuItemKind {
    MenuItem(MenuItem),
    Submenu(Submenu),
    Separator,
    Check(CheckMenuItem),
}

/// A menu bar, a menu or a line, all of [`Data`].
macro_rules! of_data {
    ($($name:ident $(in $kind:ident)?),*) => {$(
        #[derive(Clone, Debug, Default)]
        pub struct $name(Rc<Data>);

        impl Deref for $name {
            type Target = Data;
            fn deref(&self) -> &Data {
                &self.0
            }
        }

        $(impl IsMenuItem for $name {
            fn kind(&self) -> MenuItemKind {
                MenuItemKind::$kind(self.clone())
            }
        })?
    )*};
}
of_data!(
    Menu,
    MenuItem in MenuItem,
    CheckMenuItem in Check,
    Submenu in Submenu
);

impl Menu {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Submenu {
    pub fn new(text: impl AsRef<str>, enabled: bool) -> Self {
        Self(Rc::new(Data::new("", text, enabled)))
    }
}

/// The shortcut is shown by the menu bar and handled by the UI's keymap: there
/// is none to give the system.
type NoShortcut = Option<std::convert::Infallible>;

impl MenuItem {
    pub fn with_id(
        id: impl Into<String>,
        text: impl AsRef<str>,
        enabled: bool,
        _: NoShortcut,
    ) -> Self {
        Self(Rc::new(Data::new(id, text, enabled)))
    }
}

impl CheckMenuItem {
    pub fn with_id(
        id: impl Into<String>,
        text: impl AsRef<str>,
        enabled: bool,
        checked: bool,
        _: NoShortcut,
    ) -> Self {
        let item = Self(Rc::new(Data::new(id, text, enabled)));
        item.set_checked(checked);
        item
    }

    pub fn is_checked(&self) -> bool {
        self.checked.get()
    }

    pub fn set_checked(&self, checked: bool) {
        self.checked.set(checked);
    }
}

/// The only one of the predefined items there is without a system's menu.
pub struct PredefinedMenuItem;

impl PredefinedMenuItem {
    pub fn separator() -> Self {
        Self
    }
}

impl IsMenuItem for PredefinedMenuItem {
    fn kind(&self) -> MenuItemKind {
        MenuItemKind::Separator
    }
}
