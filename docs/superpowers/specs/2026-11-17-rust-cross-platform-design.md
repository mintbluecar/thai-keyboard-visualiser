# Thai Keyboard Visualiser in Rust (Windows + macOS) — Design

Date: 2026-11-17
Status: approved 2026-11-17

## Intent

The user wants the Thai Keyboard Visualiser on their own Windows PC. They also want a single codebase that can keep growing, so the new version is written in Rust with a shared core and a thin layer per operating system, building for both Windows and macOS. The existing Swift macOS app is finished and is left untouched for now. The Rust macOS build exists so the shared parts can be run and checked on the user's Mac, and so it can replace the Swift app later if the user chooses.

The user has no Windows machine available while this is built. The Windows layer is therefore written and compile-checked on the Mac (and built and unit-tested on a GitHub Actions Windows runner), but first run by the user on their PC, who will fix what breaks. The design should push as much as possible into code that runs and is visibly checked on the Mac, and should list the Windows behaviours that are unverified.

## Behaviour reference

The behaviour is the Swift app's, as it stands today. The source of truth, in order:

1. `docs/superpowers/specs/2026-10-19-thai-keyboard-design.md` (goals, anti-goals, visual proportions).
2. The Swift code where it went further than the spec: `Sources/ThaiKeyboard/AppController.swift` (show/hide flow, switching to Thai on Show, reconcile timer, frame restore), `Sources/ThaiKeyboardCore/*` (pure rules), `Sources/ThaiKeyboard/GlyphDrawing.swift` (mark drawing), `Sources/ThaiKeyboard/KeyboardView.swift` (drawing, × button), `README.md` ("Using it", "Privacy").

Everything below is either "same as the Swift app" or a stated difference.

## Goals

