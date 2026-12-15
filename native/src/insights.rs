//! Native habit tracking and task insights. Calendar days are local civil dates.
use chrono::{Datelike, Duration, NaiveDate};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Button, Color32, FontId, Frame, Layout, Rect, RichText, Sense,
    Stroke, Ui,
};
use serde_json::{json, Value};
use std::collections::HashMap;

const GREEN: Color32 = Color32::from_rgb(17, 120, 90);
const MINT: Color32 = Color32::from_rgb(228, 246, 238);
const SOFT: Color32 = Color32::from_rgb(244, 248, 246);
const INK: Color32 = Color32::from_rgb(35, 58, 49);
const SUB: Color32 = Color32::from_rgb(93, 118, 106);
const AMBER: Color32 = Color32::from_rgb(172, 90, 25);
const LINE: Color32 = Color32::from_rgb(225, 237, 230);
const WEEK: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];

fn array(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn date(v: &Value) -> Option<NaiveDate> {
    text(v).parse().ok()
}
fn short(d: NaiveDate) -> String {
    format!("{}月{}日", d.month(), d.day())
}
fn title(ui: &mut Ui, label: impl Into<String>) {
    ui.label(RichText::new(label).size(20.).strong().color(INK));
}
fn subtitle(ui: &mut Ui, label: impl Into<String>) {
    ui.label(RichText::new(label).size(13.).color(SUB));
}
fn subhead(ui: &mut Ui, label: impl Into<String>) {
    ui.label(RichText::new(label).size(16.).strong().color(INK));
}
fn button(label: impl Into<String>, primary: bool) -> Button<'static> {
    Button::new(
        RichText::new(label)
            .size(14.)
            .color(if primary { Color32::WHITE } else { GREEN }),
    )
    .fill(if primary { GREEN } else { SOFT })
    .stroke(Stroke::NONE)
    .corner_radius(8)
    .min_size(vec2(32., 31.))
}
fn card(ui: &mut Ui, draw: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(Color32::WHITE)
        .corner_radius(14)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            draw(ui);
        });
}
fn meter(ui: &mut Ui, value: u64, total: u64) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.), Sense::hover());
    ui.painter().rect_filled(rect, 3, LINE);
    if value > 0 {
        let width = rect.width() * (value.min(total) as f32 / total.max(1) as f32);
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, vec2(width, rect.height())),
            3,
            GREEN,
        );
    }
}
fn percentage(done: u64, total: u64) -> String {
    if total == 0 {
        "—".into()
    } else {
        format!("{}%", (done * 100 + total / 2) / total)
    }
}
fn duration(n: u64) -> String {
    if n < 60 {
        format!("{n} 分钟")
    } else if n % 60 == 0 {
        format!("{} 小时", n / 60)
    } else {
        format!("{} 小时 {} 分", n / 60, n % 60)
    }
}

// When a plan changes, keep past goals and weekdays through yesterday.
// An archived date range therefore doesn't erase or break a historical run.
fn plan<'a>(habit: &'a Value, day: &str) -> &'a Value {
    let history = array(&habit["history"]);
    history
        .get(history.partition_point(|p| text(&p["until"]) <= day))
        .unwrap_or(habit)
}
fn goal(p: &Value) -> u64 {
    p["goal"].as_u64().unwrap_or(1).clamp(1, 99999)
}
fn amount(h: &Value, day: &str) -> u64 {
    h["logs"][day].as_u64().unwrap_or(0).min(99999)
}
fn occurs(p: &Value, day: NaiveDate) -> bool {
    p["archived"] != true
        && array(&p["days"])
            .iter()
            .any(|n| n == &day.weekday().number_from_monday())
}
fn due(h: &Value, day: NaiveDate) -> bool {
    let key = day.to_string();
    key.as_str() >= text(&h["start"]) && (amount(h, &key) > 0 || occurs(plan(h, &key), day))
}
fn complete(h: &Value, day: NaiveDate) -> bool {
    let key = day.to_string();
    amount(h, &key) >= goal(plan(h, &key))
}
fn totals(habits: &[Value], day: NaiveDate, archived: bool) -> (u64, u64) {
    let scheduled = habits
        .iter()
        .filter(|h| (h["archived"] == true) == archived && due(h, day));
    scheduled.fold((0, 0), |(done, total), h| {
        (done + u64::from(complete(h, day)), total + 1)
    })
}
fn missed(h: &Value, mut from: NaiveDate, until: NaiveDate) -> bool {
    while from < until {
        let p = plan(h, &from.to_string());
        let end = date(&p["until"])
            .filter(|d| *d > from)
            .unwrap_or(until)
            .min(until);
        // One week suffices to establish if this plan contains a scheduled day.
        if p["archived"] != true
            && (0..(end - from).num_days().min(7)).any(|n| occurs(p, from + Duration::days(n)))
        {
            return true;
        }
        from = end;
    }
    false
}
#[derive(Default, Debug, PartialEq)]
struct Streak {
    current: u64,
    best: u64,
    total: u64,
}
fn streak(h: &Value, as_of: NaiveDate, today: NaiveDate) -> Streak {
    let mut stats = Streak::default();
    let Some(logs) = h["logs"].as_object() else {
        return stats;
    };
    let mut dates: Vec<NaiveDate> = logs
        .keys()
        .filter_map(|key| key.parse().ok())
        .filter(|d| *d <= as_of && due(h, *d) && complete(h, *d))
        .collect();
    dates.sort_unstable();
    let mut previous: Option<NaiveDate> = None;
    for d in dates {
        if previous.is_some_and(|last| missed(h, last + Duration::days(1), d)) {
            stats.current = 0;
        }
        stats.current += 1;
        stats.total += 1;
        stats.best = stats.best.max(stats.current);
        previous = Some(d);
    }
    let end = if as_of == today {
        today
    } else {
        as_of + Duration::days(1)
    };
    if previous.is_some_and(|last| missed(h, last + Duration::days(1), end)) {
        stats.current = 0;
    }
    stats
}

