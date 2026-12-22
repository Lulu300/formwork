//! The WKWebView of the window on macOS: settings no public API offers, looked up at
//! runtime and skipped when missing.

use std::ffi::{CStr, c_char, c_void};

use tauri::{Runtime, WebviewWindow};

type Id = *mut c_void;
type Sel = *const c_void;

unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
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
pub(super) fn release_pictures<R: Runtime>(window: &WebviewWindow<R>) {
    // SAFETY: RTLD_DEFAULT is the macOS lookup handle and the symbol is NUL-terminated.
    let set = unsafe { dlsym(RTLD_DEFAULT, c"WKContextSetCacheModel".as_ptr()) };
    if set.is_null() {
        return;
    }
    // SAFETY: the non-null WebKit symbol has C signature (WKContextRef, WKCacheModel),
    // a pointer and a 32-bit unsigned value. WebKit remains loaded with the view.
    let set = unsafe { std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Id, u32)>(set) };
    // SAFETY: Tauri lends a live WKWebView on its thread. Both getters return objects
    // without arguments, and the configuration's WKProcessPool is the WKContextRef.
    let _ = window.with_webview(move |platform| unsafe {
        let configuration = send_id(platform.inner(), c"configuration");
        set(send_id(configuration, c"processPool"), DOCUMENT_VIEWER);
    });
}

/// Makes the app's shared URL cache keep nothing, in memory or on disk: the window loads
/// only local pages, which WebKit fetches through its own processes, so the cache Foundation
/// keeps by default (512 KB in memory, 10 MB on disk) would only hold what the app process
/// itself fetches through Foundation.
pub(super) fn cap_url_cache() {
    type SetCapacity = unsafe extern "C" fn(Id, Sel, usize);
    // SAFETY: the class name is NUL-terminated; `+[NSURLCache sharedURLCache]` takes no
    // argument and returns the shared cache, and both setters take one NSUInteger, which
    // is `usize` on 64-bit macOS. NSURLCache is thread-safe.
    unsafe {
        let class = objc_getClass(c"NSURLCache".as_ptr());
        if class.is_null() {
            return;
        }
        let cache = send_id(class, c"sharedURLCache");
        if cache.is_null() {
            return;
        }
        let set = std::mem::transmute::<unsafe extern "C" fn(), SetCapacity>(objc_msgSend);
        set(cache, sel_registerName(c"setMemoryCapacity:".as_ptr()), 0);
        set(cache, sel_registerName(c"setDiskCapacity:".as_ptr()), 0);
    }
}

/// Lets the window draw while other windows cover it, as it would in front: a measuring
/// tour runs in the background, where WebKit would stop drawing and decoding its pictures.
/// A WebKit without the setting is left as it is.
pub(crate) fn keep_drawing<R: Runtime>(window: &WebviewWindow<R>) {
    type SetBool = unsafe extern "C" fn(Id, Sel, bool);
    // SAFETY: Tauri lends a live WKWebView on its thread. The selector name is
    // NUL-terminated and we check the view implements the one-BOOL setter before use.
    let _ = window.with_webview(|platform| unsafe {
        let view = platform.inner();
        let selector = sel_registerName(c"_setWindowOcclusionDetectionEnabled:".as_ptr());
        if !responds(view, selector) {
            return;
        }
        let send = std::mem::transmute::<unsafe extern "C" fn(), SetBool>(objc_msgSend);
        send(view, selector, false);
    });
}

/// Whether `object` answers `selector`.
///
/// # Safety
/// `object` is a live NSObject and `selector` is registered with the runtime.
unsafe fn responds(object: Id, selector: Sel) -> bool {
    type RespondsTo = unsafe extern "C" fn(Id, Sel, Sel) -> i8;
    // SAFETY: NSObject's respondsToSelector: takes one registered SEL and returns
    // a byte-sized BOOL (signed char on Intel, bool on Apple silicon).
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
    // SAFETY: CStr supplies a terminated name and the caller guarantees the getter
    // matches Send, with only the receiver and selector as arguments.
    unsafe {
        let send = std::mem::transmute::<unsafe extern "C" fn(), Send>(objc_msgSend);
        send(object, sel_registerName(selector.as_ptr()))
    }
}
