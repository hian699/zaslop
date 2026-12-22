use super::assets::ZaloIcon;
use super::*;

#[derive(Clone)]
pub(super) enum PopupEntry {
    Item {
        key: String,
        label: String,
        enabled: bool,
    },
    Submenu {
        key: String,
        label: String,
        items: Vec<PopupEntry>,
    },
    Separator,
}

impl PopupEntry {
    pub(super) fn item(
        key: impl Into<String>,
        label: impl Into<String>,
        _icon: Option<ZaloIcon>,
    ) -> Self {
        Self::Item {
            key: key.into(),
            label: label.into(),
            enabled: true,
        }
    }

    pub(super) fn destructive(
        key: impl Into<String>,
        label: impl Into<String>,
        _icon: Option<ZaloIcon>,
    ) -> Self {
        Self::Item {
            key: key.into(),
            label: label.into(),
            enabled: true,
        }
    }

    pub(super) fn disabled(
        key: impl Into<String>,
        label: impl Into<String>,
        _icon: Option<ZaloIcon>,
    ) -> Self {
        Self::Item {
            key: key.into(),
            label: label.into(),
            enabled: false,
        }
    }

    pub(super) fn submenu(
        key: impl Into<String>,
        label: impl Into<String>,
        _icon: Option<ZaloIcon>,
        items: Vec<PopupEntry>,
    ) -> Self {
        Self::Submenu {
            key: key.into(),
            label: label.into(),
            items,
        }
    }

    pub(super) fn separator() -> Self {
        Self::Separator
    }
}

pub(super) fn native_menu(
    entries: &[PopupEntry],
    context: &mut ViewContext<WinUiApp>,
    on_pick: Rc<dyn Fn(String) -> Message>,
) -> Menu {
    Menu::new(
        native_menu_items(entries),
        context.callback(move |key: Key| (on_pick)(key.as_str().unwrap_or_default().to_owned())),
    )
}

pub(super) fn native_menu_items(entries: &[PopupEntry]) -> Vec<MenuItem> {
    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| match entry {
            PopupEntry::Item {
                key,
                label,
                enabled,
            } => {
                if *enabled {
                    MenuItem::item(key.as_str(), label.as_str())
                } else {
                    MenuItem::disabled(key.as_str(), label.as_str())
                }
            }
            PopupEntry::Submenu { key, label, items } => {
                MenuItem::submenu(key.as_str(), label.as_str(), native_menu_items(items))
            }
            PopupEntry::Separator => MenuItem::separator(format!("native_sep_{index}")),
        })
        .collect()
}
