//! On Android: what is needed goes through `MainActivity` by JNI. Its
//! methods move to the UI thread themselves where they have to.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::FromRawFd;
use std::sync::{Mutex, PoisonError};

use jni::errors::{Error, Result as JniResult};
use jni::objects::{GlobalRef, JIntArray, JObject, JString, JThrowable, JValue};
use jni::{JNIEnv, JavaVM};
use winit::platform::android::activity::AndroidApp;
use winit::window::Window;

use super::{Insets, Orientation, Pick, Picked, Typed};
use crate::import::{Item, Source};

/// The pickers the add page offers.
pub const PICKERS: &[Pick] = &[Pick::Folder, Pick::File];

/// Holding the app also keeps its reference to the activity alive.
static APP: Mutex<Option<AndroidApp>> = Mutex::new(None);

/// Must be called before anything else here; again for a new activity.
pub fn init(app: &AndroidApp) {
    *APP.lock().unwrap_or_else(PoisonError::into_inner) = Some(app.clone());
}

/// The virtual machine and our own reference to the activity.
fn activity() -> Option<(JavaVM, GlobalRef)> {
    let app = APP.lock().unwrap_or_else(PoisonError::into_inner).clone()?;
    let raw = app.activity_as_ptr() as jni::sys::jobject;
    if raw.is_null() {
        return None;
    }
    // SAFETY: the pointer is the process's JavaVM, as android-activity has it.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }
        .map_err(|e| eprintln!("no Java: {e}"))
        .ok()?;
    let global = {
        let env = vm
            .attach_current_thread_permanently()
            .map_err(|e| eprintln!("no Java: {e}"))
            .ok()?;
        // SAFETY: `raw` is a global reference that lives as long as `app`, and
        // a `JObject` does not delete it when dropped.
        let object = unsafe { JObject::from_raw(raw) };
        env.new_global_ref(&object)
            .map_err(|e| eprintln!("no activity: {e}"))
            .ok()?
    };
    Some((vm, global))
}

/// Runs `f` on this thread; a Java exception is cleared and its message
/// returned.
fn call<T>(
    vm: &JavaVM,
    activity: &GlobalRef,
    f: impl FnOnce(&mut JNIEnv, &JObject) -> JniResult<T>,
) -> Result<T, String> {
    // Threads stay attached until they end, so local references are freed by
    // the frame and not by detaching.
    let mut env = vm
        .attach_current_thread_permanently()
        .map_err(|e| e.to_string())?;
    let mut thrown = None;
    let r: JniResult<T> = env.with_local_frame(16, |env| {
        let r = f(env, activity.as_obj());
        if env.exception_check().unwrap_or(false) {
            thrown = Some(take_exception(env));
        }
        r
    });
    r.map_err(|e| match (thrown, e) {
        (Some(message), _) => message,
        (None, e) => e.to_string(),
    })
}

/// Clears the pending exception and says what it was.
fn take_exception(env: &mut JNIEnv) -> String {
    let e: Option<JThrowable> = env.exception_occurred().ok();
    // Printed by Java with the stack, for logcat.
    let _ = env.exception_describe();
    let _ = env.exception_clear();
    let message = e.and_then(|e| {
        let text = env
            .call_method(&e, "getMessage", "()Ljava/lang/String;", &[])
            .and_then(|v| v.l())
            .ok()?;
        let text = if text.is_null() {
            env.call_method(&e, "toString", "()Ljava/lang/String;", &[])
                .and_then(|v| v.l())
                .ok()?
        } else {
            text
        };
        string(env, text).ok().flatten()
    });
    let _ = env.exception_clear();
    message.unwrap_or_else(|| "Java exception".into())
}

fn with<T>(f: impl FnOnce(&mut JNIEnv, &JObject) -> JniResult<T>) -> Option<T> {
    let (vm, activity) = activity()?;
    call(&vm, &activity, f)
        .map_err(|e| eprintln!("Java: {e}"))
        .ok()
}

fn string(env: &mut JNIEnv, object: JObject) -> JniResult<Option<String>> {
    if object.is_null() {
        return Ok(None);
    }
    let s = JString::from(object);
    let s: String = env.get_string(&s)?.into();
    Ok(Some(s))
}

/// Calls a method of the activity that returns a string or null.
fn get_string(name: &str) -> Option<String> {
    with(|env, activity| {
        let v = env
            .call_method(activity, name, "()Ljava/lang/String;", &[])?
            .l()?;
        string(env, v)
    })
    .flatten()
}

pub fn insets(_window: &Window) -> Insets {
    let edges = with(|env, activity| {
        let v = env.call_method(activity, "insets", "()[I", &[])?.l()?;
        if v.is_null() {
            return Err(Error::NullPtr("insets"));
        }
        let mut edges = [0i32; 4];
        env.get_int_array_region(JIntArray::from(v), 0, &mut edges)?;
        Ok(edges)
    });
    let [left, top, right, bottom] = edges.unwrap_or_default().map(|v| v as f32);
    Insets {
        left,
        top,
        right,
        bottom,
    }
}

