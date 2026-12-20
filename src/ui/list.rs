use super::*;

impl App {
    pub(super) fn list(&mut self, ui: &mut Ui, r: Rect) -> Vec<usize> {
        let p = ui.painter().clone();
        paint(&p, r, 12, PANEL, LINE);
        let (x, y, w, right) = (r.left(), r.top(), r.width(), r.right());
        txt(&p, pos2(x + 18., y + 29.), "Waypoints", strong(22.), TEXT);
        let count = self.regions[self.map].indices.len();
        txt(
            &p,
            pos2(x + 139., y + 30.),
            &count.to_string(),
            mono(15.),
            MUTED,
        );
        if button(
            ui,
            rect(right - 112., y + 13., 99., 32.),
            "export",
            EXPORT,
            "Export",
            Kind::Quiet,
        )
        .on_hover_text("Save selected waypoints or the filtered list to a new INI")
        .clicked()
        {
            self.export();
        }
        let search = rect(x + 15., y + 58., w - 140., 36.);
        paint(&p, search, 7, TOP, LINE);
        glyph(&p, pos2(x + 33., search.center().y), SEARCH, 14., MUTED);
        let input = rect(x + 48., search.top() + 7., search.width() - 61., 24.);
        let resp = ui.put(
            input,
            TextEdit::singleline(&mut self.query)
                .id_source("search")
                .frame(false)
                .font(regular(15.))
                .hint_text("Search waypoints")
                .desired_width(input.width()),
        );
        if ui.input(|i| i.modifiers.command && i.key_pressed(Key::F)) {
            resp.request_focus();
        }
        if resp.has_focus() {
            p.rect_stroke(search, 7, Stroke::new(1_f32, MINT), StrokeKind::Inside);
        }
        if !self.query.is_empty()
            && button(
                ui,
                box_at(search.right_center() - vec2(16., 0.), 25., 26.),
                "clear",
                CLOSE,
                "",
                Kind::Quiet,
            )
            .clicked()
        {
            self.query.clear();
        }
        let (filter, icon) = match self.filter {
            Filter::All => ("All", "\u{E71C}"),
            Filter::Shown => ("Shown", EYE),
            Filter::Hidden => ("Hidden", HIDE),
        };
        if button(
            ui,
            rect(right - 115., y + 58., 100., 36.),
            "filter",
            icon,
            filter,
            if self.filter == Filter::All {
                Kind::Normal
            } else {
                Kind::Selected
            },
        )
        .on_hover_text("Cycle through all, shown and hidden waypoints")
        .clicked()
        {
            self.filter = match self.filter {
                Filter::All => Filter::Shown,
                Filter::Shown => Filter::Hidden,
                Filter::Hidden => Filter::All,
            };
        }
        let is_gps = self.regions[self.map].artwork.is_some();
        let gps_x = right - if is_gps { 153. } else { 175. };
        let gps_y = right - if is_gps { 90. } else { 99. };
        let header = y + 122.;
        let name_w = gps_x - x - 109.;
        let name_col = rect(x + 49., header - 14., (gps_x - x - 81.).max(60.), 27.);
        if hit(ui, name_col, "order")
            .on_hover_text("Toggle name or file order")
            .clicked()
        {
            self.sort = if self.sort == Sort::Name {
                Sort::Original
            } else {
                Sort::Name
            };
        }
        let (col, sort_c) = if self.sort == Sort::Name {
            ("NAME", MINT)
        } else if self.sort == Sort::Original {
            ("ORDER", MINT)
        } else {
            ("NAME", MUTED)
        };
        txt(&p, pos2(x + 53., header), col, strong(12.), sort_c);
        glyph(&p, pos2(x + 102., header + 1.), SORT, 11., sort_c);
        for (center_x, label, sort) in [
            (gps_x, if is_gps { "LAT" } else { "X" }, Sort::Latitude),
            (gps_y, if is_gps { "LON" } else { "Y" }, Sort::Longitude),
        ] {
            if hit(ui, box_at(pos2(center_x, header), 48., 28.), label)
                .on_hover_text("Sort by coordinate")
                .clicked()
            {
                self.sort = sort;
            }
            center(
                &p,
                pos2(center_x, header),
                label,
                strong(12.),
                if sort == self.sort { MINT } else { MUTED },
            );
        }
        let visible = self.visible();
        self.selected.retain(|i| visible.contains(i));
        if self.focus.is_some_and(|s| !visible.contains(&s)) {
            self.focus = None;
        }
        let check = box_at(pos2(x + 26., header), 32., 32.);
        let all = !visible.is_empty() && visible.len() == self.selected.len();
        let resp = hit(ui, check, "all").on_hover_text("Select or clear visible waypoints");
        if resp.clicked()
            || (!ui.ctx().wants_keyboard_input()
                && ui.input(|s| s.modifiers.command && s.key_pressed(Key::A)))
        {
            if all {
                self.selected.clear()
            } else {
                self.selected.extend(&visible);
            }
        }
        checkbox(
            &p,
            check.center(),
            all,
            !self.selected.is_empty(),
            resp.hovered(),
        );
        glyph(&p, pos2(right - 32., header), EYE, 15., MUTED);
        line(&p, x, header + 19., right, header + 19., LINE);
        let area = rect(x + 1., header + 20., w - 2., r.height() - 219.);
        if visible.is_empty() {
            center(
                &p,
                area.center(),
                "No matching waypoints",
                regular(16.),
                MUTED,
            );
        } else {
            let mut rows = ui.new_child(UiBuilder::new().id_salt("rows").max_rect(area));
            rows.set_clip_rect(area);
            rows.spacing_mut().item_spacing = Vec2::ZERO;
            let height = 48.;
            let mut scroll = ScrollArea::vertical()
                .id_salt((&self.regions[self.map].name, self.tab == Tab::Current))
                .auto_shrink([false, false]);
            if let Some(i) = self
                .scroll_to
                .take()
                .and_then(|i| visible.iter().position(|&n| n == i))
            {
                scroll = scroll
                    .vertical_scroll_offset((height * i as f32 - area.height() * 0.5).max(0.));
            }
            scroll.show_rows(&mut rows, height, visible.len(), |ui, range| {
                for &i in &visible[range] {
                    let (rr, res) = ui.allocate_exact_size(vec2(w - 2., height), Sense::click());
                    let res = res.on_hover_cursor(CursorIcon::PointingHand);
                    if res.clicked() {
                        let multi = res.interact_pointer_pos().is_some_and(|p| p.x < x + 42.);
                        if !multi && res.double_clicked() && self.focus == Some(i) {
                            self.dialog = Some(Dialog::Details(i));
                        }
                        self.select(ui.ctx(), i, &visible, multi);
                        self.chart.reveal(
                            self.regions[self.map].position(&self.vault.marks(self.tab)[i]),
                        );
                    }
                    let m = &self.vault.marks(self.tab)[i];
                    let selected = self.selected.contains(&i);
                    let p = ui.painter();
                    let mid = rr.center().y;
                    if selected || res.hovered() {
                        p.rect_filled(rr, 0, if selected { ACTIVE } else { FAINT });
                    }
                    if selected {
                        p.rect_filled(rect(x + 1., rr.top(), 3., rr.height()), 0, MINT);
                    }
                    line(
                        p,
                        x + 14.,
                        rr.bottom() - 1.,
                        right - 14.,
                        rr.bottom() - 1.,
                        LINE,
                    );
                    checkbox(p, pos2(x + 26., mid), selected, false, res.hovered());
                    let [red, green, blue] = m.color;
                    pin(
                        p,
                        pos2(x + 57., mid + 9.),
                        rgb(red.max(35), green.max(35), blue.max(35)),
                        6.7,
                        false,
                    );
                    clipped(
                        p,
                        rect(x + 76., rr.top(), name_w, height),
                        m.label(),
                        strong(15.5),
                        if selected { MINT } else { TEXT },
                    );
                    let [a, b] = self.regions[self.map].display(m);
                    let f = if is_gps { 15. } else { 12. };
                    center(p, pos2(gps_x, mid), &a, mono(f), MUTED);
                    center(p, pos2(gps_y, mid), &b, mono(f), MUTED);
                    glyph(
                        p,
                        pos2(right - 32., mid),
                        if m.showing { EYE } else { HIDE },
                        16.,
                        if m.showing { MUTED } else { DIM },
                    );
                    if res.hovered() && self.selected.is_empty() {
                        self.focus = Some(i);
                    }
                }
            });
        }
        let bottom = r.bottom();
        line(&p, x, bottom - 77., right, bottom - 77., LINE);
        let n = self.selected.len();
        let dest = match self.tab {
            Tab::Current => "Collected",
            Tab::Collected => "Current",
        };
        let can_transfer = self.vault.doc.is_some();
        let msg = if !can_transfer {
            "Choose a game file in Settings to transfer waypoints".to_owned()
        } else if n == 0 {
            format!("Select waypoints to transfer to {dest}")
        } else {
            format!("{n} selected   →   {dest}")
        };
        txt(&p, pos2(x + 16., bottom - 61.), &msg, regular(13.), MUTED);
        let a = (w - 86.) / 2.;
        for (index, (action, icon, label, kind)) in [
            (Action::Copy, COPY, "Copy", Kind::Primary),
            (Action::Move, MOVE, "Move", Kind::Normal),
            (Action::Delete, DELETE, "", Kind::Danger),
        ]
        .iter()
        .enumerate()
        {
            let b = rect(
                x + 15. + (a + 8.) * index as f32,
                bottom - 45.,
                if index == 2 { 40. } else { a },
                35.,
            );
            let enabled = n > 0 && (can_transfer || *action == Action::Delete);
            let tip = if *action == Action::Delete {
                "Delete from this tab".to_owned()
            } else if !can_transfer {
                "Choose a game file in Settings".to_owned()
            } else {
                format!("{label} to {dest}")
            };
            if button(
                ui,
                b,
                icon,
                icon,
                label,
                if enabled { *kind } else { Kind::Disabled },
            )
            .on_hover_text(tip)
            .clicked()
                && enabled
            {
                let chosen = visible
                    .iter()
                    .filter(|i| self.selected.contains(i))
                    .copied()
                    .collect();
                if *action == Action::Copy && self.tab == Tab::Current {
                    self.perform(self.tab, *action, chosen);
                    return self.visible();
                } else {
                    self.dialog = Some(Dialog::Confirm(*action, chosen));
                }
            }
        }
        visible
    }

