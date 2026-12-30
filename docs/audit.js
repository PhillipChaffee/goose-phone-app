const fs = require('fs');
const os = require('os');
const path = require('path');
const { chromium } = require('playwright');

const STATES = path.join(__dirname, 'gallery-states.json');
const ASSETS = path.join(__dirname, '..', 'assets');
const STYLE_SOURCE = path.join(__dirname, '..', 'src', 'css.rs');
function embeddedStylesheets(source) {
  const block = /^pub\(crate\) const STYLES: &str = concat!\(([\s\S]*?)^\);/m.exec(source);
  if (!block) throw new Error('Missing STYLES declaration in src/css.rs');
  const sheets = [];
  for (const line of block[1].split('\n')) {
    const code = line.split('//', 1)[0].trim();
    if (!code) continue;
    const item = /^include_str!\("(\.\.\/assets\/[^"]+\.css)"\),?$/.exec(code);
    if (!item) throw new Error(`Unrecognized stylesheet in src/css.rs: ${code}`);
    sheets.push(path.resolve(path.dirname(STYLE_SOURCE), item[1]));
  }
  if (!sheets.length) throw new Error('Empty STYLES declaration in src/css.rs');
  return sheets;
}
const STYLESHEETS = embeddedStylesheets(fs.readFileSync(STYLE_SOURCE, 'utf8'));
for (const sheet of STYLESHEETS) {
  if (!fs.existsSync(sheet) || fs.statSync(sheet).size === 0) {
    console.error(`${sheet} is missing or empty — every screen it styles would be measured against the UA defaults`);
    process.exit(1);
  }
}

