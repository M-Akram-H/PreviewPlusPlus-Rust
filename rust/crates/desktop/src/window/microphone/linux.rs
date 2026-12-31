use webkit2gtk::{
    PermissionRequestExt, SettingsExt, UserMediaPermissionRequest, UserMediaPermissionRequestExt, WebViewExt,
    glib::prelude::*,
};
use wry::{WebView, WebViewExtUnix};

pub fn allow_microphone(page: &WebView) {
    let view = page.webview();
    if let Some(settings) = view.settings() {
        settings.set_enable_media_stream(true);
    }
    view.connect_permission_request(|_, request| {
        let Some(wish) = request.downcast_ref::<UserMediaPermissionRequest>() else { return false };
        // The app has no use for a camera.
        if wish.is_for_audio_device() && !wish.is_for_video_device() {
            request.allow();
        } else {
            request.deny();
        }
        true
    });
}
