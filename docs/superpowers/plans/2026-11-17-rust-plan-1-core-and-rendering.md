# Rust app, Plan 1 of 4: repo move, shared core, rendering — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Move the Swift app into `swift/`, then build the platform-free Rust core (`tkv-core`) and the keyboard renderer (`tkv-render`), ending at the user's snapshot checkpoint.

**Architecture:** A Cargo workspace in `rust/`. `tkv-core` holds pure logic ported from `swift/Sources/ThaiKeyboardCore` (y-down coordinates, platform-neutral `Key`). `tkv-render` draws the keyboard into an RGBA buffer with `tiny-skia`, shaping with `rustybuzz` and outlining glyphs with `ttf-parser`, including the Swift app's mark-drawing algorithm. A `tkv-snapshot` binary renders PNGs for review.

**Tech Stack:** Rust stable (rustup), `serde`/`serde_json`, `tiny-skia`, `rustybuzz`, `ttf-parser`, `png` (via tiny-skia's `png-format` feature). Latest stable crate versions at build time.

**Spec:** `docs/superpowers/specs/2026-11-17-rust-cross-platform-design.md`. Behaviour reference: the Swift app (after Task 1, under `swift/`).

**Plan series:** This is Plan 1 (design "Order of work" steps 0–2). Plan 2: thin Mac layer + app + Settings (step 3). Plan 3: Windows layer, diagnostics, CI, release (step 4). Plan 4: Mac parity (step 5). Each later plan is written after the previous checkpoint, so the user's feedback shapes it.

## Global Constraints

- Swift app code and behaviour unchanged; it only moves (Task 1).
- `tkv-core` and `tkv-render` have no OS-specific dependencies and no `cfg(target_os)` except in tests that read macOS system fonts.
- Coordinates in `tkv-core`: points, origin top-left, y down.
- No logging, no network, no keystroke storage anywhere in these crates.
- Proportions at scale 1 (design points): key 58, gap 6, padding 12, key radius 8, panel radius 14, Thai label 28 nudged 8 down, corner letter 14 bold inset (6, 4), modifier label 12, × overhang 18, × size 16.
- Colours: panel `#1e1e22`, key `#3a3a40`, held `#e8a23a`, Shift on `#5a6cff`, text `#f2f2f2`, held text `#111111`, corner `#7cc4ff`, held corner `#2a2a2a`, modifier `#aaaaaa`, Shift-on text `#ffffff`.
- Windows key labels: Backspace, Tab, Caps Lock, Enter, Shift, Control, Super, Alt, Fn. Mac key labels as Swift: delete, tab, caps, return, shift, fn, control, option, command, "" (space), ◀ ▲ ▼ ▶.
- Every commit message ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **A font missing Thai or a mark glyph** (user picks a Latin-only family): labels fall back to the system Thai font; a mark never draws a dotted circle or box. Test in Task 9 (`mark_in_latin_only_font_falls_back`).
2. **Corrupt or partial `settings.json`** (hand-edited, truncated write): reads as defaults per field, never panics. Test in Task 6 (`corrupt_file_reads_defaults`, `unknown_hotkey_action_ignored`).
3. **A saved frame bigger than the current screen** (moved from a large monitor to a laptop): clamp scales it down keeping aspect. Ported test in Task 5 (`clamp_shrinks_oversized_frame`).
4. **A layout that returns multi-character or control output for a key** (dead keys, ligature keys like ำ): control-only becomes blank, multi-scalar strings draw as text. Test in Task 3 (`control_characters_become_blank`) and Task 10 (`renders_multi_char_label`).
5. **Very small window** (minimum width 360): labels still render without panicking at tiny scale. Test in Task 10 (`renders_at_min_width`).

---

### Task 1: Move the Swift app into `swift/`

**Files:**
- Move (`git mv`): `Package.swift`, `Sources/`, `Tests/`, `Resources/`, `scripts/`, `docs/images/` → `swift/…` (images to `swift/docs/images/`)
- Move: `README.md` → `swift/README.md`; Create: new root `README.md`
- Modify: `.github/workflows/release.yml`, `.gitignore`

- [ ] **Step 1: Record the baseline.** Run `swift build && swift test 2>&1 | tail -3` at the repo root. Expected: build succeeds, `Executed 65 tests, with 0 failures` (count may differ; note it).
- [ ] **Step 2: Move.** `git mv` each path above. `docs/superpowers/` stays at the root.
- [ ] **Step 3: Fix paths in `swift/README.md`.** Image paths stay `docs/images/...` (now relative to `swift/`). In "Get the code", "Build and install" and "Updating", add `cd swift` after cloning / before `scripts/build-app.sh`. Under Updating add one line: "If you cloned before November 2026, the app now builds from the `swift` folder." Replace the "latest release" link with the releases page `https://github.com/mintbluecar/thai-keyboard-visualiser/releases`, worded "the releases page (pick the newest `v…` release, not `rust-v…`)".
- [ ] **Step 4: Root `README.md`.** Title "Thai Keyboard Visualiser", one paragraph from the old README intro, then: "**macOS:** the Swift app in [`swift/`](swift/README.md) — download, build, and usage." and "**Windows (and macOS, in progress):** the Rust app in [`rust/`](rust/) — not released yet." Keep the keyboard screenshot (`swift/docs/images/keyboard.png`).
- [ ] **Step 5: `release.yml`.** Add `defaults: run: working-directory: swift` to the job; the zip step's path becomes relative to `swift/`; `gh release create` uploads `swift/ThaiKeyboard-${VERSION}.zip` (or run it in `swift/`). Release notes link becomes `https://github.com/${GITHUB_REPOSITORY}/blob/main/swift/README.md#download-the-app`.
- [ ] **Step 6: `.gitignore`.** Patterns `.build/` and `*.app` already match at any depth; add `rust/target/`.
- [ ] **Step 7: Verify.** In `swift/`: `swift build && swift test 2>&1 | tail -3` → same count as Step 1, 0 failures. `scripts/build-app.sh --no-install` → `.build/ThaiKeyboard.app` exists. `grep -o '](\S*)' swift/README.md README.md` and check each relative link resolves with `ls`. `python3 -c "import yaml,sys;yaml.safe_load(open('.github/workflows/release.yml'))"` → no error.
- [ ] **Step 8: Commit** `chore: move the Swift app into swift/ for a multi-project repo`.

### Task 2: Toolchain, workspace, `Key` and keyboard geometry

**Files:**
- Create: `rust/Cargo.toml` (workspace, members `crates/*`, `resolver = "2"`, edition 2021), `rust/rust-toolchain.toml` (`channel = "stable"`, `targets = ["x86_64-pc-windows-msvc"]`), `rust/crates/tkv-core/{Cargo.toml,src/lib.rs,src/key.rs,src/geometry.rs}`, `rust/README.md` (one paragraph: what this is, `cargo test` to run tests)

**Interfaces — Produces:**
```rust
// key.rs
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Key { Backquote, Digit1, …, Digit0, Minus, Equal, Q, W, …, P, BracketLeft, BracketRight, Backslash,
  A, …, L, Semicolon, Quote, Z, …, M, Comma, Period, Slash,
  Backspace, Tab, CapsLock, Enter, ShiftLeft, ShiftRight, ControlLeft, AltLeft, AltRight, MetaLeft, MetaRight,
  Space, Fn, ArrowLeft, ArrowUp, ArrowDown, ArrowRight }
impl Key { pub fn us_legend(self) -> Option<&'static str> } // "`","1".."0","-","=","Q"..,"[","]","\\",";","'",",",".","/" for the 47 character keys, None otherwise
// geometry.rs
pub struct UnitRect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }   // key units, y down
pub enum KeyKind { Character, Modifier(&'static str) }
pub struct KeySpec { pub key: Key, pub rect: UnitRect, pub kind: KeyKind }
pub struct Geometry { pub keys: Vec<KeySpec>, pub unit_width: f32, pub unit_height: f32 }
impl Geometry { pub fn macbook_ansi() -> Geometry; pub fn pc75_main_block() -> Geometry; pub fn character_keys(&self) -> Vec<Key>; }
```

- [ ] **Step 1: Install Rust.** `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y`, then in `rust/`: `rustup show` (installs the toolchain file's target). Expected: `cargo --version` prints, and `rustup target list --installed` includes `x86_64-pc-windows-msvc`.
- [ ] **Step 2: Write failing tests** in `geometry.rs` (`#[cfg(test)]`), for **both** geometries unless noted:
  - `has_47_character_keys`; `character_keys_unique`; `no_keys_overlap` (pairwise rect intersection area 0); `both_shift_keys_present`.
  - `macbook_rows_are_14_5_wide` (max x+w per row 0–4 == 14.5), `macbook_unit_size_is_14_5_by_5`, `macbook_matches_swift` (spot checks: Tab w 1.5, Caps w 1.75, Return x 12.75 w 1.75, left Shift w 2.25, right Shift x 12.25 w 2.25, ArrowUp h 0.5 at y 4, ArrowDown y 4.5, Space x 4.25 w 5).
  - `pc75_row_widths`: rows 0–2 right edge 15.0, row 3 right edge 14.0, row 4 right edge 12.0; `pc75_unit_size_is_15_by_5`; `pc75_widths` (Backspace 2, Tab 1.5, Backslash 1.5, CapsLock 1.75, Enter 2.25, ShiftLeft 2.25, ShiftRight 1.75, ControlLeft/MetaLeft/AltLeft 1.25, Space 6.25, AltRight 1, Fn 1); `pc75_has_no_arrows`; `pc75_labels` (Backspace→"Backspace", Tab→"Tab", CapsLock→"Caps Lock", Enter→"Enter", both Shifts→"Shift", ControlLeft→"Control", MetaLeft→"Super", AltLeft/AltRight→"Alt", Fn→"Fn", Space→"").
- [ ] **Step 3: Run** `cargo test -p tkv-core` → fails (missing items).
- [ ] **Step 4: Implement** `key.rs` and `geometry.rs`. MacBook: port `swift/Sources/ThaiKeyboardCore/KeyGeometry.swift` row by row (MetaLeft/MetaRight = command, AltLeft/AltRight = option). PC75 bottom row order: ControlLeft, MetaLeft, AltLeft, Space, AltRight, Fn.
- [ ] **Step 5: Run** `cargo test -p tkv-core` → PASS. Also `cargo check --target x86_64-pc-windows-msvc` → OK.
- [ ] **Step 6: Commit** `feat(rust): workspace, Key and both keyboard geometries`.

### Task 3: Labels, display mode, Thai marks

**Files:** Create `rust/crates/tkv-core/src/{labels.rs,thai_marks.rs}`

**Interfaces — Produces:**
```rust
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)] pub enum KeyState { Plain, Shift, Caps, CapsShift }
pub trait KeyTranslator { fn characters(&self, key: Key, state: KeyState) -> String; }
pub struct LabelTable { /* private */ pub caps_changes_output: bool }
impl LabelTable { pub fn new(t: &dyn KeyTranslator, keys: &[Key]) -> Self; pub fn label(&self, key: Key, state: KeyState) -> &str; }
#[derive(Copy, Clone, Debug, PartialEq, Eq)] pub enum DisplayMode { Thai(KeyState), CapsOutput(KeyState), HiddenForCaps }
pub fn display_mode(shift: bool, caps_lock: bool, caps_changes_output: bool, show_caps_output: bool) -> DisplayMode;
pub fn is_combining_mark(s: &str) -> bool; // thai_marks.rs
```

- [ ] **Step 1: Write failing tests**, ported one-to-one from `swift/Tests/ThaiKeyboardCoreTests/KeyLabelsTests.swift` and `ThaiMarksTests.swift` (same names in snake_case, same values, a `FakeTranslator` with a `HashMap<(Key, KeyState), String>`). Includes `control_characters_become_blank` (e.g. "\u{1b}" → "").
- [ ] **Step 2: Run** → fails. **Step 3: Implement** as the Swift (`blankIfControlOnly` = every scalar is in Unicode category Cc; use `char::is_control`). Mark ranges: U+0E31, U+0E33–U+0E3A, U+0E47–U+0E4E, single scalar only.
- [ ] **Step 4: Run** → PASS. **Step 5: Commit** `feat(rust): label table, display mode, Thai marks`.

### Task 4: Pressed keys and visibility

**Files:** Create `rust/crates/tkv-core/src/{pressed.rs,visibility.rs}`

**Interfaces — Produces:**
```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PressedKeys { /* keys: BTreeSet<Key>, shift: bool, caps_lock: bool */ }
impl PressedKeys { pub fn key_down(&mut self, k: Key); pub fn key_up(&mut self, k: Key);
  pub fn flags_changed(&mut self, shift: bool, caps_lock: bool); pub fn needs_reconcile(&self) -> bool;
  pub fn reconcile(&mut self, is_down: impl Fn(Key) -> bool); pub fn reset(&mut self);
  pub fn keys(&self) -> &BTreeSet<Key>; pub fn shift(&self) -> bool; pub fn caps_lock(&self) -> bool; }
#[derive(Clone, Debug, PartialEq, Eq)] pub struct Visibility { /* is_thai, user_hidden, user_shown */ }
impl Visibility { pub fn new(is_thai: bool) -> Self; pub fn input_source_changed(&mut self, is_thai: bool);
  pub fn user_hide(&mut self); pub fn user_show(&mut self); pub fn is_visible(&self, hidden_for_caps: bool) -> bool; }
```

- [ ] **Step 1: Write failing tests** ported one-to-one from `PressedKeysTests.swift` (7) and `VisibilityTests.swift` (10).
- [ ] **Step 2: Run** → fails. **Step 3: Implement** per the Swift doc comments. **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(rust): pressed keys and visibility rules`.

### Task 5: Rect and placement (y-down)

**Files:** Create `rust/crates/tkv-core/src/{rect.rs,placement.rs}`

**Interfaces — Produces:**
```rust
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rect { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }  // points, top-left origin
impl Rect { pub fn mid_x(&self)->f64; pub fn mid_y(&self)->f64; pub fn max_x(&self)->f64; pub fn max_y(&self)->f64; pub fn contains(&self, x: f64, y: f64)->bool; }
pub enum SnapTarget { Top, Bottom, Left, Right, TopLeft, TopRight, BottomLeft, BottomRight }
pub const MARGIN: f64 = 12.0; pub const MIN_WIDTH: f64 = 360.0;
pub fn default_frame(visible: Rect, aspect: f64) -> Rect;
pub fn snapped(frame: Rect, to: SnapTarget, visible: Rect) -> Rect;
pub fn resized_by_step(frame: Rect, step: i32, aspect: f64, visible: Rect) -> Rect;
pub fn resized_to_width(frame: Rect, width: f64, aspect: f64, visible: Rect) -> Rect;
pub fn clamped(frame: Rect, visible: Rect) -> Rect;
```

- [ ] **Step 1: Write failing tests** ported from `PlacementTests.swift` (11), converting expectations to y-down: "bottom" means `y = visible.max_y() - MARGIN - h`, "top" means `y = visible.y + MARGIN`. `default_frame` is bottom-centre: `y = visible.max_y() - MARGIN - h`. Name them as in Swift, snake_case (includes `clamp_shrinks_oversized_frame`).
- [ ] **Step 2: Run** → fails. **Step 3: Implement** (resize factor 1.1; dividing to shrink so steps round-trip). **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(rust): placement maths in top-left coordinates`.

### Task 6: Hotkeys and preferences

**Files:** Create `rust/crates/tkv-core/src/{hotkeys.rs,preferences.rs}`

**Interfaces — Produces:**
```rust
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HotkeyAction { SnapTop, SnapBottom, SnapLeft, SnapRight, SnapTopLeft, SnapTopRight, SnapBottomLeft, SnapBottomRight, Bigger, Smaller }
impl HotkeyAction { pub const ALL: [HotkeyAction; 10]; pub fn title(self) -> &'static str; } // titles exactly as Swift: "Snap to top", …, "Bigger", "Smaller"
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Modifiers { pub ctrl: bool, pub alt: bool, pub shift: bool, pub meta: bool } // alt = Option on Mac; meta = Command / Windows key
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HotkeyBinding { pub key: Key, pub modifiers: Modifiers }
pub fn default_hotkeys() -> BTreeMap<HotkeyAction, HotkeyBinding>; // ctrl+alt with ArrowUp/Down/Left/Right, U, I, J, K, Equal, Minus as Swift
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preferences { pub font_family: Option<String>, pub opacity: f64, pub frame: Option<Rect>,
  pub show_caps_output: bool, pub start_at_login: bool, pub hotkeys: BTreeMap<HotkeyAction, HotkeyBinding>, pub first_launch_done: bool }
impl Default for Preferences  // None, 0.9, None, false, true, default_hotkeys(), false
impl Preferences { pub fn load(path: &Path) -> Preferences; pub fn save(&self, path: &Path) -> std::io::Result<()>; pub fn set_opacity(&mut self, v: f64); }
```

- [ ] **Step 1: Write failing tests** (tempdir via `std::env::temp_dir()` + unique name): ported `defaults`, `round_trip` (save then load equal), `opacity_clamped` (0.0→0.2, 3→1.0, also clamped on load), `default_hotkeys_cover_every_action_once`; new `missing_file_reads_defaults`, `corrupt_file_reads_defaults` (file `{"opacity": "x"` truncated → `Preferences::default()`), `partial_file_keeps_valid_fields` (`{"opacity":0.5}` → opacity 0.5, rest default), `unknown_hotkey_action_ignored` (`{"hotkeys":{"bogus":…,"bigger":…}}` → bigger kept, other actions default), `empty_hotkeys_reads_defaults`, `save_is_atomic` (after save, no `*.tmp` left beside the file).
- [ ] **Step 2: Run** → fails.
- [ ] **Step 3: Implement.** `load` parses as `serde_json::Value` and reads each field independently, falling back to its default (this is what makes partial/corrupt files safe); hotkeys merge known actions over an empty map, and an empty result means defaults. `save` writes `settings.json.tmp` then `std::fs::rename`, creating the parent dir.
- [ ] **Step 4: Run** → PASS. **Step 5: Commit** `feat(rust): hotkeys and JSON preferences`.

### Task 7: Input source helpers and compatibility report

**Files:** Create `rust/crates/tkv-core/src/{input_source.rs,compatibility.rs}`

**Interfaces — Produces:**
```rust
#[derive(Clone, Debug, PartialEq, Eq)] pub struct InputSourceInfo { pub id: String, pub name: String, pub is_thai: bool }
pub fn is_thai_languages(languages: &[String]) -> bool;       // macOS: first entry "th" or "th-…"
pub fn is_thai_langid(langid: u16) -> bool;                   // Windows: (langid & 0x3ff) == 0x1e
pub fn thai_source_to_select(last_used: Option<&str>, enabled: &[InputSourceInfo]) -> Option<String>;
pub enum MacKeyboardType { Ansi, Iso, Jis, Unknown }
pub enum WinKeyboardFamily { Standard, Japanese, Korean }
pub enum PlatformStatus { Mac { keyboard: MacKeyboardType, input_monitoring: bool },
                          Windows { keyboard: WinKeyboardFamily, thai_installed: bool } }
pub struct CompatibilityReport { pub input_source: InputSourceInfo, pub platform: PlatformStatus,
  pub caps_changes_output: bool, pub failed_hotkeys: BTreeSet<HotkeyAction> }
impl CompatibilityReport { pub fn lines(&self) -> Vec<String>; pub fn action_items(&self) -> Vec<String>; }
pub const KEY_PRESSES_NOT_ALLOWED_LINE: &str = "Key presses: not allowed — grant Input Monitoring in System Settings";
pub const NO_THAI_INSTALLED_LINE: &str = "No Thai keyboard installed — add one in Settings → Time & language → Language & region";
```

- [ ] **Step 1: Write failing tests.** Port `CompatibilityTests.swift` (5) and the pure tests of `SystemLayoutTests.swift` (`is_thai`, `is_thai_checks_only_the_primary_language`, the four `thai_source_to_select_*`) with `PlatformStatus::Mac`. New Windows tests:
  - `windows_all_good_lines`: lines == ["Input source: Thai Kedmanee — counts as Thai", "Keyboard: drawn as a US (ANSI) 75% layout", "Key presses: watched (not in apps run as administrator)", "Caps Lock: no effect in this layout"]; action_items empty.
  - `windows_japanese_keyboard_is_action_item`: keyboard line "Keyboard: Japanese — drawn as a US (ANSI) 75% layout, may not match your keys" is in action_items (Korean likewise).
  - `windows_no_thai_installed_is_action_item`: `NO_THAI_INSTALLED_LINE` in both lines (after the input source line) and action_items.
  - `is_thai_langid_cases`: 0x041E → true, 0x0409 → false, 0x081E (any sublanguage) → true.
- [ ] **Step 2: Run** → fails. **Step 3: Implement**; Mac wording copied verbatim from `swift/Sources/ThaiKeyboardCore/Compatibility.swift`. **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(rust): input source helpers and compatibility report`.

### Task 8: Renderer fonts and plain text

**Files:**
- Create: `rust/crates/tkv-render/{Cargo.toml,src/lib.rs,src/font.rs,src/text.rs}`, `rust/crates/tkv-render/fonts/{NotoSansThai-Regular.ttf,NotoSans-Regular.ttf,NotoSans-Bold.ttf,OFL.txt}`

**Interfaces — Produces:**
```rust
pub struct FontFace { /* owned bytes + face index; parses with ttf-parser / rustybuzz on demand */ }
impl FontFace { pub fn from_bytes(data: Vec<u8>, index: u32) -> Option<FontFace>; pub fn from_file(path: &Path, index: u32) -> Option<FontFace>;
  pub fn has_glyphs_for(&self, text: &str) -> bool; pub fn family_name(&self) -> Option<String>; }
pub struct FontSet { pub thai: Option<FontFace>, pub system_thai: FontFace, pub latin: FontFace, pub latin_bold: FontFace }
impl FontSet { pub fn bundled() -> FontSet; /* Noto fonts via include_bytes!, thai = None */
  pub fn thai_for(&self, text: &str) -> &FontFace; } // preferred if it has every glyph, else system_thai (FontResolver rule)
pub fn draw_centred(pixmap: &mut tiny_skia::PixmapMut, text: &str, font: &FontFace, size: f32, rect: tiny_skia::Rect, color: tiny_skia::Color, transform: tiny_skia::Transform);
pub fn draw_line(pixmap: &mut tiny_skia::PixmapMut, text: &str, font: &FontFace, size: f32, top_left: (f32, f32), color: tiny_skia::Color, transform: tiny_skia::Transform);
```

- [ ] **Step 1: Fetch fonts.** Download `NotoSansThai-Regular.ttf`, `NotoSans-Regular.ttf`, `NotoSans-Bold.ttf` from `https://github.com/notofonts/notofonts.github.io/raw/main/fonts/<Family>/hinted/ttf/<file>` and the OFL text from the same repo. Check each with `file` → "TrueType Font data".
- [ ] **Step 2: Write failing tests:** `bundled_thai_has_ko_kai` (`has_glyphs_for("ก")`), `latin_lacks_thai` (Noto Sans `has_glyphs_for("ก")` false), `thai_for_falls_back` (FontSet with `thai = Some(latin)` → `thai_for("ก")` returns system_thai), `draw_centred_inks_inside_rect` (draw "ก" into a 100×100 pixmap, rect (20,20,60,60): some pixel inside the rect non-transparent, every pixel outside rect ±2 px transparent), `draw_line_top_touches` (draw "A" at top-left (10,10): no ink above y=10, ink within y∈[10,30]).
- [ ] **Step 3: Run** → fails.
- [ ] **Step 4: Implement.** Shape with `rustybuzz` (direction LTR, script from text), convert each glyph outline via `ttf_parser::OutlineBuilder` into a `tiny_skia::PathBuilder` scaled by `size / units_per_em` with y flipped, fill anti-aliased. `draw_centred` centres on typographic bounds: x = mid − advance/2; baseline y = mid_y + (ascent − descent)/2 (y-down equivalent of the Swift CTLine maths). `draw_line` puts the baseline at top + ascent.
- [ ] **Step 5: Run** → PASS. **Step 6: Commit** `feat(rust): renderer fonts and text drawing`.

### Task 9: Clean mark drawing

**Files:** Create `rust/crates/tkv-render/src/marks.rs`

**Interfaces — Produces:**
```rust
pub struct MarkGlyphs { pub glyphs: Vec<(u16 /*glyph id*/, f32 /*x*/, f32 /*y*/)> } // font units, relative
pub fn mark_glyphs(mark: &str, font: &FontFace) -> Option<MarkGlyphs>;
pub fn draw_mark_centred(pixmap: &mut tiny_skia::PixmapMut, mark: &str, fonts: &FontSet, preferred: &FontFace, size: f32, rect: tiny_skia::Rect, color: tiny_skia::Color, transform: tiny_skia::Transform) -> bool; // false = nothing drawn
```
`text.rs::draw_centred` is changed to route `is_combining_mark(text)` to `draw_mark_centred`.

- [ ] **Step 1: Write failing tests:**
  - `every_mark_has_glyphs_in_noto`: for each mark (U+0E31, U+0E33–U+0E3A, U+0E47–U+0E4E), `mark_glyphs` is `Some`, non-empty, and contains no glyph equal to the font's U+25CC glyph.
  - `no_base_glyph_kept`: the glyphs returned never include the glyph of อ (U+0E2D) or U+00A0.
  - `mark_in_latin_only_font_falls_back`: `draw_mark_centred` with preferred = Noto Sans (Latin) draws (returns true) using system_thai.
  - `mark_ink_centred`: draw ั in a 100×100 rect: ink bounding box centre within 1 px of (50,50).
  - macOS only (`#[cfg(target_os = "macos")]`), fonts loaded from `/System/Library/Fonts/Supplemental/Thonburi.ttc` index 0 and `/System/Library/Fonts/ThonburiUI.ttc` index 0, skipped with a printed note if missing: `thonburi_marks_have_no_key_glyphs` (no returned glyph's name ends in `.key`) and `thonburi_marks_have_no_dotted_circle`.
- [ ] **Step 2: Run** → fails.
- [ ] **Step 3: Implement** the design's five-step algorithm (port of `swift/Sources/ThaiKeyboard/GlyphDrawing.swift` `markGlyphs`/`shapedGlyphs`/`plainGlyph`): shape "อ"+mark, keep glyphs whose cluster ≥ byte length of "อ"; if none, shape "\u{00A0}"+mark likewise; drop the U+25CC glyph; swap `<name>.key` for `<name>` via `ttf_parser::Face::glyph_name` / `glyph_index_by_name`. Ink box = union of `glyph_bounding_box` at shaped positions; centre it on `rect`. Fallback order: preferred → `fonts.system_thai` → draw nothing.
- [ ] **Step 4: Run** → PASS on macOS (all) and `cargo check --target x86_64-pc-windows-msvc` OK.
- [ ] **Step 5: Commit** `feat(rust): draw Thai marks without dotted circles`.

### Task 10: Keyboard renderer

**Files:** Create `rust/crates/tkv-render/src/keyboard.rs`

**Interfaces — Consumes:** `Geometry`, `KeySpec`, `LabelTable`, `DisplayMode`, `Key::us_legend` (Tasks 2–3); `FontSet`, `draw_centred`, `draw_line` (Tasks 8–9).
**Produces:**
```rust
pub struct KeyboardState<'a> { pub geometry: &'a Geometry, pub labels: Option<&'a LabelTable>, pub mode: DisplayMode,
  pub pressed: &'a BTreeSet<Key>, pub shift_held: bool, pub show_close: bool }
pub fn design_size(g: &Geometry) -> (f32, f32);   // keyboard size + 18 overhang on width and height
pub fn aspect(g: &Geometry) -> f64;                // design width / height
pub fn close_button_rect(g: &Geometry, pixel_width: u32) -> tiny_skia::Rect; // in pixels, for hit testing
pub fn keyboard_rect(g: &Geometry, pixel_width: u32) -> tiny_skia::Rect;     // the opaque area; the rest is click-through
pub fn render(state: &KeyboardState, fonts: &FontSet, pixel_width: u32) -> tiny_skia::Pixmap; // height from aspect; premultiplied RGBA
```

- [ ] **Step 1: Write failing tests:**
  - `design_size_macbook`: keyboard width = 14.5·58 + 13.5·6 + 24 = 946, height = 5·58 + 4·6 + 24 = 338; design = (964, 356).
  - `design_size_pc75`: keyboard (15·58 + 14·6 + 24, 338) = (978, 338); design (996, 356).
  - `overhang_is_transparent`: pixel at (design_w − 2, design_h − 2)·scale is the panel colour, pixel at (design_w − 2, 2) is transparent when `show_close = false`.
  - `held_key_is_amber`: pressing `Key::Q` → the centre-bottom pixel of Q's key rect (avoid the label) is `#e8a23a`.
  - `shift_lights_both_shifts`: `shift_held` → both Shift key rects' corner pixels `#5a6cff`.
  - `hidden_for_caps_draws_no_centre_labels`: with `HiddenForCaps`, Q's centre area has no `#f2f2f2` pixels.
  - `caps_output_hides_matching_corner`: `CapsOutput(Caps)` with label "q" for Q → no `#7cc4ff` pixels in Q's top-left 20×20 design area.
  - `renders_at_min_width`: `render` at 360 px wide does not panic and returns height = round(360 / aspect).
  - `renders_multi_char_label`: a label "ab" renders ink in the key.
- [ ] **Step 2: Run** → fails.
- [ ] **Step 3: Implement.** Port `swift/Sources/ThaiKeyboard/KeyboardView.swift` `draw`/`drawKey`/`keyRect` to y-down: keyboard at (0, 18) to (board_w, 18 + board_h); key rect x = 12 + ux·64, y = 18 + 12 + uy·64, w = uw·64 − 6, h = uh·64 − 6. Thai label centred in the key rect minus its top 8. Corner letter via `draw_line` at (x + 6, y + 4) in `latin_bold` 14. Modifier labels in `latin` 12 centred. The × (when `show_close`): centred at (board_w + 9, 9), side 16: two diagonal strokes of `#aaaaaa`, width 2, length 0.65·16, drawn after a black 80% blurred copy (approximate the shadow by stroking the same lines in black at alpha 0.8, width 4 — no blur filter in tiny-skia).
- [ ] **Step 4: Run** → PASS. **Step 5: Commit** `feat(rust): keyboard renderer`.

### Task 11: Snapshot tool, fixture labels, checkpoint

**Files:**
- Create: `rust/tools/dump-mac-thai-layout.swift`, `rust/crates/tkv-render/fixtures/kedmanee-mac.json`, `rust/crates/tkv-snapshot/{Cargo.toml,src/main.rs}`, `rust/crates/tkv-render/tests/snapshots.rs`, `rust/crates/tkv-render/tests/approved/*.png`

**Interfaces — Produces:** `tkv-snapshot --geometry mac|pc75 --mode plain|shift|caps [--font <path>[#index]] [--pressed Q,ShiftLeft] [--close] --width <px> --out <png>`; `tkv_render::fixture::kedmanee() -> LabelTable` (test/snapshot only, doc comment says so).

- [ ] **Step 1: Dump the real layout.** `dump-mac-thai-layout.swift` (run with `swift rust/tools/dump-mac-thai-layout.swift > …json`): for the 47 character keys (Mac key codes, mapped to `Key` names), call `UCKeyTranslate` on `com.apple.keylayout.Thai` for the four states, as `swift/Sources/ThaiKeyboardCore/SystemLayout.swift` does, and print `{"Q": ["ๆ","๐","q","Q"], …}`. Check: Q plain "ๆ", Q shift "๐", Y plain U+0E31 (the values of Swift's `test_realThaiLayoutMatchesUsersMac`).
- [ ] **Step 2: Fixture loader** `fixture::kedmanee()` reads the JSON via `include_str!` into a `KeyTranslator`. Test `fixture_matches_mac_layout` asserts the three values above.
- [ ] **Step 3: Snapshot binary** wires args to `render` and writes PNG. Font arg sets `FontSet.thai`.
- [ ] **Step 4: Render the review set** (width 1200) into `rust/target/review/`: {mac, pc75} × {plain, shift (Shift held), caps (show caps output)} with bundled fonts; pc75 plain with `--font /System/Library/Fonts/Supplemental/Thonburi.ttc#0` and with `/System/Library/Fonts/Supplemental/SukhumvitSet.ttc#0`; pc75 plain with `--pressed Q --close`. Also render the Swift app for comparison: in `swift/`, `swift run ThaiKeyboard --preview-mode plain --snapshot ../rust/target/review/swift-plain.png`.
- [ ] **Step 5: Self-check** each PNG by viewing it: every mark key shows a bare mark (no dotted circle, box or base letter); proportions match `swift-plain.png`; pc75 rows match the design's widths with the ragged right edge. Fix and re-render until clean.
- [ ] **Step 6: CHECKPOINT — user review.** Show the user the review PNGs (mac vs swift side by side; pc75 in three fonts; held/close). Wait for approval or changes. Apply changes, re-render, repeat.
- [ ] **Step 7: Lock the approved images.** Copy the approved bundled-font PNGs (6 images: 2 geometries × 3 modes) to `tests/approved/`. `snapshots.rs` re-renders each and asserts ≤ 0.1% of pixels differ by > 2 in any channel. Run `cargo test` → PASS.
- [ ] **Step 8: Commit** `feat(rust): snapshot tool and approved keyboard images`.

---

## After this plan

Write Plan 2 (thin Mac layer, app wiring, Slint Settings, checkpoint 2) from the spec's Architecture, Event loop and Settings sections, using what the user said at this plan's checkpoint.
