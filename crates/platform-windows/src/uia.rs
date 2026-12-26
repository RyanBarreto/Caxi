//! Element discovery, activation, site and scroll-area detection through
//! Microsoft UI Automation (UIA).
//!
//! Scanning and activation both run on worker threads (see `engine.rs`),
//! because UIA calls are cross-process and can block for as long as the
//! target application takes to answer.

use caxi_core::Message;
use std::fmt;

use std::time::{Duration, Instant};

use caxi_core::shell::Settle;
use caxi_core::{
    classify_focus, classify_single_focus, Element, FocusControl, FocusDetails, FocusKind, Rect,
    Role, Writability,
};
use windows::core::VARIANT;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::{BOOL, LPARAM, TRUE};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetCursorPos, GetSystemMetrics, GetWindowRect, IsWindowVisible, SetCursorPos,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

/// Upper bound on hints per scan (all sources together); keeps labels short and painting fast.
pub const MAX_ELEMENTS: usize = 300;

/// An element must have at least this share of its area inside the window to get a hint.
const MIN_VISIBLE_PERCENT: i64 = 40;

/// Which accessibility patterns an element advertised during the scan.
#[derive(Debug, Clone, Copy, Default)]
pub struct Capabilities {
    pub invoke: bool,
    pub toggle: bool,
    pub selection_item: bool,
    pub expand_collapse: bool,
    pub legacy_default_action: bool,
    pub focusable: bool,
}

impl Capabilities {
    fn any_action(&self) -> bool {
        self.invoke || self.toggle || self.selection_item || self.expand_collapse
    }
}

/// Where a scanned element lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Window,
    Taskbar,
    /// Search and other shell flyouts (their XAML elements often
    /// expose few accessibility patterns, so activation is more forgiving).
    Shell,
}

/// An element found by a scan: the live UIA object plus plain data about it.
pub struct Scanned {
    pub element: IUIAutomationElement,
    pub info: Element,
    pub caps: Capabilities,
    pub source: Source,
}

/// How an element was activated. The first three are accessibility patterns
/// (the app itself performs the action); `Focus` only moves keyboard focus;
/// `SyntheticClick` is a real mouse click sent as a last resort.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationMethod {
    Invoke,
    Toggle,
    Select,
    ExpandCollapse,
    LegacyDefaultAction,
    Focus,
    SyntheticClick,
}

impl ActivationMethod {
    /// How the method is shown to the user. The accessibility pattern names
    /// are technical identifiers and are not translated.
    pub fn message(self) -> Message {
        match self {
            ActivationMethod::Focus => Message::new("activation.focus_only"),
            ActivationMethod::SyntheticClick => Message::new("activation.synthetic_click"),
            other => Message::raw(other.to_string()),
        }
    }
}

/// The technical (English) name, for the log.
impl fmt::Display for ActivationMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ActivationMethod::Invoke => "Invoke",
            ActivationMethod::Toggle => "Toggle",
            ActivationMethod::Select => "SelectionItem",
            ActivationMethod::ExpandCollapse => "ExpandCollapse",
            ActivationMethod::LegacyDefaultAction => "LegacyIAccessible.DoDefaultAction",
            ActivationMethod::Focus => "SetFocus (focus only, no click)",
            ActivationMethod::SyntheticClick => "synthetic mouse click",
        })
    }
}

pub fn create_automation() -> Result<IUIAutomation> {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
}

/// How a tree search looks at the accessibility tree.
#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    /// What a screen reader announces (the normal choice).
    Control,
    /// Every node, including ones the control view hides.
    Raw,
}

/// Result of one pass over one root.
pub struct Report {
    pub items: Vec<Scanned>,
    /// Elements dropped because they lay outside the bounds of the scan.
    pub outside_bounds: usize,
}

/// Scans `hwnd` and returns visible, enabled, interactive elements.
///
/// Properties are fetched with a UIA cache request: one cross-process call
/// returns everything, instead of one call per property per element.
pub fn scan(
    automation: &IUIAutomation,
    hwnd: HWND,
    source: Source,
    max: usize,
) -> Result<Vec<Scanned>> {
    unsafe {
        let root = automation.ElementFromHandle(hwnd)?;
        let bounds = window_rect(hwnd);
        let r = scan_root(automation, &root, bounds, source, max, View::Control)?;
        Ok(r.items)
    }
}

fn window_rect(hwnd: HWND) -> Rect {
    let mut w = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut w);
    }
    Rect::new(w.left, w.top, w.right, w.bottom)
}

