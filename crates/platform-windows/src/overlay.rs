//! Full-screen transparent window that draws hint labels and reads keys.

use std::cell::RefCell;

use clickless_core::{Element, HintSet, MatchState};
use windows::core::{w, Result};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_BACK, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::*;

const KEY_COLOR: COLORREF = COLORREF(0x00FF00FF); // magenta = transparent
const BOX_BG: COLORREF = COLORREF(0x0000E0FF); // amber (BGR)
const BOX_FG: COLORREF = COLORREF(0x00000000);

struct State {
    origin: (i32, i32),
    elements: Vec<Element>,
    hints: HintSet,
    typed: String,
    chosen: Option<usize>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Shows hints for `elements` and blocks until the user picks one (returns
/// its index) or cancels with Esc / focus loss (returns `None`).
pub fn pick_hint(elements: Vec<Element>, alphabet: &str) -> Result<Option<usize>> {
    if elements.is_empty() {
        return Ok(None);
    }
    unsafe {
        let origin = (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
        );
        let size = (
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        );
        let hints = HintSet::new(alphabet, elements.len());
        STATE.with(|s| {
            *s.borrow_mut() = Some(State {
                origin,
                elements,
                hints,
                typed: String::new(),
                chosen: None,
            })
        });

        let hinst = GetModuleHandleW(None)?;
        let class = w!("ClicklessOverlay");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&wc); // returns 0 if already registered; harmless

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
            class,
            w!("Clickless"),
            WS_POPUP,
            origin.0,
            origin.1,
            size.0,
            size.1,
            None,
            None,
            hinst,
            None,
        )?;
        SetLayeredWindowAttributes(hwnd, KEY_COLOR, 0, LWA_COLORKEY)?;
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd); // allowed right after a hotkey press
        let _ = SetFocus(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        Ok(STATE.with(|s| s.borrow_mut().take().and_then(|st| st.chosen)))
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_KEYDOWN if wp.0 as u16 == VK_ESCAPE.0 => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_KEYDOWN if wp.0 as u16 == VK_BACK.0 => {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.typed.pop();
                }
            });
            let _ = InvalidateRect(hwnd, None, true);
            LRESULT(0)
        }
        WM_CHAR => {
            let done = STATE.with(|s| {
                let mut guard = s.borrow_mut();
                let st = guard.as_mut()?;
                let c = char::from_u32(wp.0 as u32)?;
                if !c.is_ascii_alphanumeric() {
                    return None;
                }
                st.typed.push(c.to_ascii_lowercase());
                match st.hints.matching(&st.typed) {
                    MatchState::Exact(i) => {
                        st.chosen = Some(i);
                        Some(true)
                    }
                    MatchState::NoMatch => {
                        st.typed.pop(); // ignore keys that match nothing
                        Some(false)
                    }
                    MatchState::Partial(_) => Some(false),
                }
            });
            if done == Some(true) {
                let _ = DestroyWindow(hwnd);
            } else {
                let _ = InvalidateRect(hwnd, None, true);
            }
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);

    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    let bg = CreateSolidBrush(KEY_COLOR);
    FillRect(hdc, &client, bg);
    let _ = DeleteObject(bg);

    let box_brush = CreateSolidBrush(BOX_BG);
    SetBkColor(hdc, BOX_BG);
    SetTextColor(hdc, BOX_FG);
    SelectObject(hdc, GetStockObject(DEFAULT_GUI_FONT));

    STATE.with(|s| {
        let guard = s.borrow();
        let Some(st) = guard.as_ref() else { return };
        let visible: Vec<usize> = match st.hints.matching(&st.typed) {
            MatchState::Partial(v) => v,
            MatchState::Exact(i) => vec![i],
            MatchState::NoMatch => vec![],
        };
        for i in visible {
            let label: Vec<u16> = st.hints.label(i).to_uppercase().encode_utf16().collect();
            let r = st.elements[i].rect;
            let x = r.left - st.origin.0;
            let y = r.top - st.origin.1;
            let w = 9 * label.len() as i32 + 8;
            let boxr = RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + 17,
            };
            FillRect(hdc, &boxr, box_brush);
            let _ = TextOutW(hdc, x + 4, y + 1, &label);
        }
    });

    let _ = DeleteObject(box_brush);
    let _ = EndPaint(hwnd, &ps);
}
