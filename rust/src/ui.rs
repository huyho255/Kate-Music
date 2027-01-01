use super::{android::Player, time::time};
use android_activity::ndk::{
    hardware_buffer_format::HardwareBufferFormat as Format, native_window::NativeWindow,
};
use fontdue::Font;

pub const ROWS: usize = 6;
const BG: u32 = 0x11131c;
const PANEL: u32 = 0x212531;
const INK: u32 = 0xf6f5ff;
const MUTE: u32 = 0xa7adc3;
const LIME: u32 = 0xcafa80;
struct Canvas<'a> {
    w: usize,
    h: usize,
    stride: usize,
    data: &'a mut [u8],
    font: &'a Font,
}
impl Canvas<'_> {
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: u32) {
        let pixel = (rgb << 8 | 255).to_be_bytes();
        for row in (y * self.h as f32) as usize..(((y + h) * self.h as f32) as usize).min(self.h) {
            let start = row * self.stride + (x * self.w as f32) as usize;
            let end = row * self.stride + (((x + w) * self.w as f32) as usize).min(self.w);
            for px in self.data[start * 4..end * 4].chunks_exact_mut(4) {
                px.copy_from_slice(&pixel)
            }
        }
    }
    fn text(&mut self, x: f32, y: f32, size: f32, rgb: u32, s: &str) {
        let size = size * (self.w as f32).min(self.h as f32 * 0.56);
        let mut pen = x * self.w as f32;
        let color = rgb.to_be_bytes();
        for c in s.chars().take(110) {
            let (m, mask) = self.font.rasterize(c, size);
            if pen + m.advance_width > 0.98 * self.w as f32 {
                break;
            }
            for (j, a) in mask.into_iter().enumerate() {
                let px = pen as i32 + m.xmin + (j % m.width) as i32;
                let py =
                    (y * self.h as f32) as i32 - m.ymin - m.height as i32 + (j / m.width) as i32;
                if px < 0 || py < 0 || px >= self.w as i32 || py >= self.h as i32 {
                    continue;
                }
                let index = (py as usize * self.stride + px as usize) * 4;
                for k in 0..3 {
                    let old = self.data[index + k] as u32;
                    self.data[index + k] =
                        ((old * (255 - a as u32) + color[k + 1] as u32 * a as u32) / 255) as u8;
                }
            }
            pen += m.advance_width;
        }
    }
}
pub fn draw(window: &NativeWindow, font: &Font, p: &Player) {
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
    bytes.fill(std::mem::MaybeUninit::new(255));
    // SAFETY: every byte is initialized above and the window stays locked throughout drawing.
    let data = unsafe { std::slice::from_raw_parts_mut(bytes.as_mut_ptr().cast(), bytes.len()) };
    let mut c = Canvas {
        w,
        h,
        stride,
        data,
        font,
    };
    c.rect(0., 0., 1., 1., BG);
    use super::features::{Page::*, KEYS, PAGES};
    let b = &p.browser;
    let q = &p.queue;
    for (i, label) in ["Local", "Online", "Lists", "Lyrics", "EQ"]
        .iter()
        .enumerate()
    {
        let x = i as f32 * 0.2;
        let selected = PAGES[i] == b.page;
        if selected {
            c.rect(x + 0.01, 0.119, 0.18, 0.004, LIME)
        }
        c.text(
            x + 0.10 - label.len() as f32 * 0.010,
            0.098,
            0.039,
            if selected { LIME } else { INK },
            label,
        );
    }
    c.rect(0.025, 0.143, 0.95, 0.068, PANEL);
    if let Some(s) = &b.edit {
        c.text(
            0.05,
            0.186,
            0.042,
            LIME,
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
                    0.273 + i as f32 * 0.0825,
                    0.05,
                    INK,
                    &key.to_string(),
                );
            }
        }
        c.text(0.055, 0.60, 0.04, MUTE, "Cancel");
        c.text(0.44, 0.60, 0.04, INK, "Space");
        c.text(
            0.78,
            0.60,
            0.04,
            LIME,
            if b.page == Lists { "Create" } else { "Search" },
        );
    } else {
        let mut len = b.items().len();
        let mut start = b.offset;
        let (name, saved) = &b.lists[b.list];
        match b.page {
            Local | Online | Lists => {
                match b.page {
                    Lists => {
                        c.text(
                            0.045,
                            0.186,
                            0.038,
                            LIME,
                            &format!("> {}", name.chars().take(16).collect::<String>()),
                        );
                        c.text(0.55, 0.186, 0.038, INK, "+ New");
                        c.text(
                            0.79,
                            0.186,
                            0.034,
                            MUTE,
                            if b.delete { "Sure?" } else { "Delete" },
                        );
                    }
                    Online => c.text(0.055, 0.186, 0.042, LIME, "Search music on Audius"),
                    _ => c.text(0.055, 0.186, 0.042, LIME, "Scan device"),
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
                for (row, (title, path)) in b.items().iter().skip(start).take(ROWS).enumerate() {
                    let y = 0.22 + row as f32 * 0.33 / ROWS as f32;
                    let active = q.selected.is_some_and(|i| q.tracks[i].1 == *path);
                    c.text(
                        0.05,
                        y + 0.036,
                        0.038,
                        if active { LIME } else { INK },
                        &title.chars().take(34).collect::<String>(),
                    );
                    c.rect(0.84, y, 0.16, 0.33 / ROWS as f32, BG);
                    let included = saved.iter().any(|v| v.1 == *path);
                    c.text(
                        0.90,
                        y + 0.04,
                        0.055,
                        LIME,
                        if included { "−" } else { "+" },
                    );
                }
            }
            Lyrics => {
                c.text(0.05, 0.186, 0.04, LIME, "Find lyrics on LRCLIB");
                start = b.start(p.progress);
                len = b.lines.len();
                for (i, (_, line)) in b.lines.iter().skip(start).take(ROWS).enumerate() {
                    let y = 0.22 + i as f32 * 0.33 / ROWS as f32;
                    let color = if b.active(p.progress) == Some(start + i) {
                        LIME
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
                    0.186,
                    0.04,
                    LIME,
                    if p.eq.enabled {
                        "Equalizer   ON"
                    } else {
                        "Equalizer   OFF"
                    },
                );
                c.text(0.78, 0.186, 0.04, INK, "Reset");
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
                    for (i, (hz, gain)) in p.eq.bands.iter().skip(start).take(ROWS).enumerate() {
                        let y = 0.22 + (i as f32 + 0.5) * 0.33 / ROWS as f32;
                        c.text(0.04, y + 0.009, 0.032, INK, &format!("{hz} Hz"));
                        let fraction = (*gain as f32 - lo as f32) / (hi as f32 - lo as f32).max(1.);
                        c.rect(0.26, y, 0.5, 0.004, MUTE);
                        c.rect(0.25 + 0.5 * fraction, y - 0.009, 0.02, 0.022, LIME);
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
        c.text(0.04, 0.60, 0.038, MUTE, "< Back");
        c.text(0.82, 0.60, 0.038, MUTE, "More >");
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
            0.60,
            0.031,
            INK,
            &info.chars().take(31).collect::<String>(),
        );
    }
    c.rect(0., 0.63, 1., 0.37, PANEL);
    c.text(
        0.06,
        0.687,
        0.048,
        INK,
        if !p.status.is_empty() {
            &p.status
        } else {
            q.selected.map_or("Kate", |i| q.tracks[i].0.as_str())
        },
    );
    c.rect(0.06, 0.74, 0.88, 0.005, MUTE);
    c.rect(
        0.06,
        0.74,
        0.88 * (p.progress as f32 / p.duration.max(1) as f32).clamp(0., 1.),
        0.005,
        LIME,
    );
    c.text(0.06, 0.78, 0.036, INK, &time(p.progress.into()));
    c.text(0.81, 0.78, 0.036, INK, &time(p.duration.into()));
    c.rect(0.4, 0.823, 0.2, 0.079, LIME);
    for (i, label) in [
        "Shuffle",
        "Prev",
        if p.playing { "Pause" } else { "Play" },
        "Next",
        "Repeat",
    ]
    .iter()
    .enumerate()
    {
        let col = match i {
            2 => BG,
            0 if q.shuffle => LIME,
            4 if q.repeat => LIME,
            _ => INK,
        };
        c.text(
            0.1 + i as f32 * 0.2 - label.len() as f32 * 0.009,
            0.872,
            0.035,
            col,
            label,
        );
    }
    c.text(
        0.06,
        0.943,
        0.026,
        MUTE,
        "Based on Mochy Music by realidkroo · github.com/realidkroo/mochy-music",
    );
}
