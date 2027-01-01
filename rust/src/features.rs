use serde_json::Value;
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    time::Duration,
};
// Map the slider travel to the device range in millibels.
pub fn gain_at(x: f32, [lo, hi]: [i16; 2]) -> i16 {
    let fraction = ((x - 0.26) / 0.5).clamp(0., 1.);
    (lo as f32 + fraction * (hi as f32 - lo as f32)).round() as i16
}
pub type Track = (String, String);
pub type Lines = Vec<(i32, String)>;
pub const KEYS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm .<"];
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Page {
    #[default]
    Local,
    Online,
    Lists,
    Lyrics,
    Eq,
    Settings,
}
use Page::*;
pub const PAGES: [Page; 4] = [Local, Online, Lists, Settings];
#[derive(Default)]
pub struct Browser {
    pub page: Page,
    pub local: Vec<Track>,
    pub online: Vec<Track>,
    pub lists: Vec<(String, Vec<Track>)>,
    pub list: usize,
    pub offset: usize,
    pub edit: Option<String>,
    pub message: String,
    pub lines: Lines,
    pub follow: bool,
    pub dir: Option<PathBuf>,
    pending: Option<Receiver<Result<Value, String>>>,
    pub delete: bool,
}
fn get(url: &str) -> Result<Value, String> {
    let mut response = ureq::get(url)
        .header(
            "User-Agent",
            "KateMusic/0.1 (https://github.com/huyho255/Kate-Music)",
        )
        .config()
        .timeout_global(Some(Duration::from_secs(12)))
        .build()
        .call()
        .map_err(|_| "Network error. Try again.")?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(4_000_000)
        .read_to_vec()
        .map_err(|_| "Response unavailable")?;
    serde_json::from_slice(&bytes).map_err(|_| "Invalid response".into())
}
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
fn tracks(data: &Value) -> Vec<Track> {
    data["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            if t["is_stream_gated"] == true || t["is_streamable"] == false {
                return None;
            }
            let id = t["id"].as_str()?;
            if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return None;
            }
            Some((
                format!(
                    "{}  ·  {}",
                    t["title"].as_str()?,
                    t["user"]["name"].as_str()?
                ),
                format!("https://api.audius.co/v1/tracks/{id}/stream?app_name=KateMusic"),
            ))
        })
        .collect()
}
fn lrc(text: &str) -> Lines {
    let mut lines = vec![];
    for line in text.lines() {
        let mut rest = line.trim();
        let mut times = vec![];
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|s| s.split_once(']')) {
            rest = after;
            if let Some((m, s)) = tag.split_once(':') {
                if let (Ok(m), Ok(s)) = (m.parse::<u32>(), s.parse::<f64>()) {
                    if m < 35000 && (0.0..60.0).contains(&s) {
                        times.push(m as i32 * 60000 + (s * 1000.).round() as i32)
                    }
                }
            }
        }
        for t in times {
            lines.push((t, rest.trim().to_owned()))
        }
    }
    lines.sort_by_key(|v| v.0);
    lines
}
fn lyrics(data: &Value) -> Lines {
    let Some(results) = data.as_array() else {
        return vec![];
    };
    for r in results {
        if let Some(s) = r["syncedLyrics"].as_str() {
            let lines = lrc(s);
            if !lines.is_empty() {
                return lines;
            }
        }
    }
    results
        .iter()
        .find_map(|r| r["plainLyrics"].as_str())
        .unwrap_or("")
        .lines()
        .map(|s| (-1, s.to_owned()))
        .collect()
}
impl Browser {
    pub fn open(dir: Option<PathBuf>) -> Self {
        let mut b = Self {
            dir,
            ..Default::default()
        };
        b.lists = b
            .dir
            .as_ref()
            .and_then(|d| std::fs::read(d.join("lists.json")).ok())
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        if b.lists.is_empty() {
            b.lists.push(("Favorites".into(), vec![]))
        }
        b
    }
    pub fn save(&mut self) {
        let result = (|| -> std::io::Result<()> {
            let d = self.dir.as_ref().ok_or(std::io::ErrorKind::NotFound)?;
            std::fs::create_dir_all(d)?;
            let temp = d.join("lists.tmp");
            std::fs::write(&temp, serde_json::to_vec(&self.lists)?)?;
            std::fs::rename(temp, d.join("lists.json"))
        })();
        if result.is_err() {
            self.message = "Cannot save playlist".into()
        }
    }
    pub fn items(&self) -> &[Track] {
        match self.page {
            Local => &self.local,
            Online => &self.online,
            Lists => &self.lists[self.list].1,
            _ => &[],
        }
    }
    pub fn switch(&mut self, page: Page) {
        self.page = page;
        self.edit = None;
        self.pending = None;
        self.offset = 0;
        self.delete = false;
        self.message.clear();
        self.follow = true;
    }
    pub fn request(&mut self, query: &str) {
        let q = encode(query.trim());
        let url = if self.page == Lyrics {
            format!("https://lrclib.net/api/search?q={q}")
        } else {
            format!("https://api.audius.co/v1/tracks/search?query={q}&limit=48&app_name=KateMusic")
        };
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.message = "Searching…".into();
        std::thread::spawn(move || {
            let _ = tx.send(get(&url));
        });
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return false,
            _ => Err("Search failed".into()),
        };
        self.pending = None;
        self.offset = 0;
        let count = match result {
            Err(msg) => {
                self.message = msg;
                return true;
            }
            Ok(data) if self.page == Online => {
                self.online = tracks(&data);
                self.online.len()
            }
            Ok(data) => {
                self.lines = lyrics(&data);
                self.follow = true;
                self.lines.len()
            }
        };
        self.message = if count == 0 {
            "No matches".into()
        } else {
            String::new()
        };
        true
    }
    pub fn key(&mut self, x: f32, y: f32) {
        let Some(mut s) = self.edit.take() else {
            return;
        };
        if y >= 0.55 {
            if x < 0.33 {
                return;
            }
            if x < 0.66 {
                s.push(' ')
            } else if !s.trim().is_empty() {
                if self.page == Lists {
                    self.lists.push((s.trim().into(), vec![]));
                    self.list = self.lists.len() - 1;
                    self.offset = 0;
                    self.save();
                } else {
                    self.request(&s)
                }
                return;
            }
        } else if y >= 0.22 {
            if let Some(ch) = KEYS
                .get(((y - 0.22) / 0.0825) as usize)
                .and_then(|row| row.chars().nth((x * 10.) as usize))
            {
                if ch == '<' {
                    s.pop();
                } else if s.len() < 90 {
                    s.push(ch)
                }
            }
        }
        self.edit = Some(s);
    }
    pub fn active(&self, ms: i32) -> Option<usize> {
        if self.lines.first()?.0 < 0 {
            return None;
        }
        self.lines.partition_point(|(t, _)| *t <= ms).checked_sub(1)
    }
    pub fn start(&self, ms: i32) -> usize {
        if self.follow {
            self.active(ms).unwrap_or(0).saturating_sub(2)
        } else {
            self.offset
        }
    }
    pub fn toggle(&mut self, track: Track) {
        let (name, list) = &mut self.lists[self.list];
        if let Some(i) = list.iter().position(|v| v.1 == track.1) {
            list.remove(i);
            self.message = format!("Removed from {name}")
        } else {
            list.push(track);
            self.message = format!("Saved to {name}")
        }
        self.save()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eq_gain_limits() {
        let limits = [-1500, 1500];
        assert_eq!(gain_at(0., limits), -1500);
        assert_eq!(gain_at(0.51, limits), 0);
        assert_eq!(gain_at(0.9, limits), 1500);
        assert_eq!(gain_at(0.51, [-600, 1200]), 300);
    }
    #[test]
    fn synced() {
        let mut b = Browser::default();
        b.lines = lrc("[ar:Test]\n[01:00.01][00:01.234]A\n[00:03]B");
        assert_eq!(b.active(1233), None);
        assert_eq!(b.active(1234), Some(0));
        assert_eq!(b.active(60010), Some(2));
        assert_eq!(b.lines[1].1, "B");
    }
    #[test]
    fn plain() {
        assert_eq!(
            lyrics(&serde_json::json!([{"plainLyrics":"a\nb"}]))[1],
            (-1, "b".into())
        )
    }
    #[test]
    fn catalog() {
        assert_eq!(encode("a &"), "a%20%26");
        let r = tracks(
            &serde_json::json!({"data":[{"id":"X1","title":"One","user":{"name":"DJ"}},{"id":"xx","is_stream_gated":true,"title":"Two","user":{"name":"DJ"}}]}),
        );
        assert_eq!(r.len(), 1);
        assert!(r[0].1.contains("/X1/stream"))
    }
    #[test]
    fn persist() {
        let dir = std::env::temp_dir().join(format!("kate-test-{}", std::process::id()));
        let mut b = Browser::open(Some(dir.clone()));
        let t = ("Song".into(), "content://media/2".into());
        b.toggle(t.clone());
        let mut b = Browser::open(Some(dir.clone()));
        assert_eq!(b.lists[0].1.len(), 1);
        b.toggle(t);
        assert!(b.lists[0].1.is_empty());
        std::fs::remove_file(dir.join("lists.json")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}

#[cfg(test)]
mod behavior {
    use super::*;

    #[test]
    fn playlist_editor_and_switch() {
        let mut b = Browser::open(None);
        b.switch(Lists);
        b.edit = Some("Drive".into());
        b.key(0.9, 0.59);
        assert_eq!(b.lists[b.list].0, "Drive");
        b.switch(Online);
        b.online
            .push(("Demo".into(), "https://example.org/a.mp3".into()));
        b.toggle(b.items()[0].clone());
        b.switch(Lists);
        assert_eq!(b.items()[0].0, "Demo");
        assert!(b.lists[0].1.is_empty());
    }
    #[test]
    fn delayed_search_cannot_replace_new_page() {
        let mut b = Browser::open(None);
        b.switch(Online);
        let (tx, rx) = mpsc::channel();
        b.pending = Some(rx);
        tx.send(Ok(serde_json::json!({"data":[]}))).unwrap();
        b.switch(Lyrics);
        assert!(!b.poll());
        assert!(b.message.is_empty());
    }

    #[test]
    #[ignore = "requires downloaded Audius and LRCLIB JSON files"]
    fn service_samples() {
        let load = |name| {
            serde_json::from_slice(&std::fs::read(std::env::var(name).unwrap()).unwrap()).unwrap()
        };
        let songs = tracks(&load("AUDIUS_SAMPLE"));
        let words = lyrics(&load("LYRICS_SAMPLE"));
        assert!(!songs.is_empty());
        assert!(words.iter().any(|(ms, _)| *ms > 0));
        println!("{} tracks, {} timed lines", songs.len(), words.len());
    }
}
