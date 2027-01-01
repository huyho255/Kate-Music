// Native renderer for the Kate fork of Mochy Music by realidkroo.
use super::{
    android::Player,
    features::{Page::*, KEYS},
    time::time,
};
#[cfg(target_os = "android")]
use android_activity::ndk::{
    hardware_buffer_format::HardwareBufferFormat as Format, native_window::NativeWindow,
};
use fontdue::Font;
use std::collections::HashMap;
pub const ROWS: usize = 6;
const BG: u32 = 0x09090b;
const PANEL: u32 = 0x222227;
const INK: u32 = 0xffffff;
const MUTE: u32 = 0xb8b8c0;
const ACCENT: u32 = 0x8be5e0;
macro_rules! asset {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name))
    };
}
#[derive(Default)]
struct Slide {
    from: Vec<u8>,
    to: Vec<u8>,
    size: (usize, usize),
    page: Option<u8>,
    start: Option<std::time::Instant>,
    forward: bool,
    vertical: bool,
}
pub struct Renderer {
    slide: Slide,
    fonts: [Font; 2],
    glyphs: HashMap<(char, u16, bool), (fontdue::Metrics, Vec<u8>)>,
}
impl Renderer {
    pub fn new() -> Self {
        let font = |bytes: &'static [u8]| Font::from_bytes(bytes, Default::default()).unwrap();
        Self {
            fonts: [
                font(include_bytes!(
                    "../../app/src/main/res/font/inter_medium.ttf"
                )),
                font(include_bytes!("../../app/src/main/res/font/inter_bold.ttf")),
            ],
            glyphs: HashMap::new(),
            slide: Slide::default(),
        }
    }
}
struct Canvas<'a> {
    w: usize,
    h: usize,
    stride: usize,
    data: &'a mut [u8],
    r: &'a mut Renderer,
}
fn blend(px: &mut [u8], rgb: u32, a: u32) {
    if a == 0 {
        return;
    }
    let bytes = rgb.to_be_bytes();
    for k in 0..3 {
        px[k] = ((px[k] as u32 * (255 - a) + bytes[k + 1] as u32 * a) / 255) as u8;
    }
}
impl Canvas<'_> {
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: u32) {
        self.round(x, y, w, h, 0., col)
    }
    fn round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, col: u32) {
        let (width, height) = (self.w as f32, self.h as f32);
        let (x, y, w, h) = (x * width, y * height, w * width, h * height);
        let r = (r * width).min(h / 2.).min(w / 2.);
        let pixel = (col << 8 | 255).to_be_bytes();
        for row in y as usize..((y + h).ceil() as usize).min(self.h) {
            let dy = (r - (row as f32 + 0.5 - y).min(y + h - row as f32 - 0.5)).clamp(0., r);
            let pad = r - (r * r - dy * dy).sqrt();
            let start = ((x + pad) as usize).min(self.w);
            let end = (((x + w - pad) as usize).min(self.w)).max(start);
            let i = row * self.stride;
            for px in self.data[4 * (i + start)..4 * (i + end)].chunks_exact_mut(4) {
                px.copy_from_slice(&pixel);
            }
        }
    }
    fn icon(&mut self, x: f32, y: f32, w: f32, col: u32, mask: &[u8]) {
        let size = (w * self.w as f32).min(0.085 * self.h as f32) as usize;
        let left = (x * self.w as f32) as isize - (size / 2) as isize;
        let top = (y * self.h as f32) as isize - (size / 2) as isize;
        for j in 0..size {
            for i in 0..size {
                let (a, b) = ((left + i as isize) as usize, (top + j as isize) as usize);
                if a >= self.w || b >= self.h {
                    continue;
                }
                let k = (a + b * self.stride) * 4;
                blend(
                    &mut self.data[k..k + 4],
                    col,
                    mask[(j * 72 / size) * 72 + i * 72 / size] as u32,
                );
            }
        }
    }
    fn photo(&mut self, x: f32, y: f32, w: f32, h: f32, mark: bool, hero: bool) {
        self.art(x, y, w, h, mark, hero, None)
    }
    fn art(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        mark: bool,
        hero: bool,
        cover: Option<&[u8]>,
    ) {
        let (src, n): (&[u8], usize) = if mark {
            (asset!("mark"), 128)
        } else {
            (cover.unwrap_or(asset!("portrait")), 512)
        };
        let (x, y, w, h) = (
            (x * self.w as f32) as usize,
            (y * self.h as f32) as usize,
            (w * self.w as f32) as usize,
            (h * self.h as f32) as usize,
        );
        let side = w.max(h).max(1);
        for j in 0..h.min(self.h.saturating_sub(y)) {
            let row = (j + (side - h) / 2) * n / side;
            let opacity = if hero {
                let t = j as f32 / h as f32;
                (255.
                    * (1. - ((t - 0.33) / 0.67).clamp(0., 1.)).powi(2)
                    * (0.55 + (t * 4.).min(0.45))) as u32
            } else {
                255
            };
            for i in 0..w.min(self.w.saturating_sub(x)) {
                if !hero && !mark {
                    let r = w.min(h) as f32 * if w < self.w / 6 { 0.5 } else { 0.065 };
                    let dx = (r - i.min(w - 1 - i) as f32).max(0.);
                    let dy = (r - j.min(h - 1 - j) as f32).max(0.);
                    if dx * dx + dy * dy > r * r {
                        continue;
                    }
                }
                let pos = (row * n + (i + (side - w) / 2) * n / side) * 4;
                let dst = ((j + y) * self.stride + x + i) * 4;
                let c = u32::from_be_bytes([0, src[pos], src[pos + 1], src[pos + 2]]);
                blend(
                    &mut self.data[dst..dst + 4],
                    c,
                    src[pos + 3] as u32 * opacity / 255,
                );
            }
        }
    }
    fn text(&mut self, x: f32, y: f32, size: f32, col: u32, s: &str) {
        self.label(x, y, size, col, s, 0.97, false)
    }
    fn label(&mut self, x: f32, y: f32, size: f32, col: u32, s: &str, right: f32, bold: bool) {
        let size = (size * (self.w as f32).min(self.h as f32 * 0.64)).round() as u16;
        let mut pen = x * self.w as f32;
        for ch in s.chars().take(110) {
            if self.r.glyphs.len() > 1200 {
                self.r.glyphs.clear()
            }
            let font = &self.r.fonts[bold as usize];
            let (m, mask) = self
                .r
                .glyphs
                .entry((ch, size, bold))
                .or_insert_with(|| font.rasterize(ch, size as f32));
            if pen + m.advance_width > right * self.w as f32 {
                break;
            }
            for (j, &a) in mask.iter().enumerate() {
                if a == 0 {
                    continue;
                }
                let px = pen as i32 + m.xmin + (j % m.width) as i32;
                let py =
                    (y * self.h as f32) as i32 - m.ymin - m.height as i32 + (j / m.width) as i32;
                if px < 0 || py < 0 || px >= self.w as i32 || py >= self.h as i32 {
                    continue;
                }
                let k = (py as usize * self.stride + px as usize) * 4;
                blend(&mut self.data[k..k + 4], col, a as u32);
            }
            pen += m.advance_width;
        }
    }
    fn tracks(&mut self, p: &Player, start: usize, home: bool) {
        let b = &p.browser;
        let q = &p.queue;
        let list = if home { &b.local[..] } else { b.items() };
        for (row, (title, path)) in list
            .iter()
            .skip(start)
            .take(if home { 2 } else { ROWS })
            .enumerate()
        {
            let y = if home {
                0.584 + row as f32 * 0.078
            } else {
                0.222 + row as f32 * 0.080
            };
            let active = q.selected.is_some_and(|i| q.tracks[i].1 == *path);
            let (name, artist) = title.split_once("  ·  ").unwrap_or((title, "Kate Music"));
            self.round(
                0.05,
                y,
                0.112,
                0.059,
                0.022,
                [0x3b404d, 0x51374c, 0x233f42][row % 3],
            );
            self.icon(
                0.106,
                y + 0.029,
                0.056,
                if active { ACCENT } else { INK },
                asset!("music_note"),
            );
            self.label(
                0.194,
                y + 0.023,
                0.04,
                if active { ACCENT } else { INK },
                name,
                0.835,
                true,
            );
            self.label(0.194, y + 0.048, 0.033, MUTE, artist, 0.835, false);
            let saved = b.lists[b.list].1.iter().any(|v| v.1 == *path);
            self.icon(
                0.91,
                y + 0.03,
                0.057,
                if saved { ACCENT } else { MUTE },
                if saved {
                    asset!("favorite")
                } else {
                    asset!("add")
                },
            );
        }
    }
    fn screen(&mut self, p: &Player) {
        self.rect(0., 0., 1., 1., BG);
        let aspect = self.w as f32 / self.h as f32;
        let b = &p.browser;
        let q = &p.queue;
        let (title, artist) = q
            .selected
            .and_then(|i| q.tracks.get(i))
            .map(|t| t.0.split_once("  ·  ").unwrap_or((&t.0, "Kate Music")))
            .unwrap_or(("Kate Music", "Choose a song"));
        let play: &[u8] = if p.playing {
            asset!("pause")
        } else {
            asset!("play")
        };
        let ratio = (p.progress as f32 / p.duration.max(1) as f32).clamp(0., 1.);
        if p.expanded {
            let side = 0.82f32.min(0.43 / aspect);
            self.art(
                (1. - side) / 2.,
                0.113,
                side,
                side * aspect,
                false,
                false,
                p.cover.as_deref(),
            );
            self.icon(0.09, 0.07, 0.054, INK, asset!("arrow_back"));
            self.label(0.379, 0.077, 0.037, INK, "Now playing", 0.95, true);
            self.label(0.065, 0.602, 0.066, INK, title, 0.94, true);
            self.label(
                0.065,
                0.64,
                0.042,
                MUTE,
                if p.status.is_empty() {
                    artist
                } else {
                    &p.status
                },
                0.94,
                false,
            );
            self.rect(0.06, 0.701, 0.88, 0.005, PANEL);
            self.rect(0.06, 0.701, 0.88 * ratio, 0.005, INK);
            self.round(0.046 + 0.88 * ratio, 0.696, 0.028, 0.015, 0.014, INK);
            self.text(0.06, 0.746, 0.033, MUTE, &time(p.progress.into()));
            self.text(0.83, 0.746, 0.033, MUTE, &time(p.duration.into()));
            self.round(0.405, 0.779, 0.19, 0.095, 0.095, INK);
            for (i, mask) in [
                asset!("shuffle").as_slice(),
                asset!("skip_previous"),
                play,
                asset!("skip_next"),
                asset!("repeat"),
            ]
            .iter()
            .enumerate()
            {
                self.icon(
                    0.1 + i as f32 * 0.2,
                    0.826,
                    if i == 0 || i == 4 { 0.052 } else { 0.081 },
                    match i {
                        2 => BG,
                        0 if q.shuffle => ACCENT,
                        4 if q.repeat => ACCENT,
                        _ => INK,
                    },
                    mask,
                );
            }
            self.text(0.17, 0.936, 0.041, INK, "Lyrics");
            self.text(0.65, 0.936, 0.041, INK, "Equalizer");
            return;
        }
        if p.home {
            let song = b.local.get(p.hero);
            let current = q.selected.and_then(|idx| q.tracks.get(idx));
            if current.is_some() && p.cover.is_some() {
                self.art(0., 0., 1., 0.60, false, true, p.cover.as_deref());
            } else {
                for j in 0..(self.h as f32 * 0.60) as usize {
                    let shade = (15. * (1. - j as f32 / (self.h as f32 * 0.6))) as u32;
                    self.rect(
                        0.,
                        j as f32 / self.h as f32,
                        1.,
                        1.1 / self.h as f32,
                        BG + 0x010101 * shade,
                    );
                }
            }
            self.photo(0.053, 0.055, 0.091, 0.091 * aspect, true, false);
            self.round(0.84, 0.055, 0.094, 0.094 * aspect, 0.047, 0x37373c);
            self.icon(0.887, 0.055 + 0.047 * aspect, 0.058, MUTE, asset!("person"));
            if let Some(track) = current.or(song) {
                let (name, artist) = track
                    .0
                    .split_once("  ·  ")
                    .unwrap_or((&track.0, "Kate Music"));
                self.label(0.056, 0.332, 0.04, INK, artist, 0.943, true);
                self.label(0.056, 0.38, 0.064, INK, name, 0.943, true);
                let active = current.is_some() && p.playing;
                self.round(0.056, 0.405, 0.278, 0.054, 0.065, INK);
                self.icon(
                    0.113,
                    0.432,
                    0.035,
                    BG,
                    if active {
                        asset!("pause")
                    } else {
                        asset!("play")
                    },
                );
                self.label(
                    0.155,
                    0.440,
                    0.039,
                    BG,
                    if active { "Pause" } else { "Play" },
                    0.33,
                    true,
                );
            } else {
                self.label(0.056, 0.366, 0.04, MUTE, "Nothing here yet", 0.95, true);
                self.label(
                    0.056,
                    0.415,
                    0.061,
                    INK,
                    "Play something and it",
                    0.96,
                    true,
                );
                self.label(0.056, 0.453, 0.061, INK, "shows up here", 0.96, true);
            }
            self.label(0.052, 0.551, 0.059, INK, "Quick picks", 0.79, true);
            self.icon(0.904, 0.54, 0.056, INK, asset!("arrow_forward"));
            if b.local.is_empty() {
                for (i, (name, desc, icon)) in [
                    (
                        "On device",
                        "Scan music on this phone",
                        asset!("music_note"),
                    ),
                    (
                        "Playlists",
                        "Favorites and saved songs",
                        asset!("library_fill"),
                    ),
                ]
                .iter()
                .enumerate()
                {
                    let y = 0.578 + i as f32 * 0.079;
                    self.round(0.045, y, 0.91, 0.07, 0.036, PANEL);
                    self.icon(
                        0.125,
                        y + 0.035,
                        0.057,
                        if i == 0 { ACCENT } else { 0xf4bfde },
                        *icon,
                    );
                    self.label(0.206, y + 0.03, 0.04, INK, name, 0.9, true);
                    self.text(0.206, y + 0.055, 0.031, MUTE, desc);
                }
            } else {
                self.tracks(p, 0, true)
            }
        } else {
            self.photo(0.048, 0.047, 0.096, 0.096 * aspect, true, false);
            self.label(
                0.18,
                0.094,
                0.067,
                INK,
                match b.page {
                    Local => "On device",
                    Online => "Search",
                    Lists => "Playlists",
                    Lyrics => "Lyrics",
                    Eq => "Equalizer",
                    Settings => "Settings",
                },
                0.965,
                true,
            );
            self.round(0.037, 0.136, 0.926, 0.067, 0.06, PANEL);
            self.content(p);
        }
        if q.selected.is_some() {
            self.round(0.035, 0.779, 0.93, 0.087, 0.044, 0x28282e);
            let side = 0.107f32.min(0.061 / aspect);
            self.art(
                0.065,
                0.822 - side * aspect / 2.,
                side,
                side * aspect,
                false,
                false,
                p.cover.as_deref(),
            );
            self.label(0.207, 0.816, 0.039, INK, title, 0.686, true);
            self.label(
                0.207,
                0.842,
                0.032,
                MUTE,
                if !p.status.is_empty() {
                    &p.status
                } else {
                    artist
                },
                0.69,
                false,
            );
            self.icon(0.772, 0.821, 0.048, INK, play);
            self.icon(0.899, 0.821, 0.062, INK, asset!("skip_next"));
            self.rect(0.086, 0.862, 0.828 * ratio, 0.003, ACCENT);
        }
        let selected = if p.home {
            0
        } else {
            match b.page {
                Online => 1,
                Lists | Local => 2,
                _ => 3,
            }
        };
        let navh = 0.16 * aspect.min(0.52);
        self.round(0.06, 0.918 - navh / 2., 0.88, navh, 0.1, 0x323237);
        for (i, (idle, active)) in [
            (asset!("home"), asset!("home_filled")),
            (asset!("search"), asset!("search")),
            (asset!("lib"), asset!("lib_fill")),
            (asset!("nav_mochy_outline"), asset!("nav_mochy_filled")),
        ]
        .iter()
        .enumerate()
        {
            let x = 0.18 + i as f32 * 0.213;
            if selected == i {
                self.round(
                    x - 0.102,
                    0.918 - navh * 0.42,
                    0.204,
                    navh * 0.84,
                    0.095,
                    0x545459,
                )
            }
            self.icon(
                x,
                0.918,
                0.059,
                if selected == i { INK } else { MUTE },
                if selected == i { *active } else { *idle },
            );
        }
        self.text(
            0.078,
            0.977,
            0.022,
            MUTE,
            "Based on Mochy Music by realidkroo · github.com/realidkroo/mochy-music",
        );
    }
    fn content(&mut self, p: &Player) {
        let c = self;
        let b = &p.browser;
        if let Some(s) = &b.edit {
            c.text(
                0.05,
                0.179,
                0.042,
                ACCENT,
                &format!(
                    "{} |",
                    s.chars()
                        .rev()
                        .take(32)
                        .collect::<String>()
                        .chars()
                        .rev()
                        .collect::<String>()
                ),
            );
            for (i, row) in KEYS.iter().enumerate() {
                for (j, key) in row.chars().enumerate() {
                    c.text(
                        0.035 + j as f32 * 0.1,
                        0.296 + i as f32 * 0.12,
                        0.05,
                        INK,
                        &key.to_string(),
                    );
                }
            }
            c.text(0.055, 0.741, 0.04, MUTE, "Cancel");
            c.text(0.44, 0.741, 0.04, INK, "Space");
            c.text(
                0.78,
                0.741,
                0.04,
                ACCENT,
                if b.page == Lists { "Create" } else { "Search" },
            );
        } else {
            let mut len = b.items().len();
            let mut start = b.offset;
            let (name, _) = &b.lists[b.list];
            match b.page {
                Settings => {
                    c.icon(0.12, 0.17, 0.064, INK, asset!("person"));
                    c.label(0.197, 0.18, 0.046, INK, "Kate Music", 0.76, true);
                    c.round(0.765, 0.15, 0.13, 0.036, 0.04, 0xffdb89);
                    c.label(0.8, 0.176, 0.034, BG, "VIP", 0.92, true);
                    for (i, (name, icon)) in [
                        ("Equalizer", asset!("equalizer")),
                        ("Lyrics", asset!("lyrics")),
                        ("On device", asset!("music_note")),
                        ("Playlists", asset!("library_fill")),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let y = 0.265 + i as f32 * 0.087;
                        c.round(0.04, y - 0.041, 0.92, 0.079, 0.043, PANEL);
                        c.icon(0.13, y, 0.064, INK, *icon);
                        c.label(0.217, y + 0.01, 0.045, INK, name, 0.8, true);
                        c.icon(0.882, y, 0.046, MUTE, asset!("arrow_forward"));
                    }
                    return;
                }
                Local | Online | Lists => {
                    match b.page {
                        Lists => {
                            c.text(
                                0.045,
                                0.179,
                                0.038,
                                ACCENT,
                                &format!("{}  ›", name.chars().take(16).collect::<String>()),
                            );
                            c.text(0.55, 0.179, 0.038, INK, "+ New");
                            c.text(
                                0.79,
                                0.179,
                                0.034,
                                MUTE,
                                if b.delete { "Sure?" } else { "Delete" },
                            );
                        }
                        Online => c.text(0.055, 0.179, 0.042, ACCENT, "Search music on Audius"),
                        _ => c.text(0.075, 0.179, 0.042, INK, "Scan device"),
                    }
                    if len == 0 {
                        c.text(
                            0.055,
                            0.34,
                            0.038,
                            MUTE,
                            match b.page {
                                Lists => "Tap + on a song to add it here",
                                Online => "Tap Search to find a song",
                                _ => "Tap Scan to load your music",
                            },
                        );
                    }
                    c.tracks(p, start, false);
                }
                Lyrics => {
                    c.text(0.05, 0.179, 0.04, ACCENT, "Find lyrics on LRCLIB");
                    start = b.start(p.progress);
                    len = b.lines.len();
                    for (i, (_, line)) in b.lines.iter().skip(start).take(ROWS).enumerate() {
                        let y = 0.22 + i as f32 * 0.48 / ROWS as f32;
                        let color = if b.active(p.progress) == Some(start + i) {
                            ACCENT
                        } else {
                            INK
                        };
                        if line.chars().count() > 41 {
                            c.text(
                                0.045,
                                y + 0.023,
                                0.031,
                                color,
                                &line.chars().take(48).collect::<String>(),
                            );
                            c.text(
                                0.045,
                                y + 0.046,
                                0.031,
                                color,
                                &line.chars().skip(48).collect::<String>(),
                            );
                        } else {
                            c.text(0.045, y + 0.036, 0.038, color, line)
                        }
                    }
                }
                Eq => {
                    c.text(
                        0.05,
                        0.179,
                        0.04,
                        ACCENT,
                        if p.eq.enabled {
                            "Equalizer   ON"
                        } else {
                            "Equalizer   OFF"
                        },
                    );
                    c.text(0.78, 0.179, 0.04, INK, "Reset");
                    len = p.eq.bands.len();
                    if !p.eq.ready() {
                        c.text(
                            0.05,
                            0.34,
                            0.038,
                            MUTE,
                            if p.playing {
                                "EQ unavailable on this device"
                            } else {
                                "Start playback to connect EQ"
                            },
                        )
                    } else {
                        let [lo, hi] = p.eq.range;
                        for (i, (hz, gain)) in p.eq.bands.iter().skip(start).take(ROWS).enumerate()
                        {
                            let y = 0.22 + (i as f32 + 0.5) * 0.48 / ROWS as f32;
                            c.text(0.04, y + 0.009, 0.032, INK, &format!("{hz} Hz"));
                            let fraction =
                                (*gain as f32 - lo as f32) / (hi as f32 - lo as f32).max(1.);
                            c.rect(0.26, y, 0.5, 0.004, MUTE);
                            c.rect(0.25 + 0.5 * fraction, y - 0.009, 0.02, 0.022, ACCENT);
                            c.text(
                                0.8,
                                y + 0.009,
                                0.032,
                                INK,
                                &format!("{:+.1} dB", *gain as f32 / 100.),
                            );
                        }
                    }
                }
            }
            if matches!(b.page, Lists | Local) {
                c.label(
                    0.052,
                    0.115,
                    0.029,
                    MUTE,
                    if b.page == Lists {
                        "On device  ›"
                    } else {
                        "Playlists  ›"
                    },
                    0.65,
                    false,
                );
            }
            c.text(0.04, 0.741, 0.038, MUTE, "< Back");
            c.text(0.82, 0.741, 0.038, MUTE, "More >");
            let info = if !b.message.is_empty() {
                b.message.clone()
            } else if b.page == Lyrics {
                "Sync".into()
            } else {
                format!(
                    "{}/{}   {}",
                    1 + start / ROWS,
                    len.div_ceil(ROWS).max(1),
                    if matches!(b.page, Local | Online) {
                        name
                    } else {
                        ""
                    }
                )
            };
            c.text(
                0.235,
                0.741,
                0.031,
                INK,
                &info.chars().take(31).collect::<String>(),
            );
        }
    }
}
impl Renderer {
    pub fn animating(&self) -> bool {
        self.slide.start.is_some()
    }
    // Rasterize each destination once. A transition just copies strips of the two cached pages.
    fn update(&mut self, w: usize, h: usize, p: &Player) {
        let page = if p.expanded {
            7
        } else if p.home {
            0
        } else {
            1 + p.browser.page as u8
        };
        if self.slide.size != (w, h) {
            self.slide = Slide {
                size: (w, h),
                ..Default::default()
            }
        }
        if let Some(old) = self.slide.page.filter(|&old| old != page) {
            std::mem::swap(&mut self.slide.from, &mut self.slide.to);
            self.slide.forward = page > old;
            self.slide.vertical = page == 7 || old == 7;
            self.slide.start = Some(std::time::Instant::now());
        }
        self.slide.page = Some(page);
        let mut pixels = std::mem::take(&mut self.slide.to);
        pixels.resize(w * h * 4, 255);
        Canvas {
            w,
            h,
            stride: w,
            r: self,
            data: &mut pixels,
        }
        .screen(p);
        self.slide.to = pixels;
    }
    fn present(&mut self, dst: &mut [u8], stride: usize) {
        let s = &mut self.slide;
        let (w, h) = s.size;
        let t = s
            .start
            .map_or(1., |at| (at.elapsed().as_secs_f32() / 0.22).min(1.));
        if t >= 1. {
            s.start = None
        }
        let left = (1. - t).powi(3);
        let cut = (w as f32 * left).round() as usize;
        let height = (h as f32 * left).round() as usize;
        for y in 0..h {
            let row = &mut dst[y * stride * 4..y * stride * 4 + w * 4];
            let i = y * w * 4;
            if t >= 1. || (!s.vertical && y >= h * 77 / 100) {
                row.copy_from_slice(&s.to[i..i + w * 4]);
            } else if s.vertical {
                let (src, offset) = if s.forward {
                    if y < height {
                        (&s.from, y)
                    } else {
                        (&s.to, y - height)
                    }
                } else if y < h - height {
                    (&s.to, y)
                } else {
                    (&s.from, y - (h - height))
                };
                row.copy_from_slice(&src[offset * w * 4..(offset + 1) * w * 4]);
            } else {
                let (a, b, n) = if s.forward {
                    (&s.from, &s.to, cut)
                } else {
                    (&s.to, &s.from, w - cut)
                };
                row[..n * 4].copy_from_slice(&a[i + (w - n) * 4..i + w * 4]);
                row[n * 4..].copy_from_slice(&b[i..i + (w - n) * 4]);
            }
        }
    }
}
#[cfg(target_os = "android")]
pub fn draw(window: &NativeWindow, r: &mut Renderer, p: &Player, update: bool) {
    if !matches!(
        window.format(),
        Format::R8G8B8A8_UNORM | Format::R8G8B8X8_UNORM
    ) {
        let _ = window.set_buffers_geometry(0, 0, Some(Format::R8G8B8A8_UNORM));
    }
    let Ok(mut buf) = window.lock(None) else {
        return;
    };
    if !matches!(
        buf.format(),
        Format::R8G8B8A8_UNORM | Format::R8G8B8X8_UNORM
    ) {
        return;
    }
    let (w, h, stride) = (buf.width(), buf.height(), buf.stride());
    let Some(bytes) = buf.bytes() else { return };
    if update || r.slide.size != (w, h) {
        r.update(w, h, p)
    }
    bytes.fill(std::mem::MaybeUninit::new(255));
    // SAFETY: the buffer is initialized and exclusively locked while presenting.
    let data = unsafe { std::slice::from_raw_parts_mut(bytes.as_mut_ptr().cast(), bytes.len()) };
    r.present(data, stride);
}

#[cfg(all(test, not(target_os = "android")))]
#[test]
fn render_all_pages() {
    let mut r = Renderer::new();
    let mut p = Player::default();
    p.browser = super::features::Browser::open(None);
    let (w, h) = (432, 936);
    let mut data = vec![0; w * h * 4];
    for idx in 0usize..9 {
        assert!(!p.browser.busy());
        p.home = idx == 0;
        p.expanded = idx == 1;
        p.browser
            .switch([Local, Online, Lists, Lyrics, Eq, Settings][idx.saturating_sub(2).min(5)]);
        if idx == 8 {
            p.browser.switch(Online);
            p.browser.edit = Some("Kate".into())
        }
        data.fill(0);
        r.update(w, h, &p);
        r.present(&mut data, w);
        if r.animating() {
            r.slide.start = None;
            r.present(&mut data, w);
        }
        assert_eq!(data, r.slide.to);
        assert!(data.chunks_exact(4).all(|p| p[3] == 255));
        if let Ok(dir) = std::env::var("KATE_PREVIEW") {
            std::fs::write(format!("{dir}/{idx}.rgba"), &data).unwrap();
        }
    }
}
