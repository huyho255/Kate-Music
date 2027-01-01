// Eight feedback delay lines. All sample buffers are allocated before playback.
struct Ring {
    data: Vec<f32>,
    pos: usize,
}
impl Ring {
    fn new(n: usize) -> Self {
        Self {
            data: vec![0.; (n + 8).next_power_of_two()],
            pos: 0,
        }
    }
    fn push(&mut self, x: f32) {
        self.data[self.pos] = x;
        self.pos = (self.pos + 1) & (self.data.len() - 1)
    }
    fn read(&self, delay: f32) -> f32 {
        let mask = self.data.len() - 1;
        let pos = (self.pos + mask) as f32 - delay;
        let i = pos as usize;
        let a = self.data[i & mask];
        a + (self.data[(i + 1) & mask] - a) * (pos - i as f32)
    }
}
#[derive(Default, Copy, Clone)]
struct Room {
    delay: [f32; 8],
    feedback: [f32; 8],
    pre: f32,
    damping: f32,
    norm: f32,
}
struct Tail {
    rate: f32,
    lines: [Ring; 8],
    pre: Ring,
    filter: [f32; 8],
    now: Room,
    target: Room,
    primed: bool,
}
#[no_mangle]
extern "C" fn kate_tail_new(rate: f32) -> *mut Tail {
    let initial = Room {
        damping: 0.5,
        ..Default::default()
    };
    Box::into_raw(Box::new(Tail {
        rate,
        lines: std::array::from_fn(|_| Ring::new((0.6 * rate) as usize)),
        pre: Ring::new((0.15 * rate) as usize),
        filter: [0.; 8],
        now: initial,
        target: initial,
        primed: false,
    }))
}
#[no_mangle]
unsafe extern "C" fn kate_tail_free(t: *mut Tail) {
    drop(Box::from_raw(t))
}
#[no_mangle]
extern "C" fn kate_tail_room(t: &mut Tail, w: f32, d: f32, h: f32, absorption: f32, damping: f32) {
    let volume = w * d * h;
    let surface = 2. * (w * d + w * h + d * h);
    let path = 4. * volume / surface;
    let rt = (0.161 * volume / (surface * absorption.max(0.02)))
        .max(0.15)
        .min(3.5);
    let base = 0.025 + 3. * path / 343.;
    let mut mean = 0.;
    let r = &mut t.target;
    for (i, s) in [1., 1.137, 1.271, 1.414, 1.553, 1.693, 1.836, 1.972]
        .into_iter()
        .enumerate()
    {
        let seconds = (base * s).min(0.6 - 0.01);
        r.delay[i] = seconds * t.rate;
        let gain = 10f32.powf(-3. * seconds / rt);
        r.feedback[i] = gain;
        mean += gain * gain / 8.;
    }
    r.norm = (1. - mean).sqrt();
    r.damping = 1.
        - (-2. * std::f32::consts::PI * (12000. - 9500. * damping).min(t.rate * 0.45) / t.rate)
            .exp();
    r.pre = (path / 343.).min(0.14) * t.rate;
    if !t.primed {
        t.now = *r;
        t.primed = true
    }
}
#[no_mangle]
extern "C" fn kate_tail_step(t: &mut Tail, frames: i32) {
    let k = 1. - (-(frames as f32) / (0.08 * t.rate)).exp();
    let glide = |a: &mut f32, b: f32| *a += (b - *a) * k;
    let (a, b) = (&mut t.now, &t.target);
    for i in 0..8 {
        glide(&mut a.delay[i], b.delay[i]);
        glide(&mut a.feedback[i], b.feedback[i])
    }
    glide(&mut a.norm, b.norm);
    glide(&mut a.damping, b.damping);
    glide(&mut a.pre, b.pre)
}
#[no_mangle]
extern "C" fn kate_tail_run(t: &mut Tail, input: f32, left: &mut f32, right: &mut f32) {
    let a = &t.now;
    t.pre.push(input);
    let x = t.pre.read(a.pre);
    let mut y = [0.; 8];
    for (i, v) in y.iter_mut().enumerate() {
        let raw = t.lines[i].read(a.delay[i]);
        t.filter[i] += (raw - t.filter[i]) * a.damping;
        *v = t.filter[i] * a.feedback[i]
    }
    let mut h = y;
    for span in [1, 2, 4] {
        for chunk in h.chunks_exact_mut(span * 2) {
            let (l, r) = chunk.split_at_mut(span);
            for (a, b) in l.iter_mut().zip(r) {
                (*a, *b) = (*a + *b, *a - *b)
            }
        }
    }
    for (line, v) in t.lines.iter_mut().zip(h) {
        line.push(x + v * 0.35355339 + 1e-20)
    }
    *left = (y[0] - y[2] + y[4] - y[6] + y[1] * 0.5) * a.norm;
    *right = (y[1] + y[3] - y[5] - y[7] + y[2] * 0.5) * a.norm;
}
#[no_mangle]
extern "C" fn kate_tail_clear(t: &mut Tail) {
    for line in &mut t.lines {
        line.data.fill(0.)
    }
    t.filter.fill(0.);
    t.pre.data.fill(0.)
}
