#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test scaffolding: a press that cannot find its button has \
              nothing to assert, so failing loudly there IS the check"
)]

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;
use std::task::{Context, Poll};

use dioxus::dioxus_core::{
    AttributeValue, DynamicNode, ElementId, NoOpMutations, TemplateAttribute, TemplateNode, VNode,
};
use dioxus::html::{
    Code, Key, Location, Modifiers, PlatformEventData, SerializedFormData,
    SerializedHtmlEventConverter, SerializedKeyboardData, SerializedMouseData,
};
use dioxus::prelude::document::{Document, Eval, EvalError, Evaluator};
use dioxus::prelude::*;

use crate::state::AppCtx;

#[derive(Clone, Default)]
pub(crate) struct Js {
    scripts: Rc<RefCell<Vec<String>>>,
    inbox: Rc<RefCell<Vec<serde_json::Value>>>,
}

impl Js {
    pub(crate) fn install(&self) {
        let doc: Rc<dyn Document> = Rc::new(self.clone());
        provide_context(doc);
    }

    pub(crate) fn will_send(&self, payload: &str) {
        self.inbox
            .borrow_mut()
            .push(serde_json::Value::String(payload.to_owned()));
    }

    pub(crate) fn scripts(&self) -> Vec<String> {
        self.scripts.borrow().clone()
    }

    pub(crate) fn clear(&self) {
        self.scripts.borrow_mut().clear();
        self.inbox.borrow_mut().clear();
    }

    pub(crate) fn script_with(&self, needle: &str) -> String {
        let all = self.scripts();
        all.iter()
            .find(|script| script.contains(needle))
            .cloned()
            .unwrap_or_else(|| {
                panic!(
                    "no script containing {needle:?} was evaluated; {} were: {all:?}",
                    all.len()
                )
            })
    }
}

impl Document for Js {
    fn eval(&self, js: String) -> Eval {
        self.scripts.borrow_mut().push(js);
        let owner = Owner::default();
        let evaluator: Box<dyn Evaluator> = Box::new(Replay {
            inbox: Rc::clone(&self.inbox),
        });
        let handle = owner.insert(evaluator);
        std::mem::forget(owner);
        Eval::new(handle)
    }
}

struct Replay {
    inbox: Rc<RefCell<Vec<serde_json::Value>>>,
}

impl Evaluator for Replay {
    fn send(&self, _data: serde_json::Value) -> Result<(), EvalError> {
        Ok(())
    }

    fn poll_recv(&mut self, _cx: &mut Context<'_>) -> Poll<Result<serde_json::Value, EvalError>> {
        let next = if self.inbox.borrow().is_empty() {
            None
        } else {
            Some(self.inbox.borrow_mut().remove(0))
        };
        Poll::Ready(next.ok_or(EvalError::Finished))
    }

    fn poll_join(&mut self, _cx: &mut Context<'_>) -> Poll<Result<serde_json::Value, EvalError>> {
        Poll::Ready(Err(EvalError::Finished))
    }
}

fn install_once() -> &'static tokio::runtime::Runtime {
    static TIMERS: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    TIMERS.get_or_init(|| {
        dioxus::html::set_event_converter(Box::new(SerializedHtmlEventConverter));
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a current-thread tokio runtime for the toast timer")
    })
}

pub(crate) fn runtime() -> &'static tokio::runtime::Runtime {
    install_once()
}

pub(crate) fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[derive(Clone, Copy)]
struct Mount {
    seed: fn(&AppCtx),
    view: fn() -> Element,
}

impl PartialEq for Mount {
    fn eq(&self, _other: &Self) -> bool {
        false
    }
}

thread_local! {
    static PUBLISHED: std::cell::Cell<Option<AppCtx>> = const { std::cell::Cell::new(None) };
}

#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component, not like a fn"
)]
fn Harness(props: Mount) -> Element {
    let ctx = crate::state::use_app_ctx_provider();
    use_hook(|| {
        PUBLISHED.with(|slot| slot.set(Some(ctx)));
        (props.seed)(&ctx);
    });
    (props.view)()
}

pub(crate) struct Pressable {
    dom: VirtualDom,
    ctx: AppCtx,
}

#[derive(Default)]
struct Node {
    tag: &'static str,
    id: Option<ElementId>,
    attrs: Vec<(&'static str, String)>,
    listeners: Vec<&'static str>,
    click: Option<dioxus::dioxus_core::ListenerCallback>,
    text: Vec<String>,
    children: Vec<Self>,
}

impl Node {
    fn visit(&mut self, dom: &VirtualDom, vnode: &VNode) {
        for (index, root) in vnode.template.roots.iter().enumerate() {
            self.walk(dom, vnode, root, vnode.mounted_root(index, dom));
        }
    }