    pub(super) fn details_bar(&mut self, ui: &mut Ui, r: Rect, visible: &[usize]) {
        let p = ui.painter().clone();
        paint(&p, r, 11, PANEL, LINE);
        let (x, y, w) = (r.left(), r.top(), r.width());
        let Some(i) = self
            .focus
            .or_else(|| visible.iter().find(|i| self.selected.contains(i)).copied())
            .or_else(|| visible.first().copied())
        else {
            center(
                &p,
                r.center(),
                "Clear the search or change the visibility filter.",
                regular(14.),
                MUTED,
            );
            return;
        };
        let m = &self.vault.marks(self.tab)[i];
        let [red, green, blue] = m.color;
        p.circle_filled(
            pos2(x + 22., y + 22.),
            5.,
            rgb(red.max(45), green.max(45), blue.max(45)),
        );
        clipped(
            &p,
            rect(x + 36., y + 4., w - 125., 35.),
            m.label(),
            strong(17.),
            TEXT,
        );
        if button(
            ui,
            rect(r.right() - 79., y + 6., 32., 32.),
            "coords",
            COPY,
            "",
            Kind::Quiet,
        )
        .on_hover_text("Copy exact X, Y, Z")
        .clicked()
        {
            ui.ctx()
                .copy_text(format!("{}, {}, {}", m.xyz[0], m.xyz[1], m.xyz[2]));
            self.notice = Some((
                "Coordinates copied".into(),
                Instant::now() + Duration::from_secs(3),
            ));
        }
        if button(
            ui,
            rect(r.right() - 42., y + 6., 32., 32.),
            "info",
            INFO,
            "",
            Kind::Quiet,
        )
        .on_hover_text("Waypoint details and INI line")
        .clicked()
        {
            self.dialog = Some(Dialog::Details(i));
        }
        let each = (w - 28.) / 3.;
        for j in 0..3 {
            let left = x + 17. + each * j as f32;
            txt(
                &p,
                pos2(left, y + 52.),
                ["WORLD X", "WORLD Y", "HEIGHT Z"][j],
                strong(11.5),
                DIM,
            );
            clipped(
                &p,
                rect(left, y + 60., each - 2., 23.),
                &format!("{:.2}", m.xyz[j]),
                mono(if w < 460. { 14. } else { 16. }),
                TEXT,
            );
        }
    }
}
