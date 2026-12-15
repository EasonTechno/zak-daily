//! Native weekly planner. The parent handles persistence and validates moves.
use chrono::{Datelike, Duration, Local, NaiveDate};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Button, Color32, CursorIcon, DragAndDrop, FontId, Layout,
    Painter, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui,
};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, PartialEq)]
pub enum Action {
    Day(NaiveDate),
    Edit(Value),
    New(NaiveDate),
    Move(String, NaiveDate),
    Select(NaiveDate),
}

struct Drag {
    id: String,
    from: NaiveDate,
}

const GREEN: Color32 = Color32::from_rgb(17, 120, 90);
const MINT: Color32 = Color32::from_rgb(226, 245, 236);
const LINE: Color32 = Color32::from_rgb(220, 232, 226);
const INK: Color32 = Color32::from_rgb(32, 55, 47);
const SUB: Color32 = Color32::from_rgb(95, 117, 106);
const FAINT: Color32 = Color32::from_rgb(246, 249, 247);
const ALERT: Color32 = Color32::from_rgb(182, 78, 28);
const WHITE: Color32 = Color32::WHITE;
const DAYS: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
const COLORS: [Color32; 8] = [
    Color32::from_rgb(52, 122, 194),
    Color32::from_rgb(213, 125, 51),
    Color32::from_rgb(139, 97, 192),
    Color32::from_rgb(29, 155, 119),
    Color32::from_rgb(200, 88, 128),
    Color32::from_rgb(91, 124, 139),
    Color32::from_rgb(183, 141, 44),
    Color32::from_rgb(209, 90, 79),
];

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn allowed(d: NaiveDate) -> bool {
    (1000..=9999).contains(&d.year())
}
fn minutes(t: &Value) -> u64 {
    t["duration"].as_u64().unwrap_or(30).clamp(1, 1440)
}
fn duration(n: u64) -> String {
    match (n / 60, n % 60) {
        (0, m) => format!("{m} 分钟"),
        (h, 0) => format!("{h} 小时"),
        (h, m) => format!("{h} 小时 {m} 分"),
    }
}

fn heading(start: NaiveDate) -> String {
    let end = start + Duration::days(6);
    let first = format!(
        "{} 年 {} 月 {} 日",
        start.year(),
        start.month(),
        start.day()
    );
    let last = if end.year() != start.year() {
        format!("{} 年 {} 月 {} 日", end.year(), end.month(), end.day())
    } else if end.month() != start.month() {
        format!("{} 月 {} 日", end.month(), end.day())
    } else {
        format!("{} 日", end.day())
    };
    format!("{first} – {last}")
}

fn lanes(tasks: &[Value], start: NaiveDate) -> [Vec<&Value>; 7] {
    let mut columns: [Vec<&Value>; 7] = std::array::from_fn(|_| Vec::new());
    let keys: [String; 7] = std::array::from_fn(|i| (start + Duration::days(i as i64)).to_string());
    for task in tasks {
        if let Some(i) = keys.iter().position(|d| d == text(&task["date"])) {
            columns[i].push(task);
        }
    }
    for column in &mut columns {
        column.sort_by(|a, b| {
            let ta = text(&a["time"]);
            let tb = text(&b["time"]);
            ta.is_empty()
                .cmp(&tb.is_empty())
                .then_with(|| ta.cmp(tb))
                .then_with(|| (a["done"] == true).cmp(&(b["done"] == true)))
                .then_with(|| (b["important"] == true).cmp(&(a["important"] == true)))
        });
    }
    columns
}

