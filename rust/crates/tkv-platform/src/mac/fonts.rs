//! Font files through Core Text. Port of
//! `swift/Sources/ThaiKeyboardCore/FontResolver.swift`: the same queries,
//! but answering with a file (and face index) for `tkv-render` to load.

use std::collections::BTreeSet;
use std::path::PathBuf;

use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFRange, TCFType};
use core_foundation::characterset::CFCharacterSet;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::{CFString, CFStringRef};
use core_foundation_sys::characterset::CFCharacterSetCreateWithCharactersInString;
use core_text::font::{self as ct_font, CTFont, CTFontRef};
use core_text::font_descriptor::{
    self, kCTFontCharacterSetAttribute, kCTFontFamilyNameAttribute, CTFontDescriptor,
    CTFontDescriptorCreateMatchingFontDescriptors,
};

use crate::{FontFile, Fonts};

#[link(name = "CoreText", kind = "framework")]
extern "C" {
    /// CoreText/CTFont.h: the font `current` cascades to for `string`.
    fn CTFontCreateForString(current: CTFontRef, string: CFStringRef, range: CFRange) -> CTFontRef;
}

/// Used only if Core Text can't name a file for the system Thai font.
const THONBURI: &str = "/System/Library/Fonts/Supplemental/Thonburi.ttc";

pub struct MacFonts;

impl MacFonts {
    /// The file behind `font`, and which face in it (`.ttc` collections),
    /// found by the font's PostScript name.
    fn file_for(font: &CTFont) -> Option<FontFile> {
        let path = font.copy_descriptor().font_path()?;
        let data = std::fs::read(&path).ok()?;
        let index = tkv_render::face_index_for_postscript(&data, &font.postscript_name()).unwrap_or(0);
        Some(FontFile { path, index })
    }

    fn descriptor(key: CFStringRef, value: core_foundation::base::CFType) -> CTFontDescriptor {
        let key = unsafe { CFString::wrap_under_get_rule(key) };
        font_descriptor::new_from_attributes(&CFDictionary::from_CFType_pairs(&[(key, value)]))
    }
}

impl Fonts for MacFonts {
    /// Visible (not dot-prefixed) families whose character set contains
    /// U+0E01 ก, sorted.
    fn thai_families(&self) -> Vec<String> {
        let ko_kai = CFString::new("\u{0E01}");
        let set = unsafe {
            CFCharacterSet::wrap_under_create_rule(CFCharacterSetCreateWithCharactersInString(
                std::ptr::null(),
                ko_kai.as_concrete_TypeRef(),
            ))
        };
        let query = Self::descriptor(unsafe { kCTFontCharacterSetAttribute }, set.as_CFType());
        let matches: CFArrayRef =
            unsafe { CTFontDescriptorCreateMatchingFontDescriptors(query.as_concrete_TypeRef(), std::ptr::null()) };
        if matches.is_null() {
            return vec![];
        }
        let matches: CFArray<CTFontDescriptor> = unsafe { CFArray::wrap_under_create_rule(matches) };
        let families: BTreeSet<String> =
            matches.iter().map(|d| d.family_name()).filter(|f| !f.starts_with('.')).collect();
        families.into_iter().collect()
    }

    /// A font of exactly `family`; Core Text would otherwise silently
    /// substitute another family.
    fn family_file(&self, family: &str) -> Option<FontFile> {
        let desc = Self::descriptor(unsafe { kCTFontFamilyNameAttribute }, CFString::new(family).as_CFType());
        let font = ct_font::new_from_descriptor(&desc, 12.0);
        if font.family_name() != family {
            return None;
        }
        Self::file_for(&font)
    }

    /// The font the system UI font cascades to for Thai text ("ก").
    fn system_thai(&self) -> FontFile {
        let base = ct_font::new_ui_font_for_language(ct_font::kCTFontSystemFontType, 12.0, None);
        let sample = CFString::new("ก");
        let range = CFRange::init(0, sample.char_len());
        let font = unsafe {
            CTFont::wrap_under_create_rule(CTFontCreateForString(base.as_concrete_TypeRef(), sample.as_concrete_TypeRef(), range))
        };
        Self::file_for(&font).unwrap_or(FontFile { path: PathBuf::from(THONBURI), index: 0 })
    }
}
