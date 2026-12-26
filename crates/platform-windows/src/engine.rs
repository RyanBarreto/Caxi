//! The engine thread: everything that needs a Win32 message loop.
//!
//! ```text
//!   GUI thread ──Command──▶ ┌──────────────── engine thread ───────────────┐
//!   (egui)     ◀──Event───  │ hotkeys · tray · overlay · hooks · timers    │
//!                           │      │ spawns            │ spawns            │
//!                           │      ▼                   ▼                   │
//!                           │  scan / probe workers  activation worker     │
//!                           └──────────────────────────────────────────────┘
//! ```
//!
//! The GUI never blocks the hotkeys, and a slow application never blocks the
//! engine: UI Automation calls happen on worker threads whose results come
//! back as thread messages. The engine thread itself only does cheap work
//! (profile lookups, posting wheel messages, repainting the overlay).

use caxi_core::i18n::{tr, tr_args};
use caxi_core::{Language, Message};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use caxi_core::shell::{focus_left_menu, FollowUp, LiveRefresh, Settle};
use caxi_core::{
    dedupe_near, fingerprint, indicator_key, is_browser, Appearance, Config, Element, FocusKind,
    HintSet, Hotkey, IndicatorState, IndicatorTimer, MatchState, PauseReason, ProcessInfo, Rect,
    Resolved, ScrollAction, ScrollDelivery, ScrollSettings, Scroller, Settings, SiteInfo,
    SiteTracker, TypingGuard, TypingProtection,
};
use windows::core::HRESULT;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{IUIAutomation, IUIAutomationElement};
use windows::Win32::UI::Accessibility::{SKF_STICKYKEYSON, STICKYKEYS};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETSTICKYKEYS, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::capture::Captured;
use crate::capturehook::{self, CaptureHook, WM_APP_CAPTURED};
use crate::foreground::{ForegroundWatcher, TitleWatcher, WM_APP_FOREGROUND, WM_APP_TITLE};
use crate::gdi::work_area_at;
use crate::keyhook::{
    heartbeat, set_scroll_passthrough, update_scroll_bindings, KeyHook, WM_APP_HINT_CANCEL,
    WM_APP_HINT_KEY, WM_APP_SCROLL_KEY,
};
use crate::keymap::trigger;
use crate::keymap::{hint_char, modifier_flags, vk_code, VK_BACK, VK_ESCAPE};
use crate::layout;
use crate::overlay::Overlay;
use crate::process;
use crate::scrollmode::{post_wheel, Indicator, WheelInput};
use crate::singlekey::{self, Monitor, WM_APP_FOCUS_MOVED, WM_APP_SINGLE};
use crate::sitewatch::{SiteAnswer, SiteRequest, SiteWorker, WM_APP_SITE_DONE};
use crate::taskbar;
use crate::tray::{Tray, TrayAction};
use crate::uia::{self, ActivationMethod, Scanned, ScrollTarget, Source};
use caxi_core::single::{Trigger, SETTLE_MS};

const WM_APP_WAKE: u32 = WM_APP + 1;
const WM_APP_SCAN_DONE: u32 = WM_APP + 2;
const WM_APP_ACTIVATED: u32 = WM_APP + 3;
const WM_APP_PROBE_DONE: u32 = WM_APP + 4;

const TICK: u32 = 250; // ms
const SCROLL_TICK: u32 = 16; // ms
const SCAN_TIMEOUT: Duration = Duration::from_secs(10);
const IDLE_TIMEOUT: Duration = Duration::from_secs(20);
const FORCE_EXIT_AFTER: Duration = Duration::from_secs(3);
const PROBE_EVERY: Duration = Duration::from_millis(500);
const RETARGET_AFTER_IDLE: Duration = Duration::from_secs(2);
const PREVIEW_FOR: Duration = Duration::from_secs(4);
/// A probe still running after this long is abandoned and a new one may start.
const PROBE_ABANDON_AFTER: Duration = Duration::from_secs(5);
/// Labels reserved for the taskbar when it is included with a window scan.
const TASKBAR_RESERVE: usize = 60;
/// Programs remembered for "used recently"; in memory only.
const RECENT_APPS: usize = 20;

// ───────────────────────────── public API ─────────────────────────────

pub struct TrayIconImage {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Things the engine needs from the application that owns the GUI.
pub struct UiBridge {
    /// Wakes the GUI (e.g. `egui::Context::request_repaint`). Called after every event.
    pub notify: Arc<dyn Fn() + Send + Sync>,
    /// Called when `enabled` changes for any reason (GUI or tray) so it can be persisted.
    pub on_enabled_changed: Arc<dyn Fn(bool) + Send + Sync>,
    pub tray_on: TrayIconImage,
    pub tray_off: TrayIconImage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyKind {
    Hint,
    Taskbar,
    ScrollToggle,
}

impl HotkeyKind {
    const ALL: [HotkeyKind; 3] = [
        HotkeyKind::Hint,
        HotkeyKind::Taskbar,
        HotkeyKind::ScrollToggle,
    ];
    fn index(self) -> usize {
        self as usize
    }
    fn of(self, s: &Settings) -> Hotkey {
        match self {
            HotkeyKind::Hint => s.hint_hotkey,
            HotkeyKind::Taskbar => s.taskbar_hotkey,
            HotkeyKind::ScrollToggle => s.scroll_toggle_hotkey,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Command {
    SetEnabled(bool),
    /// Replaces the whole configuration (profiles, appearance, shortcuts…).
    ApplyConfig(Box<Config>),
    /// The interface language changed: rewrite the tray and the indicator.
    LanguageChanged,
    /// Temporarily release the hotkeys (while the GUI captures a new one).
    SuspendHotkeys,
    ResumeHotkeys,
    /// Shows sample labels on the real desktop for a few seconds.
    PreviewLabels(Box<Appearance>),
    /// Read, once, the address of the last browser that was in front.
    ReadCurrentSite,
    Quit,
}

/// The last window outside Caxi and the shell that the user worked in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContextInfo {
    pub app: String,
    pub app_profile: Option<String>,
    pub app_profile_id: Option<String>,
    pub site: Option<String>,
    pub site_profile: Option<String>,
    pub site_profile_id: Option<String>,
    /// Executables recently in front, newest first (never written to disk).
    pub recent: Vec<String>,
}

impl ContextInfo {
    /// Name of the profile in use; `None` means the global one.
    pub fn active_profile(&self) -> Option<&str> {
        self.site_profile.as_deref().or(self.app_profile.as_deref())
    }
}

#[derive(Debug, Clone)]
pub enum Event {
    /// A single-key shortcut is off because of the typing protection setting.
    HotkeyDisabled {
        kind: HotkeyKind,
    },
    /// A shortcut was pressed while the hotkeys were suspended for capture.
    Captured(Captured),
    /// The keyboard could not be watched for capture.
    CaptureUnavailable,
    HotkeyRegistered {
        kind: HotkeyKind,
        hotkey: Hotkey,
    },
    HotkeyFailed {
        kind: HotkeyKind,
        attempted: Hotkey,
        /// True if another application already owns this combination.
        in_use: bool,
        reason: Message,
        /// The hotkey that is still active for this function (the previous one), if any.
        active: Option<Hotkey>,
    },
    EnabledChanged(bool),
    TrayAvailable(bool),
    OpenSettings,
    QuitRequested,
    Activated {
        name: String,
        method: ActivationMethod,
    },
    ActivationFailed {
        name: String,
        reason: Message,
    },
    NothingFound,
    ScanFailed(Message),
    /// The matching profile turned Caxi off for this context.
    DisabledHere(Option<String>),
    Context(ContextInfo),
    ScrollMode(bool),
    /// Answer to [`Command::ReadCurrentSite`]: host and path, or why not.
    CurrentSite(Result<String, Message>),
}

pub struct EngineHandle {
    thread_id: u32,
    tx: Sender<Command>,
    events: Receiver<Event>,
    join: Option<JoinHandle<()>>,
}

impl EngineHandle {
    pub fn send(&self, cmd: Command) {
        let _ = self.tx.send(cmd);
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_APP_WAKE, WPARAM(0), LPARAM(0));
        }
    }