/// The monitor that holds most of `r`.
fn monitor_rect(r: &Rect) -> Rect {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    unsafe {
        let rc = RECT {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        };
        let mon = MonitorFromRect(&rc, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            let m = mi.rcMonitor;
            Rect::new(m.left, m.top, m.right, m.bottom)
        } else {
            *r
        }
    }
}

fn scan_root(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    bounds: Rect,
    source: Source,
    max: usize,
    view: View,
) -> Result<Report> {
    let shell = source == Source::Shell;
    unsafe {
        let cache = automation.CreateCacheRequest()?;
        for p in [
            UIA_IsOffscreenPropertyId,
            UIA_IsEnabledPropertyId,
            UIA_ControlTypePropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_NamePropertyId,
            UIA_IsKeyboardFocusablePropertyId,
            UIA_IsInvokePatternAvailablePropertyId,
            UIA_IsTogglePatternAvailablePropertyId,
            UIA_IsSelectionItemPatternAvailablePropertyId,
            UIA_IsExpandCollapsePatternAvailablePropertyId,
            UIA_IsLegacyIAccessiblePatternAvailablePropertyId,
        ] {
            cache.AddProperty(p)?;
        }

        let cond = match view {
            View::Control => automation.ControlViewCondition()?,
            View::Raw => automation.RawViewCondition()?,
        };
        let all = root.FindAllBuildCache(TreeScope_Descendants, &cond, &cache)?;

        let mut outside_bounds = 0;
        let mut out = Vec::new();
        let n = all.Length()?;
        for i in 0..n {
            if out.len() >= max {
                continue;
            }
            let Ok(el) = all.GetElement(i) else {
                continue;
            };
            if el.CachedIsOffscreen().map(|b| b.as_bool()).unwrap_or(true) {
                continue;
            }
            if !el.CachedIsEnabled().map(|b| b.as_bool()).unwrap_or(false) {
                continue;
            }
            let Ok(r) = el.CachedBoundingRectangle() else {
                continue;
            };
            let full = Rect::new(r.left, r.top, r.right, r.bottom);
            if full.is_empty() {
                continue;
            }
            // Keep only what lies inside the window: elements scrolled out of
            // view or belonging to an invisible border are dropped, and a
            // partly visible one is labelled (and clicked) where it can be seen.
            let rect = if bounds.is_empty() {
                full
            } else {
                match full.intersect(&bounds) {
                    Some(v) if v.area() * 100 >= full.area() * MIN_VISIBLE_PERCENT => v,
                    _ => {
                        outside_bounds += 1;
                        continue;
                    }
                }
            };

            let caps = Capabilities {
                invoke: cached_bool(&el, UIA_IsInvokePatternAvailablePropertyId),
                toggle: cached_bool(&el, UIA_IsTogglePatternAvailablePropertyId),
                selection_item: cached_bool(&el, UIA_IsSelectionItemPatternAvailablePropertyId),
                expand_collapse: cached_bool(&el, UIA_IsExpandCollapsePatternAvailablePropertyId),
                legacy_default_action: cached_bool(
                    &el,
                    UIA_IsLegacyIAccessiblePatternAvailablePropertyId,
                ),
                focusable: cached_bool(&el, UIA_IsKeyboardFocusablePropertyId),
            };
            let ct = el.CachedControlType().ok();
            let name = el.CachedName().map(|b| b.to_string()).unwrap_or_default();
            // Keep known interactive control types, plus anything else that
            // exposes a real action pattern (custom controls, Chromium divs).
            // In shell surfaces also keep focusable, named custom controls
            // (groups, panes, custom): XAML hosts draw some buttons that way.
            let role = match ct.and_then(role_from) {
                Some(r) => r,
                None if caps.any_action() => Role::Other,
                None if shell
                    && caps.focusable
                    && !name.trim().is_empty()
                    && ct.is_some_and(is_container_like) =>
                {
                    Role::Other
                }
                None => continue,
            };
            out.push(Scanned {
                element: el,
                info: Element { rect, name, role },
                caps,
                source,
            });
        }
        Ok(Report {
            items: out,
            outside_bounds,
        })
    }
}

#[allow(non_upper_case_globals)]
fn is_container_like(ct: UIA_CONTROLTYPE_ID) -> bool {
    matches!(
        ct,
        UIA_GroupControlTypeId | UIA_PaneControlTypeId | UIA_CustomControlTypeId
    )
}

