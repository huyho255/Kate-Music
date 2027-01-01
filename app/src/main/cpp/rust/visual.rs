// The visualizer uses the same Hann window and pitch bands as Mochy Music's AudioSpectrum.
use std::sync::OnceLock;
const N: usize = 2048;
const B: usize = 40;
struct Tables {
    hann: [f32; N],
    wave: [(f32, f32); N / 2],
}

fn analyse(input: &[f32; N], rate: u32, out: &mut [f32; B]) {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    let tables = TABLES.get_or_init(|| {
        let angle = |i: usize, n: usize| std::f64::consts::TAU * i as f64 / n as f64;
        Tables {
            hann: std::array::from_fn(|i| (0.5 - 0.5 * angle(i, N - 1).cos()) as f32),
            wave: std::array::from_fn(|i| {
                let (s, c) = angle(i, N).sin_cos();
                (c as f32, -s as f32)
            }),
        }
    });
    let mut bins = [(0f32, 0f32); N];
    for (i, x) in input.iter().enumerate() {
        bins[i.reverse_bits() >> (usize::BITS - N.ilog2())].0 = x * tables.hann[i];
    }
    let mut size = 2;
    while size <= N {
        for chunk in bins.chunks_exact_mut(size) {
            let (left, right) = chunk.split_at_mut(size / 2);
            for (j, (a, b)) in left.iter_mut().zip(right).enumerate() {
                let (c, s) = tables.wave[j * (N / size)];
                let (r, i) = (b.0 * c - b.1 * s, b.0 * s + b.1 * c);
                *b = (a.0 - r, a.1 - i);
                *a = (a.0 + r, a.1 + i);
            }
        }
        size *= 2;
    }
    let mag = |i: usize| {
        let (r, v) = bins[i];
        (r * r + v * v).sqrt()
    };
    let hz = rate as f32 / N as f32;
    let ratio = ((rate as f32 * 0.475).min(15000.) / 45.) as f64;
    let mut low = 45f32;
    for (b, value) in out.iter_mut().enumerate() {
        let high = 45. * ratio.powf((b + 1) as f64 / B as f64) as f32;
        let tilt = 3.5 * (((low * high).sqrt() / 1000.).ln() / 2f32.ln());
        let (lo, hi) = (low / hz, high / hz);
        let peak = if hi - lo < 1. {
            let x = (lo + hi) / 2.;
            let i = (x as usize).clamp(1, N / 2 - 2);
            let u = x - i as f32;
            mag(i) * (1. - u) + mag(i + 1) * u
        } else {
            let from = (lo as usize).clamp(1, N / 2 - 1);
            (from..=(hi as usize).clamp(from, N / 2 - 1))
                .map(mag)
                .fold(0., f32::max)
        };
        let db = 20. * (peak * (4. / N as f32)).max(1e-6).log10() + tilt;
        *value = ((db + 62.) / 56.).clamp(0., 1.);
        low = high;
    }
}

// JNI checks both array lengths, and supplies isolated input/output buffers.
#[no_mangle]
unsafe extern "C" fn kate_spectrum(input: *const [f32; N], rate: u32, output: *mut [f32; B]) {
    analyse(&*input, rate, &mut *output)
}

fn pass(src: &[u32], dst: &mut [u32], w: usize, h: usize, r: usize, rows: bool) {
    let (lines, len, stride) = if rows { (h, w, 1) } else { (w, h, w) };
    let span = (2 * r + 1) as u32;
    for line in 0..lines {
        let start = if rows { line * w } else { line };
        let at = |i: usize| start + i.min(len - 1) * stride;
        let mut sums = [0u32; 4];
        for i in 0..=2 * r {
            let p = src[at(i.saturating_sub(r))].to_le_bytes();
            for c in 0..4 {
                sums[c] += p[c] as u32;
            }
        }
        for i in 0..len {
            dst[at(i)] = u32::from_le_bytes(sums.map(|v| (v / span) as u8));
            let left = src[at(i.saturating_sub(r))].to_le_bytes();
            let right = src[at(i + r + 1)].to_le_bytes();
            for c in 0..4 {
                sums[c] = sums[c] + right[c] as u32 - left[c] as u32;
            }
        }
    }
}

// JNI validates dimensions against the Java pixel array before borrowing it.
#[no_mangle]
unsafe extern "C" fn kate_blur(data: *mut u32, w: usize, h: usize, r: usize) {
    let pixels = std::slice::from_raw_parts_mut(data, w * h);
    let mut tmp = vec![0; w * h];
    for _ in 0..3 {
        pass(pixels, &mut tmp, w, h, r, true);
        pass(&tmp, pixels, w, h, r, false);
    }
}
