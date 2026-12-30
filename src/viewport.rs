use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;

const SYNC: &str = r"
(() => {
  const vv = window.visualViewport;
  if (!vv) return;
  const root = document.documentElement;
  let frame = 0;
  const sync = () => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => {
      const height = vv.height;
      const covered = height < root.clientHeight - 1;
      const el = window.__transcript;
      const resizing = root.style.getPropertyValue('--vv-height') !== height + 'px';
      const width = resizing && el?.isConnected && window.__tbPinned?.(el) ? el.clientWidth : 0;
      root.style.setProperty('--vv-top', vv.offsetTop + 'px');
      root.style.setProperty('--vv-height', height + 'px');
      root.style.setProperty('--safe-bottom', covered ? '0px' : '');
      if (width && el.clientWidth !== width) window.__tbPin(el, true);
    });
  };
  vv.addEventListener('resize', sync);
  vv.addEventListener('scroll', sync);
  sync();
})();
";

pub(crate) fn use_visual_viewport() {
    use_effect(move || {
        document::eval(SYNC);
    });
}

const CLOSE_OPEN_ROW: &str = r"
document.addEventListener('click', (e) => {
  const row = e.target.closest && e.target.closest('.session-item');
  if (!row || row.scrollLeft <= 4) return;
  if (e.target.closest('.session-actions, .session-ask button')) return;
  e.stopPropagation();
  e.preventDefault();
  row.scrollTo({ left: 0, behavior: 'smooth' });
}, true);
";

pub(crate) fn use_close_open_row() {
    use_effect(move || {
        document::eval(CLOSE_OPEN_ROW);
    });
}

const TRANSCRIPT_BOTTOM: &str = r"
(() => {
  if (window.__tbWired) return;
  window.__tbWired = true;
  const NEAR = 48;
  const pinned = new WeakMap();
  window.__tbPinned = (el) => window.__atBottom && pinned.get(el)?.top === el.scrollTop;
  window.__tbPin = (el, afterReflow = false) => {
    el.scrollTop = el.scrollHeight;
    pinned.set(el, { top: el.scrollTop, height: el.clientHeight, afterReflow });
  };
  const clampedByLayout = (el, last) => {
    const previousBottom = last.top + last.height;
    if (el.clientHeight === last.height && (last.afterReflow || el.scrollHeight === previousBottom)) return false;
    const limit = Math.max(0, previousBottom - Math.max(last.height, el.clientHeight));
    return Math.abs(el.scrollTop - limit) <= NEAR;
  };
  const settle = (el) => {
    const away = el.scrollHeight - el.scrollTop - el.clientHeight > NEAR;
    window.__atBottom = !away;
    document.body.classList.toggle('away-from-bottom', away);
  };
  document.addEventListener('scroll', (e) => {
    if (e.target !== window.__transcript) return;
    const last = pinned.get(e.target);
    if (window.__atBottom && last) {
      if (clampedByLayout(e.target, last)) return window.__tbPin(e.target);
      if (last.top === e.target.scrollTop) return;
    }
    pinned.delete(e.target);
    settle(e.target);
  }, { capture: true, passive: true });
  const observer = new ResizeObserver(() => {
    const el = window.__transcript;
    if (!el) return;
    const last = pinned.get(el);
    const movedUp = last && el.scrollTop < last.top && !clampedByLayout(el, last);
    if (window.__atBottom === false || movedUp) return settle(el);
    const sameReflow = last?.afterReflow && last.top === el.scrollTop && last.height === el.clientHeight;
    window.__tbPin(el, sameReflow);
    const position = pinned.get(el);
    requestAnimationFrame(() => {
      if (el === window.__transcript && window.__atBottom && pinned.get(el) === position
          && el.scrollTop === position.top && el.scrollHeight > el.clientHeight + position.top + 1) {
        window.__tbPin(el);
      }
    });
  });
  const readerInput = (event) => {
    const el = window.__transcript;
    const last = pinned.get(el);
    if (!last || last.readerInput || !el.contains(event.target)) return;
    if (event.type === 'pointermove' && !event.buttons) return;
    last.readerInput = true;
    requestAnimationFrame(() => { last.readerInput = false; });
  };
  for (const type of ['pointerdown', 'pointermove', 'touchmove', 'wheel', 'keydown']) {
    document.addEventListener(type, readerInput, { capture: true, passive: true });
  }
  const completion = new MutationObserver((records) => {
    const el = window.__transcript;
    const last = pinned.get(el);
    if (!window.__atBottom || !last || last.readerInput || last.top <= NEAR) return;
    const finished = records.some(record => record.target === el &&
      Array.from(record.removedNodes).some(node => node.classList?.contains('typing')));
    if (finished && el.scrollTop === 0) window.__tbPin(el);
  });
  window.__tbWatch = (el) => {
    if (window.__tbWatched === el) return;
    window.__tbWatched = el;
    observer.disconnect();
    observer.observe(el);
    completion.disconnect();
    if (el.id === 'chat-scroll') completion.observe(el, { childList: true });
  };
  if (window.__transcript) window.__tbWatch(window.__transcript);
})();
";

pub(crate) fn use_transcript_bottom() {
    use_effect(move || {
        document::eval(TRANSCRIPT_BOTTOM);
    });
}

pub(crate) fn pin_transcript(id: &str) {
    document::eval(&pin_script(id));
}