fn navigation(
    ui: &mut Ui,
    selected: NaiveDate,
    start: NaiveDate,
    today: NaiveDate,
    columns: &[Vec<&Value>; 7],
) -> Option<Action> {
    let mut action = None;
    let width = ui.available_width();
    let total = columns.iter().map(Vec::len).sum::<usize>();
    let done = columns
        .iter()
        .flatten()
        .filter(|t| t["done"] == true)
        .count();
    let remaining = columns
        .iter()
        .flatten()
        .filter(|t| t["done"] != true)
        .map(|t| minutes(t))
        .sum::<u64>();
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(heading(start))
                .color(INK)
                .strong()
                .size(if width < 810. { 19. } else { 22. }),
        );
        if width > 870. {
            ui.add_space(5.);
            ui.label(
                RichText::new(format!("第 {} 周", start.iso_week().week()))
                    .color(SUB)
                    .size(13.),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for (label, day, primary) in [
                ("下一周", selected + Duration::days(7), false),
                ("本周", today, true),
                ("上一周", selected - Duration::days(7), false),
            ] {
                let button = Button::new(
                    RichText::new(label)
                        .color(if primary { WHITE } else { GREEN })
                        .size(14.),
                )
                .fill(if primary { GREEN } else { WHITE })
                .corner_radius(8)
                .stroke(Stroke::new(1., if primary { GREEN } else { LINE }))
                .min_size(vec2(62., 33.));
                if ui.add_enabled(allowed(day), button).clicked() {
                    action = Some(Action::Select(day));
                }
            }
        });
    });
    ui.add_space(5.);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("已完成 {done} / {total} 项"))
                .color(GREEN)
                .strong()
                .size(14.),
        );
        ui.add_space(5.);
        ui.label(
            RichText::new(format!("剩余时长 {}", duration(remaining)))
                .color(SUB)
                .size(13.),
        );
        if width > 670. {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("点击日期查看当天，拖动卡片跨天改期")
                        .color(SUB)
                        .size(13.),
                );
            });
        }
    });
    ui.add_space(13.);
    action
}

fn line(p: &Painter, at: Pos2, label: impl ToString, size: f32, color: Color32) {
    p.text(
        at,
        Align2::LEFT_CENTER,
        label.to_string(),
        FontId::proportional(size),
        color,
    );
}

fn header(
    ui: &mut Ui,
    rect: Rect,
    date: NaiveDate,
    selected: NaiveDate,
    today: NaiveDate,
    tasks: &[&Value],
) -> Option<Action> {
    let valid = allowed(date);
    let id = ui.id().with(("week-heading", date));
    let add = Rect::from_center_size(pos2(rect.right() - 17., rect.top() + 21.), vec2(28., 30.));
    let body = Rect::from_min_max(rect.min, pos2(add.left(), rect.bottom()));
    let open = ui.interact(body, id, Sense::click());
    let plus = ui.interact(add, id.with("new"), Sense::click());
    let p = ui.painter().with_clip_rect(rect);
    let active = date == selected;
    let accent = if active { GREEN } else { INK };
    p.rect(
        rect,
        11,
        if active || open.hovered() {
            MINT
        } else {
            WHITE
        },
        Stroke::new(
            1.,
            if active {
                Color32::from_rgb(149, 210, 182)
            } else {
                LINE
            },
        ),
        StrokeKind::Inside,
    );
    let day = pos2(rect.left() + 19., rect.top() + 21.);
    if date == today {
        p.circle_filled(day, 13., GREEN);
    }
    p.text(
        day,
        Align2::CENTER_CENTER,
        date.day().to_string(),
        FontId::proportional(16.),
        if date == today { WHITE } else { accent },
    );
    if rect.width() >= 86. {
        line(
            &p,
            day + vec2(17., 0.),
            DAYS[date.weekday().num_days_from_monday() as usize],
            12.5,
            accent,
        );
    }
    if valid {
        if plus.hovered() {
            p.rect_filled(add.shrink(2.), 7, if active { WHITE } else { MINT });
        }
        let c = add.center();
        p.line_segment(
            [c - vec2(5., 0.), c + vec2(5., 0.)],
            Stroke::new(1.65, GREEN),
        );
        p.line_segment(
            [c - vec2(0., 5.), c + vec2(0., 5.)],
            Stroke::new(1.65, GREEN),
        );
    }
    let total = tasks.len();
    let done = tasks.iter().filter(|t| t["done"] == true).count();
    let count = if total == 0 {
        "暂无安排".to_string()
    } else {
        format!("{done} / {total} 完成")
    };
    line(
        &p,
        pos2(rect.left() + 10., rect.top() + 46.),
        count,
        11.8,
        SUB,
    );
    let track = Rect::from_min_size(
        pos2(rect.left() + 10., rect.bottom() - 11.),
        vec2((rect.width() - 20.).max(1.), 3.),
    );
    p.rect_filled(track, 2, LINE);
    if done > 0 {
        let progress = Rect::from_min_size(
            track.min,
            vec2(track.width() * done as f32 / total as f32, track.height()),
        );
        p.rect_filled(progress, 2, GREEN);
    }
    if !valid {
        return None;
    }
    let open = open
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("查看这一天");
    let plus = plus
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("新建待办");
    if plus.clicked() {
        Some(Action::New(date))
    } else if open.clicked() {
        Some(Action::Day(date))
    } else {
        None
    }
}

