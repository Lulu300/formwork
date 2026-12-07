//! Settings of the window's WebKit view on macOS that no public API offers.

use std::ffi::{c_char, c_void};

use tauri::{Runtime, Webview};

type Id = *mut c_void;

unsafe extern "C" {
    fn sel_registerName(name: *const c_char) -> *const c_void;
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
pub fn release_pictures<R: Runtime>(webview: &Webview<R>) {
    // SAFETY: the symbol, when present, is WebKit's `WKContextSetCacheModel(WKContextRef,
    // WKCacheModel)`, and a `WKProcessPool` is its `WKContextRef`.
    let set = unsafe { dlsym(RTLD_DEFAULT, c"WKContextSetCacheModel".as_ptr()) };
    if set.is_null() {
        return;
    }
    let set = unsafe { std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Id, u32)>(set) };
    let _ = webview.with_webview(move |platform| unsafe {
        let configuration = send_id(platform.inner(), c"configuration");
        set(send_id(configuration, c"processPool"), DOCUMENT_VIEWER);
    });
}

/// Lets the window draw while other windows cover it, as it would in front: a measuring
/// tour runs in the background, where WebKit would stop drawing and decoding its pictures.
pub fn keep_drawing<R: Runtime>(webview: &Webview<R>) {
    type SetBool = unsafe extern "C" fn(Id, *const c_void, bool);
    let _ = webview.with_webview(|platform| unsafe {
        // SAFETY: `inner` is the WKWebView, whose `_setWindowOcclusionDetectionEnabled:`
        // takes one BOOL; `objc_msgSend` is called with that exact signature.
        let send = std::mem::transmute::<unsafe extern "C" fn(), SetBool>(objc_msgSend);
        send(
            platform.inner(),
            sel_registerName(c"_setWindowOcclusionDetectionEnabled:".as_ptr()),
            false,
        );
    });
}

/// Sends `selector`, which takes no argument and returns an object, to `object`.
///
/// # Safety
/// `object` responds to `selector` with that signature.
unsafe fn send_id(object: Id, selector: &std::ffi::CStr) -> Id {
    type Send = unsafe extern "C" fn(Id, *const c_void) -> Id;
    unsafe {
        let send = std::mem::transmute::<unsafe extern "C" fn(), Send>(objc_msgSend);
        send(object, sel_registerName(selector.as_ptr()))
    }
}
