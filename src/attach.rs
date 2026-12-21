//! Attaching an image or a file to the message you are about to send.
//!
//! Both backends already carry attachments — ACP's prompt is an array of
//! `ContentBlock`s and `OpenCode`'s is an array of parts — so the work here is
//! the three things neither protocol does for you: getting the bytes off the
//! phone, keeping them to a size a tailnet round trip can survive, and
//! deciding what the transcript remembers afterwards.
//!
//! **Picking** happens in JavaScript (see `PICK_FILES`), because a hidden
//! `<input type="file">` is iOS's photo library, camera and Files sheet for
//! free, and because the read and the downscale are a single round trip that
//! way instead of one per chunk of bytes.
//!
//! **The size rule** is the reason this module has constants at all. A phone
//! photo is several megabytes and base64 adds a third on top, and the code
//! plane's request travels through the session manager's proxy into a
//! container. So an image is downscaled rather than refused — you have just
//! taken the photo; being told it is too big is not an answer — and everything
//! else is capped and refused by name.
//!
//! **What the transcript keeps** is a *thumbnail*, never the payload. The chat
//! views clone their whole state on every keystroke and the Code tab persists
//! its transcript to disk, so an item holding a 250 kB base64 photo is paid
//! for on both, over and over. The full bytes live in the composer's tray
//! until they are sent and then only on the server.

use std::collections::HashMap;

use dioxus::prelude::*;
use goose_acp_client::ContentBlock;
use opencode_client::{Part, PromptPart};
use serde::{Deserialize, Serialize};

use crate::state::{show_toast, AppCtx, ChatItem};

/// How many files one message may carry.
pub(crate) const MAX_ATTACHMENTS: usize = 6;

/// The most one attachment may weigh, after any downscaling. Decimal
/// megabytes, because that is what iOS calls a file size and the cap should
/// read as the same number the phone shows you.
pub(crate) const MAX_FILE_BYTES: u64 = 4_000_000;

/// And across the whole message. Base64 makes the request body a third bigger
/// again, so this is really a ~10.7 MB POST through the gateway.
pub(crate) const MAX_TOTAL_BYTES: u64 = 8_000_000;

/// Longest side an attached image is resized to before it is sent. 1280px
/// keeps text in a screenshot readable, which is the thing most often
/// photographed for an agent, while turning a 12-megapixel camera file into
/// roughly 200 kB.
const IMAGE_EDGE: u32 = 1280;

/// Second try, for an image that is still over the cap at `IMAGE_EDGE` — a
/// panorama, or a screenshot of a very tall page.
const RETRY_EDGE: u32 = 800;

/// Longest side of the thumbnail kept in the transcript.
const THUMB_EDGE: u32 = 192;

/// The most base64 a transcript item will hold as a thumbnail.
///
/// A thumbnail this phone made is 4–8 kB, well inside it. The bound exists
/// for the *other* source: history replays an attachment at the size it was
/// sent, and adopting that would put the payload back into the structure this
/// module exists to keep it out of. Anything larger renders as a named chip.
const THUMB_MAX_CHARS: usize = 24_000;

/// Which composer a pick belongs to. The two keep separate trays for the same
/// reason they keep separate drafts: they are different screens, and a photo
/// picked for a code chat must not ride along on a goose message.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AttachTarget {
    Goose,
    Code,
}

impl AttachTarget {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Goose => "goose",
            Self::Code => "code",
        }
    }

    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "goose" => Some(Self::Goose),
            "code" => Some(Self::Code),
            _ => None,
        }
    }
}

/// What kind of thing an attachment is, as far as the two protocols care.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AttachKind {
    Image,
    Text,
    Binary,
}

/// What the transcript remembers about one attachment.
///
/// Serde derives are for the Code tab's on-device cache, and `thumb` is
/// deliberately included: without it a chat re-opened from the cache would
/// show chips where it had shown photos a moment earlier. It stays small by
/// construction — see `THUMB_MAX_CHARS`.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Attachment {
    pub name: String,
    pub mime: String,
    /// Size of what was sent, in bytes. Zero when it is not known — a
    /// resource link names a file it does not carry.
    pub size: u64,
    /// Base64 JPEG thumbnail, or empty for anything without a picture.
    pub thumb: String,
}

impl Attachment {
    pub(crate) fn kind(&self) -> AttachKind {
        kind_of(&self.mime)
    }

    /// The size as a chip would say it, or nothing when there is no honest
    /// number to give.
    pub(crate) fn size_label(&self) -> String {
        if self.size == 0 {
            String::new()
        } else {
            format_bytes(self.size)
        }
    }

    /// What identifies this file across a history reload — see
    /// [`thumbnail_index`]. Name alone is not enough: every photo taken with
    /// the camera on iOS arrives called `image.jpg`. Mime is deliberately not
    /// part of it, because it is the one field that does not survive the
    /// round trip: a text file is sent declared `text/plain` whatever the
    /// picker called it (see [`code_parts`]).
    fn identity(&self) -> (String, u64) {
        (self.name.clone(), self.size)
    }
}

/// A file picked in the composer and not yet sent.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PendingAttachment {
    pub record: Attachment,
    /// Base64 of the bytes that will be sent.
    pub data: String,
    /// The decoded contents, for a text file. goose takes a text resource as
    /// text rather than as base64, and the browser has already had to decode
    /// the file to know it was text at all.
    pub text: Option<String>,
}