fn record(h: &Value, day: NaiveDate, today: NaiveDate, count: u64) -> Option<Value> {
    if day > today || !due(h, day) || count > 99999 {
        return None;
    }
    let mut next = h.clone();
    let logs = next["logs"].as_object_mut()?;
    if count == 0 {
        logs.remove(&day.to_string());
    } else {
        logs.insert(day.to_string(), json!(count));
    }
    Some(next)
}
fn revise(h: &Value, patch: &Value, today: NaiveDate) -> Value {
    let mut updated = h.clone();
    let mut before = json!({"until":today.to_string()});
    let mut changed = false;
    for k in ["goal", "unit", "days", "archived"] {
        before[k] = h[k].clone();
        changed |= patch.get(k).is_some_and(|v| v != &h[k]);
    }
    let mut history = array(&h["history"]).to_vec();
    let last = history
        .last()
        .and_then(|r| date(&r["until"]))
        .or_else(|| date(&h["start"]));
    if changed && last.is_some_and(|d| d < today) {
        history.push(before);
        updated["history"] = Value::Array(history);
    }
    for k in ["name", "goal", "unit", "days", "archived", "icon"] {
        if let Some(value) = patch.get(k) {
            updated[k] = value.clone();
        }
    }
    updated
}
fn replace(state: &Value, h: Value) -> Value {
    let mut next = state.clone();
    let mut all = match next["habits"].take() {
        Value::Array(all) => all,
        _ => Vec::new(),
    };
    if let Some(existing) = all.iter_mut().find(|v| v["id"] == h["id"]) {
        *existing = h;
    } else {
        all.insert(0, h);
    }
    next["habits"] = Value::Array(all);
    next
}

#[derive(Default)]
pub struct Editor {
    selected: Option<NaiveDate>,
    day: Option<NaiveDate>,
    draft: Option<Draft>,
    archived: bool,
    reveal: bool,
    error: Option<&'static str>,
}
struct Draft {
    original: Option<Value>,
    name: String,
    unit: String,
    goal: u64,
    days: [bool; 7],
    start: String,
    icon: u64,
}
impl Draft {
    fn new(day: NaiveDate, name: &str, unit: &str, goal: u64, icon: u64) -> Self {
        Self {
            original: None,
            name: name.into(),
            unit: unit.into(),
            goal,
            days: [true; 7],
            start: day.to_string(),
            icon,
        }
    }
    fn edit(h: &Value) -> Self {
        Self {
            original: Some(h.clone()),
            name: text(&h["name"]).into(),
            unit: text(&h["unit"]).into(),
            goal: goal(h),
            start: text(&h["start"]).into(),
            icon: h["icon"].as_u64().unwrap_or(0).min(7),
            days: std::array::from_fn(|i| array(&h["days"]).iter().any(|d| d == &(i + 1))),
        }
    }
    fn save(&self, today: NaiveDate) -> Result<Value, &'static str> {
        let name = self.name.trim();
        let unit = self.unit.trim();
        if name.is_empty() || name.chars().count() > 60 {
            return Err("请输入 1 至 60 字的习惯名称。");
        }
        if unit.is_empty() || unit.chars().count() > 8 {
            return Err("请输入单位，如杯、次或分钟。");
        }
        let days: Vec<usize> = (1..=7).filter(|d| self.days[*d - 1]).collect();
        if days.is_empty() {
            return Err("每周至少选择一天。");
        }
        let mut h = json!({"name":name,"goal":self.goal.clamp(1,99999),"unit":unit,"icon":self.icon,"days":days,"archived":false});
        if let Some(original) = &self.original {
            return Ok(revise(original, &h, today));
        }
        let start = self
            .start
            .parse::<NaiveDate>()
            .ok()
            .filter(|d| (1000..=9999).contains(&d.year()))
            .ok_or("请填写有效的开始日期，如 2027-03-01。")?;
        h["id"] = json!(zak_core::id());
        h["start"] = json!(start.to_string());
        h["logs"] = json!({});
        Ok(h)
    }
}

