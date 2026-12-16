use super::*;
pub type Lyrics = Vec<(Option<f64>, String)>;
#[derive(Default)]
pub struct Engine {
    pub serial: u64,
    pub loaded: bool,
    pub playing: bool,
    pub label: String,
    pub radio: bool,
    pub fetching: bool,
    pub lyrics: Option<Answer<Lyrics>>,
    pub active_line: Option<usize>,
    attempt: u8,
    counter: u64,
    pre_id: u64,
    prepared: Option<(usize, String)>,
    wave_id: u64,
    radio_started: bool,
    waiting: bool,
    since: Option<f64>,
    elapsed: f64,
    started: String,
}
impl Music {
    pub fn now(&self) -> Option<Row> {
        self.state.queue.get(self.state.at).cloned()
    }
    pub fn stop(&mut self) {
        native::audio(7, 0.);
        self.engine = Engine {
            counter: self.engine.counter + 1,
            wave_id: self.engine.wave_id + 1,
            ..Default::default()
        };
    }
    fn next_index(&self, auto: bool) -> Option<usize> {
        if auto && self.state.repeat == 2 {
            return self.now().map(|_| self.state.at);
        }
        if self.state.at + 1 < self.state.queue.len() {
            Some(self.state.at + 1)
        } else if self.state.repeat == 1 && !self.state.queue.is_empty() {
            Some(0)
        } else {
            None
        }
    }
    pub fn play_list(&mut self, items: Vec<Row>, at: usize) {
        self.close_listen(false);
        self.stop();
        self.state.replace_queue(items, at);
        self.start(self.state.at, 0.);
        self.refresh();
    }
    pub fn play_at(&mut self, at: usize) {
        self.close_listen(false);
        self.start(at, 0.);
    }
    fn start(&mut self, at: usize, position: f64) {
        native::audio(7, 0.);
        self.state.at = at;
        self.state.pos = position;
        self.engine.attempt = 0;
        self.engine.counter += 1;
        self.engine.serial = self.engine.counter;
        self.engine.playing = true;
        self.engine.loaded = false;
        self.engine.pre_id = 0;
        self.engine.prepared = None;
        self.engine.lyrics = None;
        self.engine.active_line = None;
        self.engine.label = "Загрузка…".into();
        self.resolve(at, self.engine.serial, false);
    }
    fn resolve(&mut self, at: usize, id: u64, pre: bool) {
        let Some(t) = self.state.queue.get(at).cloned() else {
            return;
        };
        if t.local() {
            let label = t.id.rsplit('.').next().unwrap_or("Audio").to_uppercase();
            self.media(
                id,
                pre,
                Ok(Stream {
                    url: t.id.clone(),
                    label,
                }),
            );
            return;
        }
        if let Some(a) = self.account.clone() {
            let attempt = if pre { 0 } else { self.engine.attempt };
            self.job(async move { Event::Media(id, pre, answer(a.stream(&t.id, attempt).await)) });
        } else {
            self.engine.playing = false;
            self.notify("Для воспроизведения нужен Яндекс ID")
        }
    }
    pub fn media(&mut self, n: u64, pre: bool, r: Answer<Stream>) {
        if pre {
            if n != self.engine.pre_id || !self.engine.loaded {
                return;
            }
            if let Ok(s) = r
                && let Some(at) = self.next_index(true)
            {
                native::load(&s, n, self.state.volume, true);
                self.engine.prepared = Some((at, s.label));
            }
            return;
        }
        if n != self.engine.serial {
            return;
        }
        match r {
            Err(e) => self.retry_audio(e),
            Ok(s) => {
                self.engine.loaded = true;
                native::load(&s, n, self.state.volume, false);
                self.engine.label = s.label;
                self.metadata();
                if self.state.pos > 0. {
                    native::audio(4, self.state.pos)
                }
                if self.engine.playing {
                    native::audio(2, 0.)
                }
                self.prepare();
            }
        }
    }
    pub fn retry_audio(&mut self, error: String) {
        if self.engine.attempt >= 2
            || self.now().is_none_or(|t| t.local())
            || !self.engine.started.is_empty()
        {
            self.close_listen(false);
            self.stop();
            self.notify(error);
            return;
        }
        self.engine.attempt += 1;
        if self.engine.label.starts_with("MP3") {
            self.engine.attempt = 2
        }
        self.engine.loaded = false;
        self.engine.prepared = None;
        self.engine.pre_id = 0;
        self.engine.counter += 1;
        self.engine.serial = self.engine.counter;
        native::audio(7, 0.);
        self.resolve(self.state.at, self.engine.serial, false);
    }
    fn metadata(&mut self) {
        if let Some(t) = self.now() {
            native::info(&t);
            if let Some(image) = self.image_for(&t.cover, 400) {
                self.tint = native::tint(&image.bytes);
                native::art(&image.bytes)
            }
            if self.view.page == Page::Lyrics || (self.expanded && self.panel == 1) {
                self.load_lyrics()
            }
            if self.expanded && self.panel == 2 {
                self.stage_scroll
                    .scroll_to_item(self.state.at, ScrollStrategy::Center)
            } else if self.view.page == Page::Queue {
                self.scroll
                    .scroll_to_item(self.state.at, ScrollStrategy::Center)
            }
        }
    }
    fn prepare(&mut self) {
        if !self.engine.loaded {
            return;
        }
        if self.engine.radio && self.state.queue.len() <= self.state.at + 2 && !self.engine.fetching
        {
            self.wave(false)
        }
        if let Some(at) = self.next_index(true) {
            self.engine.counter += 1;
            self.engine.pre_id = self.engine.counter;
            self.resolve(at, self.engine.pre_id, true)
        }
    }
    pub fn queue_changed(&mut self) {
        native::audio(6, 0.);
        self.engine.prepared = None;
        self.engine.pre_id = 0;
        self.prepare();
        self.refresh()
    }
    pub fn advance(&mut self, done: bool) {
        let Some(at) = self.next_index(done) else {
            if self.engine.radio {
                self.engine.waiting = true;
                self.wave(false);
                return;
            }
            if done {
                self.close_listen(true);
                self.stop();
                self.state.pos = 0.;
                self.state.at = 0;
            }
            return;
        };
        self.close_listen(done);
        if let Some((i, label)) = self.engine.prepared.take()
            && i == at
        {
            if !done {
                native::audio(8, 0.)
            }
            self.state.at = i;
            self.state.pos = 0.;
            self.engine.serial = self.engine.pre_id;
            self.engine.pre_id = 0;
            self.engine.attempt = 0;
            self.engine.label = label;
            self.engine.lyrics = None;
            self.engine.active_line = None;
            self.engine.playing = true;
            self.metadata();
            native::audio(2, 0.);
            self.started();
            self.prepare()
        } else {
            self.start(at, 0.)
        }
    }
    pub fn toggle(&mut self) {
        if self.now().is_none() {
            if self.account.is_some() {
                self.wave(true)
            } else {
                native::files()
            }
            return;
        }
        if self.engine.playing {
            self.engine.playing = false;
            native::audio(3, 0.);
            self.accumulate(native::position());
            self.persist()
        } else if self.engine.loaded {
            self.engine.playing = true;
            native::audio(2, 0.)
        } else {
            self.start(self.state.at, self.state.pos)
        }
    }
    fn accumulate(&mut self, end: f64) {
        if let Some(start) = self.engine.since.take() {
            self.engine.elapsed += (end - start).max(0.)
        }
    }
    pub fn seek(&mut self, pos: f64) {
        if let Some(t) = self.now() {
            let pos = pos.clamp(0., t.seconds());
            self.accumulate(native::position());
            self.state.pos = pos;
            if self.engine.loaded {
                native::audio(4, pos);
                if self.engine.playing {
                    self.engine.since = Some(pos)
                }
            }
            self.highlight()
        }
    }
    pub fn started(&mut self) {
        let Some(t) = self.now() else { return };
        if !self.engine.playing {
            return;
        }
        if self.engine.since.is_none() {
            self.engine.since = Some(native::position())
        }
        if !self.engine.started.is_empty() {
            return;
        }
        self.engine.started = api::stamp();
        if self.state.recent.first().is_none_or(|x| x.id != t.id) {
            let mut entry = t.clone();
            Arc::make_mut(&mut entry).batch.clear();
            self.state.recent.insert(0, entry);
            self.state.recent.truncate(500);
            if self.view.page == Page::History {
                self.refresh()
            }
        }
        if self.engine.radio
            && !t.batch.is_empty()
            && let Some(a) = self.account.clone()
        {
            let first = !self.engine.radio_started;
            self.engine.radio_started = true;
            let tx = self.tx.clone();
            self.runtime.spawn(async move {
                if first {
                    let _ = a.feedback(&t, "radioStarted", 0.).await;
                }
                if let Err(e) = a.feedback(&t, "trackStarted", 0.).await {
                    let _ = tx.try_send(Event::Warning(format!("Моя волна · {e}")));
                }
            });
        }
    }
    pub fn close_listen(&mut self, done: bool) {
        let Some(t) = self.now() else { return };
        if self.engine.started.is_empty() {
            return;
        }
        let end = if done {
            t.seconds()
        } else {
            native::position()
        };
        self.accumulate(end);
        let total = std::mem::take(&mut self.engine.elapsed);
        let started = std::mem::take(&mut self.engine.started);
        if !t.local()
            && let Some(a) = self.account.clone()
        {
            let radio = self.engine.radio && !t.batch.is_empty();
            let tx = self.tx.clone();
            self.runtime.spawn(async move {
                if radio
                    && let Err(e) = a
                        .feedback(&t, if done { "trackFinished" } else { "skip" }, total)
                        .await
                {
                    let _ = tx.try_send(Event::Warning(format!("Моя волна · {e}")));
                }
                if total > 0.
                    && let Err(e) = a.report(&t, total, end, &started).await
                {
                    let _ = tx.try_send(Event::Warning(format!("История · {e}")));
                }
            });
        }
    }
    pub fn wave(&mut self, new: bool) {
        if self.engine.fetching {
            return;
        }
        let Some(a) = self.account.clone() else {
            self.go(Page::Welcome);
            return;
        };
        let last = if new {
            String::new()
        } else {
            self.state
                .last_source()
                .map(|t| t.id.clone())
                .unwrap_or_default()
        };
        self.engine.wave_id += 1;
        let id = self.engine.wave_id;
        self.engine.fetching = true;
        self.job(async move { Event::Wave(id, new, answer(a.wave(&last).await)) })
    }
    pub fn wave_result(&mut self, id: u64, new: bool, r: Answer<Vec<Row>>) {
        if id != self.engine.wave_id {
            return;
        }
        self.engine.fetching = false;
        match r {
            Err(e) => {
                if new {
                    self.notify(e)
                } else {
                    self.report_error = e;
                }
                if self.engine.waiting {
                    self.close_listen(true);
                    self.stop()
                }
            }
            Ok(v) => {
                if new {
                    self.close_listen(false);
                    self.stop();
                    self.engine.radio = true;
                    self.state.repeat = 0;
                    self.state.replace_queue(v, 0);
                    self.start(0, 0.);
                    self.refresh()
                } else if self.engine.radio {
                    self.state.append_batch(v);
                    if self.state.at > 100 {
                        let n = self.state.at - 60;
                        self.state.trim_history(n);
                        if let Some((i, _)) = &mut self.engine.prepared {
                            *i = i.saturating_sub(n)
                        }
                    }
                    self.refresh();
                    if self.engine.waiting {
                        self.engine.waiting = false;
                        self.advance(true)
                    } else if self.engine.pre_id == 0 {
                        self.prepare()
                    }
                }
            }
        }
    }
    pub fn load_lyrics(&mut self) {
        self.engine.lyrics = None;
        self.engine.active_line = None;
        if let (Some(t), Some(a)) = (self.now(), self.account.clone())
            && !t.local()
        {
            let s = self.engine.serial;
            self.job(async move { Event::Lyrics(s, answer(a.lyrics(&t.id).await)) })
        } else {
            self.engine.lyrics = Some(Err("Выберите трек из каталога".into()))
        }
    }
    pub fn highlight(&mut self) {
        if let Some(Ok(lines)) = &self.engine.lyrics {
            let i = lines
                .partition_point(|(t, _)| t.is_some_and(|s| s <= self.state.pos))
                .checked_sub(1);
            if self.engine.active_line != i {
                self.engine.active_line = i;
                if let Some(i) = i {
                    if self.expanded {
                        self.stage_scroll
                            .scroll_to_item_strict(i, ScrollStrategy::Center)
                    } else {
                        self.scroll.scroll_to_item_strict(i, ScrollStrategy::Center)
                    }
                }
            }
        }
    }
}
