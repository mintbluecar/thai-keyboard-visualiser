//! Input sources and key translation through Carbon's Text Input Sources.
//! Port of `swift/Sources/ThaiKeyboardCore/SystemLayout.swift` and
//! `swift/Sources/ThaiKeyboard/InputSourceObserver.swift`. Call on the
//! main thread (TIS asserts it on current macOS).

use std::ffi::c_void;
use std::ptr::NonNull;

use block2::RcBlock;
use core_foundation::array::CFArray;
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::data::CFData;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::{CFString, CFStringRef};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::{NSDistributedNotificationCenter, NSNotification, NSObjectProtocol, NSOperationQueue, NSString};
use tkv_core::input_source::is_thai_languages;
use tkv_core::{InputSourceInfo, Key, KeyState, KeyTranslator, MacKeyboardType, PlatformStatus};

use super::carbon::*;
use crate::{mac_keycode, EventSink, InputSources, PlatformEvent};

/// A TIS input source, released when dropped.
struct Source(CFType);

impl Source {
    /// Takes ownership of a +1 (Create/Copy rule) reference.
    fn from_owned(ptr: TISInputSourceRef) -> Option<Source> {
        (!ptr.is_null()).then(|| Source(unsafe { CFType::wrap_under_create_rule(ptr as _) }))
    }

    fn raw(&self) -> TISInputSourceRef {
        self.0.as_CFTypeRef()
    }

    fn property(&self, key: CFStringRef) -> *const c_void {
        unsafe { TISGetInputSourceProperty(self.raw(), key) }
    }

    fn string(&self, key: CFStringRef) -> String {
        let ptr = self.property(key);
        if ptr.is_null() {
            return String::new();
        }
        unsafe { CFString::wrap_under_get_rule(ptr as CFStringRef) }.to_string()
    }

    fn languages(&self) -> Vec<String> {
        let ptr = self.property(unsafe { kTISPropertyInputSourceLanguages });
        if ptr.is_null() {
            return vec![];
        }
        let array: CFArray<CFString> = unsafe { CFArray::wrap_under_get_rule(ptr as _) };
        array.iter().map(|s| s.to_string()).collect()
    }

    fn info(&self) -> InputSourceInfo {
        InputSourceInfo {
            id: self.string(unsafe { kTISPropertyInputSourceID }),
            name: self.string(unsafe { kTISPropertyLocalizedName }),
            is_thai: is_thai_languages(&self.languages()),
        }
    }
}

fn current_source() -> Option<Source> {
    Source::from_owned(unsafe { TISCopyCurrentKeyboardLayoutInputSource() })
}

/// The sources matching `filter`; `all_installed` includes ones not turned on.
fn source_list(filter: &[(CFStringRef, CFType)], all_installed: bool) -> Vec<Source> {
    let pairs: Vec<(CFString, CFType)> =
        filter.iter().map(|(k, v)| (unsafe { CFString::wrap_under_get_rule(*k) }, v.clone())).collect();
    let dict = CFDictionary::from_CFType_pairs(&pairs);
    let list = unsafe { TISCreateInputSourceList(dict.as_concrete_TypeRef(), all_installed as u8) };
    if list.is_null() {
        return vec![];
    }
    let array: CFArray<CFType> = unsafe { CFArray::wrap_under_create_rule(list) };
    array.iter().map(|item| Source(item.clone())).collect()
}

fn source_with_id(id: &str, all_installed: bool) -> Option<Source> {
    let filter = [(unsafe { kTISPropertyInputSourceID }, CFString::new(id).as_CFType())];
    source_list(&filter, all_installed).into_iter().next()
}

/// Translates key codes with a layout's `uchr` data via `UCKeyTranslate`.
/// The data is copied out, so it outlives the source it came from.
struct CarbonKeyTranslator {
    layout: Vec<u8>,
    keyboard_type: u32,
}

impl CarbonKeyTranslator {
    fn new(source: &Source) -> Option<CarbonKeyTranslator> {
        let ptr = source.property(unsafe { kTISPropertyUnicodeKeyLayoutData });
        if ptr.is_null() {
            return None; // input methods without a key layout
        }
        let data = unsafe { CFData::wrap_under_get_rule(ptr as _) };
        Some(CarbonKeyTranslator { layout: data.bytes().to_vec(), keyboard_type: unsafe { LMGetKbdType() } as u32 })
    }
}

