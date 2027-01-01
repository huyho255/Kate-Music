#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
mod eq;
mod features;
mod time;
#[cfg(any(test, target_os = "android"))]
mod ui;

#[derive(Default)]
struct Queue {
    tracks: Vec<(String, String)>,
    selected: Option<usize>,
    repeat: bool,
    shuffle: bool,
}
impl Queue {
    fn next(&self, delta: isize, seed: usize) -> Option<usize> {
        let n = self.tracks.len();
        if n == 0 {
            return None;
        }
        let i = self.selected.unwrap_or(0);
        let step = if self.shuffle && n > 1 && delta > 0 {
            1 + seed % (n - 1)
        } else {
            delta.rem_euclid(n as isize) as usize
        };
        Some((i + step) % n)
    }
}
#[test]
fn queue() {
    let mut q = Queue::default();
    assert_eq!(q.next(1, 0), None);
    q.tracks.resize(4, Default::default());
    q.selected = Some(0);
    assert_eq!(q.next(-1, 0), Some(3));
    q.selected = Some(3);
    assert_eq!(q.next(1, 0), Some(0));
    q.shuffle = true;
    for seed in 0..100 {
        assert_ne!(q.next(1, seed), Some(3))
    }
}
#[test]
fn duration() {
    assert_eq!(time::time(90061000), "1:01:01:01");
    assert_eq!(time::time(-1), "");
}

#[cfg(all(test, not(target_os = "android")))]
mod android {
    use super::{features::Browser, Queue};
    #[derive(Default)]
    pub struct Eq {
        pub bands: Vec<(i32, i16)>,
        pub enabled: bool,
        pub range: [i16; 2],
    }
    impl Eq {
        pub fn ready(&self) -> bool {
            !self.bands.is_empty()
        }
    }
    #[derive(Default)]
    pub struct Player {
        pub queue: Queue,
        pub browser: Browser,
        pub eq: Eq,
        pub status: String,
        pub progress: i32,
        pub duration: i32,
        pub playing: bool,
        pub home: bool,
        pub expanded: bool,
        pub hero: usize,
        pub cover: Option<Vec<u8>>,
    }
}
