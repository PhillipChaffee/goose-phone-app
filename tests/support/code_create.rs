use super::Journey;

impl Journey {
    pub(crate) fn start_disabled(&self, title: &str) -> bool {
        self.screen.html().split("<button").any(|button| {
            button.split_once('>').is_some_and(|(tag, _)| {
                tag.contains(&format!("title=\"{title}\"")) && tag.contains("disabled")
            })
        })
    }

    pub(crate) fn new_task_is_blank(&self) -> bool {
        let html = self.screen.html();
        let field = html
            .split_once("<textarea")
            .and_then(|(_, rest)| rest.split_once("</textarea>"));
        assert!(field.is_some(), "no task field in {html}");
        field.is_some_and(|(field, _)| {
            field.contains("value=\"\"") || (!field.contains("value=") && field.ends_with('>'))
        })
    }

    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn desktop_code_home() -> Self {
        use dioxus::prelude::*;
        fn desktop() -> Element {
            let ctx = crate::state::use_app_ctx();
            let destination = crate::nav::current(&ctx);
            if destination.id != "code" {
                return rsx! {};
            }
            if let Some(detail) = (destination.detail)(&ctx) {
                return detail.view;
            }
            rsx! {
                crate::shell::Home { plane: crate::nav::Plane::Code }
            }
        }
        Self::mount_view(None, desktop)
    }
}
