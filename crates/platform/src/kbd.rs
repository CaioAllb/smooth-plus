//! Keyboard layouts: which are installed, which the active window uses, and how to switch.
use crate::util::{hwnd, reg_keys, reg_text, text};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME2, LOCALE_SLOCALIZEDDISPLAYNAME};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST};

const LAYOUTS_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts";
const SUBSTITUTES_KEY: &str = r"Keyboard Layout\Substitutes";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Raw `HKL` handle for this layout.
    pub hkl: isize,
    /// Short uppercase code for the bar (e.g. `POR`, `ENG`, `INTL`).
    pub code: String,
    /// Localized display name including the keyboard layout (e.g. `English (United States) — United States-International`).
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keyboard {
    pub layouts: Vec<Layout>,
    pub current: isize,
}

impl Keyboard {
    /// The layout currently active, falling back to the first installed one.
    pub fn active(&self) -> Option<&Layout> {
        self.layouts.iter().find(|l| l.hkl == self.current).or_else(|| self.layouts.first())
    }

    /// The next layout after the active one, wrapping around.
    pub fn next(&self) -> Option<isize> {
        if self.layouts.len() < 2 {
            return None;
        }
        let i = self.layouts.iter().position(|l| l.hkl == self.current).unwrap_or(0);
        Some(self.layouts[(i + 1) % self.layouts.len()].hkl)
    }
}

fn locale_info(langid: u32, kind: u32) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetLocaleInfoW(langid, kind, Some(&mut buf)) };
    if n > 0 {
        text(&buf[..n as usize])
    } else {
        String::new()
    }
}

/// Resolves the `Layout Text` of an `HKL` from the Windows registry.
/// Handles both standard KLIDs (`0x00000409`), user substitutes, and `0xFxxx` internal Layout Ids
/// (such as `0xF0010409` for United States-International).
fn layout_text(raw: isize) -> String {
    let hkl = raw as usize;
    let lang = hkl & 0xFFFF;
    let dev = (hkl >> 16) & 0xFFFF;

    let klid = if dev & 0xF000 == 0xF000 {
        let wanted = format!("{:04X}", dev & 0x0FFF);
        reg_keys(HKEY_LOCAL_MACHINE, LAYOUTS_KEY).into_iter().find(|k| {
            let path = format!(r"{LAYOUTS_KEY}\{k}");
            reg_text(HKEY_LOCAL_MACHINE, &path, "Layout Id").is_some_and(|id| id.eq_ignore_ascii_case(&wanted))
        })
    } else {
        let base = if dev != 0 { format!("{dev:08X}") } else { format!("{lang:08X}") };
        let sub = reg_text(HKEY_CURRENT_USER, SUBSTITUTES_KEY, &base);
        Some(sub.unwrap_or(base))
    };

    klid.and_then(|k| {
        let path = format!(r"{LAYOUTS_KEY}\{k}");
        reg_text(HKEY_LOCAL_MACHINE, &path, "Layout Text")
    })
    .unwrap_or_default()
}

/// Builds a compact bar code from a keyboard `Layout Text` when two layouts share the same language.
fn short_layout(layout: &str) -> String {
    let lower = layout.to_ascii_lowercase();
    if lower.contains("international") {
        "INTL".into()
    } else if lower.contains("abnt2") {
        "ABNT2".into()
    } else if lower.contains("abnt") {
        "ABNT".into()
    } else if lower == "us" || lower == "united states" {
        "US".into()
    } else if lower.contains("brazil") {
        "BR".into()
    } else if lower.contains("portug") {
        "PT".into()
    } else if lower.contains("dvorak") {
        "DVK".into()
    } else if lower.contains("colemak") {
        "CLM".into()
    } else {
        layout.chars().filter(|c| c.is_ascii_alphanumeric()).take(4).collect::<String>().to_uppercase()
    }
}

fn describe(h: HKL) -> (Layout, String) {
    let raw = h.0 as isize;
    let langid = (raw as usize & 0xFFFF) as u32;
    let mut code = locale_info(langid, LOCALE_SISO639LANGNAME2).to_uppercase();
    if code.is_empty() {
        code = format!("{:04X}", langid);
    }
    let mut lang_name = locale_info(langid, LOCALE_SLOCALIZEDDISPLAYNAME);
    if lang_name.is_empty() {
        lang_name = code.clone();
    }
    let layout = layout_text(raw);
    let name = if !layout.is_empty() { format!("{lang_name} — {layout}") } else { lang_name };
    (Layout { hkl: raw, code, name }, layout)
}

/// Reads the installed keyboard layouts and the one used by `target` (or the foreground window).
pub fn read(target: isize) -> Keyboard {
    let count = unsafe { GetKeyboardLayoutList(None) };
    let mut raw_layouts: Vec<(Layout, String)> = Vec::new();
    if count > 0 {
        let mut list = vec![HKL::default(); count as usize];
        let got = unsafe { GetKeyboardLayoutList(Some(&mut list)) };
        for &h in list.iter().take(got.max(0) as usize) {
            let entry = describe(h);
            if !raw_layouts.iter().any(|(x, _)| x.hkl == entry.0.hkl) {
                raw_layouts.push(entry);
            }
        }
    }

    // If multiple layouts share the same language code (e.g. two ENG layouts: US and US-International),
    // replace the duplicate code with a short layout tag so they are easy to tell apart on the bar.
    let codes: Vec<String> = raw_layouts.iter().map(|(l, _)| l.code.clone()).collect();
    let layouts = raw_layouts
        .into_iter()
        .map(|(mut l, lt)| {
            let dup = codes.iter().filter(|c| **c == l.code).count() > 1;
            if dup && !lt.is_empty() {
                let tag = short_layout(&lt);
                if !tag.is_empty() {
                    l.code = tag;
                }
            }
            l
        })
        .collect();

    let win = if target != 0 { hwnd(target) } else { unsafe { GetForegroundWindow() } };
    let tid = if !win.is_invalid() { unsafe { GetWindowThreadProcessId(win, None) } } else { 0 };
    let current = unsafe { GetKeyboardLayout(tid) }.0 as isize;
    Keyboard { layouts, current }
}

/// Asks `target` (or the current foreground window) to switch to `hkl`.
pub fn set(target: isize, hkl: isize) -> bool {
    let win = if target != 0 { hwnd(target) } else { unsafe { GetForegroundWindow() } };
    if win.is_invalid() {
        return false;
    }
    unsafe { PostMessageW(Some(win), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(hkl)).is_ok() }
}