1. Same features and behaviour as the Swift app, on Windows and macOS: shows when the active layout is Thai, hides otherwise; Thai character large and centred with the blue US letter top-left; Shift shows Shift characters and lights both Shift keys; held keys light up; Caps Lock hides the keyboard by default or shows what Caps Lock types (Settings toggle), read from the layout; Hide/× lasts until the input source changes; Show switches to the last-used Thai layout; global hotkeys for snapping and resizing; tray / menu-bar icon "ก" with Show/Hide, Settings…, Quit and action items; Settings window with font, opacity, size, Caps Lock option, start at login, hotkeys, compatibility check; starts at login by default; position, size, font, opacity and hotkeys remembered.
2. **Clean marks (hard requirement, unchanged):** vowel and tone marks drawn alone, with no dotted circle, box or ghost base letter, in any font the user picks.
3. **Read real behaviour, don't assume it (unchanged):** labels come from the active layout for plain, Shift, Caps and Caps+Shift; Shift and Caps state come from the system.
4. **Keyboard drawn per platform:**
   - **Windows:** the main block of the user's 75% US (ANSI) keyboard only. Five rows: `` ` ``–`=` + Backspace (2u); Tab (1.5u), Q–`]`, `\` (1.5u); Caps (1.75u), A–`'`, Enter (2.25u); left Shift (2.25u), Z–`/`, right Shift (2.75u, stretched to the edge); bottom row Ctrl, Windows, Alt (1.25u each), space (6.25u), Alt, Fn (1u each), then a MacBook-style arrow cluster: ← (1u), ↑ over ↓ (1u wide, half height each), → (1u). The block is a full 15×5 rectangle (the user's call at the first review render; their real board's arrow placement is not copied). No function row, Esc, Delete, Home, PgUp, PgDn or End. Fn is drawn but never lights (the keyboard handles it in hardware; Windows never sees it). Non-character keys are labelled as printed on the user's keycaps: Backspace, Tab, Caps Lock, Enter, Shift, Control, Windows, Alt, Fn (the Windows key is labelled "Windows", the user's call, not "Super" as on their keycap).
   - **macOS:** the MacBook ANSI keyboard exactly as the Swift app draws it (`MacBookANSI` in `KeyGeometry.swift`).
5. Shared code (logic, keyboard drawing including marks, Settings window, tray menu, hotkey handling, preferences) runs on the Mac, so it can be seen working there before Windows.

## Non-goals

- Changing the Swift app's code or behaviour. (It is moved into `swift/`, see Repository layout; its files change only where paths require.)
- Feature changes beyond what the Swift app does, except the stated Windows differences.
- Linux.
- Code signing on Windows (SmartScreen "More info → Run anyway" is acceptable for the user's own PC). Signing/notarising the Rust Mac build.
- An installer. A zipped `.exe` is enough.
- Windows on Arm (build x64 only; see Questions).

## Anti-goals (failure even if it works)

Same as the Swift spec, and they apply to both platforms:

- **Steals focus or interrupts typing.** The keyboard window must never take focus or keystrokes, including when it is clicked, dragged or resized.
- **Ugly mark rendering** (dotted circles, boxes).
- **Records or transmits keystrokes.** Key events are used only to light keys. Nothing logged, stored or sent. No crash reporting, no telemetry, no network access at all. The one exception is the opt-in diagnostics log (below), which the user approved and which never contains key presses.
- **Noticeable lag** between a key press and it lighting up.
- **Showing on the wrong layout.**

New for this design:

- **A Windows layer nobody can read.** Because it can't be run during development, Windows code must be small, commented with the Microsoft doc it relies on, and isolated behind the platform traits so the user can debug one piece at a time.

## Constraints

- No Windows machine. Windows code is checked by `cargo check`/`cargo clippy --target x86_64-pc-windows-msvc` on the Mac and by `cargo build` + `cargo test` on a GitHub Actions `windows-latest` runner. It is first run on the user's PC.
- Rust is not yet installed on the Mac; it gets installed via rustup (stable toolchain, plus the `x86_64-pc-windows-msvc` target for checking).
- User's Windows PC: x64 (assumed), US layout 75% keyboard, Windows 10/11. User's Mac: Apple silicon, macOS 26.
- Lives in this repo, which becomes a multi-project repo (see Repository layout, decided with the user 2026-11-17).
- The Rust Mac build must not clash with the Swift app: different bundle id (`local.thaikeyboard.rust`) and app name ("Thai Keyboard Visualiser.app"), its own preferences file. Running both at once shows two keyboards; that's the user's call, not handled.

## Approaches considered

1. **C# + WPF, Windows only (rejected).** Best Windows fit (`GlyphRun` draws unshaped glyphs, mature UI), but Windows-only, so it gives a second codebase rather than one, and none of it could run on the Mac.
2. **Swift on Windows reusing the Mac code (rejected).** Only the pure logic would carry over; no UI framework on Windows; can't be compiled for Windows from the Mac.
3. **Rust with shared core + per-OS layers (chosen by the user).** One codebase for both. Roughly half shared, half per OS. Costs a rebuild of the Mac behaviour (the Swift app is kept, so nothing working is lost). The shared half (drawing, marks, Settings, logic) runs on the Mac, which shrinks what reaches Windows untested.

Web-based options (Electron, Tauri) were ruled out: browsers insert dotted circles on lone marks, which is the problem Goal 2 exists to avoid.

## Repository layout (decided with the user, 2026-11-17)

The repo becomes multi-project. Folder names are Claude's call: named by language, since both projects build for macOS.

```
README.md            index: what the project is, which version to use on which OS, links to each
docs/superpowers/    shared design specs and plans (stay where they are)
swift/               the existing Swift macOS app, moved with `git mv` so history follows
  Package.swift  Sources/  Tests/  Resources/  scripts/build-app.sh
  README.md          the current README's install/build/usage content, paths adjusted
  docs/images/       the current screenshots (they show the Swift app)
rust/                the new cross-platform app (Cargo workspace, below)
  README.md
.github/workflows/
  release.yml        Swift release, unchanged trigger (`v*` tags), steps run in `swift/`
  rust.yml           new (see Build and release)
