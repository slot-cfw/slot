use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::Mutex;

use libloading::Library;
use serde_json::{json, Value};

pub const LIB_ENV: &str = "SLOT_LIBGROUT";
pub const DATA_DIR: &str = "Config/grout";
pub const DEFINITION: &str = include_str!("firmware.toml");

#[derive(Clone, Debug, PartialEq)]
pub struct GroutError {
    pub code: String,
    pub message: String,
}

impl GroutError {
    pub fn new(code: &str, message: &str) -> GroutError {
        GroutError {
            code: code.to_string(),
            message: message.to_string(),
        }
    }

    pub fn is(&self, code: &str) -> bool {
        self.code == code
    }
}

impl std::fmt::Display for GroutError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

pub type Reply = Result<Value, GroutError>;

pub trait Engine: Send + Sync {
    fn call(&self, id: i64, method: &str, args: &Value) -> Reply;

    fn cancel(&self, id: i64);
}

pub fn envelope(text: &str) -> Reply {
    let parsed: Value = serde_json::from_str(text)
        .map_err(|e| GroutError::new("internal", &format!("unreadable reply: {e}")))?;
    if parsed["ok"].as_bool() == Some(true) {
        return Ok(parsed["result"].clone());
    }
    let error = &parsed["error"];
    Err(GroutError::new(
        error["code"].as_str().unwrap_or("internal"),
        error["message"].as_str().unwrap_or(""),
    ))
}

type OpenFn = unsafe extern "C" fn(*const c_char, *mut *mut c_char) -> usize;
type CallFn = unsafe extern "C" fn(usize, i64, *const c_char, *const c_char) -> *mut c_char;
type CancelFn = unsafe extern "C" fn(usize, i64);
type EventFn = extern "C" fn(*mut c_void, *const c_char);
type SetEventsFn = unsafe extern "C" fn(usize, Option<EventFn>, *mut c_void);
type FreeFn = unsafe extern "C" fn(*mut c_char);

pub struct Lib {
    handle: usize,
    call: CallFn,
    cancel: CancelFn,
    free: FreeFn,
}

type Events = Mutex<Sender<(i64, Value)>>;

extern "C" fn on_event(userdata: *mut c_void, event: *const c_char) {
    if userdata.is_null() || event.is_null() {
        return;
    }
    let events = unsafe { &*(userdata as *const Events) };
    let text = unsafe { CStr::from_ptr(event) }.to_string_lossy();
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return;
    };
    let id = value["call_id"].as_i64().unwrap_or(0);
    if let Ok(tx) = events.lock() {
        let _ = tx.send((id, value));
    }
}

impl Lib {
    pub fn open(path: &Path, options: &Value, events: Sender<(i64, Value)>) -> Result<Lib, String> {
        let lib = unsafe { Library::new(path) }.map_err(|e| format!("{}: {e}", path.display()))?;
        let lib: &'static Library = Box::leak(Box::new(lib));
        let sym = |name: &[u8]| -> Result<*const c_void, String> {
            unsafe { lib.get::<*const c_void>(name) }
                .map(|s| *s)
                .map_err(|e| format!("{}: {e}", String::from_utf8_lossy(name)))
        };
        let open: OpenFn = unsafe { std::mem::transmute(sym(b"grout_open\0")?) };
        let call: CallFn = unsafe { std::mem::transmute(sym(b"grout_call\0")?) };
        let cancel: CancelFn = unsafe { std::mem::transmute(sym(b"grout_cancel\0")?) };
        let set_events: SetEventsFn =
            unsafe { std::mem::transmute(sym(b"grout_set_event_callback\0")?) };
        let free: FreeFn = unsafe { std::mem::transmute(sym(b"grout_free\0")?) };
        let options = CString::new(options.to_string()).map_err(|e| e.to_string())?;
        let mut error: *mut c_char = std::ptr::null_mut();
        let handle = unsafe { open(options.as_ptr(), &mut error) };
        if handle == 0 {
            let text = match error.is_null() {
                true => "grout_open failed".to_string(),
                false => take(free, error),
            };
            return Err(match envelope(&text) {
                Err(e) => e.to_string(),
                Ok(_) => text,
            });
        }
        let events: &'static Events = Box::leak(Box::new(Mutex::new(events)));
        unsafe {
            set_events(
                handle,
                Some(on_event),
                events as *const Events as *mut c_void,
            )
        };
        Ok(Lib {
            handle,
            call,
            cancel,
            free,
        })
    }
}

fn take(free: FreeFn, p: *mut c_char) -> String {
    let text = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    unsafe { free(p) };
    text
}

impl Engine for Lib {
    fn call(&self, id: i64, method: &str, args: &Value) -> Reply {
        let (Ok(method), Ok(args)) = (CString::new(method), CString::new(args.to_string())) else {
            return Err(GroutError::new("bad_request", "nul in a call"));
        };
        let out = unsafe { (self.call)(self.handle, id, method.as_ptr(), args.as_ptr()) };
        if out.is_null() {
            return Err(GroutError::new("internal", "no reply"));
        }
        envelope(&take(self.free, out))
    }

    fn cancel(&self, id: i64) {
        unsafe { (self.cancel)(self.handle, id) };
    }
}

pub fn lib_candidates(root: &Path) -> Vec<PathBuf> {
    if let Some(named) = std::env::var_os(LIB_ENV) {
        return vec![PathBuf::from(named)];
    }
    let name = format!("libgrout.{}", std::env::consts::DLL_EXTENSION);
    let mut paths = vec![root.join("System").join(&name)];
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        paths.push(dir.join(&name));
        paths.push(dir.join("vendor").join(&name));
    }
    paths.push(Path::new("vendor").join(&name));
    paths
}

pub fn options(root: &Path) -> Value {
    json!({
        "data_dir": root.join(DATA_DIR).to_string_lossy(),
        "firmware": { "definition": DEFINITION },
        "env": { "SLOT_ROOT": root.to_string_lossy() },
        "client": { "name": "slot", "version": crate::build_info::Build::current().version },
    })
}

pub fn open(root: &Path, events: Sender<(i64, Value)>) -> Result<Lib, String> {
    let path = lib_candidates(root)
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| "libgrout not found".to_string())?;
    std::fs::create_dir_all(root.join(DATA_DIR)).map_err(|e| e.to_string())?;
    Lib::open(&path, &options(root), events)
}
