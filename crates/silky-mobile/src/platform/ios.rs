//! On iOS: UIKit's document picker, alert, pasteboard and safe area. Every
//! function here is called on the main thread; only the picked [`Source`]
//! is used on another.

use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::ptr::NonNull;

use block2::{RcBlock, StackBlock};
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyClass, AnyObject, ProtocolObject};
use objc2::{declare_class, msg_send, msg_send_id, mutability, sel, ClassType, DeclaredClass};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSDictionary, NSError, NSFileCoordinator,
    NSFileCoordinatorReadingOptions, NSLocale, NSNumber, NSObject, NSObjectProtocol, NSString,
    NSURL,
};
use objc2_ui_kit::{
    UIAlertAction, UIAlertActionStyle, UIAlertController, UIAlertControllerStyle, UIApplication,
    UIDevice, UIDocumentPickerDelegate, UIDocumentPickerViewController, UIInterfaceOrientation,
    UIInterfaceOrientationMask, UIPasteboard, UITextField, UIUserInterfaceIdiom, UIView,
    UIViewController, UIWindow,
};
use objc2_uniform_type_identifiers::{UTTypeFolder, UTTypeItem};
use winit::platform::ios::{ValidOrientations, WindowExtIOS};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use super::{Insets, Orientation, Pick, Picked, Typed};
use crate::import::{Item, Local, Source};

/// The pickers the add page offers.
pub const PICKERS: &[Pick] = &[Pick::Any];

thread_local! {
    static ORIENTATION: Cell<Option<Orientation>> = const { Cell::new(None) };
    // The picker only holds its delegate weakly.
    static DELEGATE: RefCell<Option<Retained<PickerDelegate>>> = const { RefCell::new(None) };
    static PICKED: RefCell<Option<Retained<NSURL>>> = const { RefCell::new(None) };
    // Held here rather than by the buttons' blocks, which the alert owns.
    static ALERT: RefCell<Option<Retained<UIAlertController>>> = const { RefCell::new(None) };
    static TYPED: RefCell<Option<Typed>> = const { RefCell::new(None) };
}

fn ui_window(window: &Window) -> Option<Retained<UIWindow>> {
    MainThreadMarker::new()?;
    let handle = window.window_handle().ok()?;
    let RawWindowHandle::UiKit(h) = handle.as_raw() else {
        return None;
    };
    // SAFETY: winit's handle points at its live UIView, which outlives the
    // borrow of the window, and we are on the main thread.
    let view: &UIView = unsafe { h.ui_view.cast::<UIView>().as_ref() };
    view.window()
}

/// The controller to present on: the last of those already presented.
fn top_controller(window: &Window) -> Option<Retained<UIViewController>> {
    let mut top = ui_window(window)?.rootViewController()?;
    // SAFETY: plain getters, on the main thread.
    while let Some(next) = unsafe { top.presentedViewController() } {
        // SAFETY: as above.
        if unsafe { next.isBeingDismissed() } {
            break;
        }
        top = next;
    }
    Some(top)
}

fn is_tablet(mtm: MainThreadMarker) -> bool {
    UIDevice::currentDevice(mtm).userInterfaceIdiom() == UIUserInterfaceIdiom::Pad
}

pub fn insets(window: &Window) -> Insets {
    let Some(w) = ui_window(window) else {
        return Insets::default();
    };
    let i = w.safeAreaInsets();
    let s = window.scale_factor();
    Insets {
        left: (i.left * s) as f32,
        top: (i.top * s) as f32,
        right: (i.right * s) as f32,
        bottom: (i.bottom * s) as f32,
    }
}

/// Whether the camera's cutout is on the right of a window on its side;
/// `None` without one, or when it is not known.
pub fn camera_on_right(window: &Window) -> Option<bool> {
    let mtm = MainThreadMarker::new()?;
    if is_tablet(mtm) {
        return None;
    }
    let w = ui_window(window)?;
    let i = w.safeAreaInsets();
    if i.left <= 0.0 && i.right <= 0.0 {
        return None;
    }
    // SAFETY: plain getters, on the main thread.
    let o = unsafe { w.windowScene()?.interfaceOrientation() };
    // "Landscape right" has the home button's side on the right, so the top
    // of the phone is on the left.
    match o {
        UIInterfaceOrientation::LandscapeRight => Some(false),
        UIInterfaceOrientation::LandscapeLeft => Some(true),
        _ => None,
    }
}

