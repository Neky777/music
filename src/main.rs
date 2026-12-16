#![cfg(target_os = "macos")]
mod api;
mod appearance;
mod model;
use appearance::{Adjustment, Finish};
mod native;
mod order;
mod player;
mod ui;
use api::{Account, Answer, Change, Part, Stream, answer};
use async_channel::Sender;
use gpui::{prelude::*, *};
use model::*;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};

type PageResult = (Option<Row>, Vec<Row>, bool);
enum Event {
    Preferences(u64, Option<Wave>),
    Control(i32, f64, String),
    Code(String),
    Session(Answer<Option<Account>>),
    Logout(Answer<()>),
    Library(u64, Part, Answer<Vec<Row>>),
    Results(u64, Answer<PageResult>),
    Wave(u64, bool, Answer<Vec<Row>>),
    Changed(Change, Answer<()>),
    Lyrics(u64, Answer<player::Lyrics>),
    Cover(String, Option<Vec<u8>>),
    Media(u64, bool, Answer<Stream>),
    Warning(String),
    Expire(u64),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Welcome,
    Home,
    Tracks,
    Albums,
    Artists,
    Lists,
    Queue,
    History,
    Search,
    Detail,
    Lyrics,
    Add,
    Settings,
    Account,
}
#[derive(Clone)]
struct ViewState {
    page: Page,
    items: Vec<Row>,
    header: Option<Row>,
    query: String,
    filter: &'static str,
    more: bool,
    page_no: usize,
    loading: bool,
    error: String,
}
impl ViewState {
    fn new(page: Page) -> Self {
        Self {
            page,
            items: vec![],
            header: None,
            query: String::new(),
            filter: "all",
            more: false,
            page_no: 0,
            loading: false,
            error: String::new(),
        }
    }
}
#[derive(Clone)]
enum Act {
    Nav(Page),
    Back,
    Control(i32),
    Open(usize),
    Expand,
    Cover(usize),
    Panel(u8),
    QueueIndex(usize),
    PlayAll,
    Like(Row),
    Detail(Row),
    Enqueue(Row, bool),
    Remove(usize),
    Add(Row),
    Menu(Row),
    NewList,
    Rename,
    Delete,
    More,
    Filter(&'static str),
    Auth,
    CopyCode,
    Device,
    Logout,
    Wave,
    Apply,
    Option(u8, &'static str),
    Dismiss,
    Volume(f64),
    Accent(usize),
    Material(u8),
    Repeat,
    Jump(f64),
    Move(usize, isize),
    Clear,
    Retry,
}
struct Music {
    tx: Sender<Event>,
    runtime: tokio::runtime::Handle,
    account: Option<Account>,
    session_busy: bool,
    code: String,
    auth_task: Option<tokio::task::JoinHandle<()>>,
    lib: Library,
    liked: HashSet<String>,
    syncing: HashSet<Part>,
    failures: HashMap<Part, String>,
    generation: u64,
    view: ViewState,
    back: Vec<ViewState>,
    page_id: u64,
    writing: bool,
    pending: Option<Row>,
    settings: Wave,
    state: State,
    engine: player::Engine,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    images: HashMap<String, Arc<Image>>,
    order: VecDeque<String>,
    retired: Vec<Arc<Image>>,
    pending_images: HashSet<String>,
    misses: HashSet<String>,
    http: reqwest::Client,
    finish: Finish,
    styling: bool,
    material: Option<u8>,
    adjusting: Option<Adjustment>,
    #[cfg(feature = "window-test")]
    viewport: (f32, f32),
    notice: String,
    notice_id: u64,
    small: bool,
    expanded: bool,
    panel: u8,
    tint: u32,
    report_error: String,
    stage_scroll: UniformListScrollHandle,
    nav_open: bool,
}
impl Music {
    fn new(win: &mut Window, cx: &mut Context<Self>, runtime: tokio::runtime::Handle) -> Self {
        let (tx, rx) = async_channel::unbounded();
        native::init(tx.clone());
        let focus = cx.focus_handle();
        win.focus(&focus);
        win.on_window_should_close(cx, |_, _| {
            native::show(false);
            false
        });
        cx.spawn(async move |weak, cx| {
            while let Ok(event) = rx.recv().await {
                if weak.update(cx, |this, cx| this.handle(event, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.on_app_quit(|this, _| {
            this.persist();
            let was_playing = this.engine.loaded;
            this.close_listen(false);
            native::audio(7, 0.);
            async move {
                if was_playing {
                    gpui::Timer::after(Duration::from_millis(80)).await;
                }
            }
        })
        .detach();
        let state: State = read("", "state");
        let mut view = ViewState::new(if state.queue.is_empty() {
            Page::Welcome
        } else {
            Page::Queue
        });
        view.items = state.queue.clone();
        let expanded = state.expanded && !state.queue.is_empty();
        let app = Self {
            tx,
            runtime,
            account: None,
            session_busy: true,
            code: String::new(),
            auth_task: None,
            lib: Library::default(),
            liked: HashSet::new(),
            syncing: HashSet::new(),
            failures: HashMap::new(),
            generation: 0,
            view,
            back: vec![],
            page_id: 0,
            writing: false,
            pending: None,
            settings: state.wave.clone(),
            state,
            engine: Default::default(),
            scroll: UniformListScrollHandle::new(),
            focus,
            images: HashMap::new(),
            order: VecDeque::new(),
            retired: vec![],
            pending_images: HashSet::new(),
            misses: HashSet::new(),
            http: api::client(),
            finish: read("", "appearance"),
            styling: false,
            material: None,
            adjusting: None,
            #[cfg(feature = "window-test")]
            viewport: (0., 0.),
            notice: String::new(),
            notice_id: 0,
            small: false,
            expanded,
            panel: 0,
            tint: 0x141416,
            report_error: String::new(),
            stage_scroll: UniformListScrollHandle::new(),
            nav_open: false,
        };
        app.sync_pin();
        native::shuffle(app.state.shuffled());
        #[cfg(not(feature = "window-test"))]
        app.job(async { Event::Session(answer(api::restore().await)) });
        #[cfg(feature = "window-test")]
        window_test::run(cx);
        app
    }
    fn job(&self, f: impl Future<Output = Event> + Send + 'static) {
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let _ = tx.send(f.await).await;
        });
    }
    fn uid(&self) -> &str {
        self.account.as_ref().map_or("", |a| &a.uid)
    }
    fn sync_pin(&self) {
        native::pin(self.state.pin_for(self.small), self.state.mini_pinned);
    }
    fn show_mini(&mut self, from_status: bool) {
        self.styling = false;
        self.nav_open = false;
        if from_status && !self.state.mini_pinned {
            self.state.mini_pinned = true;
            self.sync_pin();
            self.persist();
        }
        native::resize(320., 180., self.state.mini_pinned, !from_status);
    }
    fn persist(&mut self) {
        if self.engine.loaded {
            self.state.pos = native::position().clamp(0., 1e7)
        }
        self.state.expanded = self.expanded;
        if save(self.uid(), "state", &self.state).is_err() {
            self.notice = "Не удалось сохранить очередь".into()
        }
    }
    fn notify(&mut self, msg: impl Into<String>) {
        let message = msg.into();
        self.notice = if message.contains("HTTP ") {
            self.report_error = message;
            "Яндекс Музыка не приняла запрос".into()
        } else {
            message
        };
        self.notice_id += 1;
        let id = self.notice_id;
        self.job(async move {
            tokio::time::sleep(Duration::from_secs(7)).await;
            Event::Expire(id)
        });
    }
    fn sync(&mut self, parts: &[Part]) {
        let Some(a) = self.account.clone() else {
            return;
        };
        for &part in parts {
            if !self.syncing.insert(part) {
                continue;
            }
            self.failures.remove(&part);
            let a = a.clone();
            let gen_id = self.generation;
            let cache = if part == Part::Tracks {
                self.lib.tracks.clone()
            } else {
                vec![]
            };
            self.job(async move { Event::Library(gen_id, part, answer(a.sync(part, cache).await)) })
        }
    }
    fn sync_all(&mut self) {
        if let Some(a) = self.account.clone() {
            let g = self.generation;
            self.job(async move { Event::Preferences(g, a.settings().await.ok()) })
        }
        self.sync(&[
            Part::Lists,
            Part::Tracks,
            Part::Saved,
            Part::Albums,
            Part::Artists,
            Part::History,
        ]);
    }
    fn liked_index(&mut self) {
        self.liked = self
            .lib
            .tracks
            .iter()
            .chain(&self.lib.albums)
            .chain(&self.lib.artists)
            .chain(&self.lib.saved)
            .map(|t| t.key())
            .collect();
    }
    fn refresh(&mut self) {
        let l = &self.lib;
        self.view.items =
            match self.view.page {
                Page::Home => {
                    if !self.state.recent.is_empty() {
                        self.state
                            .recent
                            .iter()
                            .chain(l.history.iter().filter(|h| {
                                !self.state.recent.iter().take(20).any(|r| r.id == h.id)
                            }))
                            .cloned()
                            .collect()
                    } else if !l.history.is_empty() {
                        l.history.clone()
                    } else {
                        l.tracks.clone()
                    }
                }
                Page::Queue => self.state.queue.clone(),
                Page::History => {
                    if self.view.filter == "service" {
                        l.history.clone()
                    } else {
                        self.state.recent.clone()
                    }
                }
                Page::Tracks => l.tracks.clone(),
                Page::Artists => l.artists.clone(),
                Page::Albums => l.albums.clone(),
                Page::Lists => {
                    l.lists
                        .iter()
                        .chain(l.saved.iter().filter(|x| {
                            !l.lists.iter().any(|p| p.id == x.id && p.owner == x.owner)
                        }))
                        .cloned()
                        .collect()
                }
                Page::Add => l
                    .lists
                    .iter()
                    .filter(|x| x.owner == self.uid())
                    .cloned()
                    .collect(),
                _ => return,
            };
    }
    fn go(&mut self, page: Page) {
        self.expanded = false;
        self.page_id += 1;
        if (self.view.page != page || page == Page::Detail)
            && self.view.page != Page::Add
            && self.view.page != Page::Welcome
        {
            if self.back.len() >= 10 {
                self.back.remove(0);
            }
            self.back.push(self.view.clone());
        }
        self.view = ViewState::new(page);
        self.nav_open = false;
        self.scroll = UniformListScrollHandle::new();
        if page == Page::History && self.state.recent.is_empty() && self.account.is_some() {
            self.view.filter = "service";
        }
        self.refresh();
        if page == Page::Queue && !self.state.queue.is_empty() {
            self.scroll
                .scroll_to_item(self.state.at, ScrollStrategy::Center)
        }
        if page == Page::Lyrics {
            self.load_lyrics()
        }
        if page == Page::Settings {
            self.settings = self.state.wave.clone()
        }
    }
    fn previous(&mut self) {
        self.page_id += 1;
        if let Some(v) = self.back.pop() {
            self.view = v;
            self.scroll = UniformListScrollHandle::new();
            self.refresh();
            if self.view.loading {
                self.fetch(false)
            } else if self.view.page == Page::Lyrics {
                self.load_lyrics()
            }
        } else {
            self.go(if self.account.is_some() {
                Page::Home
            } else if !self.state.queue.is_empty() {
                Page::Queue
            } else {
                Page::Welcome
            });
            self.back.clear()
        }
    }
    fn fetch(&mut self, next: bool) {
        let Some(a) = self.account.clone() else {
            return;
        };
        self.page_id += 1;
        let id = self.page_id;
        let v = &mut self.view;
        if !next {
            v.items.clear();
            v.page_no = 0;
            self.scroll = UniformListScrollHandle::new()
        }
        let page = if next { v.page_no + 1 } else { 0 };
        let filter = v.filter;
        let header = v.header.clone();
        let q = v.query.clone();
        v.loading = true;
        v.error.clear();
        self.job(async move {
            let result = if let Some(row) = header {
                a.detail(row, page, filter == "album")
                    .await
                    .map(|(h, r, m)| (Some(h), r, m))
            } else {
                a.search(&q, page, filter).await.map(|(r, m)| (None, r, m))
            };
            Event::Results(id, answer(result))
        });
    }
    fn change(&mut self, c: Change) {
        if self.writing {
            return;
        }
        let Some(a) = self.account.clone() else {
            return;
        };
        self.writing = true;
        self.job(async move {
            let r = answer(a.change(&c).await);
            Event::Changed(c, r)
        })
    }
    fn changed(&mut self, c: Change) {
        match c {
            Change::Like(r, on) => {
                let p = match r.kind {
                    Kind::Track => Part::Tracks,
                    Kind::Artist => Part::Artists,
                    Kind::Album => Part::Albums,
                    Kind::Playlist => Part::Saved,
                };
                let data = p.data(&mut self.lib);
                data.retain(|x| x.key() != r.key());
                if on {
                    data.insert(0, r)
                }
                self.liked_index();
                self.refresh();
                self.sync(&[p]);
            }
            Change::Settings(w) => {
                self.state.wave = w;
                self.go(Page::Home);
                self.wave(true)
            }
            Change::Delete(_) => {
                self.back.clear();
                self.view = ViewState::new(Page::Lists);
                self.refresh();
                self.sync(&[Part::Lists]);
            }
            Change::Create(_) => {
                if self.view.page != Page::Add {
                    self.go(Page::Lists)
                }
                self.sync(&[Part::Lists]);
            }
            Change::Rename(_, _) | Change::Remove(_, _) => {
                self.fetch(false);
                self.sync(&[Part::Lists])
            }
            Change::Insert(p, _) => {
                self.previous();
                if self
                    .view
                    .header
                    .as_ref()
                    .is_some_and(|h| h.key() == p.key())
                {
                    self.fetch(false)
                }
                self.sync(&[Part::Lists]);
            }
        }
    }
    fn handle(&mut self, e: Event, cx: &mut Context<Self>) {
        match e {
            Event::Session(result) => {
                self.session_busy = false;
                self.code.clear();
                self.auth_task = None;
                match result {
                    Ok(Some(a)) => {
                        self.persist();
                        self.stop();
                        self.generation += 1;
                        self.state = read(&a.uid, "state");
                        self.engine.radio = self.now().is_some_and(|t| !t.batch.is_empty());
                        self.lib = read(&a.uid, "library");
                        self.liked_index();
                        self.settings = self.state.wave.clone();
                        if !a.available {
                            self.notify("Для этого аккаунта сервис сейчас недоступен")
                        }
                        self.account = Some(a);
                        self.sync_pin();
                        native::shuffle(self.state.shuffled());
                        self.go(Page::Home);
                        self.back.clear();
                        self.expanded = (self.state.expanded
                            || std::env::args().any(|a| a == "--expanded"))
                            && self.now().is_some();
                        if std::env::args().nth(1).as_deref() == Some("--resume")
                            && self.now().is_some()
                        {
                            self.toggle()
                        }
                        self.sync_all()
                    }
                    Ok(None) => {}
                    Err(e) => self.notify(e),
                }
            }
            Event::Logout(r) => {
                self.session_busy = false;
                if let Err(e) = r {
                    self.notify(e)
                } else {
                    self.close_listen(false);
                    self.persist();
                    self.stop();
                    let _ = std::fs::remove_file(path(self.uid(), "library"));
                    self.account = None;
                    self.generation += 1;
                    self.syncing.clear();
                    self.failures.clear();
                    self.lib = Library::default();
                    self.liked.clear();
                    self.pending = None;
                    self.state = read("", "state");
                    self.sync_pin();
                    native::shuffle(self.state.shuffled());
                    self.go(Page::Welcome);
                    self.back.clear();
                }
            }
            Event::Preferences(g, w) => {
                if g == self.generation
                    && let Some(w) = w
                {
                    if self.settings == self.state.wave {
                        self.settings = w.clone()
                    }
                    self.state.wave = w;
                }
            }
            Event::Code(code) => self.code = code,
            Event::Library(g, p, r) => {
                if g != self.generation {
                    return;
                }
                self.syncing.remove(&p);
                match r {
                    Ok(data) => {
                        *p.data(&mut self.lib) = data;
                        self.liked_index();
                        self.refresh()
                    }
                    Err(e) => {
                        self.failures.insert(p, e.clone());
                    }
                }
                if self.syncing.is_empty() {
                    let copy = self.lib.clone();
                    let uid = self.uid().to_owned();
                    self.runtime.spawn_blocking(move || {
                        let _ = save(&uid, "library", &copy);
                    });
                }
            }
            Event::Results(id, r) => {
                if id != self.page_id {
                    return;
                }
                let v = &mut self.view;
                v.loading = false;
                match r {
                    Ok((h, items, more)) => {
                        if !v.items.is_empty() {
                            v.page_no += 1
                        }
                        v.header = h;
                        v.items.extend(items);
                        v.more = more
                    }
                    Err(e) => v.error = e,
                }
            }
            Event::Changed(c, r) => {
                self.writing = false;
                match r {
                    Ok(()) => self.changed(c),
                    Err(e) => self.notify(e),
                }
            }
            Event::Cover(url, bytes) => {
                self.pending_images.remove(&url);
                if let Some(bytes) = bytes {
                    if self
                        .now()
                        .is_some_and(|t| ui::cover_url(&t.cover, 400) == url)
                    {
                        self.tint = native::tint(&bytes);
                        native::art(&bytes)
                    }
                    let format = if bytes.starts_with(b"\x89PNG") {
                        ImageFormat::Png
                    } else if bytes.starts_with(b"RIFF") {
                        ImageFormat::Webp
                    } else {
                        ImageFormat::Jpeg
                    };
                    self.images
                        .insert(url.clone(), Arc::new(Image::from_bytes(format, bytes)));
                    self.order.push_back(url);
                    while self.order.len() > 36
                        || self
                            .order
                            .iter()
                            .filter(|s| s.contains("400x400") || s.contains("600x600"))
                            .count()
                            > 3
                    {
                        let i = if self.order.len() > 36 {
                            0
                        } else {
                            self.order
                                .iter()
                                .position(|s| s.contains("400x400") || s.contains("600x600"))
                                .unwrap_or(0)
                        };
                        if let Some(k) = self.order.remove(i)
                            && let Some(img) = self.images.remove(&k)
                        {
                            self.retired.push(img)
                        }
                    }
                } else {
                    if self.misses.len() > 256 {
                        self.misses.clear()
                    }
                    self.misses.insert(url);
                    return;
                }
            }
            Event::Control(code, v, s) => {
                if !self.control(code, v, s, cx) {
                    return;
                }
            }
            Event::Media(n, pre, result) => self.media(n, pre, result),
            Event::Wave(g, new, r) => self.wave_result(g, new, r),
            Event::Lyrics(n, r) => {
                if n != self.engine.serial {
                    return;
                }
                self.engine.lyrics = Some(r);
                self.highlight()
            }
            Event::Warning(e) => {
                eprintln!("sync {e}");
                self.report_error = e;
                if self.view.page != Page::Account {
                    return;
                }
            }
            Event::Expire(id) => {
                if id != self.notice_id {
                    return;
                }
                self.notice.clear()
            }
        }
        cx.notify();
    }
    fn act(&mut self, a: Act, cx: &mut Context<Self>) {
        match a {
            Act::Nav(p) => self.go(p),
            Act::Back => {
                if self.expanded {
                    self.expanded = false
                } else {
                    self.previous()
                }
            }
            Act::Expand => {
                if self.small {
                    native::resize(540., 650., self.state.pinned, true);
                    self.expanded = true
                } else {
                    self.expanded = !self.expanded
                }
                self.panel = 0;
                self.nav_open = false;
                if self.expanded
                    && let Some(t) = self.now()
                {
                    self.tint = self
                        .image_for(&t.cover, 400)
                        .map_or(0x141416, |img| native::tint(&img.bytes))
                }
            }
            Act::Cover(i) => {
                if let Some(t) = self.view.items.get(i).cloned() {
                    if !self.now().is_some_and(|x| x.id == t.id) {
                        self.act(Act::Open(i), cx)
                    }
                    if !t.unavailable && !self.expanded {
                        self.act(Act::Expand, cx)
                    }
                }
            }
            Act::Panel(n) => {
                self.panel = if self.panel == n { 0 } else { n };
                self.stage_scroll = UniformListScrollHandle::new();
                if self.panel == 1 {
                    self.load_lyrics()
                }
                if self.panel == 2 {
                    self.stage_scroll
                        .scroll_to_item(self.state.at, ScrollStrategy::Center)
                }
            }
            Act::QueueIndex(i) => {
                if i == self.state.at {
                    self.toggle()
                } else {
                    self.play_at(i)
                }
            }

            Act::Control(n) => {
                self.control(n, 0., String::new(), cx);
            }
            Act::Detail(t) => {
                self.go(Page::Detail);
                self.view.header = Some(t);
                self.fetch(false)
            }
            Act::Open(i) => {
                if let Some(t) = self.view.items.get(i).cloned() {
                    if self.view.page == Page::Add {
                        if let Some(track) = self.pending.clone() {
                            self.change(Change::Insert(t, track))
                        }
                    } else if t.kind != Kind::Track {
                        self.act(Act::Detail(t), cx)
                    } else if t.unavailable {
                        self.notify("Этот трек недоступен")
                    } else if self.view.page == Page::Queue {
                        if i == self.state.at {
                            self.toggle()
                        } else {
                            self.play_at(i)
                        }
                    } else {
                        let at = self.view.items[..i]
                            .iter()
                            .filter(|t| t.kind == Kind::Track && !t.unavailable)
                            .count();
                        let items = self
                            .view
                            .items
                            .iter()
                            .filter(|t| t.kind == Kind::Track && !t.unavailable)
                            .cloned()
                            .collect();
                        self.play_list(items, at)
                    }
                }
            }
            Act::PlayAll => {
                use rand::seq::IteratorRandom;
                let mut eligible = self
                    .view
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.kind == Kind::Track && !t.unavailable);
                let first = if self.state.shuffled() {
                    eligible.choose(&mut rand::rng())
                } else {
                    eligible.next()
                };
                if let Some((i, _)) = first {
                    self.act(Act::Open(i), cx)
                }
            }
            Act::Enqueue(t, next) => {
                self.state.insert_track(t, next);
                self.queue_changed();
            }
            Act::Remove(i) => {
                if i < self.state.queue.len() && i != self.state.at {
                    self.state.remove_track(i);
                    self.queue_changed()
                }
            }
            Act::Move(i, d) => {
                let j = i.saturating_add_signed(d);
                if j < self.state.queue.len() && i < self.state.queue.len() {
                    self.state.swap_tracks(i, j);
                    self.queue_changed()
                }
            }
            Act::Clear => {
                self.state.clear_upcoming();
                self.engine.radio = false;
                self.queue_changed()
            }
            Act::Like(t) => {
                if !t.local() {
                    let on = !self.liked.contains(&t.key());
                    self.change(Change::Like(t, on))
                }
            }
            Act::Add(t) => {
                self.pending = Some(t);
                self.go(Page::Add)
            }
            Act::Menu(t) => {
                let own = self
                    .view
                    .header
                    .as_ref()
                    .is_some_and(|p| p.kind == Kind::Playlist && p.owner == self.uid());
                let flags = (!t.artist_id.is_empty()) as i32
                    + 2 * (!t.album_id.is_empty()) as i32
                    + 4 * own as i32;
                self.pending = Some(t);
                native::menu(flags)
            }
            Act::NewList => native::prompt(31, "Новый плейлист", "", "Создать"),
            Act::Rename => {
                if let Some(h) = &self.view.header {
                    native::prompt(32, "Переименовать плейлист", &h.title, "Сохранить")
                }
            }
            Act::Delete => {
                if let Some(h) = &self.view.header {
                    native::prompt(
                        33,
                        "Удалить плейлист?",
                        &format!(
                            "«{}» будет удалён из вашего аккаунта Яндекс Музыки.",
                            h.title
                        ),
                        "Удалить",
                    )
                }
            }
            Act::Filter(f) => {
                self.view.filter = f;
                if self.view.page == Page::History {
                    self.scroll = UniformListScrollHandle::new();
                    self.refresh()
                } else {
                    self.fetch(false)
                }
            }
            Act::More => self.fetch(true),
            Act::Retry => self.fetch(false),
            Act::CopyCode | Act::Device => {
                if !self.code.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.code.clone()));
                    self.notify("Код скопирован. Вставьте его через ⌘V");
                    if matches!(a, Act::Device) {
                        cx.open_url("https://oauth.yandex.ru/device")
                    }
                }
            }
            Act::Auth => {
                if self.account.is_some() {
                    self.go(Page::Home)
                } else if let Some(task) = self.auth_task.take() {
                    task.abort();
                    self.session_busy = false;
                    self.code.clear()
                } else if !self.session_busy {
                    self.session_busy = true;
                    self.notice.clear();
                    let tx = self.tx.clone();
                    self.auth_task = Some(self.runtime.spawn(async move {
                        let result = api::login(|code| {
                            let _ = tx.try_send(Event::Code(code));
                        })
                        .await;
                        let _ = tx.send(Event::Session(answer(result.map(Some)))).await;
                    }));
                }
            }
            Act::Logout => {
                if !self.writing {
                    native::prompt(
                        34,
                        "Выйти из аккаунта?",
                        "Ключ доступа и кеш коллекции будут удалены с этого Mac.",
                        "Выйти",
                    )
                }
            }
            Act::Wave => self.wave(true),
            Act::Apply => self.change(Change::Settings(self.settings.clone())),
            Act::Option(n, s) => match n {
                0 => self.settings.mood = s.into(),
                1 => self.settings.diversity = s.into(),
                _ => self.settings.language = s.into(),
            },
            Act::Dismiss => self.notice.clear(),
            Act::Accent(index) => {
                self.finish.accent = index;
                self.save_finish();
            }
            Act::Material(mode) => {
                self.finish.mode = mode;
                self.save_finish();
            }
            Act::Volume(d) => {
                self.state.volume = (self.state.volume + d).clamp(0., 1.);
                native::audio(5, self.state.volume)
            }
            Act::Repeat => {
                self.state.repeat = (self.state.repeat + 1) % 3;
                self.queue_changed()
            }
            Act::Jump(t) => self.seek(t),
        }
        cx.notify();
    }
    fn control(&mut self, n: i32, v: f64, s: String, cx: &mut Context<Self>) -> bool {
        match n {
            1 => {
                if !self.engine.playing {
                    self.toggle()
                }
            }
            2 => {
                if self.engine.playing {
                    self.toggle()
                }
            }
            3 => self.toggle(),
            4 => {
                if self.state.pos > 4. || self.state.at == 0 {
                    self.seek(0.)
                } else {
                    self.play_at(self.state.at - 1)
                }
            }
            5 => self.advance(false),
            6 => self.seek(v),
            7 => native::show(true),
            8 => self.show_mini(false),
            29 => self.show_mini(true),
            9 => cx.quit(),
            10 => {
                if let Some(t) = self.now() {
                    self.act(Act::Like(t), cx)
                }
            }
            11 => {
                if self.account.is_some() {
                    native::prompt(30, "Поиск в Яндекс Музыке", &self.view.query, "Найти")
                } else {
                    self.go(Page::Welcome)
                }
            }
            12 => native::files(),
            13 => self.sync_all(),
            14 => self.go(Page::Queue),
            15 => native::resize(1080., 704., self.state.pinned, true),
            16 => native::resize(540., 590., self.state.pinned, true),
            17 => {
                self.state.toggle_pin(self.small);
                self.sync_pin();
                self.persist();
            }
            18 => native::show(false),
            19 => self.nav_open = !self.nav_open,
            20 => self.act(Act::CopyCode, cx),
            21 => {
                native::show(true);
                self.styling = !self.styling;
                if self.styling && self.small {
                    native::resize(540., 590., self.state.pinned, true)
                }
            }
            28 => self.material = None,
            22 => {
                if !self.engine.loaded {
                    return false;
                }
                let old = self.state.pos;
                self.state.pos = v;
                let prev = self.engine.active_line;
                if self.view.page == Page::Lyrics || (self.expanded && self.panel == 1) {
                    self.highlight()
                }
                if old.floor() == v.floor() && prev == self.engine.active_line {
                    return false;
                }
            }
            23 => {
                if v as u64 == self.engine.serial {
                    self.advance(true)
                }
            }
            24 => {
                if v as u64 == self.engine.serial {
                    self.retry_audio("Не удалось воспроизвести трек".into())
                }
            }
            26 => {
                if v as u64 == self.engine.serial {
                    self.started()
                }
            }
            27 => self.persist(),
            30 => {
                if !s.trim().is_empty() {
                    self.go(Page::Search);
                    self.view.query = s.trim().to_owned();
                    self.fetch(false)
                }
            }
            31 => {
                if !s.trim().is_empty() {
                    self.change(Change::Create(s.trim().to_owned()))
                }
            }
            32 => {
                if let Some(h) = self.view.header.clone()
                    && !s.trim().is_empty()
                {
                    self.change(Change::Rename(h, s.trim().to_owned()))
                }
            }
            33 => {
                if let Some(h) = self.view.header.clone() {
                    self.change(Change::Delete(h))
                }
            }
            34 => {
                self.session_busy = true;
                self.job(async { Event::Logout(answer(native::key(2, "").map(|_| ()))) })
            }
            40..=45 => {
                if let Some(t) = self.pending.clone() {
                    match n {
                        40 => self.act(Act::Detail(t.artist_row()), cx),
                        41 => self.act(Act::Detail(t.album_row()), cx),
                        42 => self.act(Act::Enqueue(t, true), cx),
                        43 => self.act(Act::Enqueue(t, false), cx),
                        44 => self.act(Act::Add(t), cx),
                        45 => {
                            if let Some(h) = self.view.header.clone() {
                                self.change(Change::Remove(h, t.index))
                            }
                        }
                        _ => {}
                    }
                }
            }
            36 => {
                self.state.toggle_shuffle();
                native::shuffle(self.state.shuffled());
                self.queue_changed();
                if self.view.page == Page::Queue {
                    self.scroll
                        .scroll_to_item(self.state.at, ScrollStrategy::Center);
                }
                if self.expanded && self.panel == 2 {
                    self.stage_scroll
                        .scroll_to_item(self.state.at, ScrollStrategy::Center);
                }
                self.persist();
            }
            35 => {
                if let Ok(data) = serde_json::from_str(&s) {
                    let items = rows(&data, Kind::Track);
                    if items.is_empty() {
                        self.notify("Файл не удалось прочитать")
                    } else {
                        self.play_list(items, 0);
                        self.go(Page::Queue)
                    }
                }
            }
            _ => {}
        }
        true
    }
}
#[cfg(test)]
mod tests;
#[cfg(feature = "window-test")]
#[path = "../tests/window/mod.rs"]
mod window_test;
fn main() {
    let start = Instant::now();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(1)
        .max_blocking_threads(4)
        .thread_name("between-io")
        .build()
        .unwrap();
    if std::env::args().nth(1).as_deref() == Some("--check-service") {
        if let Err(e) = rt.block_on(api::check_service()) {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    let app = Application::new();
    let runtime = rt.handle().clone();
    app.on_reopen(|_| native::show(true));
    app.run(move |cx| {
        let size0 = size(px(1080.), px(704.));
        let handle = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size0, cx))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("BETWEEN Music".into()),
                        appears_transparent: true,
                        traffic_light_position: Some(point(px(16.), px(15.))),
                    }),
                    window_min_size: Some(size(px(300.), px(166.))),
                    app_id: Some("art.madebybetween.music".into()),
                    ..Default::default()
                },
                |win, cx| {
                    let handle = runtime.clone();
                    cx.new(|cx| Music::new(win, cx, handle))
                },
            )
            .expect("GPUI window");

        handle
            .update(cx, move |_, win, _| {
                win.on_next_frame(move |_, _| {
                    eprintln!(
                        "First frame callback {:.1}ms",
                        start.elapsed().as_secs_f64() * 1e3
                    )
                })
            })
            .ok();
        cx.activate(true);
    });
}
