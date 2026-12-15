use super::*;

fn edit(ui: &mut Ui, label: &str, value: &mut String, hint: &str, secret: bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_sized([100., 26.], Label::new(label).halign(Align::Min));
        changed = ui
            .add(
                TextEdit::singleline(value)
                    .hint_text(hint)
                    .password(secret)
                    .desired_width(f32::INFINITY),
            )
            .changed();
    });
    changed
}
fn select(ui: &mut Ui, id: &str, v: &mut String, choices: &[(&str, &str)]) {
    let label = choices.iter().find(|p| p.0 == v).map_or("无", |p| p.1);
    ComboBox::from_id_salt(id)
        .selected_text(label)
        .width(114.)
        .show_ui(ui, |ui| {
            for (key, label) in choices {
                ui.selectable_value(v, (*key).to_string(), *label);
            }
        });
}
impl Daily {
    pub(super) fn dialogs(&mut self, ctx: &Context) {
        if self.dialog == Dialog::Off {
            return;
        }
        let name = match self.dialog {
            Dialog::Edit => {
                if self.draft.id.is_empty() {
                    "新建待办"
                } else {
                    "编辑待办"
                }
            }
            Dialog::Chat => "AI 日程助手",
            Dialog::Connect => "同步与设置",
            Dialog::Import => "从备份恢复",
            Dialog::Encrypted => "合并加密备份",
            Dialog::Trash => "最近删除",
            Dialog::Category => "新建清单",
            _ => return,
        };
        let modal=Modal::new(Id::new(name)).area(Modal::default_area(Id::new(name)).default_height(ctx.screen_rect().height()-40.)).frame(panel()).show(ctx,|ui|{
            ui.set_width(590.);
            ui.horizontal(|ui|{
                ui.heading(name);
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if button(ui,"关闭",false){self.dialog=Dialog::Off;}
                });
            });
            ui.separator();
            ScrollArea::vertical().id_salt(name).max_height(ctx.screen_rect().height()-167.).show(ui,|ui|{
                ui.set_width(ui.available_width());
                match self.dialog{
                    Dialog::Chat=>self.chat_ui(ui),
                    Dialog::Edit=>self.edit_task(ui),
                    Dialog::Connect=>self.connection(ui),
                    Dialog::Import=>self.import(ui),
                    Dialog::Encrypted=>{
                        ui.label(format!("本机 {} 项，备份 {} 项。将合并并保留冲突副本，合并不会修改外部文件。",rows(&self.state).len(),rows(&self.pending).len()));
                        if !self.busy&&primary(ui,"确认合并到本机"){
                            self.network.auto=false;
                            let result=sync::merge(&self.state,&self.pending).and_then(|next|{
                                self.store.save(&self.state,&next)?;self.state=next;Ok(())
                            });
                            match result{
                                Ok(())=>{self.pending=V::Null;self.dialog=Dialog::Off;self.undo=None;self.message("已合并加密备份，自动同步已暂停");},
                                Err(e)=>self.error(e)
                            }
                        }
                    }
                    Dialog::Trash=>self.trash(ui),
                    Dialog::Category=>{
                        edit(ui,"清单名称",&mut self.cat_name,"如 个人项目",false);
                        if primary(ui,"保存"){
                            let name=self.cat_name.trim().to_string();
                            let mut next=self.state.clone();let cats=next["categories"].as_array_mut().unwrap();
                            if name.is_empty()||name.chars().count()>16||cats.iter().any(|c|c["name"]==name){
                                self.error("请填写 1 到 16 字的清单名称，不能与已有清单重复");
                            }else{
                                cats.push(json!({"id":zak_core::id(),"color":cats.len()%8,"name":name}));
                                if self.apply(json!({"op":"replace","next":next}),"清单已添加"){self.cat_name.clear();self.dialog=Dialog::Off;}
                            }
                        }
                    }
                    _=>()
                }
            });
            if self.bad||self.dialog==Dialog::Connect{
                ui.separator();ui.colored_label(if self.bad{RED}else{GREEN},&self.status);
            }
        });
        if modal.should_close() && self.dialog != Dialog::Edit {
            self.dialog = Dialog::Off;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.dialog = Dialog::Off;
        }
    }
    fn edit_task(&mut self, ui: &mut Ui) {
        let t = &mut self.draft;
        let title = ui.add(
            TextEdit::singleline(&mut t.title)
                .hint_text("待办名称")
                .font(TextStyle::Heading)
                .desired_width(f32::INFINITY),
        );
        if t.focus {
            title.request_focus();
            t.focus = false;
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut t.important, "重要");
            ui.checkbox(&mut t.inbox, "暂不排期，放入收集箱");
            ui.label("清单");
            let mut cats = vec![("", "无分类")];
            cats.extend(
                items(&self.state["categories"])
                    .iter()
                    .map(|c| (text(&c["id"]), text(&c["name"]))),
            );
            select(ui, "cat", &mut t.cat, &cats);
        });
        if !t.inbox {
            ui.horizontal(|ui| {
                ui.label("计划日期");
                ui.add(
                    TextEdit::singleline(&mut t.date)
                        .desired_width(108.)
                        .hint_text("YYYY-MM-DD"),
                );
                if button(ui, "今天", false) {
                    t.date = today().to_string();
                }
                if button(ui, "明天", false) {
                    t.date = (today() + Duration::days(1)).to_string();
                }
                ui.label("时间");
                ui.add(
                    TextEdit::singleline(&mut t.time)
                        .desired_width(80.)
                        .hint_text("09:30"),
                );
            });
            ui.horizontal(|ui| {
                ui.label("重复");
                select(
                    ui,
                    "repeat",
                    &mut t.repeat,
                    &[
                        ("none", "不重复"),
                        ("daily", "每天"),
                        ("workdays", "工作日"),
                        ("weekly", "每周"),
                        ("monthly", "每月"),
                    ],
                );
                ui.label("提醒");
                let lead = |n| match n {
                    -1 => "不提醒".to_owned(),
                    0 => "准时".into(),
                    _ => format!("提前 {n} 分"),
                };
                ComboBox::from_id_salt("lead")
                    .selected_text(lead(t.lead))
                    .show_ui(ui, |ui| {
                        for v in [-1, 0, 5, 10, 15, 30, 60, 1440] {
                            ui.selectable_value(&mut t.lead, v, lead(v));
                        }
                    });
            });
        }
        ui.horizontal(|ui| {
            ui.label("预计用时");
            ui.add(
                DragValue::new(&mut t.duration)
                    .range(1..=1440)
                    .suffix(" 分钟"),
            );
            ui.add_space(8.);
            ui.label("截止日期");
            ui.add(
                TextEdit::singleline(&mut t.deadline)
                    .desired_width(126.)
                    .hint_text("YYYY-MM-DD"),
            );
        });
        edit(ui, "标签", &mut t.tags, "多个标签用逗号隔开", false);
        ui.label("子任务");
        let mut steps: Vec<String> = t.steps.lines().map(str::to_string).collect();
        let mut changed = false;
        for step in steps.iter_mut().filter(|s| !s.trim().is_empty()) {
            let mut done = step.starts_with("[x] ");
            let title = step.trim_start_matches("[x] ");
            if ui.checkbox(&mut done, title).changed() {
                *step = if done {
                    format!("[x] {title}")
                } else {
                    title.to_string()
                };
                changed = true;
            }
        }
        if changed {
            t.steps = steps.join("\n");
        }
        ui.collapsing("编辑步骤", |ui| {
            ui.add(
                TextEdit::multiline(&mut t.steps)
                    .hint_text("每行一个步骤")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
        });
        ui.add(
            TextEdit::multiline(&mut t.notes)
                .hint_text("补充备注")
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        let mut task = json!({"title":t.title,"date":if t.inbox{""}else{t.date.trim()},"time":if t.inbox{""}else{t.time.trim()},
            "notes":t.notes,"cat":t.cat,"id":t.id,"duration":t.duration,"important":t.important,"deadline":t.deadline.trim(),
            "remind":!t.inbox&&t.lead>=0,"lead":t.lead.max(0),"repeat":if t.inbox{"none"}else{t.repeat.as_str()},
            "tags":t.tags.split([',','，','、']).map(|s|s.trim().trim_start_matches('#')).filter(|s|!s.is_empty()).collect::<Vec<_>>(),
            "subtasks":t.steps.lines().map(str::trim).filter(|s|!s.is_empty()).map(|s|json!({"title":s.trim_start_matches("[x] "),"done":s.starts_with("[x] ")})).collect::<Vec<_>>()});
        if t.inbox {
            task["inbox"] = json!(true);
        }
        if zak_core::overlap(&task, rows(&self.state)) {
            ui.colored_label(RED, "这个时段已有其他安排，仍可保留两项。");
        }
        if !t.deadline.is_empty() && !t.inbox && t.deadline < t.date {
            ui.colored_label(RED, "计划日期晚于截止日期。");
        }
        let id = t.id.clone();
        let empty_date = !t.inbox && t.date.trim().is_empty();
        ui.separator();
        ui.horizontal(|ui| {
            if !id.is_empty() {
                if ui.button(RichText::new("删除").color(RED)).clicked()
                    && self.apply(json!({"op":"remove","id":id}), "已移到最近删除")
                {
                    self.dialog = Dialog::Off;
                }
                if button(ui, "专注 25 分", false) {
                    self.focus_title = self.draft.title.clone();
                    self.focus_end = Some(epoch() + 1500000);
                    self.dialog = Dialog::Off;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, "保存待办")
                    || ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter))
                {
                    if empty_date {
                        self.error("请选择计划日期或勾选收集箱");
                        return;
                    }
                    if self.apply(json!({"op":"save","task":task}), "待办已保存") {
                        self.dialog = Dialog::Off;
                        if self.draft.inbox {
                            self.choose(Page::Library);
                            self.tab = 1;
                        } else if let Ok(d) = self.draft.date.trim().parse() {
                            self.go(d);
                        }
                    }
                }
                if button(ui, "取消", false) {
                    self.dialog = Dialog::Off;
                }
            });
        });
    }
    fn connection(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("设备互联  ·  WebDAV").strong().size(17.));
        small(ui,"在各端使用同一个 HTTPS .json 文件地址和独立加密口令。云端只接收密文。首次连接将合并两端记录，冲突会保留副本。请先导出备份。");
        let mut push = false;
        let mut disconnect = false;
        let mut backup = false;
        ui.add_enabled_ui(!self.busy, |ui| {
            let n = &mut self.network;
            let changed = edit(
                ui,
                "文件地址",
                &mut n.url,
                "https://dav.example.com/zak/daily.json",
                false,
            ) | edit(ui, "用户名", &mut n.user, "WebDAV 用户名", false)
                | edit(ui, "应用密码", &mut n.password, "用于服务认证", true)
                | edit(
                    ui,
                    "加密口令",
                    &mut n.pass,
                    "至少 14 个字符，遗失无法恢复",
                    true,
                )
                | edit(ui, "确认口令", &mut n.again, "再次输入加密口令", true);
            if changed {
                n.auto = false;
            }
            ui.checkbox(
                &mut n.auto,
                "本次运行自动同步，每分钟检查一次，编辑后约 6 秒同步",
            );
            ui.horizontal(|ui| {
                push = primary(ui, "合并并同步");
                backup = button(ui, "导出加密备份", true);
                disconnect = button(ui, "断开并清除凭据", false);
            });
        });
        if backup {
            if self.network.pass != self.network.again || self.network.pass == self.network.password
            {
                self.error("请使用独立的加密口令，并确认两次输入相同");
            } else {
                match sync::seal(&self.state, &self.network.pass)
                    .and_then(|e| self.store.encrypted(&e))
                {
                    Ok(p) => {
                        self.path = p.display().to_string();
                        self.message("已导出加密备份，文件位于本机目录");
                    }
                    Err(e) => self.error(e),
                }
            }
        }
        if push {
            self.start_sync(ui.ctx());
        }
        if disconnect {
            self.network = Network::default();
            self.message("连接信息已清除");
        }
        ui.separator();
        ui.label(RichText::new("在线 AI").strong().size(17.));
        small(ui,"本地助手不用联网。仅在主动点击在线 AI 时发送提问和授权的日程。所有登录信息、口令和模型密钥仅保留在内存。");
        edit(
            ui,
            "模型接口",
            &mut self.network.api,
            "https://…/v1/chat/completions",
            false,
        );
        edit(
            ui,
            "模型 ID",
            &mut self.network.model,
            "服务商提供的模型名称",
            false,
        );
        edit(
            ui,
            "API 密钥",
            &mut self.network.token,
            "仅使用专用模型密钥",
            true,
        );
        ui.separator();
        ui.checkbox(
            &mut self.ball,
            "悬浮球  ·  拖动定位，单击唤出，右键快速添加",
        );
        if self.shortcut_ok {
            small(
                ui,
                "Ctrl / ⌘ + Shift + Space 切换窗口，Ctrl / ⌘ + Shift + A 快速添加",
            );
        } else {
            ui.colored_label(RED, "全局快捷键注册失败，请检查按键冲突。");
        }
        small(
            ui,
            "开启悬浮球时关闭主窗口会继续运行，彻底退出请点击底部的「退出」。",
        );
        ui.separator();
        ui.label(RichText::new("迁移与备份").strong().size(17.));
        small(ui, format!("本机目录    {}", self.store.dir.display()));
        ui.horizontal(|ui| {
            if button(ui, "导出 JSON 明文备份", true) {
                match self.store.backup(&self.state) {
                    Ok(p) => {
                        self.path = p.display().to_string();
                        self.message("已导出明文备份，请妥善保管");
                    }
                    Err(e) => self.error(e),
                }
            }
            if button(ui, "打开目录", false) {
                let app = if cfg!(target_os = "windows") {
                    "explorer.exe"
                } else if cfg!(target_os = "macos") {
                    "/usr/bin/open"
                } else {
                    "xdg-open"
                };
                if std::process::Command::new(app)
                    .arg(&self.store.dir)
                    .spawn()
                    .is_err()
                {
                    self.error("无法自动打开目录");
                }
            }
        });
        edit(
            ui,
            "备份路径",
            &mut self.path,
            "可直接将 JSON 文件拖入窗口",
            false,
        );
        if button(ui, "预览导入", true) {
            self.load_preview();
        }
    }
    pub(super) fn load_preview(&mut self) {
        let path = PathBuf::from(self.path.trim().trim_matches('"'));
        if self.busy || self.queued.is_some() {
            self.error("正在同步或有更新待合并，请关闭对话框后重试");
            return;
        }
        if let Ok(envelope) = store::read_envelope(&path) {
            match sync::open(&envelope, &self.network.pass) {
                Ok(v) => {
                    self.pending = v;
                    self.dialog = Dialog::Encrypted;
                    self.bad = false;
                }
                Err(e) => {
                    self.dialog = Dialog::Connect;
                    self.error(format!("{e} 在上方输入加密口令后再点预览导入。"));
                }
            }
            return;
        }
        match store::read(&path) {
            Ok(v) => {
                self.pending = v;
                self.dialog = Dialog::Import;
                self.bad = false;
            }
            Err(e) => self.error(e),
        }
    }
    fn import(&mut self, ui: &mut Ui) {
        ui.label(format!(
            "包含 {} 项待办、{} 份清单和 {} 个习惯。",
            rows(&self.pending).len(),
            items(&self.pending["categories"]).len(),
            items(&self.pending["habits"]).len()
        ));
        ui.colored_label(
            RED,
            "恢复将替换本机数据并暂停自动同步，原来的数据将另存备份。",
        );
        if !self.busy && primary(ui, "备份原数据并替换") {
            if self.store.read_only {
                let bad = self.store.dir.join("daily.json");
                if let Err(e) = std::fs::rename(
                    bad,
                    self.store.dir.join(format!("damaged-{}.json", epoch())),
                ) {
                    self.error(e.to_string());
                    return;
                }
                self.store.read_only = false;
            } else if let Err(e) = self.store.backup(&self.state) {
                self.error(e);
                return;
            }
            self.network.auto = false;
            if self.apply(json!({"op":"import","next":self.pending}), "备份已导入") {
                self.dialog = Dialog::Off;
                self.go(today());
                self.pending = V::Null;
            }
        }
    }
    fn trash(&mut self, ui: &mut Ui) {
        let trash = items(&self.state["trash"]).to_vec();
        if trash.is_empty() {
            small(ui, "没有已删除的待办。");
        }
        for e in trash {
            let t = &e["task"];
            ui.horizontal(|ui| {
                if button(ui, "还原", true)
                    && self.apply(json!({"op":"restore","id":t["id"]}), "待办已还原")
                {
                    self.dialog = Dialog::Off;
                }
                ui.label(text(&t["title"]));
                small(ui, text(&t["date"]));
            });
        }
    }
}