```

The move is its own first step and its own commit, before any Rust code: `git mv` only, then the minimum edits paths need (`release.yml` working directory, README links and `cd` instructions, the release notes' link to the install section, `.gitignore` patterns). Done when `swift build` and `swift test` pass in `swift/`, `swift/scripts/build-app.sh --no-install` produces the app, and every README link resolves. Anyone with an existing clone builds from `swift/` after pulling; the Swift README says so under Updating.

## Architecture

### Crates (Cargo workspace in `rust/`)

- **`tkv-core`** — pure logic, no OS dependencies, fully unit-tested on any machine. Ports of the Swift core: `Visibility`, `PressedKeys`, `LabelTable` / `KeyState` / `DisplayMode` / `display_mode`, `ThaiMarks`, `Placement`, `Preferences` (serde model + defaults + clamping), `Hotkeys` (actions, bindings, defaults), `CompatibilityReport` (line wording, per platform), and **`Geometry`**: the two keyboards as data (`macbook_ansi()`, `pc75_main_block()`), keyed by a platform-neutral `Key` enum (e.g. `Key::Q`, `Key::Backquote`, `Key::LeftShift`, `Key::Fn`). The Swift tests are ported alongside.
- **`tkv-render`** — draws the keyboard into an RGBA pixel buffer: panel, keys, Thai labels, blue corner letters, grey modifier labels, held-key colours, the × button. Cross-platform; given font *files* (path + face index) by the caller. Also renders the tray icon "ก" and the Settings font sample. Has a snapshot entry point (labels + mode + size → PNG) used by tests and the `--snapshot` flag.
- **`tkv-platform`** — the OS layer behind traits (below), with `mac` and `windows` modules selected by `cfg(target_os)`. Nothing else in the workspace uses OS APIs directly.
- **`tkv-app`** — the binary: wires core + render + platform + Settings UI; owns the app state (the Rust equivalent of `AppController`).

### Platform traits (in `tkv-platform`)

All callbacks are delivered on the main thread.

| Trait | Responsibility | macOS implementation | Windows implementation |
|---|---|---|---|
| `InputSources` | Current source (id, name, is-Thai); change notifications; list enabled Thai sources; select a source; a translator for a source | TIS (`TISCopyCurrentKeyboardLayoutInputSource`, `kTISNotifySelectedKeyboardInputSourceChanged`, `TISSelectInputSource`) — as Swift | Foreground window's layout: `GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow()))`. No global change event exists, so check on `EVENT_SYSTEM_FOREGROUND` (`SetWinEventHook`), after every key event, and on a 250 ms timer; notify only when it changes. Thai = primary language `LANG_THAI` (0x1E) of the HKL's low word. Enabled sources: `GetKeyboardLayoutList`. Select: `PostMessage(foreground, WM_INPUTLANGCHANGEREQUEST, 0, hkl)`. Name: the layout's display name (registry `Keyboard Layouts\<KLID>\Layout Text`, or the language name as fallback). |
| `KeyTranslator` | Characters for (`Key`, `KeyState`) in a given source | `UCKeyTranslate` per Mac key code — as Swift | `ToUnicodeEx(vk, scancode, state, buf, flags = 0x4, hkl)`; `state` has `VK_SHIFT` high bit for Shift and `VK_CAPITAL` low bit for Caps. Flag `0x4` keeps the keyboard's dead-key state unchanged (Windows 10 1607+). |
| `KeyMonitor` | Key down/up as `Key`, Shift/Caps changes, running/permission state, `is_down(Key)` and current Shift/Caps for reconciling | Listen-only `CGEventTap` on keyDown/keyUp/flagsChanged; `CGPreflightListenEventAccess`; `CGEventSource.keyState` — as Swift | `SetWindowsHookExW(WH_KEYBOARD_LL)` on the main thread; map scan code (+ extended flag) to `Key`. Always "permitted". Reconcile with `GetAsyncKeyState`; Caps with `GetKeyState(VK_CAPITAL) & 1`. Caps toggle state is not yet updated inside the hook callback, so re-read Shift/Caps on the next main-loop turn after the event, not inside the callback. The hook callback must return quickly (it only queues). Keys typed into apps running as administrator are not seen (UIPI); the reconcile timer clears anything left lit, like Secure Input on the Mac. |
| `OverlayWindow` | The keyboard window: show/hide, frame (in shared coordinates), opacity, present an RGBA buffer, drag to move, drag corner to resize at fixed aspect, report hover and clicks on the × region, never take focus | `NSPanel` with `.nonactivatingPanel`, borderless, floating level, all Spaces + full-screen auxiliary, `movableByWindowBackground`, `contentAspectRatio`; buffer shown as the content layer's `contents` (CGImage) — same window behaviour as Swift's `KeyboardPanel` | Layered popup window: `WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW`, `WS_POPUP`; buffer presented with `UpdateLayeredWindow` (premultiplied BGRA, per-pixel alpha, opacity via `BLENDFUNCTION.SourceConstantAlpha`); move via `WM_NCHITTEST → HTCAPTION`, resize via `HTBOTTOMRIGHT` etc. with aspect enforced in `WM_SIZING`; `WM_MOUSEACTIVATE → MA_NOACTIVATE`; transparent margin passes clicks through (`HTTRANSPARENT`). Per-monitor DPI aware (v2, in the manifest). |
| `Screens` | Visible work area of each screen, the screen containing a point, change notifications | `NSScreen.visibleFrame`, `didChangeScreenParametersNotification` | `EnumDisplayMonitors` + `GetMonitorInfo().rcWork`; `WM_DISPLAYCHANGE` / `WM_DPICHANGED` |
| `Fonts` | Installed families that can draw Thai (have U+0E01); a family's font file; the system Thai font's file | CoreText: same query as Swift's `thaiCapableFamilies`; file via `kCTFontURLAttribute`; system Thai via `CTFontCreateForString` cascade for "ก" | `fontdb` system scan filtered by cmap containing U+0E01; system Thai = "Leelawadee UI", else "Tahoma" |
| `LoginItem` | Start at login on/off | `SMAppService.mainApp` (needs the `.app` bundle) | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value pointing at the exe's current path |
| `SettingsLinks` | Open the OS page to fix a compatibility item | Input Monitoring pane URL (as Swift) | `ms-settings:regionlanguage` for "no Thai keyboard installed" |

Global hotkeys and the tray icon use cross-platform crates (`global-hotkey`, `tray-icon` + `muda`), which wrap Carbon `RegisterEventHotKey` / `NSStatusItem` on macOS and `RegisterHotKey` / `Shell_NotifyIcon` on Windows. A hotkey that fails to register is reported, as in Swift.

### Coordinates

`tkv-core` uses one convention: screen points, origin top-left, y down. `Placement` is ported with "top" meaning smaller y. The Mac layer flips to and from AppKit's bottom-left coordinates; the Windows layer converts between points and physical pixels with the monitor's DPI scale.

### Event loop and UI

- The Settings window is built with **Slint** (royalty-free licence for desktop apps; attribution in the About line of Settings). Slint's event loop runs on the main thread and is the app's main loop; `run_event_loop_until_quit` keeps it running with no window open. The keyboard window, tray, hotkeys, event tap/hook and timers all live on that same main thread: on Windows they share its message pump, on macOS its `NSApplication` run loop. Work from other threads (none expected) goes through `slint::invoke_from_event_loop`.
- Mac: activation policy "accessory" (no Dock icon), like `LSUIElement`. Settings is the only window allowed to activate the app, as in Swift.
- Settings contents and order as Swift's `SettingsView`: Font (System Thai + Thai-capable families, with a sample drawn by `tkv-render` so marks are clean), Opacity slider (20–100%), Size slider (25–100% of screen width), "Show what Caps Lock types" toggle, Start at login toggle (with inline error), Hotkeys (one recorder per action, "In use by another app — choose another" when registration failed, Reset to defaults), Compatibility check lines.
- Hotkey recorder: requires at least one of Ctrl / Alt / Windows key on Windows (Ctrl / Option / Command on Mac); Esc cancels. Recording happens inside the Settings window's own key events, not the global hook.

### Drawing the marks (`tkv-render`)

Port Swift's `GlyphDrawing` algorithm, not a simpler one. A font's cmap glyph for a mark can't be trusted (Apple's Thai fonts map marks to glyphs with a dotted circle drawn in). So:

1. Shape `อ` (U+0E2D) + mark with `rustybuzz`; keep only glyphs whose cluster falls in the mark. If none (the font fused them into one ligature), shape U+00A0 + mark instead.
2. Drop any glyph equal to the font's U+25CC dotted circle glyph.
3. If a kept glyph's name ends in `.key`, use the glyph named without the suffix if it exists (`ttf-parser` glyph names).
4. Rasterise the kept glyphs at their shaped positions (`swash`), take the union of their ink bounds, and centre that on the key.
5. If the chosen font yields nothing, try the system Thai font; if that fails too, draw nothing.

All other labels are shaped with `rustybuzz` and drawn centred on their typographic bounds, as Swift does with `CTLine`. Font choice per label follows `FontResolver`: the preferred family if installed and it has glyphs for every scalar, else the system Thai font. Proportions, colours and the × button follow the Swift spec and `KeyboardView.swift` (58 pt key, 6 gap, 12 padding, radii 8/14, Thai 28 pt nudged 8 down, corner letter 14 pt bold blue `#7cc4ff` inset 6/4, held amber `#e8a23a`, held Shift `#5a6cff`, × in an 18 pt overhang top-right, shown on hover, hidden 0.6 s after the pointer leaves).

