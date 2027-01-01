// NativeActivity owns the activity reference. All player state lives on android_main.
use super::{
    features::{Browser, Page::*, PAGES},
    ui, Queue,
};
use android_activity::{
    input::{Axis, InputEvent, KeyAction, Keycode, MotionAction},
    AndroidApp, InputStatus, MainEvent, PollEvent,
};
use jni::{
    errors::Result,
    objects::{GlobalRef, JObject, JString, JValue},
    JNIEnv, JavaVM,
};
use std::time::{Duration, Instant};

fn library(
    env: &mut JNIEnv,
    act: &JObject,
    request: bool,
) -> Result<Option<Vec<(String, String)>>> {
    let sdk = env
        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
        .i()?;
    let perm = env.new_string(if sdk >= 33 {
        "android.permission.READ_MEDIA_AUDIO"
    } else {
        "android.permission.READ_EXTERNAL_STORAGE"
    })?;
    if env
        .call_method(
            act,
            "checkSelfPermission",
            "(Ljava/lang/String;)I",
            &[(&perm).into()],
        )?
        .i()?
        != 0
    {
        if request {
            let arr = env.new_object_array(1, "java/lang/String", &perm)?;
            env.call_method(
                act,
                "requestPermissions",
                "([Ljava/lang/String;I)V",
                &[(&arr).into(), 1.into()],
            )?;
        }
        return Ok(None);
    }
    let resolver = env
        .call_method(
            act,
            "getContentResolver",
            "()Landroid/content/ContentResolver;",
            &[],
        )?
        .l()?;
    let uri = env
        .get_static_field(
            "android/provider/MediaStore$Audio$Media",
            "EXTERNAL_CONTENT_URI",
            "Landroid/net/Uri;",
        )?
        .l()?;
    let cols = env.new_object_array(3, "java/lang/String", JObject::null())?;
    for (i, col) in ["_id", "title", "artist"].iter().enumerate() {
        env.set_object_array_element(&cols, i as i32, env.new_string(*col)?)?;
    }
    let sort = env.new_string("title ASC")?;
    let null = JObject::null();
    let cur=env.call_method(resolver,"query","(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",&[(&uri).into(),(&cols).into(),(&null).into(),(&null).into(),(&sort).into()])?.l()?;
    let mut tracks = Vec::new();
    while env.call_method(&cur, "moveToNext", "()Z", &[])?.z()? {
        let id = env.call_method(&cur, "getLong", "(I)J", &[0.into()])?.j()?;
        let mut field = |i: i32| -> Result<String> {
            let obj = env
                .call_method(&cur, "getString", "(I)Ljava/lang/String;", &[i.into()])?
                .l()?;
            if obj.is_null() {
                return Ok(String::new());
            }
            let s = env.auto_local(JString::from(obj));
            let text = env.get_string(&s)?.into();
            Ok(text)
        };
        let title = field(1)?;
        let artist = field(2)?;
        tracks.push((
            format!("{title}  ·  {artist}"),
            format!("content://media/external/audio/media/{id}"),
        ));
    }
    env.call_method(cur, "close", "()V", &[])?;
    Ok(Some(tracks))
}