fn kind_of(mime: &str) -> AttachKind {
    if mime.starts_with("image/") {
        AttachKind::Image
    } else if mime.starts_with("text/") || mime == "application/json" || mime == "application/xml" {
        AttachKind::Text
    } else {
        AttachKind::Binary
    }
}

/// Bytes behind a base64 string, without decoding it. Every size this module
/// reports is derived here, so the number on a chip is the number that
/// travelled rather than the size of the file that was picked — which, for a
/// downscaled photo, are nothing like each other.
pub(crate) fn base64_len_to_bytes(data: &str) -> u64 {
    let padding = data.bytes().rev().take_while(|b| *b == b'=').count();
    let len = data.len().saturating_sub(padding) as u64;
    // Four base64 characters carry three bytes.
    len * 3 / 4
}

/// A byte count as a person reads it. Decimal units, matching iOS.
pub(crate) fn format_bytes(n: u64) -> String {
    #[expect(
        clippy::cast_precision_loss,
        reason = "attachment sizes are capped in the low megabytes, orders of \
                  magnitude below where f64 stops representing integers exactly"
    )]
    let bytes = n as f64;
    if n >= 1_000_000 {
        format!("{:.1} MB", bytes / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{} kB", n / 1_000)
    } else {
        format!("{n} B")
    }
}

// ------------------------------------------------------------- the picker

