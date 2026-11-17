//! macOS implementations of the platform traits. Ported from the Swift
//! app (`swift/Sources/ThaiKeyboard*`); each file names the Swift source.

mod carbon;
pub mod fonts;
pub mod input_sources;
pub mod key_monitor;
pub mod links;
pub mod login;
pub mod overlay;
pub mod screens;
pub mod shell;

pub use fonts::MacFonts;
pub use input_sources::MacInputSources;
pub use key_monitor::MacKeyMonitor;
pub use links::MacLinks;
pub use login::MacLoginStub;
pub use overlay::MacOverlay;
pub use screens::MacScreens;
pub use shell::MacShell;

use objc2::MainThreadMarker;

use crate::{EventSink, Platform};

/// Every Mac service. Must be called on the main thread, after the app's
/// event loop (and so `NSApplication`) exists.
pub fn platform(sink: EventSink) -> Platform {
    let mtm = MainThreadMarker::new().expect("the Mac platform is created on the main thread");
    Platform {
        sources: Box::new(MacInputSources::new(sink.clone())),
        keys: Box::new(MacKeyMonitor::new(sink.clone())),
        overlay: Box::new(MacOverlay::new(mtm, sink.clone())),
        screens: Box::new(MacScreens::new(sink)),
        fonts: Box::new(MacFonts),
        login: Box::new(MacLoginStub),
        links: Box::new(MacLinks),
        shell: Box::new(MacShell(mtm)),
    }
}
