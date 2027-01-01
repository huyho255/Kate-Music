use jni::{
    errors::Result,
    objects::{GlobalRef, JShortArray, JValue},
    JNIEnv,
};
#[derive(Default)]
pub struct Eq {
    handle: Option<GlobalRef>,
    pub bands: Vec<(i32, i16)>,
    pub range: [i16; 2],
    pub enabled: bool,
}
impl Eq {
    pub fn close(&mut self, e: &mut JNIEnv) {
        if let Some(h) = self.handle.take() {
            if e.call_method(h, "release", "()V", &[]).is_err() {
                let _ = e.exception_clear();
            }
        }
    }
    pub fn attach(&mut self, e: &mut JNIEnv, p: &GlobalRef) -> Result<()> {
        let session = e.call_method(p, "getAudioSessionId", "()I", &[])?.i()?;
        if session <= 0 {
            return Ok(());
        }
        let h = e.new_object(
            "android/media/audiofx/Equalizer",
            "(II)V",
            &[0.into(), session.into()],
        )?;
        let count = e.call_method(&h, "getNumberOfBands", "()S", &[])?.s()?;
        let range = JShortArray::from(e.call_method(&h, "getBandLevelRange", "()[S", &[])?.l()?);
        e.get_short_array_region(&range, 0, &mut self.range)?;
        let mut bands = vec![];
        for n in 0..count {
            let hz = e
                .call_method(&h, "getCenterFreq", "(S)I", &[JValue::Short(n)])?
                .i()?
                / 1000;
            let level = self
                .bands
                .iter()
                .find(|v| v.0 == hz)
                .map_or(0, |v| v.1)
                .clamp(self.range[0], self.range[1]);
            bands.push((hz, level));
        }
        self.bands = bands;
        self.handle = Some(e.new_global_ref(h)?);
        self.apply(e)
    }
    pub fn ready(&self) -> bool {
        self.handle.is_some()
    }
    pub fn apply(&self, e: &mut JNIEnv) -> Result<()> {
        if let Some(h) = &self.handle {
            for (i, (_, level)) in self.bands.iter().enumerate() {
                e.call_method(
                    h,
                    "setBandLevel",
                    "(SS)V",
                    &[JValue::Short(i as i16), JValue::Short(*level)],
                )?;
            }
            if e.call_method(
                h,
                "setEnabled",
                "(Z)I",
                &[JValue::Bool(self.enabled.into())],
            )?
            .i()?
                != 0
            {
                return Err(jni::errors::Error::NullPtr("EQ unavailable"));
            }
        }
        Ok(())
    }
}
