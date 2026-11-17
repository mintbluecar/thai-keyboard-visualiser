// Prints the macOS "Thai" (Kedmanee) layout's characters for the 47
// character keys, in plain / Shift / Caps / Caps+Shift, as JSON keyed by the
// Rust `Key` names. Used once to make the renderer's snapshot fixture
// (crates/tkv-render/fixtures/kedmanee-mac.json); the app itself always
// reads the live layout.
//
//   swift tools/dump-mac-thai-layout.swift > crates/tkv-render/fixtures/kedmanee-mac.json
//
// Same UCKeyTranslate call as swift/Sources/ThaiKeyboardCore/SystemLayout.swift.
import Carbon
import Foundation

let keys: [(String, Int)] = [
    ("Backquote", kVK_ANSI_Grave), ("Digit1", kVK_ANSI_1), ("Digit2", kVK_ANSI_2), ("Digit3", kVK_ANSI_3),
    ("Digit4", kVK_ANSI_4), ("Digit5", kVK_ANSI_5), ("Digit6", kVK_ANSI_6), ("Digit7", kVK_ANSI_7),
    ("Digit8", kVK_ANSI_8), ("Digit9", kVK_ANSI_9), ("Digit0", kVK_ANSI_0), ("Minus", kVK_ANSI_Minus),
    ("Equal", kVK_ANSI_Equal),
    ("Q", kVK_ANSI_Q), ("W", kVK_ANSI_W), ("E", kVK_ANSI_E), ("R", kVK_ANSI_R), ("T", kVK_ANSI_T),
    ("Y", kVK_ANSI_Y), ("U", kVK_ANSI_U), ("I", kVK_ANSI_I), ("O", kVK_ANSI_O), ("P", kVK_ANSI_P),
    ("BracketLeft", kVK_ANSI_LeftBracket), ("BracketRight", kVK_ANSI_RightBracket), ("Backslash", kVK_ANSI_Backslash),
    ("A", kVK_ANSI_A), ("S", kVK_ANSI_S), ("D", kVK_ANSI_D), ("F", kVK_ANSI_F), ("G", kVK_ANSI_G),
    ("H", kVK_ANSI_H), ("J", kVK_ANSI_J), ("K", kVK_ANSI_K), ("L", kVK_ANSI_L),
    ("Semicolon", kVK_ANSI_Semicolon), ("Quote", kVK_ANSI_Quote),
    ("Z", kVK_ANSI_Z), ("X", kVK_ANSI_X), ("C", kVK_ANSI_C), ("V", kVK_ANSI_V), ("B", kVK_ANSI_B),
    ("N", kVK_ANSI_N), ("M", kVK_ANSI_M), ("Comma", kVK_ANSI_Comma), ("Period", kVK_ANSI_Period),
    ("Slash", kVK_ANSI_Slash),
]
let states: [UInt32] = [0, UInt32(shiftKey) >> 8, UInt32(alphaLock) >> 8, UInt32(shiftKey | alphaLock) >> 8]

let filter = [kTISPropertyInputSourceID: "com.apple.keylayout.Thai"] as CFDictionary
guard let list = TISCreateInputSourceList(filter, true)?.takeRetainedValue() as? [TISInputSource],
      let source = list.first,
      let ptr = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData) else {
    FileHandle.standardError.write("Thai layout not installed\n".data(using: .utf8)!)
    exit(1)
}
let data = Unmanaged<CFData>.fromOpaque(ptr).takeUnretainedValue() as Data

func characters(_ code: Int, _ modifiers: UInt32) -> String {
    data.withUnsafeBytes { raw in
        let layout = raw.bindMemory(to: UCKeyboardLayout.self).baseAddress!
        var dead: UInt32 = 0
        var chars = [UniChar](repeating: 0, count: 4)
        var length = 0
        let status = UCKeyTranslate(layout, UInt16(code), UInt16(kUCKeyActionDisplay), modifiers,
                                    UInt32(LMGetKbdType()), UInt32(kUCKeyTranslateNoDeadKeysMask),
                                    &dead, chars.count, &length, &chars)
        return status == noErr ? String(utf16CodeUnits: chars, count: length) : ""
    }
}

var result: [String: [String]] = [:]
for (name, code) in keys {
    result[name] = states.map { characters(code, $0) }
}
let json = try JSONSerialization.data(withJSONObject: result, options: [.prettyPrinted, .sortedKeys])
print(String(data: json, encoding: .utf8)!)
