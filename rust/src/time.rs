// Port of utils/StringUtils.kt makeTimeString.
pub fn time(ms: i64) -> String {
    if ms < 0 {
        return String::new();
    }
    let s = ms / 1000;
    let end = format!("{}:{:02}", s / 60 % 60, s % 60);
    if s < 3600 {
        end
    } else if s < 86400 {
        format!("{}:{:0>5}", s / 3600, end)
    } else {
        format!("{}:{:02}:{:0>5}", s / 86400, s / 3600 % 24, end)
    }
}
