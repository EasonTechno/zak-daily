//! Native schedule assistant. The UI owns opt-in sharing and selection, while
//! the shared engine creates previews. No preview mutates the live schedule.
use super::*;

const GROUPS: [&str; 2] = ["create", "updates"];

fn chosen(row: &V) -> bool {
    row["_selected"] != false
}

// Keep UI metadata out of both the transaction and the durable task schema.
fn chosen_rows(answer: &V, group: &str) -> Vec<V> {
    items(&answer[group])
        .iter()
        .filter(|row| chosen(row))
        .map(|row| {
            let mut copy = row.clone();
            if let Some(object) = copy.as_object_mut() {
                object.remove("_selected");
            }
            copy
        })
        .collect()
}

fn summary(task: &V) -> String {
    let time = text(&task["time"]);
    let mut fields = vec![
        format!(
            "{}  {}",
            text(&task["date"]),
            if time.is_empty() { "未定时" } else { time }
        ),
        format!("{} 分钟", total(task)),
        if task["important"] == true {
            "重要"
        } else {
            "普通"
        }
        .to_owned(),
        if task["done"] == true {
            "已完成"
        } else {
            "待完成"
        }
        .to_owned(),
    ];
    let n = items(&task["subtasks"]).len();
    if n > 0 {
        fields.push(format!("{} 个步骤", n));
    }
    fields.join("  ·  ")
}

fn preview_row(ui: &mut Ui, state: &V, patch: &mut V, create: bool) {
    let original = if create {
        None
    } else {
        rows(state).iter().find(|t| t["id"] == patch["id"])
    };
    let mut after = original.cloned().unwrap_or(V::Null);
    if let Some(fields) = patch.as_object() {
        for (name, value) in fields {
            if name != "_selected" {
                after[name] = value.clone();
            }
        }
    }
    let old_steps = original.map_or(0, |t| items(&t["subtasks"]).len());
    let mut selected = chosen(patch);
    Frame::new()
        .fill(if selected { WHITE } else { BG })
        .stroke(Stroke::new(1., LINE))
        .corner_radius(11)
        .inner_margin(11)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.;
            let heading = format!(
                "{}   {}",
                if create { "新增" } else { "修改" },
                text(&after["title"])
            );
            if ui
                .checkbox(&mut selected, RichText::new(heading).color(INK).strong())
                .changed()
            {
                patch["_selected"] = json!(selected);
            }
            if let Some(old) = original {
                small(ui, format!("原来    {}", summary(old)));
            }
            ui.label(
                RichText::new(format!(
                    "{}    {}",
                    if create { "安排" } else { "改为" },
                    summary(&after)
                ))
                .size(14.)
                .color(if selected { GREEN } else { MUTED }),
            );
            let mut notes = vec![];
            if let Some(cat) = items(&state["categories"])
                .iter()
                .find(|c| c["id"] == after["cat"])
            {
                notes.push(text(&cat["name"]).to_owned());
            }
            let repeat = match text(&after["repeat"]) {
                "daily" => "每天",
                "workdays" => "工作日",
                "weekly" => "每周",
                "monthly" => "每月",
                _ => "",
            };
            if !repeat.is_empty() {
                notes.push(format!("{}重复", repeat));
                if patch["done"] == true && after["nextId"].is_null() {
                    notes.push("完成后将生成下一次待办".into());
                }
            }
            if after["remind"] == true {
                notes.push("已开启提醒".into());
            }
            if !text(&after["deadline"]).is_empty() {
                notes.push(format!("截止 {}", text(&after["deadline"])));
            }
            if !notes.is_empty() {
                small(ui, notes.join("  ·  "));
            }
            for item in items(&after["subtasks"]).iter().skip(old_steps) {
                small(ui, format!("＋  {}", text(&item["title"])));
            }
        });
}

impl Daily {
    pub(super) fn chat(&mut self, initial: &str) {
        self.dialog = Dialog::Chat;
        if self.busy || (initial.is_empty() && self.answer["_unread"] == true) {
            return;
        }
        self.prompt = initial.to_owned();
        self.clear_answer();
        self.network.include = false;
        if !initial.trim().is_empty() {
            self.ask_local();
        }
    }

    fn clear_answer(&mut self) {
        self.answer = V::Null;
        self.answer_state = V::Null;
    }

    fn assistant_request(&self, op: &str) -> V {
        let now = Local::now();
        json!({"op":op,"text":self.prompt.trim(),"today":now.date_naive().to_string(),
            "selected":self.selected.to_string(),"nowTime":now.format("%H:%M").to_string(),
            "include":op=="prompt" && self.network.include})
    }

