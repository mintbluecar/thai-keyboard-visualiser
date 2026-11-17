//! The few Carbon calls the app needs, declared by hand (there is no
//! maintained Rust binding). Each names the header it comes from; all are
//! in the Carbon umbrella framework.

#![allow(non_upper_case_globals, non_snake_case)]

use std::ffi::c_void;

use core_foundation::array::CFArrayRef;
use core_foundation::base::{Boolean, OSStatus};
use core_foundation::dictionary::CFDictionaryRef;
use core_foundation::string::CFStringRef;

/// `TISInputSourceRef` (HIToolbox TextInputSources.h), a CFType.
pub type TISInputSourceRef = *const c_void;

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    // HIToolbox/TextInputSources.h
    pub fn TISCopyCurrentKeyboardLayoutInputSource() -> TISInputSourceRef;
    pub fn TISCreateInputSourceList(properties: CFDictionaryRef, include_all_installed: Boolean) -> CFArrayRef;
    pub fn TISGetInputSourceProperty(source: TISInputSourceRef, key: CFStringRef) -> *const c_void;
    pub fn TISSelectInputSource(source: TISInputSourceRef) -> OSStatus;

    pub static kTISPropertyInputSourceID: CFStringRef;
    pub static kTISPropertyLocalizedName: CFStringRef;
    pub static kTISPropertyInputSourceLanguages: CFStringRef;
    pub static kTISPropertyInputSourceCategory: CFStringRef;
    pub static kTISPropertyInputSourceIsSelectCapable: CFStringRef;
    pub static kTISPropertyUnicodeKeyLayoutData: CFStringRef;
    pub static kTISCategoryKeyboardInputSource: CFStringRef;
    pub static kTISNotifySelectedKeyboardInputSourceChanged: CFStringRef;

    // HIToolbox/TextInputSources.h (LMGetKbdType) and Keyboards.h (KBGetLayoutType)
    pub fn LMGetKbdType() -> u8;
    pub fn KBGetLayoutType(keyboard_type: i16) -> u32;

    // CarbonCore/UnicodeUtilities.h
    pub fn UCKeyTranslate(
        layout: *const c_void,
        virtual_key_code: u16,
        key_action: u16,
        modifier_key_state: u32,
        keyboard_type: u32,
        key_translate_options: u32,
        dead_key_state: *mut u32,
        max_string_length: usize,
        actual_string_length: *mut usize,
        unicode_string: *mut u16,
    ) -> OSStatus;
}

/// UnicodeUtilities.h: `kUCKeyActionDisplay`.
pub const kUCKeyActionDisplay: u16 = 3;
/// UnicodeUtilities.h: `kUCKeyTranslateNoDeadKeysMask` (1 << kUCKeyTranslateNoDeadKeysBit, bit 0).
pub const kUCKeyTranslateNoDeadKeysMask: u32 = 1;
/// Events.h `shiftKey` (1 << 9) and `alphaLock` (1 << 10), shifted into
/// the modifier byte `UCKeyTranslate` takes (`>> 8`), as Swift does.
pub const SHIFT_BYTE: u32 = (1 << 9) >> 8;
pub const ALPHA_LOCK_BYTE: u32 = (1 << 10) >> 8;
/// Keyboards.h `PhysicalKeyboardLayoutType` four-char codes.
pub const kKeyboardJIS: u32 = u32::from_be_bytes(*b"JIS ");
pub const kKeyboardANSI: u32 = u32::from_be_bytes(*b"ANSI");
pub const kKeyboardISO: u32 = u32::from_be_bytes(*b"ISO ");