fn editor_ui(ui: &mut Ui, editor: &mut Editor, state: &Value, today: NaiveDate) -> Option<Value> {
    if editor.reveal {
        ui.scroll_to_cursor(Some(Align::TOP));
        editor.reveal = false;
    }
    let draft = editor.draft.as_mut()?;
    let stale = draft
        .original
        .as_ref()
        .is_some_and(|h| !array(&state["habits"]).contains(h));
    if stale {
        editor.error = Some("记录已变化，请取消后重新编辑。");
    }
    let mut next = None;
    let mut cancel = false;
    card(ui, |ui| {
        let edit = draft.original.is_some();
        subhead(ui, if edit { "编辑习惯" } else { "新建习惯" });
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.label("名称");
            ui.add(
                egui::TextEdit::singleline(&mut draft.name)
                    .char_limit(60)
                    .desired_width(165.)
                    .hint_text("如 每晚阅读"),
            );
            ui.label("目标");
            ui.add(egui::DragValue::new(&mut draft.goal).range(1..=99999));
            ui.add(
                egui::TextEdit::singleline(&mut draft.unit)
                    .char_limit(8)
                    .desired_width(61.)
                    .hint_text("单位"),
            );
            if !edit {
                ui.label("开始日期");
                ui.add(
                    egui::TextEdit::singleline(&mut draft.start)
                        .desired_width(112.)
                        .char_limit(10),
                );
            }
        });
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.label("每周");
            for (i, day) in WEEK.iter().enumerate() {
                if ui.add(button(*day, draft.days[i])).clicked() {
                    draft.days[i] = !draft.days[i];
                }
            }
            if ui.add(button("每天", false)).clicked() {
                draft.days.fill(true);
            }
            if ui.add(button("工作日", false)).clicked() {
                draft.days = [true, true, true, true, true, false, false];
            }
        });
        if edit {
            subtitle(ui, "新目标和计划从今天起生效，以前的打卡记录会保留。");
        }
        ui.add_space(4.);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!stale, button(" 保存习惯 ", true)).clicked() {
                match draft.save(today) {
                    Ok(h) => {
                        editor.day = if edit { Some(today) } else { date(&h["start"]) };
                        next = Some(replace(state, h));
                    }
                    Err(e) => editor.error = Some(e),
                }
            }
            if ui.add(button(" 取消 ", false)).clicked() {
                cancel = true;
            }
            if let Some(h) = &draft.original {
                if ui
                    .add_enabled(!stale, button(" 归档习惯 ", false))
                    .on_hover_text("保留所有记录，可随时恢复")
                    .clicked()
                {
                    next = Some(replace(state, revise(h, &json!({"archived":true}), today)));
                }
            }
            if let Some(e) = editor.error {
                ui.colored_label(AMBER, e);
            }
        });
    });
    if cancel || next.is_some() {
        editor.draft = None;
        editor.error = None;
    }
    next
}

