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
    c.text(0.055, 0.096, 0.082, INK, "Kate");
    c.text(
        0.06,
        0.132,
        0.033,
        MUTE,
        &format!("ON DEVICE   /   {} TRACKS", p.queue.tracks.len()),
    );
    c.rect(0.72, 0.055, 0.22, 0.062, LIME);
    c.text(0.775, 0.094, 0.043, BG, "Scan");
    let q = &p.queue;
    for (row, (name, _)) in q.tracks.iter().skip(q.offset).take(ROWS).enumerate() {
        let y = 0.15 + row as f32 * 0.4 / ROWS as f32;
        let i = row + q.offset;
        let active = q.selected == Some(i);
        if active {
            c.rect(0.03, y, 0.94, 0.064, PANEL)
        }
        c.text(0.055, y + 0.04, 0.032, MUTE, &format!("{:02}", i + 1));
        c.text(0.16, y + 0.04, 0.041, if active { LIME } else { INK }, name);
    }
    c.text(0.06, 0.598, 0.037, MUTE, "<  Back");
    c.text(
        0.45,
        0.598,
        0.036,
        INK,
        &format!(
            "{}/{}",
            1 + q.offset / ROWS,
            q.tracks.len().div_ceil(ROWS).max(1)
        ),
    );
    c.text(0.79, 0.598, 0.037, MUTE, "More  >");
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
