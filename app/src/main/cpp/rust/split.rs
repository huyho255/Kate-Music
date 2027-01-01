// Complex FFT with two real signals per transform, no allocation on the audio thread.
use std::f32::consts::PI;
type Pair = [f32; 2];
struct Fft {
    order: Vec<usize>,
    twiddle: Vec<Pair>,
}
impl Fft {
    fn new(n: usize) -> Self {
        let order = (0..n)
            .map(|i| i.reverse_bits() >> (usize::BITS - n.trailing_zeros()))
            .collect();
        let twiddle = (0..n / 2)
            .map(|k| {
                let w = 2. * PI * k as f32 / n as f32;
                [w.cos(), w.sin()]
            })
            .collect();
        Self { order, twiddle }
    }
    fn run(&self, x: &mut [Pair], inverse: bool) {
        for (i, &j) in self.order.iter().enumerate() {
            if j > i {
                x.swap(i, j)
            }
        }
        let mut len = 2;
        while len <= x.len() {
            let half = len / 2;
            let step = x.len() / len;
            for chunk in x.chunks_exact_mut(len) {
                let (l, r) = chunk.split_at_mut(half);
                for (k, (a, b)) in l.iter_mut().zip(r).enumerate() {
                    let [wr, s] = self.twiddle[k * step];
                    let wi = if inverse { s } else { -s };
                    let re = b[0] * wr - b[1] * wi;
                    let im = b[0] * wi + b[1] * wr;
                    *b = [a[0] - re, a[1] - im];
                    a[0] += re;
                    a[1] += im
                }
            }
            len *= 2;
        }
    }
}

#[derive(Clone, Copy)]
struct Filter {
    b0: f32,
    b1: f32,
    a1: f32,
    a2: f32,
    z: Pair,
}
impl Filter {
    fn new(fs: f32, low: bool) -> Self {
        let w = 2. * PI * 90. / fs;
        let c = w.cos();
        let alpha = w.sin() / (2. * 0.70710678);
        let a0 = 1. + alpha;
        let edge = if low { 1. - c } else { 1. + c };
        Self {
            b0: edge / 2. / a0,
            b1: if low { edge } else { -edge } / a0,
            a1: -2. * c / a0,
            a2: (1. - alpha) / a0,
            z: [0.; 2],
        }
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z[0];
        self.z = [
            self.b1 * x - self.a1 * y + self.z[1],
            self.b0 * x - self.a2 * y,
        ];
        y
    }
}

#[derive(Default, Clone, Copy)]
struct Bin {
    power: [f32; 4],
    mask: [f32; 3],
}
impl Bin {
    fn separate(&mut self, [x, y]: Pair, [u, v]: Pair, a: f32, b: f32, voice: f32) -> [Pair; 6] {
        let (lr, li, rr, ri) = ((x + u) * 0.5, (y - v) * 0.5, (y + v) * 0.5, (u - x) * 0.5);
        for (p, value) in self.power.iter_mut().zip([
            lr * lr + li * li,
            rr * rr + ri * ri,
            lr * rr + li * ri,
            li * rr - lr * ri,
        ]) {
            *p = a * *p + (1. - a) * value;
        }
        // The smaller covariance eigenvalue estimates energy not shared between channels.
        let [ll, rr_power, re, im] = self.power;
        let diff = ll - rr_power;
        let ambient =
            ((ll + rr_power - (diff * diff + 4. * (re * re + im * im)).sqrt()) * 0.5).max(0.);
        let theta = 0.5 * (2. * re).atan2(diff);
        let pan = ((theta - PI / 4.) / (PI / 4.)).abs();
        let center = if pan < 0.3 {
            0.5 + 0.5 * (PI * pan / 0.3).cos()
        } else {
            0.
        };
        for (g, value) in self.mask.iter_mut().zip([
            center,
            (ambient / (ll + 1e-12)).min(1.),
            (ambient / (rr_power + 1e-12)).min(1.),
        ]) {
            *g = b * *g + (1. - b) * value;
        }
        let [gc, gl, gr] = self.mask;
        let (pl, il, pr, ir) = (
            (1. - gl) * lr,
            (1. - gl) * li,
            (1. - gr) * rr,
            (1. - gr) * ri,
        );
        let cr = gc * (pl + pr) * 0.5;
        let ci = gc * (il + ir) * 0.5;
        [
            [cr * voice, ci * voice],
            [cr * (1. - voice), ci * (1. - voice)],
            [pl - cr, il - ci],
            [pr - cr, ir - ci],
            [gl * lr, gl * li],
            [gr * rr, gr * ri],
        ]
    }
}

