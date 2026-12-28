//! Interactive disk usage treemap panel.
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::i18n::tr;
use smooth_core::storage::{self, Block, Part, HEAD};
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const TOP: f32 = 46.0;
const FOOT: f32 = 46.0;
const METER: f32 = 120.0;
const CRUMBS: usize = 4;
const RADIUS: [f32; 3] = [8.0, 6.0, 4.0];
const NAMED: (f32, f32) = (64.0, 26.0);
const MEASURED: f32 = 44.0;
const GREY: u32 = 0x7b8794;
const HUES: [u32; 10] = [0x3b82f6, 0x10b981, 0xf59e0b, 0x8b5cf6, 0xec4899, 0x14b8a6, 0xf97316, 0x6366f1, 0x84cc16, 0x06b6d4];

pub fn dims(ctx: Ctx) -> (f32, f32) {
    ((ctx.w * 0.78).clamp(640.0, 1080.0), (ctx.h * 0.74).clamp(440.0, 740.0))
}

pub fn size(_st: &State, ctx: Ctx) -> (f32, f32) {
    dims(ctx)
}

pub fn map_area(ctx: Ctx) -> Rect {
    let (w, h) = dims(ctx);
    rect(PAD, PAD + TOP, w - 2.0 * PAD, h - 2.0 * PAD - TOP - FOOT)
}

pub fn name(path: &str) -> &str {
    let trimmed = path.trim_end_matches('\\');
    trimmed.rsplit_once('\\').map_or(trimmed, |p| p.1)
}

pub fn is_bin(path: &str) -> bool {
    let low = path.trim_end_matches('\\').to_lowercase();
    low.ends_with(r"\$recycle.bin")
}

pub fn in_bin(path: &str) -> bool {
    path.to_lowercase().contains(r"\$recycle.bin\")
}

pub fn can_go(path: &str) -> bool {
    let win = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    !path.is_empty() && !is_bin(path) && !in_bin(path) && !storage::guarded(path, &win)
}

fn shown(path: &str) -> &str {
    if is_bin(path) {
        tr("Recycle bin")
    } else {
        name(path)
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.storage;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(TOP);
    head.h = 34.0;
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.icon_button(head.cut_right(36.0).center(32.0, 32.0), g::RESTART, tr("Read again"), Act::Storage(s.letter, s.path.clone())).tip = Some(tr("Read again").into());
    head.cut_right(8.0);
    let disk = st.stats.disks.iter().find(|d| d.letter == s.letter);
    if let Some(d) = disk {
        let t = format!("{} {}, {} {}", bytes(d.total.saturating_sub(d.free)), tr("used"), bytes(d.free), tr("free"));
        let v = 1.0 - d.free as f32 / d.total.max(1) as f32;
        let w = ui.p.measure(&t, 12.5, 400) + 6.0;
        ui.right(&t, head.cut_right(w), 12.5, 400, c.dim);
        head.cut_right(8.0);
        let r = head.cut_right(METER.min(head.w * 0.2));
        let b = r.center(r.w, 8.0);
        ui.p.fill(b, 4.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(8.0), b.h), 4.0, super::bar::load_color(&c, v));
        head.cut_right(14.0);
    }
    let w = ui.p.measure(tr("Storage"), 17.0, 600) + 18.0;
    ui.text(tr("Storage"), head.cut_left(w), 17.0, 600, c.text);
    if st.stats.disks.len() > 1 {
        let drives: Vec<_> = st.stats.disks.iter().map(|d| (format!("{}:", d.letter), d.letter == s.letter, Act::Storage(d.letter, format!("{}:\\", d.letter)))).collect();
        ui.segments(head.cut_left(drives.len() as f32 * 48.0).center(drives.len() as f32 * 48.0, 32.0), &drives);
        head.cut_left(14.0);
    }
    if s.map.is_some() {
        crumbs(ui, head);
    }
    let foot = a.cut_bottom(FOOT);
    match &s.map {
        Some(m) if !m.blocks.is_empty() => {
            ui.out.body = Some((a, a.h));
            footer(ui, foot);
        }
        Some(m) if m.path.len() > 3 || m.size > 0 => ui.empty(a, g::FOLDER, tr("This folder is empty"), ""),
        Some(_) => ui.empty(a, g::DISK, tr("This drive could not be read"), ""),
        None => {
            let q = a.center(320.0, 56.0);
            ui.center(&tr("Scanning {}, please wait…").replace("{}", &s.path), rect(q.x, q.y, q.w, 24.0), 14.0, 600, c.text);
            ui.center(tr("Large drives can take a few seconds"), rect(q.x, q.y + 28.0, q.w, 18.0), 12.0, 400, c.dim);
        }
    }
}

fn crumbs(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.storage;
    let parts: Vec<&str> = s.path.split('\\').filter(|p| !p.is_empty()).collect();
    let skipped = parts.len().saturating_sub(CRUMBS);
    let mut path = String::new();
    for (i, p) in parts.iter().enumerate() {
        path = if i == 0 { format!("{p}\\") } else { format!("{}\\{p}", path.trim_end_matches('\\')) };
        if i > 0 && i <= skipped {
            if i == 1 {
                ui.center("…", a.cut_left(24.0), 12.5, 400, c.faint);
            }
            continue;
        }
        if i > 0 {
            ui.p.icon(g::RIGHT, a.cut_left(14.0), 9.0, c.faint);
        }
        let last = i + 1 == parts.len();
        let w = (ui.p.measure(p, 12.5, if last { 600 } else { 400 }) + 14.0).min(190.0);
        if a.w < w {
            return;
        }
        let r = a.cut_left(w).center(w, 26.0);
        if !last {
            ui.spot(r, p, 9.0, Act::Storage(s.letter, path.clone()));
        }
        ui.center(p, r.inset(4.0, 0.0), 12.5, if last { 600 } else { 400 }, if last { c.text } else { c.dim });
    }
}

fn footer(ui: &mut Ui, foot: Rect) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.storage;
    let path = s.chosen.as_deref().unwrap_or(s.path.as_str());
    if path.is_empty() {
        return;
    }
    let mut a = foot;
    a.cut_top(foot.h - 34.0);
    let bin = is_bin(path);
    let open = if bin { "shell:RecycleBinFolder" } else { path };
    let mut buttons = vec![(tr("Open"), Kind::Primary, Act::Url(open.into()))];
    if !bin && path.len() > 3 {
        buttons.push((tr("Show in folder"), Kind::Normal, Act::Reveal(path.into())));
    }
    for (label, kind, act) in buttons {
        let w = ui.p.measure(label, 13.0, 600) + 32.0;
        ui.button(a.cut_left(w), None, label, kind, act);
        a.cut_left(8.0);
    }
    if can_go(path) {
        let label = tr("Move to the recycle bin");
        let w = ui.p.measure(label, 13.0, 600) + 32.0;
        let r = a.cut_left(w);
        ui.p.fill(r, 17.0, c.bad.alpha(0.16));
        ui.center(label, r, 13.0, 600, c.bad);
        ui.spot(r, label, 17.0, Act::Recycle(path.into()));
        a.cut_left(8.0);
    }
    a.cut_left(10.0);
    let size = match (&s.chosen, &s.map) {
        (Some(p), Some(m)) => m.blocks.iter().find(|b| b.path == *p).map_or(0, |b| b.size),
        (_, Some(m)) => m.size,
        _ => 0,
    };
    ui.right(&format!("{}   {}", shown(path), bytes(size)), rect(a.x, a.y - 1.0, a.w, 18.0), 12.5, 600, c.text);
    let dir = path.trim_end_matches('\\').rsplit_once('\\').map_or("", |d| d.0);
    ui.right(dir, rect(a.x, a.y + 17.0, a.w, 16.0), 11.5, 400, c.faint);
}