/// Finds the elements of one Search window.
///
/// The first query to a XAML host can come back nearly empty, and the window
/// rectangle (or the tree behind `ElementFromHandle`) is not always what holds
/// the content, so several ways of looking are tried, from cheap to wide, and
/// the one that found most is used:
///
/// 1. `control_view`: the window's own tree, limited to the window rectangle.
/// 2. `control_view_monitor`: same, limited to the monitor instead (when step 1
///    lost elements to the rectangle).
/// 3. `raw_view_monitor`: the raw view, which also shows nodes the control view hides.
/// 4. `from_point`: the element at the centre of the window, climbed to the
///    top of its own tree (an alternative UI Automation root).
/// 5. `child_windows`: each visible child window as its own root.
///
/// Stops early once a strategy finds enough ([`Settle::MIN_ITEMS`]) or after
/// about two seconds.
pub fn scan_surface(automation: &IUIAutomation, hwnd: HWND, max: usize) -> Result<Vec<Scanned>> {
    let started = Instant::now();
    let win = window_rect(hwnd);
    let monitor = monitor_rect(&win);
    let mut best: Option<Report> = None;
    let mut first_err: Option<windows::core::Error> = None;
    let enough = |r: &Report| r.items.len() >= Settle::MIN_ITEMS;

    macro_rules! consider {
        ($res:expr) => {
            match $res {
                Ok(r) => {
                    if best.as_ref().is_none_or(|b| r.items.len() > b.items.len()) {
                        best = Some(r);
                    }
                }
                Err(e) => {
                    first_err.get_or_insert(e);
                }
            }
            if best.as_ref().is_some_and(enough) || started.elapsed().as_millis() > 2000 {
                return finish(best, first_err);
            }
        };
    }

    unsafe {
        match automation.ElementFromHandle(hwnd) {
            Ok(root) => {
                consider!(scan_root(
                    automation,
                    &root,
                    win,
                    Source::Shell,
                    max,
                    View::Control
                ));
                if best.as_ref().is_some_and(|b| b.outside_bounds > 0) {
                    consider!(scan_root(
                        automation,
                        &root,
                        monitor,
                        Source::Shell,
                        max,
                        View::Control
                    ));
                }
                consider!(scan_root(
                    automation,
                    &root,
                    monitor,
                    Source::Shell,
                    max,
                    View::Raw
                ));
            }
            Err(e) => {
                first_err.get_or_insert(e);
            }
        }

        // Alternative roots.
        if let Some(root) = root_from_point(automation, &win) {
            consider!(scan_root(
                automation,
                &root,
                monitor,
                Source::Shell,
                max,
                View::Control
            ));
        }
        for child in child_windows(hwnd).into_iter().take(8) {
            if let Ok(root) = automation.ElementFromHandle(child) {
                consider!(scan_root(
                    automation,
                    &root,
                    monitor,
                    Source::Shell,
                    max,
                    View::Control
                ));
            }
        }
    }
    finish(best, first_err)
}

fn finish(best: Option<Report>, err: Option<windows::core::Error>) -> Result<Vec<Scanned>> {
    match (best, err) {
        (Some(b), _) => Ok(b.items),
        (None, Some(e)) => Err(e),
        (None, None) => Ok(Vec::new()),
    }
}

/// Element at the centre of `r`, climbed to the top of its own tree (the child
/// of the desktop root). Another way to reach a tree `ElementFromHandle` misses.
unsafe fn root_from_point(automation: &IUIAutomation, r: &Rect) -> Option<IUIAutomationElement> {
    if r.is_empty() {
        return None;
    }
    let (cx, cy) = r.center();
    let mut el = automation.ElementFromPoint(POINT { x: cx, y: cy }).ok()?;
    let desktop = automation.GetRootElement().ok()?;
    let walker = automation.ControlViewWalker().ok()?;
    for _ in 0..40 {
        match walker.GetParentElement(&el) {
            Ok(parent) => {
                if automation
                    .CompareElements(&parent, &desktop)
                    .map(|b| b.as_bool())
                    .unwrap_or(true)
                {
                    break;
                }
                el = parent;
            }
            Err(_) => break,
        }
    }
    Some(el)
}

fn child_windows(parent: HWND) -> Vec<HWND> {
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let v = &mut *(lp.0 as *mut Vec<HWND>);
        if IsWindowVisible(hwnd).as_bool() {
            v.push(hwnd);
        }
        TRUE
    }
    let mut v: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumChildWindows(parent, Some(cb), LPARAM(&mut v as *mut Vec<HWND> as isize));
    }
    v
}