fn week_strip(ui: &mut Ui, list: &[Value], day: NaiveDate, today: NaiveDate, editor: &mut Editor) {
    card(ui, |ui| {
        let (done, count) = totals(list, day, editor.archived);
        ui.horizontal_wrapped(|ui| {
            subhead(
                ui,
                format!(
                    "{}  周{}",
                    short(day),
                    WEEK[day.weekday().num_days_from_monday() as usize]
                ),
            );
            subtitle(
                ui,
                if day > today {
                    format!("计划 {count} 项")
                } else {
                    format!("已达标 {done} / {count} 项")
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (name, target) in [
                    (" 下周 ", day + Duration::days(7)),
                    (" 今天 ", today),
                    (" 上周 ", day - Duration::days(7)),
                ] {
                    if ui
                        .add_enabled((1000..=9999).contains(&target.year()), button(name, false))
                        .clicked()
                    {
                        editor.day = Some(target);
                    }
                }
            });
        });
        ui.add_space(8.);
        let start = day - Duration::days(day.weekday().num_days_from_monday().into());
        ui.columns(7, |cols| {
            for (i, col) in cols.iter_mut().enumerate() {
                let d = start + Duration::days(i as i64);
                if !(1000..=9999).contains(&d.year()) {
                    continue;
                }
                let (hit, total) = totals(list, d, editor.archived);
                let selected = day == d;
                let (rect, click) =
                    col.allocate_exact_size(vec2(col.available_width(), 68.), Sense::click());
                let accent = if selected {
                    GREEN
                } else if click.hovered() || hit > 0 {
                    MINT
                } else {
                    SOFT
                };
                let painter = col.painter();
                painter.rect_filled(rect, 10, accent);
                let top = if d == today {
                    "今天".to_owned()
                } else {
                    format!("周{}", WEEK[i])
                };
                let center = rect.center();
                painter.text(
                    center - vec2(0., 17.),
                    Align2::CENTER_CENTER,
                    top,
                    FontId::proportional(12.),
                    if selected { Color32::WHITE } else { SUB },
                );
                painter.text(
                    center + vec2(0., 3.),
                    Align2::CENTER_CENTER,
                    d.day().to_string(),
                    FontId::proportional(17.),
                    if selected { Color32::WHITE } else { INK },
                );
                let base =
                    Rect::from_center_size(center + vec2(0., 22.), vec2(rect.width() * 0.52, 4.));
                if total > 0 {
                    painter.rect_filled(
                        base,
                        3,
                        if selected {
                            Color32::from_rgb(77, 153, 128)
                        } else {
                            Color32::from_rgb(209, 226, 218)
                        },
                    );
                    if hit > 0 {
                        painter.rect_filled(
                            Rect::from_min_size(
                                base.min,
                                vec2(base.width() * hit as f32 / total as f32, 4.),
                            ),
                            3,
                            if selected { Color32::WHITE } else { GREEN },
                        );
                    }
                }
                if click
                    .on_hover_text(format!("{d}  达标 {hit} / {total}"))
                    .clicked()
                {
                    editor.day = Some(d);
                }
            }
        });
    });
}

fn row(
    ui: &mut Ui,
    h: &Value,
    day: NaiveDate,
    today: NaiveDate,
    editor: &mut Editor,
) -> Option<Value> {
    let key = day.to_string();
    let p = plan(h, &key);
    let n = amount(h, &key);
    let target = goal(p);
    let done = n >= target;
    let scheduled = due(h, day);
    let stat = streak(h, day.min(today), today);
    let mut updated = None;
    ui.push_id(text(&h["id"]), |ui| {
        ui.horizontal(|ui| {
            let (badge, _) = ui.allocate_exact_size(vec2(39., 39.), Sense::hover());
            let colors = [
                GREEN,
                Color32::from_rgb(48, 124, 167),
                Color32::from_rgb(118, 91, 164),
                AMBER,
            ];
            let color = colors[(h["icon"].as_u64().unwrap_or(0) % 4) as usize];
            ui.painter()
                .rect_filled(badge, 12, color.gamma_multiply(0.11));
            ui.painter().text(
                badge.center(),
                Align2::CENTER_CENTER,
                text(&h["name"]).chars().next().unwrap_or('习'),
                FontId::proportional(18.),
                color,
            );
            let width = (ui.available_width() - 275.).max(140.);
            ui.allocate_ui_with_layout(vec2(width, 42.), Layout::top_down(Align::Min), |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(text(&h["name"]))
                            .size(16.)
                            .strong()
                            .color(INK),
                    )
                    .truncate(),
                )
                .on_hover_text(text(&h["name"]));
                let hint = if scheduled {
                    format!("{} / {} {}", n, target, text(&p["unit"]))
                } else if key.as_str() < text(&h["start"]) {
                    format!("{} 开始", text(&h["start"]))
                } else {
                    "休息日".into()
                };
                subtitle(
                    ui,
                    format!(
                        "{hint}    连续 {} 天    最长 {} 天",
                        stat.current, stat.best
                    ),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if h["archived"] == true {
                    if ui.add(button(" 恢复习惯 ", false)).clicked() {
                        updated = Some(revise(h, &json!({"archived":false}), today));
                        editor.archived = false;
                    }
                    if !scheduled || day >= today {
                        return;
                    }
                } else if ui.add(button(" 编辑 ", false)).clicked() {
                    editor.reveal = true;
                    editor.draft = Some(Draft::edit(h));
                    editor.error = None;
                }
                if !scheduled {
                    return;
                }
                if day > today {
                    subtitle(ui, "到当天再打卡");
                    return;
                }
                if target == 1 {
                    if ui
                        .add(button(if done { " 已达标 " } else { " 打卡 " }, !done))
                        .on_hover_text(if done {
                            "撤销本次打卡"
                        } else {
                            "记为完成"
                        })
                        .clicked()
                    {
                        updated = record(h, day, today, if done { 0 } else { 1 });
                    }
                } else {
                    if ui
                        .add_enabled(
                            !done,
                            button(if done { " 已达标 " } else { " 达标 " }, !done),
                        )
                        .on_hover_text("直接记到目标数量")
                        .clicked()
                    {
                        updated = record(h, day, today, target);
                    }
                    if ui.add_enabled(n < 99999, button("+", false)).clicked() {
                        updated = record(h, day, today, n + 1);
                    }
                    let mut quantity = n;
                    if ui
                        .add(egui::DragValue::new(&mut quantity).range(0..=99999))
                        .on_hover_text("点击输入数量")
                        .changed()
                    {
                        updated = record(h, day, today, quantity);
                    }
                    if ui.add_enabled(n > 0, button("−", false)).clicked() {
                        updated = record(h, day, today, n.saturating_sub(1));
                    }
                }
            });
        });
        if scheduled && target > 1 && day <= today {
            meter(ui, n, target);
        }
    });
    updated
}

