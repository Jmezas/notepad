use objc2_foundation::{NSString, NSUserDefaults};

fn defaults() -> objc2::rc::Retained<NSUserDefaults> {
    NSUserDefaults::standardUserDefaults()
}

fn has(key: &str) -> bool {
    defaults().objectForKey(&NSString::from_str(key)).is_some()
}

fn get_bool(key: &str, default: bool) -> bool {
    if has(key) { defaults().boolForKey(&NSString::from_str(key)) } else { default }
}

fn set_bool(key: &str, v: bool) {
    defaults().setBool_forKey(v, &NSString::from_str(key));
}

pub fn line_numbers() -> bool {
    get_bool("lineNumbers", true)
}
pub fn set_line_numbers(v: bool) {
    set_bool("lineNumbers", v)
}
pub fn word_wrap() -> bool {
    get_bool("wordWrap", false)
}
pub fn set_word_wrap(v: bool) {
    set_bool("wordWrap", v)
}
pub fn invisibles() -> bool {
    get_bool("invisibles", false)
}
pub fn set_invisibles(v: bool) {
    set_bool("invisibles", v)
}
pub fn font_size() -> f64 {
    if has("fontSize") { defaults().doubleForKey(&NSString::from_str("fontSize")) } else { 13.0 }
}
pub fn set_font_size(v: f64) {
    defaults().setDouble_forKey(v, &NSString::from_str("fontSize"));
}
