//! Element discovery and activation through Microsoft UI Automation.

use clickless_core::{Element, Rect, Role};
use windows::core::{Interface, Result};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Accessibility::*;

/// Holds the UIA client and the elements from the last scan, so a hint index
/// can be turned back into an action.
pub struct Uia {
    automation: IUIAutomation,
    elements: Vec<IUIAutomationElement>,
}

impl Uia {
    pub fn new() -> Result<Self> {
        unsafe {
            // S_FALSE (already initialised) is fine; ignore the result.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            Ok(Self {
                automation,
                elements: Vec::new(),
            })
        }
    }

    /// Scans `hwnd` and returns visible, enabled, interactive elements.
    /// Index `i` of the result corresponds to index `i` in [`Uia::activate`].
    ///
    /// TODO(perf): use IUIAutomationCacheRequest to fetch properties in one
    /// round trip; FindAll + per-property calls is slow on large windows.
    pub fn collect(&mut self, hwnd: HWND) -> Result<Vec<Element>> {
        self.elements.clear();
        let mut out = Vec::new();
        unsafe {
            let root = self.automation.ElementFromHandle(hwnd)?;
            let cond = self.automation.CreateTrueCondition()?;
            let all = root.FindAll(TreeScope_Descendants, &cond)?;
            for i in 0..all.Length()? {
                let Ok(el) = all.GetElement(i) else {
                    continue;
                };
                if el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(true) {
                    continue;
                }
                if !el.CurrentIsEnabled().map(|b| b.as_bool()).unwrap_or(false) {
                    continue;
                }
                let Ok(ct) = el.CurrentControlType() else {
                    continue;
                };
                let Some(role) = role_from(ct) else {
                    continue;
                };
                let Ok(r) = el.CurrentBoundingRectangle() else {
                    continue;
                };
                let rect = Rect::new(r.left, r.top, r.right, r.bottom);
                if rect.is_empty() {
                    continue;
                }
                let name = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
                out.push(Element { rect, name, role });
                self.elements.push(el);
            }
        }
        Ok(out)
    }

    /// Performs the most natural action for element `index`:
    /// Invoke, then Toggle, then Select, then plain keyboard focus.
    ///
    /// TODO: Invoke can block while a modal dialog it opens is shown; run it
    /// on a worker thread.
    pub fn activate(&self, index: usize) -> Result<()> {
        let el = &self.elements[index];
        unsafe {
            if let Ok(p) = el.GetCurrentPattern(UIA_InvokePatternId) {
                if let Ok(p) = p.cast::<IUIAutomationInvokePattern>() {
                    return p.Invoke();
                }
            }
            if let Ok(p) = el.GetCurrentPattern(UIA_TogglePatternId) {
                if let Ok(p) = p.cast::<IUIAutomationTogglePattern>() {
                    return p.Toggle();
                }
            }
            if let Ok(p) = el.GetCurrentPattern(UIA_SelectionItemPatternId) {
                if let Ok(p) = p.cast::<IUIAutomationSelectionItemPattern>() {
                    return p.Select();
                }
            }
            el.SetFocus()
        }
    }
}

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