    fn ask_local(&mut self) {
        self.clear_answer();
        match zak_core::assistant::ask(&self.state, &self.assistant_request("ask")) {
            Ok(answer) => {
                self.answer_state = self.state.clone();
                self.answer = answer;
                self.message("已在本机处理，未发送数据");
            }
            Err(error) => self.error(error),
        }
    }

    fn ask_provider(&mut self, ctx: Context) {
        self.clear_answer();
        let mut request = self.assistant_request("prompt");
        let messages = match zak_core::assistant::ask(&self.state, &request) {
            Ok(mut out) => out["messages"].take(),
            Err(error) => {
                self.error(error);
                return;
            }
        };
        // Resolve numbered references against exactly the snapshot shared with
        // the provider. Never pass sync credentials or an entire Network value.
        let snapshot = self.state.clone();
        self.answer_state = snapshot.clone();
        let api = self.network.api.trim().to_owned();
        let model = self.network.model.trim().to_owned();
        let key = self.network.token.trim().to_owned();
        let tx = self.tx.clone();
        self.network.include = false;
        self.busy = true;
        self.message("正在请求 AI 服务…");
        let worker = std::thread::Builder::new()
            .name("zak-assistant".into())
            .spawn(move || {
                let result = transport::chat(&api, &key, &model, &messages).and_then(|raw| {
                    request["op"] = json!("decode");
                    request["answer"] = V::String(raw);
                    let mut answer = zak_core::assistant::ask(&snapshot, &request)?;
                    answer["_online"] = json!(true);
                    answer["_unread"] = json!(true);
                    Ok(answer)
                });
                let _ = tx.send(Event::Answered(result));
                ctx.request_repaint();
            });
        if worker.is_err() {
            self.busy = false;
            self.clear_answer();
            self.error("无法启动 AI 请求，请稍后重试。");
        }
    }

    fn confirm_answer(&mut self) {
        if self.busy || self.state != self.answer_state {
            self.error("日程已变化，请重新生成建议。");
            return;
        }
        let create = chosen_rows(&self.answer, "create");
        let updates = chosen_rows(&self.answer, "updates");
        let count = create.len() + updates.len();
        if count == 0 {
            return;
        }
        let destination = create
            .iter()
            .chain(&updates)
            .find_map(|t| text(&t["date"]).parse::<NaiveDate>().ok());
        let request = json!({"op":"apply","create":create,"updates":updates});
        if self.apply(request, &format!("已确认 {} 项更改", count)) {
            if let Some(d) = destination {
                self.go(d);
            }
            self.clear_answer();
            self.prompt.clear();
            self.dialog = Dialog::Off;
        }
    }