pub fn habits(
    ui: &mut Ui,
    state: &Value,
    selected: NaiveDate,
    today: NaiveDate,
    editor: &mut Editor,
) -> Option<Value> {
    if editor.selected != Some(selected) {
        editor.selected = Some(selected);
        editor.day = Some(selected);
    }
    let day = editor.day.unwrap_or(selected);
    let list = array(&state["habits"]);
    let active = list.iter().filter(|h| h["archived"] != true).count();
    let mut changed = None;
    egui::ScrollArea::vertical()
        .id_salt("habits_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8., 7.);
            ui.horizontal(|ui| {
                title(ui, "习惯打卡");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(editor.draft.is_none(), button(" + 新建习惯 ", true))
                        .clicked()
                    {
                        editor.reveal = true;
                        editor.draft = Some(Draft::new(day, "", "次", 1, 0));
                        editor.error = None;
                    }
                    if editor.draft.is_none() && (active < list.len() || editor.archived) {
                        if ui
                            .add(button(
                                if editor.archived {
                                    " 进行中 "
                                } else {
                                    " 已归档 "
                                },
                                false,
                            ))
                            .clicked()
                        {
                            editor.archived = !editor.archived;
                            editor.draft = None;
                            editor.error = None;
                        }
                    }
                });
            });
            ui.add_space(3.);
            if editor.draft.is_some() {
                changed = editor_ui(ui, editor, state, today);
                if changed.is_some() {
                    editor.archived = false;
                }
                if editor.draft.is_some() {
                    return;
                }
            }
            week_strip(ui, list, day, today, editor);
            if active == 0 && !editor.archived {
                card(ui, |ui| {
                    subhead(ui, "从一个小目标开始");
                    subtitle(ui, "选择预设，调整目标和每周计划后保存。");
                    ui.add_space(6.);
                    ui.columns(3, |cols| {
                        for (col, (name, unit, n, icon)) in cols.iter_mut().zip([
                            ("喝水", "杯", 8, 1),
                            ("阅读", "分钟", 20, 2),
                            ("运动", "次", 1, 3),
                        ]) {
                            if col
                                .add_sized(
                                    [col.available_width(), 66.],
                                    button(format!("+  {name}    每天 {n} {unit}"), false),
                                )
                                .clicked()
                            {
                                editor.reveal = true;
                                editor.draft = Some(Draft::new(day, name, unit, n, icon));
                                editor.error = None;
                            }
                        }
                    });
                });
            } else {
                card(ui, |ui| {
                    if editor.archived {
                        subhead(ui, "已归档习惯");
                    } else if day > today {
                        subhead(ui, "计划预览");
                    } else {
                        subhead(
                            ui,
                            if day == today {
                                "今日习惯"
                            } else {
                                "补记打卡"
                            },
                        );
                    }
                    subtitle(ui, "连续天数只计算计划日，休息日不打断记录。");
                    let show_archive = editor.archived;
                    for h in list
                        .iter()
                        .filter(|h| (h["archived"] == true) == show_archive)
                    {
                        ui.separator();
                        if let Some(new_h) = row(ui, h, day, today, editor) {
                            changed = Some(replace(state, new_h));
                        }
                    }
                });
            }
            ui.add_space(10.);
        });
    changed
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
struct Work {
    total: u64,
    done: u64,
    minutes: u64,
    left: u64,
}
impl Work {
    fn add(&mut self, t: &Value) {
        let minutes = t["duration"].as_u64().unwrap_or(30).clamp(1, 1440);
        self.total += 1;
        self.minutes += minutes;
        if t["done"] == true {
            self.done += 1;
        } else {
            self.left += minutes;
        }
    }
}
struct Report {
    start: NaiveDate,
    days: Vec<Work>,
    summary: Work,
    groups: Vec<(String, Work)>,
    late: u64,
    upcoming: u64,
    deadlines: Vec<(NaiveDate, String)>,
}
fn report(state: &Value, today: NaiveDate, period: usize) -> Report {
    let start = today - Duration::days(period as i64 - 1);
    let mut days = vec![Work::default(); period];
    let mut summary = Work::default();
    let mut groups = HashMap::<&str, Work>::new();
    let mut deadlines = Vec::new();
    let mut late = 0;
    let mut upcoming = 0;
    for t in array(&state["tasks"]) {
        if t["done"] != true {
            if let Some(d) = date(&t["deadline"]).filter(|d| *d <= today + Duration::days(6)) {
                if d < today {
                    late += 1;
                } else {
                    upcoming += 1;
                }
                deadlines.push((d, text(&t["title"]).to_owned()));
            }
        }
        let Some(d) = date(&t["date"]).filter(|d| *d >= start && *d <= today) else {
            continue;
        };
        days[(d - start).num_days() as usize].add(t);
        summary.add(t);
        groups.entry(text(&t["cat"])).or_default().add(t);
    }
    let names: HashMap<_, _> = array(&state["categories"])
        .iter()
        .map(|c| (text(&c["id"]), text(&c["name"])))
        .collect();
    let mut groups: Vec<_> = groups
        .into_iter()
        .map(|(id, work)| (names.get(id).copied().unwrap_or("无分类").to_owned(), work))
        .collect();
    groups.sort_by(|a, b| b.1.minutes.cmp(&a.1.minutes).then(a.0.cmp(&b.0)));
    deadlines.sort();
    Report {
        start,
        days,
        summary,
        groups,
        late,
        upcoming,
        deadlines,
    }
}

