use serde::{Deserialize, Serialize};
use serde_json::Value as V;
use std::path::PathBuf;
use std::sync::Arc;
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    #[default]
    Track,
    Album,
    Artist,
    Playlist,
}
impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Track => "track",
            Self::Album => "album",
            Self::Artist => "artist",
            Self::Playlist => "playlist",
        }
    }
}
pub type Row = Arc<Item>;
#[derive(Default, Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Item {
    pub kind: Kind,
    pub id: String,
    pub owner: String,
    pub title: String,
    pub artist: String,
    pub artist_id: String,
    pub album: String,
    pub album_id: String,
    pub cover: String,
    pub ms: u64,
    pub count: u64,
    pub revision: u64,
    pub batch: String,
    pub unavailable: bool,
    pub index: usize,
}
pub fn string(v: &V) -> String {
    match v {
        V::String(s) => s.clone(),
        V::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
pub fn array(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn first(fields: &[&V]) -> String {
    fields
        .iter()
        .map(|v| string(v))
        .find(|s| !s.is_empty())
        .unwrap_or_default()
}
impl Item {
    pub fn local(&self) -> bool {
        self.id.starts_with("file:///")
    }
    pub fn seconds(&self) -> f64 {
        self.ms as f64 / 1000.
    }
    pub fn read(v: &V, kind: Kind) -> Option<Row> {
        let v = v.get(kind.key()).filter(|v| v.is_object()).unwrap_or(v);
        let mut id = string(&v["id"]);
        let mut owner = String::new();
        if kind == Kind::Playlist {
            id = string(&v["kind"]);
            owner = first(&[&v["owner"]["uid"], &v["uid"]]);
        }
        if id.is_empty() {
            return None;
        }
        let a = &v["albums"][0];
        let artist = array(&v["artists"])
            .iter()
            .map(|x| string(&x["name"]))
            .collect::<Vec<_>>()
            .join(", ");
        let title = first(&[&v["title"], &v["name"]]);
        if title.is_empty() {
            return None;
        }
        Some(Arc::new(Self {
            kind,
            id,
            owner,
            title,
            artist,
            artist_id: string(&v["artists"][0]["id"]),
            album: string(&a["title"]),
            album_id: first(&[&a["id"], &v["albumId"]]),
            cover: first(&[
                &v["coverUri"],
                &v["cover"]["uri"],
                &v["cover"]["itemsUri"][0],
                &a["coverUri"],
                &v["ogImage"],
            ]),
            ms: v["durationMs"].as_u64().unwrap_or_default(),
            count: v["trackCount"].as_u64().unwrap_or_default(),
            revision: v["revision"].as_u64().unwrap_or_default(),
            unavailable: v["available"] == false
                || v["availableForPremiumUsers"] == false && v["available"].is_null(),
            ..Default::default()
        }))
    }
    pub fn key(&self) -> String {
        format!("{}:{}:{}", self.kind.key(), self.owner, self.id)
    }
    pub fn artist_row(&self) -> Row {
        Arc::new(Item {
            kind: Kind::Artist,
            title: self.artist.clone(),
            id: self.artist_id.clone(),
            ..Default::default()
        })
    }
    pub fn album_row(&self) -> Row {
        Arc::new(Item {
            kind: Kind::Album,
            title: self.album.clone(),
            id: self.album_id.clone(),
            cover: self.cover.clone(),
            artist: self.artist.clone(),
            ..Default::default()
        })
    }
}
pub fn rows(v: &V, k: Kind) -> Vec<Row> {
    array(v)
        .iter()
        .enumerate()
        .filter_map(|(i, x)| {
            let mut r = Item::read(x, k)?;
            Arc::make_mut(&mut r).index = i;
            Some(r)
        })
        .collect()
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Library {
    pub tracks: Vec<Row>,
    pub albums: Vec<Row>,
    pub artists: Vec<Row>,
    pub lists: Vec<Row>,
    pub saved: Vec<Row>,
    pub history: Vec<Row>,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Wave {
    pub mood: String,
    pub diversity: String,
    pub language: String,
}
impl Default for Wave {
    fn default() -> Self {
        Self {
            mood: "all".into(),
            diversity: "default".into(),
            language: "any".into(),
        }
    }
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct State {
    pub queue: Vec<Row>,
    pub source_order: Option<Vec<usize>>,
    pub at: usize,
    pub pos: f64,
    pub volume: f64,
    pub recent: Vec<Row>,
    pub wave: Wave,
    pub pinned: bool,
    pub mini_pinned: bool,
    pub expanded: bool,
    pub repeat: u8,
}
impl Default for State {
    fn default() -> Self {
        Self {
            queue: vec![],
            source_order: None,
            at: 0,
            pos: 0.,
            volume: 0.8,
            recent: vec![],
            wave: Wave::default(),
            pinned: false,
            mini_pinned: true,
            expanded: false,
            repeat: 0,
        }
    }
}
impl State {
    pub fn pin_for(&self, mini: bool) -> bool {
        if mini { self.mini_pinned } else { self.pinned }
    }
    pub fn toggle_pin(&mut self, mini: bool) {
        let pin = if mini {
            &mut self.mini_pinned
        } else {
            &mut self.pinned
        };
        *pin = !*pin;
    }
}
pub fn path(uid: &str, name: &str) -> PathBuf {
    #[cfg(feature = "window-test")]
    let root = std::env::temp_dir().join("between-ui-check");
    #[cfg(not(feature = "window-test"))]
    let root = PathBuf::from(std::env::var_os("HOME").unwrap())
        .join("Library/Application Support/BETWEEN Music");
    let uid = if uid.is_empty() { "local" } else { uid };
    root.join(format!("{uid}-{name}.json"))
}
pub fn save(uid: &str, name: &str, obj: &impl Serialize) -> std::io::Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let target = path(uid, name);
    let tmp = target.with_extension("tmp");
    std::fs::create_dir_all(target.parent().unwrap())?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(&tmp)?;
    f.write_all(&serde_json::to_vec(obj)?)?;
    std::fs::rename(tmp, target)
}
pub fn read<T: serde::de::DeserializeOwned + Default>(uid: &str, name: &str) -> T {
    std::fs::read(path(uid, name))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
pub fn lines(text: &str) -> Vec<(Option<f64>, String)> {
    let mut out = vec![];
    let mut offset = 0.;
    for line in text.lines() {
        let mut tail = line.trim().trim_start_matches('\u{feff}');
        let mut times = vec![];
        while let Some((tag, rest)) = tail.strip_prefix('[').and_then(|x| x.split_once(']')) {
            if let Some((m, s)) = tag.split_once(':') {
                if m == "offset" {
                    offset = s.parse::<f64>().unwrap_or(0.) / 1000.;
                    tail = rest;
                    continue;
                }
                if let (Ok(m), Ok(s)) = (m.parse::<u32>(), s.parse::<f64>()) {
                    times.push(m as f64 * 60. + s);
                }
                tail = rest;
            } else {
                break;
            }
        }
        if tail.trim().is_empty() {
            continue;
        }
        if times.is_empty() {
            out.push((None, tail.to_string()));
        } else {
            for t in times {
                out.push((Some(t), tail.trim().into()))
            }
        }
    }
    if out.iter().any(|p| p.0.is_some()) {
        out.retain(|p| p.0.is_some());
        for p in &mut out {
            p.0 = p.0.map(|x| (x - offset).max(0.))
        }
        out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    }
    out
}
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.) as usize;
    format!("{}:{:02}", s / 60, s % 60)
}