/// Open the sheet, read what was picked, downscale it, hand it back once.
///
/// The gesture is owned by JavaScript, exactly as the phone's swipe and pull
/// are and as the desktop's ⌘R is (`src/viewport.rs` says why at length, and
/// `src/shell/desktop/mod.rs` says it again for the chord): the native renderer round-trips
/// every listened-to event through a synchronous XHR, so by the time a Rust
/// `onclick` handler could call `document::eval` the user gesture is over —
/// and opening a file input outside one is the thing `WKWebView` refuses.
/// A capture-phase listener clicks the input inside the real event instead.
///
/// The bytes are read, resized and base64'd here for the same reason: one
/// message back, not one per chunk.
///
/// Which is also why *every* cap is substituted in, not just the per-file
/// one. The tray is still the authority — it is the side that knows what is
/// already in it — but a selection this side can already see the message will
/// never carry costs a base64 copy, two JSON encodings and a trip through the
/// bridge before Rust gets to say no. Bounding it here can only refuse files
/// [`accept`] would have refused anyway: the tray's headroom is never larger
/// than an empty tray's.
const PICK_FILES: &str = r#"
(() => {
  if (window.__attachWired) return;
  window.__attachWired = true;

  const MAX_BYTES = __MAX_FILE_BYTES__;
  const MAX_FILES = __MAX_ATTACHMENTS__;
  const MAX_TOTAL = __MAX_TOTAL_BYTES__;
  const EDGE = __IMAGE_EDGE__;
  const RETRY_EDGE = __RETRY_EDGE__;
  const THUMB_EDGE = __THUMB_EDGE__;
  const QUALITY = 0.72;
  const RETRY_QUALITY = 0.6;

  // A file the picker hands over with no type at all — common for Files
  // documents — is still worth taking if its name says what it is.
  const TEXTY = /\.(txt|text|md|markdown|rst|json|jsonl|ya?ml|toml|ini|cfg|conf|csv|tsv|log|patch|diff|lock|rs|ts|tsx|js|jsx|mjs|py|rb|go|java|kt|swift|c|h|cc|cpp|hpp|cs|php|sh|bash|zsh|sql|html|css|scss|xml)$/i;

  const kindOf = (file) => {
    const t = (file.type || '').toLowerCase();
    // SVG is markup, and markup that a canvas will happily rasterise into
    // something quite unlike the file the agent was asked about.
    if (t.startsWith('image/') && t !== 'image/svg+xml') return 'image';
    if (t.startsWith('text/') || t === 'application/json' || t === 'application/xml') return 'text';
    if (t === 'application/pdf') return 'binary';
    if (!t && TEXTY.test(file.name)) return 'text';
    return null;
  };

  const b64 = (buf) => {
    // Chunked: String.fromCharCode.apply with a multi-megabyte array
    // overflows the argument stack and throws.
    const view = new Uint8Array(buf);
    let out = '';
    for (let i = 0; i < view.length; i += 0x8000) {
      out += String.fromCharCode.apply(null, view.subarray(i, i + 0x8000));
    }
    return btoa(out);
  };

  const bytesOf = (data) => Math.floor(data.replace(/=+$/, '').length * 3 / 4);

  // Start the bounded read in the change handler, before an image URL
  // can defer access to a picker-owned file. Share one deadline across
  // the snapshot, decoding and any fallback. Never buffer a large original.
  const decode = async (img, file) => {
    let timer, reader;
    const urls = [];
    const deadline = new Promise(resolve => {
      timer = setTimeout(() => resolve({ stage: reader ? 'read-timeout' : 'decode-timeout' }), 15000);
    });

    const read = (source, asDataURL) => Promise.race([deadline, new Promise(resolve => {
      try {
        reader = new FileReader();
        reader.onload = () => resolve({ value: reader.result });
        reader.onabort = () => resolve({ stage: 'read-abort' });
        reader.onerror = () => {
          switch (reader.error?.name) {
            case 'NotFoundError': return resolve({ stage: 'read-missing' });
            case 'NotReadableError': return resolve({ stage: 'not-readable' });
            case 'SecurityError': return resolve({ stage: 'read-denied' });
            default: return resolve({ stage: 'file-read' });
          }
        };
        if (asDataURL) reader.readAsDataURL(source);
        else reader.readAsArrayBuffer(source);
      } catch {
        resolve({ stage: 'read-throw' });
      }
    })]);

    const load = source => Promise.race([deadline, new Promise(resolve => {
      img.onload = () => resolve({});
      img.onerror = () => resolve({ stage: 'decode' });
      try {
        if (typeof source !== 'string') {
          source = URL.createObjectURL(source);
          urls.push(source);
        }
        img.src = source;
      } catch {
        resolve({ stage: 'file-access' });
      }
    })]);

    const direct = async readFailure => {
      const { stage } = await load(file);
      if (!stage || stage === 'decode-timeout') return stage;
      return readFailure || stage;
    };

    try {
      if (file.size > MAX_BYTES) return await direct();
      const snapshot = await read(file, false);
      if (snapshot.stage === 'read-timeout') return snapshot.stage;
      reader = null;
      if (snapshot.stage) return await direct(snapshot.stage);

      let blob;
      try {
        blob = new Blob([snapshot.value], { type: file.type });
      } catch {
        return await direct();
      }
      const result = await load(blob);
      if (result.stage === 'file-access') return await direct();
      if (result.stage !== 'decode') return result.stage;

      // A failed URL need not reopen the original picker file.
      const data = await read(blob, true);
      if (data.stage === 'read-timeout') return data.stage;
      reader = null;
      if (data.stage) return await direct();
      const retry = await load(data.value);
      if (!retry.stage || retry.stage === 'decode-timeout') return retry.stage;
      return await direct();
    } finally {
      clearTimeout(timer);
      img.onload = img.onerror = null;
      if (reader) {
        reader.onload = reader.onerror = reader.onabort = null;
        reader.abort();
      }
      for (const url of urls) URL.revokeObjectURL(url);
    }
  };

  const render = (img, edge, quality) => {
    let canvas;
    let stage = 'context';
    try {
      const scale = Math.min(1, edge / Math.max(img.width, img.height));
      const w = Math.max(1, Math.round(img.width * scale));
      const h = Math.max(1, Math.round(img.height * scale));
      canvas = document.createElement('canvas');
      canvas.width = w;
      canvas.height = h;
      const context = canvas.getContext('2d');
      if (!context) return { stage };
      stage = 'draw';
      context.drawImage(img, 0, 0, w, h);
      stage = 'encode';
      const data = canvas.toDataURL('image/jpeg', quality).split(',')[1];
      return data ? { data } : { stage };
    } catch {
      return { stage };
    } finally {
      // Subsequent picks can need another backing store before GC runs.
      if (canvas) canvas.width = canvas.height = 0;
    }
  };

  const readImage = async (file) => {
    const unreadable = stage => ({ rejected: { name: file.name, reason: 'unreadable', stage } });
    const img = new Image();
    try {
      const failure = await decode(img, file);
      if (failure) return unreadable(failure);
      let rendered = render(img, EDGE, QUALITY);
      if (rendered.data && bytesOf(rendered.data) > MAX_BYTES) {
        rendered = render(img, RETRY_EDGE, RETRY_QUALITY);
      }
      if (rendered.stage) return unreadable(rendered.stage);
      const { data } = rendered;
      if (bytesOf(data) > MAX_BYTES) {
        return { rejected: { name: file.name, reason: 'too-big', bytes: bytesOf(data) } };
      }
      return {
        file: {
          name: file.name,
          mime: 'image/jpeg',
          data,
          thumb: render(img, THUMB_EDGE, RETRY_QUALITY).data || '',
        },
      };
    } finally {
      img.removeAttribute('src');
    }
  };

  const readBytes = async (file, kind) => {
    if (file.size > MAX_BYTES) {
      return { rejected: { name: file.name, reason: 'too-big', bytes: file.size } };
    }
    const buf = await file.arrayBuffer();
    const mime = kind === 'text' ? (file.type || 'text/plain') : file.type;
    return {
      file: {
        name: file.name,
        mime,
        data: b64(buf),
        thumb: '',
        text: kind === 'text' ? new TextDecoder('utf-8').decode(buf) : null,
      },
    };
  };

  let seq = 0;
  let pending;
  document.addEventListener('click', (e) => {
    const btn = e.target.closest && e.target.closest('.attach');
    if (!btn) return;
    const picked = btn.dataset.attach || 'goose';
    const conv = btn.dataset.conversation || '';
    const scope = btn.value || '';

    // A dismissed sheet may omit cancel. Only retire an unanswered picker.
    // A selection being read still needs its own FileList, even on a repeat tap.
    pending?.remove();
    const input = document.createElement('input');
    pending = input;
    input.type = 'file';
    input.multiple = true;
    // An accept filter such as accept="image/*" can hide the Files route on iOS.
    input.style.cssText = 'position:fixed;left:-9999px;width:1px;height:1px;opacity:0';
    document.body.appendChild(input);
    const release = () => {
      if (pending === input) pending = null;
      input.value = '';
      input.remove();
    };
    input.addEventListener('cancel', release, { once: true });
    input.addEventListener('change', async () => {
      if (pending === input) pending = null;
      input.removeEventListener('cancel', release);
      let result;
      try {
        if (!input.files.length) return;
        result = await readSelection([...input.files], picked, conv, scope);
      } finally {
        release();
      }
      dioxus.send(JSON.stringify(result));
    }, { once: true });
    input.click();
  }, true);

  const readSelection = async (chosen, picked, conv, scope) => {
    const id = ++seq;
    // Reading and resizing several photos takes seconds. Say so, or the
    // composer simply sits there — but never promise to read more than one
    // message can carry.
    const reading = Math.min(chosen.length, MAX_FILES);
    dioxus.send(JSON.stringify({ pick: id, target: picked, conversation: conv, owner: scope, reading }));

    const files = [];
    const rejected = [];
    let total = 0;
    for (const file of chosen) {
      if (files.length >= MAX_FILES) {
        rejected.push({ name: file.name, reason: 'too-many' });
        continue;
      }
      const kind = kindOf(file);
      if (!kind) {
        rejected.push({ name: file.name, reason: 'unsupported', mime: file.type || '' });
        continue;
      }
      // Refused before it is read, where the weight is known up front. A
      // photo's is not — it weighs whatever the downscale makes it, usually a
      // twentieth of the file that was picked — so those are weighed after.
      if (kind !== 'image' && total + file.size > MAX_TOTAL) {
        rejected.push({ name: file.name, reason: 'too-heavy' });
        continue;
      }
      let result;
      try {
        result = kind === 'image' ? await readImage(file) : await readBytes(file, kind);
      } catch (err) {
        result = { rejected: { name: file.name, reason: 'unreadable' } };
      }
      if (result.rejected) {
        rejected.push(result.rejected);
        continue;
      }
      const weight = bytesOf(result.file.data);
      if (total + weight > MAX_TOTAL) {
        rejected.push({ name: file.name, reason: 'too-heavy' });
        continue;
      }
      total += weight;
      files.push(result.file);
    }
    return { pick: id, target: picked, conversation: conv, owner: scope, files, rejected };
  };
})();
"#;

