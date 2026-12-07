//! Settings of the window's WebKit view on macOS that no public API offers.

use std::ffi::{c_char, c_void};

use tauri::{Runtime, Webview};

type Id = *mut c_void;

unsafe extern "C" {
    fn sel_registerName(name: *const c_char) -> *const c_void;
    fn objc_msgSend();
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