    pub fn try_recv(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// Stops the engine and waits for it (removes the tray icon, hooks and hotkeys).
    pub fn shutdown(mut self) {
        self.send(Command::Quit);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

pub fn spawn(config: Config, ui: UiBridge) -> Result<EngineHandle, String> {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (ev_tx, ev_rx) = mpsc::channel();
    let (ready_tx, ready_rx) = mpsc::channel();
    let join = thread::Builder::new()
        .name("caxi-engine".into())
        .spawn(move || run(config, ui, cmd_rx, ev_tx, ready_tx))
        .map_err(|e| e.to_string())?;
    let thread_id = ready_rx
        .recv_timeout(Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    Ok(EngineHandle {
        thread_id,
        tx: cmd_tx,
        events: ev_rx,
        join: Some(join),
    })
}

// ───────────────────────────── internals ─────────────────────────────

/// UI Automation objects are free-threaded COM objects living in the process-wide
/// MTA (the engine thread initialises it and keeps it alive), so moving them
/// between our worker threads is sound. windows-rs does not assert this itself.
struct SendBox<T>(T);
unsafe impl<T> Send for SendBox<T> {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScanKind {
    /// Foreground window (+ taskbar when enabled).
    Window,
    /// Taskbar and its flyouts only (+ the foreground window if it is a shell one).
    Taskbar,
}

#[derive(Clone, Copy)]
struct ScanRequest {
    kind: ScanKind,
    target: isize,
    include_taskbar: bool,
    need_site: bool,
    /// May reveal an auto-hidden taskbar (never for background refreshes).
    reveal: bool,
}

/// `wParam` of [`WM_APP_ACTIVATED`]: where the activated element lived.
const ORIGIN_OTHER: usize = 0;
const ORIGIN_TASKBAR: usize = 1;
const ORIGIN_SEARCH: usize = 2;

struct ScanOutput {
    request: ScanRequest,
    items: Vec<Scanned>,
    site: Option<SiteInfo>,
    /// Window that had the focus before an auto-hidden taskbar was revealed.
    revealed_from: Option<isize>,
}

type ScanResult = Result<ScanOutput, Message>;

struct HintSession {
    items: Vec<Scanned>,
    hints: HintSet,
    typed: String,
    overlay: Overlay,
    _hook: KeyHook,
    target: HWND,
    started: Instant,
    last_input: Instant,
    revealed_from: Option<isize>,
    /// What was scanned, so a live session can scan the same thing again.
    request: ScanRequest,
    appearance: Appearance,
    alphabet: String,
    /// Search flyout windows on screen when the session began. Non-empty makes
    /// this a *live* session: it follows the flyout (refresh, closing).
    surfaces: Vec<isize>,
    live: Option<LiveRefresh>,
    /// `scan_seq` of the background re-scan in flight, if any.
    refresh_seq: Option<u64>,
}

enum Phase {
    Idle,
    Scanning {
        seq: u64,
        started: Instant,
        /// The window of a plain window scan: leaving it cancels the scan.
        window: Option<isize>,
    },
    Hinting(Box<HintSession>),
}

enum ProbeKind {
    /// First look when scroll mode starts: site, default area, text focus.
    Initial { need_site: bool },
    /// Periodic text-field check, optionally re-aiming at the focused area.
    Poll { retarget: bool },
    /// The user asked to cycle through scrollable areas.
    Areas,
}

enum ProbeOutput {
    /// Early answer of the first probe: only what the keyboard focus is, so
    /// typing is protected before the slower site and area lookups finish.
    Focus(FocusKind),
    Context {
        site: Option<SiteInfo>,
        target: ScrollTarget,
    },
    Poll {
        focus: FocusKind,
        target: Option<ScrollTarget>,
    },
    Areas(Vec<ScrollTarget>),
}

struct Probe {
    session: u64,
    /// Which probe of the session sent this (an abandoned one is ignored).
    seq: u64,
    /// The last message of its probe: the probe is no longer in flight.
    done: bool,
    out: ProbeOutput,
}

/// Applies UIA `ScrollPattern` steps off the engine thread.
struct PatternWorker {
    tx: Sender<(SendBox<IUIAutomationElement>, i32, i32)>,
    join: Option<JoinHandle<()>>,
}

impl PatternWorker {
    fn new() -> Self {
        let (tx, rx) = mpsc::channel::<(SendBox<IUIAutomationElement>, i32, i32)>();
        let join = thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            while let Ok((el, mut dx, mut dy)) = rx.recv() {
                while let Ok((_, x, y)) = rx.try_recv() {
                    dx += x; // coalesce what piled up while the app was busy
                    dy += y;
                }
                uia::scroll_by_pattern(&el.0, dx, dy);
            }
            unsafe { CoUninitialize() };
        });
        Self {
            tx,
            join: Some(join),
        }
    }
}

impl Drop for PatternWorker {
    fn drop(&mut self) {
        // Closing the channel ends the loop; a stuck target must not hang shutdown.
        let (dead, _) = mpsc::channel();
        self.tx = dead;
        let _ = self.join.take();
    }
}

struct ScrollSession {
    id: u64,
    scroller: Scroller,
    settings: ScrollSettings,
    _hook: KeyHook,
    indicator: Option<Indicator>,
    hwnd: isize,
    area: Rect,
    element: Option<SendBox<IUIAutomationElement>>,
    areas: Vec<SendBox<ScrollTarget>>,
    area_idx: usize,
    wheel_input: WheelInput,
    pattern: Option<PatternWorker>,
    acc: [f32; 2],
    started: Instant,
    last_key: Instant,
    last_probe: Instant,
    probe_inflight: bool,
    /// Sequence number of the latest probe launched.
    probe_seq: u64,
    /// What is known about the focus; decides whether scroll keys pass through.
    guard: TypingGuard,
    /// When the focus last may have moved: older focus answers are void.
    moved_at: Option<Instant>,
    /// Why scroll keys currently pass through (`None` = they are consumed).
    paused: Option<PauseReason>,
    want_areas: bool,
    /// When the indicator is shown, fading and hidden.
    timer: IndicatorTimer,
    /// What the indicator currently says (text, dimmed).
    text: (String, bool),
    indicator_failed: bool,
    /// The window being scrolled belongs to the Search host.
    search_target: bool,
}

struct Slot {
    active: Option<(Hotkey, i32)>,
    /// The last combination that could not be registered (not retried until config changes).
    failed: Option<Hotkey>,
}

struct Fg {
    hwnd: isize,
    process: caxi_core::ProcessInfo,
    resolved: Resolved,
}

struct Engine {
    thread_id: u32,
    config: Config,
    ui: UiBridge,
    events: Sender<Event>,
    commands: Receiver<Command>,

    automation: Option<IUIAutomation>,
    scan_tx: Sender<(u64, SendBox<ScanResult>)>,
    scan_rx: Receiver<(u64, SendBox<ScanResult>)>,
    probe_tx: Sender<SendBox<Probe>>,
    probe_rx: Receiver<SendBox<Probe>>,
    scan_seq: u64,
    phase: Phase,
    scroll: Option<Box<ScrollSession>>,
    scroll_seq: u64,
    preview: Option<(Overlay, Instant)>,
    follow_up_at: Option<Instant>,
    follow_up_state: FollowUp,
    /// The scan in progress was started by a follow-up (not by a shortcut).
    scan_is_follow_up: bool,
    /// Main key of the shortcut that started the current scan (0 = none, e.g. a follow-up scan).
    trigger_vk: u32,

    fg: Fg,
    watcher: Option<ForegroundWatcher>,
    /// Follows the site of the browser in front (see [`SiteTracker`]).
    tracker: SiteTracker,
    clock: Instant,
    site_worker: Option<SiteWorker>,
    title_watch: Option<TitleWatcher>,
    site_timer: Option<usize>,
    /// Last context outside Caxi and the shell, for the "active profile" display.
    external: Option<(ProcessInfo, Option<SiteInfo>)>,
    last_browser: isize,
    recent: Vec<String>,
    published: ContextInfo,
    suspended: bool,
    slots: [Slot; 3],
    /// Watches for single-key shortcuts; only exists while it is needed.
    monitor: Option<Monitor>,
    /// What the monitor was last told to listen for.
    bound: Vec<(Trigger, usize)>,
    /// The "always active" choice the monitor was last told.
    bound_in_text: bool,
    /// Exists while the settings window waits for a shortcut.
    capture: Option<CaptureHook>,

    tray: Option<Tray>,
    timer: Option<usize>,
    scroll_timer: Option<usize>,
    /// One-shot / frame timer of the scroll indicator (auto-hide and fade-out).
    indicator_timer: Option<usize>,
    quit_deadline: Option<Instant>,
}

fn run(
    config: Config,
    ui: UiBridge,
    commands: Receiver<Command>,
    events: Sender<Event>,
    ready: Sender<u32>,
) {
    unsafe {
        // Keep the MTA alive for the whole life of the engine: UIA objects handed
        // to worker threads depend on it.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        // Force creation of this thread's message queue before announcing the id.
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
    }
    let thread_id = unsafe { GetCurrentThreadId() };
    let _ = ready.send(thread_id);

    let automation = match uia::create_automation() {
        Ok(a) => Some(a),
        Err(e) => {
            log::error!("could not create UI Automation client: {e}");
            None
        }
    };
    let (scan_tx, scan_rx) = mpsc::channel();
    let (probe_tx, probe_rx) = mpsc::channel();
    let global = config.global.clone();
    let mut eng = Engine {
        thread_id,
        fg: Fg {
            hwnd: 0,
            process: Default::default(),
            resolved: Resolved {
                settings: global,
                enabled: true,
                app_profile: None,
                site_profile: None,
            },
        },
        config,
        ui,
        events,
        commands,
        automation,
        scan_tx,
        scan_rx,
        probe_tx,
        probe_rx,
        scan_seq: 0,
        phase: Phase::Idle,
        scroll: None,
        scroll_seq: 0,
        preview: None,
        follow_up_at: None,
        follow_up_state: FollowUp::new(),
        scan_is_follow_up: false,
        trigger_vk: 0,
        watcher: None,
        tracker: SiteTracker::default(),
        clock: Instant::now(),
        site_worker: None,
        title_watch: None,
        site_timer: None,
        monitor: None,
        bound: Vec::new(),
        bound_in_text: false,
        capture: None,
        external: None,
        last_browser: 0,
        recent: Vec::new(),
        published: ContextInfo::default(),
        suspended: false,
        slots: [
            Slot {
                active: None,
                failed: None,
            },
            Slot {
                active: None,
                failed: None,
            },
            Slot {
                active: None,
                failed: None,
            },
        ],
        tray: None,
        timer: None,
        scroll_timer: None,
        indicator_timer: None,
        quit_deadline: None,
    };
    eng.start();

    let mut msg = MSG::default();
    'outer: loop {
        let r = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if r.0 <= 0 {
            break; // WM_QUIT or error
        }
        match msg.message {
            WM_HOTKEY => eng.on_hotkey_message(msg.wParam.0 as i32),
            WM_APP_WAKE => {
                if eng.drain_commands() {
                    break 'outer;
                }
            }
            WM_APP_SCAN_DONE => eng.on_scan_done(),
            WM_APP_ACTIVATED => eng.on_activated(msg.wParam.0),
            WM_APP_PROBE_DONE => eng.on_probe_done(),
            WM_APP_FOREGROUND => eng.on_foreground_changed(HWND(msg.wParam.0 as *mut _)),
            WM_APP_TITLE => eng.on_title_changed(),
            WM_APP_SITE_DONE => eng.on_site_answers(),
            WM_APP_HINT_KEY => eng.on_hint_key(msg.wParam.0 as u32),
            WM_APP_HINT_CANCEL => eng.end_session(),
            WM_APP_SINGLE => eng.on_single_key(msg.wParam.0, msg.lParam.0 != 0),
            WM_APP_FOCUS_MOVED => eng.on_focus_moved(),
            WM_APP_CAPTURED => {
                if let Some(c) = capturehook::take() {
                    eng.emit(Event::Captured(c));
                }
            }
            WM_APP_SCROLL_KEY => eng.on_scroll_key(msg.wParam.0, msg.lParam.0 != 0),
            WM_TIMER => {
                let id = Some(msg.wParam.0);
                if id == eng.scroll_timer {
                    eng.on_scroll_tick();
                } else if id == eng.site_timer {
                    eng.on_site_wake();
                } else if id == eng.indicator_timer {
                    eng.on_indicator_timer();
                } else if id == eng.timer && eng.on_tick() {
                    break 'outer;
                }
            }
            _ => unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            },
        }
        if eng.poll_tray() {
            break 'outer;
        }
    }

    let force_exit = eng.quit_deadline.is_some();
    eng.cleanup(); // drops hooks, tray icon, hotkeys
    drop(eng);
    unsafe { CoUninitialize() };
    if force_exit {
        // The GUI did not close in time after "Quit" from the tray.
        std::process::exit(0);
    }
}

/// Slot id of a shortcut handled by the single-key monitor.
const MONITORED: i32 = 0;

fn sticky_keys_on() -> bool {
    let mut keys = STICKYKEYS {
        cbSize: std::mem::size_of::<STICKYKEYS>() as u32,
        ..Default::default()
    };
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETSTICKYKEYS,
            keys.cbSize,
            Some(std::ptr::from_mut(&mut keys).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.is_ok() && keys.dwFlags.0 & SKF_STICKYKEYSON.0 != 0
}

fn point_of(r: &Rect) -> (i32, i32) {
    r.center()
}

impl Engine {
    fn emit(&self, e: Event) {
        let _ = self.events.send(e);
        (self.ui.notify)();
    }

    fn tooltip(&self) -> String {
        let key = if self.config.enabled {
            "tray.tooltip_on"
        } else {
            "tray.tooltip_off"
        };
        // Windows cuts tray tooltips at 127 characters.
        let profile: String = self.profile_name().chars().take(48).collect();
        let hotkey = self.config.global.hint_hotkey.label(layout::key_char);
        tr_args(key, &[("hotkey", &hotkey), ("profile", &profile)])
    }

    fn profile_name(&self) -> &str {
        self.published
            .active_profile()
            .unwrap_or_else(|| tr("common.global"))
    }

    fn retranslate(&mut self) {
        if let Some(t) = &self.tray {
            t.retranslate();
            t.set_profile(self.profile_name());
            t.set_state(self.config.enabled, &self.tooltip());
        }
        self.update_indicator();
    }

    fn start(&mut self) {
        self.site_worker = self
            .automation
            .clone()
            .map(|a| SiteWorker::new(a, self.thread_id));
        self.watcher = ForegroundWatcher::new(self.thread_id);
        let fg = unsafe { GetForegroundWindow() };
        self.refresh_fg(fg);
        self.sync_hotkeys();
        match Tray::new(
            &self.ui.tray_on,
            &self.ui.tray_off,
            self.config.enabled,
            &self.tooltip(),
        ) {
            Ok(t) => {
                self.tray = Some(t);
                self.emit(Event::TrayAvailable(true));
            }
            Err(e) => {
                log::error!("tray icon unavailable: {e}");
                self.emit(Event::TrayAvailable(false));
            }
        }
    }

    fn cleanup(&mut self) {
        self.end_session();
        self.end_scroll();
        self.preview = None;
        self.watcher = None;
        self.title_watch = None;
        for k in HotkeyKind::ALL {
            self.unregister(k);
        }
        self.monitor = None;
        self.capture = None;
        self.tray = None;
        for t in [
            self.timer.take(),
            self.scroll_timer.take(),
            self.indicator_timer.take(),
            self.site_timer.take(),
        ]
        .into_iter()
        .flatten()
        {
            unsafe {
                let _ = KillTimer(None, t);
            }
        }
    }

    // ───────── commands ─────────

    /// Returns true if the engine should stop.
    fn drain_commands(&mut self) -> bool {
        while let Ok(cmd) = self.commands.try_recv() {
            match cmd {
                Command::Quit => return true,
                Command::SetEnabled(b) => self.set_enabled(b),
                Command::ApplyConfig(c) => self.apply_config(*c),
                Command::LanguageChanged => self.retranslate(),
                Command::SuspendHotkeys => {
                    // The settings window is capturing a shortcut: no hook may
                    // be swallowing keys meanwhile.
                    self.end_session();
                    self.end_scroll();
                    self.suspended = true;
                    self.sync_hotkeys();
                    self.capture = None;
                    match CaptureHook::install() {
                        Ok(h) => self.capture = Some(h),
                        Err(e) => {
                            log::error!("shortcut capture unavailable: {e}");
                            self.emit(Event::CaptureUnavailable);
                        }
                    }
                }
                Command::ResumeHotkeys => {
                    self.capture = None;
                    self.suspended = false;
                    self.clear_failures();
                    self.sync_hotkeys();
                }
                Command::PreviewLabels(a) => self.show_preview(&a),
                Command::ReadCurrentSite => self.read_current_site(),
            }
        }
        false
    }

    fn apply_config(&mut self, mut c: Config) {
        // Enabled is owned by the tray/engine; never let a stale GUI copy flip it.
        c.enabled = self.config.enabled;
        self.config = c;
        self.clear_failures();
        self.watch_site();
        self.refresh_tray();
        self.context_changed();
        // New indicator options take effect at once (shown, hidden or re-timed).
        self.update_indicator();
    }

    fn set_enabled(&mut self, enabled: bool) {
        if self.config.enabled == enabled {
            self.emit(Event::EnabledChanged(enabled));
            return;
        }
        self.config.enabled = enabled;
        if !enabled {
            self.end_session();
            self.end_scroll();
        }
        // No browser is inspected while Caxi is off.
        self.watch_site();
        self.recompute_fg();
        self.sync_hotkeys();
        self.refresh_tray();
        (self.ui.on_enabled_changed)(enabled);
        self.emit(Event::EnabledChanged(enabled));
    }

    fn refresh_tray(&self) {
        if let Some(t) = &self.tray {
            t.set_state(self.config.enabled, &self.tooltip());
            t.set_profile(self.profile_name());
        }
    }

    // ───────── context (foreground app → profile) ─────────

    fn now_ms(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }

    fn refresh_fg(&mut self, hwnd: HWND) {
        self.fg.hwnd = hwnd.0 as isize;
        self.fg.process = process::info(hwnd);
        self.watch_site();
        self.recompute_fg();
    }

    fn recompute_fg(&mut self) {
        self.fg.resolved = self.config.resolve(&self.fg.process, self.tracker.site());
    }

    /// Starts or stops following the site of the window in front. Browsers are
    /// only looked at while an enabled site profile could use the answer.
    fn watch_site(&mut self) {
        let watch = self.config.enabled
            && self.config.has_site_profiles()
            && is_browser(&self.fg.process.exe);
        let same = self.tracker.window() == self.fg.hwnd && self.tracker.is_watching() == watch;
        let now = self.now_ms();
        self.tracker.focus(self.fg.hwnd, watch, now);
        if !same {
            self.title_watch = None; // unhook before hooking the next window
            if watch {
                self.title_watch = TitleWatcher::new(HWND(self.fg.hwnd as *mut _));
            }
        }
        self.arm_site_timer();
    }

    /// One one-shot timer drives debounce, periodic recheck and timeout.
    fn arm_site_timer(&mut self) {
        if let Some(id) = self.site_timer.take() {
            unsafe {
                let _ = KillTimer(None, id);
            }
        }
        if let Some(ms) = self.tracker.next_wake(self.now_ms()) {
            let id = unsafe { SetTimer(None, 0, (ms as u32).max(10), None) };
            if id != 0 {
                self.site_timer = Some(id);
            }
        }
    }

    fn on_title_changed(&mut self) {
        let now = self.now_ms();
        self.tracker.title_changed(now);
        self.arm_site_timer();
    }

    fn on_site_wake(&mut self) {
        let now = self.now_ms();
        let (ticket, lost) = self.tracker.poll(now);
        if let (Some(t), Some(w)) = (ticket, &self.site_worker) {
            w.send(SiteRequest::Track(t));
        }
        self.arm_site_timer();
        if lost {
            self.context_changed();
        }
    }

    fn on_site_answers(&mut self) {
        let answers: Vec<SiteAnswer> = match &self.site_worker {
            Some(w) => w.answers.try_iter().collect(),
            None => return,
        };
        for answer in answers {
            match answer {
                SiteAnswer::Track(ticket, site) => {
                    let now = self.now_ms();
                    if self.tracker.finish(ticket, site, now) {
                        self.context_changed();
                    }
                }
                SiteAnswer::Current(site) => self.emit(Event::CurrentSite(match site {
                    Some(s) if s.path == "/" => Ok(s.host),
                    Some(s) => Ok(format!("{}{}", s.host, s.path)),
                    None => Err(Message::new("site.unreadable")),
                })),
            }
        }
        self.arm_site_timer();
    }

    fn read_current_site(&mut self) {
        let browser = HWND(self.last_browser as *mut _);
        let alive = self.last_browser != 0
            && unsafe { IsWindow(browser) }.as_bool()
            && is_browser(&process::exe_name(browser));
        match &self.site_worker {
            Some(w) if alive => w.send(SiteRequest::Current(self.last_browser)),
            _ => self.emit(Event::CurrentSite(Err(Message::new("site.no_browser")))),
        }
    }

    /// Everything that depends on the active profile, after it may have changed.
    fn context_changed(&mut self) {
        self.recompute_fg();
        self.sync_hotkeys();
        self.publish_context();
        if self.scroll.is_none() {
            return;
        }
        if !self.fg.resolved.enabled {
            let who = self.published.active_profile().map(str::to_string);
            self.emit(Event::DisabledHere(who));
            self.end_scroll();
        } else if let Some(mut s) = self.scroll.take() {
            if self.fg.resolved.settings.scroll != s.settings {
                self.retune_scroll(&mut s, self.fg.resolved.settings.scroll.clone());
            }
            self.scroll = Some(s);
            self.update_indicator();
        }
    }

    /// Updates the "active profile" shown in the window and the tray. Caxi's
    /// own windows and the shell keep the last outside context on display.
    fn publish_context(&mut self) {
        let hwnd = HWND(self.fg.hwnd as *mut _);
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        let outside =
            !hwnd.is_invalid() && pid != std::process::id() && !taskbar::is_shell_window(hwnd);
        if outside {
            self.external = Some((self.fg.process.clone(), self.tracker.site().cloned()));
            if is_browser(&self.fg.process.exe) {
                self.last_browser = self.fg.hwnd;
            }
            caxi_core::apps::remember_recent(&mut self.recent, &self.fg.process.exe, RECENT_APPS);
        }
        let Some((process, site)) = &self.external else {
            return;
        };
        let info = self.context_info(process, site.as_ref());
        if info != self.published {
            self.published = info.clone();
            self.refresh_tray();
            self.emit(Event::Context(info));
        }
    }

    fn context_info(&self, process: &ProcessInfo, site: Option<&SiteInfo>) -> ContextInfo {
        let resolved = self.config.resolve(process, site);
        let profile = |i: Option<usize>| i.map(|i| &self.config.profiles[i]);
        let (app, web) = (
            profile(resolved.app_profile),
            profile(resolved.site_profile),
        );
        ContextInfo {
            app: process.exe.clone(),
            app_profile: app.map(|p| p.name.clone()),
            app_profile_id: app.map(|p| p.id.clone()),
            site: site.map(|s| s.host.clone()),
            site_profile: web.map(|p| p.name.clone()),
            site_profile_id: web.map(|p| p.id.clone()),
            recent: self.recent.clone(),
        }
    }

    fn on_foreground_changed(&mut self, hwnd: HWND) {
        // No window at all (everything minimised) is a context too: global.
        if hwnd.0 as isize == self.fg.hwnd {
            return;
        }
        // Labels still being collected for the window just left are stale.
        if let Phase::Scanning {
            window: Some(w), ..
        } = self.phase
        {
            if w != hwnd.0 as isize && !hwnd.is_invalid() && !taskbar::is_shell_window(hwnd) {
                self.scan_seq += 1;
                self.phase = Phase::Idle;
                self.stop_timer_if_idle();
            }
        }
        // Our own overlays never activate, so any change is a real one.
        self.refresh_fg(hwnd);
        if let Some(s) = &self.scroll {
            if s.settings.exit_on_focus_change && s.hwnd != self.fg.hwnd {
                self.end_scroll();
            }
        }
        self.context_changed();
    }

    // ───────── hotkeys ─────────

    fn clear_failures(&mut self) {
        for s in &mut self.slots {
            s.failed = None;
        }
    }

    fn slot_ids(kind: HotkeyKind) -> (i32, i32) {
        let base = kind.index() as i32 * 2 + 1;
        (base, base + 1)
    }

    fn kind_of_id(id: i32) -> Option<HotkeyKind> {
        HotkeyKind::ALL.get(((id - 1) / 2) as usize).copied()
    }

    /// Makes the OS registrations match what the current context wants.
    fn sync_hotkeys(&mut self) {
        let allowed = self.config.enabled && !self.suspended && self.fg.resolved.enabled;
        let wanted: Vec<Option<Hotkey>> = HotkeyKind::ALL
            .iter()
            .map(|k| allowed.then(|| k.of(&self.fg.resolved.settings)))
            .collect();
        let monitor_failed = self.sync_monitor();
        for (i, kind) in HotkeyKind::ALL.into_iter().enumerate() {
            // A combination can serve one function only.
            let dup = wanted[i]
                .is_some_and(|w| wanted[..i].iter().flatten().any(|other| other.overlaps(&w)));
            self.sync_slot(kind, wanted[i], dup, monitor_failed.as_deref());
        }
        self.bind_monitor();
    }

    /// Starts or stops the single-key monitor: it runs while a single-key
    /// shortcut is configured, and during scroll mode with typing protection
    /// (to learn about focus changes). Returns why it could not start.
    fn sync_monitor(&mut self) -> Option<String> {
        let shortcuts = self.config.enabled && !self.suspended && self.config.uses_single_keys();
        let scrolling = self
            .scroll
            .as_ref()
            .is_some_and(|s| s.settings.pass_through_in_text_fields);
        let mut failed = None;
        if !shortcuts && !scrolling {
            self.monitor = None;
            self.bound.clear();
        } else if self.monitor.is_none() {
            self.bound.clear();
            self.bound_in_text = false;
            match Monitor::start() {
                Ok(m) => self.monitor = Some(m),
                Err(e) => {
                    log::error!("keyboard monitor failed: {e}");
                    failed = Some(e.message());
                }
            }
        }
        if let Some(m) = &self.monitor {
            m.observe(scrolling);
        }
        failed
    }

    /// Tells the monitor which keys the current shortcuts are.
    fn bind_monitor(&mut self) {
        let Some(m) = &self.monitor else { return };
        let bindings: Vec<(Trigger, usize)> = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((trigger(&s.active?.0)?, i)))
            .collect();
        let in_text = self.fg.resolved.settings.typing_protection == TypingProtection::Always;
        if bindings != self.bound || in_text != self.bound_in_text {
            m.bind(&bindings, in_text);
            self.bound = bindings;
            self.bound_in_text = in_text;
        }
    }

    fn sync_slot(
        &mut self,
        kind: HotkeyKind,
        desired: Option<Hotkey>,
        duplicate: bool,
        monitor_failed: Option<&str>,
    ) {
        let i = kind.index();
        let Some(desired) = desired else {
            self.unregister(kind);
            return;
        };
        // The profile in force turned single-key shortcuts off.
        if desired.needs_typing_protection()
            && self.fg.resolved.settings.typing_protection == TypingProtection::Off
        {
            if desired == kind.of(&self.config.global) {
                self.emit(Event::HotkeyDisabled { kind });
            }
            self.unregister(kind);
            return;
        }
        if self.slots[i].active.map(|(h, _)| h) == Some(desired) {
            return;
        }
        if self.slots[i].failed == Some(desired) {
            return;
        }
        let global = kind.of(&self.config.global);
        let report = desired == global; // profile-specific problems are only logged
        let previous = self.slots[i].active.map(|(h, _)| h);
        if duplicate {
            self.slots[i].failed = Some(desired);
            log::warn!("{desired} is already used by another Caxi function");
            if report {
                self.emit(Event::HotkeyFailed {
                    kind,
                    attempted: desired,
                    in_use: false,
                    reason: Message::new("hotkey.used_by_caxi").arg("hotkey", desired),
                    active: previous,
                });
            }
            return;
        }
        // Single keys are never given to `RegisterHotKey`, which would take
        // them away from every text field.
        if desired.needs_typing_protection() {
            if self.monitor.is_some() {
                self.unregister(kind);
                self.slots[i].active = Some((desired, MONITORED));
                log::info!("single-key shortcut active ({kind:?}): {desired}");
                if report {
                    self.emit(Event::HotkeyRegistered {
                        kind,
                        hotkey: desired,
                    });
                }
            } else {
                self.slots[i].failed = Some(desired);
                if report {
                    let why = monitor_failed.map_or_else(
                        || Message::new("hotkey.hook_failed"),
                        |e| Message::raw(e.to_string()),
                    );
                    self.emit(Event::HotkeyFailed {
                        kind,
                        attempted: desired,
                        in_use: false,
                        reason: why,
                        active: previous,
                    });
                }
            }
            return;
        }
        // Register under the spare id first, so the old registration survives a failure.
        let (a, b) = Self::slot_ids(kind);
        let id = match self.slots[i].active {
            Some((_, cur)) if cur == a => b,
            _ => a,
        };
        let result = unsafe {
            RegisterHotKey(
                None,
                id,
                HOT_KEY_MODIFIERS(modifier_flags(&desired)),
                vk_code(desired.key),
            )
        };
        match result {
            Ok(()) => {
                self.unregister(kind);
                self.slots[i].active = Some((desired, id));
                log::info!("hotkey registered ({kind:?}): {desired}");
                if report {
                    self.emit(Event::HotkeyRegistered {
                        kind,
                        hotkey: desired,
                    });
                }
            }
            Err(e) => {
                self.slots[i].failed = Some(desired);
                let in_use = e.code() == HRESULT::from_win32(1409); // ERROR_HOTKEY_ALREADY_REGISTERED
                log::warn!("could not register {desired} ({kind:?}): {e}");
                if report {
                    self.emit(Event::HotkeyFailed {
                        kind,
                        attempted: desired,
                        in_use,
                        reason: Message::raw(e.message()),
                        active: previous,
                    });
                }
            }
        }
    }

    fn unregister(&mut self, kind: HotkeyKind) {
        if let Some((_, id)) = self.slots[kind.index()].active.take() {
            if id != MONITORED {
                unsafe {
                    let _ = UnregisterHotKey(None, id);
                }
            }
        }
    }

    fn on_hotkey_message(&mut self, id: i32) {
        let Some(kind) = Self::kind_of_id(id) else {
            return;
        };
        if self.slots[kind.index()].active.map(|(_, i)| i) != Some(id) {
            return;
        }
        self.run_shortcut(kind);
    }

    fn run_shortcut(&mut self, kind: HotkeyKind) {
        match kind {
            HotkeyKind::Hint => self.on_hint_hotkey(ScanKind::Window),
            HotkeyKind::Taskbar => self.on_hint_hotkey(ScanKind::Taskbar),
            HotkeyKind::ScrollToggle => self.on_scroll_toggle(),
        }
    }

    /// The monitor saw a single-key shortcut.
    fn on_single_key(&mut self, slot: usize, modifier: bool) {
        singlekey::ack();
        let Some(&kind) = HotkeyKind::ALL.get(slot) else {
            return;
        };
        // The bindings may have changed while the message was on its way.
        if self.slots[slot].active.map(|(_, id)| id) != Some(MONITORED) {
            return;
        }
        // With Sticky Keys a modifier press means "latch it for the next key".
        if modifier && sticky_keys_on() {
            return;
        }
        self.run_shortcut(kind);
    }

    /// The focus may have moved during scroll mode: stop taking keys until it
    /// is known where it went.
    fn on_focus_moved(&mut self) {
        let Some(mut s) = self.scroll.take() else {
            return;
        };
        if s.settings.pass_through_in_text_fields {
            s.moved_at = Some(Instant::now());
            s.guard.invalidate();
            self.sync_guard(&mut s);
        }
        self.scroll = Some(s);
        self.update_indicator();
    }

    // ───────── tray ─────────

    /// Returns true if the engine should stop.
    fn poll_tray(&mut self) -> bool {
        let actions = match &self.tray {
            Some(t) => t.poll(),
            None => return false,
        };
        for a in actions {
            match a {
                TrayAction::OpenSettings => self.emit(Event::OpenSettings),
                TrayAction::ToggleEnabled => {
                    let next = !self.config.enabled;
                    self.set_enabled(next);
                }
                TrayAction::Quit => {
                    self.emit(Event::QuitRequested);
                    // Safety net: if the GUI does not close the app, do it ourselves.
                    self.quit_deadline = Some(Instant::now() + FORCE_EXIT_AFTER);
                    self.ensure_timer();
                }
            }
        }
        false
    }

    // ───────── timers ─────────

    fn ensure_timer(&mut self) {
        if self.timer.is_none() {
            let id = unsafe { SetTimer(None, 0, TICK, None) };
            if id != 0 {
                self.timer = Some(id);
            }
        }
    }

    fn needs_slow_timer(&self) -> bool {
        !matches!(self.phase, Phase::Idle)
            || self.scroll.is_some()
            || self.preview.is_some()
            || self.follow_up_at.is_some()
            || self.quit_deadline.is_some()
    }

    fn stop_timer_if_idle(&mut self) {
        if !self.needs_slow_timer() {
            if let Some(id) = self.timer.take() {
                unsafe {
                    let _ = KillTimer(None, id);
                }
            }
        }
    }

    fn set_scroll_timer(&mut self, on: bool) {
        match (on, self.scroll_timer) {
            (true, None) => {
                let id = unsafe { SetTimer(None, 0, SCROLL_TICK, None) };
                if id != 0 {
                    self.scroll_timer = Some(id);
                }
            }
            (false, Some(id)) => {
                unsafe {
                    let _ = KillTimer(None, id);
                }
                self.scroll_timer = None;
            }
            _ => {}
        }
    }

    // ───────── hint mode ─────────

    fn on_hint_hotkey(&mut self, kind: ScanKind) {
        match self.phase {
            Phase::Hinting(_) => {
                self.end_session(); // pressing the hotkey again cancels
                return;
            }
            Phase::Scanning { .. } => return,
            Phase::Idle => {}
        }
        self.end_scroll();
        self.preview = None;
        let settings = &self.fg.resolved.settings;
        self.trigger_vk = vk_code(match kind {
            ScanKind::Window => settings.hint_hotkey.key,
            ScanKind::Taskbar => settings.taskbar_hotkey.key,
        });
        let include_taskbar = kind == ScanKind::Window && self.config.include_taskbar;
        self.start_scan(kind, include_taskbar, false);
    }

    fn start_scan(&mut self, kind: ScanKind, include_taskbar: bool, follow_up: bool) {
        if self.automation.is_none() {
            self.emit(Event::ScanFailed(Message::new("scan.no_automation")));
            return;
        }
        let mut target = unsafe { GetForegroundWindow() };
        // The Start menu belongs to the native keyboard navigation of Windows:
        // Caxi neither labels it nor takes its keys.
        if kind == ScanKind::Window && taskbar::is_start_menu(target) {
            log::debug!("the Start menu has the focus; Caxi stays out of it");
            return;
        }
        // The open Search flyout wins over whatever GetForegroundWindow says:
        // the focus can still be on the taskbar, on nothing, or even on
        // another process while the flyout is on screen.
        let surfaces = taskbar::snapshot().surfaces();
        if kind == ScanKind::Window {
            if let Some(first) = surfaces.first() {
                target = *first;
            }
        }
        if target.is_invalid() && kind == ScanKind::Window {
            return;
        }
        if !target.is_invalid() {
            self.refresh_fg(target);
        }
        if !self.fg.resolved.enabled {
            return;
        }
        let need_site = self.config.has_site_profiles() && is_browser(&self.fg.process.exe);
        let req = ScanRequest {
            kind,
            target: target.0 as isize,
            include_taskbar,
            need_site,
            reveal: true,
        };
        let Some(seq) = self.spawn_scan(req) else {
            return;
        };
        self.scan_is_follow_up = follow_up;
        self.phase = Phase::Scanning {
            seq,
            started: Instant::now(),
            window: (kind == ScanKind::Window && !follow_up).then_some(req.target),
        };
        self.ensure_timer();
    }

    /// Runs [`scan_job`] on a worker thread; the answer arrives as
    /// `WM_APP_SCAN_DONE` tagged with the returned sequence number.
    fn spawn_scan(&mut self, req: ScanRequest) -> Option<u64> {
        let automation = SendBox(self.automation.clone()?);
        self.scan_seq += 1;
        let seq = self.scan_seq;
        let tx = self.scan_tx.clone();
        let tid = self.thread_id;
        thread::spawn(move || {
            let automation = automation;
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let result = scan_job(&automation.0, &req);
            let _ = tx.send((seq, SendBox(result)));
            unsafe {
                let _ = PostThreadMessageW(tid, WM_APP_SCAN_DONE, WPARAM(0), LPARAM(0));
            }
        });
        Some(seq)
    }

    fn on_scan_done(&mut self) {
        while let Ok((seq, SendBox(result))) = self.scan_rx.try_recv() {
            // A background refresh of the labels over the Search flyout?
            if matches!(&self.phase, Phase::Hinting(s) if s.refresh_seq == Some(seq)) {
                self.on_refresh_done(result);
                continue;
            }
            let current = matches!(self.phase, Phase::Scanning { seq: s, .. } if s == seq);
            if !current {
                continue; // timed out or cancelled meanwhile
            }
            self.phase = Phase::Idle;
            match result {
                Err(e) => {
                    self.scan_is_follow_up = false;
                    let technical = e.render(Language::EN_US);
                    log::warn!("scan failed: {technical}");
                    self.emit(Event::ScanFailed(e));
                }
                Ok(_)
                    if self.scan_is_follow_up
                        && taskbar::is_start_menu(unsafe { GetForegroundWindow() }) =>
                {
                    // The item was the Start button and the menu is up: no labels,
                    // the native keyboard navigation of Windows takes over.
                    self.scan_is_follow_up = false;
                }
                Ok(out) => {
                    // The flyout a taskbar item opened can be on screen before its
                    // accessibility tree has any content: look again a few times
                    // instead of showing only the taskbar (or "nothing found").
                    let surface_items = out
                        .items
                        .iter()
                        .filter(|i| matches!(i.source, Source::Window | Source::Shell))
                        .count();
                    if self.scan_is_follow_up && self.follow_up_state.should_retry(surface_items) {
                        log::debug!(
                            "follow-up found {surface_items} item(s) in the flyout; trying again"
                        );
                        if let Some(h) = out.revealed_from {
                            taskbar::restore_foreground(HWND(h as *mut _));
                        }
                        self.schedule_follow_up();
                    } else {
                        self.scan_is_follow_up = false;
                        self.begin_hinting(out);
                    }
                }
            }
        }
        self.stop_timer_if_idle();
    }

    fn begin_hinting(&mut self, out: ScanOutput) {
        let ScanOutput {
            request,
            items,
            site,
            revealed_from,
        } = out;
        let give_back_focus = || {
            if let Some(h) = revealed_from {
                taskbar::restore_foreground(HWND(h as *mut _));
            }
        };

        // A fresh read of this window is the best knowledge there is.
        if request.need_site {
            let now = self.now_ms();
            self.tracker.observe(request.target, site, now);
        }
        self.context_changed();
        let resolved = self.fg.resolved.clone();
        if !resolved.enabled {
            let info = self.context_info(&self.fg.process, self.tracker.site());
            self.emit(Event::DisabledHere(
                info.active_profile().map(str::to_string),
            ));
            give_back_focus();
            return;
        }
        let settings = resolved.settings;

        // Several UIA nodes can share (almost) one rectangle; keep one hint per spot.
        let items = dedupe_items(items);
        if items.is_empty() {
            self.emit(Event::NothingFound);
            give_back_focus();
            return;
        }
        let hints = HintSet::new(&settings.alphabet, items.len());
        if hints.len() != items.len() {
            log::error!(
                "alphabet '{}' cannot label {} elements",
                settings.alphabet,
                items.len()
            );
            give_back_focus();
            return;
        }
        let overlay = match Overlay::show(labels_of(&items, &hints), &settings.appearance) {
            Ok(o) => o,
            Err(e) => {
                log::error!("overlay failed: {e}");
                give_back_focus();
                return;
            }
        };
        let hook = match KeyHook::install_hints(self.trigger_vk) {
            Ok(h) => h,
            Err(e) => {
                log::error!("keyboard hook failed: {e}");
                give_back_focus();
                return; // overlay dropped here
            }
        };
        let now = Instant::now();
        // A session over the Search flyout follows it while it is open.
        let surfaces: Vec<isize> = taskbar::search_surfaces()
            .into_iter()
            .map(|h| h.0 as isize)
            .collect();
        let live = (!surfaces.is_empty()).then(|| LiveRefresh::new(fingerprint_of(&items), 0));
        self.phase = Phase::Hinting(Box::new(HintSession {
            items,
            hints,
            typed: String::new(),
            overlay,
            _hook: hook,
            target: unsafe { GetForegroundWindow() },
            started: now,
            last_input: now,
            revealed_from,
            request,
            appearance: settings.appearance,
            alphabet: settings.alphabet,
            surfaces,
            live,
            refresh_seq: None,
        }));
        self.ensure_timer();
    }

    /// Re-reads the Search flyout in the background if it is time to (see [`LiveRefresh`]).
    fn maybe_refresh(&mut self) {
        let req = match &self.phase {
            Phase::Hinting(s) => {
                let now_ms = s.started.elapsed().as_millis() as u64;
                match &s.live {
                    Some(l) if l.due(now_ms, s.typed.is_empty()) => ScanRequest {
                        need_site: false,
                        reveal: false,
                        ..s.request
                    },
                    _ => return,
                }
            }
            _ => return,
        };
        let Some(seq) = self.spawn_scan(req) else {
            return;
        };
        if let Phase::Hinting(s) = &mut self.phase {
            let now_ms = s.started.elapsed().as_millis() as u64;
            s.refresh_seq = Some(seq);
            if let Some(l) = &mut s.live {
                l.started(now_ms);
            }
        }
    }

    /// A background re-scan finished: replace the labels only if the flyout
    /// content changed and the user has not started typing a label.
    fn on_refresh_done(&mut self, result: ScanResult) {
        let mut menu_closed = false;
        if let Phase::Hinting(s) = &mut self.phase {
            s.refresh_seq = None;
            let now_ms = s.started.elapsed().as_millis() as u64;
            if let Some(live) = s.live.as_mut() {
                let items = match result {
                    // Typing started meanwhile: labels must not move under the user.
                    Ok(out) if s.typed.is_empty() => dedupe_items(out.items),
                    _ => Vec::new(),
                };
                if items.is_empty() {
                    live.failed(now_ms);
                } else if live.finished(fingerprint_of(&items), now_ms) {
                    let fresh: Vec<isize> = taskbar::search_surfaces()
                        .into_iter()
                        .map(|h| h.0 as isize)
                        .collect();
                    let hints = HintSet::new(&s.alphabet, items.len());
                    if fresh.is_empty() {
                        menu_closed = true;
                    } else if hints.len() == items.len() {
                        match Overlay::show(labels_of(&items, &hints), &s.appearance) {
                            Ok(o) => {
                                log::debug!("search flyout changed: {} labels", items.len());
                                s.overlay = o; // the old overlay is dropped after the new one is up
                                s.items = items;
                                s.hints = hints;
                                s.surfaces = fresh;
                            }
                            Err(e) => log::warn!("could not refresh the labels: {e}"),
                        }
                    }
                }
            }
        }
        if menu_closed {
            self.end_session();
        }
    }

    fn end_session(&mut self) {
        // Dropping the session removes the overlay and the keyboard hook.
        let old = std::mem::replace(&mut self.phase, Phase::Idle);
        if let Phase::Hinting(s) = old {
            if let Some(h) = s.revealed_from {
                taskbar::restore_foreground(HWND(h as *mut _));
            }
        }
        self.stop_timer_if_idle();
    }

    fn on_hint_key(&mut self, vk: u32) {
        heartbeat();
        let Phase::Hinting(session) = &mut self.phase else {
            return;
        };
        session.last_input = Instant::now();
        if vk == VK_ESCAPE {
            self.end_session();
            return;
        }
        if vk == VK_BACK {
            session.typed.pop();
        } else if let Some(c) = hint_char(vk) {
            session.typed.push(c);
        } else {
            return;
        }
        match session.hints.matching(&session.typed) {
            MatchState::NoMatch => {
                session.typed.pop(); // ignore keys that lead nowhere
            }
            MatchState::Partial(visible) => session
                .overlay
                .set_progress(&session.typed.clone(), &visible),
            MatchState::Exact(index) => {
                self.finish(index);
            }
        }
    }

    /// The user completed a label: remove the overlay and hook first (so the
    /// keyboard is free again), then activate on a worker thread.
    /// Holding Shift while completing the label sends a right click instead.
    fn finish(&mut self, index: usize) {
        let Phase::Hinting(session) = std::mem::replace(&mut self.phase, Phase::Idle) else {
            return;
        };
        let HintSession {
            mut items,
            overlay,
            _hook,
            surfaces,
            ..
        } = *session;
        let context_menu = unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000 != 0 };
        drop(overlay);
        drop(_hook);
        self.stop_timer_if_idle();

        let item = items.swap_remove(index);
        drop(items);
        let taskbar_item = item.source == Source::Taskbar;
        let from_search = !surfaces.is_empty();
        let name = if item.info.name.is_empty() {
            format!("{:?}", item.info.role)
        } else {
            item.info.name.clone()
        };
        let synthetic = self.config.synthetic_click_fallback;
        let events = self.events.clone();
        let notify = self.ui.notify.clone();
        let tid = self.thread_id;
        let item = SendBox(item);
        thread::spawn(move || {
            let item = item;
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let event = match uia::activate(&item.0, synthetic, context_menu) {
                Ok(method) => {
                    // Privacy: the element's name (a file name, a message
                    // subject...) is never written to the log file.
                    log::info!("activated an element via {method}");
                    Event::Activated { name, method }
                }
                Err(reason) => {
                    let technical = reason.render(Language::EN_US);
                    log::warn!("could not activate an element: {technical}");
                    Event::ActivationFailed { name, reason }
                }
            };
            let ok = matches!(event, Event::Activated { .. });
            drop(item);
            let _ = events.send(event);
            notify();
            if ok {
                unsafe {
                    let origin = if context_menu {
                        ORIGIN_OTHER
                    } else if taskbar_item {
                        ORIGIN_TASKBAR
                    } else if from_search {
                        ORIGIN_SEARCH
                    } else {
                        ORIGIN_OTHER
                    };
                    let _ = PostThreadMessageW(tid, WM_APP_ACTIVATED, WPARAM(origin), LPARAM(0));
                }
            }
        });
    }