### Labels when no Thai layout is active or installed

- Show while another layout is active draws the most recent Thai labels seen this session (as Swift).
- If none seen yet: Mac uses the built-in Thai layout (as Swift). Windows uses the first enabled Thai layout from `GetKeyboardLayoutList`; if no Thai layout is installed, character keys show only the blue US letters and the compatibility check says "No Thai keyboard installed — add one in Settings → Time & language → Language & region", with an action item that opens that page.

### Compatibility check on Windows

Same lines and wording style as Swift, with these differences:

- **Keyboard:** Windows can't tell ANSI from ISO (`GetKeyboardType` only distinguishes families such as Japanese/Korean). The line states "Keyboard: drawn as a US (ANSI) 75% layout" and only becomes an action item when `GetKeyboardType` reports Japanese or Korean.
- **Key presses:** always allowed; the line reads "Key presses: watched (not in apps run as administrator)". Never an action item.
- No Input Monitoring item.

### Preferences

JSON file in the OS config directory (`dirs::config_dir()/Thai Keyboard Visualiser/settings.json`). Same fields, defaults and clamping as Swift's `Preferences`. A missing or corrupt file reads as defaults; writes are atomic (write temp + rename). The saved frame is in shared coordinates. First launch applies start-at-login (default on), as Swift.