    fn walk(
        &mut self,
        dom: &VirtualDom,
        vnode: &VNode,
        node: &TemplateNode,
        root: Option<ElementId>,
    ) {
        match node {
            TemplateNode::Element {
                tag,
                attrs,
                children,
                ..
            } => {
                let mut child = Self {
                    tag,
                    id: root,
                    ..Self::default()
                };
                for attr in *attrs {
                    child.attribute(dom, vnode, attr);
                }
                for nested in *children {
                    child.walk(dom, vnode, nested, None);
                }
                self.children.push(child);
            }
            TemplateNode::Text { text } => self.text.push((*text).to_owned()),
            TemplateNode::Dynamic { id } => match &vnode.dynamic_nodes[*id] {
                DynamicNode::Text(value) => self.text.push(value.value.clone()),
                DynamicNode::Component(component) => {
                    if let Some(scope) = component.mounted_scope(*id, vnode, dom) {
                        self.visit(dom, scope.root_node());
                    }
                }
                DynamicNode::Fragment(nodes) => {
                    for child in nodes {
                        self.visit(dom, child);
                    }
                }
                DynamicNode::Placeholder(_) => {}
            },
        }
    }

    fn attribute(&mut self, dom: &VirtualDom, vnode: &VNode, attr: &TemplateAttribute) {
        match attr {
            TemplateAttribute::Static { name, value, .. } => {
                self.attrs.push((name, (*value).to_owned()));
            }
            TemplateAttribute::Dynamic { id } => {
                self.id = vnode.mounted_dynamic_attribute(*id, dom).or(self.id);
                for attr in &*vnode.dynamic_attrs[*id] {
                    match &attr.value {
                        AttributeValue::Listener(handler) => {
                            if attr.name.trim_start_matches("on") == "click" {
                                self.click = Some(handler.clone());
                            }
                            self.listeners.push(attr.name.trim_start_matches("on"));
                        }
                        AttributeValue::Text(text) => self.attrs.push((attr.name, text.clone())),
                        _ => {}
                    }
                }
            }
        }
    }

    fn named(&self, label: &str) -> bool {
        self.text.iter().any(|text| text.trim() == label)
            || self.attrs.iter().any(|(name, value)| {
                matches!(*name, "title" | "aria-label" | "placeholder") && value == label
            })
    }

    fn has_label(&self, label: &str) -> bool {
        self.named(label)
            || self.children.iter().any(|child| {
                !child.is_region() && child.listeners.is_empty() && child.has_label(label)
            })
    }

    fn matches(&self, role: &str, label: &str) -> bool {
        let actionable = match role {
            "button" => {
                (self.tag == "button"
                    || self
                        .attrs
                        .iter()
                        .any(|(key, value)| *key == "role" && value == "button"))
                    && self.listeners.contains(&"click")
            }
            "textbox" => {
                matches!(self.tag, "input" | "textarea") && self.listeners.contains(&"input")
            }
            event => self.listeners.contains(&event),
        };
        if !actionable {
            return false;
        }
        if label.contains("=\"") {
            return self
                .attrs
                .iter()
                .any(|(key, value)| format!("{key}=\"{value}\"").contains(label));
        }
        self.has_label(label)
    }

    fn collect(&self, role: &str, label: &str, found: &mut Vec<ElementId>) {
        if let Some(id) = self.id.filter(|_| self.matches(role, label)) {
            found.push(id);
        }
        for child in &self.children {
            child.collect(role, label, found);
        }
    }

    fn is_region(&self) -> bool {
        matches!(self.tag, "li" | "tr" | "summary" | "dialog")
            || self.attrs.iter().any(|(name, value)| match *name {
                "role" => matches!(
                    value.as_str(),
                    "row" | "listitem" | "dialog" | "alertdialog"
                ),
                "class" => value.split_whitespace().any(|class| class == "modal"),
                _ => false,
            })
    }

