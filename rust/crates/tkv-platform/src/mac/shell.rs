//! App-level AppKit calls: no Dock icon, and bringing Settings forward.
//! As Swift's `main.swift` (`.accessory`) and `showSettings`.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

use crate::AppShell;

pub struct MacShell(pub MainThreadMarker);

impl AppShell for MacShell {
    fn become_background_app(&self) {
        NSApplication::sharedApplication(self.0).setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    }

    fn activate(&self) {
        NSApplication::sharedApplication(self.0).activate();
    }
}