    pub(super) fn chat_ui(&mut self, ui: &mut Ui) {
        let date = self.selected.to_string();
        let (count, mins) = rows(&self.state)
            .iter()
            .filter(|t| t["date"] == date && t["done"] != true)
            .fold((0usize, 0u64), |(n, m), t| (n + 1, m + total(t)));
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("{}  周{}", date, weekday(self.selected)))
                    .strong()
                    .color(INK),
            );
            small(ui, format!("还有 {} 项  ·  预计 {} 分钟", count, mins));
        });
        let ready = !self.network.api.trim().is_empty()
            && !self.network.model.trim().is_empty()
            && !self.network.token.trim().is_empty();
        let mut local = false;
        let mut online = false;
        ui.add_enabled_ui(!self.busy, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x=5.;
                for (label, prompt) in [
                    ("明天安排","明天有什么安排？"),("找空档","找 45 分钟空档"),
                    ("智能排程","智能排程"),("本周减负","平衡本周任务"),("每日复盘","每日复盘")
                ] {
                    if button(ui,label,true) { self.prompt = prompt.into(); local=true; }
                }
            });
            let id = ui.make_persistent_id("assistant-prompt");
            if !self.busy && ui.memory(|m| m.has_focus(id)) && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND,Key::Enter)) {
                local = true;
            }
            if ui.add(TextEdit::multiline(&mut self.prompt).id(id).desired_rows(3)
                .desired_width(f32::INFINITY).char_limit(2000).margin(Margin::symmetric(11,10))
                .hint_text("明天下午三点开会 45 分钟，晚上七点跑步\n也可以说「把周报移到周五」或「查找 会议」")).changed() {
                self.clear_answer();
            }
            ui.horizontal_wrapped(|ui| {
                if primary(ui,"本地处理") { local=true; }
                if ready && button(ui,"发送给 AI",true) { online=true; }
                if button(ui, if ready {"AI 设置"} else {"配置 AI 服务"}, false) {
                    self.dialog=Dialog::Connect;
                }
                if !self.prompt.is_empty() && button(ui,"清空",false) {
                    self.prompt.clear();
                    self.clear_answer();
                }
            });
            if ready {
                let end = (self.selected+Duration::days(6)).to_string();
                let n = rows(&self.state).iter().filter(|t| {
                    let d = text(&t["date"]);
                    t["inbox"] != true && d >= date.as_str() && d <= end.as_str()
                }).count();
                ui.checkbox(&mut self.network.include,
                    format!("本次与 AI 共享 {} 至 {} 的 {} 项日程",date,end,n));
                let host = self.network.api.trim().strip_prefix("https://").and_then(|s| s.split('/').next())
                    .filter(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || b".-:".contains(&c)))
                    .unwrap_or("已设置的服务");
                let scope = if self.network.include {"，以及待办标题、日期时间、时长、重要标记、完成状态和截止日"} else {"，不含待办"};
                small(ui,format!("点击「发送给 AI」才会向 {} 发送本次提问、当前日期时间和选中日期{}。",host,scope));
            } else {
                small(ui,"本地处理无需联网。每行可写一件事，所有更改都需确认。");
            }
        });
        if local && !self.busy {
            self.ask_local();
        } else if online && !self.busy {
            self.ask_provider(ui.ctx().clone());
        }
        if self.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                small(ui, "请求处理中…");
            });
            return;
        }
        if !self.answer.is_object() {
            return;
        }
        if let Some(answer) = self.answer.as_object_mut() {
            answer.remove("_unread");
        }
        ui.separator();
        if self.state != self.answer_state {
            ui.colored_label(RED, "日程已发生变化，请重新提问。当前建议不会写入日程。");
            return;
        }
        let source = if self.answer["_online"] == true {
            "AI 建议"
        } else {
            "本地结果"
        };
        ui.label(RichText::new(source).color(GREEN).strong());
        ui.add(Label::new(text(&self.answer["message"])).wrap());
        let count: usize = GROUPS.iter().map(|g| items(&self.answer[*g]).len()).sum();
        if count == 0 {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("更改预览  ·  {} 项", count)).strong());
            for (name, value) in [("全选", true), ("全不选", false)] {
                if button(ui, name, false) {
                    for group in GROUPS {
                        if let Some(rows) = self.answer[group].as_array_mut() {
                            for row in rows {
                                row["_selected"] = json!(value);
                            }
                        }
                    }
                }
            }
        });
        let mut picked = 0;
        for group in GROUPS {
            if let Some(rows) = self.answer[group].as_array_mut() {
                for (i, row) in rows.iter_mut().enumerate() {
                    ui.push_id((group, i), |ui| {
                        preview_row(ui, &self.answer_state, row, group == "create")
                    });
                    if chosen(row) {
                        picked += 1;
                    }
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled_ui(picked > 0, |ui| {
                    primary(ui, format!("确认更改 {} 项", picked))
                })
                .inner
            {
                self.confirm_answer();
            }
            if button(ui, "放弃建议", false) {
                self.clear_answer();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_checked_rows_reach_the_transaction_without_view_metadata() {
        let state = zak_core::empty();
        let mut preview = zak_core::assistant::ask(
            &state,
            &json!({
                "op":"ask","today":"2027-03-16","selected":"2027-03-16","nowTime":"09:00",
                "text":"明天上午九点开会，下午三点跑步"
            }),
        )
        .unwrap();
        preview["create"][0]["_selected"] = json!(false);
        preview["create"][1]["_selected"] = json!(true);
        let create = chosen_rows(&preview, "create");
        assert_eq!(create.len(), 1);
        assert_eq!(create[0]["title"], "跑步");
        assert!(create[0].get("_selected").is_none());
        let applied = run(
            &state,
            &json!({"op":"apply","create":create,"updates":[],"device":"unit-test"}),
        )
        .unwrap();
        assert_eq!(rows(&applied["state"]).len(), 1);
        assert!(rows(&state).is_empty());
        let id = &rows(&applied["state"])[0]["id"];
        let edits =
            json!({"updates":[{"id":id,"done":true},{"id":"unselected","_selected":false}]});
        assert_eq!(
            chosen_rows(&edits, "updates"),
            vec![json!({"id":id,"done":true})]
        );
    }
}
