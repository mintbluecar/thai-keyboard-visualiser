//! The tray (menu bar) icon and its menu, as Swift's `StatusMenu`: titled
//! "ก" on the Mac, Show/Hide, any action items, Settings… and Quit.

use std::collections::HashMap;

use tray_icon::menu::{Menu, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

use crate::app::MenuCommand;

/// One row of the tray menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Item { title: String, enabled: bool, command: MenuCommand },
    Separator,
}

/// The menu for `UpdateTray { shown, items }`: action items (title, has a
/// link) are listed between separators, and disabled when there is
/// nothing to open.
pub fn menu_entries(shown: bool, items: &[(String, bool)]) -> Vec<Entry> {
    let item = |title: &str, enabled: bool, command: MenuCommand| Entry::Item { title: title.into(), enabled, command };
    let mut entries = vec![item(if shown { "Hide keyboard" } else { "Show keyboard" }, true, MenuCommand::ToggleShow)];
    entries.push(Entry::Separator);
    if !items.is_empty() {
        for (index, (title, link)) in items.iter().enumerate() {
            entries.push(item(title, *link, MenuCommand::ActionItem(index)));
        }
        entries.push(Entry::Separator);
    }
    entries.push(item("Settings…", true, MenuCommand::Settings));
    entries.push(item("Quit", true, MenuCommand::Quit));
    entries
}

pub struct Tray {
    icon: TrayIcon,
    commands: HashMap<MenuId, MenuCommand>,
}

impl Tray {
    /// Must be created once the event loop runs (macOS needs it).
    pub fn new(title: &str) -> Result<Tray, String> {
        let icon = TrayIconBuilder::new().with_title(title).build().map_err(|e| e.to_string())?;
        let mut tray = Tray { icon, commands: HashMap::new() };
        tray.update(false, &[]);
        Ok(tray)
    }

    pub fn update(&mut self, shown: bool, items: &[(String, bool)]) {
        let menu = Menu::new();
        self.commands.clear();
        for entry in menu_entries(shown, items) {
            match entry {
                Entry::Separator => {
                    let _ = menu.append(&PredefinedMenuItem::separator());
                }
                Entry::Item { title, enabled, command } => {
                    let item = MenuItem::new(title, enabled, None);
                    self.commands.insert(item.id().clone(), command);
                    let _ = menu.append(&item);
                }
            }
        }
        self.icon.set_menu(Some(Box::new(menu)));
    }

    pub fn command_for(&self, id: &MenuId) -> Option<MenuCommand> {
        self.commands.get(id).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::MenuCommand;

    fn titles(entries: &[Entry]) -> Vec<String> {
        entries
            .iter()
            .map(|e| match e {
                Entry::Separator => "—".to_string(),
                Entry::Item { title, enabled: true, .. } => title.clone(),
                Entry::Item { title, enabled: false, .. } => format!("({title})"),
            })
            .collect()
    }

    #[test]
    fn menu_without_action_items() {
        let entries = menu_entries(false, &[]);
        assert_eq!(titles(&entries), ["Show keyboard", "—", "Settings…", "Quit"]);
        assert!(matches!(&entries[0], Entry::Item { command: MenuCommand::ToggleShow, .. }));
        assert!(matches!(&entries[3], Entry::Item { command: MenuCommand::Quit, .. }));
    }

    #[test]
    fn menu_with_action_items_disables_ones_without_a_link() {
        let items = vec![("Allow key presses".to_string(), true), ("Turn on Thai".to_string(), false)];
        let entries = menu_entries(true, &items);
        assert_eq!(
            titles(&entries),
            ["Hide keyboard", "—", "Allow key presses", "(Turn on Thai)", "—", "Settings…", "Quit"]
        );
        assert!(matches!(&entries[3], Entry::Item { command: MenuCommand::ActionItem(1), .. }));
    }
}