impl KeyTranslator for CarbonKeyTranslator {
    fn characters(&self, key: Key, state: KeyState) -> String {
        let Some(code) = mac_keycode(key) else { return String::new() };
        let modifiers = match state {
            KeyState::Plain => 0,
            KeyState::Shift => SHIFT_BYTE,
            KeyState::Caps => ALPHA_LOCK_BYTE,
            KeyState::CapsShift => SHIFT_BYTE | ALPHA_LOCK_BYTE,
        };
        let mut dead_key_state = 0u32;
        let mut chars = [0u16; 4];
        let mut length = 0usize;
        let status = unsafe {
            UCKeyTranslate(
                self.layout.as_ptr() as *const c_void,
                code,
                kUCKeyActionDisplay,
                modifiers,
                self.keyboard_type,
                kUCKeyTranslateNoDeadKeysMask,
                &mut dead_key_state,
                chars.len(),
                &mut length,
                chars.as_mut_ptr(),
            )
        };
        if status != 0 || length == 0 {
            return String::new();
        }
        String::from_utf16_lossy(&chars[..length.min(chars.len())])
    }
}

/// The physical keyboard's layout family (`KBGetLayoutType`).
#[allow(non_upper_case_globals)] // Carbon constant names
fn keyboard_type() -> MacKeyboardType {
    match unsafe { KBGetLayoutType(LMGetKbdType() as i16) } {
        kKeyboardANSI => MacKeyboardType::Ansi,
        kKeyboardISO => MacKeyboardType::Iso,
        kKeyboardJIS => MacKeyboardType::Jis,
        _ => MacKeyboardType::Unknown,
    }
}

pub struct MacInputSources {
    /// Keeps the change observer registered for the app's lifetime.
    _observer: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

impl MacInputSources {
    /// Sends `InputSourceChanged` whenever the selected keyboard input
    /// source changes (menu, Globe key, shortcut, or `select`).
    pub fn new(sink: EventSink) -> MacInputSources {
        let name = unsafe { CFString::wrap_under_get_rule(kTISNotifySelectedKeyboardInputSourceChanged) };
        let name = NSString::from_str(&name.to_string());
        let block = RcBlock::new(move |_: NonNull<NSNotification>| sink(PlatformEvent::InputSourceChanged));
        let observer = unsafe {
            NSDistributedNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(&name),
                None,
                Some(&NSOperationQueue::mainQueue()),
                &block,
            )
        };
        MacInputSources { _observer: observer }
    }
}

impl InputSources for MacInputSources {
    fn current(&self) -> InputSourceInfo {
        current_source().map(|s| s.info()).unwrap_or(InputSourceInfo { id: String::new(), name: String::new(), is_thai: false })
    }

    /// Keyboard sources the user turned on that are Thai.
    fn enabled_thai(&self) -> Vec<InputSourceInfo> {
        let filter = [
            (unsafe { kTISPropertyInputSourceCategory }, unsafe { CFString::wrap_under_get_rule(kTISCategoryKeyboardInputSource) }.as_CFType()),
            (unsafe { kTISPropertyInputSourceIsSelectCapable }, CFBoolean::true_value().as_CFType()),
        ];
        source_list(&filter, false).iter().map(Source::info).filter(|s| s.is_thai).collect()
    }

    fn select(&mut self, id: &str) -> bool {
        source_with_id(id, false).is_some_and(|s| unsafe { TISSelectInputSource(s.raw()) } == 0)
    }

    fn translator(&self, id: &str) -> Option<Box<dyn KeyTranslator>> {
        let source = source_with_id(id, true)?;
        CarbonKeyTranslator::new(&source).map(|t| Box::new(t) as Box<dyn KeyTranslator>)
    }

    fn current_translator(&self) -> Option<Box<dyn KeyTranslator>> {
        let source = current_source()?;
        CarbonKeyTranslator::new(&source).map(|t| Box::new(t) as Box<dyn KeyTranslator>)
    }

    fn fallback_thai_id(&self) -> Option<String> {
        Some("com.apple.keylayout.Thai".into())
    }

    fn platform_status(&self, key_presses_allowed: bool) -> PlatformStatus {
        PlatformStatus::Mac { keyboard: keyboard_type(), input_monitoring: key_presses_allowed }
    }

    fn poll(&mut self) {}
}