fn wrap(p: &Painter, at: Pos2, width: f32, value: &str, size: f32, color: Color32, lines: usize) {
    let mut job = egui::text::LayoutJob::simple(
        value.to_owned(),
        FontId::proportional(size),
        color,
        width.max(8.),
    );
    job.wrap.max_rows = lines;
    job.wrap.break_anywhere = true;
    p.galley(at, p.layout_job(job), color);
}

fn card(
    ui: &mut Ui,
    rect: Rect,
    t: &Value,
    date: NaiveDate,
    category: Option<&Value>,
    all: &[Value],
) -> Option<Action> {
    let id = text(&t["id"]);
    let response = ui.interact(
        rect,
        ui.id().with(("week-task", id)),
        Sense::click_and_drag(),
    );
    if response.drag_started() {
        response.dnd_set_drag_payload(Drag {
            id: id.to_string(),
            from: date,
        });
    }
    let assigned = category.map(|cat| text(&cat["name"])).unwrap_or("");
    let color = category
        .and_then(|cat| cat["color"].as_u64())
        .and_then(|n| COLORS.get(n as usize))
        .copied()
        .unwrap_or(GREEN);
    let done = t["done"] == true;
    let timed = !text(&t["time"]).is_empty();
    let overlap = timed && !done && zak_core::overlap(t, all);
    let p = ui.painter().with_clip_rect(rect);
    let compact = rect.width() < 122.;
    let fg = if done { SUB } else { INK };
    let tag = if done { SUB } else { color };
    let outline = if response.hovered() || response.has_focus() {
        GREEN
    } else if overlap {
        Color32::from_rgb(234, 174, 137)
    } else {
        LINE
    };
    p.rect(
        rect,
        9,
        if response.dragged() {
            MINT
        } else if done {
            FAINT
        } else {
            WHITE
        },
        Stroke::new(1., outline),
        StrokeKind::Inside,
    );
    p.rect_filled(
        Rect::from_min_size(
            rect.left_top() + vec2(2., 9.),
            vec2(3., rect.height() - 18.),
        ),
        2,
        tag,
    );
    let left = rect.left() + 11.;
    let top = rect.top() + 16.;
    let time = if timed { text(&t["time"]) } else { "未定时" };
    line(
        &p,
        pos2(left, top),
        time,
        12.3,
        if done {
            SUB
        } else if timed {
            GREEN
        } else {
            SUB
        },
    );
    if overlap {
        p.text(
            pos2(rect.right() - 8., top),
            Align2::RIGHT_CENTER,
            "冲突",
            FontId::proportional(11.5),
            ALERT,
        );
    } else if done {
        let c = pos2(rect.right() - 14., top);
        p.circle_filled(c, 7., GREEN);
        p.line_segment(
            [c + vec2(-3., 0.), c + vec2(-1., 2.)],
            Stroke::new(1.5, WHITE),
        );
        p.line_segment(
            [c + vec2(-1., 2.), c + vec2(3., -2.)],
            Stroke::new(1.5, WHITE),
        );
    } else if rect.width() >= 109. {
        p.text(
            pos2(rect.right() - 8., top),
            Align2::RIGHT_CENTER,
            format!("{} 分", minutes(t)),
            FontId::proportional(11.5),
            SUB,
        );
    }
    let title = text(&t["title"]);
    wrap(
        &p,
        pos2(left, rect.top() + 28.),
        rect.width() - 19.,
        title,
        if compact { 13. } else { 14. },
        fg,
        2,
    );
    let important = t["important"] == true && !done;
    let bottom = rect.bottom() - 15.;
    if important {
        let x = rect.right() - 14.;
        let gold = Color32::from_rgb(212, 135, 35);
        p.line_segment(
            [pos2(x, bottom - 5.), pos2(x, bottom + 6.)],
            Stroke::new(1.5, gold),
        );
        p.add(egui::Shape::convex_polygon(
            vec![
                pos2(x, bottom - 5.),
                pos2(x + 7., bottom - 2.),
                pos2(x, bottom + 1.),
            ],
            gold,
            Stroke::NONE,
        ));
    }
    let label = if assigned.is_empty() {
        if done {
            "已完成"
        } else {
            "无清单"
        }
    } else {
        assigned
    };
    wrap(
        &p,
        pos2(left, bottom - 7.),
        rect.width() - if important { 32. } else { 19. },
        label,
        11.6,
        tag,
        1,
    );
    let response = response
        .on_hover_cursor(CursorIcon::Grab)
        .on_hover_ui(|ui| {
            ui.set_max_width(305.);
            ui.label(RichText::new(title).strong().color(INK));
            let status = if done {
                "已完成"
            } else if important {
                "重要"
            } else {
                "待办"
            };
            ui.label(format!("{time} · {} · {status}", duration(minutes(t))));
            if !assigned.is_empty() {
                ui.label(RichText::new(assigned).color(color));
            }
            if overlap {
                ui.colored_label(ALERT, "时间与其他待办重叠");
            }
            let notes = text(&t["notes"]);
            if !notes.is_empty() {
                ui.label(notes.chars().take(140).collect::<String>());
            }
        });
    response.clicked().then(|| Action::Edit(t.clone()))
}

