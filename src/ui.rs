use super::*;
const BG: u32 = 0x0f0f11;
const PANEL: u32 = 0x18181b;
const TEXT: u32 = 0xf6f3ee;
const DIM: u32 = 0xc1c1c9;
use appearance::{COLORS, Parameter};
const LINE: u32 = 0x2a292d;
type Cx<'a> = Context<'a, Music>;
fn row() -> Div {
    div().flex().items_center()
}
fn col() -> Div {
    div().flex().flex_col()
}
fn text(s: impl Into<SharedString>, sz: f32, color: u32) -> Div {
    div()
        .text_size(px(sz))
        .line_height(px((sz * 1.24).round()))
        .text_color(rgb(color))
        .truncate()
        .child(s.into())
}
fn bold(s: impl Into<SharedString>, sz: f32, color: u32) -> Div {
    text(s, sz, color).font_weight(FontWeight::SEMIBOLD)
}
fn mono(s: impl Into<SharedString>, sz: f32, color: u32) -> Div {
    text(s, sz, color).font_family("Menlo")
}
fn icon(name: &'static str, sz: f32, color: i32) -> Img {
    img(native::symbol(name, color)).size(px(sz)).flex_none()
}
fn hit(id: impl Into<ElementId>, a: Act, cx: &Cx) -> Stateful<Div> {
    row()
        .id(id)
        .cursor_pointer()
        .rounded(px(8.))
        .hover(|s| s.bg(rgba(0xffffff13)))
        .active(|s| s.bg(rgba(0xffffff20)))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.act(a.clone(), cx)
        }))
}
fn button(name: &'static str, a: Act, cx: &Cx) -> Stateful<Div> {
    hit(name, a, cx)
        .size(px(32.))
        .flex_none()
        .justify_center()
        .child(icon(name, 18., 0))
}
fn pill(
    id: &'static str,
    label: impl Into<SharedString>,
    a: Act,
    active: bool,
    cx: &Cx,
) -> Stateful<Div> {
    hit(id, a, cx)
        .h(px(32.))
        .px(px(13.))
        .rounded_full()
        .justify_center()
        .flex_none()
        .bg(rgb(if active { TEXT } else { LINE }))
        .hover(move |d| d.bg(rgb(if active { 0xe5e4ea } else { 0x424147 })))
        .active(|d| d.bg(rgb(0x939399)))
        .child(bold(label, 13., if active { BG } else { TEXT }))
}
fn brand() -> Div {
    row()
        .gap(px(5.))
        .child(bold("BETWEEN", 13., TEXT).font_weight(FontWeight::BLACK))
        .child(text("Music", 16., TEXT).font_family("Baskerville").italic())
}
impl Music {
    fn like(&self, t: &Row, liked: bool, cx: &Cx) -> Stateful<Div> {
        hit("heart", Act::Like(t.clone()), cx)
            .size(px(29.))
            .justify_center()
            .child(icon(
                if liked { "heart.fill" } else { "heart" },
                17.,
                self.icon_color(liked),
            ))
    }
}
fn drag() -> Div {
    div()
        .h_full()
        .flex_1()
        .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
}
pub fn cover_url(raw: &str, size: u32) -> String {
    format!(
        "https://{}",
        raw.trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_start_matches("//")
            .replace("%%", &format!("{size}x{size}"))
    )
}
impl Music {
    pub fn image_for(&mut self, raw: &str, sz: u32) -> Option<Arc<Image>> {
        if raw.is_empty() {
            return None;
        }
        let key = cover_url(raw, sz);
        if let Some(image) = self.images.get(&key) {
            return Some(image.clone());
        }
        if self.pending_images.len() < 10
            && !self.misses.contains(&key)
            && self.pending_images.insert(key.clone())
        {
            let client = self.http.clone();
            self.job(async move {
                let bytes = api::cover(client, &key).await;
                Event::Cover(key, bytes)
            });
        }
        None
    }
    fn cover(&mut self, t: &Item, sz: f32) -> Div {
        let corner = px(if t.kind == Kind::Artist {
            sz / 2.
        } else {
            sz * 0.16
        });
        let mut d = row()
            .flex_none()
            .size(px(sz))
            .rounded(corner)
            .justify_center()
            .bg(rgb(LINE))
            .overflow_hidden();
        if let Some(data) = self.image_for(&t.cover, if sz <= 52. { 100 } else { 400 }) {
            d = d.child(
                img(data)
                    .size_full()
                    .rounded(corner)
                    .object_fit(ObjectFit::Cover),
            )
        } else {
            d = d.child(icon(
                if t.kind == Kind::Artist {
                    "person.fill"
                } else {
                    "music.note"
                },
                sz * 0.44,
                0,
            ))
        }
        d
    }
    fn top(&self, w: f32, h: f32, mini: bool, cx: &Cx) -> Div {
        let mut d = row()
            .h(px(if mini { 40. } else { 46. }))
            .flex_none()
            .pl(px(84.))
            .pr(px(11.))
            .gap(px(4.));
        if mini {
            d = d
                .child(drag())
                .child(self.volume((w - 202.).clamp(90., 130.), false, cx))
                .when(!self.engine.label.is_empty() && w > 395., |d| {
                    d.child(mono(self.engine.label.clone(), 10., DIM))
                })
                .child(
                    hit("pin", Act::Control(17), cx)
                        .size(px(29.))
                        .rounded_full()
                        .when(self.state.mini_pinned, |d| {
                            d.bg(rgba((self.finish.color() << 8) | 40))
                        })
                        .justify_center()
                        .child(icon(
                            if self.state.mini_pinned {
                                "pin.fill"
                            } else {
                                "pin"
                            },
                            16.,
                            self.icon_color(self.state.mini_pinned),
                        )),
                )
                .child(button(
                    "arrow.up.left.and.arrow.down.right",
                    Act::Control(15),
                    cx,
                ));
        } else {
            if self.view.page != Page::Welcome {
                if w < 790. || h <= 520. {
                    d = d.child(button("sidebar.left", Act::Control(19), cx))
                }
                if !self.back.is_empty() && w > 355. {
                    d = d.child(button("chevron.left", Act::Back, cx))
                }
                if w >= 620. {
                    d = d.child(div().ml(px(10.)).child(brand()))
                }
                d = d.child(drag());
                if self.account.is_some() {
                    d = d.child(
                        hit("find", Act::Control(11), cx)
                            .px(px(9.))
                            .h(px(30.))
                            .gap_2()
                            .child(icon("magnifyingglass", 16., 0))
                            .when(w > 520., |d| {
                                d.child(text("Поиск", 13., DIM)).child(mono("⌘F", 11., DIM))
                            }),
                    )
                }
            } else {
                d = d.child(drag())
            }
            if w >= 520. {
                d = d.child(button("rectangle.split.1x2", Act::Control(16), cx))
            }
            d = d.child(button("paintpalette", Act::Control(21), cx));
            d = d.child(button("pip.enter", Act::Control(8), cx));
        }
        d
    }
    fn welcome(&self, w: f32, h: f32, cx: &Cx) -> Div {
        let wide = w > 730. && h > 520.;
        let tiny = h < 396.;
        let area = row()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .justify_center();
        let mut stack = col().justify_center().items_center().w_full();
        let size = if wide {
            (w * 0.071).min(h * 0.125)
        } else if tiny {
            32.
        } else {
            (w * 0.117).min(64.)
        };
        if self.code.is_empty() {
            if tiny {
                stack = stack.child(brand().mb_3())
            } else {
                stack = stack
                    .child(
                        bold("BETWEEN", size, TEXT)
                            .font_family("Helvetica Neue")
                            .font_weight(FontWeight::BLACK)
                            .line_height(px(size * 1.1)),
                    )
                    .child(
                        text("Music", size * 1.21, self.finish.color())
                            .font_family("Baskerville")
                            .italic()
                            .line_height(px(size * 1.23))
                            .mt(px(-size * 0.13)),
                    );
            }
            if h > 444. {
                stack = stack.child(
                    text(
                        "Ваша коллекция из Яндекс Музыки",
                        if wide { 17. } else { 14. },
                        DIM,
                    )
                    .mt(px(if wide { 24. } else { 12. })),
                )
            }
            stack = stack
                .child(
                    hit("connect", Act::Auth, cx)
                        .mt(px(if tiny { 4. } else { 28. }))
                        .h(px(46.))
                        .w(px(253.))
                        .justify_center()
                        .gap_3()
                        .bg(rgb(TEXT))
                        .rounded_full()
                        .hover(|d| d.bg(rgb(0xdad9dd)))
                        .child(bold(
                            if self.session_busy {
                                "Подключение…"
                            } else {
                                "Войти с Яндекс ID"
                            },
                            16.,
                            BG,
                        ))
                        .child(icon("arrow.up.right", 17., 2)),
                )
                .child(
                    hit("local", Act::Control(12), cx)
                        .mt_2()
                        .w(px(253.))
                        .justify_center()
                        .h(px(36.))
                        .gap_2()
                        .child(text("Открыть аудиофайлы", 13., DIM))
                        .child(mono("⌘O", 11., DIM)),
                );
        } else {
            if !tiny {
                stack = stack
                    .child(brand().mb_6())
                    .child(bold("Вход по коду", 30., TEXT))
                    .child(text("Нажмите на код, чтобы скопировать", 14., DIM).mt_2())
            }
            stack = stack
                .child(
                    hit("copy-code", Act::CopyCode, cx)
                        .my_3()
                        .px_2()
                        .h(px(if tiny { 36. } else { 54. }))
                        .gap_3()
                        .child(mono(
                            self.code.clone(),
                            if tiny { 25. } else { 39. },
                            self.finish.color(),
                        ))
                        .child(icon("doc.on.doc", 19., 0)),
                )
                .child(pill(
                    "device",
                    "Скопировать и открыть Яндекс  ↗",
                    Act::Device,
                    true,
                    cx,
                ))
                .child(hit("cancel", Act::Auth, cx).mt_2().h(px(34.)).child(text(
                    "Отменить вход",
                    14.,
                    DIM,
                )));
        }
        area.child(stack)
    }
    fn sidebar(&self, cx: &Cx) -> Div {
        let mut d = col()
            .w(px(194.))
            .h_full()
            .flex_none()
            .px(px(12.))
            .py_2()
            .gap_1();
        let logged = self.account.is_some();
        for (page, name, symbol) in [
            (Page::Home, "Моя волна", "waveform"),
            (Page::Tracks, "Любимые", "heart"),
            (Page::Lists, "Плейлисты", "square.stack"),
            (Page::Albums, "Альбомы", "opticaldisc"),
            (Page::Artists, "Артисты", "person.2"),
            (
                Page::Queue,
                "Очередь",
                "text.line.first.and.arrowtriangle.forward",
            ),
            (Page::History, "История", "clock"),
            (Page::Lyrics, "Текст", "quote.bubble"),
        ] {
            if !logged && !matches!(page, Page::Queue | Page::History) {
                continue;
            }
            if page == Page::Queue && logged {
                d = d.child(div().h(px(1.)).mx_2().my_3().bg(rgb(LINE)))
            }
            let active = self.view.page == page;
            d = d.child(
                hit(name, Act::Nav(page), cx)
                    .h(px(36.))
                    .px_3()
                    .gap_3()
                    .when(active, |d| d.bg(rgba(0xffffff12)))
                    .child(icon(symbol, 18., self.icon_color(active)))
                    .child(bold(name, 14., if active { TEXT } else { DIM })),
            )
        }
        d.child(div().flex_1())
            .child(
                hit("files", Act::Control(12), cx)
                    .h(px(34.))
                    .px_3()
                    .gap_3()
                    .child(icon("folder", 17., 0))
                    .child(text("Файлы", 14., DIM)),
            )
            .child(
                hit(
                    "profile",
                    Act::Nav(if logged { Page::Account } else { Page::Welcome }),
                    cx,
                )
                .h(px(38.))
                .px_3()
                .gap_3()
                .child(icon("person.crop.circle", 19., 0))
                .child(text(
                    self.account
                        .as_ref()
                        .map(|x| x.name.clone())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| {
                            if logged {
                                "Яндекс ID"
                            } else {
                                "Войти"
                            }
                            .into()
                        }),
                    14.,
                    TEXT,
                )),
            )
    }
    fn hero(&self, w: f32, h: f32, cx: &Cx) -> Div {
        let height = (h * 0.22).clamp(116., if w < 480. { 130. } else { 184. });
        let color = self.finish.color();
        let start = hit(
            "startwave",
            if self.engine.radio && self.now().is_some() {
                Act::Control(3)
            } else {
                Act::Wave
            },
            cx,
        )
        .rounded_full()
        .h(px(40.))
        .px(px(19.))
        .gap_2()
        .bg(rgb(color))
        .hover(|d| d.bg(rgb(TEXT)))
        .child(icon(
            if self.engine.radio && self.engine.playing {
                "pause.fill"
            } else {
                "play.fill"
            },
            16.,
            2,
        ))
        .child(bold(
            if self.engine.fetching {
                "Загрузка…"
            } else if self.engine.radio && self.engine.playing {
                "Пауза"
            } else {
                "Слушать"
            },
            14.,
            BG,
        ));
        let actions = row().gap_2().child(start).child(button(
            "slider.horizontal.3",
            Act::Nav(Page::Settings),
            cx,
        ));
        let title =
            bold("Моя волна", (w * 0.064).clamp(30., 60.), TEXT).font_weight(FontWeight::BOLD);
        if w < 524. {
            col()
                .flex_none()
                .h(px(height))
                .justify_center()
                .px(px(15.))
                .gap_3()
                .child(title)
                .child(actions)
        } else {
            row()
                .flex_none()
                .h(px(height))
                .justify_between()
                .px(px(28.))
                .child(title)
                .child(actions)
        }
    }
    fn section(&mut self, w: f32, h: f32, cx: &Cx) -> Div {
        let p = self.view.page;
        let mut d = col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .bg(if self.material == Some(0) {
                rgb(PANEL)
            } else {
                rgba(0x0b0b101c)
            })
            .rounded_tl(px(16.))
            .rounded_tr(px(16.));
        if p == Page::Settings {
            return d.child(self.options(w, cx));
        }
        if p == Page::Account {
            return d.child(self.account_panel(cx));
        }
        if p == Page::Home && h > 395. {
            d = d.child(self.hero(w, h, cx))
        }
        let inset = if w >= 590. { 24. } else { 12. };
        let title = match p {
            Page::Home => {
                if h <= 395. {
                    "Моя волна"
                } else if !self.state.recent.is_empty() || !self.lib.history.is_empty() {
                    "Недавно звучало"
                } else {
                    "Любимые треки"
                }
            }
            Page::Tracks => "Любимые треки",
            Page::Lists => "Плейлисты",
            Page::Albums => "Альбомы",
            Page::Artists => "Артисты",
            Page::Queue => "Очередь",
            Page::History => "История",
            Page::Lyrics => "Текст песни",
            Page::Add => "В плейлист",
            Page::Search => &self.view.query,
            Page::Detail => self.view.header.as_ref().map_or("", |t| t.title.as_str()),
            _ => "",
        }
        .to_owned();
        let mut head = row()
            .flex_none()
            .px(px(inset))
            .h(px(if w < 470. || h < 410. { 50. } else { 69. }))
            .gap_2();
        if let Some(r) = self.view.header.clone()
            && w > 510.
        {
            head = head.child(self.cover(&r, 43.))
        }
        head = head.child(bold(title, if w >= 510. { 25. } else { 19. }, TEXT).flex_1());
        if p == Page::Home && h <= 395. {
            head = head.child(button("waveform", Act::Wave, cx)).child(button(
                "slider.horizontal.3",
                Act::Nav(Page::Settings),
                cx,
            ))
        }
        if matches!(p, Page::Lists | Page::Add) {
            head = head.child(button("plus", Act::NewList, cx))
        }
        if let Some(t) = &self.view.header {
            if t.kind == Kind::Playlist && t.owner == self.uid() {
                head = head.child(button("pencil", Act::Rename, cx)).child(button(
                    "trash",
                    Act::Delete,
                    cx,
                ))
            } else {
                head = head.child(self.like(t, self.liked.contains(&t.key()), cx))
            }
        }
        if p == Page::Queue {
            let shuffled = self.state.shuffled();
            head = head.child(
                hit("queue-order", Act::Control(36), cx)
                    .h(px(31.))
                    .px(px(9.))
                    .gap(px(6.))
                    .rounded_full()
                    .bg(if shuffled {
                        rgba((self.finish.color() << 8) | 38)
                    } else {
                        rgba(0xffffff10)
                    })
                    .child(icon(
                        if shuffled { "shuffle" } else { "arrow.right" },
                        15.,
                        self.icon_color(shuffled),
                    ))
                    .child(bold(
                        if shuffled {
                            "Вперемешку"
                        } else {
                            "По порядку"
                        },
                        12.,
                        if shuffled { self.finish.color() } else { TEXT },
                    )),
            );
        }
        if p == Page::Queue && self.state.at + 1 < self.state.queue.len() {
            head = head.child(button("clear", Act::Clear, cx))
        }
        if !self.view.items.is_empty() && self.view.items[0].kind == Kind::Track && p != Page::Queue
        {
            head = head.child(button("play.circle.fill", Act::PlayAll, cx))
        }
        d = d.child(head);
        let filters: &[(&str, &str)] = match p {
            Page::Search => &[
                ("all", "Всё"),
                ("track", "Треки"),
                ("artist", "Артисты"),
                ("album", "Альбомы"),
                ("playlist", "Плейлисты"),
            ],
            Page::Detail
                if self
                    .view
                    .header
                    .as_ref()
                    .is_some_and(|h| h.kind == Kind::Artist) =>
            {
                &[("all", "Треки"), ("album", "Альбомы")]
            }
            Page::History if self.account.is_some() => {
                &[("all", "На этом Mac"), ("service", "Яндекс Музыка")]
            }
            _ => &[],
        };
        if !filters.is_empty() {
            d = d.child(
                row()
                    .id("filters")
                    .overflow_x_scroll()
                    .flex_none()
                    .gap_1()
                    .px(px(inset))
                    .pb_2()
                    .children(
                        filters
                            .iter()
                            .map(|&(k, s)| pill(k, s, Act::Filter(k), k == self.view.filter, cx)),
                    ),
            )
        }
        if p == Page::Lyrics {
            return d.child(self.lyric_panel(w, cx));
        }
        let count = self.view.items.len();
        if !self.view.error.is_empty() {
            d = d.child(
                row()
                    .px_4()
                    .gap_2()
                    .child(text(self.view.error.clone(), 13., self.finish.color()).flex_1())
                    .child(button("arrow.clockwise", Act::Retry, cx)),
            )
        }
        if count == 0 {
            let part = match p {
                Page::Tracks => Some(Part::Tracks),
                Page::Albums => Some(Part::Albums),
                Page::Artists => Some(Part::Artists),
                Page::Lists | Page::Add => Some(Part::Lists),
                Page::History => Some(Part::History),
                _ => None,
            };
            let msg = if self.view.loading || part.is_some_and(|k| self.syncing.contains(&k)) {
                "Загружаем музыку…"
            } else if let Some(error) = part.and_then(|p| self.failures.get(&p)) {
                error
            } else if !self.view.error.is_empty() {
                ""
            } else {
                match p {
                    Page::Queue => "Очередь пуста",
                    Page::History => "Пока нет прослушиваний",
                    Page::Search => "Ничего не найдено",
                    Page::Add => "Создайте плейлист кнопкой +",
                    _ => "Здесь пока нет музыки",
                }
            };
            return d.child(row().flex_1().justify_center().px_3().child(text(
                msg.to_owned(),
                14.,
                DIM,
            )));
        }
        d.child(
            uniform_list(
                ("tracks", self.page_id as usize),
                count + usize::from(self.view.more),
                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                    range.map(|i| this.item(i, w, cx)).collect()
                }),
            )
            .track_scroll(self.scroll.clone())
            .flex_1()
            .min_h_0(),
        )
    }
    fn item(&mut self, i: usize, w: f32, cx: &Cx) -> Div {
        let Some(t) = (if self.expanded {
            self.state.queue.get(i)
        } else {
            self.view.items.get(i)
        })
        .cloned() else {
            return row()
                .h(px(55.))
                .justify_center()
                .when(self.view.loading, |d| d.child(text("Загрузка…", 14., DIM)))
                .when(!self.view.loading, |d| {
                    d.child(pill("more", "Показать ещё", Act::More, false, cx))
                });
        };
        let queue = self.expanded || self.view.page == Page::Queue;
        let active = if queue {
            i == self.state.at
        } else {
            self.now().is_some_and(|x| x.id == t.id && x.kind == t.kind)
        };
        let track = t.kind == Kind::Track;
        let sub = match t.kind {
            Kind::Artist => "Артист".to_string(),
            Kind::Playlist => format!("Плейлист  ·  {}", t.count),
            Kind::Album => format!("Альбом  ·  {}", t.artist),
            _ => {
                if t.artist.is_empty() {
                    if t.local() {
                        "На этом Mac"
                    } else {
                        "Яндекс Музыка"
                    }
                    .to_owned()
                } else {
                    t.artist.clone()
                }
            }
        };
        let mut inner = hit(
            ("item", i),
            if self.expanded {
                Act::QueueIndex(i)
            } else {
                Act::Open(i)
            },
            cx,
        )
        .when(track && !t.local(), |d| {
            let t = t.clone();
            d.on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, _, cx| this.act(Act::Menu(t.clone()), cx)),
            )
        })
        .size_full()
        .px_2()
        .gap(px(if w < 440. { 5. } else { 10. }))
        .when(active, |d| d.bg(rgba((self.finish.color() << 8) | 24)))
        .when(t.unavailable, |d| d.opacity(0.5));
        if w > 660. {
            inner = inner.child(mono(format!("{:02}", i + 1), 11., DIM).w(px(34.)))
        }
        let tile = self.cover(&t, 38.);
        if track && !self.expanded {
            inner = inner.child(hit("art", Act::Cover(i), cx).child(tile))
        } else {
            inner = inner.child(tile)
        }
        let mut meta = col().flex_1().min_w_0().gap(px(2.)).child(bold(
            t.title.clone(),
            14.,
            if active { self.finish.color() } else { TEXT },
        ));
        if track && !t.artist_id.is_empty() {
            meta = meta
                .child(hit("artist", Act::Detail(t.artist_row()), cx).child(text(sub, 12., DIM)))
        } else {
            meta = meta.child(text(sub, 12., DIM))
        }
        inner = inner.child(meta);
        if track && w > 735. && !t.album_id.is_empty() {
            inner = inner.child(
                hit("album", Act::Detail(t.album_row()), cx)
                    .w(relative(0.22))
                    .child(text(t.album.clone(), 13., DIM)),
            )
        }
        if track && !t.local() {
            if !queue || w > 358. {
                inner = inner.child(self.like(&t, self.liked.contains(&t.key()), cx));
            }
            if !queue || w > 455. {
                inner = inner.child(button("ellipsis", Act::Menu(t.clone()), cx))
            }
        }
        if queue {
            if i > 0 {
                inner = inner.child(button("chevron.up", Act::Move(i, -1), cx))
            }
            if i + 1 < self.state.queue.len() && w > 420. {
                inner = inner.child(button("chevron.down", Act::Move(i, 1), cx))
            }
            if !active {
                inner = inner.child(button("xmark", Act::Remove(i), cx))
            }
        }
        if track && w > 460. {
            inner = inner.child(mono(clock(t.seconds()), 12., DIM).w(px(45.)).text_right())
        }
        if !track {
            inner = inner.child(icon("chevron.right", 14., 0))
        }
        div()
            .px(px(if w > 585. { 16. } else { 5. }))
            .h(px(55.))
            .w_full()
            .py(px(1.))
            .child(inner)
    }
    fn options(&self, w: f32, cx: &Cx) -> Div {
        let mut d = col()
            .id("options")
            .overflow_y_scroll()
            .p_4()
            .gap_3()
            .size_full()
            .child(bold("Настроить волну", 24., TEXT));
        for (n, title, items, val) in [
            (
                0,
                "Настроение",
                &[
                    ("all", "Любое"),
                    ("fun", "Весело"),
                    ("active", "Бодро"),
                    ("calm", "Спокойно"),
                    ("sad", "Грустно"),
                ][..],
                &self.settings.mood,
            ),
            (
                1,
                "Треки",
                &[
                    ("default", "Всё"),
                    ("favorite", "Любимые"),
                    ("discover", "Новые"),
                    ("popular", "Популярные"),
                ][..],
                &self.settings.diversity,
            ),
            (
                2,
                "Язык",
                &[
                    ("any", "Любой"),
                    ("russian", "Русский"),
                    ("not-russian", "Иностранный"),
                ][..],
                &self.settings.language,
            ),
        ] {
            d = d.child(text(title, 14., DIM)).child(
                row()
                    .id(n as usize)
                    .flex_none()
                    .flex_wrap()
                    .gap_1()
                    .max_w(px(w - 32.))
                    .children(
                        items
                            .iter()
                            .map(|&(k, s)| pill(k, s, Act::Option(n, k), val == k, cx)),
                    ),
            )
        }
        div().size_full().child(
            d.child(
                row()
                    .gap_2()
                    .flex_none()
                    .child(pill(
                        "apply",
                        if self.writing {
                            "Сохранение…"
                        } else {
                            "Применить и слушать"
                        },
                        Act::Apply,
                        true,
                        cx,
                    ))
                    .child(pill("back", "Назад", Act::Back, false, cx)),
            ),
        )
    }
    fn account_panel(&self, cx: &Cx) -> Div {
        let mut panel = col()
            .id("account")
            .overflow_y_scroll()
            .size_full()
            .p_4()
            .gap_3()
            .child(bold("Яндекс Музыка", 25., TEXT));
        if !self.report_error.is_empty() {
            panel = panel.child(text(self.report_error.clone(), 13., DIM));
        }
        for (part, rows) in [
            (Part::Tracks, &self.lib.tracks),
            (Part::Albums, &self.lib.albums),
            (Part::Artists, &self.lib.artists),
            (Part::Lists, &self.lib.lists),
            (Part::Saved, &self.lib.saved),
            (Part::History, &self.lib.history),
        ] {
            panel = panel.child(
                row()
                    .justify_between()
                    .gap_3()
                    .child(text(part.title(), 14., TEXT))
                    .child(text(
                        if self.syncing.contains(&part) {
                            "…".into()
                        } else {
                            self.failures
                                .get(&part)
                                .cloned()
                                .unwrap_or_else(|| rows.len().to_string())
                        },
                        13.,
                        DIM,
                    )),
            )
        }
        div().size_full().child(
            panel.child(
                row()
                    .gap_2()
                    .flex_wrap()
                    .child(pill("sync", "Обновить", Act::Control(13), true, cx))
                    .child(pill("logout", "Выйти", Act::Logout, false, cx)),
            ),
        )
    }
    fn lyric_panel(&self, w: f32, cx: &Cx) -> Div {
        let Some(Ok(lines)) = &self.engine.lyrics else {
            let s = self
                .engine
                .lyrics
                .as_ref()
                .and_then(|s| s.as_ref().err())
                .map(String::as_str)
                .unwrap_or("Загрузка…");
            return div().px_4().child(text(s.to_string(), 14., DIM));
        };
        div().flex_1().min_h_0().child(
            uniform_list(
                "lyrics",
                lines.len(),
                cx.processor(move |this, r: std::ops::Range<usize>, _, cx| {
                    r.filter_map(|i| {
                        let (ts, s) = this.engine.lyrics.as_ref()?.as_ref().ok()?.get(i)?;
                        let active = Some(i) == this.engine.active_line;
                        let base = row()
                            .h(px(if w < 360. { 66. } else { 59. }))
                            .w_full()
                            .px_4();
                        let font = if w < 360. {
                            15.
                        } else if w < 460. {
                            17.
                        } else {
                            21.
                        };
                        let label = div()
                            .text_size(px(font))
                            .line_height(px(font * 1.23))
                            .line_clamp(if w < 360. { 3 } else { 2 })
                            .overflow_hidden()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if active {
                                this.finish.color()
                            } else if ts.is_none() {
                                TEXT
                            } else {
                                DIM
                            }))
                            .child(s.clone());
                        Some(if let Some(time) = ts {
                            base.child(
                                hit(("line", i), Act::Jump(*time), cx)
                                    .size_full()
                                    .child(label),
                            )
                        } else {
                            base.child(label)
                        })
                    })
                    .collect()
                }),
            )
            .track_scroll(if self.expanded {
                self.stage_scroll.clone()
            } else {
                self.scroll.clone()
            })
            .size_full(),
        )
    }
    fn control_strip(&self) -> Div {
        let row = row().relative().flex_none();
        if self.material.is_some_and(|m| m >= 2) {
            row.px(px(9.)).py(px(4.)).child(
                canvas(|_, _, _| {}, |bounds, _, _, _| native::controls(bounds))
                    .absolute()
                    .inset_0(),
            )
        } else {
            row
        }
    }
    fn shuffle_button(&self, side: f32, cx: &Cx) -> Stateful<Div> {
        let on = self.state.shuffled();
        hit("shuffle", Act::Control(36), cx)
            .size(px(side))
            .flex_none()
            .rounded_full()
            .justify_center()
            .when(on, |d| d.bg(rgba((self.finish.color() << 8) | 38)))
            .child(icon("shuffle", side * 0.59, self.icon_color(on)))
    }
    fn repeat_button(&self, side: f32, cx: &Cx) -> Stateful<Div> {
        hit("repeat", Act::Repeat, cx)
            .size(px(side))
            .flex_none()
            .rounded_full()
            .justify_center()
            .child(icon(
                if self.state.repeat == 2 {
                    "repeat.1"
                } else {
                    "repeat"
                },
                side * 0.59,
                self.icon_color(self.state.repeat > 0),
            ))
    }
    fn transport(&self, cx: &Cx) -> Div {
        let accent = self.finish.color();
        self.control_strip()
            .gap(px(8.))
            .justify_center()
            .child(button("backward.end.fill", Act::Control(4), cx))
            .child(
                hit("play", Act::Control(3), cx)
                    .size(px(40.))
                    .justify_center()
                    .rounded_full()
                    .bg(rgb(TEXT))
                    .hover(move |d| d.bg(rgb(accent)))
                    .child(icon(
                        if self.engine.playing {
                            "pause.fill"
                        } else {
                            "play.fill"
                        },
                        20.,
                        2,
                    )),
            )
            .child(button("forward.end.fill", Act::Control(5), cx))
    }
    fn progress(&self, w: f32, track: &Item, cx: &Cx) -> Stateful<Div> {
        self.scrubber(w, 0., track, cx)
    }
    fn scrubber(&self, w: f32, left: f32, track: &Item, cx: &Cx) -> Stateful<Div> {
        let duration = track.seconds();
        let ratio = (self.state.pos / duration.max(1.)).clamp(0., 1.) as f32;
        row()
            .id("seek")
            .h(px(12.))
            .w_full()
            .flex_none()
            .cursor_pointer()
            .child(
                div().w_full().h(px(3.)).bg(rgba(0xffffff2a)).child(
                    div()
                        .w(relative(ratio))
                        .h_full()
                        .bg(rgb(self.finish.color())),
                ),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    this.seek((f32::from(e.position.x) - left) as f64 / w as f64 * duration);
                    cx.notify()
                }),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                if e.dragging() && this.adjusting.is_none() {
                    this.seek((f32::from(e.position.x) - left) as f64 / w as f64 * duration);
                    cx.notify()
                }
            }))
    }
    fn mini(&mut self, w: f32, cx: &Cx) -> Div {
        let mut d = col().justify_between().flex_1().min_h_0().pb(px(6.));
        if let Some(t) = self.now() {
            let mut meta = row()
                .gap_3()
                .px(px(14.))
                .child(hit("expand", Act::Expand, cx).child(self.cover(&t, 45.)))
                .child(
                    col()
                        .min_w_0()
                        .flex_1()
                        .on_mouse_down(MouseButton::Left, |_, win, _| win.start_window_move())
                        .child(bold(t.title.clone(), 15., TEXT))
                        .child(text(
                            if t.artist.is_empty() {
                                self.engine.label.clone()
                            } else {
                                t.artist.clone()
                            },
                            13.,
                            DIM,
                        )),
                );
            if !t.local() {
                meta = meta.child(self.like(&t, self.liked.contains(&t.key()), cx))
            }
            d = d.child(meta).child(self.progress(w, &t, cx)).child(
                row()
                    .justify_between()
                    .px(px(10.))
                    .child(mono(clock(self.state.pos), 11., DIM))
                    .child(self.shuffle_button(28., cx))
                    .child(self.transport(cx))
                    .child(self.repeat_button(28., cx))
                    .child(mono(clock(t.seconds()), 11., DIM)),
            )
        } else {
            d = d
                .items_center()
                .justify_center()
                .gap_3()
                .child(brand())
                .child(if self.account.is_some() {
                    pill("wave", "Моя волна", Act::Wave, true, cx)
                } else {
                    pill("expand", "Открыть плеер", Act::Control(16), true, cx)
                })
        }
        d
    }
    fn deck(&mut self, w: f32, cx: &Cx) -> Div {
        let mut d = col().flex_none();
        let Some(t) = self.now() else { return d };
        let mut b = row()
            .gap_3()
            .px(px(if w < 480. { 10. } else { 18. }))
            .pb_2()
            .h(px(70.))
            .child(hit("expand", Act::Expand, cx).child(self.cover(&t, 45.)));
        let mut info = col().min_w_0().flex_1().gap(px(3.));
        if !t.album_id.is_empty() {
            info = info.child(hit("now", Act::Detail(t.album_row()), cx).child(bold(
                t.title.clone(),
                14.,
                TEXT,
            )))
        } else {
            info = info.child(bold(t.title.clone(), 14., TEXT))
        }
        if !t.artist_id.is_empty() {
            info = info.child(
                hit("now-artist", Act::Detail(t.artist_row()), cx).child(text(
                    t.artist.clone(),
                    12.,
                    DIM,
                )),
            )
        } else {
            info = info.child(text(
                if t.artist.is_empty() {
                    self.engine.label.clone()
                } else {
                    t.artist.clone()
                },
                12.,
                DIM,
            ))
        }
        b = b.child(info);
        if w > 675. && !t.local() {
            b = b.child(self.like(&t, self.liked.contains(&t.key()), cx))
        }
        if w > 810. {
            b = b.child(mono(clock(self.state.pos), 11., DIM))
        }
        if w >= 520. {
            b = b.child(self.shuffle_button(30., cx))
        }
        b = b.child(self.transport(cx));
        if w > 810. {
            b = b.child(mono(clock(t.seconds()), 11., DIM))
        }
        if w >= 520. {
            b = b.child(self.repeat_button(30., cx));
            if w > 970. {
                b = b.child(mono(self.engine.label.clone(), 10., self.finish.color()))
            }
            b = b.child(self.volume((w * 0.166).clamp(92., 155.), false, cx))
        }
        if w > 990. && !t.local() {
            b = b.child(button("quote.bubble", Act::Nav(Page::Lyrics), cx))
        }
        if w > 406. {
            b = b.child(button("list.bullet", Act::Nav(Page::Queue), cx))
        }
        d = d.child(self.progress(w, &t, cx)).child(b);
        if w < 520. {
            d = d.child(
                row()
                    .px(px(13.))
                    .pb(px(7.))
                    .gap(px(6.))
                    .child(self.volume((w * 0.40).clamp(115., 170.), false, cx))
                    .child(div().flex_1())
                    .when(w > 365., |d| {
                        d.child(mono(self.engine.label.clone(), 10., DIM))
                    })
                    .child(self.shuffle_button(30., cx))
                    .child(self.repeat_button(30., cx))
                    .when(w <= 406., |d| {
                        d.child(button("list.bullet", Act::Nav(Page::Queue), cx))
                    }),
            )
        }
        d
    }
}
impl Render for Music {
    fn render(&mut self, win: &mut Window, cx: &mut Cx) -> impl IntoElement {
        let size = win.viewport_size();
        let w = f32::from(size.width);
        let h = f32::from(size.height);
        let mini = h < 305. || w < 325. && h < 365.;
        if self.small != mini {
            self.small = mini;
            self.sync_pin();
        }
        let stage = self.expanded && !mini && self.now().is_some();
        for image in self.retired.drain(..) {
            if let Some(data) = image.clone().get_render_image(win, cx) {
                cx.drop_image(data, Some(win))
            }
            image.remove_asset(cx)
        }
        #[cfg(feature = "window-test")]
        {
            self.viewport = (w, h);
        }
        self.apply_material(win);
        if self.material.is_some_and(|m| m >= 2)
            && (self.now().is_none() || self.view.page == Page::Welcome && !mini && !stage)
        {
            native::controls(Bounds::default())
        }
        let mut root = col()
            .relative()
            .track_focus(&self.focus)
            .size_full()
            .bg(self
                .finish
                .background(if stage { self.tint } else { BG }, self.material != Some(0)))
            .font_family(".SystemUIFont")
            .text_color(rgb(TEXT))
            .overflow_hidden()
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                let a = match k.key.as_str() {
                    "c" if k.modifiers.platform => Act::CopyCode,
                    "space" => Act::Control(3),
                    "escape" if this.styling => Act::Control(21),
                    _ if this.styling => return,
                    "escape" => {
                        if this.expanded {
                            Act::Expand
                        } else if this.nav_open {
                            Act::Control(19)
                        } else {
                            Act::Back
                        }
                    }
                    "left" => {
                        if k.modifiers.platform {
                            Act::Control(4)
                        } else {
                            Act::Jump(this.state.pos - 10.)
                        }
                    }
                    "right" => {
                        if k.modifiers.platform {
                            Act::Control(5)
                        } else {
                            Act::Jump(this.state.pos + 10.)
                        }
                    }
                    "up" => Act::Volume(0.05),
                    "down" => Act::Volume(-0.05),
                    _ => return,
                };
                this.act(a, cx)
            }))
            .child(if stage {
                self.stage_top(w, cx)
            } else {
                self.top(w, h, mini, cx)
            });
        if mini {
            root = root.child(self.mini(w, cx))
        } else if stage {
            let body = self.stage(w, h, cx);
            root = if native::reduced() {
                root.child(body)
            } else {
                root.child(body.with_animation(
                    ("album-view", self.panel as usize),
                    Animation::new(Duration::from_millis(185)),
                    |node, x| node.opacity(0.48 + 0.52 * (2. * x - x * x)),
                ))
            }
        } else if self.view.page == Page::Welcome {
            root = root.child(self.welcome(w, h, cx))
        } else {
            let has_side = w >= 790. && h > 520.;
            let mut content = row()
                .relative()
                .min_h_0()
                .flex_1()
                .w_full()
                .items_start()
                .overflow_hidden();
            if has_side {
                content = content.child(self.sidebar(cx))
            }
            let body = self.section(w - if has_side { 194. } else { 0. }, h, cx);
            content = if native::reduced() {
                content.child(body.h_full())
            } else {
                content.child(body.h_full().with_animation(
                    ("page-fade", self.view.page as usize),
                    Animation::new(Duration::from_millis(165)),
                    |node, x| node.opacity(0.4 + 0.6 * (2. * x - x * x)),
                ))
            };
            if self.nav_open && !has_side {
                content = content
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(rgba(0x00000088))
                            .occlude()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.nav_open = false;
                                    cx.notify()
                                }),
                            ),
                    )
                    .child(
                        div()
                            .id("drawer")
                            .bg(rgb(BG))
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(194.))
                            .overflow_y_scroll()
                            .occlude()
                            .child(div().h(px(464.)).child(self.sidebar(cx))),
                    )
            }
            root = root.child(content).child(self.deck(w, cx));
        }
        if self.styling && !mini {
            root = root.child(self.appearance_panel(w, h, cx))
        }
        if !self.notice.is_empty() && !mini {
            root = root.child(
                hit("message", Act::Dismiss, cx)
                    .absolute()
                    .top(px(48.))
                    .left(px(12.))
                    .max_w(px(w - 24.))
                    .bg(rgb(0x39363c))
                    .shadow_md()
                    .px_3()
                    .py_2()
                    .gap_2()
                    .child(text(self.notice.clone(), 13., TEXT))
                    .child(icon("xmark", 12., 0)),
            )
        }
        root
    }
}