pub fn set_orientation(window: &Window, o: Orientation) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    if ORIENTATION.get() == Some(o) {
        return;
    }
    let Some(w) = ui_window(window) else {
        return;
    };
    ORIENTATION.set(Some(o));
    // An iPad's screen has room for a game either way up, and since iPadOS 26
    // asking it to turn leaves the app in a small window.
    let (valid, mask) = match o {
        _ if is_tablet(mtm) => (
            ValidOrientations::LandscapeAndPortrait,
            UIInterfaceOrientationMask::All,
        ),
        Orientation::Game => (
            ValidOrientations::Landscape,
            UIInterfaceOrientationMask::Landscape,
        ),
        Orientation::Pages => (
            ValidOrientations::Portrait,
            UIInterfaceOrientationMask::Portrait,
        ),
    };
    window.set_valid_orientations(valid);
    request_rotation(&w, mask);
    // SAFETY: a plain setter, on the main thread.
    unsafe { UIApplication::sharedApplication(mtm).setIdleTimerDisabled(o == Orientation::Game) };
}

/// From iOS 16 a change of the allowed orientations does not turn the screen
/// by itself; the scene has to be asked.
fn request_rotation(window: &UIWindow, mask: UIInterfaceOrientationMask) {
    // SAFETY: a plain getter, on the main thread.
    let Some(scene) = (unsafe { window.windowScene() }) else {
        return;
    };
    if !scene.respondsToSelector(sel!(requestGeometryUpdateWithPreferences:errorHandler:)) {
        return;
    }
    if let Some(root) = window.rootViewController() {
        // SAFETY: there since iOS 16, like the method checked above; no
        // arguments and no result.
        unsafe {
            let _: () = msg_send![&root, setNeedsUpdateOfSupportedInterfaceOrientations];
        }
    }
    // Looked up by name so that iOS 15 does not need the class to load.
    let Some(class) = AnyClass::get("UIWindowSceneGeometryPreferencesIOS") else {
        return;
    };
    // SAFETY: the class's designated initialiser takes an orientation mask
    // and returns an owned object.
    let prefs: Option<Retained<AnyObject>> = unsafe {
        let this: objc2::rc::Allocated<AnyObject> = msg_send_id![class, alloc];
        msg_send_id![this, initWithInterfaceOrientations: mask]
    };
    let Some(prefs) = prefs else {
        return;
    };
    let failed = RcBlock::new(|e: NonNull<NSError>| {
        // SAFETY: UIKit passes a valid error for the length of the call.
        let e = unsafe { e.as_ref() };
        eprintln!("cannot turn the screen: {}", e.localizedDescription());
    });
    // SAFETY: the selector was checked, the arguments are the preferences
    // object it takes and a block of its error handler's type.
    unsafe {
        let _: () = msg_send![
            &scene,
            requestGeometryUpdateWithPreferences: &*prefs,
            errorHandler: &*failed
        ];
    }
}

declare_class!(
    struct PickerDelegate;

    // SAFETY: NSObject has no rules for subclasses, and there is no Drop.
    unsafe impl ClassType for PickerDelegate {
        type Super = NSObject;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "SilkyPickerDelegate";
    }

    impl DeclaredClass for PickerDelegate {}

    unsafe impl NSObjectProtocol for PickerDelegate {}

    unsafe impl UIDocumentPickerDelegate for PickerDelegate {
        #[method(documentPicker:didPickDocumentsAtURLs:)]
        fn did_pick(&self, _picker: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
            // SAFETY: the array is not changed while we read it.
            let url = unsafe { urls.firstObject() };
            if let Some(url) = url {
                PICKED.set(Some(url));
            }
        }
    }
);

impl PickerDelegate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(());
        // SAFETY: NSObject's init.
        unsafe { msg_send_id![super(this), init] }
    }
}

/// Opens the system's file picker; [`picked`] has the answer later.
pub fn pick(window: &Window, _what: Pick) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(top) = top_controller(window) else {
        return eprintln!("no view to show the file picker on");
    };
    let delegate =
        DELEGATE.with_borrow_mut(|d| d.get_or_insert_with(|| PickerDelegate::new(mtm)).clone());
    // SAFETY: the types are constants of the system's framework; the picker
    // is set up and presented on the main thread, and its delegate is kept
    // alive in DELEGATE.
    unsafe {
        // Item covers any file, disc images included.
        let types = NSArray::from_slice(&[UTTypeFolder, UTTypeItem]);
        let picker = UIDocumentPickerViewController::initForOpeningContentTypes_asCopy(
            mtm.alloc(),
            &types,
            false,
        );
        picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        picker.setAllowsMultipleSelection(false);
        picker.setShouldShowFileExtensions(true);
        top.presentViewController_animated_completion(&picker, true, None);
    }
}