### Default hotkeys

Same keys as Swift with the platform's modifiers: Ctrl+Option (Mac) / Ctrl+Alt (Windows) + ← → ↑ ↓ (edges), U I J K (corners), = − (bigger/smaller). On some Windows PCs graphics drivers own Ctrl+Alt+arrows; registration then fails and Settings shows it, as designed.

### Preview flags

Port Swift's `--preview-mode plain|shift|caps`, `--font`, `--open-settings`, `--snapshot <png>`. Add `--geometry mac|pc75` so the Windows keyboard can be rendered and inspected on the Mac. For snapshot of a geometry whose OS isn't the current one, labels come from a test fixture table (Kedmanee), clearly labelled as a fixture; the running app never uses a hardcoded table.

### Diagnostics log (approved by the user, 2026-11-17)

Opt-in only, via a `--diagnose` command-line flag; off by default and never turned on by anything else. Writes a plain-text log to `<config dir>/Thai Keyboard Visualiser/diagnose.log` (overwritten each run) recording what the app sees about its environment: the active layout (HKL / source id, name, is-Thai) and each change of it, the foreground window's thread and process name, whether the key hook / event tap started or stopped, each hotkey registration result, screens and DPI scale, the chosen font files, start-at-login result, and errors from OS calls. It **never** records which keys were pressed, key codes, characters, or anything typed: the key monitor has no access to the logger. A unit test asserts the `KeyMonitor` path has no logging calls (a type-level separation is preferred: the logger is not passed to it). Every Windows module logs its key decisions so the user can debug one piece at a time; `rust/WINDOWS-CHECKLIST.md` says which log lines to look for.