const NAV_RS = path.join(__dirname, '..', 'src', 'nav.rs');
const DESTINATION = /\n\s*id:\s*"([^"]+)",\n\s*label:\s*"([^"]+)",/g;
const DESTINATION_FIELD = /\n\s*(?:id|label):\s*"/g;
const coverage = (states) => {
  const gaps = [];
  const nav = fs.readFileSync(NAV_RS, 'utf8');
  const dests = [...nav.matchAll(DESTINATION)];
  const fields = (nav.match(DESTINATION_FIELD) || []).length;
  if (!dests.length || dests.length * 2 !== fields) {
    gaps.push(`${NAV_RS} holds ${fields} destination \`id\`/\`label\` fields but only`
      + ` ${dests.length} that this file can read as a pair — the loop below would be`
      + ' checking a coverage claim over the wrong set, or over none');
  }

  const active = new Set();
  for (const { label, body } of states) {
    if (label.startsWith('desktop-') || !body.includes('class="drawer-brand"')) {
      gaps.push(`${label} is missing a valid phone capture`);
      continue;
    }
    const button = body.match(/<button class="drawer-item active"[^>]*>([\s\S]*?)<\/button>/);
    if (button) active.add(button[1].replace(/<[^>]*>/g, '').trim());
  }
  for (const [, id, label] of dests) {
    if (!active.has(label)) gaps.push(`no phone capture shows the ${id} root as active`);
  }
  if (!states.some((state) => stateIsAway(state.body))) {
    gaps.push('no phone state carries a .scroll-bottom button to test Jump to latest');
  }
  return gaps;
};

const FONT_DIR = path.join(__dirname, 'fonts');
const FONTS = [
  {
    token: '--font-sans',
    family: 'Audit Sans',
    file: 'inter-latin-standard-normal.woff2',
    standsFor: 'San Francisco',
    applePath: '/System/Library/Fonts/SFNS.ttf',
    metrics: { ascent: 97, descent: 21, lineGap: 0 },
  },
  {
    token: '--font-serif',
    family: 'Audit Serif',
    file: 'literata-latin-standard-normal.woff2',
    standsFor: 'New York',
    applePath: '/System/Library/Fonts/NewYork.ttf',
    metrics: { ascent: 95, descent: 24, lineGap: 0 },
    sizeAdjust: 0.977,
  },
  {
    token: '--font-mono',
    family: 'Audit Mono',
    file: 'jetbrains-mono-latin-wght-normal.woff2',
    standsFor: 'SF Mono',
    applePath: '/System/Library/Fonts/SFNSMono.ttf',
    metrics: { ascent: 97, descent: 21, lineGap: 0 },
    sizeAdjust: 61.8163 / 60,
  },
];
const LEFTOVERS = [{
  family: 'Audit Leftovers',
  file: 'noto-sans-math-marks.woff2',
  standsFor: 'whatever the host would have chosen',
  metrics: { ascent: 97, descent: 21, lineGap: 0 },
}];
for (const font of [...FONTS, ...LEFTOVERS]) {
  const file = path.join(FONT_DIR, font.file);
  if (!fs.existsSync(file) || fs.statSync(file).size === 0) {
    console.error(`${file} is missing or empty — without it this would measure the host's fonts and disagree with CI`);
    process.exit(1);
  }
  font.path = file;
}
const face = (font) => {
  const adjust = font.sizeAdjust || 1;
  const pct = (v) => `${(v / adjust).toFixed(4)}%`;
  return `@font-face{font-family:"${font.family}";`
    + `src:url(data:font/woff2;base64,${fs.readFileSync(font.path).toString('base64')}) format("woff2");`
    + 'font-weight:100 900;font-style:normal;font-display:block;'
    + `ascent-override:${pct(font.metrics.ascent)};`
    + `descent-override:${pct(font.metrics.descent)};`
    + `line-gap-override:${pct(font.metrics.lineGap)};`
    + (font.sizeAdjust ? `size-adjust:${(font.sizeAdjust * 100).toFixed(4)}%;` : '')
    + '}';
};
const STACK = (font) => [font, ...LEFTOVERS].map((f) => `'${f.family}'`).join(', ');
const FONT_CSS = [...FONTS, ...LEFTOVERS].map(face).join('\n')
  + `\n:root{${FONTS.map((font) => `${font.token}:${STACK(font)};`).join('')}}`;

const LAUNCH = { args: ['--font-render-hinting=none'] };

const PINNED = [...FONTS, ...LEFTOVERS].map((font) => font.family);
const familyLeaks = (pinned) => [...new Set([...document.querySelectorAll('*')]
  .filter((el) => {
    const cs = getComputedStyle(el);
    if (cs.display === 'none' || cs.visibility === 'hidden') return false;
    return [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
  })
  .filter((el) => {
    const fam = getComputedStyle(el).fontFamily;
    return !pinned.some((p) => fam.includes(p));
  })
  .map((el) => {
    const cls = typeof el.className === 'string' ? el.className.trim() : '';
    return `${el.tagName.toLowerCase()}${cls ? `.${cls.split(/\s+/).join('.')}` : ''}`
      + ` computes font-family: ${getComputedStyle(el).fontFamily}`;
  }))];

const platformFonts = async (page, selector) => {
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('DOM.enable');
  await cdp.send('CSS.enable');
  const { root } = await cdp.send('DOM.getDocument', { depth: 1 });
  const { nodeId } = await cdp.send('DOM.querySelector', { nodeId: root.nodeId, selector });
  const { fonts } = await cdp.send('CSS.getPlatformFontsForNode', { nodeId });
  await cdp.detach();
  return fonts;
};

const SCALES = [16, 17, 23, 53];

const SIZES = [
  { width: 320, height: 568 },
  { width: 360, height: 800 },
  { width: 375, height: 667 },
  { width: 390, height: 844 },
  { width: 402, height: 874, reference: true },
  { width: 440, height: 956 },
];

const AT_REST_CSS = '*, *::before, *::after { transition: none !important;'
  + ' animation: none !important; }';

const AWAY_CLASS = 'away-from-bottom';
const AWAY_CELLS = [false, true];
const stateIsAway = (body) => [...body.matchAll(/class="([^"]*)"/g)]
  .some(([, value]) => value.split(/\s+/).includes('scroll-bottom'));

const AWAY_SETTLED = ({ cls, on }) => {
  document.body.classList.toggle(cls, on);
  const el = document.querySelector('.scroll-bottom');
  if (!el) return ['it renders no `.scroll-bottom` at this size'];
  const cs = getComputedStyle(el);
  const m = new DOMMatrixReadOnly(cs.transform === 'none' ? '' : cs.transform);
  const problems = [];
  const want = on ? 0 : 8;
  if (Math.abs(m.f - want) > 0.01) {
    problems.push(`the disc sits at translateY(${m.f.toFixed(2)}px) where the sheet`
      + ` puts it at ${want} — a transition read in flight, or a rule that has moved`);
  }
  if (on && cs.pointerEvents !== 'auto') {
    problems.push(`it is still \`pointer-events: ${cs.pointerEvents}\` with the class on,`
      + ' so it is not in the hit test and the OCCLUDED walk cannot see it');
  }
  return problems;
};

const REFERENCE = SIZES.filter((z) => z.reference);
if (REFERENCE.length !== 1) {
  console.error(`exactly one SIZES entry must carry reference for CONTRAST, found ${REFERENCE.length}`);
  process.exit(1);
}

const OCCLUSION_KNOWN = [];

const FILL_KNOWN = [
  'span.dot-anim',
];

const LEDGER_MARK = 'LEDGER ';

const LONGEST = {
  '.chip-label': 'Qwen3 Coder 480B A35B Instruct',
  '.chip-model': 'Qwen3 Coder 480B A35B Instruct',
  '.diff-name': 'transcript_folding_and_permission_merge_regression.rs',
  '.session-title': 'Refactor the transcript folding so streamed parts land in order',
  '.session-ask-title': 'Approve or deny curl -sSL https://raw.githubusercontent.com/example/really-long-org-name/main/scripts/install.sh',
  '.topbar > .title': 'Refactor the transcript folding so streamed parts land in order',
  '.titlegroup > .title': 'Refactor the transcript folding so streamed parts land in order',
  '.setting-value': 'npx -y @modelcontextprotocol/server-filesystem /srv/goose/workspaces/current',
  '.session-meta > span': 'Every weekday at 09:00 America/Los_Angeles · 20250823_140512_9f3ab2',
};

const anchorClass = (sel) => sel.split(/[\s>]+/).filter((part) => part.startsWith('.')).pop().slice(1);

const stressed = (states) => states.flatMap((state) => {
  const hits = Object.entries(LONGEST).filter(([sel]) => state.body.includes(anchorClass(sel)));
  if (!hits.length) return [];
  return [{
    label: `${state.label} (long text)`,
    body: state.body,
    swap: Object.fromEntries(hits),
  }];
});

const GEOMETRY = ({ mark, ledger }) => {
  const out = [];
  const px = (v) => parseFloat(v) || 0;
  const vw = document.documentElement.clientWidth;
  const vh = document.documentElement.clientHeight;
  const edge = px(getComputedStyle(document.documentElement).getPropertyValue('--edge'));
  const corners = ['TopLeft', 'TopRight', 'BottomRight', 'BottomLeft'];
  const rad = (cs) => corners.map((c) => px(cs[`border${c}Radius`]));
  const name = (el) => {
    const cls = typeof el.className === 'string' ? el.className.trim() : '';
    return el.tagName.toLowerCase() + (cls ? `.${cls.split(/\s+/).join('.')}` : '');
  };
  const clipper = (el) => {
    for (let p = el.parentElement; p; p = p.parentElement) {
      if (getComputedStyle(p).overflow !== 'visible') return p;
    }
    return null;
  };
  const spansRegion = (el) => {
    let r = el.getBoundingClientRect();
    for (let p = el.parentElement; p; p = p.parentElement) {
      if (Math.abs(r.width - p.clientWidth) > 0.5 && Math.abs(r.height - p.clientHeight) > 0.5) {
        return false;
      }
      r = p.getBoundingClientRect();
    }
    return true;
  };
  const inHorizontalScroller = (el) => {
    for (let p = el.parentElement; p; p = p.parentElement) {
      const ps = getComputedStyle(p);
      if (/auto|scroll/.test(ps.overflowX) && ps.overflowY === 'hidden'
          && p.scrollWidth > p.clientWidth + 1) return true;
      if (ps.overflow !== 'visible') return false;
    }
    return false;
  };

  const gridLines = (grid) => {
    const kids = [...grid.children].filter((k) => {
      const ks = getComputedStyle(k);
      if (ks.display === 'none' || ks.visibility === 'hidden') return false;
      return k.getClientRects().length > 0;
    }).sort((a, b) => a.getBoundingClientRect().top - b.getBoundingClientRect().top);
    const lines = [];
    let edge = -Infinity;
    for (const kid of kids) {
      const kr = kid.getBoundingClientRect();
      if (kr.top >= edge - 0.5) lines.push([]);
      edge = Math.max(edge, kr.bottom);
      lines[lines.length - 1].push(kid);
    }
    return lines;
  };
  const inlineExtent = (el) => {
    const range = document.createRange();
    let lo = Infinity;
    let hi = -Infinity;
    const eat = (b) => {
      if (b.width === 0) return;
      lo = Math.min(lo, b.left);
      hi = Math.max(hi, b.right);
    };
    const walkInto = (node) => {
      for (const kid of node.childNodes) {
        if (kid.nodeType === 3) {
          if (!kid.data.trim()) continue;
          range.selectNodeContents(kid);
          for (const b of range.getClientRects()) eat(b);
        } else if (kid.nodeType === 1) {
          const ks = getComputedStyle(kid);
          if (ks.display === 'none' || ks.visibility === 'hidden') continue;
          if (kid.children.length === 0 && !kid.textContent.trim()) {
            eat(kid.getBoundingClientRect());
          }
          walkInto(kid);
        }
      }
    };
    walkInto(el);
    return hi > lo ? hi - lo : 0;
  };

  for (const el of document.querySelectorAll('*')) {
    const cs = getComputedStyle(el);
    if (cs.display === 'none' || cs.visibility === 'hidden') continue;
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) continue;
    const tag = el.tagName.toLowerCase();

    const parked = r.right <= 0.5 || r.left >= vw - 0.5;
    const insideClippingSvg = !!el.ownerSVGElement
      && getComputedStyle(el.ownerSVGElement).overflow !== 'visible';
    if (!parked && !insideClippingSvg
        && (r.right > vw + 0.5 || r.left < -0.5) && !inHorizontalScroller(el)) {
      out.push(`OVERFLOW-X   ${name(el)} left=${r.left.toFixed(0)} right=${r.right.toFixed(0)} vw=${vw}`);
    }

    const cb = el.offsetParent;
    const cbWidth = cb ? cb.getBoundingClientRect().width : vw;
    if (!parked && /absolute|fixed/.test(cs.position) && cbWidth >= vw - 0.5) {
      const gaps = [r.left, vw - r.right];
      if (gaps.some((g) => Math.abs(g - edge) < 0.5) && Math.min(...gaps) < edge - 0.5) {
        out.push(`GUTTER       ${name(el)} left=${r.left.toFixed(0)} right=${(vw - r.right).toFixed(0)} from the edges, gutter=${edge}`);
      }
    }

    if (parked) continue;
    const laysOutBoxes = cs.display.includes('flex') || cs.display.includes('grid');
    if (!laysOutBoxes
        && el.scrollWidth > el.clientWidth + 1
        && cs.overflowX === 'hidden'
        && cs.textOverflow !== 'ellipsis') {
      out.push(`CLIPPED-X    ${name(el)} scroll=${el.scrollWidth} client=${el.clientWidth}`);
    }

    if (cs.display.includes('grid')) {
      for (const line of gridLines(el)) {
        if (line.length < 2) continue;
        const cut = [];
        for (const cell of line) {
          for (const leaf of [cell, ...cell.querySelectorAll('*')]) {
            if (leaf.children.length || !leaf.textContent.trim()) continue;
            if (!leaf.getClientRects().length) continue;
            if (leaf.scrollWidth > leaf.clientWidth + 1) cut.push({ cell, leaf });
          }
        }
        if (!cut.length) continue;
        const slack = line.map((c) => c.getBoundingClientRect().width - inlineExtent(c));
        for (const { cell, leaf } of cut) {
          for (const [j, rival] of line.entries()) {
            if (rival === cell) continue;
            if (slack[j] > leaf.clientWidth + 0.5) {
              out.push(`ROW-OUTBID   ${name(el)} gives ${name(leaf)} ${leaf.clientWidth}px`
                + ` for ${leaf.scrollWidth}px of text, while ${name(rival)} on the same line`
                + ` holds ${slack[j].toFixed(0)}px it is not using`);
            }
          }
        }
      }
    }

    if (/hidden|clip/.test(cs.overflowY)
        && cs.webkitLineClamp === 'none'
        && el.scrollHeight > el.clientHeight + 1) {
      out.push(`CLIPPED-Y    ${name(el)} scroll=${el.scrollHeight} client=${el.clientHeight}`);
    }

    if (cs.overflowX === 'visible' && cs.overflowY === 'visible') {
      let ink = null;
      const add = (b) => {
        if (b.width === 0 && b.height === 0) return;
        ink = ink
          ? {
            left: Math.min(ink.left, b.left),
            right: Math.max(ink.right, b.right),
            top: Math.min(ink.top, b.top),
            bottom: Math.max(ink.bottom, b.bottom),
          }
          : { left: b.left, right: b.right, top: b.top, bottom: b.bottom };
      };
      for (const kid of el.children) {
        const ks = getComputedStyle(kid);
        if (ks.position !== 'static' || ks.float !== 'none') continue;
        if (!kid.checkVisibility()) continue;
        add(kid.getBoundingClientRect());
      }
      for (const node of el.childNodes) {
        if (node.nodeType !== 3) continue;
        const raw = node.textContent;
        const from = raw.length - raw.trimStart().length;
        const to = raw.trimEnd().length;
        if (from >= to) continue;
        const range = document.createRange();
        range.setStart(node, from);
        range.setEnd(node, to);
        add(range.getBoundingClientRect());
      }
      if (ink) {
        const hangs = /^pre-wrap|^preserve$/.test(cs.whiteSpace);
        const over = Math.max(
          r.top - ink.top, ink.bottom - r.bottom,
          ...(hangs ? [] : [r.left - ink.left, ink.right - r.right]),
        );
        if (over > 1) {
          out.push(`SPILL        ${name(el)} content leaves the box by ${over.toFixed(0)}px`);
        }
      }
    }

    const filled = cs.backgroundColor !== 'rgba(0, 0, 0, 0)';
    const boxed = px(cs.borderTopWidth) > 0 && px(cs.borderLeftWidth) > 0 && px(cs.borderBottomWidth) > 0;
    const fullScreen = r.width >= vw - 0.5 || r.height >= vh - 0.5;
    const clip = clipper(el);
    const flush = clip && Math.max(...rad(getComputedStyle(clip))) > 0
      && r.width + 0.5 >= clip.clientWidth;
    if ((filled || boxed) && !fullScreen && !flush && Math.max(...rad(cs)) === 0
        && r.width > 24 && r.height > 12 && tag !== 'html' && tag !== 'body'
        && !spansRegion(el)) {
      out.push(`SQUARE       ${name(el)} ${r.width.toFixed(0)}x${r.height.toFixed(0)}`);
    }
    if (tag === 'button' && (r.height < 32 || r.width < 32)) {
      out.push(`SMALL-TAP    ${name(el)} ${r.width.toFixed(0)}x${r.height.toFixed(0)}`);
    }
  }

  const bars = [...document.querySelectorAll('.topbar')];
  for (const bar of bars) {
    const heading = bar.querySelector(':scope > .title, :scope > .titlegroup');
    if (heading && heading.getClientRects().length) {
      const h = heading.getBoundingClientRect();
      const b = bar.getBoundingClientRect();
      if (h.top < b.top - 0.5 || h.bottom > b.bottom + 0.5) {
        out.push(`TITLE-TALLER ${name(heading)} ${h.top.toFixed(0)}..${h.bottom.toFixed(0)}`
          + ` outside the bar's ${b.top.toFixed(0)}..${b.bottom.toFixed(0)}`);
      }
      for (const group of bar.querySelectorAll(
        ':scope > .icon-btn, :scope > .topbar-actions, :scope > .conn-badge',
      )) {
        const g = group.getBoundingClientRect();
        const over = Math.min(h.right, g.right) - Math.max(h.left, g.left);
        if (over > 0.5) {
          out.push(`TITLE-COLLIDE ${name(heading)} overlaps ${name(group)} by ${over.toFixed(0)}px`);
        }
      }
    }
  }

  for (const el of document.querySelectorAll('*')) {
    const p = el.parentElement;
    if (!p) continue;
    const ps = getComputedStyle(p);
    if (ps.overflow === 'visible') continue;
    const pr = Math.min(...rad(ps));
    const cr = Math.min(...rad(getComputedStyle(el)));
    if (pr > 0 && pr < 100 && cr < 100 && cr > pr + 0.6) {
      out.push(`RADIUS-NEST  ${name(el)} ${cr}px inside ${name(p)} ${pr}px`);
    }
  }

  const app = document.querySelector('.app');
  const scroller = document.querySelector('.scroll');
  const [bar] = bars;
  if (app && bar && getComputedStyle(app, '::before').display !== 'none') {
    const scrim = parseFloat(getComputedStyle(app, '::before').height) || 0;
    const fade = parseFloat(getComputedStyle(app).getPropertyValue('--scrim-fade')) || 0;
    const barBottom = bar.getBoundingClientRect().bottom;
    if (scrim - fade < barBottom - 0.5) {
      out.push(`SCRIM        solid to ${(scrim - fade).toFixed(0)}px but the bar ends at ${barBottom.toFixed(0)}px — the fade crosses the title`);
    }
    if (scroller) {
      const pad = scroller.getBoundingClientRect().top + parseFloat(getComputedStyle(scroller).paddingTop);
      if (scrim - pad > 0.5) {
        out.push(`SCRIM        content starts ${(scrim - pad).toFixed(1)}px inside the ${scrim}px chrome scrim`);
      }
    }
  }

  for (const el of document.querySelectorAll('.diff-line, .setting-row, .drawer-item, .session-item')) {
    const cs = getComputedStyle(el);
    if (cs.display === 'none' || cs.visibility === 'hidden') continue;
    if (!el.checkVisibility()) continue;
    if (el.getBoundingClientRect().height < 1) {
      const cls = typeof el.className === 'string' ? el.className.trim() : '';
      out.push(`COLLAPSED    .${cls.split(/\s+/).join('.')} has no height — empty content generates no line box`);
    }
  }

  const INTERACTIVE = 'a[href], button, summary, input, select, textarea,'
    + ' [role="button"], [role="radio"], [role="tab"], [role="link"],'
    + ' [role="switch"], [role="checkbox"], [tabindex]:not([tabindex="-1"])';
  const overPage = (el) => {
    const b = el.getBoundingClientRect();
    return b.width >= vw - 0.5 && b.height >= vh - 0.5;
  };
  const covered = new Map();
  for (const el of document.querySelectorAll(INTERACTIVE)) {
    const cs = getComputedStyle(el);
    if (cs.display === 'none' || cs.visibility === 'hidden') continue;
    if (!el.checkVisibility()) continue;
    if (cs.pointerEvents === 'none' || el.disabled) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) continue;
    if (r.right <= 0.5 || r.left >= vw - 0.5 || r.bottom <= 0.5 || r.top >= vh - 0.5) continue;
    for (const fy of [0.15, 0.5, 0.85]) {
      for (const fx of [0.15, 0.5, 0.85]) {
        const x = r.left + r.width * fx;
        const y = r.top + r.height * fy;
        if (x < 0 || y < 0 || x >= vw || y >= vh) continue;
        const stack = document.elementsFromPoint(x, y);
        const at = stack.indexOf(el);
        const above = at < 0 ? stack : stack.slice(0, at);
        if (above.some(overPage)) continue;
        const blocker = above.find((b) => !b.contains(el) && !el.contains(b));
        if (!blocker) continue;
        let layer = blocker;
        for (let p = blocker; p && !p.contains(el); p = p.parentElement) {
          const ps = getComputedStyle(p);
          if (/absolute|fixed|sticky/.test(ps.position) || ps.zIndex !== 'auto') layer = p;
        }
        const key = `${name(layer)} >> ${name(el)}`;
        covered.set(key, (covered.get(key) || 0) + 1);
      }
    }
  }
  for (const [key, n] of covered) {
    if (ledger.includes(key)) {
      out.push(`${mark}${key}`);
      continue;
    }
    const [layer] = key.split(' >> ');
    out.push(`OCCLUDED     ${key} at ${n} of 9 points — ${layer} is painted over a control`
      + ' it neither contains nor sits inside, with nothing full-screen between them');
  }
  return out;
};

const CONTRAST = ({ mark, ledger }) => {
  const parse = (c) => {
    const k = c.startsWith('color(') ? 255 : 1;
    const m = c.match(/[\d.]+/g).map(Number);
    return { r: m[0] * k, g: m[1] * k, b: m[2] * k, a: m.length > 3 ? m[3] : 1 };
  };
  const over = (fg, bg) => ({
    r: fg.r * fg.a + bg.r * (1 - fg.a),
    g: fg.g * fg.a + bg.g * (1 - fg.a),
    b: fg.b * fg.a + bg.b * (1 - fg.a),
    a: 1,
  });
  const lum = (c) => {
    const f = (v) => { const s = v / 255; return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4; };
    return 0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b);
  };
  const ratio = (a, b) => {
    const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
    return (hi + 0.05) / (lo + 0.05);
  };
  const backdrop = (el) => {
    let cur = el;
    let acc = null;
    while (cur) {
      const c = parse(getComputedStyle(cur).backgroundColor);
      if (c.a > 0) acc = acc ? over(acc, c) : c;
      if (acc && acc.a >= 0.999) return acc;
      cur = cur.parentElement;
    }
    return acc || { r: 255, g: 255, b: 255, a: 1 };
  };

  const out = [];
  for (const el of document.querySelectorAll('*')) {
    const cs = getComputedStyle(el);
    if (cs.display === 'none' || cs.visibility === 'hidden') continue;
    if (parseFloat(cs.opacity) < 0.99) continue;
    const hasOwnText = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
    if (!hasOwnText) continue;
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) continue;

    const bg = backdrop(el);
    let fg = parse(cs.color);
    if (fg.a === 0) continue;
    if (fg.a < 1) fg = over(fg, bg);
    const size = parseFloat(cs.fontSize);
    const large = size >= 18.66 || (size >= 14 && (parseInt(cs.fontWeight, 10) || 400) >= 700);
    const need = large ? 3 : 4.5;
    const got = ratio(fg, bg);
    if (got < need) {
      const cls = typeof el.className === 'string' ? el.className.trim() : '';
      const id = el.tagName.toLowerCase() + (cls ? `.${cls.split(/\s+/).join('.')}` : '');
      out.push(`CONTRAST     ${got.toFixed(2)}:1 (need ${need}) ${id} @${size}px  "${el.textContent.trim().slice(0, 34)}"`);
    }
  }

  for (const el of document.querySelectorAll('.icon')) {
    const cs = getComputedStyle(el);
    if (cs.display === 'none' || cs.visibility === 'hidden') continue;
    if (parseFloat(cs.opacity) < 0.99) continue;
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) continue;
    const bg = backdrop(el);
    let fg = parse(cs.color);
    if (fg.a < 1) fg = over(fg, bg);
    const got = ratio(fg, bg);
    if (got < 3) {
      const owner = el.parentElement;
      const cls = owner && typeof owner.className === 'string' ? owner.className.trim() : '';
      out.push(`ICON-CONTRAST ${got.toFixed(2)}:1 (need 3) icon in ${cls ? `.${cls.split(/\s+/).join('.')}` : owner?.tagName.toLowerCase()}`);
    }
  }

  const nameOf = (el) => {
    const cls = typeof el.className === 'string' ? el.className.trim() : '';
    return el.tagName.toLowerCase() + (cls ? `.${cls.split(/\s+/).join('.')}` : '');
  };
  const vw = document.documentElement.clientWidth;
  const vh = document.documentElement.clientHeight;
  const marked = new Set();
  for (const el of document.querySelectorAll('*')) {
    const cs = getComputedStyle(el);
    if (cs.display === 'none' || cs.visibility === 'hidden') continue;
    if (!el.checkVisibility()) continue;
    if (parseFloat(cs.opacity) < 0.99) continue;
    if (el.children.length || el.textContent.trim()) continue;
    if (el.ownerSVGElement) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) continue;
    const own = parse(cs.backgroundColor);
    if (own.a === 0) continue;
    if (['Top', 'Right', 'Bottom', 'Left'].some((s) => parseFloat(cs[`border${s}Width`]) > 0)) continue;
    if (r.width >= vw - 0.5 && r.height >= vh - 0.5) continue;
    const bg = el.parentElement ? backdrop(el.parentElement) : { r: 255, g: 255, b: 255, a: 1 };
    const got = ratio(own.a < 1 ? over(own, bg) : own, bg);
    if (got >= 3) continue;
    const id = nameOf(el);
    if (ledger.includes(id)) {
      marked.add(`${mark}${id}`);
      continue;
    }
    out.push(`FILL-CONTRAST ${got.toFixed(2)}:1 (need 3) ${id} ${r.width.toFixed(0)}x${r.height.toFixed(0)}`
      + ' — a mark with no text, no children and no edge, so its fill is the whole of it');
  }
  out.push(...marked);
  return out;
};