fn cached_bool(el: &IUIAutomationElement, prop: UIA_PROPERTY_ID) -> bool {
    unsafe {
        el.GetCachedPropertyValue(prop)
            .ok()
            .and_then(|v| bool::try_from(&v).ok())
            .unwrap_or(false)
    }
}

#[allow(non_upper_case_globals)]
fn role_from(ct: UIA_CONTROLTYPE_ID) -> Option<Role> {
    Some(match ct {
        UIA_ButtonControlTypeId | UIA_SplitButtonControlTypeId => Role::Button,
        UIA_HyperlinkControlTypeId => Role::Link,
        UIA_MenuItemControlTypeId => Role::MenuItem,
        UIA_TabItemControlTypeId => Role::Tab,
        UIA_CheckBoxControlTypeId => Role::CheckBox,
        UIA_RadioButtonControlTypeId => Role::RadioButton,
        UIA_ComboBoxControlTypeId => Role::ComboBox,
        UIA_EditControlTypeId => Role::TextInput,
        UIA_ListItemControlTypeId | UIA_DataItemControlTypeId => Role::ListItem,
        UIA_TreeItemControlTypeId => Role::TreeItem,
        _ => return None,
    })
}

/// Activates `item` using the most faithful method available, in this order:
///
/// 1. Text inputs: keyboard focus (there is nothing to "click").
/// 2. Accessibility patterns: Invoke, Toggle, SelectionItem, ExpandCollapse,
///    LegacyIAccessible default action. The application performs the action.
/// 3. Synthetic mouse click, only if `allow_synthetic_click` is set.
/// 4. Keyboard focus, if the element can take it.
///
/// Returns the method that worked, or a description of why nothing did.
/// This may block (e.g. Invoke on a button that opens a modal dialog), so
/// call it from a worker thread.
pub fn activate(
    item: &Scanned,
    allow_synthetic_click: bool,
    context_menu: bool,
) -> std::result::Result<ActivationMethod, Message> {
    let el = &item.element;
    let caps = item.caps;
    unsafe {
        if context_menu {
            // No accessibility pattern opens a context menu: this is a real right click.
            return synthetic_click(&item.info.rect, true)
                .map(|()| ActivationMethod::SyntheticClick)
                .map_err(|e| Message::new("activation.right_click_failed").arg("error", e));
        }
        if item.info.role == Role::TextInput && el.SetFocus().is_ok() {
            return Ok(ActivationMethod::Focus);
        }
        if caps.invoke {
            if let Some(p) = pattern::<IUIAutomationInvokePattern>(el, UIA_InvokePatternId) {
                match p.Invoke() {
                    Ok(()) => return Ok(ActivationMethod::Invoke),
                    Err(e) => log::debug!("Invoke failed: {e}"),
                }
            }
        }
        let shell = item.source == Source::Shell;
        if shell {
            // Search items: a list row often offers SelectionItem
            // (which only highlights it) next to a default action that really
            // launches it, so launching comes before selecting.
            if let Some(m) = shell_activation(item) {
                return Ok(m);
            }
        }
        if caps.toggle {
            if let Some(p) = pattern::<IUIAutomationTogglePattern>(el, UIA_TogglePatternId) {
                if p.Toggle().is_ok() {
                    return Ok(ActivationMethod::Toggle);
                }
            }
        }
        if caps.selection_item && !shell {
            if let Some(p) =
                pattern::<IUIAutomationSelectionItemPattern>(el, UIA_SelectionItemPatternId)
            {
                if p.Select().is_ok() {
                    return Ok(ActivationMethod::Select);
                }
            }
        }
        if caps.expand_collapse {
            if let Some(p) =
                pattern::<IUIAutomationExpandCollapsePattern>(el, UIA_ExpandCollapsePatternId)
            {
                let collapsed = p
                    .CurrentExpandCollapseState()
                    .map(|s| s == ExpandCollapseState_Collapsed)
                    .unwrap_or(true);
                let r = if collapsed { p.Expand() } else { p.Collapse() };
                if r.is_ok() {
                    return Ok(ActivationMethod::ExpandCollapse);
                }
            }
        }
        if caps.legacy_default_action {
            if let Some(p) =
                pattern::<IUIAutomationLegacyIAccessiblePattern>(el, UIA_LegacyIAccessiblePatternId)
            {
                if p.DoDefaultAction().is_ok() {
                    return Ok(ActivationMethod::LegacyDefaultAction);
                }
            }
        }
        if shell {
            if let Some(m) = invoke_relative(el) {
                return Ok(m);
            }
        }
        // The menu is in front and the element is on screen with valid
        // coordinates, so a real click is a safe last resort there.
        if allow_synthetic_click || (shell && !item.info.rect.is_empty()) {
            let clicked = synthetic_click(&item.info.rect, false);
            if let Err(e) = clicked {
                if shell && caps.selection_item {
                    if let Some(p) =
                        pattern::<IUIAutomationSelectionItemPattern>(el, UIA_SelectionItemPatternId)
                    {
                        if p.Select().is_ok() {
                            return Ok(ActivationMethod::Select);
                        }
                    }
                }
                return Err(Message::new("activation.click_failed").arg("error", e));
            }
            return Ok(ActivationMethod::SyntheticClick);
        }
        if caps.focusable && el.SetFocus().is_ok() {
            return Ok(ActivationMethod::Focus);
        }
    }
    Err(Message::new("activation.no_action"))
}

