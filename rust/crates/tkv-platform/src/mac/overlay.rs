//! The keyboard window: a floating, non-activating `NSPanel` that shows the
//! drawn keyboard and never becomes key or main, so clicking or dragging it
//! leaves focus where it was. Port of
//! `swift/Sources/ThaiKeyboard/KeyboardPanel.swift` and the hover/× parts
//! of `KeyboardView.swift`.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use core_graphics::base::kCGImageAlphaPremultipliedLast;
use core_graphics::color_space::{kCGColorSpaceSRGB, CGColorSpace};
use core_graphics::data_provider::CGDataProvider;
use core_graphics::image::CGImage;
use foreign_types::ForeignType;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSEvent, NSFloatingWindowLevel, NSPanel, NSResponder, NSScreen, NSTrackingArea,
    NSTrackingAreaOptions, NSView, NSWindow, NSWindowCollectionBehavior, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize};
use tkv_core::Rect;

use crate::{flip_y, EventSink, OverlayWindow, PlatformEvent};

/// `true` when a point in the view's own AppKit coordinates (y up) falls in
/// `region`, which is in points, y down, from the view's top-left.
pub fn in_close_region(point_y_up: (f64, f64), view_height: f64, region: Rect) -> bool {
    region.contains(point_y_up.0, view_height - point_y_up.1)
}

fn ns_rect(r: Rect) -> NSRect {
    NSRect::new(NSPoint::new(r.x, r.y), NSSize::new(r.w, r.h))
}

fn rect(r: NSRect) -> Rect {
    Rect::new(r.origin.x, r.origin.y, r.size.width, r.size.height)
}

/// The main screen's height, about which AppKit's y-up coordinates flip.
fn primary_height(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm).iter().next().map_or(900.0, |s| s.frame().size.height)
}

define_class!(
    // SAFETY: NSPanel has no subclassing requirements; no Drop impl.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct KeyboardPanel;

    impl KeyboardPanel {
        /// Never key: typing stays in the app the user is in.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            false
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            false
        }
    }
);

struct ViewIvars {
    sink: EventSink,
    close_region: Cell<Rect>,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements; no Drop impl.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ViewIvars]
    struct KeyboardView;

    impl KeyboardView {
        /// A click on the × hides the keyboard; anywhere else drags the window.
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let p = self.convertPoint_fromView(event.locationInWindow(), None);
            if in_close_region((p.x, p.y), self.bounds().size.height, self.ivars().close_region.get()) {
                (self.ivars().sink)(PlatformEvent::CloseClicked);
            } else if let Some(window) = self.window() {
                window.performWindowDragWithEvent(event);
            }
        }

        /// The first click acts even though the app is never active.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            (self.ivars().sink)(PlatformEvent::PointerInside(true));
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            (self.ivars().sink)(PlatformEvent::PointerInside(false));
        }

        /// `activeAlways`: the app is almost never active, and tracking
        /// areas are otherwise only live in the active app.
        #[unsafe(method(updateTrackingAreas))]
        fn update_tracking_areas(&self) {
            for area in self.trackingAreas().iter() {
                self.removeTrackingArea(&area);
            }
            let options = NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::ActiveAlways
                | NSTrackingAreaOptions::InVisibleRect;
            let area = unsafe {
                NSTrackingArea::initWithRect_options_owner_userInfo(
                    NSTrackingArea::alloc(),
                    NSRect::ZERO,
                    options,
                    Some(self),
                    None,
                )
            };
            self.addTrackingArea(&area);
            let _: () = unsafe { msg_send![super(self), updateTrackingAreas] };
        }
    }
);

impl KeyboardView {
    fn new(mtm: MainThreadMarker, sink: EventSink) -> Retained<KeyboardView> {
        let this = KeyboardView::alloc(mtm).set_ivars(ViewIvars { sink, close_region: Cell::new(Rect::new(0.0, 0.0, 0.0, 0.0)) });
        unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] }
    }
}

struct DelegateIvars {
    sink: EventSink,
    /// Set while `set_frame` runs: those moves aren't the user's.
    programmatic: Rc<Cell<bool>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; no Drop impl.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = DelegateIvars]
    struct PanelDelegate;

    unsafe impl NSObjectProtocol for PanelDelegate {}

    unsafe impl NSWindowDelegate for PanelDelegate {
        #[unsafe(method(windowDidMove:))]
        fn window_did_move(&self, notification: &NSNotification) {
            self.frame_changed(notification);
        }

        #[unsafe(method(windowDidResize:))]
        fn window_did_resize(&self, notification: &NSNotification) {
            self.frame_changed(notification);
        }
    }
);