fn chart(ui: &mut Ui, stats: &Report) -> Option<NaiveDate> {
    let mut jump = None;
    ui.horizontal_wrapped(|ui| {
        subhead(ui, "每日进度");
        subtitle(ui, "按计划日统计，点击柱形查看当天");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for (color, label) in [
                (Color32::from_rgb(189, 215, 203), "未完成"),
                (GREEN, "已完成"),
            ] {
                subtitle(ui, label);
                let (dot, _) = ui.allocate_exact_size(vec2(10., 10.), Sense::hover());
                ui.painter().circle_filled(dot.center(), 4., color);
            }
        });
    });
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 164.), Sense::hover());
    let plot = Rect::from_min_max(rect.min + vec2(33., 17.), rect.max - vec2(2., 27.));
    let max = stats.days.iter().map(|a| a.total).max().unwrap_or(0).max(2);
    let top = max.div_ceil(2) * 2;
    let stride = plot.width() / stats.days.len() as f32;
    let height = plot.height() / top as f32;
    let chart = ui.painter_at(rect);
    for n in [0, top / 2, top] {
        let y = plot.bottom() - n as f32 * height;
        chart.line_segment(
            [pos2(plot.left(), y), pos2(plot.right(), y)],
            Stroke::new(1., LINE),
        );
        chart.text(
            pos2(plot.left() - 8., y),
            Align2::RIGHT_CENTER,
            n.to_string(),
            FontId::proportional(12.),
            SUB,
        );
    }
    let ticks = (48. / stride).ceil() as usize;
    for (i, value) in stats.days.iter().enumerate() {
        let d = stats.start + Duration::days(i as i64);
        let x = plot.left() + stride * (i as f32 + 0.5);
        let area =
            Rect::from_center_size(pos2(x, rect.center().y), vec2(stride - 1., rect.height()));
        let response = ui.interact(area, ui.id().with(("progress", d)), Sense::click());
        let over = response.hovered();
        if over {
            chart.rect_filled(area, 6, Color32::from_rgba_unmultiplied(72, 176, 133, 22));
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let w = (stride * 0.52).clamp(5., 40.);
        for (n, color) in [
            (value.total, Color32::from_rgb(208, 231, 220)),
            (value.done, GREEN),
        ] {
            if n > 0 {
                let bar = Rect::from_min_max(
                    pos2(x - w / 2., plot.bottom() - n as f32 * height),
                    pos2(x + w / 2., plot.bottom()),
                );
                chart.rect_filled(bar, 4, color);
            }
        }
        if value.total > 0 && (stride >= 52. || over) {
            chart.text(
                pos2(x, plot.bottom() - value.total as f32 * height - 1.),
                Align2::CENTER_BOTTOM,
                format!("{}/{}", value.done, value.total),
                FontId::proportional(12.),
                GREEN,
            );
        }
        if (stats.days.len() - 1 - i) % ticks.max(1) == 0 {
            let label = if i + 1 == stats.days.len() {
                "今天".to_owned()
            } else {
                format!("{}/{}", d.month(), d.day())
            };
            chart.text(
                pos2(x.min(rect.right() - 15.), plot.bottom() + 14.),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(12.),
                if over { GREEN } else { SUB },
            );
        }
        if response
            .on_hover_text(format!(
                "{d}\n完成 {} / {} 项\n预计 {} · 剩余 {}",
                value.done,
                value.total,
                duration(value.minutes),
                duration(value.left)
            ))
            .clicked()
        {
            jump = Some(d);
        }
    }
    jump
}