    fn on_activated(&mut self, origin: usize) {
        // Taskbar items open flyouts (hidden icons, quick settings, Search…);
        // items of the Search flyout can open further panes. In both cases the
        // user keeps navigating by keyboard without pressing a shortcut.
        if matches!(origin, ORIGIN_TASKBAR | ORIGIN_SEARCH) && self.config.taskbar_follow_up {
            self.follow_up_state = FollowUp::new();
            self.schedule_follow_up();
        }
    }

    /// Arms the next look at the shell flyouts, or gives up when the schedule is spent.
    fn schedule_follow_up(&mut self) {
        match self.follow_up_state.next_delay_ms() {
            Some(ms) => {
                self.follow_up_at = Some(Instant::now() + Duration::from_millis(ms));
                self.ensure_timer();
            }
            None => {
                self.follow_up_at = None;
                self.scan_is_follow_up = false;
            }
        }
    }

    /// After a taskbar item (or a Search item) opened a shell flyout (hidden
    /// icons, quick settings, calendar…), label that flyout without another
    /// shortcut. The flyout may be slow to appear and to fill its accessibility
    /// tree, so this looks again a few times (see [`FollowUp`]).
    ///
    /// When the item was the Start button, the Start menu takes the focus and
    /// the follow-up ends there: the user continues with the native keyboard
    /// navigation of Windows and Caxi does not interfere.
    fn follow_up(&mut self) {
        if !self.config.enabled {
            return;
        }
        if !matches!(self.phase, Phase::Idle) {
            return; // the user is already in hint mode: nothing to follow
        }
        let fg = unsafe { GetForegroundWindow() };
        if taskbar::is_start_menu(fg) {
            self.follow_up_at = None;
            self.scan_is_follow_up = false;
            return;
        }
        let flyout_open = !taskbar::search_surfaces().is_empty() || !taskbar::flyouts().is_empty();
        let fg_is_taskbar = !fg.is_invalid() && taskbar::is_taskbar_class(&process::class_name(fg));
        let fg_is_flyout = !fg.is_invalid() && !fg_is_taskbar && taskbar::is_shell_window(fg);
        if flyout_open || fg_is_flyout {
            self.trigger_vk = 0;
            self.start_scan(ScanKind::Taskbar, false, true);
            return;
        }
        // Nothing on screen yet. While the taskbar (or nothing) still has the
        // focus the flyout may simply be slow; if an ordinary window took the
        // focus, the item just switched applications and there is nothing to follow.
        if fg.is_invalid() || fg_is_taskbar {
            self.schedule_follow_up();
        }
    }