impl Music {
    fn stage_top(&self, w: f32, cx: &Cx) -> Div {
        let mut d = row()
            .h(px(48.))
            .flex_none()
            .pl(px(85.))
            .pr(px(14.))
            .child(button("chevron.down", Act::Expand, cx))
            .child(drag());
        if w > 530. {
            d = d
                .child(bold(
                    if self.engine.radio {
                        "Моя волна"
                    } else {
                        "Сейчас играет"
                    },
                    14.,
                    TEXT,
                ))
                .child(drag())
        }
        if w >= 392. {
            d = d.child(
                hit("album", Act::Panel(0), cx)
                    .size(px(36.))
                    .justify_center()
                    .child(icon("opticaldisc", 18., self.icon_color(self.panel == 0))),
            )
        }
        if self.now().is_some_and(|t| !t.local()) {
            d = d.child(
                hit("words", Act::Panel(1), cx)
                    .size(px(36.))
                    .justify_center()
                    .child(icon("quote.bubble", 18., self.icon_color(self.panel == 1))),
            )
        }
        d.child(
            hit("queue", Act::Panel(2), cx)
                .size(px(36.))
                .justify_center()
                .child(icon("list.bullet", 18., self.icon_color(self.panel == 2))),
        )
        .child(button("paintpalette", Act::Control(21), cx))
        .child(button("pip.enter", Act::Control(8), cx))
    }
    fn stage(&mut self, w: f32, h: f32, cx: &Cx) -> Div {
        let t = self.now().unwrap();
        let horizontal = w >= 690. || h < 417. && w > 480.;
        let pad = if horizontal {
            (w * 0.045).clamp(18., 65.)
        } else {
            (w * 0.07).clamp(15., 42.)
        };
        let dense = h < 514. && !horizontal || h < 385.;
        let ctl_h = if dense { 180. } else { 278. };
        let height = h - 48.;
        let ctl_w = if horizontal {
            (w * 0.405).max(260.).min(w - pad * 3. - 100.)
        } else {
            w - 2. * pad
        };
        let ctl_x = if horizontal { w - pad - ctl_w } else { pad };
        let media_w = if horizontal {
            w - 3. * pad - ctl_w
        } else {
            w - pad * 2.
        };
        let media_h = if horizontal {
            height - 36.
        } else {
            (height - ctl_h - 18.).max(48.)
        };
        let media_h = if self.panel == 0 && !horizontal {
            media_h.min(media_w + 52.)
        } else {
            media_h
        };
        let size = media_w.min(media_h).min(760.);
        let media = if self.panel == 1 {
            col()
                .w(px(media_w))
                .h(px(media_h))
                .justify_center()
                .overflow_hidden()
                .child(self.lyric_panel(media_w, cx))
        } else if self.panel == 2 {
            col()
                .w(px(media_w))
                .h(px(media_h))
                .rounded(px(16.))
                .bg(rgba(0x00000030))
                .overflow_hidden()
                .child(
                    uniform_list(
                        "listening-queue",
                        self.state.queue.len(),
                        cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                            range.map(|i| this.item(i, media_w, cx)).collect()
                        }),
                    )
                    .track_scroll(self.stage_scroll.clone())
                    .size_full(),
                )
        } else {
            let corner = px((size * 0.059).min(27.));
            let artist = self
                .image_for(&t.cover, 600)
                .or_else(|| self.image_for(&t.cover, 400));
            row().w(px(media_w)).h(px(media_h)).justify_center().child(
                hit("close-art", Act::Expand, cx)
                    .size(px(size))
                    .shadow_xl()
                    .rounded(corner)
                    .overflow_hidden()
                    .bg(rgba(0xffffff0d))
                    .justify_center()
                    .when_some(artist.clone(), |d, art| {
                        d.child(
                            img(art)
                                .size_full()
                                .rounded(corner)
                                .object_fit(ObjectFit::Cover),
                        )
                    })
                    .when(artist.is_none(), |d| {
                        d.child(icon("music.note", size * 0.28, 0))
                    }),
            )
        };
        let mut controls = col()
            .w(px(ctl_w))
            .gap(px(if dense { 4. } else { 13. }))
            .justify_center();
        if !dense {
            controls = controls.child(
                row()
                    .gap_2()
                    .child(mono(
                        if self.engine.label.is_empty() {
                            "BETWEEN MUSIC".to_owned()
                        } else {
                            self.engine.label.clone()
                        },
                        11.,
                        TEXT,
                    ))
                    .child(div().flex_1())
                    .child(mono(
                        format!(
                            "{:02}   /   {:02}",
                            self.state.at + 1,
                            self.state.queue.len()
                        ),
                        11.,
                        DIM,
                    )),
            )
        }
        let font = if dense {
            20.
        } else {
            (ctl_w * 0.085).clamp(23., 47.)
        };
        let mut meta = col().flex_1().min_w_0().gap(px(3.));
        let ideal = (ctl_w - if t.local() { 0. } else { 86. })
            / ((t.title.chars().count().max(1) as f32) * 0.57);
        let font = ideal.clamp(18., font);
        if !dense && ideal < 18. {
            meta = meta.child(
                div()
                    .text_size(px(font))
                    .font_weight(FontWeight::BOLD)
                    .line_height(px(font * 1.14))
                    .line_clamp(2)
                    .child(t.title.clone()),
            );
        } else {
            meta = meta.child(bold(t.title.clone(), font, TEXT));
        }
        if !t.artist_id.is_empty() {
            meta = meta.child(
                hit("artist-page", Act::Detail(t.artist_row()), cx).child(text(
                    t.artist.clone(),
                    if dense { 14. } else { 17. },
                    DIM,
                )),
            )
        } else {
            meta = meta.child(text(
                if t.artist.is_empty() {
                    "На этом Mac".to_owned()
                } else {
                    t.artist.clone()
                },
                15.,
                DIM,
            ))
        }
        let mut info = row().gap_2().child(meta);
        if !t.local() {
            info = info
                .child(self.like(&t, self.liked.contains(&t.key()), cx))
                .child(button("ellipsis", Act::Menu(t.clone()), cx))
        }
        controls = controls.child(info).child(
            col()
                .gap_1()
                .child(self.scrubber(ctl_w, ctl_x, &t, cx))
                .child(
                    row()
                        .justify_between()
                        .child(mono(clock(self.state.pos), 11., DIM))
                        .child(mono(clock(t.seconds()), 11., DIM)),
                ),
        );
        let accent = self.finish.color();
        let play_sz = if dense { 44. } else { 58. };
        let play = hit("stage-play", Act::Control(3), cx)
            .size(px(play_sz))
            .rounded_full()
            .bg(rgb(TEXT))
            .hover(move |d| d.bg(rgb(accent)))
            .active(|d| d.bg(rgb(0xe4e3e7)))
            .justify_center()
            .child(icon(
                if self.engine.playing {
                    "pause.fill"
                } else {
                    "play.fill"
                },
                play_sz * 0.47,
                2,
            ));
        let ctl = self
            .control_strip()
            .justify_between()
            .child(self.shuffle_button(34., cx))
            .child(
                hit("prev", Act::Control(4), cx)
                    .size(px(39.))
                    .justify_center()
                    .child(icon("backward.fill", 26., 0)),
            )
            .child(play)
            .child(
                hit("next", Act::Control(5), cx)
                    .size(px(39.))
                    .justify_center()
                    .child(icon("forward.fill", 26., 0)),
            )
            .child(self.repeat_button(34., cx));
        controls = controls.child(ctl);
        controls = controls.child(self.volume(ctl_w, true, cx));
        if horizontal {
            row()
                .px(px(pad))
                .gap(px(pad))
                .flex_1()
                .min_h_0()
                .child(media)
                .child(controls)
        } else {
            col()
                .items_center()
                .justify_center()
                .flex_1()
                .min_h_0()
                .gap(px(9.))
                .child(media)
                .child(controls)
        }
    }
}

