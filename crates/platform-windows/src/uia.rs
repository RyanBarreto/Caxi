//! Element discovery, activation, site and scroll-area detection through
//! Microsoft UI Automation (UIA).
//!
//! Scanning and activation both run on worker threads (see `engine.rs`),
//! because UIA calls are cross-process and can block for as long as the
//! target application takes to answer.

use std::fmt;

use caxi_core::{Element, Rect, Role};
use windows::core::VARIANT;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, GetWindowRect, SetCursorPos, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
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
        let mut window = RECT::default();
        let _ = GetWindowRect(hwnd, &mut window);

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

        let root = automation.ElementFromHandle(hwnd)?;
        let cond = automation.ControlViewCondition()?;
        let all = root.FindAllBuildCache(TreeScope_Descendants, &cond, &cache)?;

        let mut out = Vec::new();
        for i in 0..all.Length()? {
            if out.len() >= max {
                break;
            }
            let Ok(el) = all.GetElement(i) else { continue };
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
            let bounds = Rect::new(window.left, window.top, window.right, window.bottom);
            let rect = if bounds.is_empty() {
                full
            } else {
                match full.intersect(&bounds) {
                    Some(v) if v.area() * 100 >= full.area() * MIN_VISIBLE_PERCENT => v,
                    _ => continue,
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
            let role = el.CachedControlType().ok().and_then(role_from);
            // Keep known interactive control types, plus anything else that
            // exposes a real action pattern (custom controls, Chromium divs).
            let role = match role {
                Some(r) => r,
                None if caps.any_action() => Role::Other,
                None => continue,
            };
            let name = el.CachedName().map(|b| b.to_string()).unwrap_or_default();
            out.push(Scanned {
                element: el,
                info: Element { rect, name, role },
                caps,
                source,
            });
        }
        Ok(out)
    }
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
) -> std::result::Result<ActivationMethod, String> {
    let el = &item.element;
    let caps = item.caps;
    unsafe {
        if context_menu {
            // No accessibility pattern opens a context menu: this is a real right click.
            return synthetic_click(&item.info.rect, true)
                .map(|()| ActivationMethod::SyntheticClick)
                .map_err(|e| format!("right click failed: {e}"));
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
        if caps.toggle {
            if let Some(p) = pattern::<IUIAutomationTogglePattern>(el, UIA_TogglePatternId) {
                if p.Toggle().is_ok() {
                    return Ok(ActivationMethod::Toggle);
                }
            }
        }
        if caps.selection_item {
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
        if allow_synthetic_click {
            return synthetic_click(&item.info.rect, false)
                .map(|()| ActivationMethod::SyntheticClick)
                .map_err(|e| format!("synthetic click failed: {e}"));
        }
        if caps.focusable && el.SetFocus().is_ok() {
            return Ok(ActivationMethod::Focus);
        }
    }
    Err("the element does not expose an action Caxi can trigger \
         (enable the synthetic click fallback in Settings to try a mouse click)"
        .to_string())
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
/// title. Returns `None` when the field cannot be found (accessibility not yet
/// enabled in the browser, full-screen mode, kiosk…): callers then fall back to
/// the application profile.
pub fn read_address(automation: &IUIAutomation, hwnd: HWND) -> Option<String> {
    unsafe {
        let root = automation.ElementFromHandle(hwnd).ok()?;
        let by_class = automation
            .CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from("OmniboxViewViews"))
            .ok()?;
        let by_id = automation
            .CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("urlbar-input"))
            .ok()?;
        let cond = automation.CreateOrCondition(&by_class, &by_id).ok()?;
        // Chromium switches its accessibility tree on at the first UIA query, so
        // the first attempt can come back empty.
        for attempt in 0..2 {
            if let Ok(el) = root.FindFirst(TreeScope_Descendants, &cond) {
                if let Some(v) = pattern::<IUIAutomationValuePattern>(&el, UIA_ValuePatternId) {
                    if let Ok(s) = v.CurrentValue() {
                        let s = s.to_string();
                        if !s.trim().is_empty() {
                            return Some(s);
                        }
                    }
                }
            }
            if attempt == 0 {
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
        }
        None
    }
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

/// True when the focused element is a place where letters are typed.
pub fn focus_is_text_input(automation: &IUIAutomation) -> bool {
    unsafe {
        let Ok(el) = automation.GetFocusedElement() else {
            return false;
        };
        let Ok(ct) = el.CurrentControlType() else {
            return false;
        };
        if ct == UIA_EditControlTypeId {
            return true;
        }
        if ct == UIA_DocumentControlTypeId {
            // Rich-text editors: a document whose value can be written to.
            if let Some(v) = pattern::<IUIAutomationValuePattern>(&el, UIA_ValuePatternId) {
                return !v.CurrentIsReadOnly().map(|b| b.as_bool()).unwrap_or(true);
            }
        }
        false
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