/// Shell-specific order: expand/collapse (folders), legacy default action,
/// toggle; selection is left for last by the caller.
unsafe fn shell_activation(item: &Scanned) -> Option<ActivationMethod> {
    let el = &item.element;
    let caps = item.caps;
    if caps.expand_collapse {
        if let Some(p) =
            pattern::<IUIAutomationExpandCollapsePattern>(el, UIA_ExpandCollapsePatternId)
        {
            let collapsed = p
                .CurrentExpandCollapseState()
                .map(|s| s == ExpandCollapseState_Collapsed)
                .unwrap_or(true);
            if (if collapsed { p.Expand() } else { p.Collapse() }).is_ok() {
                return Some(ActivationMethod::ExpandCollapse);
            }
        }
    }
    if caps.legacy_default_action {
        if let Some(p) =
            pattern::<IUIAutomationLegacyIAccessiblePattern>(el, UIA_LegacyIAccessiblePatternId)
        {
            if p.DoDefaultAction().is_ok() {
                return Some(ActivationMethod::LegacyDefaultAction);
            }
        }
    }
    None
}

/// Some elements stand for an action that a neighbour in the tree performs:
/// the nearest ancestor (up to three levels) or the first descendant that can
/// be invoked.
unsafe fn invoke_relative(el: &IUIAutomationElement) -> Option<ActivationMethod> {
    let create = create_automation().ok()?;
    let walker = create.ControlViewWalker().ok()?;
    let mut cur = el.clone();
    for _ in 0..3 {
        cur = walker.GetParentElement(&cur).ok()?;
        if let Some(p) = pattern::<IUIAutomationInvokePattern>(&cur, UIA_InvokePatternId) {
            if p.Invoke().is_ok() {
                return Some(ActivationMethod::Invoke);
            }
        }
    }
    let cond = create
        .CreatePropertyCondition(UIA_IsInvokePatternAvailablePropertyId, &VARIANT::from(true))
        .ok()?;
    let child = el.FindFirst(TreeScope_Descendants, &cond).ok()?;
    let p = pattern::<IUIAutomationInvokePattern>(&child, UIA_InvokePatternId)?;
    p.Invoke().ok().map(|()| ActivationMethod::Invoke)
}

unsafe fn pattern<T: Interface>(el: &IUIAutomationElement, id: UIA_PATTERN_ID) -> Option<T> {
    el.GetCurrentPattern(id).ok()?.cast::<T>().ok()
}