/// What was picked since the last call.
pub fn picked() -> Option<Picked> {
    let url = PICKED.take()?;
    // SAFETY: a plain getter.
    let name = unsafe { url.lastPathComponent() }?.to_string();
    Some(Picked {
        name,
        source: Box::new(Scoped {
            url: Url(url),
            access: None,
            dir: false,
        }),
    })
}

struct Url(Retained<NSURL>);

// SAFETY: NSURL is immutable and thread safe, its security scope included.
unsafe impl Send for Url {}

/// What the picker gave: outside the app's folder, so it is read with the
/// system's permission and through a file coordinator.
struct Scoped {
    url: Url,
    /// Whether access was started and needs stopping; `None` before asking.
    access: Option<bool>,
    dir: bool,
}

impl Drop for Scoped {
    fn drop(&mut self) {
        if self.access == Some(true) {
            // SAFETY: balances the one successful start.
            unsafe { self.url.0.stopAccessingSecurityScopedResource() };
        }
    }
}

fn ns_error(e: &NSError) -> io::Error {
    io::Error::other(e.localizedDescription().to_string())
}

/// Runs `read` on the path of `url` under a file coordinator, which first
/// has the file fetched if it is only in the cloud.
fn coordinated<T>(url: &NSURL, read: impl Fn(PathBuf) -> io::Result<T>) -> io::Result<T> {
    // SAFETY: `+new` gives an owned coordinator with no presenter.
    let coordinator: Retained<NSFileCoordinator> =
        unsafe { msg_send_id![NSFileCoordinator::class(), new] };
    let result = Cell::new(None);
    let accessor = StackBlock::new(|at: NonNull<NSURL>| {
        // SAFETY: the coordinator passes a valid URL for the length of the
        // call.
        let path = unsafe { at.as_ref().path() };
        result.set(Some(match path {
            Some(p) => read(PathBuf::from(p.to_string())),
            None => Err(io::Error::other("not a file")),
        }));
    });
    let mut error = None;
    // SAFETY: the accessor is run before the call returns, so what it
    // borrows is still there.
    unsafe {
        coordinator.coordinateReadingItemAtURL_options_error_byAccessor(
            url,
            NSFileCoordinatorReadingOptions(0),
            Some(&mut error),
            &accessor,
        );
    }
    match (result.take(), error) {
        (Some(r), _) => r,
        (None, Some(e)) => Err(ns_error(&e)),
        (None, None) => Err(io::Error::other("cannot read the file")),
    }
}

/// Files that are only in iCloud show as hidden `.name.icloud` stubs, which
/// the plain walk skips; list them by their own names, so that opening them
/// fetches them.
fn cloud_stubs(dir: &Path, under: &str, items: &mut Vec<Item>) -> io::Result<()> {
    for e in fs::read_dir(dir)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().into_owned();
        if e.file_type()?.is_dir() {
            if !name.starts_with('.') {
                cloud_stubs(&e.path(), &format!("{under}{name}/"), items)?;
            }
        } else if let Some(real) = name
            .strip_prefix('.')
            .and_then(|n| n.strip_suffix(".icloud"))
        {
            items.push(Item {
                path: format!("{under}{real}"),
                size: stub_size(&e.path()).unwrap_or(0),
            });
        }
    }
    Ok(())
}

/// The size of the file a stub stands for, which is a property list.
fn stub_size(stub: &Path) -> Option<u64> {
    let path = NSString::from_str(stub.to_str()?);
    // SAFETY: reads a property list into an immutable dictionary; nil when
    // it is not one.
    let dict: Option<Retained<NSDictionary<NSString, AnyObject>>> = unsafe {
        msg_send_id![NSDictionary::<NSString, AnyObject>::class(), dictionaryWithContentsOfFile: &*path]
    };
    let value = dict?;
    // SAFETY: the dictionary is immutable.
    let value = unsafe { value.objectForKey(&NSString::from_str("NSURLFileSizeKey")) }?;
    // SAFETY: isKindOfClass is checked before the cast.
    unsafe {
        let is_number: bool = msg_send![&value, isKindOfClass: NSNumber::class()];
        is_number.then(|| Retained::cast::<NSNumber>(value).as_u64())
    }
}