## Order of work (decided with the user, 2026-11-17)

No Windows machine is available at any point during this build; all review happens on the Mac.

0. **Move the Swift app into `swift/`** (see Repository layout).
1. **Shared core** (`tkv-core`) with ported tests.
2. **Rendering** (`tkv-render`) for both geometries, with snapshots. **Checkpoint:** the user reviews snapshot PNGs of the MacBook keyboard and the Windows 75% keyboard (plain, Shift, Caps), marks in two fonts.
3. **Thin Mac layer**: only enough to run the app on the Mac and see the shared parts live (overlay window, input source, translator, key monitor, fonts, tray, hotkeys, Settings). **Checkpoint:** the user reviews the Settings window and the live keyboard on the Mac.
4. **Windows layer**, compile-checked on the Mac and built/tested on CI, plus the Windows checklist and diagnostics log. First `rust-v*` release with the zipped exe. **Checkpoint:** the user downloads it to try on their PC when they choose.
5. **Mac parity** with the Swift app (login item, `.app` bundle script, compatibility items, side-by-side comparison).

## Testing and verification

- `tkv-core`: unit tests ported from `Tests/ThaiKeyboardCoreTests`, plus geometry tests for `pc75_main_block` (row widths sum correctly, no overlaps, every character key present once).
- `tkv-render`: snapshot tests to PNG for both geometries and all modes, compared against images the user approved at the step-2 checkpoint and committed in the repo. Snapshot tests render with a font committed under `rust/` (an open-licence Thai font, e.g. Noto Sans Thai) so results are identical on every machine and runner (Claude's call); a mark test that asserts no pixels are drawn where a dotted circle would be is not practical, so marks are checked visually from snapshots in at least two fonts (system Thai and one other), as the Swift spec requires.
- `tkv-platform` on Windows: `cargo clippy --target x86_64-pc-windows-msvc` on the Mac; CI builds and runs tests on `windows-latest`. Pure helpers in the Windows module (scan code ↔ `Key` mapping, HKL → language, Thai detection) are unit-tested and run in CI.
- Mac: the Rust app is run on the user's Mac and checked against the Swift app side by side (one at a time).
- **Windows checklist for the user**, committed as `rust/WINDOWS-CHECKLIST.md`: each unverified behaviour, how to check it, and which module/function to look at if it fails. At minimum: layout detection (incl. Windows Terminal and console windows), Caps state after toggling, keyboard window never taking focus when clicked/dragged/resized, per-pixel transparency, DPI on a scaled display, tray icon visible (may need dragging out of the overflow), hotkeys, start at login, labels in Thai Kedmanee and Pattachote.

## Build and release

- `rust/scripts/build-mac-app.sh`: builds and assembles `Thai Keyboard Visualiser.app` (Info.plist with `LSUIElement`, bundle id `local.thaikeyboard.rust`), signs with the same identity mechanism as `scripts/build-app.sh`.
- Windows: `cargo build --release` produces `thai-keyboard-visualiser.exe` with an embedded manifest (per-monitor DPI v2, Common Controls 6) and icon.
- New workflow `.github/workflows/rust.yml`: on push/PR touching `rust/`, run tests on macOS and Windows runners. On a `rust-v*` tag, build the Windows exe, zip it, and attach it to a GitHub Release. Existing `release.yml` keeps its `v*` trigger and only gains `working-directory: swift`. Note: GitHub's "latest release" will be whichever was published last, so the root README links each project's releases by tag pattern rather than "latest".
- `rust/README.md`: how to download and run on Windows (including SmartScreen), build from source, and the Windows checklist link.

## Left to the builder

- Exact crate versions (latest stable at build time), Slint UI layout details, internal module structure.
- The `Key` enum's full list and the mapping tables (Mac key codes, Windows scan codes).
- How the main-loop timers (input-source poll, reconcile at 0.25 s) are implemented on top of Slint's loop.
- Tray icon image sizes and drawing details.

## Assumptions

- The Windows PC is x64, not Arm (Claude's call; an Arm build target can be added later).