/// Moves the pointer to the centre of `rect`, clicks, and restores the pointer.
/// Fails to affect elevated windows (UIPI) without reporting an error.
fn synthetic_click(rect: &Rect, right: bool) -> Result<()> {
    unsafe {
        let mut previous = POINT::default();
        let have_previous = GetCursorPos(&mut previous).is_ok();

        let (vx, vy) = (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
        );
        let (vw, vh) = (
            GetSystemMetrics(SM_CXVIRTUALSCREEN).max(2),
            GetSystemMetrics(SM_CYVIRTUALSCREEN).max(2),
        );
        let (cx, cy) = rect.center();
        // SendInput absolute coordinates are normalised to 0..=65535 over the virtual desktop.
        let nx = ((cx - vx) as i64 * 65535 / (vw - 1) as i64) as i32;
        let ny = ((cy - vy) as i64 * 65535 / (vh - 1) as i64) as i32;

        let mouse = |dx, dy, flags| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let abs = MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
        let (down, up) = if right {
            (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
        } else {
            (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
        };
        let inputs = [
            mouse(nx, ny, MOUSEEVENTF_MOVE | abs),
            mouse(nx, ny, down | abs),
            mouse(nx, ny, up | abs),
        ];
        let sent = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        if sent as usize != inputs.len() {
            return Err(windows::core::Error::from_win32());
        }
        if have_previous {
            std::thread::sleep(std::time::Duration::from_millis(40));
            let _ = SetCursorPos(previous.x, previous.y);
        }
        Ok(())
    }
}

// ───────────────────────── site detection ─────────────────────────

/// Reads the address shown in the browser window `hwnd`.
///
/// Chromium browsers (Chrome, Edge, Brave, Opera, Vivaldi…) name the address
/// field's class `OmniboxViewViews`; Firefox exposes it with the automation id
/// `urlbar-input`. Both are independent of the UI language and of the window
/// title. Returns `None` whenever the address cannot be trusted: field not
/// found (accessibility not yet enabled, full screen, kiosk…), hidden, or
/// being typed in. Callers then fall back to the application profile.
pub fn read_address(automation: &IUIAutomation, hwnd: HWND) -> Option<String> {
    AddressReader::default().read(automation, hwnd)
}

/// How long a window without an address field is left alone, so that the
/// periodic check does not walk a whole page tree again and again.
const MISSING_FOR: Duration = Duration::from_secs(3);

/// [`read_address`] that remembers the address field, so repeated reads of the
/// same window cost a property query instead of a tree search.
#[derive(Default)]
pub struct AddressReader {
    cached: Option<(isize, IUIAutomationElement)>,
    missing: Option<(isize, Instant)>,
}

impl AddressReader {
    pub fn read(&mut self, automation: &IUIAutomation, hwnd: HWND) -> Option<String> {
        let key = hwnd.0 as isize;
        if let Some((w, el)) = &self.cached {
            if *w == key {
                match unsafe { address_value(el) } {
                    Ok(v) => return v,
                    Err(_) => self.cached = None, // the element went away
                }
            }
        }
        if matches!(self.missing, Some((w, at)) if w == key && at.elapsed() < MISSING_FOR) {
            return None;
        }
        // Chromium switches its accessibility tree on at the first UIA query, so
        // the first attempt can come back empty.
        for attempt in 0..2 {
            if let Some(el) = unsafe { find_address(automation, hwnd) } {
                let value = unsafe { address_value(&el) }.ok().flatten();
                self.cached = Some((key, el));
                self.missing = None;
                return value;
            }
            if attempt == 0 {
                std::thread::sleep(Duration::from_millis(150));
            }
        }
        self.missing = Some((key, Instant::now()));
        None
    }
}

/// `Err`: the element is no longer usable. `Ok(None)`: not trustworthy now.
unsafe fn address_value(el: &IUIAutomationElement) -> Result<Option<String>> {
    if el.CurrentHasKeyboardFocus()?.as_bool() || el.CurrentIsOffscreen()?.as_bool() {
        return Ok(None);
    }
    let Some(v) = pattern::<IUIAutomationValuePattern>(el, UIA_ValuePatternId) else {
        return Ok(None);
    };
    let s = v.CurrentValue()?.to_string();
    Ok((!s.trim().is_empty()).then_some(s))
}

unsafe fn find_address(automation: &IUIAutomation, hwnd: HWND) -> Option<IUIAutomationElement> {
    let root = automation.ElementFromHandle(hwnd).ok()?;
    let by_class = automation
        .CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from("OmniboxViewViews"))
        .ok()?;
    if let Ok(el) = root.FindFirst(TreeScope_Descendants, &by_class) {
        // A web page can give its own elements any class name: the real
        // Chromium field is never inside a document.
        if !inside_document(automation, &el) {
            return Some(el);
        }
    }
    let by_id = automation
        .CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("urlbar-input"))
        .ok()?;
    root.FindFirst(TreeScope_Descendants, &by_id).ok()
}

unsafe fn inside_document(automation: &IUIAutomation, el: &IUIAutomationElement) -> bool {
    let Ok(walker) = automation.ControlViewWalker() else {
        return false;
    };
    let mut current = el.clone();
    for _ in 0..32 {
        let Ok(parent) = walker.GetParentElement(&current) else {
            break;
        };
        if parent.CurrentControlType() == Ok(UIA_DocumentControlTypeId) {
            return true;
        }
        current = parent;
    }
    false
}

// ───────────────────────── scroll areas ─────────────────────────

/// A scrollable region: where to aim the wheel, and the UIA element that owns it.
pub struct ScrollTarget {
    pub rect: Rect,
    pub element: Option<IUIAutomationElement>,
}

