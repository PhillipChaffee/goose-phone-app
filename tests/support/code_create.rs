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
}