    // ───────── periodic checks ─────────

    /// Returns true if the engine should stop (forced quit).
    fn on_tick(&mut self) -> bool {
        heartbeat(); // tells the keyboard hook that this thread is alive
        if let Some(deadline) = self.quit_deadline {
            if Instant::now() >= deadline {
                return true;
            }
        }
        if let Some(at) = self.follow_up_at {
            if Instant::now() >= at {
                self.follow_up_at = None;
                self.follow_up();
            }
        }
        if let Some((_, since)) = &self.preview {
            if since.elapsed() > PREVIEW_FOR {
                self.preview = None;
            }
        }
        match &self.phase {
            Phase::Scanning { started, .. } if started.elapsed() > SCAN_TIMEOUT => {
                log::warn!("scan timed out; ignoring its result");
                self.scan_seq += 1; // invalidate the pending result
                self.phase = Phase::Idle;
                self.emit(Event::ScanFailed(Message::new("scan.timeout")));
            }
            Phase::Hinting(s) => {
                let live = s.live.is_some();
                let (moved, menu_closed) = if live {
                    // A live (Search) session follows the flyout, not the
                    // focus: pop-ups and the taskbar take the focus without the
                    // flyout closing, and the focus is briefly "nobody" while it
                    // opens or closes. A closed flyout stays alive but cloaked,
                    // so "closed" means no Search window is on screen at all.
                    let snap = taskbar::snapshot();
                    (
                        focus_left_menu(&snap.foreground, Some(s.target.0 as isize), &s.surfaces),
                        snap.surfaces().is_empty(),
                    )
                } else {
                    (unsafe { GetForegroundWindow() } != s.target, false)
                };
                if live {
                    // Search is re-asserted by the shell; keep the labels above.
                    s.overlay.raise();
                }
                // Safety nets: the hook swallows keys, so never stay active if the user
                // switched windows or walked away.
                if moved
                    || menu_closed
                    || s.last_input.elapsed() > IDLE_TIMEOUT
                    || s.started.elapsed() > Duration::from_secs(90)
                {
                    self.end_session();
                }
            }
            _ => {}
        }
        self.maybe_refresh();
        self.scroll_housekeeping();
        self.stop_timer_if_idle();
        false
    }

