//! A fake platform for testing `App`: records what the app asks of it,
//! and lets a test set what the "system" reports.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;

use tkv_core::{InputSourceInfo, Key, KeyState, KeyTranslator, MacKeyboardType, PlatformStatus, Rect, ScreenInfo};
use tkv_platform::{
    AppShell, FontFile, Fonts, InputSources, KeyMonitor, LoginItem, OverlayWindow, Platform, Screens, SettingsLinks,
};

pub const THAI: &str = "th.kedmanee";
pub const THAI2: &str = "th.pattachote";
pub const ABC: &str = "abc";
pub const FALLBACK: &str = "th.builtin";

pub fn source(id: &str) -> InputSourceInfo {
    InputSourceInfo { id: id.into(), name: id.into(), is_thai: id.starts_with("th.") }
}

pub struct FakeState {
    pub current: InputSourceInfo,
    pub enabled: Vec<InputSourceInfo>,
    pub selected: Vec<String>,
    /// `select` succeeds (and becomes current) only for these.
    pub selectable: bool,
    pub down: BTreeSet<Key>,
    pub flags: (bool, bool),
    pub allowed: bool,
    pub started: bool,
    pub visible: bool,
    pub frame: Rect,
    pub aspect: f64,
    pub opacity: f64,
    pub scale: f64,
    pub presents: usize,
    pub last_present: (u32, u32),
    pub close_region: Option<Rect>,
    pub screens: Vec<ScreenInfo>,
    pub families: Vec<String>,
    pub family_files: HashMap<String, FontFile>,
    pub login_result: Result<(), String>,
    pub login_calls: Vec<bool>,
    pub opened_links: Vec<String>,
    pub activated: bool,
    pub background: bool,
    pub polls: usize,
    pub ticks: usize,
}

pub type Shared = Rc<RefCell<FakeState>>;

pub fn font_path(name: &str) -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../tkv-render/fonts")).join(name)
}

pub const MAIN: ScreenInfo = ScreenInfo {
    frame: Rect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 },
    visible: Rect { x: 0.0, y: 25.0, w: 1440.0, h: 875.0 },
};

impl Default for FakeState {
    fn default() -> Self {
        let mut family_files = HashMap::new();
        family_files.insert("Noto Sans Thai".to_string(), FontFile { path: font_path("NotoSansThai-Regular.ttf"), index: 0 });
        FakeState {
            current: source(ABC),
            enabled: vec![source(ABC), source(THAI), source(THAI2)],
            selected: vec![],
            selectable: true,
            down: BTreeSet::new(),
            flags: (false, false),
            allowed: true,
            started: false,
            visible: false,
            frame: Rect::new(0.0, 0.0, 600.0, 230.0),
            aspect: 0.0,
            opacity: 1.0,
            scale: 1.0,
            presents: 0,
            last_present: (0, 0),
            close_region: None,
            screens: vec![MAIN],
            families: vec!["Noto Sans Thai".into()],
            family_files,
            login_result: Ok(()),
            login_calls: vec![],
            opened_links: vec![],
            activated: false,
            background: false,
            polls: 0,
            ticks: 0,
        }
    }
}

/// Labels "<source>:<key>:<state>", so a test can tell which layout drew.
struct FakeTranslator(String);
impl KeyTranslator for FakeTranslator {
    fn characters(&self, key: Key, state: KeyState) -> String {
        format!("{}:{key:?}:{state:?}", self.0)
    }
}

struct Sources(Shared);
impl InputSources for Sources {
    fn current(&self) -> InputSourceInfo {
        self.0.borrow().current.clone()
    }
    fn enabled_thai(&self) -> Vec<InputSourceInfo> {
        self.0.borrow().enabled.iter().filter(|s| s.is_thai).cloned().collect()
    }
    fn select(&mut self, id: &str) -> bool {
        let mut s = self.0.borrow_mut();
        s.selected.push(id.into());
        if s.selectable {
            s.current = source(id);
        }
        s.selectable
    }
    fn translator(&self, id: &str) -> Option<Box<dyn KeyTranslator>> {
        Some(Box::new(FakeTranslator(id.into())))
    }
    fn current_translator(&self) -> Option<Box<dyn KeyTranslator>> {
        Some(Box::new(FakeTranslator(self.0.borrow().current.id.clone())))
    }
    fn fallback_thai_id(&self) -> Option<String> {
        Some(FALLBACK.into())
    }
    fn platform_status(&self, key_presses_allowed: bool) -> PlatformStatus {
        PlatformStatus::Mac { keyboard: MacKeyboardType::Ansi, input_monitoring: key_presses_allowed }
    }
    fn poll(&mut self) {
        self.0.borrow_mut().polls += 1;
    }
}