impl Music {
    fn volume(&self, width: f32, number: bool, cx: &Cx) -> Div {
        let level = self.state.volume;
        let symbol = if level <= 0.001 {
            "speaker.slash.fill"
        } else if level < 0.33 {
            "speaker.wave.1.fill"
        } else if level < 0.67 {
            "speaker.wave.2.fill"
        } else {
            "speaker.wave.3.fill"
        };
        row()
            .w(px(width))
            .flex_none()
            .gap_2()
            .child(icon(symbol, 17., 0))
            .child(self.slider(Parameter::Volume, cx))
            .when(number, |d| {
                d.child(mono(format!("{:>3.0}%", level * 100.), 11., TEXT).w(px(32.)))
            })
    }
    fn appearance_panel(&self, w: f32, h: f32, cx: &Cx) -> Div {
        let width = (w - 20.).min(338.);
        let small = w < 350.;
        let mut colors = row().w_full().justify_between();
        for (index, color) in COLORS.into_iter().enumerate() {
            let selected = self.finish.color() == color;
            colors = colors.child(
                hit(("accent", index), Act::Accent(index), cx)
                    .size(px(if small { 27. } else { 31. }))
                    .rounded_full()
                    .justify_center()
                    .bg(rgb(color))
                    .border_1()
                    .border_color(rgba(0xffffff33))
                    .hover(move |d| d.bg(rgb(color)).border_color(rgb(TEXT)))
                    .when(selected, |d| d.child(icon("checkmark", 16., 2))),
            );
        }
        let glass = native::supports_glass();
        let reduced = native::reduce_transparency();
        let mut modes = row()
            .gap_1()
            .p(px(3.))
            .rounded(px(11.))
            .bg(rgba(0x00000044));
        for (i, label) in [(0, "Тёмный"), (1, "Прозрачный"), (2, "Liquid Glass")] {
            if i == 2 && !glass {
                continue;
            }
            let selected = self.material.map(|m| m.min(2)) == Some(i);
            modes = modes.child(
                hit(label, Act::Material(i), cx)
                    .flex_1()
                    .h(px(30.))
                    .justify_center()
                    .when(i != 0, |d| {
                        d.flex_grow().min_w(px(if small { 85. } else { 99. }))
                    })
                    .when(selected, |d| d.bg(rgba(0xffffff28)))
                    .child(bold(
                        label,
                        if small { 12. } else { 13. },
                        if selected { TEXT } else { DIM },
                    )),
            );
        }
        let mut inner = col()
            .gap(px(15.))
            .w_full()
            .child(
                row()
                    .justify_between()
                    .child(bold("Оформление", 19., TEXT))
                    .child(button("xmark", Act::Control(21), cx)),
            )
            .child(col().gap_2().child(text("Акцент", 13., DIM)).child(colors))
            .child(
                col()
                    .gap_2()
                    .child(text("Фон окна", 13., DIM))
                    .child(if reduced {
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(TEXT))
                            .child("В macOS включено уменьшение прозрачности")
                    } else {
                        modes
                    }),
            );
        if self.material.is_some_and(|m| m >= 2) {
            let mut style = row()
                .gap_1()
                .p(px(3.))
                .rounded(px(11.))
                .bg(rgba(0x00000044));
            for (mode, label) in [(2, "Стандартное"), (3, "Прозрачное")] {
                let selected = self.material == Some(mode);
                style = style.child(
                    hit(("glass", mode as usize), Act::Material(mode), cx)
                        .flex_1()
                        .h(px(28.))
                        .justify_center()
                        .when(selected, |d| d.bg(rgba(0xffffff28)))
                        .child(bold(label, 13., if selected { TEXT } else { DIM })),
                );
            }
            inner = inner.child(col().gap_2().child(text("Стекло", 13., DIM)).child(style));
        }
        if !reduced && self.material != Some(0) {
            inner = inner.child(
                col()
                    .gap_1()
                    .child(
                        row()
                            .justify_between()
                            .child(text("Прозрачность", 13., DIM))
                            .child(mono(
                                format!("{:.0}%", self.finish.transparency * 100.),
                                11.,
                                TEXT,
                            )),
                    )
                    .child(
                        row()
                            .w_full()
                            .child(self.slider(Parameter::Transparency, cx)),
                    ),
            );
        }
        let y = if h < 380. { 36. } else { 47. };
        div()
            .absolute()
            .inset_0()
            .occlude()
            .child(div().absolute().inset_0().on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.styling = false;
                    cx.stop_propagation();
                    cx.notify()
                }),
            ))
            .child(
                col()
                    .id("preferences")
                    .absolute()
                    .top(px(y))
                    .right(px(10.))
                    .max_h(px(h - y - 9.))
                    .w(px(width))
                    .rounded(px(19.))
                    .bg(rgba(0x242428fb))
                    .border_1()
                    .border_color(rgba(0xffffff23))
                    .shadow_xl()
                    .overflow_y_scroll()
                    .occlude()
                    .p(px(if small { 13. } else { 18. }))
                    .child(inner.flex_none()),
            )
    }
}