    // ───────── preview ─────────

    /// Sample labels on the real desktop, so the user sees real transparency.
    fn show_preview(&mut self, a: &Appearance) {
        if !matches!(self.phase, Phase::Idle) {
            return;
        }
        let fg = unsafe { GetForegroundWindow() };
        let mut wr = windows::Win32::Foundation::RECT::default();
        let _ = unsafe { GetWindowRect(fg, &mut wr) };
        let area = work_area_at((wr.left + wr.right) / 2, (wr.top + wr.bottom) / 2);
        let (cx, cy) = area.center();
        let samples = ["A", "S", "D", "FG", "HJ", "KL"];
        let items: Vec<(Rect, String)> = samples
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let col = (i % 3) as i32 - 1;
                let row = (i / 3) as i32;
                let x = cx + col * 160 - 30;
                let y = cy - 40 + row * 80;
                (Rect::new(x, y, x + 60, y + 30), (*t).to_string())
            })
            .collect();
        match Overlay::show(items, a) {
            Ok(o) => {
                self.preview = Some((o, Instant::now()));
                self.ensure_timer();
            }
            Err(e) => log::warn!("preview overlay failed: {e}"),
        }
    }

    // ───────── scroll mode ─────────

    fn on_scroll_toggle(&mut self) {
        if self.scroll.is_some() {
            self.end_scroll();
            return;
        }
        if matches!(self.phase, Phase::Hinting(_)) {
            self.end_session();
        }
        if matches!(self.phase, Phase::Scanning { .. }) {
            return;
        }
        self.preview = None;
        let fg = unsafe { GetForegroundWindow() };
        if fg.is_invalid() {
            return;
        }
        // Scroll mode swallows keys: never inside the Start menu, whose keyboard
        // navigation belongs to Windows.
        if taskbar::is_start_menu(fg) {
            log::debug!("the Start menu has the focus; scroll mode stays off");
            return;
        }
        self.refresh_fg(fg);
        if !self.fg.resolved.enabled {
            return;
        }
        let settings = self.fg.resolved.settings.scroll.clone();
        let bindings: Vec<(u32, ScrollAction)> = settings
            .keys
            .bindings()
            .into_iter()
            .map(|(k, a)| (vk_code(k), a))
            .collect();
        // With the text-field protection on, the hook starts in pass-through:
        // the keyboard focus is only learned asynchronously, and until then
        // Caxi must not take keys the user may be typing.
        let guard = TypingGuard::new(settings.pass_through_in_text_fields);
        let hook = match KeyHook::install_scroll(&bindings, guard.enabled()) {
            Ok(h) => h,
            Err(e) => {
                log::error!("scroll hook failed: {e}");
                return;
            }
        };
        let area = uia::window_area(fg);
        let search_target = taskbar::is_search_surface(fg);
        self.scroll_seq += 1;
        let now = Instant::now();
        let mut session = Box::new(ScrollSession {
            id: self.scroll_seq,
            scroller: Scroller::new(settings.clone()),
            pattern: (settings.delivery == ScrollDelivery::UiaPattern).then(PatternWorker::new),
            timer: IndicatorTimer::new(&settings),
            settings,
            _hook: hook,
            indicator: None, // created on first use, see `render_indicator`
            text: (String::new(), false),
            indicator_failed: false,
            search_target,
            hwnd: fg.0 as isize,
            area,
            element: None,
            areas: Vec::new(),
            area_idx: 0,
            wheel_input: WheelInput::default(),
            acc: [0.0; 2],
            started: now,
            last_key: now,
            last_probe: now,
            probe_inflight: false,
            probe_seq: 0,
            paused: guard.pause_reason(0),
            guard,
            moved_at: None,
            want_areas: false,
        });
        let need_site = self.config.has_site_profiles() && is_browser(&self.fg.process.exe);
        self.scroll_probe(&mut session, ProbeKind::Initial { need_site });
        self.scroll = Some(session);
        // Already running if a single-key shortcut is configured.
        self.sync_monitor();
        self.bind_monitor();
        self.update_indicator();
        self.ensure_timer();
        self.emit(Event::ScrollMode(true));
    }

