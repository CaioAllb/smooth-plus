//! The panels that open above the smaller islands.
use super::bar::*;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::config::{Count, Island, Seat};
use smooth_core::date::{span, Date, DAY};
use smooth_core::i18n::{capital, plural, tr, weekday, weekday_short};
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd, Player};
use smooth_platform::wins::Win;

const PAD: f32 = 18.0;
const TOP: usize = 6;
const TRANSPORT: f32 = 44.0;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => (400.0, 376.0),
        What::Windows(id) => {
            let n = st.windows_on(id, ctx.monitor).len().max(1);
            let cols = n.min(4) as f32;
            let keys = if preview_player(st, id).is_some() { TRANSPORT } else { 0.0 };
            (cols * 236.0 + 20.0, (n.div_ceil(4) as f32 * 176.0 + 20.0 + keys).min(max))
        }
        What::Widget(i) => match i {
            Island::Memory | Island::Cpu => (340.0, PAD * 2.0 + 30.0 + 92.0 + 34.0 + TOP as f32 * 38.0),
            Island::Network => (340.0, PAD * 2.0 + 30.0 + 150.0 + 66.0),
            Island::Disk => (330.0, PAD * 2.0 + 34.0 + st.stats.disks.len().max(1) as f32 * 72.0 + 40.0),
            Island::Ai => (440.0, (PAD * 2.0 + 38.0 + plans_height(st)).min(max).min(640.0)),
            Island::Github => (400.0, 260.0),
            Island::ScreenTime => (350.0, PAD * 2.0 + 40.0 + 60.0 + 118.0 + 8.0 + 6.0 * 38.0),
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Widgets => {
                let h = if st.widgets.is_empty() { 150.0 } else { (PAD * 2.0 + 38.0 + st.widgets.len() as f32 * 44.0).min(max) };
                (340.0, h)
            }
            Island::Apps => {
                let n = st.tasks_on(ctx.monitor).len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * 84.0 + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        What::Folder(fid) => {
            let n = st.cfg.bar.folders.iter().find(|f| &f.id == fid).map_or(0, |f| f.apps.len());
            if n == 0 {
                (300.0, 160.0)
            } else {
                let cols = n.clamp(3, 4) as f32;
                let rows = n.div_ceil(4) as f32;
                (cols * 86.0 + 36.0, (PAD * 2.0 + 36.0 + rows * 86.0).min(max))
            }
        }
        _ => (300.0, 200.0),
    }
}

