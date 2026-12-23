//! The tray icon, by parallax-tray-icon.
use std::cell::RefCell;

use parallax_tray_icon::{Tray, TrayConfig, TrayEvent, TrayImage, TrayMenuItem, show_tray_icon};

use crate::menu::{Menu, MenuEvent};
use crate::{AppHandle, Image, Result};

thread_local! {
    /// Dropping it would take the icon away.
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
}

type OnMenu = Box<dyn Fn(&AppHandle, MenuEvent) + Send>;

#[derive(Default)]
pub struct TrayIconBuilder {
    tooltip: String,
    menu: Vec<TrayMenuItem>,
    on_menu: Option<OnMenu>,
    icon: Option<Image>,
}

impl TrayIconBuilder {
    pub fn with_id(_: &str) -> Self {
        Self::default()
    }
    pub fn tooltip(mut self, s: &str) -> Self {
        self.tooltip = s.into();
        self
    }
    pub fn menu(mut self, m: &Menu) -> Self {
        self.menu = m.0.clone();
        self
    }
    pub fn on_menu_event(mut self, f: impl Fn(&AppHandle, MenuEvent) + Send + 'static) -> Self {
        self.on_menu = Some(Box::new(f));
        self
    }
    pub fn icon(mut self, i: Image) -> Self {
        self.icon = Some(i);
        self
    }
    pub fn build(self, app: &AppHandle) -> Result<()> {
        let app = app.clone();
        let rows: Vec<_> = self
            .menu
            .iter()
            .map(|r| match r {
                TrayMenuItem::Item { id, title, .. } => Some((id.clone(), title.clone())),
                _ => None,
            })
            .collect();
        let (tooltip, on_menu, icon) = (self.tooltip, self.on_menu, self.icon);
        app.clone().on_main(move |cx| {
            let Some(icon) = icon else { return };
            let menu = rows.into_iter().map(|r| r.map_or(TrayMenuItem::Separator, |(id, title)| TrayMenuItem::item(id, title))).collect();
            let image = TrayImage { rgba: icon.rgba, width: icon.width, height: icon.height, is_template: false };
            let shown = show_tray_icon(
                TrayConfig { image, tooltip: Some(tooltip), menu },
                move |event, _| {
                    if let (TrayEvent::MenuItemChosen { id }, Some(f)) = (event, &on_menu) {
                        f(&app, MenuEvent { id });
                    }
                },
                cx,
            );
            cx.spawn(async move |_| match shown.await {
                Ok(tray) => TRAY.with(|t| *t.borrow_mut() = Some(tray)),
                Err(e) => eprintln!("[tray] {e:?}"),
            })
            .detach();
        });
        Ok(())
    }
}
