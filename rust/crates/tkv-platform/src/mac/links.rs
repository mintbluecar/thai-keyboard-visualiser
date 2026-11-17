//! System Settings pages that fix a compatibility action item.

use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL};
use tkv_core::compatibility::KEY_PRESSES_NOT_ALLOWED_LINE;

use crate::SettingsLinks;

/// Privacy & Security → Input Monitoring, as in the Swift app.
const INPUT_MONITORING_URL: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent";

pub struct MacLinks;

impl SettingsLinks for MacLinks {
    fn has_link(&self, action_item: &str) -> bool {
        action_item == KEY_PRESSES_NOT_ALLOWED_LINE
    }

    fn open(&self, action_item: &str) {
        if !self.has_link(action_item) {
            return;
        }
        if let Some(url) = NSURL::URLWithString(&NSString::from_str(INPUT_MONITORING_URL)) {
            NSWorkspace::sharedWorkspace().openURL(&url);
        }
    }
}
