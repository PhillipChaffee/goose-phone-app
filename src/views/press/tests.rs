use super::*;

#[derive(Default)]
struct Events {
    deleted: Vec<String>,
    inputs: usize,
    submitted: Vec<String>,
}

#[component]
fn Row(name: String) -> Element {
    let events = use_context::<Rc<RefCell<Events>>>();
    rsx! {
        div { role: "row",
            span { "{name}" }
            div {
                button {
                    title: "Delete",
                    onclick: move |_| events.borrow_mut().deleted.push(name.clone()),
                    span { "Delete" }
                }
            }
        }
    }
}

fn rows() -> Element {
    let mut reversed = use_signal(|| false);
    let mut draft = use_signal(String::new);
    let events = use_context::<Rc<RefCell<Events>>>();
    let inputs = events.clone();
    let names = if reversed() { ["B", "A"] } else { ["A", "B"] };
    rsx! {
        button { onclick: move |_| reversed.toggle(), "Reverse" }
        for name in names {
            Row { name: name.to_owned() }
        }
        input {
            aria_label: "Message",
            value: "{draft}",
            oninput: move |event| {
                inputs.borrow_mut().inputs += 1;
                draft.set(event.value());
            },
            onkeydown: move |event| {
                if event.key() == Key::Enter {
                    events.borrow_mut().submitted.push(draft());
                }
            },
        }
    }
}

#[test]
fn nested_duplicate_buttons_require_scope() {
    let _guard = alone();
    let _ = install_once();
    let events = Rc::new(RefCell::new(Events::default()));
    let mut dom = VirtualDom::new(rows).with_root_context(events.clone());
    dom.rebuild_in_place();
    assert!(control(&dom, "", "button", "Delete").is_err());

    let markup = dioxus_ssr::render(&dom);
    assert!(markup.find(">A<").expect("row A") < markup.find(">B<").expect("row B"));
    let send = |dom: &mut VirtualDom, scope, role, label, event, data: Box<dyn Any>| {
        let id = control(dom, scope, role, label).expect("one live control");
        let payload: Rc<dyn Any> = Rc::new(PlatformEventData::new(data));
        dom.runtime()
            .handle_event(event, Event::new(payload, true), id);
        dom.render_immediate(&mut NoOpMutations);
    };
    send(
        &mut dom,
        "",
        "button",
        "Reverse",
        "click",
        Box::<SerializedMouseData>::default(),
    );
    let markup = dioxus_ssr::render(&dom);
    assert!(markup.find(">B<").expect("row B") < markup.find(">A<").expect("row A"));
    assert!(control(&dom, "", "button", "Delete").is_err());
    send(
        &mut dom,
        "B",
        "button",
        "Delete",
        "click",
        Box::<SerializedMouseData>::default(),
    );
    assert_eq!(events.borrow().deleted, ["B"]);
    assert_eq!(events.borrow().inputs, 0);
    send(
        &mut dom,
        "",
        "textbox",
        "Message",
        "input",
        Box::new(SerializedFormData::new("notool".to_owned(), Vec::new())),
    );
    assert_eq!(events.borrow().inputs, 1);
    assert!(events.borrow().submitted.is_empty());
    send(
        &mut dom,
        "",
        "textbox",
        "Message",
        "keydown",
        Box::new(SerializedKeyboardData::new(
            Key::Enter,
            Code::Enter,
            Location::Standard,
            false,
            Modifiers::empty(),
            false,
        )),
    );
    assert_eq!(events.borrow().submitted, ["notool"]);
    assert_eq!(events.borrow().inputs, 1);
    assert!(control(&dom, "", "button", "Delete").is_err());
    assert!(control(&dom, "C", "button", "Delete").is_err());
    assert!(control(&dom, "B", "textbox", "Delete").is_err());
    assert_ne!(
        control(&dom, "A", "button", "Delete").expect("A"),
        control(&dom, "B", "button", "Delete").expect("B")
    );
}

#[test]
fn a_row_without_controls_cannot_borrow_a_siblings_delete() {
    let mut dom = VirtualDom::new(|| {
        rsx! {
            ul {
                li { span { "A" } }
                li {
                    span { "B" }
                    button { onclick: move |_| {}, "Delete" }
                }
            }
        }
    });
    dom.rebuild_in_place();
    assert!(control(&dom, "B", "button", "Delete").is_ok());
    assert!(control(&dom, "A", "button", "Delete").is_err());
}