impl PanelDelegate {
    fn new(mtm: MainThreadMarker, sink: EventSink, programmatic: Rc<Cell<bool>>) -> Retained<PanelDelegate> {
        let this = PanelDelegate::alloc(mtm).set_ivars(DelegateIvars { sink, programmatic });
        unsafe { msg_send![super(this), init] }
    }

    fn frame_changed(&self, notification: &NSNotification) {
        if self.ivars().programmatic.get() {
            return;
        }
        let Some(object) = notification.object() else { return };
        let Ok(window) = object.downcast::<NSWindow>() else { return };
        let frame = flip_y(rect(window.frame()), primary_height(self.mtm()));
        (self.ivars().sink)(PlatformEvent::FrameChangedByUser(frame));
    }
}

pub struct MacOverlay {
    mtm: MainThreadMarker,
    panel: Retained<KeyboardPanel>,
    view: Retained<KeyboardView>,
    _delegate: Retained<PanelDelegate>,
    programmatic: Rc<Cell<bool>>,
}

impl MacOverlay {
    /// Must be called on the main thread.
    pub fn new(mtm: MainThreadMarker, sink: EventSink) -> MacOverlay {
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel | NSWindowStyleMask::Resizable;
        let this = KeyboardPanel::alloc(mtm).set_ivars(());
        let panel: Retained<KeyboardPanel> = unsafe {
            msg_send![super(this),
                initWithContentRect: NSRect::new(NSPoint::ZERO, NSSize::new(600.0, 240.0)),
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false]
        };
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setLevel(NSFloatingWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary,
        );
        panel.setHidesOnDeactivate(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setOpaque(false);

        let view = KeyboardView::new(mtm, sink.clone());
        view.setWantsLayer(true);
        panel.setContentView(Some(&view));

        let programmatic = Rc::new(Cell::new(false));
        let delegate = PanelDelegate::new(mtm, sink, programmatic.clone());
        panel.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        MacOverlay { mtm, panel, view, _delegate: delegate, programmatic }
    }
}

impl OverlayWindow for MacOverlay {
    fn set_visible(&mut self, visible: bool) {
        if visible {
            self.panel.orderFrontRegardless();
        } else {
            self.panel.orderOut(None);
        }
    }

    fn is_visible(&self) -> bool {
        self.panel.isVisible()
    }

    fn frame(&self) -> Rect {
        flip_y(rect(self.panel.frame()), primary_height(self.mtm))
    }

    fn set_frame(&mut self, frame: Rect) {
        self.programmatic.set(true);
        self.panel.setFrame_display(ns_rect(flip_y(frame, primary_height(self.mtm))), true);
        self.programmatic.set(false);
    }

    fn set_aspect(&mut self, aspect: f64) {
        self.panel.setContentAspectRatio(NSSize::new(aspect, 1.0));
    }

    fn set_opacity(&mut self, opacity: f64) {
        self.panel.setAlphaValue(opacity);
    }

    fn scale(&self) -> f64 {
        self.panel.backingScaleFactor()
    }

    /// Shows the pixels as the view layer's contents (a `CGImage`), which
    /// the layer scales to the view's bounds.
    fn present(&mut self, rgba: &[u8], width: u32, height: u32) {
        let Some(space) = CGColorSpace::create_with_name(unsafe { kCGColorSpaceSRGB }) else { return };
        let provider = CGDataProvider::from_buffer(Arc::new(rgba.to_vec()));
        let image = CGImage::new(
            width as usize,
            height as usize,
            8,
            32,
            width as usize * 4,
            &space,
            kCGImageAlphaPremultipliedLast,
            &provider,
            true,
            0, // kCGRenderingIntentDefault
        );
        let layer: *mut AnyObject = unsafe { msg_send![&*self.view, layer] };
        if layer.is_null() {
            return;
        }
        let contents = image.as_ptr() as *mut AnyObject;
        let _: () = unsafe { msg_send![layer, setContents: contents] };
    }

    fn set_close_region(&mut self, region: Rect) {
        self.view.ivars().close_region.set(region);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_hit_test_flips_into_view_space() {
        // A 16×16 × at the top-right of a 400-high view, in y-down points.
        let region = Rect::new(500.0, 1.0, 16.0, 16.0);
        // Its centre in AppKit's y-up view coordinates is (508, 400 - 9).
        assert!(in_close_region((508.0, 391.0), 400.0, region));
        assert!(!in_close_region((508.0, 9.0), 400.0, region), "the same y un-flipped is outside");
        assert!(!in_close_region((300.0, 391.0), 400.0, region));
    }
}
