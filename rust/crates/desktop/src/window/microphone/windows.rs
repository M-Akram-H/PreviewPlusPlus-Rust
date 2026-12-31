use webview2_com::{
    Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_STATE_ALLOW},
    PermissionRequestedEventHandler,
};
use wry::{WebView, WebViewExtWindows};

pub fn allow_microphone(page: &WebView) {
    let asked = PermissionRequestedEventHandler::create(Box::new(|_, request| {
        let Some(request) = request else { return Ok(()) };
        let mut kind = Default::default();
        // SAFETY: the first call writes to a variable of this function, the second one only takes a number.
        unsafe {
            request.PermissionKind(&mut kind)?;
            if kind == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE {
                request.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
            }
        }
        Ok(())
    }));
    // SAFETY: the page keeps the handler for as long as it lives.
    if let Err(error) = unsafe { page.webview().add_PermissionRequested(&asked, &mut 0) } {
        tracing::warn!("The browser engine will ask about the microphone: {error}");
    }
}