    fn end_scroll(&mut self) {
        if let Some(mut s) = self.scroll.take() {
            s.scroller.release_all();
            s.wheel_input.restore();
            drop(s); // removes the hook, the indicator (at once, no fade) and the pattern worker
            self.set_scroll_timer(false);
            self.arm_indicator_timer(); // no session: kills the indicator timer
            self.sync_monitor(); // may no longer be needed
            self.emit(Event::ScrollMode(false));
            self.stop_timer_if_idle();
        }
    }

    fn scroll_probe(&self, s: &mut ScrollSession, kind: ProbeKind) {
        let Some(automation) = self.automation.clone() else {
            return;
        };
        // A probe that never answered (a hung application) is abandoned after a
        // while so that the focus can be checked again.
        if s.probe_inflight && s.last_probe.elapsed() < PROBE_ABANDON_AFTER {
            return;
        }
        s.probe_inflight = true;
        s.probe_seq += 1;
        s.last_probe = Instant::now();
        if !matches!(kind, ProbeKind::Areas) {
            let now_ms = s.started.elapsed().as_millis() as u64;
            s.guard.probe_started(now_ms);
        }
        let seq = s.probe_seq;
        let (tx, tid, session, hwnd) = (self.probe_tx.clone(), self.thread_id, s.id, s.hwnd);
        let automation = SendBox(automation);
        thread::spawn(move || {
            let automation = automation;
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let a = &automation.0;
            let h = HWND(hwnd as *mut _);
            let send = |done: bool, out: ProbeOutput| {
                let _ = tx.send(SendBox(Probe {
                    session,
                    seq,
                    done,
                    out,
                }));
                unsafe {
                    let _ = PostThreadMessageW(tid, WM_APP_PROBE_DONE, WPARAM(0), LPARAM(0));
                }
            };
            match kind {
                ProbeKind::Initial { need_site } => {
                    // The focus first and on its own: the site lookup can take
                    // a while and must not delay the typing protection.
                    send(false, ProbeOutput::Focus(uia::focus_kind(a)));
                    let site = need_site
                        .then(|| uia::read_address(a, h).and_then(|t| SiteInfo::from_address(&t)))
                        .flatten();
                    let target = uia::default_scroll_target(a, h);
                    send(true, ProbeOutput::Context { site, target });
                }
                ProbeKind::Poll { retarget } => {
                    let focus = uia::focus_kind(a);
                    let target = retarget.then(|| uia::default_scroll_target(a, h));
                    send(true, ProbeOutput::Poll { focus, target });
                }
                ProbeKind::Areas => send(true, ProbeOutput::Areas(uia::list_scroll_areas(a, h))),
            }
        });
    }