#[derive(Default)]
pub struct Player {
    pub home: bool,
    pub hero: usize,
    pub cover: Option<Vec<u8>>,
    cover_rx: Option<std::sync::mpsc::Receiver<Vec<u8>>>,
    pub expanded: bool,
    scanning: Option<std::sync::mpsc::Receiver<Option<Vec<super::features::Track>>>>,
    pub queue: Queue,
    pub browser: Browser,
    pub eq: super::eq::Eq,
    pub status: String,
    pub progress: i32,
    pub duration: i32,
    pub playing: bool,
    media: Option<GlobalRef>,
    pending: Option<std::sync::mpsc::Receiver<GlobalRef>>,
    started: Option<Instant>,
}
impl Player {
    fn release(&mut self, e: &mut JNIEnv) {
        self.eq.close(e);
        if let Some(p) = self.media.take() {
            let _ = e.call_method(p, "release", "()V", &[]);
        }
        self.playing = false;
        self.pending = None;
        self.duration = 0;
        self.progress = 0;
    }
    fn play(&mut self, e: &mut JNIEnv, a: &JObject, i: usize) -> Result<()> {
        self.release(e);
        if self.browser.page == Lyrics {
            self.browser.switch(Lyrics);
        }
        self.browser.lines.clear();
        self.cover = None;
        self.cover_rx = None;
        self.queue.selected = Some(i);
        if self.browser.items().get(i) == self.queue.tracks.get(i) {
            self.browser.offset = i / ui::ROWS * ui::ROWS;
        }
        let path = e.new_string(&self.queue.tracks[i].1)?;
        let uri = e
            .call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[(&path).into()],
            )?
            .l()?;
        // Prepare on a worker. Dropping its receiver cancels a stale selection.
        let vm = e.get_java_vm()?;
        let context = e.new_global_ref(a)?;
        let uri = e.new_global_ref(uri)?;
        if self.queue.tracks[i].1.starts_with("content://") {
            let provider = context.clone();
            let source = uri.clone();
            let (send, recv) = std::sync::mpsc::channel();
            self.cover_rx = Some(recv);
            let runtime = e.get_java_vm()?;
            std::thread::spawn(move || {
                let Ok(mut env) = runtime.attach_current_thread() else {
                    return;
                };
                let result:Result<()> = env.with_local_frame(24,|env|{
                    if env.get_static_field("android/os/Build$VERSION","SDK_INT","I")?.i()? < 29{return Ok(())}
                    let resolver=env.call_method(provider,"getContentResolver","()Landroid/content/ContentResolver;",&[])?.l()?;
                    let size=env.new_object("android/util/Size","(II)V",&[512.into(),512.into()])?;
                    let bmp=env.call_method(resolver,"loadThumbnail","(Landroid/net/Uri;Landroid/util/Size;Landroid/os/CancellationSignal;)Landroid/graphics/Bitmap;",&[source.as_obj().into(),(&size).into(),(&JObject::null()).into()])?.l()?;
                    let square=env.call_static_method("android/media/ThumbnailUtils","extractThumbnail","(Landroid/graphics/Bitmap;II)Landroid/graphics/Bitmap;",&[(&bmp).into(),512.into(),512.into()])?.l()?;
                    let colors=env.new_int_array(512*512)?;
                    env.call_method(square,"getPixels","([IIIIIII)V",&[(&colors).into(),0.into(),512.into(),0.into(),0.into(),512.into(),512.into()])?;
                    let mut pixels=vec![0;512*512];
                    env.get_int_array_region(&colors,0,&mut pixels)?;
                    let rgba=pixels.into_iter().flat_map(|v|(v as u32).rotate_left(8).to_be_bytes()).collect();
                    let _=send.send(rgba);
                    Ok(())
                });
                if result.is_err() {
                    let _ = env.exception_clear();
                }
            });
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let Ok(mut env) = vm.attach_current_thread() else {
                return;
            };
            let result: Result<()> = env.with_local_frame(16, |e| {
                let p = e.new_object("android/media/MediaPlayer", "()V", &[])?;
                e.call_method(
                    &p,
                    "setDataSource",
                    "(Landroid/content/Context;Landroid/net/Uri;)V",
                    &[context.as_obj().into(), uri.as_obj().into()],
                )?;
                e.call_method(&p, "prepare", "()V", &[])?;
                if tx.send(e.new_global_ref(&p)?).is_err() {
                    e.call_method(&p, "release", "()V", &[])?;
                }
                Ok(())
            });
            if result.is_err() {
                let _ = env.exception_clear();
            }
        });
        self.started = Some(Instant::now());
        self.status = "Opening audio…".into();
        Ok(())
    }
    fn tick(&mut self, e: &mut JNIEnv, a: &JObject) -> Result<()> {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(player) => self.media = Some(player),
                Err(std::sync::mpsc::TryRecvError::Empty)
                    if self.started.unwrap().elapsed().as_secs() < 15 =>
                {
                    return Ok(())
                }
                Err(_) => {
                    self.release(e);
                    self.status = "Cannot open this track".into();
                    return Ok(());
                }
            }
            let p = self.media.as_ref().unwrap();
            if self.eq.attach(e, p).is_err() {
                e.exception_clear()?;
                self.eq.close(e)
            }
            self.duration = e.call_method(p, "getDuration", "()I", &[])?.i()?;
            e.call_method(p, "start", "()V", &[])?;
            self.pending = None;
            self.playing = true;
            self.status.clear();
        }
        let Some(p) = &self.media else { return Ok(()) };
        if self.playing {
            self.progress = e.call_method(p, "getCurrentPosition", "()I", &[])?.i()?;
            if self.duration > 0
                && self.progress >= self.duration - 500
                && !e.call_method(p, "isPlaying", "()Z", &[])?.z()?
            {
                let next = if self.queue.repeat {
                    self.queue.selected
                } else {
                    self.queue.next(1, seed())
                };
                if let Some(i) = next {
                    self.play(e, a, i)?
                }
            }
        }
        Ok(())
    }
    fn tap(&mut self, e: &mut JNIEnv, a: &JObject, x: f32, y: f32) -> Result<()> {
        let (x, y) = if self.expanded {
            if y < 0.15 {
                self.expanded = false;
                return Ok(());
            }
            if y >= 0.89 {
                self.expanded = false;
                self.home = false;
                self.browser.switch(if x < 0.5 { Lyrics } else { Eq });
                return Ok(());
            }
            if y < 0.662 {
                return Ok(());
            }
            (x, if y < 0.766 { 0.75 } else { 0.85 })
        } else if y >= 0.876 {
            let idx = (((x - 0.073) / 0.213) as usize).min(3);
            let repeat = self.browser.page == Online && idx == 1;
            self.home = idx == 0;
            self.browser.switch(PAGES[idx]);
            if repeat {
                self.browser.edit = Some(String::new())
            }
            return Ok(());
        } else if y >= 0.77 {
            if self.queue.selected.is_none() {
                return Ok(());
            }
            if x < 0.7 {
                self.expanded = true;
                return Ok(());
            }
            (if x < 0.84 { 0.5 } else { 0.7 }, 0.85)
        } else if self.home {
            if y < 0.127 && x > 0.75 {
                self.home = false;
                self.browser.switch(Settings);
                return Ok(());
            }
            if y < 0.51 {
                if self.queue.selected.is_some() {
                    if x < 0.36 && y > 0.388 && self.media.is_some() {
                        return self.tap(e, a, 0.77, 0.82);
                    }
                    self.expanded = true;
                } else if self.browser.local.is_empty() {
                    self.browser.switch(Online);
                    self.home = false;
                    self.browser.edit = Some(String::new());
                } else {
                    self.queue.tracks = self.browser.local.clone();
                    self.play(e, a, self.hero)?
                }
                return Ok(());
            }
            if y < 0.578 || self.browser.local.is_empty() {
                self.home = false;
                self.browser.switch(if y >= 0.657 { Lists } else { Local });
                if self.browser.page == Local {
                    self.scan(e, a, true)?
                }
                return Ok(());
            }
            if y >= 0.736 {
                return Ok(());
            }
            let idx = usize::from(y >= 0.657);
            if let Some(t) = self.browser.local.get(idx).cloned() {
                if x >= 0.84 {
                    self.browser.toggle(t)
                } else {
                    self.queue.tracks = self.browser.local.clone();
                    self.play(e, a, idx)?
                }
            }
            return Ok(());
        } else {
            if (0.095..0.13).contains(&y)
                && matches!(self.browser.page, Lists | Local)
                && self.browser.edit.is_none()
            {
                self.browser.switch(if self.browser.page == Lists {
                    Local
                } else {
                    Lists
                });
                return Ok(());
            }
            if y < 0.127 {
                self.home = true;
                self.browser.switch(Local);
                return Ok(());
            }
            if self.browser.page == Settings {
                if (0.224..0.572).contains(&y) {
                    self.browser.switch(
                        [Eq, Lyrics, Local, Lists][(((y - 0.224) / 0.087) as usize).min(3)],
                    );
                }
                return Ok(());
            }
            (
                x,
                if y < 0.22 {
                    0.16
                } else if y >= 0.70 {
                    0.60
                } else {
                    0.22 + (y - 0.22) * 0.33 / 0.48
                },
            )
        };
        if y < 0.63 {
            let b = &mut self.browser;
            if b.edit.is_some() {
                b.key(x, y);
                return Ok(());
            }
            let row = ((y - 0.22) / 0.33 * ui::ROWS as f32) as usize;
            let i = b.offset + row;
            if y < 0.22 {
                b.message.clear();
                match b.page {
                    Settings => return Ok(()),
                    Local => self.scan(e, a, true)?,
                    Online => b.edit = Some(String::new()),
                    Lyrics => {
                        if let Some(idx) = self.queue.selected {
                            let name = self.queue.tracks[idx]
                                .0
                                .replace("  ·  ", " ")
                                .replace("<unknown>", "");
                            b.request(&name)
                        } else {
                            b.message = "Select a track first".into()
                        }
                    }
                    Lists => {
                        if x < 0.5 {
                            b.list = (b.list + 1) % b.lists.len();
                            b.offset = 0;
                            b.delete = false
                        } else if x < 0.75 {
                            b.edit = Some(String::new());
                            b.delete = false
                        } else if b.list == 0 {
                            b.message = "Favorites is permanent".into()
                        } else if b.delete {
                            b.lists.remove(b.list);
                            b.list = 0;
                            b.offset = 0;
                            b.delete = false;
                            b.save()
                        } else {
                            b.delete = true
                        }
                    }
                    Eq => {
                        if x > 0.65 {
                            for v in &mut self.eq.bands {
                                v.1 = 0
                            }
                        } else {
                            self.eq.enabled ^= true
                        }
                        if self.eq.apply(e).is_err() {
                            e.exception_clear()?;
                            self.eq.close(e)
                        }
                    }
                }
            } else if y >= 0.55 {
                let len = match b.page {
                    Lyrics => b.lines.len(),
                    Eq => self.eq.bands.len(),
                    _ => b.items().len(),
                };
                if b.page == Lyrics {
                    if (0.33..0.67).contains(&x) {
                        b.follow = true;
                        return Ok(());
                    }
                    b.offset = b.start(self.progress);
                    b.follow = false;
                }
                if x < 0.5 {
                    b.offset = b.offset.saturating_sub(ui::ROWS)
                } else if b.offset + ui::ROWS < len {
                    b.offset += ui::ROWS
                }
            } else if b.page == Eq {
                if let Some(band) = self.eq.bands.get_mut(i) {
                    band.1 = super::features::gain_at(x, self.eq.range);
                    self.eq.enabled = true;
                    if self.eq.apply(e).is_err() {
                        e.exception_clear()?;
                        self.eq.close(e)
                    }
                }
            } else if b.page == Lyrics {
                if let (Some(p), Some((t, _))) =
                    (&self.media, b.lines.get(b.start(self.progress) + row))
                {
                    if *t >= 0 {
                        e.call_method(p, "seekTo", "(I)V", &[(*t).into()])?;
                        self.progress = *t;
                        b.follow = true
                    }
                }
            } else if let Some(track) = b.items().get(i).cloned() {
                if x >= 0.84 {
                    b.toggle(track);
                    if b.offset >= b.items().len() {
                        b.offset = b.offset.saturating_sub(ui::ROWS)
                    }
                } else {
                    self.queue.tracks = b.items().to_vec();
                    self.play(e, a, i)?
                }
            }
        } else if (0.70..0.81).contains(&y) && self.pending.is_none() {
            if let Some(p) = &self.media {
                self.progress = (((x - 0.06) / 0.88).clamp(0., 1.) * self.duration as f32) as i32;
                e.call_method(p, "seekTo", "(I)V", &[JValue::Int(self.progress)])?;
            }
        } else if (0.81..0.94).contains(&y) {
            match (x * 5.) as i32 {
                0 => self.queue.shuffle ^= true,
                4 => self.queue.repeat ^= true,
                2 if self.pending.is_some() => {}
                2 if self.media.is_some() => {
                    if self.pending.is_none() {
                        e.call_method(
                            self.media.as_ref().unwrap(),
                            if self.playing { "pause" } else { "start" },
                            "()V",
                            &[],
                        )?;
                        self.playing ^= true;
                    }
                }
                k => {
                    if self.queue.tracks.is_empty() {
                        self.expanded = false;
                        self.home = false;
                        self.browser.switch(Online);
                        self.browser.edit = Some(String::new());
                    } else {
                        let i = if self.queue.selected.is_none() {
                            0
                        } else {
                            self.queue
                                .next(if k == 1 { -1 } else { 1 }, seed())
                                .unwrap()
                        };
                        self.play(e, a, i)?
                    }
                }
            }
        }
        Ok(())
    }
    fn scan(&mut self, e: &mut JNIEnv, a: &JObject, ask: bool) -> Result<()> {
        if self.scanning.is_some() {
            return Ok(());
        }
        let vm = e.get_java_vm()?;
        let context = e.new_global_ref(a)?;
        let (tx, rx) = std::sync::mpsc::channel();
        self.scanning = Some(rx);
        self.browser.message = "Scanning…".into();
        std::thread::spawn(move || {
            let Ok(mut env) = vm.attach_current_thread() else {
                return;
            };
            match env.with_local_frame(48, |e| library(e, context.as_obj(), ask)) {
                Ok(tracks) => {
                    let _ = tx.send(tracks);
                }
                Err(_) => {
                    let _ = env.exception_clear();
                }
            }
        });
        Ok(())
    }
    fn poll_scan(&mut self) -> bool {
        let Some(rx) = &self.scanning else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(tracks) => tracks,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(_) => {
                self.scanning = None;
                self.browser.message = "Scan failed".into();
                return true;
            }
        };
        self.scanning = None;
        if let Some(tracks) = result {
            self.hero = 0;
            if self.browser.page == Local {
                self.browser.offset = 0;
                self.browser.message.clear();
            }
            self.browser.local = tracks;
            if self.media.is_none() && self.pending.is_none() {
                self.queue.tracks = self.browser.local.clone();
                self.queue.selected = None;
                self.status = if self.browser.local.is_empty() {
                    "No audio found"
                } else {
                    "Choose a song"
                }
                .into();
            }
        } else if self.browser.page == Local {
            self.browser.message = "Allow music access".into()
        }
        true
    }
}
fn seed() -> usize {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as usize
}

