use super::*;
use crate::views::press::{alone, Pressable};
use std::cell::{Cell, RefCell};

thread_local! {
    static SAVED: RefCell<Vec<Option<String>>> = const { RefCell::new(Vec::new()) };
    static CLOSED: Cell<usize> = const { Cell::new(0) };
}

fn sheet(allow_never: bool) -> Element {
    rsx! {
        CronSheet {
            title: "Morning check".to_owned(),
            current: Some(Schedule::default()),
            allow_never,
            on_save: move |cron| SAVED.with_borrow_mut(|saved| saved.push(cron)),
            on_close: move |()| CLOSED.set(CLOSED.get() + 1),
        }
    }
}

fn recipe() -> Element {
    sheet(true)
}

fn job() -> Element {
    sheet(false)
}

fn offers_never(allow_never: bool) -> bool {
    let mut rows = vec![SettingRow::fact("name", "Recipe", "Morning check", "")];
    rows.extend(schedule_rows(Schedule::default(), true, allow_never));
    rows.iter()
        .filter(|row| row.id == "repeat")
        .flat_map(|row| &row.choices)
        .any(|choice| choice.label == "Never")
}

#[test]
fn never_is_explicit_policy() {
    let _alone = alone();
    SAVED.with_borrow_mut(Vec::clear);
    CLOSED.set(0);
    assert!(offers_never(true));
    assert!(!offers_never(false));

    let mut removal = Pressable::mount(|_| {}, recipe);
    removal.press("Repeat");
    removal.press("Never");
    removal.press("Save");
    assert_eq!(SAVED.with_borrow_mut(std::mem::take), [None]);

    let mut cancelled = Pressable::mount(|_| {}, job);
    cancelled.press("Repeat");
    assert!(!cancelled.markup().contains("Never"));
    cancelled.press("Every hour");
    cancelled.press("Cancel");
    assert_eq!(CLOSED.get(), 1);
    assert!(SAVED.with_borrow(Vec::is_empty));

    let mut update = Pressable::mount(|_| {}, job);
    update.press("Repeat");
    update.press("Every hour");
    update.press("Save");
    assert_eq!(
        SAVED.with_borrow_mut(std::mem::take),
        [Some("0 0 * * * *".to_owned())]
    );
}