fn title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let mut h = a.cut_top(24.0);
    a.cut_top(6.0);
    let w = ui.p.measure(right, 12.5, 400) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 400, ui.c.dim);
    ui.text(s, h, 15.0, 600, ui.c.text);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Weather => return weather(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Folder(fid) => return folder_panel(ui, a, fid),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false, None);
            }
            return;
        }
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            title(ui, &mut a, tr("Memory"), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            big(ui, &mut a, v, tr("in use"));
            top(ui, a, true);
        }
        Island::Cpu => {
            title(ui, &mut a, tr("Processor"), "");
            let mut r = a.cut_top(80.0);
            a.cut_top(12.0);
            ui.card(r);
            r = r.inset(14.0, 12.0);
            ui.text(&percent(st.stats.cpu), r.cut_left(86.0), 26.0, 600, c.text);
            let mut h: Vec<f32> = st.cpu.iter().copied().collect();
            while h.len() < 60 {
                h.insert(0, 0.0);
            }
            ui.p.chart(r, &h, 2.0, load_color(&c, st.stats.cpu), true);
            top(ui, a, false);
        }
        Island::Network => {
            title(ui, &mut a, tr("Network"), if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name });
            let r = a.cut_top(138.0);
            a.cut_top(12.0);
            ui.card(r);
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            for (k, col) in [(0, c.accent), (1, c.good)] {
                let mut h: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                while h.len() < 60 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(r.inset(12.0, 16.0), &h, 2.0, col, k == 0);
            }
            ui.right(&speed(peak as f64), rect(r.x, r.y + 5.0, r.w - 10.0, 14.0), 10.5, 400, c.faint);
            for (r, (l, v, col)) in a.columns(2, 10.0).into_iter().zip([(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)]) {
                ui.card(r);
                ui.p.circle(r.x + 17.0, r.y + 21.0, 4.0, col);
                ui.text(l, rect(r.x + 28.0, r.y + 11.0, r.w - 34.0, 18.0), 12.0, 400, c.dim);
                ui.text(&speed(v), rect(r.x + 14.0, r.y + 31.0, r.w - 20.0, 22.0), 15.0, 600, c.text);
            }
        }
        Island::Disk => {
            title(ui, &mut a, tr("Disks"), "");
            a.cut_top(4.0);
            for d in &st.stats.disks {
                let r = a.cut_top(72.0).inset(0.0, 4.0);
                ui.card(r);
                let mut q = r.inset(14.0, 11.0);
                let name = if d.label.is_empty() { format!("{} {}:", tr("Disk"), d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
                let mut t = q.cut_top(20.0);
                ui.right(&format!("{} {} · {} {}", percent(d.busy), tr("active"), bytes(d.free), tr("free")), t.cut_right(180.0), 12.0, 400, c.dim);
                ui.text(&name, t, 13.0, 600, c.text);
                let b = rect(q.x, q.bottom() - 10.0, q.w, 7.0);
                let v = 1.0 - d.free as f32 / d.total.max(1) as f32;
                ui.p.fill(b, 3.5, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(7.0), b.h), 3.5, load_color(&c, v));
                ui.spot(r, &name, 16.0, Act::Url(format!("{}:\\", d.letter)));
            }
            a.cut_top(6.0);
            let cols = a.cut_top(34.0).columns(2, 8.0);
            let own = std::env::var("SystemDrive").ok().and_then(|d| d.chars().next()).unwrap_or('C');
            ui.button(cols[0], None, tr("Storage map"), Kind::Primary, Act::Storage(own, format!("{own}:\\")));
            ui.button(cols[1], None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::Ai => limits(ui, a),
        Island::Github => github(ui, a),
        Island::Widgets => custom_widgets(ui, a),
        Island::ScreenTime => screen(ui, a),
        Island::Wallpaper => {
            title(ui, &mut a, tr("Wallpaper"), "");
            a.cut_top(4.0);
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(10.0);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * 88.0));
        }
        Island::Apps => {
            let tasks = st.tasks_on(ui.ctx.monitor);
            let rest = &tasks[ui.ctx.apps.min(tasks.len())..];
            for (n, t) in rest.iter().enumerate() {
                let r = rect(12.0 + (n % 5) as f32 * 84.0, 12.0 + (n / 5) as f32 * 86.0, 84.0, 86.0).inset(2.0, 2.0);
                let name = st.app_name(&t.id);
                let s = ui.spot(r, &name, 14.0, Act::App(t.id.clone()));
                s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
                let ir = rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0);
                if st.cfg.bar.squircle_icons {
                    let (top, bot, pad) = app_tile(&t.id, &name, c.dark);
                    draw_tile(ui.p, ir, top, bot, pad, |inside, rad| match st.icon(&t.id) {
                        Some(b) if pad == 0.0 => ui.p.image(&b, inside, rad, 1.0),
                        Some(b) => ui.p.image_fit(&b, inside, 1.0),
                        None => letter(ui.p, &c, &name, inside),
                    });
                } else {
                    ui.picture(&IconRef::App(t.id.clone()), ir);
                }
                ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
                if !t.windows.is_empty() {
                    let col = if st.alert(t) { c.warn } else { c.accent };
                    ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
                }
            }
        }
        _ => {}
    }
}

fn big(ui: &mut Ui, a: &mut Rect, v: f32, what: &str) {
    let c = ui.c;
    let r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    let mut q = r.inset(16.0, 0.0);
    let ring = q.cut_left(56.0);
    ui.p.ring(ring.cx(), ring.cy(), 24.0, 6.0, v, load_color(&c, v), c.track);
    q.cut_left(16.0);
    ui.text(&percent(v), rect(q.x, q.cy() - 25.0, q.w, 32.0), 26.0, 600, c.text);
    ui.text(what, rect(q.x, q.cy() + 7.0, q.w, 18.0), 12.5, 400, c.dim);
}

