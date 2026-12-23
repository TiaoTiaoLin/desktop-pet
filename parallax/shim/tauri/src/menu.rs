//! The tray's menu.
use parallax_tray_icon::TrayMenuItem;

use crate::Result;

pub trait IsMenuItem {
    fn row(&self) -> TrayMenuItem;
}

pub struct MenuItem(String, String);

impl MenuItem {
    pub fn with_id<M>(_: &M, id: &str, title: &str, _enabled: bool, _keys: Option<&str>) -> Result<Self> {
        Ok(Self(id.into(), title.into()))
    }
}
impl IsMenuItem for MenuItem {
    fn row(&self) -> TrayMenuItem {
        TrayMenuItem::item(&self.0, &self.1)
    }
}

pub struct PredefinedMenuItem;
impl PredefinedMenuItem {
    pub fn separator<M>(_: &M) -> Result<Self> {
        Ok(Self)
    }
}
impl IsMenuItem for PredefinedMenuItem {
    fn row(&self) -> TrayMenuItem {
        TrayMenuItem::Separator
    }
}

pub struct Menu(pub(crate) Vec<TrayMenuItem>);
impl Menu {
    pub fn with_items<M>(_: &M, items: &[&dyn IsMenuItem]) -> Result<Self> {
        Ok(Self(items.iter().map(|i| i.row()).collect()))
    }
}

/// A chosen row.
pub struct MenuEvent {
    pub id: String,
}