pub fn insights(
    ui: &mut Ui,
    state: &Value,
    today: NaiveDate,
    period: &mut usize,
) -> Option<NaiveDate> {
    if !matches!(*period, 7 | 14 | 30) {
        *period = 7;
    }
    let mut jump = None;
    egui::ScrollArea::vertical()
        .id_salt("insights_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(9., 8.);
            ui.horizontal(|ui| {
                title(ui, "数据洞察");
                subtitle(ui, format!("截至 {}", short(today)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for days in [30, 14, 7] {
                        if ui
                            .add(button(format!(" 近 {days} 天 "), *period == days))
                            .clicked()
                        {
                            *period = days;
                        }
                    }
                });
            });
            let data = report(state, today, *period);
            let s = data.summary;
            ui.columns(4, |cols| {
                for (col, (label, text)) in cols.iter_mut().zip([
                    ("计划完成率", percentage(s.done, s.total)),
                    ("已完成 / 计划", format!("{} / {}", s.done, s.total)),
                    ("预计总时长", duration(s.minutes)),
                    ("未完成时长", duration(s.left)),
                ]) {
                    card(col, |ui| {
                        subtitle(ui, label);
                        let size = if ui.available_width() < 172. && text.chars().count() > 7 {
                            16.
                        } else {
                            21.
                        };
                        ui.label(RichText::new(text).strong().size(size).color(GREEN));
                    });
                }
            });
            card(ui, |ui| {
                jump = chart(ui, &data);
            });
            ui.columns(2, |cols| {
                card(&mut cols[0], |ui| {
                    subhead(ui, "清单工作量");
                    subtitle(ui, "按预计总时长排序，进度条表示完成比例。");
                    if data.groups.is_empty() {
                        subtitle(ui, "这段时间还没有计划。");
                    }
                    for (name, g) in &data.groups {
                        ui.add_space(4.);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(name).color(INK).strong());
                            subtitle(
                                ui,
                                format!("{} / {} 项  ·  {}", g.done, g.total, duration(g.minutes)),
                            );
                        });
                        meter(ui, g.done, g.total);
                    }
                });
                card(&mut cols[1], |ui| {
                    subhead(ui, "习惯达标");
                    subtitle(ui, format!("近 {} 天计划达标率与当前连续天数", *period));
                    let mut empty = true;
                    for h in array(&state["habits"])
                        .iter()
                        .filter(|h| h["archived"] != true)
                    {
                        empty = false;
                        let (done, total) = (0..*period)
                            .map(|i| today - Duration::days(i as i64))
                            .filter(|d| due(h, *d))
                            .fold((0, 0), |(done, total), d| {
                                (done + u64::from(complete(h, d)), total + 1)
                            });
                        let current = streak(h, today, today).current;
                        ui.add_space(4.);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(text(&h["name"])).color(INK).strong());
                            subtitle(
                                ui,
                                format!(
                                    "{done} / {total} 天  ·  {}  ·  连续 {current} 天",
                                    percentage(done, total)
                                ),
                            );
                        });
                        meter(ui, done, total);
                    }
                    if empty {
                        subtitle(ui, "新建习惯后，打卡进度会显示在这里。");
                    }
                });
            });
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    subhead(ui, "截止提醒");
                    ui.colored_label(
                        if data.late > 0 { AMBER } else { SUB },
                        format!("逾期 {} 项", data.late),
                    );
                    subtitle(
                        ui,
                        format!("从今天起 7 天内截止 {} 项（含收集箱）", data.upcoming),
                    );
                });
                if data.deadlines.is_empty() {
                    subtitle(ui, "没有逾期或即将截止的待办。");
                }
                for (d, name) in &data.deadlines {
                    ui.horizontal_wrapped(|ui| {
                        let label = if *d == today {
                            "今天".into()
                        } else {
                            d.to_string()
                        };
                        ui.colored_label(if *d < today { AMBER } else { GREEN }, label);
                        ui.label(name);
                    });
                }
            });
            ui.add_space(10.);
        });
    jump
}