/// Client area of `hwnd` in screen coordinates (cheap; no UI Automation).
pub fn window_area(hwnd: HWND) -> Rect {
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
    unsafe {
        let mut c = RECT::default();
        let _ = GetClientRect(hwnd, &mut c);
        let mut tl = POINT {
            x: c.left,
            y: c.top,
        };
        let mut br = POINT {
            x: c.right,
            y: c.bottom,
        };
        let _ = ClientToScreen(hwnd, &mut tl);
        let _ = ClientToScreen(hwnd, &mut br);
        if br.x > tl.x && br.y > tl.y {
            Rect::new(tl.x, tl.y, br.x, br.y)
        } else {
            let mut w = RECT::default();
            let _ = GetWindowRect(hwnd, &mut w);
            Rect::new(w.left, w.top, w.right, w.bottom)
        }
    }
}

fn scrollable(el: &IUIAutomationElement) -> bool {
    unsafe {
        let Some(p) = pattern::<IUIAutomationScrollPattern>(el, UIA_ScrollPatternId) else {
            return false;
        };
        p.CurrentVerticallyScrollable()
            .map(|b| b.as_bool())
            .unwrap_or(false)
            || p.CurrentHorizontallyScrollable()
                .map(|b| b.as_bool())
                .unwrap_or(false)
    }
}

/// The area that should scroll "by default": the nearest scrollable ancestor of
/// the element that has the keyboard focus (a few cheap calls), or the client
/// area of the window when there is none.
pub fn default_scroll_target(automation: &IUIAutomation, hwnd: HWND) -> ScrollTarget {
    let fallback = || ScrollTarget {
        rect: window_area(hwnd),
        element: None,
    };
    unsafe {
        let Ok(walker) = automation.ControlViewWalker() else {
            return fallback();
        };
        let Ok(mut el) = automation.GetFocusedElement() else {
            return fallback();
        };
        for _ in 0..25 {
            if scrollable(&el) {
                if let Ok(r) = el.CurrentBoundingRectangle() {
                    let rect = Rect::new(r.left, r.top, r.right, r.bottom);
                    if !rect.is_empty() {
                        return ScrollTarget {
                            rect,
                            element: Some(el),
                        };
                    }
                }
            }
            match walker.GetParentElement(&el) {
                Ok(p) => el = p,
                Err(_) => break,
            }
        }
    }
    fallback()
}

/// Every visible scrollable area of the window, largest first. This walks the
/// accessibility tree, so it only runs when the user asks to cycle areas.
pub fn list_scroll_areas(automation: &IUIAutomation, hwnd: HWND) -> Vec<ScrollTarget> {
    const MAX_AREAS: usize = 40;
    unsafe {
        let run = || -> Result<Vec<ScrollTarget>> {
            let cache = automation.CreateCacheRequest()?;
            cache.AddProperty(UIA_BoundingRectanglePropertyId)?;
            cache.AddProperty(UIA_IsOffscreenPropertyId)?;
            let root = automation.ElementFromHandle(hwnd)?;
            let cond = automation.CreatePropertyCondition(
                UIA_IsScrollPatternAvailablePropertyId,
                &VARIANT::from(true),
            )?;
            let all = root.FindAllBuildCache(TreeScope_Descendants, &cond, &cache)?;
            let mut out = Vec::new();
            for i in 0..all.Length()? {
                let Ok(el) = all.GetElement(i) else { continue };
                if el.CachedIsOffscreen().map(|b| b.as_bool()).unwrap_or(true) || !scrollable(&el) {
                    continue;
                }
                let Ok(r) = el.CachedBoundingRectangle() else {
                    continue;
                };
                let rect = Rect::new(r.left, r.top, r.right, r.bottom);
                if rect.width() < 40 || rect.height() < 40 {
                    continue;
                }
                out.push(ScrollTarget {
                    rect,
                    element: Some(el),
                });
            }
            out.sort_by_key(|t| {
                std::cmp::Reverse(i64::from(t.rect.width()) * i64::from(t.rect.height()))
            });
            out.truncate(MAX_AREAS);
            Ok(out)
        };
        run().unwrap_or_default()
    }
}

