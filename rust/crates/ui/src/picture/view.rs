use super::{
    PictureDocument,
    crop::{CropBar, CropLayer},
    info::InfoPill,
    text::PictureText,
};
use crate::{
    api, browser,
    find::FindBar,
    state::{Jump, OpenDocument, use_app},
    widgets::{Glyph, Icon, OnStage, StageFrame},
};
use leptos::{ev, html, prelude::*, task::spawn_local};
use model::file::file_name;
use uuid::Uuid;

#[component]
pub fn PictureView(pane: Uuid) -> impl IntoView {
    let app = use_app();
    let Some(project) = app.project() else { return ().into_any() };
    let path = Memo::new(move |known: Option<&String>| {
        app.pane(pane).map(|pane| pane.path).or(known.cloned()).unwrap_or_default()
    });
    let picture = PictureDocument::new(app, project, pane, path);
    app.register(pane, OpenDocument::Picture(picture));
    let version = picture.version;
    let is_broken = RwSignal::new(false);
    Effect::new(move || {
        if app.changed.with(|paths| path.with_untracked(|path| paths.contains(path))) {
            is_broken.set(false);
            // What this view has saved itself is on the screen already.
            if !picture.is_busy.get_value() {
                picture.refresh();
            }
        }
    });
    picture.refresh();
    picture.keep_reading(version);
    picture.keep_finding();
    Effect::new(move || {
        if let Some(Jump::Match { query, hit }) = app.take_jump(pane) {
            picture.go_to_match(query, hit.nth);
        }
    });
    let failed = move |_| {
        is_broken.set(true);
        spawn_local(async move {
            // There may be nothing wrong with the picture itself.
            if api::had_to_sign_in().await && is_broken.try_set(false).is_none() {
                version.update(|version| *version += 1);
            }
        });
    };
    let source = move || picture.address(version.get());
    let image = NodeRef::<html::Img>::new();
    let loaded = move |_| {
        if let Some(image) = image.get_untracked() {
            // A drawing without a size of its own is shown at a readable one.
            let size = |own: u32| if own == 0 { 600.0 } else { f64::from(own) };
            picture.natural.set((size(image.natural_width()), size(image.natural_height())));
        }
    };
    // The frame has the size of the turned picture, so that scrolling reaches all of it.
    let frame = move || {
        let (width, height) = picture.shown.get();
        format!("width: {width}px; height: {height}px")
    };
    let own = move || {
        let ((width, height), factor) = (picture.natural.get(), picture.factor());
        let turn = u32::from(picture.turns.get()) * 90;
        format!("width: {}px; height: {}px; rotate: {turn}deg", width * factor, height * factor)
    };
    let on_wheel = move |event: ev::WheelEvent| {
        if event.ctrl_key() || event.meta_key() {
            event.prevent_default();
            let factor = untrack(|| picture.factor());
            let at = picture.area.get_untracked().map(|area| browser::pointer_in(&area, &event));
            picture.zoom_by(factor * (browser::zoomed(&event) - 1.0), at);
        } else {
            picture.stage.turned(&event, || {});
        }
    };
    view! {
        <div class="picture" class:cropping=picture.is_cropping>
            <FindBar find=picture.find step=move |by| picture.step_match(by) />
            <StageFrame stage=picture.stage go=Callback::new(move |place| picture.stage.go_to(place))>
                <div
                    class="picture-area"
                    node_ref=picture.area
                    on:scroll=move |_| { picture.stage.scrolled(); }
                    on:wheel=on_wheel
                >
                    <Show when=move || !is_broken.get() fallback=move || view! { <Broken path /> }>
                        <OnStage stage=picture.stage>
                            <div class="picture-frame" style=frame>
                                <div class="picture-sheet" style=own>
                                    <img
                                        src=source
                                        alt=path
                                        draggable="false"
                                        node_ref=image
                                        on:load=loaded
                                        on:error=failed
                                    />
                                    <PictureText picture />
                                </div>
                                <Show when=move || picture.is_cropping.get()><CropLayer picture /></Show>
                            </div>
                        </OnStage>
                    </Show>
                </div>
            </StageFrame>
            <Show when=move || picture.is_cropping.get() fallback=move || view! { <InfoPill picture version /> }>
                <CropBar picture />
            </Show>
        </div>
    }
    .into_any()
}

#[component]
fn Broken(path: Memo<String>) -> impl IntoView {
    view! {
        <div class="picture-broken">
            <Icon glyph=Glyph::FilePicture />
            <strong>"Unable to Open Image"</strong>
            <span>{move || path.with(|path| file_name(path).to_owned())}</span>
        </div>
    }
}
