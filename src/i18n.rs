//! Interface languages.
//!
//! Texts live in Fluent files (`locales/<code>/main.ftl`), outside the code.
//! They are built into the program, and a `locales` folder placed next to the
//! program replaces them, so a translation can be fixed without rebuilding.
//! The language follows the operating system unless the person picks one; the
//! choice is remembered between runs.

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use unic_langid::LanguageIdentifier;

/// Languages with a translation file: code and the language's own name.
/// English comes first: it is the main language and the fallback for
/// anything missing in the others.
pub const LANGUAGES: [(&str, &str); 6] = [
    ("en", "English"),
    ("it", "Italiano"),
    ("fr", "Français"),
    ("es", "Español"),
    ("pt", "Português"),
    ("de", "Deutsch"),
];

/// The files built into the program.
const BUILT_IN: [&str; 6] = [
    include_str!("../locales/en/main.ftl"),
    include_str!("../locales/it/main.ftl"),
    include_str!("../locales/fr/main.ftl"),
    include_str!("../locales/es/main.ftl"),
    include_str!("../locales/pt/main.ftl"),
    include_str!("../locales/de/main.ftl"),
];

/// Follow the operating system, or a fixed language (index into `LANGUAGES`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LangChoice {
    System,
    Fixed(usize),
}

struct Localizer {
    bundle: FluentBundle<FluentResource>,
    fallback: FluentBundle<FluentResource>,
}

static CURRENT: RwLock<Option<Arc<Localizer>>> = RwLock::new(None);
static CHOICE: RwLock<LangChoice> = RwLock::new(LangChoice::System);

/// The `locales` folder next to the program, if there is one.
fn external_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.join("locales");
    dir.is_dir().then_some(dir)
}

/// The Fluent text for a language: the external file when present, else the built-in one.
fn source(i: usize) -> String {
    if let Some(dir) = external_dir() {
        if let Ok(text) = std::fs::read_to_string(dir.join(LANGUAGES[i].0).join("main.ftl")) {
            return text;
        }
    }
    BUILT_IN[i].to_string()
}

fn bundle(i: usize) -> FluentBundle<FluentResource> {
    let id: LanguageIdentifier = LANGUAGES[i].0.parse().unwrap_or_default();
    let mut b = FluentBundle::new_concurrent(vec![id]);
    // No invisible direction marks around inserted values: all languages here run left to right.
    b.set_use_isolating(false);
    // A file with mistakes still gives every message it could read.
    let res = match FluentResource::try_new(source(i)) {
        Ok(r) => r,
        Err((r, errors)) => {
            eprintln!("{}: {} errori nel file di traduzione", LANGUAGES[i].0, errors.len());
            r
        }
    };
    let _ = b.add_resource(res);
    b
}

/// The language of the operating system, if it is one of ours, else English.
pub fn system_language() -> usize {
    let wanted = sys_locale::get_locales().collect::<Vec<_>>();
    for loc in wanted {
        let code = loc.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
        if let Some(i) = LANGUAGES.iter().position(|(c, _)| *c == code) {
            return i;
        }
    }
    0
}

/// Index of a language code such as "it" or "pt-BR".
pub fn find(code: &str) -> Option<usize> {
    let code = code.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    LANGUAGES.iter().position(|(c, _)| *c == code)
}

/// Switch the interface language.
pub fn set_choice(choice: LangChoice) {
    let lang = match choice {
        LangChoice::System => system_language(),
        LangChoice::Fixed(i) => i.min(LANGUAGES.len() - 1),
    };
    *CHOICE.write().unwrap() = choice;
    let loc = Localizer { bundle: bundle(lang), fallback: bundle(0) };
    *CURRENT.write().unwrap() = Some(Arc::new(loc));
}

pub fn choice() -> LangChoice {
    *CHOICE.read().unwrap()
}

fn localizer() -> Arc<Localizer> {
    if let Some(l) = CURRENT.read().unwrap().as_ref() {
        return l.clone();
    }
    set_choice(LangChoice::System);
    CURRENT.read().unwrap().clone().expect("language set")
}

fn format(b: &FluentBundle<FluentResource>, key: &str, args: Option<&FluentArgs>) -> Option<String> {
    let msg = b.get_message(key)?;
    let pattern = msg.value()?;
    let mut errors = Vec::new();
    Some(b.format_pattern(pattern, args, &mut errors).into_owned())
}

/// The text for `key` in the current language, falling back to English and
/// then to the key itself.
pub fn tr(key: &str) -> String {
    tr_args(key, &[])
}

/// Like `tr`, with values for the `{ $name }` places in the text.
pub fn tr_args(key: &str, args: &[(&str, String)]) -> String {
    let l = localizer();
    let mut fa = FluentArgs::new();
    for (k, v) in args {
        fa.set(*k, FluentValue::from(v.clone()));
    }
    let a = (!args.is_empty()).then_some(&fa);
    format(&l.bundle, key, a).or_else(|| format(&l.fallback, key, a)).unwrap_or_else(|| key.to_string())
}

/// `t!("key")` or `t!("key", name = value, ...)`: text in the current language.
#[macro_export]
macro_rules! t {
    ($key:expr) => {
        $crate::i18n::tr($key)
    };
    ($key:expr, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::tr_args($key, &[$((stringify!($name), ($value).to_string())),+])
    };
}

/// The program's settings folder (`%APPDATA%\KiCad 3Dxplorer` on Windows).
pub fn settings_dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("XDG_CONFIG_HOME")).map(PathBuf::from).or_else(|| {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))
    })?;
    Some(base.join("KiCad 3Dxplorer"))
}

/// Where the language choice is remembered.
fn settings_path() -> Option<PathBuf> {
    Some(settings_dir()?.join("settings.ini"))
}

/// The language choice saved by an earlier run.
pub fn load_choice() -> LangChoice {
    let Some(text) = settings_path().and_then(|p| std::fs::read_to_string(p).ok()) else { return LangChoice::System };
    for line in text.lines() {
        if let Some(v) = line.trim().strip_prefix("language=") {
            return match find(v.trim()) {
                Some(i) if v.trim() != "system" => LangChoice::Fixed(i),
                _ => LangChoice::System,
            };
        }
    }
    LangChoice::System
}

/// Remember the language choice for the next run.
pub fn save_choice(choice: LangChoice) {
    let Some(path) = settings_path() else { return };
    let value = match choice {
        LangChoice::System => "system",
        LangChoice::Fixed(i) => LANGUAGES[i].0,
    };
    // Keep any other settings in the file.
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = old.lines().filter(|l| !l.trim().starts_with("language=")).map(|l| l.to_string()).collect();
    lines.push(format!("language={value}"));
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&path, lines.join("\n") + "\n");
}
