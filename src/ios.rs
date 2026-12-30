use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use dioxus::core::Runtime;
use dioxus::mobile::{
    tao::{
        event::{Event, WindowEvent},
        window::Window,
    },
    Config, DesktopContext,
};
use dioxus::prelude::*;

use crate::app::App;

#[derive(Clone, Default)]
struct ActiveScene(Rc<RefCell<Weak<Runtime>>>);

impl ActiveScene {
    fn config(&self, mut previous: Option<Arc<Window>>) -> Config {
        let active = self.clone();
        Config::new().with_on_window(move |_, dom| {
            *active.0.borrow_mut() = Rc::downgrade(&dom.runtime());
            // Tao can request scene destruction when its last window drops.
            // Keep that window until the replacement has joined the scene.
            drop(previous.take());
        })
    }

    fn window(&self) -> Option<DesktopContext> {
        self.0.borrow().upgrade()?.consume_context(ScopeId::ROOT)
    }
}

pub(super) fn launch() {
    let scene = ActiveScene::default();
    let mut disconnected = None;
    let config = scene
        .config(None)
        .with_exits_when_last_window_closes(false)
        .with_custom_event_handler(move |event, _| match event {
            Event::WindowEvent {
                window_id,
                event: WindowEvent::Destroyed,
                ..
            } => {
                // Dioxus removes the webview after this callback, even if
                // UIKit disconnected the scene before the first render.
                if let Some(window) = scene.window().filter(|w| w.id() == *window_id) {
                    scene.0.take();
                    disconnected = Some(window);
                }
            }
            Event::SceneRequested { .. } => {
                if let Some(previous) = disconnected.take() {
                    let config = scene.config(Some(previous.window.clone()));
                    drop(previous.new_window(VirtualDom::new(App), config));
                }
            }
            Event::LoopDestroyed => {
                // Tao 0.37 posts a focus event when the final window drops,
                // but rejects events after termination. UIKit is exiting.
                if let Some(last) = disconnected.take() {
                    std::mem::forget(last.window.clone());
                }
            }
            _ => {}
        });
    LaunchBuilder::mobile().with_cfg(config).launch(App);
}