const MEDIAN_BOUND = 0.05;

const compareFonts = async (states) => {
  const missing = FONTS.filter((font) => !fs.existsSync(font.applePath));
  if (missing.length) {
    console.error(`this comparison needs the real faces, which only macOS has: ${missing.map((font) => `${font.standsFor} (${font.applePath})`).join(', ')} not found`);
    process.exit(1);
  }
  const strings = new Set(Object.values(LONGEST));
  for (const state of states) {
    for (const [, text] of state.body.matchAll(/>([^<>]+)</g)) {
      const t = text.replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>').trim();
      if (t) strings.add(t);
    }
  }
  const words = new Set();
  for (const text of strings) for (const word of text.split(/\s+/)) if (word) words.add(word);

  const real = FONTS.map((font) => `@font-face{font-family:"${font.standsFor}";`
    + `src:url(data:font/ttf;base64,${fs.readFileSync(font.applePath).toString('base64')});`
    + 'font-weight:100 900;font-display:block;}').join('\n');
  const browser = await chromium.launch(LAUNCH);
  const page = await browser.newPage();
  await page.setContent(`<!doctype html><html><head><style>${FONT_CSS}\n${real}</style></head><body></body></html>`);

  const runs = await page.evaluate(async ({ pairs, strings, words, scales }) => {
    for (const [stand, real] of pairs) {
      for (const family of [stand, real]) {
        try { await document.fonts.load(`100px "${family}"`, 'Hxg'); } catch {}
      }
    }
    await document.fonts.ready;
    const span = document.createElement('span');
    span.style.cssText = 'position:absolute;white-space:pre;';
    document.body.appendChild(span);
    const width = (text, family, size, weight) => {
      span.style.font = `${weight} ${size}px "${family}"`;
      span.textContent = text;
      return span.getBoundingClientRect().width;
    };
    const out = [];
    for (const [stand, real] of pairs) {
      for (const [what, list] of [['strings', strings], ['words', words]]) {
        for (const { root, size, weight } of scales) {
          const ratios = list.map((text) => {
            const base = width(text, real, size, weight);
            return { text, r: base > 0 ? width(text, stand, size, weight) / base : 1 };
          }).filter((x) => Number.isFinite(x.r)).sort((a, b) => a.r - b.r);
          out.push({
            stand,
            real,
            what,
            root,
            size,
            weight,
            min: ratios[0],
            median: ratios[Math.floor(ratios.length / 2)],
            max: ratios[ratios.length - 1],
            n: ratios.length,
          });
        }
      }
    }
    return out;
  }, {
    pairs: FONTS.map((font) => [font.family, font.standsFor]),
    strings: [...strings],
    words: [...words],
    scales: SCALES.flatMap((root) => [
      { root, size: root, weight: 400 },
      { root, size: root * 0.875, weight: 600 },
    ]),
  });
  await browser.close();

  let worst = 0;
  for (const run of runs) {
    worst = Math.max(worst, Math.abs(run.median.r - 1));
    console.log(`${run.stand} vs ${run.real.padEnd(14)} ${run.what.padEnd(7)} root ${String(run.root).padStart(2)}px @${run.size.toFixed(2)}px/${run.weight}  `
      + `median ${run.median.r.toFixed(3)}  min ${run.min.r.toFixed(3)} ("${run.min.text.slice(0, 24)}")  max ${run.max.r.toFixed(3)} ("${run.max.text.slice(0, 24)}")  n=${run.n}`);
  }
  console.log(`\nWidest median deviation: ${(worst * 100).toFixed(1)}% (bound ${(MEDIAN_BOUND * 100).toFixed(0)}%).`);
  if (worst > MEDIAN_BOUND) {
    console.error('a stand-in has drifted past the bound this gate rests on — pick a closer face or move the bound and say why');
    process.exit(1);
  }
};

