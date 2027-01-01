// Kate audio DSP, ported from the Mochy Music stage, mixer and FLAC paths.
// The JNI thread owns each opaque handle exclusively from creation to drop.
mod split;
mod tail;
mod visual;
use std::slice;

// libFLAC guarantees one readable plane per channel and a separate output buffer.
#[no_mangle]
unsafe extern "C" fn kate_pcm(
    planes: *const *const i32,
    frames: usize,
    channels: usize,
    bits: u32,
    dst: *mut u8,
    capacity: usize,
) -> bool {
    if !(4..=32).contains(&bits)
        || !(1..=8).contains(&channels)
        || frames > 65535
        || planes.is_null()
        || dst.is_null()
    {
        return false;
    }
    let bytes = bits.div_ceil(8).max(2) as usize;
    let needed = frames * channels * bytes;
    if capacity < needed {
        return false;
    }
    let out = slice::from_raw_parts_mut(dst, needed);
    let shift = 8 * bytes - bits as usize;
    for (c, &plane) in slice::from_raw_parts(planes, channels).iter().enumerate() {
        if plane.is_null() {
            return false;
        }
        for (i, &value) in slice::from_raw_parts(plane, frames).iter().enumerate() {
            let pos = (i * channels + c) * bytes;
            out[pos..pos + bytes]
                .copy_from_slice(&((value as u32) << shift).to_le_bytes()[..bytes]);
        }
    }
    true
}

// Schroeder integration, extrapolating the first 10 dB for short recordings.
fn decay(ir: &[f32], rate: f64) -> f32 {
    let mut energy = vec![0.; ir.len()];
    let mut sum = 0.;
    for (&x, v) in ir.iter().zip(&mut energy).rev() {
        sum += x as f64 * x as f64;
        *v = sum
    }
    if sum <= 1e-20 {
        return -1.;
    }
    let (mut t5, mut t15, mut t25) = (-1., -1., -1.);
    for (i, e) in energy.iter().enumerate() {
        let db = 10. * (e / sum + 1e-30).log10();
        let t = i as f64 / rate;
        if t5 < 0. && db <= -5. {
            t5 = t
        }
        if t15 < 0. && db <= -15. {
            t15 = t
        }
        if db <= -25. {
            t25 = t;
            break;
        }
    }
    if t5 >= 0. && t25 > t5 {
        ((t25 - t5) * 3.) as f32
    } else if t5 >= 0. && t15 > t5 {
        ((t15 - t5) * 6.) as f32
    } else {
        -1.
    }
}

// Four independent read-only planes of length n; output has 4*(points+1) floats.
#[no_mangle]
unsafe extern "C" fn kate_response(
    planes: *const *const f32,
    n: usize,
    rate: i32,
    points: usize,
    dst: *mut f32,
) {
    let window = (n / points).max(1);
    let out = slice::from_raw_parts_mut(dst, 4 * (points + 1));
    let mut power = vec![0f64; points * 4];
    let mut peak = 1e-30f64;
    for (b, &p) in slice::from_raw_parts(planes, 4).iter().enumerate() {
        let samples = slice::from_raw_parts(p, n);
        for (i, chunk) in samples.chunks(window).take(points).enumerate() {
            let avg = chunk.iter().fold(0., |s, &v| s + v as f64 * v as f64) / chunk.len() as f64;
            power[4 * i + b] = avg;
            if b == 0 {
                peak = peak.max(avg)
            }
        }
        out[4 * points + b] = decay(samples, rate as f64)
    }
    for (x, e) in out.iter_mut().zip(power) {
        *x = ((10. * (e / peak + 1e-30).log10()) as f32).max(-120.)
    }
}
