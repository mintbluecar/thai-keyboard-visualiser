//! Screens through AppKit (`NSScreen`), flipped to top-left coordinates.
//! As Swift's `AppController.visibleFrame(containing:)` and its
//! `didChangeScreenParametersNotification` observer.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplicationDidChangeScreenParametersNotification, NSScreen};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObjectProtocol, NSOperationQueue, NSRect};
use tkv_core::{Rect, ScreenInfo};

use crate::{flip_y, EventSink, PlatformEvent, Screens};

pub struct MacScreens {
    _observer: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

fn rect(r: NSRect) -> Rect {
    Rect::new(r.origin.x, r.origin.y, r.size.width, r.size.height)
}

impl MacScreens {
    /// Sends `ScreensChanged` when screens are added, removed or rearranged.
    pub fn new(sink: EventSink) -> MacScreens {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| sink(PlatformEvent::ScreensChanged));
        let observer = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(NSApplicationDidChangeScreenParametersNotification),
                None,
                Some(&NSOperationQueue::mainQueue()),
                &block,
            )
        };
        MacScreens { _observer: observer }
    }
}

impl Screens for MacScreens {
    /// The main screen (menu bar screen, origin of AppKit coordinates) first.
    /// Empty off the main thread.
    fn screens(&self) -> Vec<ScreenInfo> {
        let Some(mtm) = MainThreadMarker::new() else { return vec![] };
        let screens = NSScreen::screens(mtm);
        let Some(primary) = screens.iter().next() else { return vec![] };
        let height = primary.frame().size.height;
        screens
            .iter()
            .map(|s| ScreenInfo { frame: flip_y(rect(s.frame()), height), visible: flip_y(rect(s.visibleFrame()), height) })
            .collect()
    }
}