fn ink(b: &Block, dark: bool, base: Color) -> Color {
    let depth = b.depth.min(5) as f32;
    let part = match (b.leaf, dark) {
        (true, true) => 0.62,
        (true, false) => 0.5,
        (false, true) => 0.16 + 0.045 * depth,
        (false, false) => 0.1 + 0.05 * depth,
    };
    base.mix(rgb(HUES.get(b.hue).copied().unwrap_or(GREY)), part)
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(m) = &st.storage.map else { return };
    let base = c.solid.alpha(1.0);
    let bright = if c.dark { Color::WHITE } else { c.text };
    for b in m.blocks.iter().filter(|b| !in_bin(&b.path)) {
        let r = b.r;
        let q = RADIUS[(b.depth - 1).min(2)].min(r.w.min(r.h) * 0.22);
        let label = match b.part {
            Part::Free => tr("Free"),
            Part::Other => tr("System data"),
            _ => shown(&b.path),
        };
        let leaf = b.leaf || is_bin(&b.path);
        let named = r.w > NAMED.0 && r.h > NAMED.1;
        if let Part::File | Part::Folder = b.part {
            let act = if b.part == Part::Folder && !is_bin(&b.path) { Act::Storage(m.letter, b.path.clone()) } else { Act::StorageChoose(b.path.clone()) };
            let s = ui.spot(r, label, q, act);
            s.tip = Some(format!("{label}   {}", bytes(b.size)));
        }
        if b.part == Part::Other {
            let s = ui.spot(r, label, q, Act::None);
            s.glow = None;
            s.tip = Some(tr("Folders locked by Windows or system files").into());
        }
        let made = matches!(b.part, Part::Free | Part::Other);
        let fill = if made { c.card } else { ink(&Block { leaf, ..b.clone() }, c.dark, base) };
        ui.p.fill(r, q, fill);
        if st.storage.chosen.as_ref() == Some(&b.path) {
            ui.p.stroke(r, q, 2.0, c.accent);
        }
        if !leaf {
            let mut h = rect(r.x + 6.0, r.y, r.w - 12.0, HEAD);
            if h.w > 110.0 {
                ui.right(&bytes(b.size), h.cut_right(58.0), 10.5, 400, bright.alpha(0.68));
            }
            ui.text(label, h, 11.0, 600, bright);
        } else if named {
            let ink = if made { c.dim } else { bright };
            let two = r.h > MEASURED;
            let t = r.center(r.w - 10.0, if two { 30.0 } else { 15.0 });
            ui.center(label, rect(t.x, t.y, t.w, 15.0), 11.0, 600, ink);
            if two {
                ui.center(&bytes(b.size), rect(t.x, t.y + 15.0, t.w, 15.0), 10.5, 400, ink.alpha(ink.a * 0.75));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_bin_and_names_are_told_apart() {
        assert!(is_bin(r"C:\$Recycle.Bin") && !in_bin(r"C:\$Recycle.Bin"));
        assert!(in_bin(r"D:\$RECYCLE.BIN\S-1-5") && !is_bin(r"D:\$RECYCLE.BIN\S-1-5"));
        assert!(!is_bin("C:\\") && !in_bin(r"C:\żółw"));
        assert_eq!([name(r"C:\Games\Old game\"), name("C:\\")], ["Old game", "C:"]);
    }
}