/// The picker script with this module's limits substituted in, so the numbers
/// the browser enforces and the numbers the messages quote cannot drift.
pub(crate) fn picker_js() -> String {
    PICK_FILES
        .replace("__MAX_FILE_BYTES__", &MAX_FILE_BYTES.to_string())
        .replace("__MAX_ATTACHMENTS__", &MAX_ATTACHMENTS.to_string())
        .replace("__MAX_TOTAL_BYTES__", &MAX_TOTAL_BYTES.to_string())
        .replace("__IMAGE_EDGE__", &IMAGE_EDGE.to_string())
        .replace("__RETRY_EDGE__", &RETRY_EDGE.to_string())
        .replace("__THUMB_EDGE__", &THUMB_EDGE.to_string())
}

/// One message from the picker: either "I am reading n files", or the result.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Picked {
    /// The browser's id for this pick, carried on both messages so a result
    /// can only ever end the read it belongs to.
    pick: u64,
    target: String,
    /// The conversation the button was tapped in — see [`conversation_key`].
    conversation: String,
    owner: Option<String>,
    reading: Option<usize>,
    files: Vec<PickedFile>,
    rejected: Vec<PickedRejection>,
}

/// A pick the browser is still reading.
///
/// A list rather than a slot, because two can be in flight at once: the
/// change handler awaits every file and nothing stops a second tap while it
/// does. With one slot the first result to arrive cleared the second pick's
/// progress row, and the composer went quiet for the rest of its read.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Pick {
    id: u64,
    target: AttachTarget,
    conversation: String,
    count: usize,
}

/// Fold one message from the picker into the reads still in flight.
///
/// Keyed on the pick's own id, so a result ends its own read and no other.
fn track(
    picks: &mut Vec<Pick>,
    id: u64,
    target: AttachTarget,
    conversation: &str,
    reading: Option<usize>,
) {
    match reading {
        Some(count) if count > 0 => picks.push(Pick {
            id,
            target,
            conversation: conversation.to_owned(),
            count,
        }),
        // A pick of nothing at all never opened a row to close.
        Some(_) => {}
        None => picks.retain(|pick| pick.id != id),
    }
}

/// How many files a composer should say it is reading.
///
/// Summed over the picks made in *this* conversation: two overlapping picks
/// are one honest count, and one made in a chat you have since left says
/// nothing here — the tray it is going to land in is not this one.
pub(crate) fn reading_for(picks: &[Pick], target: AttachTarget, conversation: &str) -> usize {
    picks
        .iter()
        .filter(|pick| pick.target == target && pick.conversation == conversation)
        .map(|pick| pick.count)
        .sum()
}

