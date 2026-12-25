//! Native "open" and "save" file dialogs (profile import / export). They use
//! the system common dialogs, so no extra dependency is needed.

use std::path::PathBuf;

use caxi_core::i18n::tr;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};

// Filters are "Description\0pattern\0...\0\0".
fn profiles_filter() -> (String, &'static str) {
    (
        format!(
            "{}\0*.toml\0{}\0*.*\0\0",
            tr("dialog.profiles_filter"),
            tr("dialog.all_files")
        ),
        "toml\0",
    )
}

fn programs_filter() -> (String, &'static str) {
    (
        format!("{}\0*.exe\0\0", tr("dialog.programs_filter")),
        "exe\0",
    )
}

fn run(save: bool, title: &str, default_name: &str, kind: (String, &str)) -> Option<PathBuf> {
    let mut file = vec![0u16; 1024];
    for (i, c) in default_name.encode_utf16().take(1000).enumerate() {
        file[i] = c;
    }
    let filter: Vec<u16> = kind.0.encode_utf16().collect();
    let title: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    let ext: Vec<u16> = kind.1.encode_utf16().collect();
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: HWND::default(),
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: file.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        lpstrDefExt: PCWSTR(ext.as_ptr()),
        Flags: if save {
            OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR
        } else {
            OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR
        },
        ..Default::default()
    };
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut ofn)
        } else {
            GetOpenFileNameW(&mut ofn)
        }
    };
    if !ok.as_bool() {
        return None; // cancelled
    }
    let len = file.iter().position(|&c| c == 0).unwrap_or(file.len());
    Some(PathBuf::from(String::from_utf16_lossy(&file[..len])))
}

/// Shows the "open file" dialog. Blocks until the user answers: call from a worker thread.
pub fn pick_file_to_open(title: &str) -> Option<PathBuf> {
    run(false, title, "", profiles_filter())
}

/// Shows the "save file" dialog. Blocks until the user answers: call from a worker thread.
pub fn pick_file_to_save(title: &str, default_name: &str) -> Option<PathBuf> {
    run(true, title, default_name, profiles_filter())
}

/// "Open file" limited to programs. Only the path is returned; nothing is run.
pub fn pick_program(title: &str) -> Option<PathBuf> {
    run(false, title, "", programs_filter())
}