struct Splitter {
    fft: Fft,
    window: Vec<f32>,
    voice: Vec<f32>,
    bins: Vec<Bin>,
    input: Vec<Pair>,
    scratch: Vec<Pair>,
    out: [Vec<Pair>; 3],
    acc: Vec<[f32; 6]>,
    ready: Vec<[f32; 6]>,
    delay: Vec<f32>,
    pos: usize,
    sub: usize,
    filters: [[Filter; 2]; 3],
    alpha: f32,
    beta: f32,
}
#[no_mangle]
extern "C" fn kate_split_new(rate: i32, latency: &mut i32) -> *mut Splitter {
    let n = if rate <= 50000 {
        1024
    } else if rate <= 100000 {
        2048
    } else {
        4096
    };
    *latency = n as i32;
    let fs = rate as f32;
    let hop = n / 4;
    let s = hop as f32 / fs;
    let ramp = |v: f32| 0.5 - 0.5 * (PI * v.clamp(0., 1.)).cos();
    let voice = (0..=n / 2)
        .map(|k| {
            let f = k as f32 * fs / n as f32;
            ramp((f - 120.) / 100.) * (1. - ramp((f - 7000.) / 3000.))
        })
        .collect();
    let window = (0..n)
        .map(|i| (0.5 - 0.5 * (2. * PI * i as f32 / n as f32).cos()).sqrt())
        .collect();
    Box::into_raw(Box::new(Splitter {
        fft: Fft::new(n),
        window,
        voice,
        bins: vec![Bin::default(); n / 2 + 1],
        input: vec![[0.; 2]; n],
        scratch: vec![[0.; 2]; n],
        out: std::array::from_fn(|_| vec![[0.; 2]; n]),
        acc: vec![[0.; 6]; n],
        ready: vec![[0.; 6]; hop],
        delay: vec![0.; n],
        pos: 0,
        sub: 0,
        filters: std::array::from_fn(|i| [Filter::new(fs, i == 2); 2]),
        alpha: (-s / 0.04).exp(),
        beta: (-s / 0.02).exp(),
    }))
}
impl Splitter {
    fn frame(&mut self) {
        let n = self.input.len();
        let hop = self.ready.len();
        for i in 0..n {
            self.scratch[i] = self.input[i].map(|v| v * self.window[i])
        }
        self.fft.run(&mut self.scratch, false);
        for k in 0..=n / 2 {
            let bands = self.bins[k].separate(
                self.scratch[k],
                self.scratch[(n - k) % n],
                self.alpha,
                self.beta,
                self.voice[k],
            );
            for (p, out) in self.out.iter_mut().enumerate() {
                let [ar, ai] = bands[2 * p];
                let [br, bi] = bands[2 * p + 1];
                if k == 0 || k == n / 2 {
                    out[k] = [ar, br]
                } else {
                    out[k] = [ar - bi, ai + br];
                    out[n - k] = [ar + bi, br - ai]
                }
            }
        }
        // Quarter-hop overlap adds two Hann windows; inverse FFT has no scaling.
        for (p, out) in self.out.iter_mut().enumerate() {
            self.fft.run(out, true);
            for ((acc, &w), pair) in self.acc.iter_mut().zip(&self.window).zip(out) {
                let scale = w * (0.5 / n as f32);
                acc[p * 2] += pair[0] * scale;
                acc[p * 2 + 1] += pair[1] * scale;
            }
        }
        self.ready.copy_from_slice(&self.acc[..hop]);
        self.acc.copy_within(hop.., 0);
        self.acc[n - hop..].fill([0.; 6]);
        self.input.copy_within(hop.., 0);
    }
}
#[no_mangle]
extern "C" fn kate_split_push(
    s: &mut Splitter,
    l: f32,
    r: f32,
    bands: &mut [f32; 6],
    sub: &mut f32,
) {
    let mut values = [l, r, (l + r) * 0.5];
    for (v, [first, second]) in values.iter_mut().zip(&mut s.filters) {
        *v = second.run(first.run(*v))
    }
    let n = s.input.len();
    s.input[n - s.ready.len() + s.pos] = [values[0], values[1]];
    *bands = s.ready[s.pos];
    *sub = std::mem::replace(&mut s.delay[s.sub], values[2]);
    s.sub = (s.sub + 1) % n;
    s.pos += 1;
    if s.pos == s.ready.len() {
        s.frame();
        s.pos = 0
    }
}
#[no_mangle]
extern "C" fn kate_split_clear(s: &mut Splitter) {
    s.pos = 0;
    s.sub = 0;
    s.input.fill([0.; 2]);
    s.bins.fill(Bin::default());
    s.delay.fill(0.);
    s.acc.fill([0.; 6]);
    s.ready.fill([0.; 6]);
    for filter in s.filters.iter_mut().flatten() {
        filter.z = [0.; 2]
    }
}
#[no_mangle]
unsafe extern "C" fn kate_split_free(s: *mut Splitter) {
    drop(Box::from_raw(s))
}