impl Source for Scoped {
    fn items(&mut self) -> io::Result<Vec<Item>> {
        autoreleasepool(|_| {
            if self.access.is_none() {
                // SAFETY: stopped again in Drop if it succeeds. It fails for
                // what needs no permission, so that is not an error.
                self.access = Some(unsafe { self.url.0.startAccessingSecurityScopedResource() });
            }
            let (dir, items) = coordinated(&self.url.0, |path| {
                let dir = path.is_dir();
                let mut items = Local { path: path.clone() }.items()?;
                if dir {
                    cloud_stubs(&path, "", &mut items)?;
                }
                Ok((dir, items))
            })?;
            self.dir = dir;
            Ok(items)
        })
    }

    fn open(&mut self, item: &Item) -> io::Result<Box<dyn Read>> {
        autoreleasepool(|_| {
            let url = if self.dir {
                // SAFETY: builds a new URL; the old one is not changed.
                unsafe {
                    self.url
                        .0
                        .URLByAppendingPathComponent(&NSString::from_str(&item.path))
                }
                .ok_or_else(|| io::Error::other("not a file"))?
            } else {
                self.url.0.clone()
            };
            coordinated(&url, |path| Local { path }.open(item))
        })
    }
}

/// Asks for a line of text with the system's keyboard; [`typed`] has the
/// answer later. `ok` and `cancel` label the buttons.
pub fn ask_text(window: &Window, title: &str, initial: &str, ok: &str, cancel: &str) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    // SAFETY: a plain getter, on the main thread.
    let up = ALERT.with_borrow(|a| {
        a.as_ref()
            .is_some_and(|a| unsafe { a.presentingViewController() }.is_some())
    });
    if up {
        return;
    }
    let Some(top) = top_controller(window) else {
        return eprintln!("no view to ask for text on");
    };
    TYPED.set(None);
    let initial = NSString::from_str(initial);
    let fill = RcBlock::new(move |field: NonNull<UITextField>| {
        // SAFETY: UIKit passes the new field, on the main thread.
        unsafe { field.as_ref().setText(Some(&initial)) };
    });
    let done = RcBlock::new(|_: NonNull<UIAlertAction>| {
        let Some(alert) = ALERT.take() else {
            return;
        };
        // SAFETY: the alert and its field are read on the main thread.
        let text = unsafe {
            alert
                .textFields()
                .and_then(|f| f.firstObject())
                .and_then(|f| f.text())
        };
        TYPED.set(Some(Typed::Text(
            text.map(|t| t.to_string()).unwrap_or_default(),
        )));
    });
    let cancelled = RcBlock::new(|_: NonNull<UIAlertAction>| {
        ALERT.take();
        TYPED.set(Some(Typed::Cancelled));
    });
    // SAFETY: built and presented on the main thread; the blocks have the
    // handlers' types and are copied by UIKit.
    unsafe {
        let alert = UIAlertController::alertControllerWithTitle_message_preferredStyle(
            Some(&NSString::from_str(title)),
            None,
            UIAlertControllerStyle::Alert,
            mtm,
        );
        alert.addTextFieldWithConfigurationHandler(Some(&fill));
        alert.addAction(&UIAlertAction::actionWithTitle_style_handler(
            Some(&NSString::from_str(cancel)),
            UIAlertActionStyle::Cancel,
            Some(&cancelled),
            mtm,
        ));
        alert.addAction(&UIAlertAction::actionWithTitle_style_handler(
            Some(&NSString::from_str(ok)),
            UIAlertActionStyle::Default,
            Some(&done),
            mtm,
        ));
        ALERT.set(Some(alert.clone()));
        top.presentViewController_animated_completion(&alert, true, None);
    }
}

/// The answer since the last call.
pub fn typed() -> Option<Typed> {
    TYPED.take()
}

pub fn copy_text(_window: &Window, text: &str) {
    if MainThreadMarker::new().is_none() {
        return;
    }
    // SAFETY: the general pasteboard, on the main thread.
    unsafe { UIPasteboard::generalPasteboard().setString(Some(&NSString::from_str(text))) };
}

/// The system's first language, as in `zh-Hans-CN` or `en`.
pub fn language() -> String {
    // SAFETY: returns an immutable array of strings.
    let all = unsafe { NSLocale::preferredLanguages() };
    // SAFETY: the array is not changed while we read it.
    let first = unsafe { all.firstObject() };
    first.map(|s| s.to_string()).unwrap_or_default()
}
