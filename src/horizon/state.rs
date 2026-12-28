//! The Horizon glue: shared engine state behind a lock, file IO, and the
//! feedback throttle.

use std::sync::{Mutex, OnceLock, RwLock};

use crate::core::{self, Database};
use mod_api::{ConfigPath, ServerHost};

/// The mod id; also the checked file roots' folder (`ruclaims/…`).
pub(crate) const MOD_ID: &str = "ruclaims";
/// The server's database, under the world's mod data root.
pub(crate) const DATABASE_FILE: &str = "ruclaims/database.json";
/// The config file path as the config hooks name it.
pub(crate) const CONFIG_FILE: &str = "ruclaims/config.toml";
/// The marker tag inside `minecraft:custom_data`.
pub(crate) const MARKER_TAG: &str = "ruclaims_claim";

/// The engine state one server holds.
pub(crate) struct Engine {
    pub db: Database,
    /// Chat prefix the glue prepends (from config.toml).
    pub prefix: String,
    /// Claim size in blocks: half extents are derived from these.
    pub size_width: i64,
    pub size_length: i64,
    pub size_height: i64,
    /// The block the shipped recipe crafts (`minecraft:gold_block`).
    pub claim_block: String,
    pub loaded: bool,
    pub dirty: bool,
}

impl Engine {
    fn fresh() -> Self {
        Self {
            db: Database::default(),
            prefix: "[RuClaims] ".to_owned(),
            size_width: 32,
            size_length: 32,
            size_height: 32,
            claim_block: "minecraft:gold_block".to_owned(),
            loaded: false,
            dirty: false,
        }
    }

    /// Half extents along each axis (a 32 size spans 16 to each side).
    pub fn half_extents(&self) -> (i32, i32, i32) {
        (
            (self.size_width / 2).max(0) as i32,
            (self.size_height / 2).max(0) as i32,
            (self.size_length / 2).max(0) as i32,
        )
    }
}

pub(crate) fn engine() -> &'static RwLock<Engine> {
    static ENGINE: OnceLock<RwLock<Engine>> = OnceLock::new();
    ENGINE.get_or_init(|| RwLock::new(Engine::fresh()))
}

pub(crate) fn read<R>(f: impl FnOnce(&Engine) -> R) -> R {
    let guard = engine().read().unwrap_or_else(|e| e.into_inner());
    f(&guard)
}

pub(crate) fn write<R>(f: impl FnOnce(&mut Engine) -> R) -> R {
    let mut guard = engine().write().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

/// A UUID as our storage key: plain lowercase hex (32 digits).
pub(crate) fn uuid_key(uuid: u128) -> String {
    format!("{:032x}", uuid)
}

/// Unix seconds now.
pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The feedback throttle: one line per player per two seconds.
pub(crate) fn feedback_throttle() -> &'static Mutex<std::collections::BTreeMap<String, i64>> {
    static LAST: OnceLock<Mutex<std::collections::BTreeMap<String, i64>>> = OnceLock::new();
    LAST.get_or_init(|| Mutex::new(std::collections::BTreeMap::new()))
}

/// Whether `uuid` may hear another protection message right now.
pub(crate) fn may_warn(uuid: &str, now: i64) -> bool {
    let mut last = feedback_throttle()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let allowed = last.get(uuid).map(|t| now - *t >= 2).unwrap_or(true);
    if allowed {
        last.insert(uuid.to_owned(), now);
    }
    allowed
}

pub(crate) fn read_data_text(host: &dyn ServerHost, file: &str) -> Option<String> {
    let path = ConfigPath::new(file).ok()?;
    let bytes = host.world_data_files().read(&path).ok()?;
    String::from_utf8(bytes).ok()
}

pub(crate) fn write_data_text(host: &dyn ServerHost, file: &str, text: &str) -> Result<(), String> {
    let path =
        ConfigPath::new(file).map_err(|_| format!("invalid data file path '{}'", file))?;
    host.world_data_files()
        .write(&path, text.as_bytes())
        .map_err(|e| format!("cannot write '{}': {}", file, e))
}

/// Loads (or re-reads) the database from `database.json`.
pub(crate) fn load_database(host: &dyn ServerHost) -> Vec<String> {
    let mut notes: Vec<String> = Vec::new();
    write(|state| {
        let text = read_data_text(host, DATABASE_FILE);
        let db = match text.as_deref() {
            Some(text) if !text.trim().is_empty() => {
                match core::json::parse(text).and_then(|value| core::store::from_json(&value)) {
                    Ok(db) => {
                        notes.push(format!("loaded {} from the world data", DATABASE_FILE));
                        db
                    }
                    Err(e) => {
                        notes.push(format!(
                            "'{}' does not parse ({}); keeping the in-memory state",
                            DATABASE_FILE, e
                        ));
                        state.db.clone()
                    }
                }
            }
            _ => {
                notes.push(format!("no '{}' yet; starting fresh", DATABASE_FILE));
                state.dirty = true;
                Database::default()
            }
        };
        state.db = db;
        state.loaded = true;
    });
    notes
}

/// Saves the database when it changed; returns the line worth logging.
pub(crate) fn save_database(host: &dyn ServerHost) -> Option<String> {
    let text = read(|state| {
        if !state.dirty {
            return None;
        }
        Some(core::store::to_json(&state.db).to_string_compact())
    });
    let text = text?;
    match write_data_text(host, DATABASE_FILE, &text) {
        Ok(()) => {
            write(|state| state.dirty = false);
            Some(format!("saved {}", DATABASE_FILE))
        }
        Err(e) => Some(e),
    }
}

/// The shipped `config.toml` text (used when the file is missing).
pub(crate) fn default_config_toml() -> &'static str {
    crate::core::DEFAULT_CONFIG_TOML
}