/// The conversation a composer's picks belong to.
///
/// `AttachTarget` says which composer; this says which chat inside it, and
/// the two are not the same thing. A read takes seconds. A pick bound
/// only to "goose" could land in a different chat after navigation.
///
/// The Code tab keys on the chat id and not on `code_epoch`, matching
/// `open_code_chat`: re-opening the same chat deliberately keeps its tray, so
/// an epoch would throw away a pick that is still for the chat on screen.
pub(crate) fn conversation_key(ctx: &AppCtx, target: AttachTarget) -> String {
    match target {
        AttachTarget::Goose => ctx.chat.peek().session_id.clone().unwrap_or_default(),
        AttachTarget::Code
            if new_code_composer(
                crate::shell::Shell::CURRENT,
                *ctx.code_screen.peek(),
                *ctx.tab.peek(),
            ) =>
        {
            crate::code::NEW_CONVERSATION.to_owned()
        }
        AttachTarget::Code => ctx.code_chat.peek().chat_id.clone().unwrap_or_default(),
    }
}

/// Whether the code composer on screen is the one for a session that does not
/// exist yet.
///
/// The new-session composer has no chat of its own, and `code_chat` still
/// holds whichever one you last visited — so without this a photo picked for a
/// session that does not exist is either dropped as belonging to another
/// conversation, or worse, accepted into it. It is its own conversation until
/// it becomes one, which is also why [`tray_of`] gives it a tray of its own:
/// this decides which picks are *accepted*, and that decides where the
/// accepted ones sit.
///
/// TWO COMPOSERS ANSWER TO IT NOW, one per shell, and that is #281.
/// `CodeScreen::New` is the phone's screen and was the only one; the desktop's
/// Code home has a composer that creates the session in place and no longer
/// routes to that screen at all. `shell::desktop::mod`'s `on_home` is
/// `detail.is_none() && dest.id == primary(plane).id`, and for the Code plane
/// `nav.rs` produces a detail for every `CodeScreen` except `List` — so the
/// desktop home is up exactly when the tab is Code and the screen is `List`,
/// which is what the second arm asks.
///
/// A TOTAL FUNCTION OF THE SHELL rather than a reader of
/// [`crate::shell::Shell::CURRENT`], which is `src/shell/mod.rs`'s own rule
/// and its reason: `cargo test` builds for the host, which is a desktop
/// target, so a function that asked `CURRENT` itself would leave the phone's
/// arm verified by nothing at all — a `cargo check --target aarch64-apple-ios`
/// proves only that it parses. The caller passes `CURRENT`; the test below
/// passes both.
///
/// The difference is load-bearing rather than tidy. The phone's Code LIST has
/// no composer on it, so answering `NEW_CONVERSATION` there would be this
/// function describing a screen that is not there — and the two arms would
/// then differ only in a comment.
const fn new_code_composer(
    shell: crate::shell::Shell,
    screen: crate::code::CodeScreen,
    tab: crate::state::Tab,
) -> bool {
    match shell {
        crate::shell::Shell::Mobile => matches!(screen, crate::code::CodeScreen::New),
        crate::shell::Shell::Desktop => matches!(
            (screen, tab),
            (crate::code::CodeScreen::New, _)
                | (crate::code::CodeScreen::List, crate::state::Tab::Code)
        ),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PickedFile {
    name: String,
    mime: String,
    data: String,
    thumb: String,
    text: Option<String>,
}

/// Only fixed stage names may enter logs, even with an unexpected picker payload.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum ImageFailure {
    FileAccess,
    FileRead,
    ReadAbort,
    ReadThrow,
    ReadMissing,
    NotReadable,
    ReadDenied,
    ReadTimeout,
    Decode,
    DecodeTimeout,
    Context,
    Draw,
    Encode,
    #[serde(other)]
    Unknown,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PickedRejection {
    stage: Option<ImageFailure>,
    name: String,
    reason: String,
    bytes: u64,
    mime: String,
}

/// The sheet captures this tag when opened, before the first progress
/// update can tell Rust that a selection is in flight.
pub(crate) fn picker_tag(ctx: &AppCtx, target: AttachTarget, conversation: &str) -> String {
    match target {
        AttachTarget::Goose => {
            let owner = ctx.goose_owner.read();
            let scope = owner.picker_tag();
            match ctx.goose_picker_generations.read().get(conversation) {
                Some(generation) => format!("{scope}.{generation}"),
                None => scope.to_owned(),
            }
        }
        AttachTarget::Code => ctx.code_owner.read().picker_tag().to_owned(),
    }
}

pub(crate) fn retire_goose_picks(ctx: &AppCtx, session_id: &str) {
    let mut generations = ctx.goose_picker_generations;
    let mut generations = generations.write();
    let generation = generations.entry(session_id.to_owned()).or_default();
    *generation = generation.wrapping_add(1);
    ctx.attach_reading
        .clone()
        .write()
        .retain(|pick| pick.target != AttachTarget::Goose || pick.conversation != session_id);
}

pub(crate) fn clear_picks(ctx: &AppCtx, target: AttachTarget) {
    ctx.attach_reading
        .clone()
        .write()
        .retain(|pick| pick.target != target);
}

/// Fold one message from the picker into the composer it came from.
pub(crate) fn receive(ctx: &AppCtx, payload: &str) {
    let Ok(msg) = serde_json::from_str::<Picked>(payload) else {
        show_toast(ctx, "The file picker sent something this app cannot read");
        return;
    };
    let Some(target) = AttachTarget::parse(&msg.target) else {
        return;
    };

    if let Some(owner) = &msg.owner {
        if *owner != picker_tag(ctx, target, &msg.conversation) {
            return;
        }
    } else if msg.reading.is_none() {
        // Legacy progress messages contain no file content. A file result
        // requires the scope captured when the sheet opened.
        return;
    }

    track(
        &mut ctx.attach_reading.clone().write(),
        msg.pick,
        target,
        &msg.conversation,
        msg.reading,
    );
    if msg.reading.is_some() {
        return;
    }

    // A file that finished reading after navigation must not join the
    // next message in a different chat.
    if conversation_key(ctx, target) != msg.conversation {
        if !msg.files.is_empty() {
            show_toast(ctx, "Not attached: the chat they were picked in is closed");
        }
        return;
    }

    let mut refused: Vec<String> = msg.rejected.iter().map(refusal).collect();
    let picked: Vec<PendingAttachment> =
        msg.files.into_iter().map(PendingAttachment::from).collect();
    {
        let mut tray = tray_of(ctx, target, &msg.conversation);
        let mut held = tray.write();
        refused.extend(accept(&mut held, picked));
    }
    if let Some(message) = refusal_summary(&refused) {
        show_toast(ctx, message);
    }
}

impl From<PickedFile> for PendingAttachment {
    fn from(file: PickedFile) -> Self {
        let size = base64_len_to_bytes(&file.data);
        Self {
            record: Attachment {
                name: file.name,
                mime: file.mime,
                size,
                thumb: file.thumb,
            },
            data: file.data,
            text: file.text,
        }
    }
}

/// Which tray a pick belongs in.
///
/// Keyed by conversation and not by target alone, for the reason
/// [`conversation_key`] exists: the Code tab has two composers and only one of
/// them belongs to a chat. A pick made on the new-session screen is for a
/// session that does not exist yet, so it cannot share a Vec with the last
/// chat you had open — that Vec is rendered by that chat's tray and lifted
/// into its next message. `conversation_key` gates which picks are *accepted*;
/// this is what keeps the ones already accepted apart.
pub(crate) fn tray_of(
    ctx: &AppCtx,
    target: AttachTarget,
    conversation: &str,
) -> Signal<Vec<PendingAttachment>> {
    match target {
        AttachTarget::Goose => ctx.attachments,
        AttachTarget::Code if conversation == crate::code::NEW_CONVERSATION => ctx.new_attachments,
        AttachTarget::Code => ctx.code_attachments,
    }
}

/// Why a file past the count cap was turned away. Shared, because both sides
/// enforce that cap now — the browser so a selection the message can never
/// carry is not read and shipped first, the tray because it is the only side
/// that knows what is already in it — and a reader should not be able to tell
/// which one refused.
fn too_many(name: &str) -> String {
    format!("{name} — one message carries at most {MAX_ATTACHMENTS} attachments")
}

/// And past the whole-message cap.
fn too_heavy(name: &str) -> String {
    format!(
        "{name} — one message carries at most {} in total",
        format_bytes(MAX_TOTAL_BYTES)
    )
}

/// Take what fits and say, by name, why the rest did not.
///
/// The last word on every cap: the browser applies the same ones to a single
/// pick, but only this side knows what the tray already holds.
fn accept(tray: &mut Vec<PendingAttachment>, picked: Vec<PendingAttachment>) -> Vec<String> {
    let mut refused = Vec::new();
    for file in picked {
        let name = &file.record.name;
        if tray.len() >= MAX_ATTACHMENTS {
            refused.push(too_many(name));
            continue;
        }
        if file.record.size > MAX_FILE_BYTES {
            refused.push(format!(
                "{name} is {} — the limit is {} a file",
                format_bytes(file.record.size),
                format_bytes(MAX_FILE_BYTES)
            ));
            continue;
        }
        let total = tray
            .iter()
            .map(|a| a.record.size)
            .sum::<u64>()
            .saturating_add(file.record.size);
        if total > MAX_TOTAL_BYTES {
            refused.push(too_heavy(name));
            continue;
        }
        tray.push(file);
    }
    refused
}

fn refusal(rejection: &PickedRejection) -> String {
    let name = &rejection.name;
    match rejection.reason.as_str() {
        "too-big" => format!(
            "{name} is {} — the limit is {} a file",
            format_bytes(rejection.bytes),
            format_bytes(MAX_FILE_BYTES)
        ),
        "unsupported" => {
            let what = if rejection.mime.is_empty() {
                "an unrecognised type".to_owned()
            } else {
                rejection.mime.clone()
            };
            format!("{name} is {what} — only images, text files and PDFs can be attached")
        }
        "unreadable" => {
            if let (true, Some(stage)) = (cfg!(debug_assertions), &rejection.stage) {
                warn!("Attachment image failed at {stage:?}");
            }
            format!("{name} could not be read")
        }
        "too-many" => too_many(name),
        "too-heavy" => too_heavy(name),
        other => format!("{name} — {other}"),
    }
}

/// One toast for a whole pick. Naming the first refusal and counting the rest
/// keeps the message short without hiding that more than one thing failed.
fn refusal_summary(refused: &[String]) -> Option<String> {
    match refused {
        [] => None,
        [only] => Some(format!("Not attached: {only}")),
        [first, rest @ ..] => Some(format!("Not attached: {first} (and {} more)", rest.len())),
    }
}

// ------------------------------------------------------- what gets sent

/// The ACP prompt array for a message: the text, then its attachments.
///
/// Text first because that is the message and the attachments are what it is
/// about — and because the transcript, the mock server and `OpenCode`'s own
/// history all read the first text part as the thing the user said.
pub(crate) fn goose_blocks(text: &str, files: &[PendingAttachment]) -> Vec<ContentBlock> {
    let mut blocks = Vec::with_capacity(files.len() + 1);
    if !text.is_empty() {
        blocks.push(ContentBlock::text(text));
    }
    for file in files {
        // Not a `file://` URI: the file is on this phone and the agent is not,
        // so a path-shaped name is an invitation to try opening one and report
        // that it does not exist.
        let uri = format!("attachment:{}", file.record.name);
        blocks.push(match file.record.kind() {
            AttachKind::Image => ContentBlock::image(&file.data, &file.record.mime),
            AttachKind::Text => ContentBlock::resource_text(
                &uri,
                &file.record.mime,
                file.text.as_deref().unwrap_or_default(),
            ),
            AttachKind::Binary => ContentBlock::resource_blob(&uri, &file.record.mime, &file.data),
        });
    }
    blocks
}

/// The `OpenCode` prompt parts for a message.
pub(crate) fn code_parts(text: &str, files: &[PendingAttachment]) -> Vec<PromptPart> {
    let mut parts = Vec::with_capacity(files.len() + 1);
    if !text.is_empty() {
        parts.push(PromptPart::text(text));
    }
    for file in files {
        parts.push(match file.record.kind() {
            // `text_file` and not `file`: the server inlines a data URL whose
            // mime is exactly `text/plain` and passes anything else through as
            // an opaque attachment, so a `.md` sent as `text/markdown` reaches
            // a model that cannot open it.
            AttachKind::Text => PromptPart::text_file(&file.record.name, &file.data),
            _ => PromptPart::file(&file.record.mime, &file.record.name, &file.data),
        });
    }
    parts
}

/// What the transcript keeps once a message has been sent.
pub(crate) fn records(files: &[PendingAttachment]) -> Vec<Attachment> {
    files.iter().map(|f| f.record.clone()).collect()
}

// -------------------------------------------------- what comes back again

/// An attachment as it arrives back from goose, in a replayed user message.
///
/// goose replays the image at the size it was sent, which is exactly what
/// this module keeps out of the transcript — so the payload is adopted as a
/// thumbnail only when it is already thumbnail-sized, and otherwise the
/// attachment renders as a named chip.
pub(crate) fn from_content_block(block: &ContentBlock) -> Attachment {
    match block {
        ContentBlock::Image {
            data,
            mime_type,
            uri,
            ..
        } => Attachment {
            name: uri.clone().unwrap_or_else(|| "Image".to_owned()),
            mime: mime_type.clone(),
            size: base64_len_to_bytes(data),
            thumb: small_thumb(data),
        },
        ContentBlock::Audio {
            mime_type, data, ..
        } => Attachment {
            name: "Audio".to_owned(),
            mime: mime_type.clone(),
            size: base64_len_to_bytes(data),
            thumb: String::new(),
        },
        ContentBlock::ResourceLink { uri, name, .. } => Attachment {
            name: name.clone().unwrap_or_else(|| uri.clone()),
            mime: String::new(),
            size: 0,
            thumb: String::new(),
        },
        ContentBlock::Resource { resource, .. } => {
            let field = |key: &str| {
                resource
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
            };
            let blob = field("blob").unwrap_or_default();
            let size = field("text").map_or_else(
                || base64_len_to_bytes(&blob),
                |text| text.len().try_into().unwrap_or(u64::MAX),
            );
            Attachment {
                name: display_name(&field("uri").unwrap_or_default()),
                mime: field("mimeType").unwrap_or_default(),
                size,
                thumb: String::new(),
            }
        }
        ContentBlock::Text { .. } => Attachment::default(),
    }
}

/// An attachment as it arrives back from `OpenCode`, as a `file` part.
pub(crate) fn from_part(part: &Part) -> Attachment {
    let data = part.data_url_base64().unwrap_or_default();
    let mime = part.mime.clone().unwrap_or_default();
    let is_image = mime.starts_with("image/");
    Attachment {
        name: part
            .filename
            .clone()
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| display_name(part.url.as_deref().unwrap_or_default())),
        mime,
        size: base64_len_to_bytes(data),
        thumb: if is_image {
            small_thumb(data)
        } else {
            String::new()
        },
    }
}

/// The payload, but only if it is small enough to be a thumbnail.
fn small_thumb(data: &str) -> String {
    if data.len() <= THUMB_MAX_CHARS {
        data.to_owned()
    } else {
        String::new()
    }
}

/// The last path-ish segment of a URI, for something whose only name is where
/// it came from. A `data:` URL has no name at all, so it gets a word.
fn display_name(uri: &str) -> String {
    if uri.is_empty() || uri.starts_with("data:") {
        return "Attachment".to_owned();
    }
    uri.rsplit(['/', ':']).find(|s| !s.is_empty()).map_or_else(
        || uri.to_owned(),
        |segment| segment.trim_start_matches("//").to_owned(),
    )
}

/// Thumbnails already on screen, keyed by what identifies the file.
///
/// History is authoritative and replaces the transcript wholesale, but it
/// replaces a thumbnail this phone made with a payload too big to keep — so
/// the attachment would silently turn from a photo into a chip a second after
/// the chat opened. This carries them across instead. `OpenCode` only: goose
/// replays too little to key on, which is what [`sent_attachments`] is for.
pub(crate) fn thumbnail_index(items: &[ChatItem]) -> HashMap<(String, u64), String> {
    let mut out = HashMap::new();
    for item in items {
        if let ChatItem::User { attachments, .. } = item {
            for attachment in attachments {
                if !attachment.thumb.is_empty() {
                    out.insert(attachment.identity(), attachment.thumb.clone());
                }
            }
        }
    }
    out
}

/// Put those thumbnails back onto a freshly folded transcript.
pub(crate) fn restore_thumbnails(thumbs: &HashMap<(String, u64), String>, items: &mut [ChatItem]) {
    if thumbs.is_empty() {
        return;
    }
    for item in items {
        if let ChatItem::User { attachments, .. } = item {
            for attachment in attachments.iter_mut() {
                if attachment.thumb.is_empty() {
                    if let Some(thumb) = thumbs.get(&attachment.identity()) {
                        attachment.thumb.clone_from(thumb);
                    }
                }
            }
        }
    }
}

/// What the goose transcript knows about the files it sent, in the order it
/// shows them, for the replay that is about to overwrite it.
///
/// The Code tab can match a replayed attachment to the one it replaces by
/// name and size, because `OpenCode` echoes a file part back with the
/// filename it was given. goose cannot: an ACP image block carries its bytes
/// and its mime type and nothing else — `ContentBlock::image` leaves `uri`
/// off deliberately, since the agent cannot resolve a path on this phone — so
/// a replayed photo arrives nameless and at a size this module will not keep.
/// Without carrying this across, a reconnect turned every photo in the
/// transcript into a grey chip called "Image".
///
/// Only the ones with a picture: a text file or a PDF replays with its `uri`
/// intact and comes back correctly named on its own.
pub(crate) fn sent_attachments(items: &[ChatItem]) -> Vec<Attachment> {
    items
        .iter()
        .filter_map(|item| match item {
            ChatItem::User { attachments, .. } => Some(attachments),
            _ => None,
        })
        .flatten()
        .filter(|a| !a.thumb.is_empty())
        .cloned()
        .collect()
}

/// Give a replayed attachment back the name and the picture it was sent with.
///
/// Matched on type and weight, which is all goose replays, and consumed on
/// use: two photos of the same size in one conversation then keep their own
/// thumbnails, because the replay walks the transcript in the order this list
/// was taken from.
pub(crate) fn adopt_sent(sent: &mut Vec<Attachment>, record: &mut Attachment) {
    let Some(index) = sent
        .iter()
        .position(|a| a.mime == record.mime && a.size == record.size)
    else {
        return;
    };
    let known = sent.remove(index);
    record.name = known.name;
    record.thumb = known.thumb;
}

// ------------------------------------------------------- a send that failed

/// Preview only in an empty composer. Keep the complete original payload
/// recoverable if navigation clears the visible tray before the next send.
pub(crate) fn preview_goose_files(
    ctx: &AppCtx,
    session_id: &str,
    files: &[PendingAttachment],
) -> Option<String> {
    if files.is_empty()
        || conversation_key(ctx, AttachTarget::Goose) != session_id
        || !ctx.chat_draft.peek().is_empty()
        || !ctx.attachments.peek().is_empty()
    {
        return None;
    }
    ctx.attachments.clone().set(files.to_vec());
    Some(restored_note(files.len(), files.len()))
}

/// Put a failed message's attachments back in the composer they were picked
/// in, and say what became of them.
///
/// The transcript is no help here: the bubble keeps the words but only a
/// thumbnail of the files, and the bytes lived in the tray that was emptied
/// when the message went out. Anything picked while the request was in flight
/// stays where it is and keeps its place — it is what the reader is looking
/// at — so the caps decide how much of the failed message fits back in.
///
/// A prompt can take tens of seconds to fail, which is long enough to have
/// opened something else, so `conversation` is the chat the message went out
/// in and the files go back only while that is still the one on screen. The
/// alternative is what [`conversation_key`] exists to prevent: one
/// conversation's photo riding out on another's next message.
pub(crate) fn return_to_tray(
    ctx: &AppCtx,
    target: AttachTarget,
    conversation: &str,
    files: Vec<PendingAttachment>,
) -> String {
    let wanted = files.len();
    if wanted == 0 {
        return String::new();
    }
    if conversation_key(ctx, target) != conversation {
        return " — that chat is no longer open, so its attachments were not put back".to_owned();
    }
    let refused = {
        let mut tray = tray_of(ctx, target, conversation);
        let mut held = tray.write();
        accept(&mut held, files).len()
    };
    restored_note(wanted - refused, wanted)
}

/// The clause a failed send's toast adds about the files it was carrying.
/// One toast, not two: the second would erase the first, and the reason and
/// the recovery are both things the reader needs.
fn restored_note(restored: usize, wanted: usize) -> String {
    match (restored, wanted) {
        (_, 0) => String::new(),
        (0, _) => " — the composer is full, so its attachments were not put back".to_owned(),
        (n, w) if n == w => " — its attachments are back in the composer".to_owned(),
        (n, w) => format!(" — {n} of {w} attachments are back in the composer"),
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    reason = "test assertions: a fixture that does not serialise is the failing check"
)]
mod tests;