/// Small loads with a digit after the point, or everything would be 0%.
fn share(v: f32) -> String {
    let p = v * 100.0;
    let s = if p < 9.95 { format!("{p:.1}%") } else { format!("{p:.0}%") };
    if smooth_core::i18n::polish() {
        s.replace('.', ",")
    } else {
        s
    }
}
fn top(ui: &mut Ui, mut a: Rect, memory: bool) {
    let (st, c) = (ui.st, ui.c);
    ui.text(if memory { tr("Takes the most memory") } else { tr("Works the hardest") }, a.cut_top(28.0), 12.5, 600, c.dim);
    a.cut_top(6.0);
    for p in st.top.iter().take(TOP) {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&if memory { bytes(p.memory) } else { share(p.cpu) }, r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&p.exe), r, 13.0, 400, c.text);
    }
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(60.0), Ui::style(42.0, 400, c.text, smooth_compose::Align::Left));
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), 38.0, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), 15.0, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(8.0);
    let row = a.cut_top(24.0).columns(3, 4.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Feels like"), degrees(st, w.feels)), (tr("Wind"), format!("{:.0} km/h", w.wind)), (tr("Humidity"), format!("{:.0}%", w.humidity))]) {
        let lw = ui.p.measure(l, 12.0, 400) + 5.0;
        ui.text(l, r, 12.0, 400, c.faint);
        ui.text(&v, rect(r.x + lw, r.y, r.w - lw, r.h), 12.0, 600, c.dim);
    }
    a.cut_top(10.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    for (r, (h, t, s, rain)) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
        ui.p.text(sky_glyph(*s, (6..21).contains(h)), rect(r.x, r.y + 18.0, r.w, 24.0), Ui::style(17.0, 400, c.text, smooth_compose::Align::Center));
        ui.center(&degrees(st, *t), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&if *rain >= 10.0 { format!("{rain:.0}%") } else { String::new() }, rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.accent);
    }
    a.cut_top(10.0);
    let (lo, hi) = w.days.iter().take(5).fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
    for (n, (d, l, h, s)) in w.days.iter().take(5).enumerate() {
        let mut r = a.cut_top(27.0);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.weekday())) };
        ui.text(&name, r.cut_left(108.0), 13.0, 400, c.text);
        ui.p.text(sky_glyph(*s, true), r.cut_left(34.0), Ui::style(15.0, 400, c.text, smooth_compose::Align::Center));
        ui.right(&degrees(st, *l), r.cut_left(38.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, *h), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (l - lo) / k, b.y, (b.w * (h - l) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words.
pub fn window_name(w: &Window) -> String {
    match w.length / DAY {
        _ if !w.label.is_empty() => &w.label,
        _ if w.length == 0 => tr("Limit"),
        0 | 1 => tr("Session"),
        2..=10 => tr("Week"),
        _ => tr("Month"),
    }
    .to_string()
}
/// The accounts of the panel.
fn plans(st: &State) -> impl Iterator<Item = &Plan> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 != Seat::Hidden).map(|x| x.0)
}
const AI_HEAD: f32 = 44.0;
const AI_RING: f32 = 96.0;
const LIMIT: f32 = 38.0;
const LINE: f32 = 22.0;

/// Picks the outer (longest/primary) and inner (shortest/session) windows from a plan.
fn pair_windows(p: &Plan, now: i64) -> (Option<Window>, Option<Window>, Vec<Window>) {
    let cur: Vec<Window> = p.windows.iter().map(|w| w.current(now)).collect();
    if cur.is_empty() {
        return (None, None, vec![]);
    }
    if cur.len() == 1 {
        return (Some(cur[0].clone()), None, vec![]);
    }
    let mut order: Vec<usize> = (0..cur.len()).collect();
    order.sort_by_key(|&i| (!cur[i].label.is_empty(), std::cmp::Reverse(cur[i].length)));
    let outer_i = order[0];
    let inner_i = order[1];
    let rest = cur.iter().enumerate().filter(|(i, _)| *i != outer_i && *i != inner_i).map(|(_, w)| w.clone()).collect();
    (Some(cur[outer_i].clone()), Some(cur[inner_i].clone()), rest)
}

/// Pace note for the bottom of a plan card.
fn pace_note(p: &Plan, now: i64) -> Option<(String, bool)> {
    let (outer, inner, _) = pair_windows(p, now);
    // Warn first if any window is on track to run out before reset.
    let soon = p.windows.iter().filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    if let Some((s, w)) = soon.min_by_key(|s| s.0) {
        return Some((format!("{}: {}", window_name(w), tr("At this pace runs out in {}.").replace("{}", &span(s))), true));
    }
    // Otherwise show the projected end % for the primary (longest) window.
    let w = outer.or(inner)?;
    let g = w.gone(now)?;
    if g > 0.05 && w.used > 1.0 {
        let est = (w.used / g).round().clamp(0.0, 999.0) as u32;
        return Some((tr("At this pace it ends at about {}.").replace("{}", &format!("{est}%")), false));
    }
    None
}

const CLAUDE_ROW: f32 = 60.0;
const DIVIDER: f32 = 17.0;

fn has_claude(st: &State) -> bool {
    plans(st).any(|p| p.maker.to_ascii_lowercase().contains("claude"))
}

