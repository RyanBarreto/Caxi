//! One worker thread that reads browser addresses on request, so a slow
//! browser never blocks the engine. Addresses are never logged or stored.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use caxi_core::{SiteInfo, Ticket};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::UI::Accessibility::IUIAutomation;
use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};

use crate::uia::{self, AddressReader};

/// Thread message: answers are waiting in the channel.
pub const WM_APP_SITE_DONE: u32 = WM_APP + 22;

pub enum SiteRequest {
    /// Follow the window in front.
    Track(Ticket),
    /// The user pressed "Usar site atual".
    Current(isize),
}

pub enum SiteAnswer {
    Track(Ticket, Option<SiteInfo>),
    Current(Option<SiteInfo>),
}

struct SendAutomation(IUIAutomation);
// SAFETY: UI Automation client objects live in the MTA (see `engine::SendBox`).
unsafe impl Send for SendAutomation {}

pub struct SiteWorker {
    requests: Sender<SiteRequest>,
    pub answers: Receiver<SiteAnswer>,
}

impl SiteWorker {
    pub fn new(automation: IUIAutomation, engine_thread: u32) -> Self {
        let (requests, rx) = mpsc::channel::<SiteRequest>();
        let (tx, answers) = mpsc::channel();
        let automation = SendAutomation(automation);
        // Detached: a browser that never answers must not hang shutdown.
        thread::spawn(move || {
            let automation = automation;
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let mut reader = AddressReader::default();
            while let Ok(first) = rx.recv() {
                // Older tracking requests are pointless once a newer one exists.
                let mut track = None;
                let mut current = None;
                for r in std::iter::once(first).chain(rx.try_iter()) {
                    match r {
                        SiteRequest::Track(t) => track = Some(t),
                        SiteRequest::Current(w) => current = Some(w),
                    }
                }
                let mut answers = Vec::new();
                if let Some(t) = track {
                    let site = reader
                        .read(&automation.0, HWND(t.window as *mut _))
                        .and_then(|a| SiteInfo::from_address(&a));
                    answers.push(SiteAnswer::Track(t, site));
                }
                if let Some(w) = current {
                    let site = uia::read_address(&automation.0, HWND(w as *mut _))
                        .and_then(|a| SiteInfo::from_address(&a));
                    answers.push(SiteAnswer::Current(site));
                }
                for a in answers {
                    let _ = tx.send(a);
                }
                unsafe {
                    let _ =
                        PostThreadMessageW(engine_thread, WM_APP_SITE_DONE, WPARAM(0), LPARAM(0));
                }
            }
            unsafe { CoUninitialize() };
        });
        Self { requests, answers }
    }

    pub fn send(&self, request: SiteRequest) {
        let _ = self.requests.send(request);
    }
}
