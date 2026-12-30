use std::collections::HashMap;

use dioxus::prelude::*;
use goose_acp_client::ContentBlock;
use opencode_client::{Part, PromptPart};
use serde::{Deserialize, Serialize};

use crate::state::{show_toast, AppCtx, ChatItem};

pub(crate) const MAX_ATTACHMENTS: usize = 6;

pub(crate) const MAX_FILE_BYTES: u64 = 4_000_000;

pub(crate) const MAX_TOTAL_BYTES: u64 = 8_000_000;

const IMAGE_EDGE: u32 = 1280;

const RETRY_EDGE: u32 = 800;

const THUMB_EDGE: u32 = 192;

const THUMB_MAX_CHARS: usize = 24_000;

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AttachKind {
    Image,
    Text,
    Binary,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Attachment {
    pub name: String,
    pub mime: String,
    pub size: u64,
    pub thumb: String,
}

impl Attachment {
    pub(crate) fn kind(&self) -> AttachKind {
        kind_of(&self.mime)
    }

    pub(crate) fn size_label(&self) -> String {
        if self.size == 0 {
            String::new()
        } else {
            format_bytes(self.size)
        }
    }

    fn identity(&self) -> (String, u64) {
        (self.name.clone(), self.size)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PendingAttachment {
    pub record: Attachment,
    pub data: String,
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

pub(crate) fn base64_len_to_bytes(data: &str) -> u64 {
    let padding = data.bytes().rev().take_while(|b| *b == b'=').count();
    let len = data.len().saturating_sub(padding) as u64;
    len * 3 / 4
}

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

  const TEXTY = /\.(txt|text|md|markdown|rst|json|jsonl|ya?ml|toml|ini|cfg|conf|csv|tsv|log|patch|diff|lock|rs|ts|tsx|js|jsx|mjs|py|rb|go|java|kt|swift|c|h|cc|cpp|hpp|cs|php|sh|bash|zsh|sql|html|css|scss|xml)$/i;

  const kindOf = (file) => {
    const t = (file.type || '').toLowerCase();
    if (t.startsWith('image/') && t !== 'image/svg+xml') return 'image';
    if (t.startsWith('text/') || t === 'application/json' || t === 'application/xml') return 'text';
    if (t === 'application/pdf') return 'binary';
    if (!t && TEXTY.test(file.name)) return 'text';
    return null;
  };

  const b64 = (buf) => {
    const view = new Uint8Array(buf);
    let out = '';
    for (let i = 0; i < view.length; i += 0x8000) {
      out += String.fromCharCode.apply(null, view.subarray(i, i + 0x8000));
    }
    return btoa(out);
  };

  const bytesOf = (data) => Math.floor(data.replace(/=+$/, '').length * 3 / 4);

  const decode = async (img, file) => {
    let timer, retryTimer, reader;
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

    const dataURL = async source => {
      const data = await read(source, true);
      if (data.stage === 'read-timeout') return data.stage;
      reader = null;
      return data.stage || (await load(data.value)).stage;
    };

    const direct = async readFailure => {
      const result = await load(file);
      if (!result.stage || result.stage === 'decode-timeout') return result;
      if (readFailure === 'read-missing') {
        const wait = new Promise(resolve => {
          retryTimer = setTimeout(() => resolve({}), 250);
        });
        if ((await Promise.race([deadline, wait])).stage) return { stage: 'read-timeout' };
      }
      if (['read-missing', 'not-readable', 'file-read'].includes(readFailure)) {
        const retry = await dataURL(file);
        if (!retry || retry.endsWith('-timeout')) return { stage: retry };
        return { stage: readFailure, retry };
      }
      return { stage: readFailure || result.stage };
    };

    try {
      if (file.size > MAX_BYTES) return await direct();
      const snapshot = await read(file, false);
      if (snapshot.stage === 'read-timeout') return snapshot;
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
      if (result.stage !== 'decode') return result;

      const retry = await dataURL(blob);
      if (!retry || retry.endsWith('-timeout')) return { stage: retry };
      return await direct();
    } finally {
      clearTimeout(timer);
      clearTimeout(retryTimer);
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
      if (canvas) canvas.width = canvas.height = 0;
    }
  };

  const readImage = async (file) => {
    const unreadable = ({ stage, retry }) => ({
      rejected: { name: file.name, reason: 'unreadable', stage, retry },
    });
    const img = new Image();
    try {
      const decoded = await decode(img, file);
      if (decoded.stage) return unreadable(decoded);
      let rendered = render(img, EDGE, QUALITY);
      if (rendered.data && bytesOf(rendered.data) > MAX_BYTES) {
        rendered = render(img, RETRY_EDGE, RETRY_QUALITY);
      }
      if (rendered.stage) return unreadable(rendered);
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

    pending?.remove();
    const input = document.createElement('input');
    pending = input;
    input.type = 'file';
    input.multiple = true;
    input.style.cssText = "position:fixed;left:-9999px;width:1px;height:1px;opacity:0";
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

pub(crate) fn picker_js() -> String {
    PICK_FILES
        .replace("__MAX_FILE_BYTES__", &MAX_FILE_BYTES.to_string())
        .replace("__MAX_ATTACHMENTS__", &MAX_ATTACHMENTS.to_string())
        .replace("__MAX_TOTAL_BYTES__", &MAX_TOTAL_BYTES.to_string())
        .replace("__IMAGE_EDGE__", &IMAGE_EDGE.to_string())
        .replace("__RETRY_EDGE__", &RETRY_EDGE.to_string())
        .replace("__THUMB_EDGE__", &THUMB_EDGE.to_string())
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Picked {
    pick: u64,
    target: String,
    conversation: String,
    owner: Option<String>,
    reading: Option<usize>,
    files: Vec<PickedFile>,
    rejected: Vec<PickedRejection>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Pick {
    id: u64,
    target: AttachTarget,
    conversation: String,
    count: usize,
}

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
        Some(_) => {}
        None => picks.retain(|pick| pick.id != id),
    }
}

pub(crate) fn reading_for(picks: &[Pick], target: AttachTarget, conversation: &str) -> usize {
    picks
        .iter()
        .filter(|pick| pick.target == target && pick.conversation == conversation)
        .map(|pick| pick.count)
        .sum()
}

pub(crate) fn conversation_key(ctx: &AppCtx, target: AttachTarget) -> String {
    match target {
        AttachTarget::Goose => ctx.chats.chat.peek().session_id.clone().unwrap_or_default(),
        AttachTarget::Code if new_code_composer(*ctx.code.screen.peek()) => {
            crate::code::NEW_CONVERSATION.to_owned()
        }
        AttachTarget::Code => ctx.code.chat.peek().chat_id.clone().unwrap_or_default(),
    }
}

const fn new_code_composer(screen: crate::code::CodeScreen) -> bool {
    matches!(screen, crate::code::CodeScreen::New)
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
    retry: Option<ImageFailure>,
    name: String,
    reason: String,
    bytes: u64,
    mime: String,
}

pub(crate) fn picker_tag(ctx: &AppCtx, target: AttachTarget, conversation: &str) -> String {
    match target {
        AttachTarget::Goose => {
            let owner = ctx.goose_owner.read();
            let scope = owner.picker_tag();
            match ctx.chats.goose_picker_generations.read().get(conversation) {
                Some(generation) => format!("{scope}.{generation}"),
                None => scope.to_owned(),
            }
        }
        AttachTarget::Code => ctx.code.owner.read().picker_tag().to_owned(),
    }
}

pub(crate) fn retire_goose_picks(ctx: &AppCtx, session_id: &str) {
    let mut generations = ctx.chats.goose_picker_generations;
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

pub(crate) fn tray_of(
    ctx: &AppCtx,
    target: AttachTarget,
    conversation: &str,
) -> Signal<Vec<PendingAttachment>> {
    match target {
        AttachTarget::Goose => ctx.chats.attachments,
        AttachTarget::Code if conversation == crate::code::NEW_CONVERSATION => {
            ctx.code.new_attachments
        }
        AttachTarget::Code => ctx.code.attachments,
    }
}

fn too_many(name: &str) -> String {
    format!("{name} — one message carries at most {MAX_ATTACHMENTS} attachments")
}

fn too_heavy(name: &str) -> String {
    format!(
        "{name} — one message carries at most {} in total",
        format_bytes(MAX_TOTAL_BYTES)
    )
}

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
                if let Some(retry) = &rejection.retry {
                    warn!("Attachment image failed at {stage:?}, retry failed at {retry:?}");
                } else {
                    warn!("Attachment image failed at {stage:?}");
                }
            }
            format!("{name} could not be read")
        }
        "too-many" => too_many(name),
        "too-heavy" => too_heavy(name),
        other => format!("{name} — {other}"),
    }
}

fn refusal_summary(refused: &[String]) -> Option<String> {
    match refused {
        [] => None,
        [only] => Some(format!("Not attached: {only}")),
        [first, rest @ ..] => Some(format!("Not attached: {first} (and {} more)", rest.len())),
    }
}

pub(crate) fn goose_blocks(text: &str, files: &[PendingAttachment]) -> Vec<ContentBlock> {
    let mut blocks = Vec::with_capacity(files.len() + 1);
    if !text.is_empty() {
        blocks.push(ContentBlock::text(text));
    }
    for file in files {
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

pub(crate) fn code_parts(text: &str, files: &[PendingAttachment]) -> Vec<PromptPart> {
    let mut parts = Vec::with_capacity(files.len() + 1);
    if !text.is_empty() {
        parts.push(PromptPart::text(text));
    }
    for file in files {
        parts.push(match file.record.kind() {
            AttachKind::Text => PromptPart::text_file(&file.record.name, &file.data),
            _ => PromptPart::file(&file.record.mime, &file.record.name, &file.data),
        });
    }
    parts
}

pub(crate) fn records(files: &[PendingAttachment]) -> Vec<Attachment> {
    files.iter().map(|f| f.record.clone()).collect()
}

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

fn small_thumb(data: &str) -> String {
    if data.len() <= THUMB_MAX_CHARS {
        data.to_owned()
    } else {
        String::new()
    }
}

fn display_name(uri: &str) -> String {
    if uri.is_empty() || uri.starts_with("data:") {
        return "Attachment".to_owned();
    }
    uri.rsplit(['/', ':']).find(|s| !s.is_empty()).map_or_else(
        || uri.to_owned(),
        |segment| segment.trim_start_matches("//").to_owned(),
    )
}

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

pub(crate) fn restore_thumbnails(thumbs: &HashMap<(String, u64), String>, items: &mut [ChatItem]) {
    if thumbs.is_empty() {
        return;
    }
    for item in items {
        let ChatItem::User { attachments, .. } = item else {
            continue;
        };
        for attachment in attachments.iter_mut().filter(|file| file.thumb.is_empty()) {
            if let Some(thumb) = thumbs.get(&attachment.identity()) {
                attachment.thumb.clone_from(thumb);
            }
        }
    }
}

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

pub(crate) fn preview_goose_files(
    ctx: &AppCtx,
    session_id: &str,
    files: &[PendingAttachment],
) -> Option<String> {
    if files.is_empty()
        || conversation_key(ctx, AttachTarget::Goose) != session_id
        || !ctx.chats.chat_draft.peek().is_empty()
        || !ctx.chats.attachments.peek().is_empty()
    {
        return None;
    }
    ctx.chats.attachments.clone().set(files.to_vec());
    Some(restored_note(files.len(), files.len()))
}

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