#[cfg(test)]
mod tests {
    use super::*;
    fn day(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }
    fn sample() -> Value {
        json!({"id":"a","name":"阅读","goal":20,"unit":"分钟","icon":2,
            "days":[1,2,3,4,5],"start":"2027-03-01","archived":false,
            "logs":{"2027-03-04":20,"2027-03-05":30,"2027-03-08":18}})
    }
    #[test]
    fn weekdays_streak_excludes_rest_days_and_open_today() {
        let h = sample();
        let monday = day("2027-03-08");
        assert_eq!(
            streak(&h, monday, monday),
            Streak {
                current: 2,
                best: 2,
                total: 2
            }
        );
        assert_eq!(streak(&h, monday, monday + Duration::days(1)).current, 0);
        let updated = record(&h, monday, monday, 20).unwrap();
        assert_eq!(streak(&updated, monday, monday).current, 3);
        assert_eq!(h["logs"]["2027-03-08"], 18);
        assert!(!due(&h, day("2027-03-06")));
        assert!(record(&h, day("2027-03-06"), monday, 20).is_none());
        assert!(record(&h, day("2027-03-09"), monday, 20).is_none());
        assert!(record(&h, monday, monday, 100000).is_none());
        assert!(record(&h, monday, monday, 0).unwrap()["logs"]["2027-03-08"].is_null());
    }
    #[test]
    fn edits_preserve_past_plans_and_archival_pauses_streaks() {
        let today = day("2027-03-08");
        let h = revise(&sample(), &json!({"goal":40}), today);
        assert!(complete(&h, day("2027-03-05")));
        assert_eq!(goal(plan(&h, "2027-03-08")), 40);
        let h = revise(&h, &json!({"goal":18}), today);
        assert_eq!(array(&h["history"]).len(), 1);
        let archived = revise(&h, &json!({"archived":true}), day("2027-03-09"));
        assert!(!due(&archived, day("2027-03-10")));
        let later = day("2027-04-01");
        let restored = revise(&archived, &json!({"archived":false}), later);
        assert_eq!(streak(&restored, later, later).current, 3);
        assert!(due(&restored, later));
        assert_eq!(totals(&[restored], today, false), (1, 1));
    }
    #[test]
    fn new_habit_and_edit_validation() {
        let today = day("2027-03-08");
        let mut draft = Draft::new(today, "  ", "次", 1, 0);
        assert!(draft.save(today).is_err());
        draft.name = "散步".into();
        draft.days = [false; 7];
        assert!(draft.save(today).is_err());
        draft.days[0] = true;
        let h = draft.save(today).unwrap();
        assert_eq!(h["days"], json!([1]));
        assert_eq!(h["logs"], json!({}));
        let original = json!({"tasks":[],"habits":[]});
        let updated = replace(&original, h.clone());
        let updated = replace(&updated, record(&h, today, today, 1).unwrap());
        assert_eq!(array(&updated["habits"]).len(), 1);
        assert_eq!(updated["habits"][0]["logs"]["2027-03-08"], 1);
        assert!(array(&original["habits"]).is_empty());
    }
    #[test]
    fn workload_uses_plan_date_and_deadlines_include_inbox() {
        let state = json!({"categories":[{"id":"c0","name":"工作"}],"tasks":[
            {"date":"2028-02-24","done":true,"duration":60,"deadline":"2028-02-28","cat":"c0"},
            {"date":"2028-02-23","done":false,"duration":120,"deadline":"2028-02-29","cat":"c0"},
            {"date":"2028-02-29","done":false,"duration":45,"deadline":"2028-03-01","cat":"c0"},
            {"date":"2028-03-01","done":false,"cat":"deleted"},
            {"date":"","inbox":true,"deadline":"2028-03-07","done":false},
            {"date":"2028-03-02","deadline":"2028-03-08","done":false}
        ]});
        let r = report(&state, day("2028-03-01"), 7);
        assert_eq!(
            r.summary,
            Work {
                total: 3,
                done: 1,
                minutes: 135,
                left: 75
            }
        );
        assert_eq!((r.late, r.upcoming), (1, 2));
        assert_eq!(r.groups[0].0, "工作");
        assert_eq!(r.groups[1].0, "无分类");
        assert_eq!(r.days[5].minutes, 45);
        assert_eq!(r.days[6].minutes, 30);
    }
}