#[no_mangle]
fn android_main(app: AndroidApp) {
    // SAFETY: both pointers are valid for the lifetime of this activity thread.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.unwrap();
    let mut env = vm.attach_current_thread().unwrap();
    let act = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let mut player = Player::default();
    player.browser = Browser::open(app.internal_data_path());
    let mut first = true;
    let mut visible = false;
    let mut done = false;
    let mut renderer = ui::Renderer::new();
    player.home = true;
    let mut down = None;
    while !done {
        let mut tap = None;
        let mut refresh = false;
        let mut draw = false;
        let mut back = false;
        let mut gesture = None;
        let moving = visible && renderer.animating();
        let wait = if moving {
            8
        } else if player.scanning.is_some() || player.pending.is_some() || player.browser.busy() {
            60
        } else if player.playing {
            250
        } else {
            2000
        };
        app.poll_events(Some(Duration::from_millis(wait)), |event| match event {
            PollEvent::Main(m) => {
                if !matches!(m, MainEvent::InputAvailable) {
                    draw = true;
                }
                match m {
                    MainEvent::Destroy => done = true,
                    MainEvent::Resume { .. } => visible = true,
                    MainEvent::Pause => visible = false,
                    MainEvent::GainedFocus => refresh = true,
                    MainEvent::InputAvailable => {
                        if let Ok(mut it) = app.input_events_iter() {
                            while it.next(|ev| {
                                if let InputEvent::MotionEvent(m) = ev {
                                    let p = m.pointer_at_index(0);
                                    let pos = (p.axis_value(Axis::X), p.axis_value(Axis::Y));
                                    match m.action() {
                                        MotionAction::Down => down = Some(pos),
                                        MotionAction::Cancel => down = None,
                                        MotionAction::Up => {
                                            tap = Some(pos);
                                            gesture = down.take();
                                            draw = true;
                                        }
                                        _ => {}
                                    }
                                    InputStatus::Handled
                                } else if let InputEvent::KeyEvent(k) = ev {
                                    if k.key_code() == Keycode::Back
                                        && (!player.home || player.expanded)
                                    {
                                        if k.action() == KeyAction::Up {
                                            back = true;
                                            draw = true;
                                        }
                                        InputStatus::Handled
                                    } else {
                                        InputStatus::Unhandled
                                    }
                                } else {
                                    InputStatus::Unhandled
                                }
                            }) {}
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        });
        if done {
            break;
        }
        if let Some(rx) = &player.cover_rx {
            match rx.try_recv() {
                Ok(bytes) => {
                    player.cover = Some(bytes);
                    player.cover_rx = None;
                    draw = true;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => player.cover_rx = None,
                _ => {}
            }
        }
        draw |= player.browser.poll();
        draw |= player.poll_scan();
        draw |= player.pending.is_some();
        if back {
            if player.expanded {
                player.expanded = false
            } else if player.browser.edit.take().is_none() {
                player.home = true;
                player.browser.switch(Local);
            }
        }
        let res: Result<()> = env.with_local_frame(64, |e| {
            if refresh && first {
                first = false;
                let intent = e
                    .call_method(&act, "getIntent", "()Landroid/content/Intent;", &[])?
                    .l()?;
                let data = e
                    .call_method(intent, "getDataString", "()Ljava/lang/String;", &[])?
                    .l()?;
                if !data.is_null() {
                    let path: String = e.get_string(&data.into())?.into();
                    if path.starts_with("content://") {
                        player.queue.tracks.push(("Shared audio".into(), path));
                        player.play(e, &act, 0)?;
                    }
                } else {
                    player.scan(e, &act, false)?
                }
            } else if refresh && player.browser.local.is_empty() {
                player.scan(e, &act, false)?
            }
            if let Some((x, y)) = tap {
                if let Some(w) = app.native_window() {
                    let (width, height) = (w.width() as f32, w.height() as f32);
                    let (sx, sy) = gesture.unwrap_or((x, y));
                    let (dx, dy) = ((x - sx) / width, (y - sy) / height);
                    if dx.abs() > 0.13
                        && player.home
                        && !player.expanded
                        && !player.browser.local.is_empty()
                    {
                        let n = player.browser.local.len();
                        player.hero = (player.hero + if dx < 0. { 1 } else { n - 1 }) % n;
                    } else if dy.abs() > 0.06 && player.browser.edit.is_none() {
                        if player.expanded
                            || (sy / height > 0.77 && player.queue.selected.is_some())
                        {
                            player.expanded = dy < 0.
                        } else if player.home && dy < 0. {
                            player.home = false;
                            player.browser.switch(Local)
                        } else if !player.home {
                            player.tap(e, &act, if dy < 0. { 0.9 } else { 0.1 }, 0.74)?
                        }
                    } else {
                        player.tap(e, &act, x / width, y / height)?
                    }
                }
            }
            if moving && !draw {
                Ok(())
            } else {
                player.tick(e, &act)
            }
        });
        if res.is_err() {
            let _ = env.exception_clear();
            player.release(&mut env);
            player.status = "Audio unavailable · tap Scan".into();
            draw = true;
        }
        if visible && (moving || draw || player.playing) {
            if let Some(w) = app.native_window() {
                ui::draw(&w, &mut renderer, &player, draw || !moving)
            }
        }
    }
    player.release(&mut env);
}