fn pin_script(id: &str) -> String {
    format!(
        "requestAnimationFrame(() => {{ \
           const el = document.getElementById('{id}'); \
           if (!el) return; \
           const fresh = window.__transcript !== el; \
           window.__transcript = el; \
           if (window.__tbWatch) window.__tbWatch(el); \
           if (fresh || el.scrollHeight - el.clientHeight < 8) {{ \
             window.__atBottom = true; \
             document.body.classList.remove('away-from-bottom'); \
           }} \
           if (window.__atBottom === false) return; \
           if (window.__tbPin) window.__tbPin(el); else el.scrollTop = el.scrollHeight; \
         }});"
    )
}

pub(crate) fn scroll_to_bottom(id: &str) {
    document::eval(&jump_script(id));
}

fn jump_script(id: &str) -> String {
    format!(
        "(() => {{ \
           const el = document.getElementById('{id}'); \
           if (!el) return; \
           window.__atBottom = true; \
           document.body.classList.remove('away-from-bottom'); \
           if (window.__tbPin) window.__tbPin(el); else el.scrollTop = el.scrollHeight; \
         }})();"
    )
}

const PULL_TO_REFRESH: &str = r#"
(() => {
  if (window.__ptrWired) return;
  window.__ptrWired = true;

  const THRESHOLD = 64;
  const MAX = 96;
  const SLOP = 8;

  let el = null, startY = 0, startX = 0, pull = 0, armed = false, decided = false;

  const spinner = document.createElement('div');
  spinner.className = 'ptr';
  spinner.innerHTML =
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"'
    + ' stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">'
    + '<path d="M21 12a9 9 0 1 1-2.64-6.36M21 3v6h-6"></path></svg>';
  document.body.appendChild(spinner);

  const place = (y, on) => {
    spinner.style.setProperty('--ptr-y', y + 'px');
    spinner.classList.toggle('on', on);
  };

  const reset = () => {
    el = null; pull = 0; armed = false; decided = false;
    spinner.classList.remove('armed');
    place(0, false);
  };

  document.addEventListener('touchstart', (e) => {
    if (spinner.classList.contains('run') || e.touches.length !== 1) return;
    const scroller = e.target.closest && e.target.closest('.scroll');
    if (!scroller || !scroller.dataset.refresh) return;
    if (scroller.scrollTop > 0) return;
    el = scroller;
    startY = e.touches[0].clientY;
    startX = e.touches[0].clientX;
  }, { passive: true });

  document.addEventListener('touchmove', (e) => {
    if (!el || e.touches.length !== 1) return;
    const dy = e.touches[0].clientY - startY;
    const dx = e.touches[0].clientX - startX;
    if (!decided) {
      if (Math.abs(dy) < SLOP && Math.abs(dx) < SLOP) return;
      if (dy <= 0 || Math.abs(dx) > Math.abs(dy)) { el = null; return; }
      decided = true;
    }
    pull = Math.min(MAX, dy * 0.5);
    armed = pull >= THRESHOLD;
    spinner.classList.toggle('armed', armed);
    place(pull, true);
  }, { passive: true });

  const release = () => {
    if (!el) return reset();
    if (!armed) return reset();
    const scroller = el;
    reset();
    spinner.classList.add('run');
    place(THRESHOLD, true);
    dioxus.send(scroller.dataset.refresh);
    const started = Date.now();
    const watch = setInterval(() => {
      const busy = scroller.isConnected && scroller.dataset.refreshing === 'true';
      if (busy && Date.now() - started < 20000) return;
      clearInterval(watch);
      spinner.classList.remove('run');
      place(0, false);
    }, 120);
  };

  document.addEventListener('touchend', release, { passive: true });
  document.addEventListener('touchcancel', release, { passive: true });
})();
"#;

pub(crate) fn use_file_picker() {
    let ctx = crate::state::use_app_ctx();
    use_effect(move || {
        let mut eval = document::eval(&crate::attach::picker_js());
        spawn(async move {
            while let Ok(payload) = eval.recv::<String>().await {
                crate::attach::receive(&ctx, &payload);
            }
        });
    });
}

pub(crate) fn use_pull_to_refresh() {
    let ctx = crate::state::use_app_ctx();
    use_effect(move || {
        let mut eval = document::eval(PULL_TO_REFRESH);
        spawn(async move {
            while let Ok(which) = eval.recv::<String>().await {
                refresh_named(&ctx, &which);
            }
        });
    });
}

pub(crate) fn refresh_named(ctx: &crate::state::AppCtx, which: &str) {
    let ctx = *ctx;
    match which {
        "chats" => {
            spawn_forever(
                async move { crate::chats::sessions::refresh_sessions(&ctx, false).await },
            );
        }
        "code" => {
            crate::code::spawn_code(&ctx, async move {
                crate::code::refresh_code_chats(&ctx).await;
                crate::code::refresh_code_permissions(&ctx).await;
            });
        }
        "diff" => crate::code::review::refresh_code_diff(&ctx),
        "pulls" => crate::code::review::refresh_pulls(&ctx),
        "extensions" => {
            spawn_forever(async move { crate::extensions::refresh(&ctx).await });
        }
        "skills" => crate::skills::refresh(&ctx),
        "recipes" => crate::recipes::refresh(&ctx),
        "scheduler" => crate::scheduler::pull_refresh(&ctx),
        _ => {}
    }
}

#[cfg(test)]
#[expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test scaffolding: a harness that cannot stand up its socket has \
              nothing to assert, so failing loudly there IS the check"
)]
mod tests;