fn plan_height(p: &Plan, now: i64) -> f32 {
    let (_, _, rest) = pair_windows(p, now);
    let note = pace_note(p, now).is_some() as u8;
    let spare = (p.spare > 0) as u8;
    let extra_h = if rest.is_empty() { 0.0 } else { 8.0 + rest.len() as f32 * LIMIT };
    let foot_h = if note + spare > 0 { 8.0 + (note + spare) as f32 * LINE } else { 0.0 };
    AI_HEAD + 14.0 + AI_RING + extra_h + foot_h + 6.0
}

fn plans_height(st: &State) -> f32 {
    let all: Vec<_> = plans(st).collect();
    let mut h: f32 = all.iter().map(|p| plan_height(p, utc(st))).sum();
    if all.len() > 1 {
        h += (all.len() - 1) as f32 * DIVIDER;
    }
    if !has_claude(st) {
        if !all.is_empty() {
            h += DIVIDER;
        }
        h += CLAUDE_ROW;
    }
    h
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let gear = rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0);
    let what = if st.cfg.ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    let w = ui.p.measure(tr("AI limits"), 15.0, 600) + 9.0;
    ui.text(what, rect(a.x + w, a.y + 1.0, a.w - w - 30.0, 24.0), 12.5, 400, ui.c.faint);
    title(ui, &mut a, tr("AI limits"), "");
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
    a.cut_top(6.0);
    ui.out.body = Some((a, plans_height(st)));
}

fn claude_row(ui: &mut Ui, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let badge = r.cut_left(40.0).center(40.0, 40.0);
    provider_icon(ui, "Claude", badge);
    r.cut_left(12.0);
    if !st.claude_ready {
        let btn = r.cut_right(92.0).center(92.0, 32.0);
        ui.button(btn, None, tr("Connect"), Kind::Primary, Act::ClaudeSetup);
        r.cut_right(10.0);
    }
    let mut top = r.cut_top(24.0);
    let nw = ui.p.measure("Claude", 16.5, 600) + 2.0;
    ui.text("Claude", top.cut_left(nw), 16.5, 600, c.text);
    top.cut_left(8.0);
    let pill_txt = if st.claude_ready { tr("Connected") } else { "Code" };
    let pw = ui.p.measure(pill_txt, 11.5, 500) + 16.0;
    if pw <= top.w {
        let pill = rect(top.x, top.y + 2.0, pw, 20.0);
        ui.p.fill(pill, 10.0, c.text.alpha(0.1));
        ui.center(pill_txt, pill, 11.5, 500, c.dim);
    }
    let sub = if st.claude_ready { tr("Limits appear after its next answer") } else { tr("Connect Claude Code to see limits") };
    ui.text(sub, r, 12.0, 400, c.faint);
}

fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    let mut q = r;

    // Header: rounded brand badge + name + optional pill + subtitle
    let mut h = q.cut_top(AI_HEAD);
    let badge = h.cut_left(40.0).center(40.0, 40.0);
    provider_icon(ui, &p.maker, badge);
    h.cut_left(12.0);
    let mut top_row = h.cut_top(24.0);
    let nw = ui.p.measure(&p.name, 16.5, 600).min(top_row.w) + 2.0;
    ui.text(&p.name, top_row.cut_left(nw), 16.5, 600, c.text);
    if !p.maker.is_empty() && p.maker != p.name {
        top_row.cut_left(8.0);
        let pw = ui.p.measure(&p.maker, 11.5, 500) + 16.0;
        if pw <= top_row.w {
            let pill = rect(top_row.x, top_row.y + 2.0, pw, 20.0);
            ui.p.fill(pill, 10.0, c.text.alpha(0.1));
            ui.center(&p.maker, pill, 11.5, 500, c.dim);
        }
    }
    let sub = if now - p.seen > 60 { tr("Plan limits, updated {} ago").replace("{}", &span(now - p.seen)) } else { tr("Plan limits").into() };
    ui.text(&sub, h, 12.0, 400, c.faint);

    q.cut_top(14.0);

    // Main section: concentric dual rings on left + legend breakdown on right
    let (outer, inner, rest) = pair_windows(p, now);
    let mut main_row = q.cut_top(AI_RING);
    let ring_box = main_row.cut_left(96.0);
    let outer_col_base = c.accent;
    let inner_col_base = c.accent.mix(c.text, 0.45);

    if let Some(o) = &outer {
        let ov = (o.used / 100.0).clamp(0.0, 1.0);
        let outer_col = if ov > 0.8 { load_color(&c, ov) } else { outer_col_base };
        ui.p.ring(ring_box.cx(), ring_box.cy(), 41.0, 8.5, ov, outer_col, c.track);
        if let Some(i) = &inner {
            let iv = (i.used / 100.0).clamp(0.0, 1.0);
            let inner_col = if iv > 0.8 { load_color(&c, iv) } else { inner_col_base };
            ui.p.ring(ring_box.cx(), ring_box.cy(), 29.0, 7.5, iv, inner_col, c.track.alpha(0.8));
        }
        let shown_center = st.cfg.ai.shown(ov);
        let num = format!("{}", (shown_center * 100.0).round() as u32);
        ui.center(&num, rect(ring_box.x, ring_box.cy() - 16.0, ring_box.w, 22.0), 19.0, 700, if ov > 0.8 { load_color(&c, ov) } else { c.text });
        let tag = if st.cfg.ai.count == Count::Left { tr("LEFT") } else { tr("USED") };
        ui.center(tag, rect(ring_box.x, ring_box.cy() + 5.0, ring_box.w, 12.0), 8.5, 600, c.dim);
    }

    main_row.cut_left(16.0);
    let row_h = 26.0;
    let mut legend = rect(main_row.x, main_row.cy() - (if inner.is_some() { 1.5 } else { 1.0 }) * row_h, main_row.w, 3.0 * row_h);

    let draw_legend = |area: Rect, dot: Color, label: &str, pct: &str, right_txt: &str, pct_col: Color| {
        let mut r = area;
        ui.p.circle(r.x + 5.0, r.cy(), 4.5, dot);
        r.cut_left(16.0);
        let lw = ui.p.measure(label, 13.0, 600) + 8.0;
        ui.text(label, r.cut_left(lw), 13.0, 600, c.text);
        let pw = ui.p.measure(pct, 13.0, 600) + 6.0;
        ui.text(pct, r.cut_left(pw), 13.0, 600, pct_col);
        if !right_txt.is_empty() {
            ui.right(right_txt, r, 11.5, 400, c.faint);
        }
    };

    let reset_label = |w: &Window| -> String {
        let left = w.resets_at - now;
        match left {
            _ if w.resets_at == 0 => String::new(),
            1.. => format!("{} {}", tr("resets in"), span(left)),
            _ => tr("just reset").into(),
        }
    };

    if let Some(o) = &outer {
        let ov = (o.used / 100.0).clamp(0.0, 1.0);
        let dot = if ov > 0.8 { load_color(&c, ov) } else { outer_col_base };
        let col = if ov > 0.8 { load_color(&c, ov) } else { c.text };
        draw_legend(legend.cut_top(row_h), dot, &window_name(o), &percent(ov), &reset_label(o), col);
    }
    if let Some(i) = &inner {
        let iv = (i.used / 100.0).clamp(0.0, 1.0);
        let dot = if iv > 0.8 { load_color(&c, iv) } else { inner_col_base };
        let col = if iv > 0.8 { load_color(&c, iv) } else { c.text };
        draw_legend(legend.cut_top(row_h), dot, &window_name(i), &percent(iv), &reset_label(i), col);
    }
    if let Some(o) = &outer {
        let ov = (o.used / 100.0).clamp(0.0, 1.0);
        let rem = (1.0 - ov).max(0.0);
        let per_day = if o.resets_at > now && o.length >= 2 * DAY {
            let days = (o.resets_at - now) as f32 / DAY as f32;
            let daily = (rem * 100.0 / days.max(0.25)).round() as u32;
            tr("about {} a day until then").replace("{}", &format!("{daily}%"))
        } else {
            String::new()
        };
        let (lbl, val) = if st.cfg.ai.count == Count::Left { (tr("Left"), percent(rem)) } else { (tr("Used"), percent(ov)) };
        draw_legend(legend.cut_top(row_h), c.track.mix(c.text, 0.2), lbl, &val, &per_day, c.dim);
    }

    // Extra windows (3rd+ limit, e.g. per-model quotas) as compact bars
    if !rest.is_empty() {
        q.cut_top(8.0);
        for w in &rest {
            let mut l = q.cut_top(LIMIT);
            let v = (w.used / 100.0).clamp(0.0, 1.0);
            let shown = st.cfg.ai.shown(v);
            let mut t = l.cut_top(18.0);
            ui.right(&percent(shown), t.cut_right(42.0), 12.5, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
            let when = reset_label(w);
            let long = ui.p.measure(&when, 11.5, 400) + 6.0;
            ui.right(&when, t.cut_right(long), 11.5, 400, c.faint);
            ui.text(&window_name(w), t, 12.5, 400, c.dim);
            let bar = rect(l.x, l.y + 4.0, l.w, 6.0);
            ui.p.fill(bar, 3.0, load_track(&c, v));
            if shown > 0.0 {
                ui.p.fill(rect(bar.x, bar.y, (bar.w * shown.min(1.0)).max(6.0), 6.0), 3.0, load_color(&c, v));
            }
        }
    }

    // Pace projection & manual resets footer
    let note = pace_note(p, now);
    if note.is_some() || p.spare > 0 {
        q.cut_top(8.0);
        if let Some((text, warn)) = note {
            ui.text(&text, q.cut_top(LINE), 12.0, 400, if warn { c.warn } else { c.dim });
        }
        if p.spare > 0 {
            ui.text(
                &plural(p.spare as u64, "reset left to use", "resets left to use", ["reset do wykorzystania", "resety do wykorzystania", "resetów do wykorzystania"]),
                q.cut_top(LINE),
                12.0,
                400,
                c.dim,
            );
        }
    }
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let user = &st.cfg.feeds.github;
    title(ui, &mut a, "GitHub", user);
    if user.is_empty() || st.github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| st.github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let row = a.cut_top(56.0).columns(3, 8.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Today"), sum(1)), (tr("Week"), sum(7)), (tr("Streak"), streak(st, today))]) {
        ui.card(r);
        ui.text(&v.to_string(), rect(r.x + 13.0, r.y + 7.0, r.w - 20.0, 24.0), 18.0, 600, c.text);
        ui.text(l, rect(r.x + 13.0, r.y + 31.0, r.w - 20.0, 16.0), 11.5, 400, c.dim);
    }
    a.cut_top(12.0);
    let weeks = 24;
    let first = today.week_start(st.cfg.general.week_starts_monday).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in &st.github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, Act::Url(format!("https://github.com/{user}"))).glow = None;
}
fn streak(st: &State, today: Date) -> u64 {
    let n = |d: Date| st.github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

fn custom_widgets(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    title(ui, &mut a, tr("Widgets"), "");
    if st.widgets.is_empty() {
        ui.empty(a, g::CODE, tr("No custom widgets"), tr("Add [[widgets]] entries in config.toml"));
        return;
    }
    a.cut_top(4.0);
    for (name, val, link) in &st.widgets {
        let r = a.cut_top(40.0);
        a.cut_top(4.0);
        ui.card(r);
        let q = r.inset(14.0, 0.0);
        let vw = (ui.p.measure(val, 13.5, 600) + 12.0).min(q.w * 0.55);
        let mut row = q;
        ui.right(val, row.cut_right(vw), 13.5, 600, c.text);
        ui.text(name, row, 13.0, 400, c.dim);
        let act = if link.is_empty() { Act::Copy(val.clone()) } else { Act::Url(link.clone()) };
        ui.spot(r, name, 12.0, act);
    }
}

pub fn draw_drag_icon(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let r = ui.p.area().inset(6.0, 6.0);
    let name = st.app_name(id);
    let key = st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    if st.cfg.bar.squircle_icons {
        let (top, bot, pad) = app_tile(id, &name, c.dark);
        draw_tile(ui.p, r, top, bot, pad, |inside, rad| match st.icon(key) {
            Some(b) if pad == 0.0 => ui.p.image(&b, inside, rad, 1.0),
            Some(b) => ui.p.image_fit(&b, inside, 1.0),
            None => letter(ui.p, &c, &name, inside),
        });
    } else {
        ui.picture(&IconRef::App(key.into()), r);
    }
}

fn folder_panel(ui: &mut Ui, mut a: Rect, fid: &str) {
    let (st, c) = (ui.st, ui.c);
    let Some(fd) = st.cfg.bar.folders.iter().find(|f| f.id == fid).cloned() else { return };
    let mut head = a.cut_top(30.0);
    ui.icon_button(head.cut_right(26.0).center(24.0, 24.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(6.0);
    if st.field == Some(Field::FolderName) {
        ui.p.fill(head, 8.0, c.card);
        ui.p.stroke(head, 8.0, 1.5, c.accent);
        ui.spot(head, tr("Folder name"), 8.0, Act::Field(Field::FolderName)).role = Role::Field;
        ui.edit(head.inset(8.0, 0.0), Field::FolderName, tr("Folder name"), 14.5);
    } else {
        ui.spot(head, tr("Rename"), 8.0, Act::FolderEditName(fd.id.clone())).tip = Some(tr("Rename").into());
        let tw = ui.p.measure(&fd.name, 15.0, 600).min((head.w - 24.0).max(0.0));
        ui.text(&fd.name, rect(head.x + 2.0, head.y, tw + 2.0, head.h), 15.0, 600, c.text);
        ui.p.icon(g::EDIT, rect(head.x + tw + 8.0, head.y, 14.0, head.h), 12.0, c.faint);
    }
    a.cut_top(8.0);
    if fd.apps.is_empty() {
        ui.empty(a, g::FOLDER, tr("Empty folder"), tr("Right-click an app to add it here"));
        return;
    }
    let cols = fd.apps.len().clamp(3, 4);
    for row in fd.apps.chunks(cols) {
        let rr = a.cut_top(86.0);
        for (id, cell) in row.iter().zip(rr.columns(cols, 2.0)) {
            let r = cell.inset(2.0, 2.0);
            if st.folder_out.as_deref() == Some(id.as_str()) {
                ui.p.fill(r, 14.0, c.bad.alpha(0.22));
                ui.p.stroke(r, 14.0, 2.0, c.bad);
            } else if st.folder_drop.as_deref() == Some(id.as_str()) {
                ui.p.fill(r, 14.0, c.accent.alpha(0.20));
                ui.p.stroke(r, 14.0, 2.0, c.accent);
            }
            let name = st.app_name(id);
            let s = ui.spot(r, &name, 14.0, Act::Launch(id.clone()));
            s.alt = Act::FolderToggleApp(fd.id.clone(), id.clone());
            s.drag = Some(id.clone());
            s.tip = Some(tr("Drag to reorder").into());
            let ir = rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0);
            let key = st.cfg.bar.icons.get(id).map_or(id.as_str(), |s| s.as_str());
            if st.cfg.bar.squircle_icons {
                let (top, bot, pad) = app_tile(id, &name, c.dark);
                draw_tile(ui.p, ir, top, bot, pad, |inside, rad| match st.icon(key) {
                    Some(b) if pad == 0.0 => ui.p.image(&b, inside, rad, 1.0),
                    Some(b) => ui.p.image_fit(&b, inside, 1.0),
                    None => letter(ui.p, &c, &name, inside),
                });
            } else {
                ui.picture(&IconRef::App(key.into()), ir);
            }
            ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
        }
    }
}

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(34.0);
    a.cut_top(6.0);
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => smooth_core::i18n::long_date(day),
    };
    ui.text(tr("Screen time"), h, 15.0, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), 12.5, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(8.0);
    let first = day.week_start(st.cfg.general.week_starts_monday);
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.p.fill(bar, 8.0, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, 8.0, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &format!("{}: {}", weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(38.0), 13.0, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&span(s), r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&id), r, 13.0, 400, c.text);
    }
}