fn drop_target(ui: &mut Ui, board: Rect, start: NaiveDate, step: f32) -> Option<Action> {
    let drag = DragAndDrop::payload::<Drag>(ui.ctx())?;
    let pos = ui.ctx().pointer_interact_pos()?;
    if !board.contains(pos) || !ui.clip_rect().contains(pos) {
        return None;
    }
    let column = (((pos.x - board.left()) / step).floor() as usize).min(6);
    let target = start + Duration::days(column as i64);
    if target == drag.from || !allowed(target) {
        return None;
    }
    let lane = Rect::from_min_size(
        board.min + vec2(column as f32 * step, 0.),
        vec2(step, board.height()),
    );
    let lane = lane.intersect(board);
    let p = ui.painter();
    p.rect(
        lane.shrink(1.),
        10,
        Color32::from_rgba_unmultiplied(34, 163, 110, 24),
        Stroke::new(2., GREEN),
        StrokeKind::Inside,
    );
    let x = (pos.x + 16.).min(board.right() - 139.).max(board.left());
    let y = if pos.y + 60. > board.bottom() {
        pos.y - 45.
    } else {
        pos.y + 15.
    };
    let ghost = Rect::from_min_size(pos2(x, y), vec2(136., 32.));
    p.rect_filled(ghost, 9, GREEN);
    p.text(
        ghost.center(),
        Align2::CENTER_CENTER,
        format!(
            "移至 {} · {}月{}日",
            DAYS[column],
            target.month(),
            target.day()
        ),
        FontId::proportional(13.),
        WHITE,
    );
    if ui.input(|i| i.pointer.primary_released()) {
        DragAndDrop::clear_payload(ui.ctx());
        return Some(Action::Move(drag.id.clone(), target));
    }
    None
}