async function main() {
  const arg = process.argv[2] || 'both';
  const themes = arg === 'both' ? ['light', 'dark'] : [arg];

  if (!fs.existsSync(STATES)) {
    console.error(`no ${STATES}; run scripts/capture-gallery.py first`);
    process.exit(1);
  }
  const states = Object.entries(JSON.parse(fs.readFileSync(STATES, "utf8")))
    .map(([label, body]) => ({ label, body }));
  if (states.length === 0) {
    console.error(`${STATES} is empty`);
    process.exit(1);
  }
  const gaps = coverage(states);
  if (gaps.length) {
    console.error(`${STATES} does not cover what this run claims to check:\n  ${gaps.join('\n  ')}`);
    process.exit(1);
  }
  states.push(...stressed(states));

  if (arg === 'fonts') {
    await compareFonts(states);
    return;
  }

  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'ui-audit-'));
  const fontSheet = path.join(tmp, 'audit-fonts.css');
  fs.writeFileSync(fontSheet, FONT_CSS);
  const atRestSheet = path.join(tmp, 'audit-at-rest.css');
  fs.writeFileSync(atRestSheet, AT_REST_CSS);
  const sheets = [...STYLESHEETS, atRestSheet, fontSheet];
  const browser = await chromium.launch(LAUNCH);

  const corpus = [...new Set(['…', ...states.map((s) => s.body).join(''),
    ...Object.values(LONGEST).join('')])].join('');
  {
    const page = await browser.newPage();
    await page.setContent(`<!doctype html><html><head><style>${FONT_CSS}</style></head><body>`
      + FONTS.map((font, i) => `<div id="f${i}" style="font-family:${STACK(font)}">`
        + corpus.replace(/[&<>]/g, (c) => `&#${c.charCodeAt(0)};`) + '</div>').join('')
      + '</body></html>');
    await page.evaluate(() => document.fonts.ready);
    const leaked = [];
    for (const [i, font] of FONTS.entries()) {
      for (const used of await platformFonts(page, `#f${i}`)) {
        if (!used.isCustomFont) leaked.push(`${font.token} (${font.file} then ${LEFTOVERS.map((f) => f.file).join(' then ')}) fell through to the host's ${used.familyName} for ${used.glyphCount} glyph${used.glyphCount > 1 ? 's' : ''}`);
      }
    }
    await page.close();
    if (leaked.length) {
      console.error(`the measurement faces do not cover this app's text, so this run would measure the host's fonts and disagree with CI:\n  ${leaked.join('\n  ')}`);
      process.exit(1);
    }
  }

  let findings = 0;
  const ledgerUsed = new Set();

  for (const theme of themes) {
    const page = await browser.newPage({
      viewport: { width: SIZES[0].width, height: SIZES[0].height },
    });
    await page.emulateMedia({ colorScheme: theme, reducedMotion: 'no-preference' });

    for (const [i, state] of states.entries()) {
      const file = path.join(tmp, `state-${i}.html`);
      fs.writeFileSync(file,
        '<!doctype html><html lang="en"><head><meta charset="utf-8">'
        + sheets.map((href) => `<link rel="stylesheet" href="${href}">`).join('')
        + `</head><body>${state.body}</body></html>`);
      await page.goto(`file://${file}`, { waitUntil: 'load' });
      await page.evaluate(() => document.fonts.ready);
      const leaks = await page.evaluate(familyLeaks, PINNED);
      if (leaks.length) {
        console.error(`${state.label} [${theme}] lays out text in a family this run did not pin, so its numbers are the host's:\n  ${leaks.join('\n  ')}`);
        process.exit(1);
      }
      if (state.swap) {
        await page.evaluate((swap) => {
          for (const [sel, text] of Object.entries(swap)) {
            document.querySelectorAll(sel).forEach((el) => {
              if (el.firstElementChild) return;
              el.textContent = text;
            });
          }
        }, state.swap);
      }
      const disc = stateIsAway(state.body);
      const aways = disc ? AWAY_CELLS : [false];
      for (const size of SIZES) {
        await page.setViewportSize({ width: size.width, height: size.height });
        await page.evaluate(() => {
          for (const el of document.querySelectorAll('*')) el.getBoundingClientRect();
        });
        for (const [s, scale] of SCALES.entries()) {
          await page.evaluate((px) => {
            document.documentElement.style.fontSize = `${px}px`;
          }, scale);
          for (const away of aways) {
            if (disc) {
              const unsettled = await page.evaluate(AWAY_SETTLED, { cls: AWAY_CLASS, on: away });
              if (unsettled.length) {
                console.error(`${state.label} carries a \`.scroll-bottom\` but ${unsettled.join('; ')}`
                  + ` — so the \`${away ? 'scrolled up' : 'at the bottom'}\` cell of the`
                  + ' away-from-bottom axis is not the frame it claims to be. Has'
                  + " assets/shared.css's `body.away-from-bottom .scroll-bottom` been"
                  + ' renamed, or src/viewport.rs stopped writing that class?');
                process.exit(1);
              }
            }
            let colour = [];
            if (s === 0 && size.reference) {
              colour = await page.evaluate(CONTRAST, { mark: LEDGER_MARK, ledger: FILL_KNOWN });
              const override = theme === 'light' ? 'dark' : 'light';
              await page.evaluate((v) => {
                document.documentElement.setAttribute('data-theme', v);
              }, override);
              colour = colour.concat(
                (await page.evaluate(CONTRAST, { mark: LEDGER_MARK, ledger: FILL_KNOWN }))
                  .map((z) => (z.startsWith(LEDGER_MARK) ? z : `${z}  [via data-theme="${override}"]`)),
              );
              await page.evaluate(() => document.documentElement.removeAttribute('data-theme'));
            }
            const walked = [...new Set([
              ...await page.evaluate(GEOMETRY, { mark: LEDGER_MARK, ledger: OCCLUSION_KNOWN }),
              ...colour,
            ])];
            const issues = walked.filter((str) => {
              if (!str.startsWith(LEDGER_MARK)) return true;
              ledgerUsed.add(str.slice(LEDGER_MARK.length));
              return false;
            });
            if (issues.length) {
              findings += issues.length;
              console.log(`\n${state.label}  [${theme}, ${size.width}x${size.height}, root ${scale}px`
                + `${away ? ', scrolled up' : ''}]`);
              issues.forEach((str) => console.log(`  ${str}`));
            }
          }
        }
      }
    }
    await page.close();
  }

  await browser.close();
  fs.rmSync(tmp, { recursive: true, force: true });

  const themeCount = `${themes.length} theme${themes.length > 1 ? 's' : ''}`;
  const discs = states.filter((state) => stateIsAway(state.body)).length;
  const scope = `${states.length} phone states x ${themeCount}`
    + ` x ${SIZES.length} phone sizes (${SIZES.map((z) => `${z.width}x${z.height}`).join('/')})`
    + ` x ${SCALES.length} text sizes (${SCALES.join('/')}px)`
    + `, including ${discs} states with Jump to latest tested at the bottom and scrolled up`;
  const [ref] = REFERENCE;
  const contrastScope = `${ref.width}x${ref.height} at root ${SCALES[0]}px`;
  const themeScope = `\`prefers-color-scheme\` and, in the same cell with the`
    + ' attribute set to the OTHER theme, `data-theme` on the root';
  if (arg === 'both') {
    const stale = [...OCCLUSION_KNOWN, ...FILL_KNOWN].filter((e) => !ledgerUsed.has(e));
    if (stale.length) {
      console.error(`${stale.length} ledger entr${stale.length > 1 ? 'ies name' : 'y names'} a defect this run did not find:`
        + `\n  ${stale.join('\n  ')}\n`
        + 'These lists may only shrink. If the defect is fixed, delete the'
        + ' line — so that the next time it comes back it is a finding and not'
        + ' a line in a list that has stopped being true. If a capture stopped'
        + ' rendering the screen it was on, that is the store having gone stale'
        + ' and the entry still cannot stay.');
      process.exit(1);
    }
  }
  if (findings) {
    console.log(`\n${findings} finding${findings > 1 ? 's' : ''} across ${scope}`
      + ` (contrast at ${contrastScope} only, through ${themeScope}).`);
    process.exit(1);
  }
  console.log(`Clean: no geometry findings across ${scope};`
    + ` no contrast findings at ${contrastScope}, which is where that walk runs,`
    + ` through ${themeScope}.`
    + `\nThe ledgers hold ${OCCLUSION_KNOWN.length} occlusion pair(s) and`
    + ` ${FILL_KNOWN.length} indicator(s) that DID fail and are known — see`
    + ' OCCLUSION_KNOWN and FILL_KNOWN, which may only shrink.');
}

module.exports = { FONT_CSS, STYLESHEETS, LAUNCH, AT_REST_CSS };

if (require.main === module) main();