/// What kind of element has the keyboard focus.
///
/// Anything that prevents a definite answer (no focused element, an error from
/// UI Automation) is reported as [`FocusKind::Unknown`], never as `NotText`:
/// callers treat "unknown" as "the user may be typing".
pub fn focus_kind(automation: &IUIAutomation) -> FocusKind {
    unsafe {
        let Ok(el) = automation.GetFocusedElement() else {
            return FocusKind::Unknown;
        };
        let Ok(ct) = el.CurrentControlType() else {
            return FocusKind::Unknown;
        };
        let value = value_writability(&el);
        // Some editors expose a document with only a TextPattern.
        classify_focus(focus_control(ct), value, || text_writability(&el))
    }
}

/// What single-key shortcuts need to know about the focused element. Only the
/// control type and whether patterns exist and are read-only are asked: never
/// a value, a name or any text.
pub fn single_key_focus(automation: &IUIAutomation, shell: bool) -> FocusKind {
    unsafe {
        let Ok(el) = automation.GetFocusedElement() else {
            return FocusKind::Unknown;
        };
        let Ok(ct) = el.CurrentControlType() else {
            return FocusKind::Unknown;
        };
        let control = focus_control(ct);
        let value = value_writability(&el);
        classify_single_focus(FocusDetails {
            control,
            value,
            text: text_writability(&el),
            text_edit: pattern::<IUIAutomationTextEditPattern>(&el, UIA_TextEditPatternId)
                .is_some(),
            may_be_custom_editor: ct == UIA_CustomControlTypeId
                || ct == UIA_GroupControlTypeId
                || ct == UIA_DataItemControlTypeId
                || ct == UIA_TextControlTypeId,
            opaque: ct == UIA_PaneControlTypeId || ct == UIA_WindowControlTypeId,
            shell,
        })
    }
}

/// Whether the focused element says it is a password box.
pub fn focus_is_password(automation: &IUIAutomation) -> bool {
    unsafe {
        automation
            .GetFocusedElement()
            .and_then(|el| el.CurrentIsPassword())
            // No answer: assume the worst.
            .map_or(true, |b| b.as_bool())
    }
}

fn focus_control(ct: UIA_CONTROLTYPE_ID) -> FocusControl {
    // Edit controls include password boxes.
    if ct == UIA_EditControlTypeId {
        FocusControl::Edit
    } else if ct == UIA_DocumentControlTypeId {
        FocusControl::Document
    } else if ct == UIA_ComboBoxControlTypeId {
        FocusControl::ComboBox
    } else {
        FocusControl::Other
    }
}

unsafe fn value_writability(el: &IUIAutomationElement) -> Writability {
    match pattern::<IUIAutomationValuePattern>(el, UIA_ValuePatternId) {
        Some(v) => writability(v.CurrentIsReadOnly().map(|b| b.as_bool())),
        None => Writability::NotExposed,
    }
}

unsafe fn text_writability(el: &IUIAutomationElement) -> Writability {
    match pattern::<IUIAutomationTextPattern>(el, UIA_TextPatternId) {
        Some(t) => writability(
            t.DocumentRange()
                .and_then(|r| r.GetAttributeValue(UIA_IsReadOnlyAttributeId))
                .and_then(|v| bool::try_from(&v)),
        ),
        None => Writability::NotExposed,
    }
}

fn writability(read_only: windows::core::Result<bool>) -> Writability {
    match read_only {
        Ok(true) => Writability::ReadOnly,
        Ok(false) => Writability::Writable,
        Err(_) => Writability::Unclear,
    }
}

/// Scrolls through `ScrollPattern` by whole steps. Positive `dy` = up, positive `dx` = right.
pub fn scroll_by_pattern(el: &IUIAutomationElement, dx_steps: i32, dy_steps: i32) {
    unsafe {
        let Some(p) = pattern::<IUIAutomationScrollPattern>(el, UIA_ScrollPatternId) else {
            return;
        };
        let amount = |n: i32, neg: ScrollAmount, pos: ScrollAmount| {
            if n < 0 {
                neg
            } else if n > 0 {
                pos
            } else {
                ScrollAmount_NoAmount
            }
        };
        let h = amount(
            dx_steps,
            ScrollAmount_SmallDecrement,
            ScrollAmount_SmallIncrement,
        );
        // Wheel up = content moves down = the scroll position decreases.
        let v = amount(
            dy_steps,
            ScrollAmount_SmallIncrement,
            ScrollAmount_SmallDecrement,
        );
        for _ in 0..dx_steps.abs().max(dy_steps.abs()).min(6) {
            let _ = p.Scroll(
                if dx_steps != 0 {
                    h
                } else {
                    ScrollAmount_NoAmount
                },
                if dy_steps != 0 {
                    v
                } else {
                    ScrollAmount_NoAmount
                },
            );
        }
    }
}