pub fn week(ui: &mut Ui, state: &Value, selected: NaiveDate) -> Option<Action> {
    let today = Local::now().date_naive();
    let start = selected - Duration::days(selected.weekday().num_days_from_monday() as i64);
    let all = rows(&state["tasks"]);
    let columns = lanes(all, start);
    let categories: HashMap<&str, &Value> = rows(&state["categories"])
        .iter()
        .map(|v| (text(&v["id"]), v))
        .collect();
    let mut action = navigation(ui, selected, start, today, &columns);
    let width = (ui.available_width() - 10.).max(80.);
    let compact = width < 960.;
    let gap = if compact { 6. } else { 10. };
    let step = (width + gap) / 7.;
    let col_w = step - gap;
    let card_h = if compact { 89. } else { 93. };
    let heights = columns.iter().map(|c| c.len()).max().unwrap_or(0);
    let (head, _) = ui.allocate_exact_size(vec2(width, 69.), Sense::hover());
    for (i, tasks) in columns.iter().enumerate() {
        let day = start + Duration::days(i as i64);
        let rect = Rect::from_min_size(
            head.min + vec2(step * i as f32, 0.),
            vec2(col_w, head.height()),
        );
        if let Some(event) = header(ui, rect, day, selected, today, tasks) {
            action = Some(event);
        }
    }
    ui.add_space(3.);
    let available = ui.available_height().max(60.);
    let area = ScrollArea::vertical()
        .id_salt(("week-scroll", start))
        .max_height(available)
        .drag_to_scroll(false)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let total_h = (heights as f32 * (card_h + 7.) + 47.).max(available);
            let (body, _) = ui.allocate_exact_size(vec2(width, total_h), Sense::hover());
            for (i, tasks) in columns.iter().enumerate() {
                let day = start + Duration::days(i as i64);
                let x = head.left() + i as f32 * step;
                let lane = Rect::from_min_size(pos2(x, body.top()), vec2(col_w, total_h));
                if day == selected {
                    ui.painter()
                        .rect_filled(lane, 10, Color32::from_rgb(232, 244, 237));
                }
                let inset = if compact { 2. } else { 4. };
                let inner = (col_w - 2. * inset).max(10.);
                let mut y = lane.top() + 4.;
                for &t in tasks {
                    let rect = Rect::from_min_size(pos2(x + inset, y), vec2(inner, card_h));
                    if ui.is_rect_visible(rect) {
                        if let Some(event) = card(
                            ui,
                            rect,
                            t,
                            day,
                            categories.get(text(&t["cat"])).copied(),
                            all,
                        ) {
                            action = Some(event);
                        }
                    }
                    y += card_h + 7.;
                }
                if !allowed(day) {
                    continue;
                }
                let add = Rect::from_min_size(pos2(x + inset, y), vec2(inner, 32.));
                if ui.is_rect_visible(add) {
                    let add_button = ui
                        .interact(add, ui.id().with(("week-add", day)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let over = add_button.hovered() || add_button.has_focus();
                    if over || (day == selected && tasks.is_empty()) {
                        ui.painter()
                            .rect_filled(add, 8, if over { MINT } else { WHITE });
                    }
                    let color = if over || day == selected { GREEN } else { SUB };
                    ui.painter().text(
                        add.center(),
                        Align2::CENTER_CENTER,
                        "＋ 添加",
                        FontId::proportional(12.5),
                        color,
                    );
                    if add_button.clicked() {
                        action = Some(Action::New(day));
                    }
                }
            }
        });
    let board = Rect::from_min_max(head.min, pos2(head.right(), area.inner_rect.bottom()));
    drop_target(ui, board, start, step).or(action)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn monday_to_sunday_includes_year_boundaries_but_excludes_inbox() {
        let begin = NaiveDate::from_ymd_opt(2025, 12, 29).unwrap();
        let tasks = json!([
            {"date":"2026-01-04","time":"11:00","title":"周末"},
            {"date":"","inbox":true,"time":""},
            {"date":"2025-12-29","time":""},
            {"date":"2025-12-29","time":"12:00"},
            {"date":"2025-12-29","time":"09:00"},
            {"date":"2026-01-05","time":"08:00"}]);
        let result = lanes(rows(&tasks), begin);
        assert_eq!(result.iter().map(Vec::len).sum::<usize>(), 4);
        assert_eq!(result[0][0]["time"], "09:00");
        assert_eq!(result[0][2]["time"], "");
        assert_eq!(result[6][0]["title"], "周末");
        assert!(heading(begin).contains("2026 年 1 月 4 日"));
    }
    #[test]
    fn calendar_cards_click_and_drag_at_both_window_sizes() {
        use egui::{Event, Modifiers, PointerButton, RawInput};
        for (w, h) in [(800., 460.), (1100., 650.)] {
            let ctx = egui::Context::default();
            let date = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
            let state = serde_json::json!({"tasks":[{"title":"Check calendar","id":"a","date":date.to_string(),"time":"08:30","cat":"c0","duration":60,"done":false}],"categories":[{"id":"c0","name":"Work","color":0}]});
            let mut time = 0.;
            let mut frame = |events| {
                let mut action = None;
                time += 0.05;
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(w, h))),
                    time: Some(time),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| action = week(ui, &state, date));
                });
                action
            };
            let button = |x, y, pressed| Event::PointerButton {
                pos: pos2(x, y),
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::default(),
            };
            let mov = |x, y| Event::PointerMoved(pos2(x, y));
            let x = 55.;
            let y = 195.;
            frame(vec![]);
            frame(vec![mov(x, y), button(x, y, true)]);
            assert!(matches!(
                frame(vec![button(x, y, false)]),
                Some(Action::Edit(_))
            ));
            frame(vec![mov(x, y), button(x, y, true)]);
            frame(vec![mov(x + 25., y)]);
            let to = x + w * 2. / 7.;
            frame(vec![mov(to, y)]);
            assert_eq!(
                frame(vec![button(to, y, false)]),
                Some(Action::Move(
                    "a".to_owned(),
                    date + chrono::Duration::days(2)
                ))
            );
            frame(vec![mov(24., 105.), button(24., 105., true)]);
            assert_eq!(
                frame(vec![button(24., 105., false)]),
                Some(Action::Day(date))
            );
        }
    }
}