/// A preview represents the whole app. Never guess between two sessions or use the current player as a fallback.
fn preview_player<'a>(st: &'a State, id: &str) -> Option<&'a Player> {
    if !st.cfg.home.media || st.players.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    let mut matches = st.players.iter().filter(|p| smooth_core::tasks::media_owner(&p.app, windows.clone()) == Some(id));
    let p = matches.next()?;
    (matches.next().is_none() && (p.can_prev || p.can_play_pause || p.can_next)).then_some(p)
}

/// All windows of one app, as live pictures.
fn app_windows(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let list = st.windows_on(id, ui.ctx.monitor);
    let mut area = ui.p.area();
    let player = preview_player(st, id);
    if let Some(p) = player {
        let keys = area.cut_bottom(TRANSPORT).offset(0.0, -10.0);
        let cmd = |b| Cmd::Preview(p.key, b);
        let toggle = if p.playing { Button::Pause } else { Button::Play };
        super::home::transport_keys(ui, keys, p.playing, p.can_prev.then(|| cmd(Button::Previous)), p.can_play_pause.then(|| cmd(toggle)), p.can_next.then(|| cmd(Button::Next)));
    }
    let rows = list.len().div_ceil(4).max(1);
    let step = ((area.h - 20.0) / rows as f32).min(176.0);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % 4) as f32 * 236.0, 13.0 + (n / 4) as f32 * step, PREVIEW.0, step - 6.0);
        let on = w.hwnd == st.active;
        if on {
            ui.p.fill(r, 15.0, c.accent.alpha(0.18));
        }
        ui.spot(r, &w.title, 15.0, Act::Window(w.hwnd)).role = Role::Radio(on);
        preview(ui, w, r, true, player);
    }
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool, player: Option<&Player>) {
    let mut h = rect(r.x + 10.0, r.y + 4.0, r.w - 14.0, 28.0);
    let x = h.cut_right(26.0);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), w.title), Act::CloseWindow(w.hwnd));
    }
    ui.text(&w.title, h, 12.0, 400, ui.c.text);
    let shot = rect(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
    if shot.h <= 0.0 {
        return;
    }
    ui.p.fill(shot, 9.0, ui.c.card);
    if !w.minimized {
        ui.out.thumbs.push((w.hwnd, shot));
    } else if let Some(id) = ui.st.owner.get(&w.hwnd) {
        if let (Some(p), Some(t), Some(cover)) = (player, &ui.st.track, &ui.st.cover) {
            if shot.h > 24.0 && p.app.eq_ignore_ascii_case(&t.app) {
                let side = (shot.h - 16.0).min(104.0);
                let tint = music_color(ui.st);
                ui.p.fill_gradient(shot, 9.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.08))], true);
                ui.p.image(&cover.1, shot.center(side, side), 10.0, 1.0);
                return;
            }
        }
        ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0));
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if *w == What::Widget(Island::Ai) {
        let all: Vec<_> = plans(st).cloned().collect();
        let draw_sep = |ui: &mut Ui, a: &mut Rect| {
            let d = a.cut_top(DIVIDER);
            ui.p.fill(rect(d.x, d.cy() - 0.5, d.w, 1.0), 0.0, ui.c.line);
        };
        for (i, p) in all.iter().enumerate() {
            if i > 0 {
                draw_sep(ui, &mut a);
            }
            let r = a.cut_top(plan_height(p, utc(st)));
            plan(ui, r, p);
        }
        if !has_claude(st) {
            if !all.is_empty() {
                draw_sep(ui, &mut a);
            }
            claude_row(ui, a.cut_top(CLAUDE_ROW));
        }
        return;
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.p.fill(r, 12.0, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> State {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        st.owner.insert(1, "Player".into());
        st.wins.push(Win { hwnd: 1, title: "Other.exe".into(), aumid: "Player.Id".into(), exe: r"C:\Apps\Player.exe".into(), pid: 1, minimized: false, monitor: 1 });
        for (key, app) in [(1, "Other.exe"), (2, "player.EXE")] {
            st.players.push(Player { key, app: app.into(), playing: key == 1, can_play_pause: true, can_prev: false, can_next: false });
        }
        st
    }

    #[test]
    fn shared_executable_does_not_target_another_profile() {
        let mut st = example();
        st.owner.insert(2, "Work".into());
        st.wins.push(Win { hwnd: 2, aumid: "Work.Id".into(), ..st.wins[0].clone() });
        assert!(preview_player(&st, "Player").is_none());
        assert!(preview_player(&st, "Work").is_none());
        st.players[1].app = "Work.Id".into();
        assert!(preview_player(&st, "Player").is_none());
        assert_eq!(preview_player(&st, "Work").unwrap().key, 2);
    }

    #[test]
    fn preview_targets_the_owner_even_when_paused() {
        let mut st = example();
        assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        assert!(preview_player(&st, "Unrelated").is_none());
        for name in ["PLAYER.ID", "player", r"C:\Apps\Player.exe"] {
            st.players[1].app = name.into();
            assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        }
        st.players.pop();
        assert!(preview_player(&st, "Player").is_none());
    }

    #[test]
    fn preview_has_no_controls_for_ambiguous_disabled_or_read_only_sessions() {
        let mut st = example();
        st.players[0].app = "Player.exe".into();
        assert!(preview_player(&st, "Player").is_none());
        st.players.pop();
        st.cfg.home.media = false;
        assert!(preview_player(&st, "Player").is_none());
        st.cfg.home.media = true;
        st.players[0].can_play_pause = false;
        assert!(preview_player(&st, "Player").is_none());
        st.players[0].can_next = true;
        assert!(preview_player(&st, "Player").is_some());
    }

    #[test]
    fn preview_reserves_one_row_per_app_and_respects_screen_height() {
        let mut st = example();
        let mut ctx = Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let height = size(&st, ctx, &what).1;
        st.cfg.home.media = false;
        assert_eq!(height, size(&st, ctx, &what).1 + TRANSPORT);
        st.cfg.home.media = true;
        ctx.h = 300.0;
        assert_eq!(size(&st, ctx, &what).1, 210.0);
    }
}