struct Keys(Shared);
impl KeyMonitor for Keys {
    fn start(&mut self) {
        self.0.borrow_mut().started = true;
    }
    fn tick(&mut self) {
        self.0.borrow_mut().ticks += 1;
    }
    fn key_presses_allowed(&self) -> bool {
        self.0.borrow().allowed
    }
    fn is_down(&self, key: Key) -> bool {
        self.0.borrow().down.contains(&key)
    }
    fn flags(&self) -> (bool, bool) {
        self.0.borrow().flags
    }
}

struct Overlay(Shared);
impl OverlayWindow for Overlay {
    fn set_visible(&mut self, visible: bool) {
        self.0.borrow_mut().visible = visible;
    }
    fn is_visible(&self) -> bool {
        self.0.borrow().visible
    }
    fn frame(&self) -> Rect {
        self.0.borrow().frame
    }
    fn set_frame(&mut self, frame: Rect) {
        self.0.borrow_mut().frame = frame;
    }
    fn set_aspect(&mut self, aspect: f64) {
        self.0.borrow_mut().aspect = aspect;
    }
    fn set_opacity(&mut self, opacity: f64) {
        self.0.borrow_mut().opacity = opacity;
    }
    fn scale(&self) -> f64 {
        self.0.borrow().scale
    }
    fn present(&mut self, rgba: &[u8], width: u32, height: u32) {
        assert_eq!(rgba.len(), (width * height * 4) as usize);
        let mut s = self.0.borrow_mut();
        s.presents += 1;
        s.last_present = (width, height);
    }
    fn set_close_region(&mut self, region: Rect) {
        self.0.borrow_mut().close_region = Some(region);
    }
}

struct FakeScreens(Shared);
impl Screens for FakeScreens {
    fn screens(&self) -> Vec<ScreenInfo> {
        self.0.borrow().screens.clone()
    }
}

struct FakeFonts(Shared);
impl Fonts for FakeFonts {
    fn thai_families(&self) -> Vec<String> {
        self.0.borrow().families.clone()
    }
    fn family_file(&self, family: &str) -> Option<FontFile> {
        self.0.borrow().family_files.get(family).cloned()
    }
    fn system_thai(&self) -> FontFile {
        FontFile { path: font_path("NotoSansThai-Regular.ttf"), index: 0 }
    }
}

struct Login(Shared);
impl LoginItem for Login {
    fn apply(&mut self, on: bool) -> Result<(), String> {
        let mut s = self.0.borrow_mut();
        s.login_calls.push(on);
        s.login_result.clone()
    }
}

struct Links(Shared);
impl SettingsLinks for Links {
    fn has_link(&self, action_item: &str) -> bool {
        action_item == tkv_core::compatibility::KEY_PRESSES_NOT_ALLOWED_LINE
    }
    fn open(&self, action_item: &str) {
        self.0.borrow_mut().opened_links.push(action_item.into());
    }
}

struct Shell(Shared);
impl AppShell for Shell {
    fn become_background_app(&self) {
        self.0.borrow_mut().background = true;
    }
    fn activate(&self) {
        self.0.borrow_mut().activated = true;
    }
}

pub fn fake_platform(state: FakeState) -> (Platform, Shared) {
    let shared = Rc::new(RefCell::new(state));
    let platform = Platform {
        sources: Box::new(Sources(shared.clone())),
        keys: Box::new(Keys(shared.clone())),
        overlay: Box::new(Overlay(shared.clone())),
        screens: Box::new(FakeScreens(shared.clone())),
        fonts: Box::new(FakeFonts(shared.clone())),
        login: Box::new(Login(shared.clone())),
        links: Box::new(Links(shared.clone())),
        shell: Box::new(Shell(shared.clone())),
    };
    (platform, shared)
}