    fn on_probe_done(&mut self) {
        while let Ok(SendBox(probe)) = self.probe_rx.try_recv() {
            let Some(mut s) = self.scroll.take() else {
                continue;
            };
            // Another session, or a probe that was abandoned and replaced.
            if s.id != probe.session || s.probe_seq != probe.seq {
                self.scroll = Some(s);
                continue;
            }
            if probe.done {
                s.probe_inflight = false;
            }
            let mut found_site: Option<Option<SiteInfo>> = None;
            let now_ms = s.started.elapsed().as_millis() as u64;
            // A question asked before (or right as) the focus moved.
            let outdated = s
                .moved_at
                .is_some_and(|m| s.last_probe < m + Duration::from_millis(SETTLE_MS));
            match probe.out {
                ProbeOutput::Focus(focus) => {
                    if !outdated {
                        s.guard.probe_finished(focus, now_ms);
                    }
                    self.sync_guard(&mut s);
                }
                ProbeOutput::Context { site, target } => {
                    self.aim(&mut s, target);
                    found_site = Some(site);
                }
                ProbeOutput::Poll { focus, target } => {
                    if let Some(t) = target {
                        self.aim(&mut s, t);
                    }
                    if !outdated {
                        s.guard.probe_finished(focus, now_ms);
                    }
                    self.sync_guard(&mut s);
                }
                ProbeOutput::Areas(list) => {
                    s.areas = list.into_iter().map(SendBox).collect();
                    s.area_idx = 0;
                    if s.want_areas {
                        s.want_areas = false;
                        self.cycle_area(&mut s);
                    }
                }
            }
            let window = s.hwnd;
            self.scroll = Some(s);
            if let Some(site) = found_site {
                // A no-op unless this window's site is being followed.
                let now = self.now_ms();
                self.tracker.observe(window, site, now);
                self.context_changed();
            }
            self.update_indicator();
        }
    }

    fn aim(&self, s: &mut ScrollSession, t: ScrollTarget) {
        s.area = t.rect;
        s.element = t.element.map(SendBox);
    }

    /// Brings the keyboard hook in line with what the guard currently says.
    /// Runs on every answer and on every slow tick, so a stale or missing
    /// answer turns into pass-through without needing a new probe.
    fn sync_guard(&self, s: &mut ScrollSession) {
        let now_ms = s.started.elapsed().as_millis() as u64;
        let reason = s.guard.pause_reason(now_ms);
        let was_paused = s.paused.is_some();
        s.paused = reason;
        let pause = reason.is_some();
        if pause != was_paused {
            set_scroll_passthrough(pause);
            if pause {
                s.scroller.release_all();
                s.acc = [0.0; 2];
                s.wheel_input.restore(); // give the mouse pointer back
            }
        }
    }

    /// Applies new scroll settings to a running session: speeds and timers,
    /// the keys the hook listens to, and the typing protection.
    fn retune_scroll(&self, s: &mut ScrollSession, settings: ScrollSettings) {
        s.scroller.reconfigure(settings.clone());
        let now_ms = s.started.elapsed().as_millis() as u64;
        s.timer.reconfigure(&settings, now_ms);
        if settings.keys != s.settings.keys {
            let bindings: Vec<(u32, ScrollAction)> = settings
                .keys
                .bindings()
                .into_iter()
                .map(|(k, a)| (vk_code(k), a))
                .collect();
            update_scroll_bindings(&bindings);
        }
        if settings.delivery != s.settings.delivery {
            s.pattern = (settings.delivery == ScrollDelivery::UiaPattern).then(PatternWorker::new);
        }
        s.guard.set_enabled(settings.pass_through_in_text_fields);
        s.settings = settings;
        self.sync_guard(s);
    }

    fn cycle_area(&self, s: &mut ScrollSession) {
        if s.areas.is_empty() {
            return;
        }
        s.area_idx = (s.area_idx + 1) % s.areas.len();
        let t = &s.areas[s.area_idx].0;
        s.area = t.rect;
        s.element = t.element.clone().map(SendBox);
    }

    fn on_scroll_key(&mut self, code: usize, down: bool) {
        heartbeat();
        let Some(action) = ScrollAction::from_code(code) else {
            return;
        };
        let Some(mut s) = self.scroll.take() else {
            return;
        };
        // Auto-repeat of a key taken before the pause must not restart scrolling
        // while the user is in a text field.
        if down && s.paused.is_some() && !matches!(action, ScrollAction::Exit) {
            self.scroll = Some(s);
            return;
        }
        let now_ms = s.started.elapsed().as_millis() as u64;
        match action {
            ScrollAction::Exit if down => {
                self.scroll = Some(s);
                self.end_scroll();
                return;
            }
            ScrollAction::Speed(i) if down => {
                s.scroller.set_speed(i as usize);
                s.timer.restart(now_ms); // pressing a speed key asks to see the state
            }
            ScrollAction::NextArea if down => {
                s.timer.restart(now_ms);
                if s.areas.is_empty() {
                    s.want_areas = true;
                    self.scroll_probe(&mut s, ProbeKind::Areas);
                } else {
                    self.cycle_area(&mut s);
                }
            }
            ScrollAction::Down | ScrollAction::Up | ScrollAction::Left | ScrollAction::Right => {
                if down {
                    if s.last_key.elapsed() > RETARGET_AFTER_IDLE && !s.scroller.any_held() {
                        // The user may have clicked elsewhere meanwhile.
                        s.areas.clear();
                        self.scroll_probe(&mut s, ProbeKind::Poll { retarget: true });
                    }
                    s.scroller.key_down(action, now_ms);
                    s.last_key = Instant::now();
                } else {
                    s.scroller.key_up(action);
                    s.last_key = Instant::now();
                    if !s.scroller.any_held() {
                        s.acc = [0.0; 2];
                        s.wheel_input.restore();
                    }
                }
            }
            _ => {}
        }
        let held = s.scroller.any_held();
        self.scroll = Some(s);
        self.set_scroll_timer(held);
        self.update_indicator();
    }

    fn on_scroll_tick(&mut self) {
        heartbeat();
        let Some(s) = &mut self.scroll else {
            self.set_scroll_timer(false);
            return;
        };
        if !s.scroller.any_held() {
            self.set_scroll_timer(false);
            return;
        }
        let now_ms = s.started.elapsed().as_millis() as u64;
        let d = s.scroller.tick(now_ms);
        if d.is_zero() {
            return;
        }
        let point = point_of(&s.area);
        // The Search flyout draws with CoreWindow / XAML, which does not act on a
        // wheel message posted to its window: use real wheel input there.
        let delivery = match (s.settings.delivery, s.search_target) {
            (ScrollDelivery::WheelMessage, true) => ScrollDelivery::WheelInput,
            (d, _) => d,
        };
        match delivery {
            ScrollDelivery::WheelMessage => post_wheel(point, d.dx, d.dy),
            ScrollDelivery::WheelInput => s.wheel_input.send(point, d.dx, d.dy),
            ScrollDelivery::UiaPattern => match (&s.element, &s.pattern) {
                (Some(el), Some(w)) => {
                    s.acc[0] += d.dx as f32 / 120.0;
                    s.acc[1] += d.dy as f32 / 120.0;
                    let (sx, sy) = (s.acc[0].trunc() as i32, s.acc[1].trunc() as i32);
                    if sx != 0 || sy != 0 {
                        s.acc[0] -= sx as f32;
                        s.acc[1] -= sy as f32;
                        let _ = w.tx.send((SendBox(el.0.clone()), sx, sy));
                    }
                }
                // No scrollable element known: the wheel still works.
                _ => post_wheel(point, d.dx, d.dy),
            },
        }
    }