    fn scoped(&self, scope: &str, role: &str, label: &str, found: &mut Vec<ElementId>) {
        if self.is_region() && self.has_label(scope) {
            self.collect(role, label, found);
        } else {
            for child in &self.children {
                child.scoped(scope, role, label, found);
            }
        }
    }
}

fn tree(dom: &VirtualDom) -> Node {
    let mut root = Node::default();
    root.visit(dom, dom.base_scope().root_node());
    root
}

impl Node {
    fn texts(self, class: Option<&str>, output: &mut Vec<String>) {
        if class.is_none_or(|name| {
            self.attrs
                .iter()
                .any(|(k, v)| *k == "class" && v.split_whitespace().any(|c| c == name))
        }) {
            output.extend(self.text);
        }
        for child in self.children {
            child.texts(class, output);
        }
    }
}

pub(crate) fn rendered(dom: &VirtualDom, class: Option<&str>) -> Vec<String> {
    let mut output = Vec::new();
    tree(dom).texts(class, &mut output);
    output
}

pub(crate) fn controls(dom: &VirtualDom, scope: &str, role: &str, label: &str) -> Vec<ElementId> {
    let root = tree(dom);
    let mut found = Vec::new();
    if scope.is_empty() {
        root.collect(role, label, &mut found);
    } else {
        root.scoped(scope, role, label, &mut found);
    }
    found
}

pub(crate) fn hold_click(dom: &VirtualDom, label: &str) -> impl Fn(&VirtualDom) + use<> {
    fn find(node: Node, id: ElementId) -> Option<dioxus::dioxus_core::ListenerCallback> {
        if node.id == Some(id) {
            return node.click;
        }
        node.children.into_iter().find_map(|child| find(child, id))
    }

    let id = control(dom, "", "click", label).expect("unique button");
    let callback = find(tree(dom), id).expect("mounted click handler");
    move |dom| {
        let payload: Rc<dyn Any> = Rc::new(PlatformEventData::new(Box::new(
            SerializedMouseData::default(),
        )));
        dom.in_runtime(|| callback.call(Event::new(payload, false)));
    }
}

pub(crate) fn control(
    dom: &VirtualDom,
    scope: &str,
    role: &str,
    label: &str,
) -> Result<ElementId, String> {
    let found = controls(dom, scope, role, label);
    match found.as_slice() {
        [id] => Ok(*id),
        _ => Err(format!(
            "expected one {role} {label:?} within {scope:?}, found {}",
            found.len()
        )),
    }
}

impl Pressable {
    pub(crate) fn mount(seed: fn(&AppCtx), view: fn() -> Element) -> Self {
        let _ = crate::testkit::storage_dir();
        let _ = install_once();
        let mut dom = VirtualDom::new_with_props(Harness, Mount { seed, view });
        dom.rebuild_in_place();
        let ctx = PUBLISHED.with(std::cell::Cell::take).expect(
            "the harness never published a context — Dioxus swallows a panic \
             thrown during render, so the provider itself failed",
        );
        Self { dom, ctx }
    }

    pub(crate) fn markup(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    pub(crate) fn settle(&mut self) {
        const PASSES: usize = 8;
        const SLICE: std::time::Duration = std::time::Duration::from_millis(20);

        let dom = &mut self.dom;
        install_once().block_on(async {
            for _ in 0..PASSES {
                let _ = tokio::time::timeout(SLICE, dom.wait_for_work()).await;
                dom.render_immediate_to_vec();
            }
        });
    }

    pub(crate) fn with<T>(&self, f: impl FnOnce(&AppCtx) -> T) -> T {
        let ctx = self.ctx;
        self.dom.in_runtime(|| f(&ctx))
    }

    fn dispatch(&mut self, event: &str, needle: &str, data: Box<dyn Any>) {
        let id = crate::views::press::control(&self.dom, "", event, needle)
            .unwrap_or_else(|error| panic!("{error}"));
        let payload: Rc<dyn Any> = Rc::new(PlatformEventData::new(data));
        {
            let _timers = install_once().enter();
            self.dom
                .runtime()
                .handle_event(event, Event::new(payload, true), id);
            self.dom.render_immediate(&mut NoOpMutations);
        }
    }

    pub(crate) fn press(&mut self, needle: &str) {
        self.dispatch("click", needle, Box::new(SerializedMouseData::default()));
    }

    pub(crate) fn type_into(&mut self, needle: &str, value: &str) {
        self.dispatch(
            "input",
            needle,
            Box::new(SerializedFormData::new(value.to_owned(), Vec::new())),
        );
    }

    pub(crate) fn enter(&mut self, needle: &str) {
        self.dispatch(
            "keydown",
            needle,
            Box::new(SerializedKeyboardData::new(
                Key::Enter,
                Code::Enter,
                Location::Standard,
                false,
                Modifiers::empty(),
                false,
            )),
        );
    }
}

mod tests;
