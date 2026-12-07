//! The WKWebView of the window on macOS: settings no public API offers, looked up at
//! runtime and skipped when missing.

use std::ffi::{CStr, c_char, c_void};

use tauri::{Runtime, WebviewWindow};

type Id = *mut c_void;
type Sel = *const c_void;

unsafe extern "C" {
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_msgSend();
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// `RTLD_DEFAULT`: `dlsym` searches every image loaded in the process.
const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

/// WebKit's `kWKCacheModelDocumentViewer`: no cache of what the page no longer shows.
const DOCUMENT_VIEWER: u32 = 0;

/// Frees a picture's pixels as soon as no screen shows it: WebKit's default cache model
/// keeps them decoded for a page it may show again, 70 MB after a visit of every screen
/// (WP-100). A WebKit without the call is left as it is.
pub fn release_pictures<R: Runtime>(window: &WebviewWindow<R>) {
    // SAFETY: the symbol, when present, is WebKit's `WKContextSetCacheModel(WKContextRef,
    // WKCacheModel)`, and a `WKProcessPool` is its `WKContextRef`.
    let set = unsafe { dlsym(RTLD_DEFAULT, c"WKContextSetCacheModel".as_ptr()) };
    if set.is_null() {
        return;
    }
    let set = unsafe { std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Id, u32)>(set) };
    let _ = window.with_webview(move |platform| unsafe {
        let configuration = send_id(platform.inner(), c"configuration");
        set(send_id(configuration, c"processPool"), DOCUMENT_VIEWER);
    });
}

/// Lets the window draw while other windows cover it, as it would in front: a measuring
/// tour runs in the background, where WebKit would stop drawing and decoding its pictures.
/// A WebKit without the setting is left as it is.
pub fn keep_drawing<R: Runtime>(window: &WebviewWindow<R>) {
    type SetBool = unsafe extern "C" fn(Id, Sel, bool);
    let _ = window.with_webview(|platform| unsafe {
        let view = platform.inner();
        let selector = sel_registerName(c"_setWindowOcclusionDetectionEnabled:".as_ptr());
        if !responds(view, selector) {
            return;
        }
        // SAFETY: `view` is the WKWebView, whose `_setWindowOcclusionDetectionEnabled:`
        // takes one BOOL; `objc_msgSend` is called with that exact signature.
        let send = std::mem::transmute::<unsafe extern "C" fn(), SetBool>(objc_msgSend);
        send(view, selector, false);
    });
}

/// Whether `object` answers `selector`.
///
/// # Safety
/// `object` is an Objective-C object.
unsafe fn responds(object: Id, selector: Sel) -> bool {
    // `BOOL` is a signed char on Intel and a bool on Apple silicon: both fit an `i8`.
    type RespondsTo = unsafe extern "C" fn(Id, Sel, Sel) -> i8;
    unsafe {
        let send = std::mem::transmute::<unsafe extern "C" fn(), RespondsTo>(objc_msgSend);
        send(
            object,
            sel_registerName(c"respondsToSelector:".as_ptr()),
            selector,
        ) != 0
    }
}

/// Sends `selector`, which takes no argument and returns an object, to `object`.
///
/// # Safety
/// `object` responds to `selector` with that signature.
unsafe fn send_id(object: Id, selector: &CStr) -> Id {
    type Send = unsafe extern "C" fn(Id, Sel) -> Id;
    unsafe {
        let send = std::mem::transmute::<unsafe extern "C" fn(), Send>(objc_msgSend);
        send(object, sel_registerName(selector.as_ptr()))
    }
}
