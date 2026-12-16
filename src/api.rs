use crate::{model::*, native};
use anyhow::{Result, anyhow, bail, ensure};
use reqwest::{Client, RequestBuilder};
use serde_json::{Value as V, json};
use std::{collections::HashMap, sync::Arc, time::Duration};
use yamu::{
    auth::DeviceAuth,
    models::{DownloadOptions, LyricsFormat},
};
const BASE: &str = "https://api.music.yandex.net";
const ROTOR: &str = "rotor/station/user:onyourwave";
pub type Answer<T> = Result<T, String>;
pub fn answer<T>(r: Result<T>) -> Answer<T> {
    r.map_err(|e| e.to_string())
}
#[derive(Clone)]
pub struct Account {
    pub uid: String,
    pub name: String,
    pub available: bool,
    http: Client,
    token: Arc<String>,
    api: yamu::Client,
}
pub struct Stream {
    pub url: String,
    pub label: String,
}
impl Stream {
    pub fn mime(&self) -> &'static str {
        if self.url.starts_with("file:") {
            return "";
        }
        if self.label.contains("MP4") {
            "audio/mp4"
        } else if self.label.starts_with("FLAC") {
            "audio/flac"
        } else if self.label.starts_with("MP3") {
            "audio/mpeg"
        } else {
            ""
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Tracks,
    Albums,
    Artists,
    Lists,
    Saved,
    History,
}
impl Part {
    pub fn title(self) -> &'static str {
        match self {
            Self::Tracks => "Треки",
            Self::Albums => "Альбомы",
            Self::Artists => "Артисты",
            Self::Lists => "Плейлисты",
            Self::Saved => "Сохранённые плейлисты",
            Self::History => "История",
        }
    }
    pub fn data(self, l: &mut Library) -> &mut Vec<Row> {
        match self {
            Self::Tracks => &mut l.tracks,
            Self::Albums => &mut l.albums,
            Self::Artists => &mut l.artists,
            Self::Lists => &mut l.lists,
            Self::Saved => &mut l.saved,
            Self::History => &mut l.history,
        }
    }
}
pub enum Change {
    Like(Row, bool),
    Create(String),
    Rename(Row, String),
    Delete(Row),
    Insert(Row, Row),
    Remove(Row, usize),
    Settings(Wave),
}
fn http_error(status: u16) -> anyhow::Error {
    match status {
        401 => anyhow!("Войдите в Яндекс Музыку заново (401)"),
        403 => anyhow!("Сервис не разрешил операцию (403)"),
        451 => anyhow!("Яндекс Музыка недоступна в этом регионе (451)"),
        429 => anyhow!("Слишком много запросов. Попробуйте позже"),
        404 => anyhow!("Объект больше не доступен (404)"),
        _ => anyhow!("Ответ Яндекс Музыки · HTTP {status}"),
    }
}
fn network(e: reqwest::Error) -> anyhow::Error {
    if e.is_timeout() {
        anyhow!("Яндекс не ответил вовремя")
    } else {
        anyhow!("Проверьте подключение к сети")
    }
}
pub fn client() -> Client {
    Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("BETWEEN-Music/0.1 (macOS)")
        .build()
        .expect("TLS")
}
async fn send(r: RequestBuilder) -> Result<V> {
    let response = r.send().await.map_err(network)?;
    if !response.status().is_success() {
        return Err(http_error(response.status().as_u16()));
    }
    let mut data: V = response
        .json()
        .await
        .map_err(|_| anyhow!("Неожиданный формат ответа Яндекса"))?;
    ensure!(data.get("error").is_none(), "Яндекс не принял запрос");
    ensure!(
        data.get("result").is_some(),
        "Ответ Яндекса не содержит результата"
    );
    Ok(data["result"].take())
}
pub async fn login(code: impl FnOnce(String)) -> Result<Account> {
    let auth = DeviceAuth::builder()
        .device_name("BETWEEN Music · macOS")
        .build()
        .map_err(|_| anyhow!("Ошибка инициализации OAuth"))?;
    let credentials = auth
        .authorize(|data| code(data.user_code.clone()))
        .await
        .map_err(|_| anyhow!("Код истёк или Яндекс ID не подтвердил доступ. Попробуйте снова"))?;
    let account = Account::open(credentials.access_token().to_owned()).await?;
    native::key(
        1,
        &json!({"access":credentials.access_token(),"refresh":credentials.refresh_token()})
            .to_string(),
    )?;
    Ok(account)
}
pub async fn restore() -> Result<Option<Account>> {
    let Some(value) = native::key(0, "")? else {
        return Ok(None);
    };
    let info: V =
        serde_json::from_str(&value).map_err(|_| anyhow!("Ошибка чтения ключа. Войдите заново"))?;
    match Account::open(string(&info["access"])).await {
        Ok(a) => Ok(Some(a)),
        Err(e) if e.to_string().contains("401") && info["refresh"].is_string() => {
            let auth = DeviceAuth::new().map_err(|_| anyhow!("Ошибка OAuth"))?;
            let token = auth
                .refresh_token(info["refresh"].as_str().unwrap())
                .await
                .map_err(|_| anyhow!("Войдите заново через Яндекс ID"))?;
            let a = Account::open(token.access_token().to_owned()).await?;
            native::key(1,&json!({"access":token.access_token(),"refresh":token.refresh_token().or(info["refresh"].as_str())}).to_string())?;
            Ok(Some(a))
        }
        Err(e) => Err(e),
    }
}
pub fn stamp() -> String {
    let ts = time::OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        ts.year(),
        ts.month() as u8,
        ts.day(),
        ts.hour(),
        ts.minute(),
        ts.second(),
        ts.millisecond()
    )
}
impl Account {
    async fn open(token: String) -> Result<Self> {
        let api =
            yamu::Client::new(token.clone()).map_err(|_| anyhow!("Не удалось начать сеанс"))?;
        let mut a = Self {
            uid: String::new(),
            name: String::new(),
            available: true,
            http: client(),
            token: Arc::new(token),
            api,
        };
        let v = a.get("account/status").await?;
        a.uid = string(&v["account"]["uid"]);
        a.name = string(&v["account"]["displayName"]);
        ensure!(
            a.uid.parse::<u64>().is_ok_and(|u| u > 0),
            "Аккаунт не подтверждён (401)"
        );
        a.available = v["account"]["serviceAvailable"] != false;
        Ok(a)
    }
    fn request(&self, path: &str, post: bool) -> RequestBuilder {
        let u = format!("{BASE}/{path}");
        let b = if post {
            self.http.post(u)
        } else {
            self.http.get(u)
        };
        b.header("Authorization", format!("OAuth {}", self.token))
            .header("Accept-Language", "ru")
    }
    async fn get(&self, path: &str) -> Result<V> {
        send(self.request(path, false)).await
    }
    async fn form(&self, path: &str, fields: &[(&str, &str)]) -> Result<V> {
        send(self.request(path, true).form(fields)).await
    }
    async fn expand(&self, ids: Vec<String>, existing: Vec<Row>) -> Result<Vec<Row>> {
        let mut known: HashMap<_, _> = existing.into_iter().map(|t| (t.id.clone(), t)).collect();
        let missing = ids
            .iter()
            .filter(|id| !known.contains_key(*id))
            .collect::<Vec<_>>();
        for chunk in missing.chunks(100) {
            let fields: Vec<_> = chunk.iter().map(|s| ("track-ids", s.as_str())).collect();
            let v = self.form("tracks", &fields).await?;
            for t in rows(&v, Kind::Track) {
                known.insert(t.id.clone(), t);
            }
            tokio::time::sleep(Duration::from_millis(120)).await;
        }
        Ok(ids.iter().filter_map(|s| known.get(s).cloned()).collect())
    }
    pub async fn sync(&self, part: Part, known: Vec<Row>) -> Result<Vec<Row>> {
        let user = format!("users/{}", self.uid);
        match part {
            Part::Tracks => {
                let r = self
                    .get(&format!("{user}/likes/tracks?if-modified-since-revision=0"))
                    .await?;
                let data = &r["library"]["tracks"];
                ensure!(data.is_array(), "Сервис не вернул список треков");
                self.expand(
                    array(data).iter().map(|v| string(&v["id"])).collect(),
                    known,
                )
                .await
            }
            Part::History => {
                let v = self.get("music-history?fullModelsCount=100").await?;
                let mut ids = vec![];
                let mut data = vec![];
                for tab in array(&v["historyTabs"]) {
                    for group in array(&tab["items"]) {
                        for x in array(&group["tracks"]) {
                            let item = &x["data"];
                            if let Some(t) = Item::read(&item["fullModel"], Kind::Track) {
                                ids.push(t.id.clone());
                                data.push(t)
                            } else if let Some(id) =
                                item["itemId"].get("trackId").or(item["itemId"].get("id"))
                            {
                                ids.push(string(id).split(':').next().unwrap_or("").to_owned())
                            }
                        }
                    }
                }
                ids.retain(|s| !s.is_empty());
                self.expand(ids, data).await
            }
            _ => {
                let (path, k) = match part {
                    Part::Albums => ("likes/albums?rich=true", Kind::Album),
                    Part::Artists => ("likes/artists?with-timestamps=true", Kind::Artist),
                    Part::Saved => ("likes/playlists", Kind::Playlist),
                    _ => ("playlists/list", Kind::Playlist),
                };
                let data = self.get(&format!("{user}/{path}")).await?;
                ensure!(data.is_array(), "Некорректный список");
                let mut list = rows(&data, k);
                if part == Part::Lists {
                    for p in &mut list {
                        if p.owner.is_empty() {
                            Arc::make_mut(p).owner = self.uid.clone()
                        }
                    }
                }
                Ok(list)
            }
        }
    }
    pub async fn search(&self, q: &str, page: usize, filter: &str) -> Result<(Vec<Row>, bool)> {
        let v = send(self.request("search", false).query(&[
            ("text", q),
            ("type", filter),
            ("page", &page.to_string()),
            ("nocorrect", "false"),
        ]))
        .await?;
        let mut items = vec![];
        let mut more = false;
        for k in [Kind::Track, Kind::Artist, Kind::Album, Kind::Playlist] {
            let group = &v[format!("{}s", k.key())];
            let data = rows(&group["results"], k);
            let size = group["perPage"].as_u64().unwrap_or(data.len() as u64);
            more |=
                size > 0 && group["total"].as_u64().unwrap_or_default() > (page as u64 + 1) * size;
            items.extend(data);
        }
        Ok((items, more))
    }
    pub async fn detail(&self, r: Row, page: usize, albums: bool) -> Result<(Row, Vec<Row>, bool)> {
        match r.kind {
            Kind::Album => {
                let v = self.get(&format!("albums/{}/with-tracks", r.id)).await?;
                let tracks = array(&v["volumes"])
                    .iter()
                    .flat_map(|v| rows(v, Kind::Track))
                    .collect();
                Ok((Item::read(&v, Kind::Album).unwrap_or(r), tracks, false))
            }
            Kind::Artist => {
                let (section, group, k) = if albums {
                    ("direct-albums", "albums", Kind::Album)
                } else {
                    ("tracks", "tracks", Kind::Track)
                };
                let data = self
                    .get(&format!(
                        "artists/{}/{section}?page={page}&page-size=50",
                        r.id
                    ))
                    .await?;
                let list = rows(&data[group], k);
                let more = data["pager"]["total"]
                    .as_u64()
                    .map_or(list.len() == 50, |n| n > 50 * (page as u64 + 1));
                Ok((r, list, more))
            }
            Kind::Playlist => {
                let v = self
                    .get(&format!("users/{}/playlists/{}", r.owner, r.id))
                    .await?;
                let mut header = Item::read(&v, Kind::Playlist).unwrap_or(r.clone());
                if header.owner.is_empty() {
                    Arc::make_mut(&mut header).owner = r.owner.clone()
                }
                let mut tracks = rows(&v["tracks"], Kind::Track);
                if tracks.len() < array(&v["tracks"]).len() {
                    let v = array(&v["tracks"]);
                    let ids = v
                        .iter()
                        .map(|x| string(&x["id"]))
                        .filter(|s| !s.is_empty())
                        .collect();
                    let more = self.expand(ids, tracks.clone()).await?;
                    let map: HashMap<_, _> = more.into_iter().map(|x| (x.id.clone(), x)).collect();
                    tracks = v
                        .iter()
                        .enumerate()
                        .filter_map(|(i, x)| {
                            let mut t = Item::read(x, Kind::Track)
                                .or_else(|| map.get(&string(&x["id"])).cloned())?;
                            Arc::make_mut(&mut t).index = i;
                            Some(t)
                        })
                        .collect();
                }
                Ok((header, tracks, false))
            }
            _ => bail!("Нет страницы"),
        }
    }
    pub async fn stream(&self, id: &str, attempt: u8) -> Result<Stream> {
        use yamu::models::AudioCodec::*;
        let codecs = match attempt {
            0 => vec![Flac, FlacMp4, AacMp4, Mp3],
            1 => vec![Flac, Mp3],
            _ => vec![Mp3],
        };
        let opts = DownloadOptions {
            codecs,
            ..Default::default()
        };
        let info = self
            .api
            .download_info(self.uid.as_str(), id, &opts)
            .await
            .map_err(|e| anyhow!("Поток недоступен · {}", safe_error(&e)))?;
        ensure!(
            info.decryption_key.as_deref().is_none_or(str::is_empty)
                && info.extra.get("transport").is_none_or(|v| v == "raw"),
            "Защищённый поток не поддерживается"
        );
        let url = info
            .urls
            .iter()
            .find(|u| u.scheme() == "https")
            .ok_or_else(|| anyhow!("Нет доступного HTTPS-потока"))?;
        let codec = info.codec.to_string().to_uppercase();
        Ok(Stream {
            url: url.to_string(),
            label: if codec.starts_with("FLAC") {
                codec
            } else {
                format!("{} · {}", codec, info.bitrate)
            },
        })
    }
    pub async fn lyrics(&self, id: &str) -> Result<Vec<(Option<f64>, String)>> {
        for format in [LyricsFormat::Lrc, LyricsFormat::Text] {
            if let Ok(info) = self.api.track_lyrics(id, format).await
                && info.download_url.scheme() == "https"
                && let Ok(text) = self.api.fetch_lyrics(&info).await
            {
                let parsed = lines(&text);
                if !parsed.is_empty() {
                    return Ok(parsed);
                }
            }
        }
        bail!("Текст недоступен")
    }
    pub async fn settings(&self) -> Result<Wave> {
        let info = self.get(&format!("{ROTOR}/info")).await?;
        let v = &info[0]["settings"];
        let mut w = Wave::default();
        if let Some(m) = v["moodEnergy"].as_str() {
            w.mood = m.to_owned()
        }
        if let Some(d) = v["diversity"].as_str() {
            w.diversity = d.to_owned()
        }
        if let Some(l) = v["language"].as_str() {
            w.language = l.to_owned()
        }
        ensure!(v.is_object(), "Настройки волны недоступны");
        Ok(w)
    }
    pub async fn wave(&self, last: &str) -> Result<Vec<Row>> {
        let mut b = self
            .request(&format!("{ROTOR}/tracks"), false)
            .query(&[("settings2", "true")]);
        if !last.is_empty() {
            b = b.query(&[("queue", last)])
        }
        let v = send(b).await?;
        let mut data = rows(&v["sequence"], Kind::Track);
        let batch = string(&v["batchId"]);
        for t in &mut data {
            Arc::make_mut(t).batch = batch.clone();
        }
        data.retain(|t| t.id != last && !t.unavailable);
        ensure!(!data.is_empty(), "Волна не вернула новых треков");
        Ok(data)
    }
    pub async fn feedback(&self, track: &Item, event: &str, total: f64) -> Result<()> {
        let mut body = json!({"type":event,"timestamp":stamp()});
        if event != "radioStarted" {
            body["trackId"] = track
                .id
                .parse::<u64>()
                .map(|id| json!(id))
                .unwrap_or_else(|_| json!(track.id))
        } else {
            body["from"] = json!("rotor-user-onyourwave")
        }
        if event == "skip" || event == "trackFinished" {
            body["totalPlayedSeconds"] = json!(total.max(0.))
        }
        let mut b = self.request(&format!("{ROTOR}/feedback"), true);
        if !track.batch.is_empty() {
            b = b.query(&[("batch-id", &track.batch)])
        }
        send(b.json(&body)).await?;
        Ok(())
    }
    pub async fn report(&self, t: &Item, total: f64, end: f64, started: &str) -> Result<()> {
        let now = stamp();
        let mut fields = vec![
            ("track-id", t.id.clone()),
            ("from-cache", "false".into()),
            ("uid", self.uid.clone()),
            ("timestamp", started.into()),
            ("client-now", now),
            (
                "from",
                if t.batch.is_empty() {
                    "collection"
                } else {
                    "rotor-user-onyourwave"
                }
                .into(),
            ),
            ("play-id", uuid::Uuid::new_v4().to_string()),
            ("track-length-seconds", t.seconds().round().to_string()),
            ("total-played-seconds", format!("{total:.3}")),
            ("end-position-seconds", format!("{end:.3}")),
        ];
        if !t.album_id.is_empty() {
            fields.push(("album-id", t.album_id.clone()))
        }
        send(self.request("play-audio", true).form(&fields)).await?;
        Ok(())
    }
    pub async fn change(&self, c: &Change) -> Result<()> {
        let user = format!("users/{}", self.uid);
        let lists = format!("{user}/playlists");
        let v=match c{
   Change::Like(r,like)=>{
    let key=r.kind.key();let op=if *like{"add-multiple"}else{"remove"};
    let id=if r.kind==Kind::Playlist{format!("{}:{}",r.owner,r.id)}else{r.id.clone()};
    self.form(&format!("{user}/likes/{key}s/{op}"),&[(&format!("{key}-ids"),&id)]).await?
   }
   Change::Create(name)=>self.form(&format!("{lists}/create"),&[("title",name),("visibility","private")]).await?,
   Change::Settings(w)=>send(self.request(&format!("{ROTOR}/settings3"),true).json(&json!({"moodEnergy":w.mood,"diversity":w.diversity,"language":w.language,"type":"rotor"}))).await?,
   Change::Delete(r)|Change::Rename(r,_)|Change::Insert(r,_)|Change::Remove(r,_)=>{
    ensure!(r.owner==self.uid,"Редактировать можно только свой плейлист");
    let uri=format!("{lists}/{}",r.id);
    match c{
     Change::Delete(_)=>self.form(&format!("{uri}/delete"),&[]).await?,
     Change::Rename(_,name)=>self.form(&format!("{uri}/name"),&[("value",name)]).await?,
     _=>{
      let (rev,diff)=match c{
       Change::Insert(_,t)=>{
        let playlist=self.get(&uri).await?;
        let track=json!({"id":t.id,"albumId":t.album_id});
        (playlist["revision"].as_u64().unwrap_or(0),json!([{"op":"insert","at":playlist["trackCount"].as_u64().unwrap_or(0),"tracks":[track]}]))
       }
       Change::Remove(_,at)=>(r.revision,json!([{"op":"delete","from":at,"to":at+1}])),
       _=>unreachable!()
      };
      ensure!(rev>0,"Обновите плейлист перед изменением");
      self.form(&format!("{uri}/change"),&[("kind",&r.id),("revision",&rev.to_string()),("diff",&diff.to_string())]).await?
     }
    }
   }
  };
        ensure!(!v.is_null() && v != false, "Сервис не подтвердил изменение");
        Ok(())
    }
}
pub async fn cover(client: Client, uri: &str) -> Option<Vec<u8>> {
    let u = url::Url::parse(uri).ok()?;
    if !u.host_str()?.ends_with(".yandex.net") && !u.host_str()?.ends_with(".yandex.ru") {
        return None;
    }
    let mut resp = client.get(u).send().await.ok()?.error_for_status().ok()?;
    let mut buf = vec![];
    while let Some(chunk) = resp.chunk().await.ok()? {
        if buf.len() + chunk.len() > 1_500_000 {
            return None;
        }
        buf.extend_from_slice(&chunk);
    }
    Some(buf)
}
// Read-only diagnostic. Never print identifiers, names, OAuth material, signed URLs or lyrics.
pub async fn check_service() -> Result<()> {
    let a = restore()
        .await?
        .ok_or_else(|| anyhow!("Вход не выполнен"))?;
    println!("account confirmed, serviceAvailable={}", a.available);
    let l: Library = read(&a.uid, "library");
    let albums = a
        .get(&format!("users/{}/likes/albums?rich=true", a.uid))
        .await?;
    println!(
        "liked albums raw {} parsed {}",
        array(&albums).len(),
        rows(&albums, Kind::Album).len()
    );
    let data = a.search("Deftones", 0, "all").await?.0;
    for k in [Kind::Track, Kind::Album, Kind::Artist, Kind::Playlist] {
        println!(
            "search {} count={}",
            k.key(),
            data.iter().filter(|r| r.kind == k).count()
        );
        if k != Kind::Track
            && let Some(t) = data.iter().find(|t| t.kind == k)
        {
            println!(
                "detail {} count={:?}",
                k.key(),
                answer(a.detail(t.clone(), 0, false).await.map(|d| d.1.len()))
            );
        }
    }
    if let Some(t) = l.lists.iter().find(|t| t.count > 0) {
        println!(
            "user playlist count={:?} expected={}",
            answer(a.detail(t.clone(), 0, false).await.map(|d| d.1.len())),
            t.count
        )
    }
    println!(
        "wave count={:?}",
        answer(a.wave("").await.map(|data| data.len()))
    );
    for t in data
        .iter()
        .filter(|t| t.kind == Kind::Track && !t.unavailable)
        .take(2)
        .chain(l.tracks.iter().filter(|t| !t.unavailable).take(1))
    {
        for attempt in 0..3 {
            match a.stream(&t.id, attempt).await {
                Ok(s) => {
                    let response = a
                        .http
                        .get(&s.url)
                        .header("Range", "bytes=0-1023")
                        .send()
                        .await
                        .map_err(network)?;
                    println!(
                        "stream {}, CDN HTTP {}, content-type {:?}",
                        s.label,
                        response.status(),
                        response.headers().get("content-type")
                    );
                    drop(response);
                    println!(
                        "AVPlayer actual playback (1 = success) {}",
                        native::probe(&s)
                    );
                }
                Err(e) => println!("stream unavailable {e}"),
            }
        }
        println!(
            "lyrics {:?}",
            answer(
                a.lyrics(&t.id)
                    .await
                    .map(|lines| (lines.len(), lines.iter().any(|l| l.0.is_some())))
            )
        );
    }
    Ok(())
}
fn safe_error(e: &yamu::Error) -> String {
    match e {
        yamu::Error::Api { status, .. } => format!("HTTP {status}"),
        yamu::Error::DownloadUnavailable { .. } => "no stream".to_owned(),
        yamu::Error::Http(_) => "network".to_owned(),
        _ => "unknown response".to_owned(),
    }
}