/// Whether the camera's cutout is on the right of a window on its side;
/// `None` without one, or when it is not known.
pub fn camera_on_right(_window: &Window) -> Option<bool> {
    match with(|env, activity| env.call_method(activity, "cutoutRight", "()I", &[])?.i())? {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

pub fn set_orientation(_window: &Window, o: Orientation) {
    let game = JValue::from(o == Orientation::Game);
    with(|env, activity| env.call_method(activity, "setGame", "(Z)V", &[game])?.v());
}

/// Opens the system's file picker; [`picked`] has the answer later.
pub fn pick(_window: &Window, what: Pick) {
    let folder = JValue::from(what != Pick::File);
    with(|env, activity| env.call_method(activity, "pick", "(Z)V", &[folder])?.v());
}

/// What was picked since the last call.
pub fn picked() -> Option<Picked> {
    let answer = get_string("picked")?;
    let mut parts = answer.splitn(3, '\n');
    let tree = parts.next()? == "T";
    let name = parts.next()?.to_string();
    let uri = parts.next()?.to_string();
    let (vm, activity) = activity()?;
    let source = Documents {
        vm,
        activity,
        uri,
        tree,
        name: name.clone(),
        files: HashMap::new(),
    };
    Some(Picked {
        name,
        source: Box::new(source),
    })
}

/// A picked document or tree, read through the content resolver.
struct Documents {
    vm: JavaVM,
    /// Its own reference: a copy may outlast the activity it was picked in.
    activity: GlobalRef,
    uri: String,
    tree: bool,
    name: String,
    /// Each listed path's document.
    files: HashMap<String, String>,
}

impl Source for Documents {
    fn items(&mut self) -> io::Result<Vec<Item>> {
        let (uri, tree) = (&self.uri, self.tree);
        let listing = call(&self.vm, &self.activity, |env, activity| {
            let uri = env.new_string(uri)?;
            let v = env
                .call_method(
                    activity,
                    "list",
                    "(Ljava/lang/String;Z)Ljava/lang/String;",
                    &[JValue::from(&uri), JValue::from(tree)],
                )?
                .l()?;
            string(env, v)
        })
        .map_err(io::Error::other)?
        .ok_or_else(|| io::Error::other("no listing"))?;
        self.files.clear();
        let mut items = Vec::new();
        for line in listing.split('\n') {
            let mut parts = line.splitn(3, '\t');
            let (Some(size), Some(uri), Some(path)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            // A picked file goes by the name it was picked under.
            let path = if self.tree { path } else { &self.name }.to_string();
            self.files.insert(path.clone(), uri.to_string());
            items.push(Item {
                path,
                size: size.parse().unwrap_or(0),
            });
        }
        Ok(items)
    }

    fn open(&mut self, item: &Item) -> io::Result<Box<dyn Read>> {
        let uri = self
            .files
            .get(&item.path)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        let fd = call(&self.vm, &self.activity, |env, activity| {
            let uri = env.new_string(uri)?;
            env.call_method(
                activity,
                "openFd",
                "(Ljava/lang/String;)I",
                &[JValue::from(&uri)],
            )?
            .i()
        })
        .map_err(io::Error::other)?;
        if fd < 0 {
            return Err(io::Error::other("the file cannot be opened"));
        }
        // SAFETY: Java detached the descriptor, so the `File` is its only owner.
        Ok(Box::new(unsafe { File::from_raw_fd(fd) }))
    }
}

/// Asks for a line of text with the system's keyboard; [`typed`] has the
/// answer later. `ok` and `cancel` label the buttons.
pub fn ask_text(_window: &Window, title: &str, initial: &str, ok: &str, cancel: &str) {
    with(|env, activity| {
        let title = env.new_string(title)?;
        let initial = env.new_string(initial)?;
        let ok = env.new_string(ok)?;
        let cancel = env.new_string(cancel)?;
        env.call_method(
            activity,
            "askText",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            &[
                JValue::from(&title),
                JValue::from(&initial),
                JValue::from(&ok),
                JValue::from(&cancel),
            ],
        )?
        .v()
    });
}

/// The answer since the last call.
pub fn typed() -> Option<Typed> {
    let answer = get_string("typed")?;
    Some(match answer.strip_prefix('T') {
        Some(text) => Typed::Text(text.to_string()),
        None => Typed::Cancelled,
    })
}

pub fn copy_text(_window: &Window, text: &str) {
    with(|env, activity| {
        let text = env.new_string(text)?;
        env.call_method(
            activity,
            "copyText",
            "(Ljava/lang/String;)V",
            &[JValue::from(&text)],
        )?
        .v()
    });
}

/// The system's first language, as in `zh-Hans-CN` or `en`.
pub fn language() -> String {
    get_string("language").unwrap_or_default()
}
