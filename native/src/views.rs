use super::*;

fn label(p: &Painter, pos: Pos2, s: impl ToString, size: f32, color: Color32) {
    p.text(
        pos,
        Align2::LEFT_CENTER,
        s,
        FontId::proportional(size),
        color,
    );
}
fn counts(day: &[&V]) -> (usize, usize, usize) {
    let done = day.iter().filter(|t| t["done"] == true).count();
    (
        done,
        day.len(),
        (100 * done + day.len() / 2) / day.len().max(1),
    )
}
fn banner(ui: &mut Ui, date: NaiveDate, day: &[&V]) {
    let (done, n, percent) = counts(day);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 117.), Sense::hover());
    let p = ui.painter_at(rect);
    let x = rect.left();
    let y = rect.top();
    let r = rect.right();
    p.rect_filled(rect, 18, Color32::from_rgb(219, 242, 232));
    p.circle_filled(
        pos2(r - 205., y + 39.),
        24.,
        Color32::from_rgb(255, 218, 147),
    );
    for (i, color) in [
        Color32::from_rgb(190, 228, 214),
        Color32::from_rgb(155, 209, 191),
        Color32::from_rgb(92, 172, 149),
    ]
    .iter()
    .enumerate()
    {
        let mut mesh = Mesh::default();
        mesh.colored_vertex(pos2(r - 642., y + 117.), *color);
        mesh.colored_vertex(pos2(r - 642., y + 117.), *color);
        for j in 1..=120 {
            let f = j as f32 / 120.;
            let b = (f * 8. + i as f32 * 2.45).sin() * 10. + (f * 14. + i as f32).cos() * 5.;
            let h = f.sqrt() * (92. - i as f32 * 21. + b);
            let next = pos2(r - 642. + 642. * f, y + 117. - h);
            mesh.colored_vertex(next, *color);
            mesh.colored_vertex(pos2(next.x, y + 117.), *color);
            let a = 2 * j;
            mesh.add_triangle(a - 2, a, a + 1);
            mesh.add_triangle(a - 2, a + 1, a - 1);
        }
        p.add(Shape::mesh(mesh));
    }
    for (i, h) in [
        19., 30., 24., 41., 52., 38., 55., 73., 45., 63., 72., 51., 68., 83.,
    ]
    .iter()
    .enumerate()
    {
        let xx = r - 283. + i as f32 * 21.;
        let yy = y + 115. - ((i as f32 * 0.3).cos() * 9. + 10.);
        let color = if i % 2 == 0 {
            Color32::from_rgb(47, 130, 109)
        } else {
            Color32::from_rgb(34, 110, 93)
        };
        p.add(Shape::convex_polygon(
            vec![
                pos2(xx - h * 0.23, yy),
                pos2(xx, yy - h),
                pos2(xx + h * 0.23, yy),
            ],
            color,
            Stroke::NONE,
        ));
    }
    label(
        &p,
        pos2(x + 27., y + 31.),
        format!(
            "{}月{}日     星期{}",
            date.month(),
            date.day(),
            weekday(date)
        ),
        25.,
        INK,
    );
    label(
        &p,
        pos2(x + 28., y + 68.),
        format!("已完成  {done} / {n}  项     ·     还剩  {}  项", n - done),
        15.,
        GREEN,
    );
    let b = pos2(x + 28., y + 91.);
    p.rect_filled(
        Rect::from_min_size(b, vec2(245., 6.)),
        4,
        Color32::from_rgb(183, 222, 205),
    );
    if percent > 0 {
        p.rect_filled(
            Rect::from_min_size(b, vec2(percent as f32 * 2.45, 6.)),
            4,
            GREEN,
        );
    }
}
impl Daily {
    pub(super) fn agenda(&mut self, ui: &mut Ui) {
        let key = self.selected.to_string();
        let day: Vec<V> = rows(&self.state)
            .iter()
            .filter(|t| t["date"] == key)
            .cloned()
            .collect();
        let refs = day.iter().collect::<Vec<_>>();
        let library = self.page == Page::Library;
        if !library {
            banner(ui, self.selected, &refs);
            ui.add_space(6.);
        }
        let w = ui.available_width();
        let left = (w * 0.226).clamp(244., 303.);
        let right = if w >= 1030. && !library {
            (w * 0.225).clamp(224., 276.)
        } else {
            0.
        };
        let a = ui.available_rect_before_wrap();
        let part = |l: f32, r: f32| {
            UiBuilder::new()
                .max_rect(Rect::from_min_max(pos2(l, a.top()), pos2(r, a.bottom())))
                .layout(Layout::top_down(Align::Min))
        };
        ui.scope_builder(part(a.left(), a.left() + left), |ui| {
            ScrollArea::vertical().id_salt("nav-scroll").show(ui, |ui| {
                if !library {
                    self.calendar(ui);
                } else {
                    self.presets(ui);
                }
                self.categories(ui, if library { None } else { Some(&key) });
                if !library && right == 0. {
                    self.statistics(ui, &refs);
                }
            });
        });
        if right > 0. {
            ui.scope_builder(part(a.right() - right, a.right()), |ui| {
                ScrollArea::vertical()
                    .id_salt("stats")
                    .show(ui, |ui| self.statistics(ui, &refs));
            });
        }
        ui.scope_builder(
            part(
                a.left() + left + 15.,
                a.right() - if right > 0. { right + 15. } else { 0. },
            ),
            |ui| {
                let h = ui.available_height();
                panel().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(h - 39.);
                    self.list(ui, library);
                });
            },
        );
    }
    fn calendar(&mut self, ui: &mut Ui) {
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}年{}月", self.month.year(), self.month.month()))
                        .size(17.)
                        .strong(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    ui.spacing_mut().button_padding = vec2(5., 4.);
                    if button(ui, "›", false) && self.month.year() < 9999 {
                        self.month = self.month + Months::new(1);
                    }
                    if button(ui, "今", true) {
                        self.go(today());
                    }
                    if button(ui, "‹", false) && self.month.year() > 1000 {
                        self.month = self.month - Months::new(1);
                    }
                });
            });
            let start =
                self.month - Duration::days(self.month.weekday().num_days_from_monday() as i64);
            let set = rows(&self.state)
                .iter()
                .map(|t| text(&t["date"]).to_string())
                .collect::<HashSet<_>>();
            let w = ui.available_width() / 7.;
            let n = if (start + Duration::days(35)).month() == self.month.month() {
                42
            } else {
                35
            };
            let (a, _) = ui.allocate_exact_size(
                vec2(ui.available_width(), 26. + n as f32 / 7. * 34.),
                Sense::hover(),
            );
            let p = ui.painter().clone();
            for (i, s) in ["一", "二", "三", "四", "五", "六", "日"]
                .iter()
                .enumerate()
            {
                p.text(
                    a.min + vec2(w * (i as f32 + 0.5), 11.),
                    Align2::CENTER_CENTER,
                    s,
                    FontId::proportional(13.),
                    MUTED,
                );
            }
            for i in 0..n {
                let d = start + Duration::days(i);
                let c = a.min + vec2(w * ((i % 7) as f32 + 0.5), 41. + 34. * (i / 7) as f32);
                let r = ui
                    .interact(
                        Rect::from_center_size(c, vec2(w, 32.)),
                        ui.id().with(("date", i)),
                        Sense::click(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand);
                if r.clicked() {
                    self.go(d);
                }
                let on = d == self.selected;
                if on {
                    p.circle_filled(c, 15., GREEN);
                } else if r.hovered() || d == today() {
                    p.circle_filled(c, 14., PALE);
                }
                let color = if on {
                    WHITE
                } else if d == today() {
                    GREEN
                } else if d.month() != self.month.month() {
                    Color32::from_gray(180)
                } else {
                    INK
                };
                p.text(
                    c - vec2(0., 1.),
                    Align2::CENTER_CENTER,
                    d.day(),
                    FontId::proportional(14.),
                    color,
                );
                if set.contains(&d.to_string()) {
                    p.circle_filled(c + vec2(0., 10.), 1.6, if on { WHITE } else { GREEN });
                }
            }
        });
    }
    fn categories(&mut self, ui: &mut Ui, day: Option<&str>) {
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("我的清单").size(17.).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, "＋", false) {
                        self.dialog = Dialog::Category;
                        self.bad = false;
                    }
                });
            });
            for cat in std::iter::once(&json!({"name":"全部待办","id":""}))
                .chain(items(&self.state["categories"]))
            {
                let key = text(&cat["id"]);
                let on = self.category == key;
                let count = rows(&self.state)
                    .iter()
                    .filter(|t| {
                        (key.is_empty() || t["cat"] == key) && day.is_none_or(|d| t["date"] == d)
                    })
                    .count();
                let (a, r) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::click());
                let p = ui.painter();
                if on || r.hovered() {
                    p.rect_filled(a, 8, if on { PALE } else { BG });
                }
                p.circle_filled(
                    a.left_center() + vec2(13., 0.),
                    4.5,
                    if key.is_empty() { GREEN } else { rgb(cat) },
                );
                let s = text(&cat["name"])
                    .chars()
                    .take(((a.width() - 60.) / 15.) as usize)
                    .collect::<String>();
                label(
                    p,
                    a.left_center() + vec2(27., 0.),
                    s,
                    14.,
                    if on { GREEN } else { INK },
                );
                p.text(
                    a.right_center() - vec2(10., 0.),
                    Align2::RIGHT_CENTER,
                    count,
                    FontId::proportional(13.),
                    MUTED,
                );
                if r.on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(text(&cat["name"]))
                    .clicked()
                {
                    self.category = key.into();
                }
            }
        });
    }
    fn presets(&mut self, ui: &mut Ui) {
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.heading("智能视图");
            for (i, name) in [
                "全部",
                "收集箱",
                "未完成",
                "重要",
                "已逾期",
                "未来七天",
                "临近截止",
                "已完成",
            ]
            .iter()
            .enumerate()
            {
                let count = rows(&self.state)
                    .iter()
                    .filter(|t| matches(t, i, today()))
                    .count();
                if button(ui, format!("{name}     {count}"), self.tab == i) {
                    self.tab = i;
                    self.limit = 100;
                }
            }
        });
    }
    fn statistics(&mut self, ui: &mut Ui, day: &[&V]) {
        let (done, n, percent) = counts(day);
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("完成情况").size(17.).strong());
            let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 115.), Sense::hover());
            let p = ui.painter();
            let center = a.left_center() + vec2(49., 0.);
            p.circle_stroke(center, 43., Stroke::new(9., LINE));
            if percent > 0 {
                let pts = (0..=percent)
                    .map(|i| {
                        center
                            + Vec2::angled((i as f32 / 100. - 0.25) * std::f32::consts::TAU) * 43.
                    })
                    .collect();
                p.add(Shape::line(pts, Stroke::new(9., GREEN)));
            }
            p.text(
                center,
                Align2::CENTER_CENTER,
                format!("{percent}%"),
                FontId::proportional(22.),
                INK,
            );
            for (i, (key, num)) in [("完成", done), ("剩余", n - done)].iter().enumerate() {
                let pos = a.left_center() + vec2(113., i as f32 * 32. - 16.);
                label(p, pos, key, 14., MUTED);
                p.text(
                    pos2(a.right() - 2., pos.y),
                    Align2::RIGHT_CENTER,
                    num,
                    FontId::proportional(15.),
                    INK,
                );
            }
            ui.separator();
            let remaining = day
                .iter()
                .filter(|t| t["done"] != true)
                .map(|t| total(t))
                .sum::<u64>();
            small(
                ui,
                format!("预计剩余  {} 小时 {} 分", remaining / 60, remaining % 60),
            );
        });
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("近七天").size(17.).strong());
            let series = (0..7)
                .map(|i| {
                    let d = self.selected - Duration::days(6 - i);
                    let group = rows(&self.state)
                        .iter()
                        .filter(|t| t["date"] == d.to_string())
                        .collect::<Vec<_>>();
                    (d, counts(&group))
                })
                .collect::<Vec<_>>();
            let max = series.iter().map(|a| a.1 .1).max().unwrap_or(1).max(1);
            let count = series.iter().map(|a| a.1 .0).sum::<usize>();
            small(ui, format!("共完成 {count} 项"));
            let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 143.), Sense::hover());
            let w = a.width() / 7.;
            for (i, (d, (done, n, _))) in series.iter().enumerate() {
                let c = a.left_bottom() + vec2(w * (i as f32 + 0.5), -27.);
                let r = ui.interact(
                    Rect::from_center_size(c - vec2(0., 44.), vec2(w, 132.)),
                    ui.id().with(i),
                    Sense::click(),
                );
                if r.on_hover_text(format!("{d}   {done} / {n}")).clicked() {
                    self.go(*d);
                }
                for (v, color) in [(*n, LINE), (*done, GREEN)] {
                    let h = if v == 0 && color == LINE {
                        3.
                    } else {
                        v as f32 / max as f32 * 110.
                    };
                    ui.painter().rect_filled(
                        Rect::from_center_size(c - vec2(0., h / 2.), vec2(w * 0.49, h)),
                        5,
                        color,
                    );
                }
                ui.painter().text(
                    c + vec2(0., 17.),
                    Align2::CENTER_CENTER,
                    if *d == today() { "今" } else { weekday(*d) },
                    FontId::proportional(13.),
                    MUTED,
                );
            }
            if button(ui, "查看工作量与趋势  ›", false) {
                self.choose(Page::Stats);
            }
        });
    }

    fn list(&mut self, ui: &mut Ui, library: bool) {
        ui.horizontal(|ui| {
            let title = if library {
                "待办库".into()
            } else if self.selected == today() {
                "今日待办".into()
            } else {
                format!("{}月{}日", self.selected.month(), self.selected.day())
            };
            ui.label(RichText::new(title).size(21.).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, "＋ 新建待办") {
                    self.begin(&V::Null);
                }
                if self.selected != today() && !library && button(ui, "回到今天", false) {
                    self.go(today());
                }
            });
        });
        if library {
            let r = ui.add(
                TextEdit::singleline(&mut self.query)
                    .hint_text("搜索待办、标签、步骤、清单、日期…")
                    .desired_width(f32::INFINITY),
            );
            if self.capture {
                r.request_focus();
                self.capture = false;
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding = vec2(6., 4.);
                for (label, q) in [
                    ("智能排程", "智能排程"),
                    ("找空档", "找 45 分钟空档"),
                    ("今日复盘", "复盘今天"),
                    ("批量添加", ""),
                ] {
                    if button(ui, label, false) {
                        self.chat(q);
                    }
                }
            });
            ui.horizontal(|ui| {
                for (i, name) in ["全部", "未完成", "已完成"].iter().enumerate() {
                    if button(ui, *name, self.tab == i) {
                        self.tab = i;
                    }
                }
            });
        }
        ui.separator();
        let q = self.query.trim().to_lowercase();
        let day = self.selected.to_string();
        let now = today();
        let mut list = rows(&self.state)
            .iter()
            .filter(|t| {
                if !self.category.is_empty() && t["cat"] != self.category {
                    return false;
                }
                if !library {
                    return t["date"] == day
                        && (self.tab == 0 || (t["done"] == true) == (self.tab == 2));
                }
                matches(t, self.tab, now)
                    && (q.is_empty()
                        || ["title", "notes", "tags", "subtasks", "date", "deadline"]
                            .iter()
                            .any(|k| t[k].to_string().to_lowercase().contains(&q))
                        || items(&self.state["categories"]).iter().any(|c| {
                            c["id"] == t["cat"] && text(&c["name"]).to_lowercase().contains(&q)
                        }))
            })
            .collect::<Vec<_>>();
        list.sort_by_key(|t| {
            (
                t["done"] == true,
                if library {
                    text(&t["date"]).to_string()
                } else {
                    String::new()
                },
                t["time"] == "",
                text(&t["time"]).to_owned(),
                t["important"] != true,
            )
        });
        let count = list.len();
        let visible = list
            .into_iter()
            .take(self.limit)
            .cloned()
            .collect::<Vec<_>>();
        ScrollArea::vertical().id_salt("day-list").auto_shrink([false,false]).show(ui,|ui|{
            if count==0{
                ui.add_space(36.);
                ui.vertical_centered(|ui|{
                    ui.heading(if library{"暂无符合条件的待办"}else{"这一天还没有安排"});
                    small(ui,"按 N 新建待办，或用一句话安排多件事。");
                    if button(ui,"打开 AI 助手",true){self.chat("");}
                    if rows(&self.state).is_empty()&&button(ui,"载入可撤销的示例",false){
                        self.apply(json!({"op":"apply","create":examples(today()),"allowConflict":true}),"已载入示例，可点击撤销");
                    }
                });
            }
            for t in &visible{
                ui.push_id(text(&t["id"]),|ui|self.row(ui,t,library));
            }
            if count>self.limit&&button(ui,format!("显示更多  ·  共 {count} 条"),false){self.limit+=100;}
        });
    }
    fn row(&mut self, ui: &mut Ui, t: &V, library: bool) {
        let mut done = t["done"] == true;
        let cat = items(&self.state["categories"])
            .iter()
            .find(|c| c["id"] == t["cat"])
            .cloned()
            .unwrap_or_default();
        ui.horizontal(|ui| {
            let (a, response) = ui.allocate_exact_size(vec2(23., 33.), Sense::click());
            let checkbox = Rect::from_center_size(a.center(), vec2(19., 19.));
            let border = if done || response.hovered() {
                GREEN
            } else {
                Color32::from_rgb(167, 194, 182)
            };
            ui.painter().rect(
                checkbox,
                6,
                if done { GREEN } else { WHITE },
                Stroke::new(1.3, border),
                StrokeKind::Inside,
            );
            if done {
                ui.painter().add(Shape::line(
                    vec![
                        a.center() + vec2(-5., 0.),
                        a.center() + vec2(-1., 4.),
                        a.center() + vec2(5., -4.),
                    ],
                    Stroke::new(2., WHITE),
                ));
            }
            if response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(if done { "取消完成" } else { "标记完成" })
                .clicked()
            {
                self.apply(
                    json!({"op":"toggle","id":t["id"]}),
                    if done {
                        "待办已恢复"
                    } else {
                        "已标记完成"
                    },
                );
                done = !done;
            }
            let w = (ui.available_width() - 47.).max(140.);
            ui.allocate_ui_with_layout(vec2(w, 53.), Layout::top_down(Align::Min), |ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing = vec2(7., 4.);
                let title = RichText::new(text(&t["title"])).size(16.).color(if done {
                    MUTED
                } else {
                    INK
                });
                if ui
                    .add(
                        Label::new(if done { title.strikethrough() } else { title })
                            .sense(Sense::click())
                            .wrap(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.begin(t);
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().interact_size.y = 18.;
                    if library {
                        small(
                            ui,
                            if t["inbox"] == true {
                                "收集箱"
                            } else {
                                text(&t["date"])
                            },
                        );
                    }
                    if t["time"] != "" {
                        small(ui, text(&t["time"]));
                    }
                    if !cat.is_null() {
                        ui.label(RichText::new(text(&cat["name"])).size(13.).color(rgb(&cat)));
                    }
                    small(ui, format!("{} 分", total(t)));
                    if !text(&t["deadline"]).is_empty() && !done {
                        let d = text(&t["deadline"]);
                        ui.label(
                            RichText::new(if d == today().to_string() {
                                "今天截止".into()
                            } else {
                                format!("{d} 截止")
                            })
                            .color(if d <= today().to_string().as_str() {
                                RED
                            } else {
                                MUTED
                            })
                            .size(12.),
                        );
                    }
                    if zak_core::overlap(t, rows(&self.state)) {
                        ui.colored_label(RED, "时间冲突");
                    }
                    let steps = items(&t["subtasks"]);
                    if !steps.is_empty() {
                        small(
                            ui,
                            format!(
                                "步骤 {}/{}",
                                steps.iter().filter(|s| s["done"] == true).count(),
                                steps.len()
                            ),
                        );
                    }
                    if t["remind"] == true {
                        small(ui, "提醒");
                    }
                    if let Some(tag) = items(&t["tags"]).first() {
                        small(ui, format!("#{}", text(tag)));
                    }
                });
            });
            let star = t["important"] == true;
            if ui
                .add_sized(
                    [25., 32.],
                    Button::new(RichText::new(if star { "★" } else { "☆" }).size(20.).color(
                        if star {
                            Color32::from_rgb(229, 157, 52)
                        } else {
                            MUTED
                        },
                    ))
                    .frame(false),
                )
                .on_hover_text("切换重要标记")
                .clicked()
            {
                self.apply(
                    json!({"op":"save","task":{"id":t["id"],"important":!star}}),
                    "已更新重要标记",
                );
            }
        });
        ui.separator();
    }
}
fn matches(t: &V, tab: usize, now: NaiveDate) -> bool {
    let pending = t["done"] != true;
    let day = text(&t["date"]);
    let due = text(&t["deadline"]);
    let today = now.to_string();
    match tab {
        1 => pending && t["inbox"] == true,
        2 => pending,
        3 => pending && t["important"] == true,
        4 => {
            pending
                && [day, due]
                    .iter()
                    .any(|s| !s.is_empty() && *s < today.as_str())
        }
        5 => {
            pending
                && day >= today.as_str()
                && day <= (now + Duration::days(6)).to_string().as_str()
        }
        6 => pending && !due.is_empty() && due <= (now + Duration::days(2)).to_string().as_str(),
        7 => !pending,
        _ => true,
    }
}
pub(super) fn examples(day: NaiveDate) -> Vec<V> {
    let mut demo = vec![];
    for (i, (name, time, n, cat)) in [
        ("整理本周项目计划", "09:30", 45, 0),
        ("和设计团队过一遍新方案", "11:00", 60, 0),
        ("傍晚慢跑 5 公里", "18:30", 40, 3),
        ("取快递，补充咖啡豆", "", 20, 1),
        ("晨间拉伸", "07:30", 15, 3),
        ("阅读《设计心理学》第二章", "08:00", 30, 2),
        ("回复客户邮件", "09:00", 20, 0),
    ]
    .iter()
    .enumerate()
    {
        demo.push(json!({"title":name,"time":time,"duration":n,"cat":format!("c{cat}"),"date":day.to_string(),"important":i==0,"done":i>3}));
    }
    demo[0]["deadline"] = json!(day.to_string());
    demo[0]["subtasks"] =
        json!([{"title":"梳理需求","done":true},{"title":"确认评审时间","done":false}]);
    for (i, offset) in [-6, -5, -4, -3, -2, -1, 1, 2, 3].iter().enumerate() {
        for j in 0..[3, 5, 4, 7, 3, 6, 3, 2, 1][i] {
            let name = [
                "晨间阅读",
                "答复邮件",
                "采购水果",
                "小组讨论",
                "跑步",
                "整理访谈记录",
                "核对支出",
            ][j];
            demo.push(json!({"title":name,"date":(day+Duration::days(*offset)).to_string(),"time":format!("{:02}:00",8+j*2),"cat":format!("c{}",j%4),"done":*offset<0&&j!=1}));
        }
    }
    demo
}