    /// Slow-tick work: text-field polling, focus checks.
    fn scroll_housekeeping(&mut self) {
        let Some(mut s) = self.scroll.take() else {
            return;
        };
        let fg = unsafe { GetForegroundWindow() };
        if s.settings.exit_on_focus_change && !fg.is_invalid() && fg.0 as isize != s.hwnd {
            self.scroll = Some(s);
            self.end_scroll();
            return;
        }
        let settle = Duration::from_millis(SETTLE_MS);
        let moved = s
            .moved_at
            .is_some_and(|m| m.elapsed() >= settle && s.last_probe < m + settle);
        if s.settings.pass_through_in_text_fields
            && (moved || s.last_probe.elapsed() >= PROBE_EVERY)
        {
            self.scroll_probe(&mut s, ProbeKind::Poll { retarget: false });
        }
        // A missing, hung or too old answer must turn into pass-through.
        self.sync_guard(&mut s);
        self.scroll = Some(s);
        self.update_indicator();
    }

    /// Recomputes what the indicator says and lets the timer decide whether it
    /// is shown. Called often (every key, every slow tick): only a *different*
    /// text or state restarts the countdown, so plain scrolling never does.
    fn update_indicator(&mut self) {
        let Some(s) = &mut self.scroll else { return };
        let area_note = if s.areas.len() > 1 {
            Some(((s.area_idx + 1).to_string(), s.areas.len().to_string()))
        } else {
            None
        };
        let mult = s.scroller.speed_multiplier();
        let name = tr(caxi_core::scroll::SPEED_NAME_KEYS[s.scroller.speed_index()]);
        let (text, dim) = if let Some(reason) = s.paused {
            let key = match reason {
                PauseReason::Typing => "indicator.paused_typing",
                PauseReason::Unidentified => "indicator.paused_unknown",
            };
            (tr(key).to_string(), true)
        } else {
            let multiplier = trim_float(mult);
            let mut args = vec![("speed", name), ("multiplier", multiplier.as_str())];
            let key = match &area_note {
                Some((index, total)) => {
                    args.extend([("index", index.as_str()), ("total", total.as_str())]);
                    "indicator.scrolling_area"
                }
                None => "indicator.scrolling",
            };
            (tr_args(key, &args), false)
        };
        let now_ms = s.started.elapsed().as_millis() as u64;
        let changed = s.timer.touch(indicator_key(&text, dim), now_ms);
        s.text = (text, dim);
        self.render_indicator(changed);
    }

    /// Puts the indicator on screen in the state the timer asks for.
    fn render_indicator(&mut self, redraw: bool) {
        if let Some(s) = &mut self.scroll {
            let now_ms = s.started.elapsed().as_millis() as u64;
            match s.timer.state(now_ms) {
                IndicatorState::Hidden => {
                    if let Some(i) = &mut s.indicator {
                        i.hide();
                    }
                }
                IndicatorState::Visible => {
                    if s.indicator.is_none() && !s.indicator_failed {
                        match Indicator::new(point_of(&s.area)) {
                            Ok(i) => s.indicator = Some(i),
                            Err(e) => {
                                log::warn!("scroll indicator failed: {e}");
                                s.indicator_failed = true;
                            }
                        }
                    }
                    if let Some(i) = &mut s.indicator {
                        if redraw || !i.is_opaque() {
                            i.show(&s.text.0, s.text.1);
                        }
                    }
                }
                IndicatorState::Fading(alpha) => {
                    if let Some(i) = &mut s.indicator {
                        if i.is_shown() {
                            i.set_opacity(alpha);
                        }
                    }
                }
            }
        }
        self.arm_indicator_timer();
    }

    /// Arms (or cancels) the single OS timer behind the indicator: a one-shot
    /// for the end of the display time, then one tick per frame while fading.
    /// Nothing is polled and nothing sleeps.
    fn arm_indicator_timer(&mut self) {
        let next = self.scroll.as_ref().and_then(|s| {
            s.timer
                .next_check_ms(s.started.elapsed().as_millis() as u64)
        });
        if let Some(id) = self.indicator_timer.take() {
            unsafe {
                let _ = KillTimer(None, id);
            }
        }
        if let Some(ms) = next {
            let id = unsafe { SetTimer(None, 0, (ms as u32).max(1), None) };
            if id != 0 {
                self.indicator_timer = Some(id);
            }
        }
    }

    fn on_indicator_timer(&mut self) {
        self.render_indicator(false);
    }
}

fn trim_float(v: f32) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', tr("format.decimal_separator"))
}

/// Keeps one element per spot (also near-identical rectangles), in scan order.
fn dedupe_items(items: Vec<Scanned>) -> Vec<Scanned> {
    let infos: Vec<Element> = items.iter().map(|s| s.info.clone()).collect();
    let keep = dedupe_near(&infos);
    let mut slots: Vec<Option<Scanned>> = items.into_iter().map(Some).collect();
    keep.into_iter().filter_map(|i| slots[i].take()).collect()
}

fn fingerprint_of(items: &[Scanned]) -> u64 {
    let infos: Vec<Element> = items.iter().map(|s| s.info.clone()).collect();
    fingerprint(&infos)
}

fn labels_of(items: &[Scanned], hints: &HintSet) -> Vec<(Rect, String)> {
    (0..items.len())
        .map(|i| (items[i].info.rect, hints.label(i).to_string()))
        .collect()
}

/// Runs on a worker thread: reads the site (browsers) and scans every source.
fn scan_job(automation: &IUIAutomation, req: &ScanRequest) -> ScanResult {
    let target = HWND(req.target as *mut _);
    let site = if req.need_site {
        uia::read_address(automation, target).and_then(|t| SiteInfo::from_address(&t))
    } else {
        None
    };
    let mut items: Vec<Scanned> = Vec::new();
    let mut revealed_from = None;
    let max = uia::MAX_ELEMENTS;

    match req.kind {
        ScanKind::Window => {
            let cap = if req.include_taskbar {
                max - TASKBAR_RESERVE
            } else {
                max
            };
            // Is the Search flyout open? Decided by what is on screen, not by
            // which window has the focus.
            let mut surfaces = taskbar::search_surfaces();
            if surfaces.is_empty() && taskbar::is_search_surface(target) {
                surfaces.push(target); // the focus window is a Search host window
            }
            if surfaces.is_empty() {
                let r = uia::scan(automation, target, Source::Window, cap)
                    .map_err(|e| Message::raw(e.to_string()))?;
                items = r;
            } else {
                // The flyout is built on demand: look again while it has hardly any content.
                let mut settle = Settle::new();
                loop {
                    items.clear();
                    scan_search_surfaces(automation, &surfaces, HWND::default(), cap, &mut items);
                    match (req.reveal, settle.next_delay_ms(items.len())) {
                        (true, Some(ms)) => {
                            thread::sleep(Duration::from_millis(ms));
                            let again = taskbar::search_surfaces();
                            if again.is_empty() {
                                break; // closed meanwhile
                            }
                            surfaces = again;
                        }
                        _ => break,
                    }
                }
            }
            if req.include_taskbar {
                let room = max.saturating_sub(items.len());
                scan_taskbars(automation, target, room, &mut items);
            }
        }
        ScanKind::Taskbar => {
            let bars = taskbar::taskbars();
            if bars.is_empty() {
                return Err(Message::new("scan.no_taskbar"));
            }
            // With the Search flyout open the taskbar is already on screen, and
            // the Win+T used to reveal it would only disturb the flyout.
            let surfaces = taskbar::search_surfaces();
            let search_open = !surfaces.is_empty();
            if req.reveal && !search_open {
                revealed_from = taskbar::reveal_if_hidden(bars[0]).map(|h| h.0 as isize);
            }
            // Flyouts (hidden icons, Search…) first: they cover the taskbar's neighbourhood.
            // Search is looked up by its windows, not by the focus: right after
            // the click on its button the focus is often still on the taskbar.
            let fg = unsafe { GetForegroundWindow() };
            let before = items.len();
            scan_search_surfaces(automation, &surfaces, HWND::default(), max / 2, &mut items);
            if !fg.is_invalid()
                && taskbar::is_shell_window(fg)
                && !taskbar::is_taskbar_class(&process::class_name(fg))
                && !taskbar::is_search_surface(fg)
            {
                let room = (max / 2).saturating_sub(items.len() - before);
                if let Ok(v) = uia::scan(automation, fg, Source::Shell, room) {
                    items.extend(v);
                }
            }
            scan_taskbars(automation, HWND::default(), max - items.len(), &mut items);
        }
    }
    Ok(ScanOutput {
        request: *req,
        items,
        site,
        revealed_from: revealed_from.filter(|_| req.kind == ScanKind::Taskbar),
    })
}

/// Appends the elements of the given Search flyout windows (except `skip`), at
/// most `room` in total.
fn scan_search_surfaces(
    automation: &IUIAutomation,
    surfaces: &[HWND],
    skip: HWND,
    room: usize,
    out: &mut Vec<Scanned>,
) {
    let mut left = room;
    for &w in surfaces {
        if left == 0 {
            break;
        }
        if w == skip {
            continue;
        }
        match uia::scan_surface(automation, w, left) {
            Ok(v) => {
                left = left.saturating_sub(v.len());
                out.extend(v);
            }
            Err(e) => log::debug!("search flyout scan failed: {e}"),
        }
    }
}

/// Appends the elements of every taskbar and taskbar flyout (except `skip`).
fn scan_taskbars(automation: &IUIAutomation, skip: HWND, room: usize, out: &mut Vec<Scanned>) {
    let mut windows = taskbar::taskbars();
    windows.extend(taskbar::flyouts());
    let mut left = room;
    for w in windows {
        if left == 0 {
            break;
        }
        if w == skip {
            continue;
        }
        match uia::scan(automation, w, Source::Taskbar, left) {
            Ok(v) => {
                left = left.saturating_sub(v.len());
                out.extend(v);
            }
            Err(e) => log::debug!("taskbar scan failed: {e}"),
        }
    }
}
