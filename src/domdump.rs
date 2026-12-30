#![cfg(debug_assertions)]
#![allow(clippy::print_stdout, reason = "the console is this module's output")]

use dioxus::prelude::*;

const DUMP_JS: &str = r"
(() => {
  const app = document.querySelector('.app');
  if (!app || window.__dumpWired) return;
  window.__dumpWired = true;

  const suffix = () => {
    const on = [];
    if (document.querySelector('.drawer.open')) on.push('drawer');
    if (document.querySelector('.modal.sheet.menu')) on.push('menu');
    else if (document.querySelector('.modal.sheet.picker')) on.push('picker');
    else if (document.querySelector('.modal.sheet.rename')) on.push('rename');
    else if (document.querySelector('.choice-list')) on.push('choices');
    else if (document.querySelector('.modal.sheet')) on.push('sheet');
    else if (document.querySelector('.modal-backdrop')) on.push('confirm');
    if (document.querySelector('.toast')) on.push('toast');
    if (document.querySelector('.session-ask')) on.push('ask');
    const rows = document.querySelectorAll('.session-item');
    if ([...rows].some((r) => r.scrollLeft > 4)) on.push('swiped');
    return on.length ? '-' + on.join('-') : '';
  };

  let timer = 0;
  let last = '';
  const emit = () => {
    const el = document.querySelector('.app');
    if (!el) return;
    const html = el.outerHTML;
    const key = (window.__dumpKey || 'unknown') + suffix();
    const stamp = key + '@@SEP@@' + html;
    if (stamp === last) return;
    last = stamp;
    dioxus.send(key + '@@SEP@@' + html);
  };
  const settle = () => {
    clearTimeout(timer);
    timer = setTimeout(emit, 1500);
  };
  new MutationObserver(settle).observe(document.body, {
    subtree: true, childList: true, attributes: true, characterData: true,
  });
  document.addEventListener('scroll', settle, true);
  settle();
})();
";

pub(crate) fn use_dom_dump(key: String) {
    let mut current = use_signal(|| key.clone());
    if *current.peek() != key {
        current.set(key);
    }
    use_effect(move || {
        let key = current();
        let mut eval = document::eval(&format!("window.__dumpKey = {key:?};\n{DUMP_JS}"));
        spawn(async move {
            while let Ok(line) = eval.recv::<String>().await {
                if let Some((key, html)) = line.split_once("@@SEP@@") {
                    println!("@@DOM@@{key}@@{html}@@ENDDOM@@");
                }
            }
        });
    });
}
