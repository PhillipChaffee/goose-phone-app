use super::{code, nav, Journey, Server};

pub(crate) struct Manager(Server);

impl Manager {
    pub(crate) fn url(&self) -> &str {
        &self.0.base_url
    }
    pub(crate) fn hold(&self, route: &str) -> super::ReplyGate {
        self.0.hold(route)
    }
    pub(crate) fn calls(&self, route: &str) -> usize {
        self.0.count(route)
    }
    pub(crate) fn requests(&self) -> usize {
        self.0.log().len()
    }
}

impl Journey {
    pub(crate) fn manager_for_account_a(&self) -> Manager {
        Manager(code::serve_manager(self.screen.runtime(), true))
    }

    pub(crate) fn manager(&self) -> Manager {
        Manager(code::serve(self.screen.runtime()))
    }

    pub(crate) fn visit_root(&mut self, label: &str) {
        let Some(destination) = nav::DESTINATIONS.iter().find(|d| d.label == label) else {
            unreachable!("missing destination {label}")
        };
        self.code = label == "Code";
        self.screen.with(destination.go_root);
        self.screen.settle_for(1);
    }

    pub(crate) fn refresh_code_list(&self) {
        self.screen
            .with(|ctx| crate::viewport::refresh_named(ctx, "code"));
    }
    pub(crate) fn bubble_visible(&self, text: &str) -> bool {
        self.screen
            .html()
            .contains(&format!("class=\"bubble-text\">{text}</div>"))
    }
    pub(crate) fn wait_for_bubble(&mut self, text: &str) -> bool {
        let start = std::time::Instant::now();
        while !self.bubble_visible(text) && start.elapsed() < std::time::Duration::from_secs(5) {
            self.screen.settle_for(1);
        }
        self.bubble_visible(text)
    }
}

impl Journey {
    #[expect(
        clippy::expect_used,
        reason = "A file pick must originate at a mounted attach button"
    )]
    pub(crate) fn begin_pick(&mut self, count: usize) -> serde_json::Value {
        let html = self.screen.html();
        let button = html
            .split("<button")
            .find(|button| {
                button
                    .split('>')
                    .next()
                    .is_some_and(|tag| tag.contains("data-attach="))
            })
            .expect("attach button");
        let attr = |key: &str| {
            button
                .split_once(&format!("data-{key}=\""))
                .and_then(|(_, v)| v.split('"').next())
        };
        let owner = button
            .split_once("value=\"")
            .and_then(|(_, v)| v.split('"').next());
        let mut pick = serde_json::json!({"target":attr("attach"), "conversation":attr("conversation"), "owner":owner,"pick":1,"reading":count});
        self.finish_pick(&pick.to_string());
        pick["reading"] = serde_json::Value::Null;
        pick
    }

    pub(crate) fn pick_file(&mut self, name: &str) -> String {
        let mut pick = self.begin_pick(1);
        pick["files"] =
            serde_json::json!([{"name":name,"mime":"text/plain","data":"YQ==","text":"a"}]);
        pick.to_string()
    }

    pub(crate) fn error_text(&self) -> String {
        super::press::rendered(self.screen.dom(), Some("toast")).join(" ")
    }

    pub(crate) fn shows_thumbnail(&self, class: &str, name: &str, thumb: &str) -> bool {
        self.screen.html().split("<img ").skip(1).any(|img| {
            img.split_once('>').is_some_and(|(tag, _)| {
                tag.contains(&format!(r#"class="{class}""#))
                    && tag.contains(&format!(r#"alt="{name}""#))
                    && tag.contains(&format!(r#"src="data:image/jpeg;base64,{thumb}""#))
            })
        })
    }

    pub(crate) fn finish_pick(&mut self, pick: &str) {
        self.screen.with(|ctx| crate::attach::receive(ctx, pick));
        self.screen.settle_for(1);
    }
}

impl Journey {
    #[expect(
        clippy::expect_used,
        reason = "A malformed legacy fixture invalidates the scenario"
    )]
    pub(crate) fn seed_legacy_code_cache(&self) -> Vec<u8> {
        use dioxus_sdk_storage::{LocalStorage, StorageBacking as _};
        let cache: serde_json::Value =
            serde_json::from_str(include_str!("../fixtures/legacy/code_cache.json"))
                .expect("synthetic cache");
        crate::code::drain_cache_writes();
        LocalStorage::set(format!("{}code_cache", self.prefix), &cache);
        self.saved_code_cache()
    }

    #[expect(
        clippy::expect_used,
        reason = "The old cache file must remain readable"
    )]
    pub(crate) fn saved_code_cache(&self) -> Vec<u8> {
        crate::code::drain_cache_writes();
        std::fs::read(crate::testkit::storage_dir().join(format!("{}code_cache", self.prefix)))
            .expect("legacy cache file")
    }
}
