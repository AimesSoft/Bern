// Bern Web runtime. Generated build input; do not edit.
//
// Connects the generated page to the Bern runtime compiled to WebAssembly:
// it decodes typed values, mirrors engine state and window-scoped session
// drafts into fine-grained reactive cells, renders the standard components
// of the Bern Web visual spec, presents windows as virtual windows inside
// the page, and runs every control through the same closures whether the
// user or an external entry operates it. It contains no business logic and
// no literal colors: every color is a `--bern-*` theme variable.

// MARK: - Binary values

let _textEncoder = null;
let _textDecoder = null;
let _textDecoderFatal = null;
const textEncoder = () => (_textEncoder ??= new TextEncoder());
const textDecoder = () => (_textDecoder ??= new TextDecoder());
const textDecoderFatal = () => (_textDecoderFatal ??= new TextDecoder("utf-8", { fatal: true }));

const B64_CHARS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const B64_LOOKUP = (() => {
  const table = new Int16Array(128).fill(-1);
  for (let i = 0; i < B64_CHARS.length; i++) table[B64_CHARS.charCodeAt(i)] = i;
  return table;
})();

function encodeBase64(bytes) {
  const len = bytes.length;
  if (len === 0) return "";
  let out = "";
  let i = 0;
  for (; i + 2 < len; i += 3) {
    const n = (bytes[i] << 16) | (bytes[i + 1] << 8) | bytes[i + 2];
    out += B64_CHARS[(n >>> 18) & 63] + B64_CHARS[(n >>> 12) & 63] + B64_CHARS[(n >>> 6) & 63] + B64_CHARS[n & 63];
  }
  const rem = len - i;
  if (rem === 1) {
    const n = bytes[i];
    out += B64_CHARS[(n >>> 2) & 63] + B64_CHARS[(n << 4) & 63] + "==";
  } else if (rem === 2) {
    const n = (bytes[i] << 8) | bytes[i + 1];
    out += B64_CHARS[(n >>> 10) & 63] + B64_CHARS[(n >>> 4) & 63] + B64_CHARS[(n << 2) & 63] + "=";
  }
  return out;
}

function decodeBase64(text) {
  const len = text.length;
  if (len === 0) return new Uint8Array(0);
  if ((len & 3) !== 0) return null;
  let pad = 0;
  if (text.charCodeAt(len - 1) === 61) pad++;
  if (text.charCodeAt(len - 2) === 61) pad++;
  const out = new Uint8Array((len >> 2) * 3 - pad);
  let at = 0;
  for (let i = 0; i < len; i += 4) {
    const c0 = text.charCodeAt(i);
    const c1 = text.charCodeAt(i + 1);
    const c2 = text.charCodeAt(i + 2);
    const c3 = text.charCodeAt(i + 3);
    const isLast = i + 4 === len;
    const v0 = c0 < 128 ? B64_LOOKUP[c0] : -1;
    const v1 = c1 < 128 ? B64_LOOKUP[c1] : -1;
    const v2 = isLast && pad === 2 && c2 === 61 ? 0 : (c2 < 128 ? B64_LOOKUP[c2] : -1);
    const v3 = isLast && pad >= 1 && c3 === 61 ? 0 : (c3 < 128 ? B64_LOOKUP[c3] : -1);
    if (v0 < 0 || v1 < 0 || v2 < 0 || v3 < 0) return null;
    const n = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
    out[at++] = (n >>> 16) & 0xff;
    if (at < out.length) out[at++] = (n >>> 8) & 0xff;
    if (at < out.length) out[at++] = n & 0xff;
  }
  return out;
}

export class Writer {
  constructor(initialCapacity = 256) {
    this.buf = new Uint8Array(Math.max(64, initialCapacity));
    this.view = new DataView(this.buf.buffer);
    this.offset = 0;
  }
  ensure(extra) {
    const need = this.offset + extra;
    if (need <= this.buf.length) return;
    let next = this.buf.length * 2;
    while (next < need) next *= 2;
    const grown = new Uint8Array(next);
    grown.set(this.buf.subarray(0, this.offset));
    this.buf = grown;
    this.view = new DataView(this.buf.buffer);
  }
  u8(value) {
    this.ensure(1);
    this.buf[this.offset++] = value & 0xff;
  }
  u32(value) {
    this.ensure(4);
    this.view.setUint32(this.offset, value >>> 0, true);
    this.offset += 4;
  }
  u64(value) {
    this.ensure(8);
    this.view.setBigUint64(this.offset, BigInt.asUintN(64, BigInt(value)), true);
    this.offset += 8;
  }
  i64(value) {
    this.ensure(8);
    this.view.setBigInt64(this.offset, BigInt.asIntN(64, BigInt(value)), true);
    this.offset += 8;
  }
  f64(value) {
    this.ensure(8);
    this.view.setFloat64(this.offset, value, true);
    this.offset += 8;
  }
  text(value) {
    const str = String(value);
    const maxLen = str.length * 3;
    this.ensure(4 + maxLen);
    const lenAt = this.offset;
    this.offset += 4;
    const encoder = textEncoder();
    if (typeof encoder.encodeInto === "function") {
      const { written } = encoder.encodeInto(str, this.buf.subarray(this.offset));
      this.view.setUint32(lenAt, written, true);
      this.offset += written;
    } else {
      const utf8 = encoder.encode(str);
      this.view.setUint32(lenAt, utf8.length, true);
      this.buf.set(utf8, this.offset);
      this.offset += utf8.length;
    }
  }
  finish() {
    return this.buf.subarray(0, this.offset);
  }
}

export class DecodeError extends Error {}

export class Reader {
  constructor(bytes) {
    this.bytes = bytes;
    this.view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    this.position = 0;
  }
  take(count) {
    if (this.position + count > this.bytes.length) throw new DecodeError("unexpected end of data");
    const at = this.position;
    this.position += count;
    return at;
  }
  u8() {
    return this.view.getUint8(this.take(1));
  }
  u32() {
    return this.view.getUint32(this.take(4), true);
  }
  u64() {
    return this.view.getBigUint64(this.take(8), true);
  }
  i64() {
    return this.view.getBigInt64(this.take(8), true);
  }
  f64() {
    return this.view.getFloat64(this.take(8), true);
  }
  bool() {
    const value = this.u8();
    if (value > 1) throw new DecodeError("invalid bool");
    return value === 1;
  }
  text() {
    const count = this.u32();
    const at = this.take(count);
    return textDecoderFatal().decode(this.bytes.subarray(at, at + count));
  }
  get done() {
    return this.position === this.bytes.length;
  }
}

/// Decoders and encoders of the built-in scalar types.
export const codec = {
  bool: [(r) => r.bool(), (w, v) => w.u8(v ? 1 : 0)],
  int: [(r) => r.i64(), (w, v) => w.i64(v)],
  float: [(r) => r.f64(), (w, v) => w.f64(v)],
  text: [(r) => r.text(), (w, v) => w.text(v)],
  unit: [() => null, () => {}],
};

export function readOptional(reader, decode) {
  const flag = reader.u8();
  if (flag > 1) throw new DecodeError("invalid optional");
  return flag ? decode(reader) : null;
}

export function writeOptional(writer, value, encode) {
  if (value === null || value === undefined) writer.u8(0);
  else {
    writer.u8(1);
    encode(writer, value);
  }
}

export function readList(reader, decode) {
  const count = reader.u32();
  const items = [];
  for (let i = 0; i < count; i++) items.push(decode(reader));
  return items;
}

export function readKeyedList(reader, current, decode) {
  const mode = reader.u8();
  if (mode === 0) return readList(reader, decode);
  if (mode !== 1) throw new DecodeError(`invalid keyed list mode ${mode}`);
  const total = reader.u32();
  const segments = reader.u32();
  const out = [];
  for (let s = 0; s < segments; s++) {
    const tag = reader.u8();
    if (tag === 0) {
      const start = reader.u32();
      const len = reader.u32();
      if (start + len > current.length) throw new DecodeError("keyed list copy out of bounds");
      for (let i = 0; i < len; i++) out.push(current[start + i]);
    } else if (tag === 1) {
      const len = reader.u32();
      for (let i = 0; i < len; i++) out.push(decode(reader));
    } else {
      throw new DecodeError(`invalid keyed list segment ${tag}`);
    }
  }
  if (out.length !== total) throw new DecodeError("keyed list length mismatch");
  return out;
}

export function writeList(writer, value, encode) {
  writer.u32(value.length);
  for (const item of value) encode(writer, item);
}

export function optional([decode, encode]) {
  return [
    (r) => {
      const flag = r.u8();
      if (flag > 1) throw new DecodeError("invalid optional");
      return flag ? decode(r) : null;
    },
    (w, v) => {
      if (v === null || v === undefined) w.u8(0);
      else {
        w.u8(1);
        encode(w, v);
      }
    },
  ];
}

export function list([decode, encode]) {
  return [
    (r) => {
      const count = r.u32();
      const items = [];
      for (let i = 0; i < count; i++) items.push(decode(r));
      return items;
    },
    (w, v) => {
      w.u32(v.length);
      for (const item of v) encode(w, item);
    },
  ];
}

// MARK: - Reactive cells

let observer = null;
let scope = null;
let depth = 0;
const queued = new Set();

/// A value whose readers re-run when it changes.
export class Cell {
  constructor(value) {
    this.value = value;
    this.readers = new Set();
  }
  get() {
    if (observer) {
      this.readers.add(observer);
      observer.sources.add(this);
    }
    return this.value;
  }
  peek() {
    return this.value;
  }
  set(value) {
    if (Object.is(value, this.value)) return;
    this.value = value;
    for (const reader of [...this.readers]) reader.schedule();
  }
}

export function cell(value) {
  return new Cell(value);
}

/// Owns effects, cleanups and child scopes; disposing it ends them all.
export class Scope {
  constructor(parent = scope) {
    this.cleanups = [];
    this.disposed = false;
    this.pageActive = parent?.pageActive ?? null;
    if (parent) parent.cleanups.push(() => this.dispose());
  }
  dispose() {
    if (this.disposed) return;
    this.disposed = true;
    const cleanups = this.cleanups.splice(0).reverse();
    for (const cleanup of cleanups) cleanup();
  }
}

/// Active-page reactive cell of the enclosing keep-alive page, if any.
export function currentPageActive() {
  return scope?.pageActive ?? null;
}

export function within(owner, body) {
  const saved = scope;
  scope = owner;
  try {
    return body();
  } finally {
    scope = saved;
  }
}

export function onCleanup(cleanup) {
  if (scope) scope.cleanups.push(cleanup);
}

class Effect {
  constructor(body) {
    this.body = body;
    this.sources = new Set();
    this.owner = scope;
    this.inner = null;
    this.disposed = false;
    onCleanup(() => this.dispose());
    this.run();
  }
  schedule() {
    if (this.disposed) return;
    if (depth > 0) queued.add(this);
    else this.run();
  }
  run() {
    if (this.disposed) return;
    for (const source of this.sources) source.readers.delete(this);
    this.sources.clear();
    // Scopes created by the previous run end before the next one starts.
    if (this.inner) this.inner.dispose();
    this.inner = new Scope(null);
    const saved = [observer, scope];
    observer = this;
    scope = this.inner;
    try {
      this.body();
    } catch (error) {
      reportError(error);
    } finally {
      [observer, scope] = saved;
    }
  }
  dispose() {
    this.disposed = true;
    for (const source of this.sources) source.readers.delete(this);
    this.sources.clear();
    if (this.inner) this.inner.dispose();
  }
}

/// Run `body` now and again whenever a cell it read changes.
export function effect(body) {
  return new Effect(body);
}

function flushQueued() {
  while (queued.size) {
    const next = [...queued];
    queued.clear();
    for (const effect of next) effect.run();
  }
}

let deferredFlushScheduled = false;
function batchDeferred(body) {
  depth++;
  try {
    return body();
  } finally {
    depth--;
    if (!deferredFlushScheduled) {
      deferredFlushScheduled = true;
      queueMicrotask(() => {
        deferredFlushScheduled = false;
        if (depth === 0) flushQueued();
      });
    }
  }
}

/// Apply several changes and re-run each affected effect once afterwards.
export function batch(body) {
  depth++;
  try {
    return body();
  } finally {
    depth--;
    if (depth === 0) flushQueued();
  }
}

const memoryTrimmers = new Set();
let hiddenTrimTimer = null;
let watchingMemoryTrim = false;
const HIDDEN_TRIM_DELAY_MS = 10000;

export function runMemoryTrim() {
  for (const trim of [...memoryTrimmers]) {
    try { trim(); } catch (error) { reportError(error); }
  }
}

export function registerMemoryTrim(trim) {
  memoryTrimmers.add(trim);
  if (!watchingMemoryTrim && typeof document !== "undefined" && typeof document.addEventListener === "function") {
    watchingMemoryTrim = true;
    document.addEventListener("visibilitychange", () => {
      if (document.hidden) {
        if (hiddenTrimTimer !== null) clearTimeout(hiddenTrimTimer);
        hiddenTrimTimer = setTimeout(() => {
          hiddenTrimTimer = null;
          if (document.hidden) runMemoryTrim();
        }, HIDDEN_TRIM_DELAY_MS);
      } else if (hiddenTrimTimer !== null) {
        clearTimeout(hiddenTrimTimer);
        hiddenTrimTimer = null;
      }
    });
  }
  return () => memoryTrimmers.delete(trim);
}

export function untrack(body) {
  const saved = observer;
  observer = null;
  try {
    return body();
  } finally {
    observer = saved;
  }
}

// MARK: - Values

/// Structural equality of decoded values: scalars, BigInt, enums, records
/// and lists.
export function eq(a, b) {
  if (a === b) return true;
  if (typeof a === "bigint" || typeof b === "bigint") return a === b;
  if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return false;
  if (Array.isArray(a)) {
    return Array.isArray(b) && a.length === b.length && a.every((item, i) => eq(item, b[i]));
  }
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((key) => eq(a[key], b[key]));
}

// MARK: - Text

// The session's language and its strings are cells: switching language
// re-runs every binding that shows text, in one update.
const languageCell = cell("en");
const followsSystemCell = cell(true);
const stringsCell = cell({});
let supportedLanguages = [];
let defaultLanguage = "en";
let allStrings = {};

/// The supported language that best matches the browser's, most preferred
/// first: an earlier tag wins over a closer match of a later one, so
/// `de-DE, en` chooses `de` over `en`.
function systemLanguage(supported, fallback) {
  const wanted = [...(navigator.languages || []), navigator.language].filter(Boolean);
  for (const tag of wanted) {
    const match = matchingLanguage(supported, tag);
    if (match) return match;
  }
  return fallback;
}

function chooseLanguage(supported, fallback) {
  // The language chosen in the app stays through a reload.
  try {
    const kept = localStorage.getItem("bern.language");
    if (supported.includes(kept)) return kept;
  } catch {}
  return systemLanguage(supported, fallback);
}

/// The supported language for one wanted tag: the tag itself in any case,
/// else one of its language, Chinese by its script.
function matchingLanguage(supported, tag) {
  const lower = tag.toLowerCase();
  const exact = supported.find((candidate) => candidate.toLowerCase() === lower);
  if (exact) return exact;
  // zh-CN, zh-SG → zh-Hans; zh-TW, zh-HK → zh-Hant.
  const script = /^zh-(tw|hk|mo)|^zh-hant/.test(lower)
    ? "zh-hant"
    : lower.startsWith("zh")
      ? "zh-hans"
      : lower.split("-")[0];
  return supported.find((candidate) => candidate.toLowerCase() === script)
    || supported.find((candidate) => candidate.toLowerCase().split("-")[0] === script);
}

export function tr(key) {
  return stringsCell.get()[key] ?? key;
}

/// Switch the interface language. Drafts, navigation and windows stay;
/// only text bindings update. `"system"` follows the browser's language.
function setLanguage(tag) {
  if (tag === "system") {
    const resolved = systemLanguage(supportedLanguages, defaultLanguage);
    batch(() => {
      followsSystemCell.set(true);
      languageCell.set(resolved);
      try {
        localStorage.removeItem("bern.language");
      } catch {}
      stringsCell.set(allStrings[resolved] ?? allStrings[defaultLanguage] ?? {});
    });
    host.setLanguage(resolved);
    return;
  }
  if (!supportedLanguages.includes(tag)) {
    throw new CommandFailure("unsupported_language", `\`${tag}\` is not supported; supported: ${supportedLanguages.join(", ")}`);
  }
  batch(() => {
    followsSystemCell.set(false);
    languageCell.set(tag);
    try {
      localStorage.setItem("bern.language", tag);
    } catch {}
    stringsCell.set(allStrings[tag] ?? {});
  });
  host.setLanguage(tag);
}

/// A language's own name for itself, such as “简体中文” or “English”.
function autonym(tag) {
  try {
    return new Intl.DisplayNames([tag], { type: "language" }).of(tag) ?? tag;
  } catch {
    return tag;
  }
}

/// A translation with `{name}` placeholders filled from `args`.
/// A translated text with its arguments, in the session's language: text,
/// numbers and labels as they are, plural branches by the number's
/// category, dates and durations by their patterns. The format is the one
/// the compiler checks (`bern_protocol::format`).
export function fmt(key, args) {
  return writeText(parseText(tr(key)), languageCell.get(), args, null);
}

// Parsed texts by their translation. Texts are checked at compile time, so
// parsing trusts their shape.
const parsedTexts = new Map();

function parseText(text) {
  const cached = parsedTexts.get(text);
  if (cached) return cached;
  let at = 0;
  const word = (stops) => {
    const start = at;
    while (at < text.length && !stops.includes(text[at])) at++;
    return text.slice(start, at).trim();
  };
  const placeholder = () => {
    const name = word(",{}");
    if (text[at] !== ",") {
      at++;
      return { name };
    }
    at++;
    const kind = word(",{}");
    at++;
    if (kind !== "plural") {
      const pattern = word("{}");
      at++;
      return kind === "date" ? { name, date: pattern } : { name, duration: pattern };
    }
    const branches = {};
    for (;;) {
      while (at < text.length && /\s/.test(text[at])) at++;
      if (at >= text.length || text[at] === "}") {
        at++;
        return { name, plural: branches };
      }
      const selector = word("{}");
      at++;
      branches[selector] = message(true);
      at++;
    }
  };
  // Pieces up to the end, or up to the `}` that closes a plural branch.
  const message = (branch) => {
    const pieces = [];
    const push = (c) => {
      if (typeof pieces[pieces.length - 1] === "string") pieces[pieces.length - 1] += c;
      else pieces.push(c);
    };
    while (at < text.length) {
      const c = text[at];
      const next = text[at + 1];
      if (c === "{" && next === "{") { push("{"); at += 2; }
      else if (c === "}" && branch) return pieces;
      else if (c === "}" && next === "}") { push("}"); at += 2; }
      else if (c === "#" && branch) { pieces.push({ hash: true }); at++; }
      else if (c === "{") { at++; pieces.push(placeholder()); }
      else { push(c); at++; }
    }
    return pieces;
  };
  const pieces = message(false);
  parsedTexts.set(text, pieces);
  return pieces;
}

function pluralCategory(language, number) {
  const base = language.split(/[-_]/)[0];
  const oneForm = ["zh", "ja", "ko", "vi", "th", "id", "ms"].includes(base);
  return !oneForm && number === 1 ? "one" : "other";
}

const pad2 = (value) => String(value).padStart(2, "0");

/// An argument as text: text as it is, numbers as Bern writes them.
function showArg(value) {
  if (typeof value === "string") return value;
  if (typeof value === "bigint") return int(value);
  if (typeof value === "number") return num(value);
  if (value && typeof value === "object") {
    return `${String(value.year).padStart(4, "0")}-${pad2(value.month)}-${pad2(value.day)}`;
  }
  return "";
}

function writeText(pieces, language, args, hash) {
  let out = "";
  for (const piece of pieces) {
    if (typeof piece === "string") out += piece;
    else if (piece.hash) out += hash ?? "";
    else if (piece.plural) {
      const raw = args[piece.name];
      const value = Number(raw ?? 0);
      const body = piece.plural[`=${value}`]
        ?? piece.plural[pluralCategory(language, value)]
        ?? piece.plural.other;
      if (body) out += writeText(body, language, args, showArg(raw));
    } else if (piece.date !== undefined) {
      const value = args[piece.name];
      if (value && typeof value === "object") out += formatDate(piece.date, value);
    } else if (piece.duration !== undefined) {
      out += formatDuration(piece.duration, Number(args[piece.name] ?? 0));
    } else if (piece.name in args) {
      out += showArg(args[piece.name]);
    }
  }
  return out;
}

/// Runs of one pattern letter, and the characters between them.
function patternRuns(pattern) {
  const runs = [];
  for (const c of pattern) {
    const last = runs[runs.length - 1];
    if (last && last[0] === c && /[A-Za-z]/.test(c)) last[1]++;
    else runs.push([c, 1]);
  }
  return runs;
}

/// The day of the week, 0 for Monday.
function weekday(year, month, day) {
  const offsets = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
  const m = Math.min(12, Math.max(1, month));
  const y = m < 3 ? year - 1 : year;
  const div = (a, b) => Math.floor(a / b);
  const sundayFirst = (((y + div(y, 4) - div(y, 100) + div(y, 400) + offsets[m - 1] + day) % 7) + 7) % 7;
  return (sundayFirst + 6) % 7;
}

function formatDate(pattern, date) {
  const year = Number(date.year);
  const month = Number(date.month);
  const day = Number(date.day);
  let out = "";
  for (const [c, count] of patternRuns(pattern)) {
    if (c === "y") out += count === 2 ? pad2(((year % 100) + 100) % 100) : String(year);
    else if (c === "M" && count <= 2) out += count === 2 ? pad2(month) : String(month);
    else if (c === "M") out += tr(`bern.date.${count === 3 ? "month" : "month_long"}.${month}`);
    else if (c === "d") out += count === 2 ? pad2(day) : String(day);
    else if (c === "E") out += tr(`bern.date.${count === 3 ? "weekday" : "weekday_long"}.${weekday(year, month, day) + 1}`);
    else out += c.repeat(count);
  }
  return out;
}

/// Seconds as `h`, `m` and `s` fields; the largest field written takes
/// what the larger ones would hold.
function formatDuration(pattern, seconds) {
  const total = Number.isFinite(seconds) ? Math.floor(Math.max(0, seconds)) : 0;
  const hours = pattern.includes("h");
  const minutes = pattern.includes("m");
  const fields = {
    h: Math.floor(total / 3600),
    m: hours ? Math.floor((total % 3600) / 60) : Math.floor(total / 60),
    s: hours || minutes ? total % 60 : total,
  };
  let out = "";
  for (const [c, count] of patternRuns(pattern)) {
    if (c === "h" || c === "m" || c === "s") out += count === 2 ? pad2(fields[c]) : String(fields[c]);
    else out += c.repeat(count);
  }
  return out;
}

/// Bern's basic, locale-independent number text.
export function num(value) {
  if (Number.isInteger(value) && Math.abs(value) < 1e15) return String(value);
  return String(value);
}

export function int(value) {
  return String(value);
}

// MARK: - Errors

const failures = cell(null);

function reportError(error) {
  console.error("[bern]", error);
  try {
    if (typeof host !== "undefined") {
      host?.log?.(4, "bern.web", String(error?.stack || error?.message || error));
    }
  } catch {
    // Ignore TDZ or pre-init errors before the WASM host is ready.
  }
}

class CommandFailure extends Error {
  constructor(code, message) {
    super(message);
    this.code = code;
  }
}

// MARK: - WebAssembly host

/// The files the user gave the page (picked, dropped or opened with the
/// application), by the `blob:` URL the engine knows them by.
export const pageFiles = new Map();

/// The folders the user gave the page and the folders inside them, by the
/// `blob:` URL the engine knows them by: each its `name` and `entries`,
/// the files and folders it holds as `{ url, name, folder, size, modified }`.
export const pageFolders = new Map();

/// Save destinations the user picked via the File System Access API, by the
/// `save:` URL the engine knows them by: each `{ handle, name }`.
export const pageSaveHandles = new Map();

function decodeUriSegment(segment) {
  try {
    return decodeURIComponent(segment);
  } catch {
    return segment;
  }
}

function extractTargetName(target) {
  let raw = target;
  if (raw.startsWith("download:")) raw = raw.slice("download:".length);
  else if (raw.startsWith("save:")) raw = raw.slice("save:".length);
  else if (/^file:/i.test(raw)) raw = raw.slice(5).replace(/^\/\/[^/]*/, "");
  raw = raw.split(/[?#]/)[0];
  const slash = Math.max(raw.lastIndexOf("/"), raw.lastIndexOf("\\"));
  const last = slash >= 0 ? raw.slice(slash + 1) : raw;
  const decoded = decodeUriSegment(last);
  const clean = decoded.slice(Math.max(decoded.lastIndexOf("/"), decoded.lastIndexOf("\\")) + 1);
  return clean && clean !== "." && clean !== ".." ? clean : "";
}

function triggerBrowserDownload(filename, bytes) {
  const blob = new Blob([bytes]);
  const blobUrl = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.download = filename || "download";
  anchor.href = blobUrl;
  anchor.style.display = "none";
  const container = document.body ?? document.documentElement;
  container?.append?.(anchor);
  anchor.click();
  anchor.remove();
  setTimeout(() => URL.revokeObjectURL(blobUrl), 60000);
}

/// What a page folder holds, as the engine reads it: for each entry its
/// URL, name, `d` or `f`, size and last change in milliseconds, each
/// followed by a NUL.
export function folderText(folder) {
  return folder.entries.map((entry) => [entry.url, entry.name, entry.folder ? "d" : "f", entry.size, entry.modified ?? ""]
    .map((field) => `${field}\0`).join("")).join("");
}

/// The bytes of `blob`, read at once. The engine runs on the page's thread
/// and reads without waiting, and a synchronous request is the only way to
/// read a blob there; the bytes arrive as text decoded one byte per letter.
function readSync(blob) {
  const url = URL.createObjectURL(blob);
  try {
    const request = new XMLHttpRequest();
    request.open("GET", url, false);
    request.overrideMimeType("text/plain; charset=x-user-defined");
    request.send();
    if (request.status !== 200 && request.status !== 0) return null;
    const text = request.responseText;
    const bytes = new Uint8Array(text.length);
    for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i) & 0xff;
    return bytes;
  } catch {
    return null;
  } finally {
    URL.revokeObjectURL(url);
  }
}

let webExtension = null;
let extensionSetup = null;
/// An application adapter can add WASM imports and replace the media executor.
/// Setup runs before WASM instantiation; imports must copy input bytes before deferring.
export function installWebExtension(setup) {
  if (extensionSetup) throw new Error("Only one browser extension can be installed");
  extensionSetup = setup;
}

/// Register file metadata before dispatching the action that consumes its URL.
export async function prepareFile(url) {
  await webExtension?.file?.(url, pageFiles.get(url));
  return url;
}

class Host {
  constructor() {
    this.app = 0;
    this.replies = new Map();
    this.controlReplies = new Map();
    this.queries = new Map();
    this.nextToken = 1n;
    this.revision = 0n;
    this.timers = new Map();
  }

  async load(url, mode) {
    const imports = {
      bern: {
        report_panic: (ptr, len) => { this.lastPanic = this.text(ptr, len); console.error(this.lastPanic); },
        on_state: (ptr, len) => {
          try {
            batchDeferred(() => this.receiveState(this.view(ptr, len), true));
          } catch (error) {
            this.defer(null, () => { throw error; });
          }
        },
        on_reply: (token, ptr, len) => {
          const decoded = this.decodeReply(token, this.view(ptr, len));
          this.defer(decoded, (msg) => this.deliverReply(token, msg));
        },
        on_session_request: (request, ptr, len) =>
          this.defer(this.copy(ptr, len), (bytes) => sessionRequest(request, bytes)),
        on_media_request: (ptr, len) => {
          const decoded = media.decodeRequest(this.view(ptr, len));
          this.defer(decoded, (req) => media.runRequest(req));
        },
        on_media_state: (ptr, len) => {
          try {
            batchDeferred(() => media.receive(this.view(ptr, len)));
          } catch (error) {
            this.defer(null, () => { throw error; });
          }
        },
        on_query: (subscription, ptr, len) => {
          try {
            batchDeferred(() => this.queries.get(subscription)?.(this.view(ptr, len)));
          } catch (error) {
            this.defer(null, () => { throw error; });
          }
        },
        random_u32: () => crypto.getRandomValues(new Uint32Array(1))[0],
        // `bern::platform::copy_text`: the text goes to the clipboard as the
        // command runs, while the click that started it still counts.
        copy_text: (ptr, len) => {
          if (!navigator.clipboard?.writeText) return -1;
          navigator.clipboard.writeText(this.text(ptr, len)).catch(() => {});
          return 0;
        },
        // `bern::platform::copy_image`: writes PNG bytes to the browser
        // clipboard when the async ClipboardItem API is available.
        copy_image: (ptr, len) => {
          if (!navigator.clipboard?.write || typeof ClipboardItem === 'undefined') return -1;
          const bytes = this.copy(ptr, len);
          const blob = new Blob([bytes], { type: 'image/png' });
          navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]).catch(() => {});
          return 0;
        },
        unix_ms: () => Date.now(),
        utc_offset_minutes: () => -new Date().getTimezoneOffset(),
        storage_read: (appPtr, appLen, keyPtr, keyLen, out, capacity) => {
          try {
            const key = `bern:${this.text(appPtr, appLen)}:${this.text(keyPtr, keyLen)}`;
            const stored = localStorage.getItem(key);
            if (stored === null) return -1;
            let bytes;
            if (stored.startsWith("b64:")) {
              bytes = decodeBase64(stored.slice(4));
              if (!bytes) return -2;
            } else if (stored.startsWith("[")) {
              // Backward compatibility: read legacy JSON byte-array records.
              const values = JSON.parse(stored);
              if (!Array.isArray(values) || !values.every((value) => Number.isInteger(value) && value >= 0 && value <= 255)) return -2;
              bytes = Uint8Array.from(values);
            } else {
              return -2;
            }
            if (bytes.length <= capacity) new Uint8Array(this.exports.memory.buffer, out, bytes.length).set(bytes);
            return bytes.length;
          } catch {
            return -2;
          }
        },
        storage_write: (appPtr, appLen, keyPtr, keyLen, ptr, len) => {
          try {
            const key = `bern:${this.text(appPtr, appLen)}:${this.text(keyPtr, keyLen)}`;
            localStorage.setItem(key, `b64:${encodeBase64(this.view(ptr, len))}`);
            return 0;
          } catch {
            return -1;
          }
        },
        // Files the page was given, which the engine reads or writes.
        file_name: (ptr, len, out, capacity) => {
          const url = this.text(ptr, len);
          const file = pageFiles.get(url) ?? pageFolders.get(url) ?? pageSaveHandles.get(url);
          if (file?.name) return this.answer(file.name, out, capacity);
          if (url.startsWith("download:") || url.startsWith("save:")) {
            const decoded = extractTargetName(url);
            return decoded ? this.answer(decoded, out, capacity) : -1;
          }
          return -1;
        },
        folder_list: (ptr, len, out, capacity) => {
          const folder = pageFolders.get(this.text(ptr, len));
          return folder ? this.answer(folderText(folder), out, capacity) : -1;
        },
        file_size: (ptr, len) => pageFiles.get(this.text(ptr, len))?.size ?? -1,
        file_read: (ptr, len, offset, out, count) => {
          const file = pageFiles.get(this.text(ptr, len));
          const bytes = file ? readSync(file.slice(offset, offset + count)) : null;
          if (!bytes) return -1;
          new Uint8Array(this.exports.memory.buffer, out, bytes.length).set(bytes);
          return bytes.length;
        },
        file_write: (targetPtr, targetLen, bytesPtr, bytesLen) => {
          const target = this.text(targetPtr, targetLen);
          if (!target) return -1;
          const bytes = this.copy(bytesPtr, bytesLen);
          const entry = pageSaveHandles.get(target);
          const fallbackName = entry?.name || extractTargetName(target) || "download";
          if (entry?.handle) {
            (async () => {
              try {
                const writable = await entry.handle.createWritable();
                await writable.write(bytes);
                await writable.close();
              } catch (error) {
                console.error("[bern] file_write failed for saved handle, falling back to download:", error);
                triggerBrowserDownload(fallbackName, bytes);
              }
            })();
            return 0;
          }
          try {
            triggerBrowserDownload(fallbackName, bytes);
            return 0;
          } catch (error) {
            console.error("[bern] file_write download failed:", error);
            return -1;
          }
        },
        now_ms: () => performance.now(),
        set_timer: (id, delay) => {
          setTimeout(() => this.exports.bern_timer_fired(id), Math.max(0, delay));
        },
        // WebUI build: messages to the engine host and connection changes.
        link_send: (ptr, len) => link.send(textDecoder().decode(this.view(ptr, len))),
        link_status: (ptr, len) => {
          const status = JSON.parse(textDecoder().decode(this.view(ptr, len)));
          this.defer(null, () => link.status(status));
        },
      },
    };
    if (extensionSetup) {
      webExtension = extensionSetup({
        mode,
        remote: { call: (command, params) => link.call(command, params) },
        pageFiles,
        text: (ptr, len) => this.text(ptr, len),
        write: (out, capacity, bytes) => {
          if (bytes.length <= capacity) new Uint8Array(this.exports.memory.buffer, out, bytes.length).set(bytes);
          return bytes.length;
        },
        defer: (body) => this.defer(null, body),
        media: {
          player: (id) => media.player(id),
          command: (command, id, value) => new Promise((resolve, reject) => {
            host.dispatchMedia(MEDIA[command], writer => {
              writer.text(id);
              if (command === "open") writer.text(value);
              if (command === "seek") writer.i64(BigInt(Math.round(value * 1000)));
              if (command === "set_volume") writer.f64(value);
              if (command === "set_muted") writer.u8(value ? 1 : 0);
            }, null, error => error ? reject(error) : resolve());
          }),
          stop: (id) => media.backend.get(id)?.unload(media.backend.get(id).version),
        },
      });
      for (const [name, functions] of Object.entries(webExtension.imports ?? {})) {
        if (imports[name]) throw new Error(`Reserved WASM import module: ${name}`);
        imports[name] = functions;
      }
    }
    const response = await fetch(url);
    if (!response.ok) throw new Error(`${url}: ${response.status} ${response.statusText}`);
    const bindingModule = "./bern_bindgen_bg.js";
    const loadBindings = async (module) => {
      if (imports[bindingModule]) throw new Error(`Reserved WASM import module: ${bindingModule}`);
      const sections = WebAssembly.Module.customSections(module, "bern.bindgen");
      const path = sections.length === 1 ? textDecoder().decode(sections[0]) : "";
      if (!/^bindgen\/[0-9a-f]{16}\/bern_bindgen_bg\.js$/.test(path))
        throw new Error("Missing or invalid wasm-bindgen artifact location; rebuild the page with Bern");
      const wasmURL = new URL(url, document.baseURI);
      const bindingURL = new URL(path, wasmURL);
      bindingURL.search = wasmURL.search;
      return import(bindingURL.href);
    };
    let module = null;
    let instance = null;
    let bindings = null;
    const contentType = response.headers?.get?.("content-type") ?? "";
    const canStream = typeof WebAssembly.instantiateStreaming === "function"
      && (!contentType || contentType.toLowerCase().includes("application/wasm"));
    if (canStream) {
      const fallback = typeof response.clone === "function" ? response.clone() : null;
      try {
        const streamed = await WebAssembly.instantiateStreaming(response, imports);
        module = streamed.module;
        instance = streamed.instance;
        if (module && WebAssembly.Module.exports(module).some(item => item.name === "__wbindgen_start")) {
          bindings = await loadBindings(module);
        }
      } catch {
        // Fall back for non-WASM MIME responses or modules requiring bindgen imports.
        if (!fallback) throw new Error(`${url}: streaming instantiation failed`);
        module = await WebAssembly.compile(await fallback.arrayBuffer());
      }
    } else if (typeof WebAssembly.compileStreaming === "function"
      && (!contentType || contentType.toLowerCase().includes("application/wasm"))) {
      const fallback = typeof response.clone === "function" ? response.clone() : null;
      try {
        module = await WebAssembly.compileStreaming(response);
      } catch {
        if (!fallback) throw new Error(`${url}: streaming compilation failed`);
        module = await WebAssembly.compile(await fallback.arrayBuffer());
      }
    } else {
      module = await WebAssembly.compile(await response.arrayBuffer());
    }
    if (!instance) {
      const hasBindings = WebAssembly.Module.imports(module).some(item => item.module === bindingModule)
        || WebAssembly.Module.exports(module).some(item => item.name === "__wbindgen_start");
      if (hasBindings) {
        bindings = await loadBindings(module);
        imports[bindingModule] = bindings;
      }
      instance = await WebAssembly.instantiate(module, imports);
    }
    this.exports = instance.exports;
    if (bindings) {
      bindings.__wbg_set_wasm(this.exports);
      this.exports.__wbindgen_start?.();
    }
    this.slot = this.exports.bern_bytes_alloc(16);
  }

  /// Zero-copy view into WASM linear memory; valid only synchronously before
  /// the next WASM call or memory growth.
  view(ptr, len) {
    return new Uint8Array(this.exports.memory.buffer, ptr, len);
  }

  copy(ptr, len) {
    return this.view(ptr, len).slice();
  }

  text(ptr, len) {
    return textDecoder().decode(this.view(ptr, len));
  }

  /// `text` for an import that answers it: written to `out` when it fits in
  /// `capacity`, its length answered either way, so a larger buffer can ask
  /// again.
  answer(text, out, capacity) {
    const bytes = textEncoder().encode(text);
    if (bytes.length <= capacity) new Uint8Array(this.exports.memory.buffer, out, bytes.length).set(bytes);
    return bytes.length;
  }

  /// Callbacks arrive while Rust is running; their work happens after the
  /// call that caused them returns, in arrival order.
  defer(bytes, handle) {
    queueMicrotask(() => {
      try {
        handle(bytes);
      } catch (error) {
        reportError(error);
      }
    });
  }

  /// Bytes into WebAssembly memory for the duration of `body`.
  withBytes(bytes, body) {
    const len = bytes.length;
    const ptr = this.exports.bern_bytes_alloc(len);
    new Uint8Array(this.exports.memory.buffer, ptr, len).set(bytes);
    try {
      return body(ptr, len);
    } finally {
      this.exports.bern_bytes_free(ptr, len);
    }
  }

  /// Forward a frontend diagnostic into the WASM runtime log buffer.
  log(level, target, message) {
    if (!this.exports?.bern_log || !message) return;
    if (this.exports.bern_log_level && level < this.exports.bern_log_level()) return;
    try {
      const targetBytes = textEncoder().encode(target ?? "bern.web");
      const messageBytes = textEncoder().encode(String(message));
      this.withBytes(targetBytes, (tPtr, tLen) =>
        this.withBytes(messageBytes, (mPtr, mLen) =>
          this.exports.bern_log(level, tPtr, tLen, mPtr, mLen),
        ),
      );
    } catch {
      // Never let logging throw during an error path.
    }
  }

  /// Call an export that returns a `BernBuffer` through a result slot and
  /// consume its bytes synchronously with zero copy before freeing it.
  withBuffer(name, args, consume) {
    this.exports[name](this.slot, ...args);
    const view = new DataView(this.exports.memory.buffer);
    const ptr = view.getUint32(this.slot, true);
    const len = view.getUint32(this.slot + 4, true);
    try {
      return consume(this.view(ptr, len));
    } finally {
      this.exports.bern_buffer_free(this.slot);
    }
  }

  /// Call an export that returns a `BernBuffer` through a result slot.
  buffer(name, ...args) {
    return this.withBuffer(name, args, (bytes) => bytes.slice());
  }

  /// The WebUI build: the page's runtime for an engine in an engine host.
  startRemote(token) {
    const bytes = textEncoder().encode(token);
    this.app = this.withBytes(bytes, (ptr, len) => this.exports.bern_webui_start(ptr, len));
  }

  remote(name, text) {
    const bytes = textEncoder().encode(text ?? "");
    this.withBytes(bytes, (ptr, len) => this.exports[name](this.app, ptr, len));
  }

  setLanguage(tag) {
    if (!this.exports?.bern_platform_language) return;
    const bytes = textEncoder().encode(tag ?? "");
    this.withBytes(bytes, (ptr, len) => this.exports.bern_platform_language(ptr, len));
  }

  start(fingerprint, resources) {
    const path = textEncoder().encode(resources);
    const error = this.exports.bern_bytes_alloc(16);
    const app = this.withBytes(path, (ptr, len) => this.exports.bern_web_start(fingerprint, ptr, len, error));
    if (!app) {
      const view = new DataView(this.exports.memory.buffer);
      const message = textDecoder().decode(
        this.view(view.getUint32(error, true), view.getUint32(error + 4, true)),
      );
      this.exports.bern_buffer_free(error);
      throw new Error(message);
    }
    this.app = app;
    this.engineID = this.withBuffer("bern_app_engine_id", [app], (bytes) => textDecoder().decode(bytes));
    this.withBuffer("bern_app_snapshot", [app], (bytes) => this.receiveState(bytes));
  }

  receiveState(bytes, alreadyBatched = false) {
    const reader = new Reader(bytes);
    const revision = reader.u64();
    if (revision < this.revision) return;
    this.revision = revision;
    const count = reader.u32();
    const applyAll = () => {
      for (let i = 0; i < count; i++) engine.apply(reader.u32(), reader);
    };
    if (alreadyBatched) applyAll();
    else batch(applyAll);
  }

  dispatch(command, encode, window, completion) {
    const writer = new Writer();
    encode(writer);
    const token = this.nextToken++;
    this.replies.set(token, { window, completion });
    this.withBytes(writer.finish(), (ptr, len) => this.exports.bern_app_dispatch(this.app, command, ptr, len, token));
  }

  decodeReply(token, bytes) {
    if (this.controlReplies.has(token)) {
      return { kind: "control", text: textDecoder().decode(bytes) };
    }
    if (!this.replies.has(token)) return null;
    const reader = new Reader(bytes);
    const status = reader.u8();
    reader.u64();
    if (status === 0) return { kind: "ok" };
    return { kind: "err", code: reader.text(), message: reader.text() };
  }

  deliverReply(token, decoded) {
    if (!decoded) return;
    if (decoded.kind === "control") {
      const control = this.controlReplies.get(token);
      if (!control) return;
      this.controlReplies.delete(token);
      clearTimeout(control.timer);
      try { control.resolve(JSON.parse(decoded.text)); }
      catch (error) { control.reject(error); }
      return;
    }
    const pending = this.replies.get(token);
    if (!pending) return;
    this.replies.delete(token);
    if (decoded.kind === "ok") {
      pending.completion?.(null);
    } else {
      const failure = new CommandFailure(decoded.code, decoded.message);
      pending.window?.fail(failure);
      pending.completion?.(failure);
    }
  }

  receiveReply(token, bytes) {
    this.deliverReply(token, this.decodeReply(token, bytes));
  }

  /// `0` or `1, code, message`.
  status(bytes) {
    const reader = new Reader(bytes);
    if (reader.u8() === 0) return null;
    return new CommandFailure(reader.text(), reader.text());
  }

  windowOpened(kind) {
    return this.buffer("bern_window_opened", this.app, kind);
  }

  windowOpenedKeyed(kind, key) {
    if (!key) return this.windowOpened(kind);
    return this.withBytes(textEncoder().encode(key), (ptr, len) =>
      this.buffer("bern_window_opened_keyed", this.app, kind, ptr, len));
  }

  control(envelope) {
    return new Promise((resolve, reject) => {
      const token = this.nextToken++;
      const timer = setTimeout(() => {
        this.controlReplies.delete(token);
        reject(new Error("The browser command timed out; its outcome is unknown. Do not retry automatically."));
      }, 25000);
      this.controlReplies.set(token, { resolve, reject, timer });
      try {
        this.withBytes(textEncoder().encode(JSON.stringify(envelope)), (ptr, len) =>
          this.exports.bern_app_control(this.app, ptr, len, token));
      } catch (error) {
        clearTimeout(timer); this.controlReplies.delete(token); reject(error);
      }
    });
  }

  windowClosed(kind, generation) {
    this.exports.bern_window_closed(this.app, kind, generation);
  }

  windowFacts(win, facts) {
    this.exports.bern_window_facts(
      this.app, win.kind, win.generation, win.commandInFlight ? 0 : 1, facts.visibility, facts.size,
      facts.x, facts.y, facts.width, facts.height, facts.focused ? 1 : 0, facts.actions,
    );
  }

  sessionSet(win, session, field, bytes) {
    if (!win.generation) return false;
    const result = this.withBytes(bytes, (ptr, len) =>
      this.buffer("bern_session_set", this.app, win.kind, win.generation, session, field, ptr, len));
    const failure = this.status(result);
    if (failure) reportError(`${failure.code}: ${failure.message}`);
    return !failure;
  }

  requestClose(win, needsConfirmation, canSave) {
    return new Reader(this.buffer(
      "bern_window_request_close", this.app, win.kind, win.generation, needsConfirmation ? 1 : 0, canSave ? 1 : 0,
    ));
  }

  confirmClose(win, confirmation, decision) {
    const writer = new Writer();
    writer.text(confirmation);
    writer.u32(decision);
    return new Reader(this.withBytes(writer.finish(), (ptr, len) =>
      this.buffer("bern_window_confirm_close", this.app, win.kind, win.generation, ptr, len)));
  }

  queryOpen(win, index, receive) {
    const reader = new Reader(this.buffer("bern_query_open", this.app, win.kind, win.generation, index));
    if (reader.u8() !== 0) throw new CommandFailure(reader.text(), reader.text());
    const subscription = reader.u64();
    this.queries.set(subscription, receive);
    return subscription;
  }

  queryRequest(subscription, params) {
    const bytes = this.withBytes(params, (ptr, len) =>
      this.buffer("bern_query_request", this.app, subscription, ptr, len));
    const reader = new Reader(bytes);
    if (reader.u8() !== 0) throw new CommandFailure(reader.text(), reader.text());
    return bytes.subarray(1);
  }

  queryClose(subscription) {
    this.queries.delete(subscription);
    this.exports.bern_query_close(this.app, subscription);
  }

  sessionComplete(request, bytes) {
    this.withBytes(bytes, (ptr, len) => this.exports.bern_session_complete(this.app, request, ptr, len));
  }

  /// A media command; failures show in `window`.
  dispatchMedia(command, encode, window, completion) {
    const writer = new Writer();
    encode(writer);
    const token = this.nextToken++;
    this.replies.set(token, { window, completion });
    this.withBytes(writer.finish(), (ptr, len) => this.exports.bern_media_dispatch(this.app, command, ptr, len, token));
  }

  /// A media call that answers `0…` or `1, code, message`.
  mediaCall(name, bytes) {
    return this.withBytes(bytes, (ptr, len) => this.buffer(name, this.app, ptr, len));
  }

  mediaPost(name, bytes) {
    this.withBytes(bytes, (ptr, len) => this.exports[name](this.app, ptr, len));
  }
}

const host = new Host();

/// The generated engine mirror: `apply(field, reader)` and its cells.
let engine = { apply() {} };

// MARK: - Session requests

/// Run a session command of an external entry through the same closures
/// the user's input runs, in the order of the framework session catalog.
function sessionRequest(request, bytes) {
  const reader = new Reader(bytes);
  const index = reader.u32();
  const ok = (encode) => {
    const writer = new Writer();
    writer.u8(0);
    writer.u32(index);
    encode?.(writer);
    host.sessionComplete(request, writer.finish());
  };
  const fail = (failure) => {
    const writer = new Writer();
    writer.u8(1);
    writer.text(failure?.code ?? "ui_failed");
    writer.text(failure?.message ?? String(failure));
    host.sessionComplete(request, writer.finish());
  };
  const find = (targetName) => {
    const matches = controlEntries().filter((entry) => entry.target() === targetName);
    if (matches.length === 0) throw new CommandFailure("target_not_found", `no mounted control \`${targetName}\`; see ui.inspect`);
    if (matches.length > 1) throw new CommandFailure("target_ambiguous", `\`${targetName}\` is mounted in several places`);
    const entry = matches[0];
    if (entry.window.pendingClose.peek()) {
      throw new CommandFailure("target_blocked", `\`${targetName}\` is blocked by the close confirmation of \`${entry.window.id}\`; decide it with window.confirm_close`);
    }
    if (entry.enabled && !entry.enabled()) throw new CommandFailure("target_unavailable", `\`${targetName}\` is disabled`);
    return entry;
  };
  const action = (entry, name) => {
    const run = entry.actions[name];
    if (!run) throw new CommandFailure("target_unavailable", `\`${entry.target()}\` (${entry.role}) does not support ${name}`);
    return run;
  };
  const windowNamed = (id) => {
    const win = [...manager.windows.values()].find((candidate) => candidate.id === id);
    if (!win) throw new CommandFailure("target_not_found", `no open window \`${id}\``);
    return win;
  };
  const optionalTrailingKey = () => (!reader.done && reader.u8() !== 0 ? reader.text() : null);
  const windowTarget = (target, key) => {
    if (key !== null) {
      const keyed = manager.findSlot(target, key);
      if (keyed) return keyed;
    }
    return windowNamed(target);
  };
  const closeResult = (writer, result) => {
    writer.u32(result.outcome);
    writer.text(result.window);
    writeOptional(writer, result.id ?? null, (w, v) => w.text(v));
    writer.i64(BigInt(result.draftRevision ?? 0n));
    const decisions = result.outcome === 2 ? (result.canSave ? [0, 1, 2] : [1, 2]) : [];
    writer.u32(decisions.length);
    for (const decision of decisions) writer.u32(decision);
    writeOptional(writer, result.message ?? null, (w, v) => w.text(v));
    writeOptional(writer, result.reason ?? null, (w, v) => w.text(v));
  };
  try {
    switch (index) {
      case 0: { // ui.inspect
        const entries = controlEntries();
        ok((writer) => {
          writer.u32(entries.length);
          for (const entry of entries) {
            const enabled = entry.enabled ? untrack(entry.enabled) : true;
            writer.text(entry.target());
            writer.text(entry.window.id);
            writer.text(entry.role);
            writer.text(entry.label ? untrack(entry.label) : "");
            writer.u8(enabled ? 1 : 0);
            writeOptional(writer, entry.actions.value ? untrack(entry.actions.value) : null, (w, v) => w.text(v));
            const reason = entry.window.pendingClose.peek() ? "blocked_by_modal" : enabled ? null : "disabled";
            writeOptional(writer, reason, (w, v) => w.text(v));
          }
        });
        break;
      }
      case 1: action(find(reader.text()), "activate")(); ok(); break;
      case 2: { const entry = find(reader.text()); action(entry, "edit")(reader.text()); ok(); break; }
      case 3: action(find(reader.text()), "submit")(); ok(); break;
      case 4: { const entry = find(reader.text()); action(entry, "setBool")(reader.bool()); ok(); break; }
      case 5: { const entry = find(reader.text()); action(entry, "setNumber")(reader.f64()); ok(); break; }
      case 6: {
        const entry = find(reader.text());
        const option = reader.text();
        if (!action(entry, "select")(option)) throw new CommandFailure("invalid_params", `\`${entry.target()}\` has no option \`${option}\``);
        ok();
        break;
      }
      case 7: {
        if (!action(find(reader.text()), "back")()) throw new CommandFailure("target_unavailable", "nothing to go back to");
        ok();
        break;
      }
      case 8: { // window.open
        const id = reader.text();
        const key = optionalTrailingKey() ?? "";
        if (!manager.app.windows.some((kind) => kind.id === id)) throw new CommandFailure("target_not_found", `no window kind \`${id}\``);
        const win = manager.open(id, key);
        ok((writer) => writer.text(win.id));
        break;
      }
      case 9: { // window.close
        const target = reader.text();
        const key = optionalTrailingKey();
        const win = windowTarget(target, key);
        const result = manager.requestClose(win);
        ok((writer) => closeResult(writer, result));
        break;
      }
      case 10: { // window.activate
        const target = reader.text();
        const key = optionalTrailingKey();
        const win = windowTarget(target, key);
        manager.open(win.spec.id, win.key);
        ok();
        break;
      }
      case 11: { // window.confirm_close
        const win = windowNamed(reader.text());
        const confirmation = reader.text();
        const decision = reader.u32();
        if (decision > 2) throw new CommandFailure("invalid_params", "unknown close decision");
        manager.confirmClose(win, confirmation, decision, (failure, result) => {
          if (failure) fail(failure);
          else ok((writer) => closeResult(writer, result));
        });
        break;
      }
      case 13: manager.command(windowNamed(reader.text()), "minimize"); ok(); break;
      case 14: manager.command(windowNamed(reader.text()), "restore"); ok(); break;
      case 15: manager.command(windowNamed(reader.text()), "maximize"); ok(); break;
      case 16: {
        const win = windowNamed(reader.text());
        manager.command(win, "move", { x: reader.f64(), y: reader.f64() });
        ok();
        break;
      }
      case 17: {
        const win = windowNamed(reader.text());
        const width = reader.f64();
        const height = reader.f64();
        const minimum = { width: win.spec.minWidth ?? 240, height: win.spec.minHeight ?? 160 };
        if (width < minimum.width || height < minimum.height) {
          throw new CommandFailure("out_of_range", `\`${win.id}\` needs at least ${minimum.width} × ${minimum.height}`);
        }
        manager.command(win, "resize", { width, height });
        ok();
        break;
      }
      case 18: ok((writer) => writer.text(languageCell.peek())); break; // ui.language
      case 19: setLanguage(reader.text()); ok(); break; // ui.set_language
      case 20: action(find(reader.text()), "focus")(); ok(); break; // ui.focus
      case 21: { // ui.set_file
        const entry = find(reader.text());
        const url = reader.text();
        const give = action(entry, "setFile");
        try {
          new URL(url);
        } catch {
          throw new CommandFailure("invalid_url", `\`${url}\` is not a URL`);
        }
        if (hooks.accepts && !hooks.accepts(url, entry.actions.fileKinds ?? "any")) {
          throw new CommandFailure("unsupported_file", `\`${entry.target()}\` takes ${entry.actions.fileKinds}, not \`${url}\``);
        }
        give(url);
        ok();
        break;
      }
      case 25: // window.sync_overlay
        reader.text();
        ok();
        break;
      case 26: // window.screenshot
        if (reader.u8() !== 0) reader.text();
        if (reader.u8() !== 0) reader.text();
        throw new CommandFailure("target_unavailable", "window.screenshot is not supported in the browser runtime");
      default:
        throw new CommandFailure("unknown_command", `unknown session command ${index}`);
    }
  } catch (error) {
    fail(error);
  }
}

// MARK: - Engine host link

/// The WebUI build's channel to its engine host: one WebSocket, opened
/// again after a drop. Waiting requests fail with an unknown outcome when
/// it drops; nothing is sent again by itself.
const link = {
  extensionRequests: new Map(),
  nextExtensionRequest: 0,
  socket: null,
  attempts: 0,
  engineID: null,
  sessionID: null,
  connected: cell(false),
  problem: cell(null),
  firstConnect: null,

  open() {
    const scheme = location.protocol === "https:" ? "wss" : "ws";
    const socket = new WebSocket(`${scheme}://${location.host}/bern`);
    this.socket = socket;
    socket.addEventListener("open", () => {
      this.attempts = 0;
      host.exports.bern_remote_open(host.app);
    });
    socket.addEventListener("message", (event) => {
      const message = JSON.parse(String(event.data));
      if (message.request_id?.startsWith("extension-")) {
        const pending = this.extensionRequests.get(message.request_id);
        if (pending && (message.type === "error" || message.status === "completed")) {
          this.extensionRequests.delete(message.request_id);
          clearTimeout(pending.timer);
          if (message.ok) pending.resolve(message.result);
          else pending.reject(new CommandFailure(message.error?.code ?? "remote_failed", message.error?.message ?? "Remote command failed"));
        }
        return;
      }
      host.remote("bern_remote_receive", String(event.data));
    });
    socket.addEventListener("close", (event) => {
      if (this.socket !== socket) return;
      this.socket = null;
      for (const pending of this.extensionRequests.values()) {
        clearTimeout(pending.timer);
        pending.reject(new Error("Engine connection lost; command outcome is unknown"));
      }
      this.extensionRequests.clear();
      host.remote("bern_remote_closed", event.reason || `code ${event.code}`);
      if (this.problem.peek()?.final) return;
      const delay = Math.min(10000, 500 * 2 ** this.attempts++);
      setTimeout(() => this.open(), delay);
    });
  },

  send(text) {
    if (this.socket?.readyState === WebSocket.OPEN) this.socket.send(text);
  },

  call(command, params = {}) {
    if (!this.connected.peek() || this.socket?.readyState !== WebSocket.OPEN) return Promise.reject(new Error("Engine is disconnected"));
    const request_id = `extension-${++this.nextExtensionRequest}`;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.extensionRequests.delete(request_id);
        reject(new Error("Engine command timed out; outcome is unknown"));
      }, 10000);
      this.extensionRequests.set(request_id, { resolve, reject, timer });
      this.send(JSON.stringify({ type: "command", request_id, engine_id: this.engineID, command, params }));
    });
  },

  status(status) {
    if (status.state === "connected") {
      if (this.engineID && status.engine_id !== this.engineID) {
        // The engine host restarted: this page's session ended with it.
        this.problem.set({ key: "bern.link.restarted", final: true });
        setTimeout(() => location.reload(), 1500);
        return;
      }
      this.engineID = status.engine_id;
      this.sessionID = status.session_id;
      this.problem.set(null);
      this.connected.set(true);
      this.firstConnect?.resolve();
      this.firstConnect = null;
    } else if (status.state === "disconnected") {
      this.connected.set(false);
      if (!this.problem.peek()?.final) this.problem.set({ key: "bern.link.lost" });
    } else if (status.state === "failed") {
      this.connected.set(false);
      this.problem.set({ key: "bern.link.failed", detail: status.message, final: true });
      this.socket?.close();
      this.firstConnect?.reject(new Error(status.message));
      this.firstConnect = null;
    }
  },
};

/// The banner telling the user the engine host is out of reach.
function linkBanner(root) {
  const banner = el("div", { class: "bern-link-banner", role: "status" });
  effect(() => {
    const problem = link.problem.get();
    banner.hidden = !problem;
    if (!problem) return;
    banner.replaceChildren(icon("exclamationmark.triangle", 14), el("span", {}, tr(problem.key)));
    if (problem.detail) banner.append(el("span", { class: "bern-link-detail" }, problem.detail));
  });
  root.prepend(banner);
}

/// Player ids are unique per engine host: qualify those of window
/// declarations by session in the WebUI build.
function sessionPrefix() {
  return link.sessionID ? `${link.sessionID}/` : "";
}

// MARK: - Hooks

/// Parts of the page `features.js` provides: styles, structural motion and
/// the like. It fills these in when it loads, before anything is built.
export const hooks = {
  /// `(node, style, { selected })`: a `style!` override on a control.
  style: null,
  /// `(value)`: CSS color string for a Bern color reference.
  cssColor: null,
  /// `(node, done)`: plays the disappearing transition of `node`, then
  /// calls `done`; false when it has none.
  exit: null,
  /// `(win, seconds)`: keeps `win.idle` from the window's input.
  idle: null,
  /// `(wanted)`: keeps the page in landscape while `wanted()` holds.
  landscape: null,
  /// `(node, property, value, motion)`: a length bound to state.
  length: null,
  /// `(url, kinds)`: whether a file at `url` is one of `kinds`.
  accepts: null,
  /// The stagger clock of the container being built, if any.
  clock: null,
  /// `(step)`: a new stagger clock.
  makeClock: null,
  /// `(clock, body)`: runs `body` with `clock` as the current one.
  withClock: null,
  /// `(spec, run, active)`: registers a keyboard shortcut while scoped.
  shortcut: null,
};

// MARK: - DOM

const SVG = "http://www.w3.org/2000/svg";
let icons = {};
let appIcons = {};

export function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(attrs)) {
    if (value === null || value === undefined || value === false) continue;
    if (name === "class") node.className = value;
    else if (name.startsWith("on")) node.addEventListener(name.slice(2), value);
    else node.setAttribute(name, value === true ? "" : value);
  }
  for (const child of children) if (child) node.append(child);
  return node;
}

let iconSequence = 0;

/// A Lucide icon (or an outlined app `.svg` icon): the shapes inherit
/// Lucide's stroke from the root, and a knocked-out icon's mask gets an id
/// of its own.
export function icon(name, size = 16) {
  const svg = document.createElementNS(SVG, "svg");
  if (appIcons[name]) {
    for (const [attribute, value] of [
      ["viewBox", "0 0 20 20"], ["width", size], ["height", size], ["fill", "currentColor"], ["stroke", "none"],
      ["aria-hidden", "true"], ["class", "bern-icon"],
    ]) svg.setAttribute(attribute, value);
    const path = document.createElementNS(SVG, "path");
    path.setAttribute("d", appIcons[name]);
    svg.append(path);
    return svg;
  }
  for (const [attribute, value] of [
    ["viewBox", "0 0 24 24"], ["width", size], ["height", size], ["fill", "none"], ["stroke", "currentColor"],
    ["stroke-width", "2"], ["stroke-linecap", "round"], ["stroke-linejoin", "round"], ["aria-hidden", "true"],
    ["class", "bern-icon"],
  ]) svg.setAttribute(attribute, value);
  svg.innerHTML = (icons[name] ?? icons.circle ?? "").replaceAll("__ID__", `bern-icon-${++iconSequence}`);
  return svg;
}

/// Keep a text node, attribute or property in step with a getter.
/// `Text(markdown)`: `**strong**`, `*emphasis*` or `_emphasis_`, `` `code` ``,
/// `~~struck~~` and `[links](address)` as elements — never as HTML, so the
/// words add none — links only to web and mail addresses; a backslash takes
/// the next mark literally.
function inlineMarkdown(source) {
  const root = document.createDocumentFragment();
  const parents = [root];
  const marks = [];
  let words = "";
  const top = () => parents[parents.length - 1];
  const flush = () => {
    if (words) top().append(words);
    words = "";
  };
  let at = 0;
  while (at < source.length) {
    const c = source[at];
    const two = source.slice(at, at + 2);
    if (c === "\\" && at + 1 < source.length) {
      words += source[at + 1];
      at += 2;
    } else if (two === "**" || two === "~~" || c === "*" || c === "_") {
      const mark = two === "**" || two === "~~" ? two : c;
      flush();
      if (marks[marks.length - 1] === mark) {
        marks.pop();
        parents.pop();
      } else {
        const node = el(mark === "**" ? "strong" : mark === "~~" ? "s" : "em");
        top().append(node);
        parents.push(node);
        marks.push(mark);
      }
      at += mark.length;
    } else if (c === "`" && source.indexOf(two === "``" ? "``" : "`", at + (two === "``" ? 2 : 1)) >= 0) {
      const fence = two === "``" ? "``" : "`";
      const end = source.indexOf(fence, at + fence.length);
      flush();
      const node = el("code");
      node.textContent = source.slice(at + fence.length, end);
      top().append(node);
      at = end + fence.length;
    } else if (c === "[" && source.indexOf("](", at) >= 0 && source.indexOf(")", source.indexOf("](", at) + 2) >= 0) {
      const middle = source.indexOf("](", at);
      const end = source.indexOf(")", middle + 2);
      const address = source.slice(middle + 2, end);
      flush();
      const node = el("a");
      if (/^(https?:|mailto:)/i.test(address)) {
        node.href = address;
        node.target = "_blank";
        node.rel = "noopener noreferrer";
      }
      node.append(inlineMarkdown(source.slice(at + 1, middle)));
      top().append(node);
      at = end + 1;
    } else {
      words += c;
      at += 1;
    }
  }
  flush();
  return root;
}

export function bindText(node, getter) {
  effect(() => {
    node.textContent = getter();
  });
}

export function bindAttr(node, name, getter) {
  if (name === "title") {
    registerGatedTitle(node);
    effect(() => setGatedTitle(node, getter()));
    return;
  }
  effect(() => {
    const value = getter();
    if (value === null || value === undefined || value === false) node.removeAttribute(name);
    else node.setAttribute(name, value === true ? "" : value);
  });
}

/// Whether elements mounting now play their `appear` transition: true
/// while `When` or `Each` change after their first display, for the
/// elements they mount themselves.
let entering = false;
/// Whether an update after the first display is mounting elements, at any
/// depth: containers that stagger their children play them then.
let updating = false;

export function structural(animated, body) {
  const saved = [entering, updating];
  entering = animated;
  updating = updating || animated;
  try {
    return body();
  } finally {
    [entering, updating] = saved;
  }
}

export function isEntering() {
  return entering;
}

export function isUpdating() {
  return updating;
}

/// Runs `body` with the stagger clock of a container, when there is one.
function withClock(clock, body) {
  return clock && hooks.withClock ? hooks.withClock(clock, body) : body();
}

/// Take `node` off the page, once its disappearing transition has played.
function leave(node) {
  if (node.bernExiting) return;
  if (!(node.nodeType === 1 && hooks.exit?.(node, () => node.remove()))) node.remove();
}

/// A region between two markers whose contents a builder replaces.
class Region {
  constructor(parent) {
    this.start = document.createComment("");
    this.end = document.createComment("");
    parent.append(this.start, this.end);
  }
  clear(immediate = false) {
    const nodes = [];
    for (let node = this.start.nextSibling; node && node !== this.end; node = node.nextSibling) nodes.push(node);
    for (const node of nodes) {
      if (immediate) node.remove();
      else leave(node);
    }
    this.end.parentElement?._bernUpdateLayout?.();
  }
  /// A detached fragment the builder fills, then inserted at once.
  fill(build) {
    const fragment = document.createDocumentFragment();
    build(fragment);
    this.end.before(fragment);
    this.end.parentElement?._bernUpdateLayout?.();
  }
}

// MARK: - Controls

/// Mounted controls by target; external entries operate them through the
/// same closures the user's input runs.
const controls = new Map();
let controlSequence = 0;

export function control(ctx, entry) {
  const token = ++controlSequence;
  const pageActive = scope?.pageActive ?? ctx?.pageActive ?? null;
  const record = { ...entry, window: ctx.win, pageActive };
  controls.set(token, record);
  onCleanup(() => controls.delete(token));
  return record;
}

export function controlEntries() {
  return [...controls.values()].filter((entry) => !entry.pageActive || entry.pageActive.peek());
}

export function target(ctx, id) {
  const base = `${ctx.comp}.${id}`;
  // The key of every repeated row the control is in, outermost first.
  return base + (ctx.keys ?? []).map((key) => `[${key()}]`).join("");
}

export function mark(node, ctx, id) {
  effect(() => node.setAttribute("data-bern-target", target(ctx, id)));
}

// MARK: - Contexts

/// What a component body reads: its window, the window's sessions, the
/// component name for control targets, the row key inside lists, the page
/// whose header shows titles and tools, and the enclosing navigation path.
export function child(ctx, comp) {
  return { ...ctx, comp };
}

export function page() {
  return {
    titles: cell([]), backs: cell([]), appearances: cell([]), toolCount: cell(0),
    tools: el("div", { class: "bern-tools", role: "toolbar" }),
    leadingTools: el("div", { class: "bern-tools bern-tools-leading", role: "toolbar" }),
  };
}

function stackPush(stack, entry) {
  stack.set([...stack.peek(), entry]);
  onCleanup(() => stack.set(stack.peek().filter((item) => item !== entry)));
}

/// A title for the enclosing page; the innermost registered one wins.
export function pageTitle(ctx, getter) {
  if (!ctx.page) return;
  const active = ctx.navActive;
  stackPush(ctx.page.titles, active ? () => (active() ? getter() : null) : getter);
}

/// Toolbar items for the enclosing page header.
export function tools(ctx, build, { placement } = {}) {
  if (!ctx.page) return;
  const holder = el("div", { class: "bern-tool-group" });
  (placement === "leading" ? ctx.page.leadingTools : ctx.page.tools).append(holder);
  const count = ctx.page.toolCount;
  const active = ctx.navActive;
  let counted = false;
  const setShown = (shown) => {
    holder.hidden = !shown;
    if (shown && !counted) {
      counted = true;
      count.set(count.peek() + 1);
    } else if (!shown && counted) {
      counted = false;
      count.set(count.peek() - 1);
    }
  };
  if (active) {
    effect(() => setShown(Boolean(active())));
  } else {
    setShown(true);
  }
  if (ctx.appearance) {
    stackPush(
      ctx.page.appearances,
      active ? () => (active() ? ctx.appearance : null) : ctx.appearance,
    );
  }
  onCleanup(() => {
    holder.remove();
    if (counted) {
      counted = false;
      count.set(count.peek() - 1);
    }
  });
  build(holder, { ...ctx, inToolbar: true });
}

export function pageHeader(ctx, fallback, always) {
  const back = el("button", { class: "bern-icon-button bern-back", type: "button" }, icon("chevron.left", 18));
  bindAttr(back, "aria-label", () => tr("bern.navigation.back"));
  back.addEventListener("click", () => {
    const backs = ctx.page.backs.peek();
    backs[backs.length - 1]?.();
  });
  const title = el("h2", { class: "bern-page-title" });
  const header = el("header", { class: "bern-page-header" }, back, ctx.page.leadingTools, title, ctx.page.tools);
  effect(() => {
    const titles = ctx.page.titles.get();
    let text = null;
    for (let i = titles.length - 1; i >= 0; i--) {
      const value = titles[i]();
      if (value !== null && value !== undefined) { text = value; break; }
    }
    if (text === null) text = fallback ? fallback() : "";
    title.textContent = text;
    const backs = ctx.page.backs.get();
    back.hidden = backs.length === 0;
    const appearances = ctx.page.appearances.get();
    let appearance = null;
    for (let i = appearances.length - 1; i >= 0; i--) {
      const entry = appearances[i];
      const value = typeof entry === "function" ? entry() : entry;
      if (value) { appearance = value; break; }
    }
    header.classList.toggle("bern-appearance-dark", appearance === "dark");
    header.classList.toggle("bern-appearance-light", appearance === "light");
    header.hidden = !always && !text && backs.length === 0 && ctx.page.toolCount.get() === 0;
  });
  return header;
}

// MARK: - Components

function prefersReducedMotion() {
  return matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/// A spring of `period` seconds and `damping` ratio from 0 to 1 as a CSS
/// easing, sampled every 1/60 s until it settles, and how long that takes.
function springEasing(period, damping) {
  const stiffness = (2 * Math.PI / period) ** 2;
  const friction = (4 * Math.PI * damping) / period;
  const step = 1 / 240;
  const points = [0];
  let value = 0, velocity = 0, time = 0;
  for (let tick = 1; tick <= 240 * 3; tick++) {
    velocity += (stiffness * (1 - value) - friction * velocity) * step;
    value += velocity * step;
    time = tick * step;
    if (tick % 4 === 0) points.push(Math.round(value * 10000) / 10000);
    // Settled once it moves less than half a pixel over a few hundred.
    if (time > period / 2 && Math.abs(1 - value) < 0.002 && Math.abs(velocity) < 0.05) break;
  }
  points.push(1);
  return { easing: `linear(${points.join(", ")})`, duration: Math.round(time * 1000) };
}

export const STYLE_CLASS = {
  large_title: "large-title", title: "title", title2: "title2", title3: "title3", headline: "headline",
  subheadline: "subheadline", body: "body", callout: "callout", footnote: "footnote", caption: "caption",
  caption2: "caption2", control: "control-font", code: "code",
};

/// Native ruby leaves base text in the document, with readings hidden from
function wrapStreamingRange(node, start, end) {
  if (end <= start) return;
  const sliceSize = 3;
  const totalNew = end - start;
  const sliceCount = Math.max(1, Math.ceil(totalNew / sliceSize));
  const step = sliceCount > 1 ? Math.min(16, 120 / (sliceCount - 1)) : 0;
  const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT, {
    acceptNode: text => text.parentElement?.closest("rt") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT,
  });
  const nodes = [];
  let current;
  while ((current = walker.nextNode())) nodes.push(current);
  let offset = 0;
  for (const textNode of nodes) {
    const chars = Array.from(textNode.data);
    const nodeStart = offset;
    const nodeEnd = offset + chars.length;
    offset = nodeEnd;
    if (nodeEnd <= start || nodeStart >= end) continue;
    const localStart = Math.max(0, start - nodeStart);
    const localEnd = Math.min(chars.length, end - nodeStart);
    const frag = document.createDocumentFragment();
    if (localStart > 0) frag.append(document.createTextNode(chars.slice(0, localStart).join("")));
    for (let i = localStart; i < localEnd; ) {
      const globalPos = nodeStart + i;
      const sliceIndex = Math.floor((globalPos - start) / sliceSize);
      const nextGlobalBoundary = start + (sliceIndex + 1) * sliceSize;
      const nextLocal = Math.min(localEnd, nextGlobalBoundary - nodeStart);
      const span = document.createElement("span");
      span.className = "bern-stream-chunk";
      span.style.animationDelay = `${Math.round(sliceIndex * step)}ms`;
      span.textContent = chars.slice(i, nextLocal).join("");
      frag.append(span);
      i = nextLocal;
    }
    if (localEnd < chars.length) frag.append(document.createTextNode(chars.slice(localEnd).join("")));
    textNode.replaceWith(frag);
  }
}

/// accessibility and fitted inside their base advance rather than widening it.
export function bindRubyText(node, content, ruby, markdown = false, streaming = undefined) {
  const fit = () => {
    const annotations = node.querySelectorAll("ruby");
    if (!annotations.length) return;
    // Pass 1 (Read): batch read computed font sizes before any style writes.
    const items = [];
    for (const annotation of annotations) {
      const base = annotation.firstElementChild;
      const rt = annotation.lastElementChild;
      if (!base || !rt?.firstElementChild) continue;
      const size = parseFloat(getComputedStyle(annotation).fontSize) * 0.5;
      items.push({ base, rt, ink: rt.firstElementChild, size });
    }
    if (!items.length) return;
    // Pass 1 (Write): apply base 50% ruby size in one batch.
    for (const item of items) item.rt.style.fontSize = `${item.size}px`;
    // Pass 2 (Read): batch measure ink and base widths after a single layout.
    const shrinks = [];
    for (const item of items) {
      const width = item.ink.getBoundingClientRect().width;
      const available = item.base.getBoundingClientRect().width;
      if (width > available && available > 0) {
        shrinks.push([item.rt, `${item.size * available / width}px`]);
      }
    }
    // Pass 2 (Write): apply constrained font sizes in one batch.
    for (const [rt, fontSize] of shrinks) rt.style.fontSize = fontSize;
  };
  const observer = new ResizeObserver(fit);
  observer.observe(node);
  let initialized = false;
  let committedCount = 0;
  let settleTimer = null;
  onCleanup(() => {
    observer.disconnect();
    if (settleTimer !== null) {
      clearTimeout(settleTimer);
      settleTimer = null;
    }
  });
  document.fonts?.ready.then(fit);
  const renderPlain = (value) => {
    node.replaceChildren(markdown ? inlineMarkdown(value) : document.createTextNode(value));
  };
  const countDisplayChars = () => {
    const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT, {
      acceptNode: text => text.parentElement?.closest("rt") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT,
    });
    let total = 0, text;
    while ((text = walker.nextNode())) total += Array.from(text.data).length;
    return total;
  };
  effect(() => {
    const value = String(content?.() ?? "");
    renderPlain(value);
    let ranges;
    try { ranges = JSON.parse(String(readValue(ruby) ?? "[]") || "[]"); } catch { ranges = []; }
    if (!Array.isArray(ranges)) ranges = [];
    const count = Array.from(value).length;
    let end = 0;
    ranges = ranges.filter(range => {
      if (!Array.isArray(range) || range.length !== 3) return false;
      const [a, b, reading] = range;
      if (!Number.isSafeInteger(a) || !Number.isSafeInteger(b) || a < end || a >= b || b > count || typeof reading !== "string" || !reading || /[\r\n]/u.test(reading)) return false;
      end = b;
      return true;
    });
    // Reverse order keeps the earlier text-node offsets stable. Extracting
    // contents preserves inline Markdown's emphasis and link descendants.
    for (let [a, b, reading] of ranges.reverse()) {
      if (markdown) {
        if (/[\uFDD0\uFDD1]/u.test(value)) continue;
        const chars = Array.from(value);
        const marked = chars.slice(0, a).join("") + "\uFDD0" + chars.slice(a, b).join("") + "\uFDD1" + chars.slice(b).join("");
        const plain = inlineMarkdown(marked).textContent;
        const expected = inlineMarkdown(value).textContent;
        if (plain.replace(/[\uFDD0\uFDD1]/gu, "") !== expected) continue;
        a = Array.from(plain.slice(0, plain.indexOf("\uFDD0"))).length;
        b = Array.from(plain.slice(0, plain.indexOf("\uFDD1"))).length - 1;
        if (a >= b) continue;
      }
      const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT, {
        acceptNode: text => text.parentElement.closest("rt") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT,
      });
      let text, offset = 0, start, finish;
      while ((text = walker.nextNode())) {
        const chars = Array.from(text.data);
        if (!start && a < offset + chars.length) start = [text, chars.slice(0, a - offset).join("").length];
        if (b <= offset + chars.length) { finish = [text, chars.slice(0, b - offset).join("").length]; break; }
        offset += chars.length;
      }
      if (!start || !finish) continue;
      const range = document.createRange();
      range.setStart(...start); range.setEnd(...finish);
      if (/[\r\n]/u.test(range.toString())) continue;
      const annotation = document.createElement("ruby");
      annotation.style.rubyAlign = "center";
      annotation.style.rubyPosition = "over";
      const base = document.createElement("span");
      base.append(range.extractContents());
      const rt = document.createElement("rt");
      rt.setAttribute("aria-hidden", "true");
      rt.style.fontSize = "0px";
      rt.style.lineHeight = "1";
      const ink = document.createElement("span");
      ink.style.whiteSpace = "nowrap";
      ink.textContent = reading;
      rt.append(ink); annotation.append(base, rt); range.insertNode(annotation);
    }
    if (streaming !== undefined) {
      const isStreaming = Boolean(readValue(streaming));
      const reduced = prefersReducedMotion() || Boolean(hooks.reduced?.());
      const newCount = countDisplayChars();
      if (!initialized) {
        initialized = true;
        committedCount = newCount;
        if (isStreaming && !reduced && newCount > 0) {
          wrapStreamingRange(node, 0, newCount);
          if (settleTimer !== null) clearTimeout(settleTimer);
          settleTimer = setTimeout(() => {
            settleTimer = null;
            for (const span of Array.from(node.querySelectorAll("span.bern-stream-chunk"))) {
              span.replaceWith(document.createTextNode(span.textContent ?? ""));
            }
          }, 420);
        }
      } else if (newCount < committedCount) {
        committedCount = newCount;
        if (settleTimer !== null) {
          clearTimeout(settleTimer);
          settleTimer = null;
        }
      } else if (newCount > committedCount) {
        const prev = committedCount;
        committedCount = newCount;
        if (!reduced && (isStreaming || settleTimer !== null)) {
          wrapStreamingRange(node, prev, newCount);
          if (settleTimer !== null) clearTimeout(settleTimer);
          settleTimer = setTimeout(() => {
            settleTimer = null;
            for (const span of Array.from(node.querySelectorAll("span.bern-stream-chunk"))) {
              span.replaceWith(document.createTextNode(span.textContent ?? ""));
            }
          }, 420);
        }
      }
    }
    requestAnimationFrame(fit);
  });
}

export function Text(p, ctx, { content, ruby, style, emphasis, color, fontSize, lines, lineHeight, markdown, bold, animate, selectable, streaming, effect: textEffect, fontFamily, align }) {
  const alignClass = align === "leading" || align === "center" || align === "trailing"
    ? ` bern-text-align-${align}`
    : "";
  const node = el("p", { class: `bern-text bern-${STYLE_CLASS[style] ?? "body"} bern-emphasis-${emphasis ?? "primary"}${selectable ? " bern-selectable" : ""}${alignClass}` });
  textColor(node, color);
  bindRubyText(node, content, ruby, markdown, streaming);
  // With `animate`, a bound size springs and the weight eases to bold.
  if (animate && hooks.length) hooks.length(node, "fontSize", fontSize, animate);
  else length(node, "fontSize", fontSize);
  if (bold !== undefined) {
    if (animate) node.style.transition = `font-weight ${Array.isArray(animate) ? animate[0] : 0.3}s ease`;
    effect(() => node.classList.toggle("bern-bold", Boolean(readValue(bold))));
  }
  if (textEffect !== undefined) {
    effect(() => {
      const value = String(readValue(textEffect) ?? "").toLowerCase();
      node.classList.toggle("bern-text-effect-shadow", value === "shadow");
      node.classList.toggle("bern-text-effect-outline", value === "outline");
    });
  }
  if (fontFamily !== undefined) {
    const fallback = style === "code"
      ? 'ui-monospace, SFMono-Regular, Menlo, Consolas, "Liberation Mono", monospace'
      : "var(--bern-font-family, var(--bern-font))";
    effect(() => {
      const raw = String(readValue(fontFamily) ?? "").trim().replace(/[\r\n\0]/g, "");
      if (!raw) {
        node.style.removeProperty("font-family");
        return;
      }
      const lower = raw.toLowerCase();
      const generic = lower === "serif" || lower === "sans-serif" || lower === "monospace"
        || lower === "cursive" || lower === "fantasy" || lower === "system-ui"
        || lower === "ui-serif" || lower === "ui-sans-serif" || lower === "ui-monospace"
        || lower === "ui-rounded";
      const family = generic ? lower : `"${raw.replace(/\\/g, "\\\\").replace(/"/g, '\\"')}"`;
      node.style.fontFamily = `${family}, ${fallback}`;
    });
  }
  length(node, "lineHeight", lineHeight);
  if (lines !== undefined) {
    effect(() => {
      const n = Number(readValue(lines));
      if (Number.isFinite(n) && n > 0) {
        node.classList.add("bern-text-clamp");
        node.style.setProperty("--bern-text-lines", String(Math.max(1, Math.trunc(n))));
      } else {
        node.classList.remove("bern-text-clamp");
        node.style.removeProperty("--bern-text-lines");
      }
    });
  }
  p.append(node);
}

/// `Text(color:)`: the accent or a status color, following the theme.
export function textColor(node, color) {
  if (color) node.style.color = `var(--bern-${color.replace(/[._]/g, "-")})`;
}

export function Label(p, ctx, { title, icon: name, style, color, fontSize, display }) {
  const text = el("span");
  bindText(text, title);
  const node = el("span", { class: `bern-label bern-${STYLE_CLASS[style] ?? "body"}${display === "icon" ? " bern-label-icon-only" : ""}${color ? " bern-label-colored" : ""}` }, icon(name), display === "icon" ? null : text);
  textColor(node, color);
  length(node, "fontSize", fontSize);
  if (display === "icon") {
    node.setAttribute("role", "img");
    bindAttr(node, "aria-label", title);
  }
  p.append(node);
}

function enabledOf(enabled) {
  return enabled ?? (() => true);
}

/// `default_focus`: the focus starts on `node` once it is on the page,
/// unless something there has it.
export function startFocus(node) {
  requestAnimationFrame(() => {
    const active = document.activeElement;
    if (!node.isConnected || (active && active !== document.body)) return;
    node.focus({ preventScroll: true });
  });
}

/// `auto_focus`: focuses an input control once when it mounts, even if
/// another control currently holds focus.
export function autoFocus(node) {
  requestAnimationFrame(() => {
    if (!node.isConnected) return;
    node.focus({ preventScroll: true });
  });
}

export function Button(p, ctx, { id, label, icon: name, role, prominence, cursor, enabled, repeat, repeatDelay, repeatInterval, style, setFile, fileKinds, shape, height, fill, defaultFocus, menu, doubleTap }, action) {
  const kind = prominence ?? "standard";
  const text = el("span");
  bindText(text, label);
  const node = el(
    "button",
    { class: `bern-button bern-button-${kind}${role === "destructive" ? " bern-destructive" : ""}${fill ? " bern-button-fill" : ""}${cursor === "pointer" || cursor === "default" ? ` bern-cursor-${cursor}` : ""}`, type: "button" },
    name ? icon(name, 14) : null,
    text,
  );
  const isEnabled = enabledOf(enabled);
  effect(() => {
    node.disabled = !isEnabled();
  });
  mark(node, ctx, id);
  const repeatConfig = repeat ? { enabled: repeat, delay: repeatDelay, interval: repeatInterval } : null;
  buttonActivation(node, action, doubleTap, isEnabled, repeatConfig);
  control(ctx, {
    target: () => target(ctx, id), role: "button", label, enabled: isEnabled,
    actions: { activate: action, ...(setFile ? { setFile, fileKinds } : {}) },
  });
  if (style) hooks.style?.(node, style, {});
  controlShape(node, shape, height);
  contextMenu(node, ctx, label, menu);
  p.append(ctx.inGroup && !ctx.inToolbar ? el("div", { class: "bern-row bern-row-button" }, node) : node);
  if (defaultFocus) startFocus(node);
}

/// Keep native keyboard/assistive activation immediate, while pointer taps
/// wait for a possible double. The DOM cannot read the OS timeout, so the
/// browser backend owns a fixed gesture window, independent of dblclick.
export const DOUBLE_TAP_WINDOW_MS = 500;
export const DEFAULT_REPEAT_DELAY_MS = 350;
export const DEFAULT_REPEAT_INTERVAL_MS = 100;
export function buttonActivation(node, action, doubleTap, enabled = () => !node.disabled, repeat = null) {
  let pointer = null;
  let cancelled = false;
  let pending = null;
  let firstPosition = null;
  let delayTimer = null;
  let intervalTimer = null;
  let repeated = false;
  const repeatGetter = repeat ? (typeof repeat === "function" ? repeat : repeat.enabled) : null;
  const isRepeat = repeatGetter ? () => Boolean(repeatGetter()) : null;
  const delayMs = repeat && typeof repeat === "object" && Number.isFinite(repeat.delay) && repeat.delay > 0
    ? repeat.delay * 1000
    : DEFAULT_REPEAT_DELAY_MS;
  const intervalMs = repeat && typeof repeat === "object" && Number.isFinite(repeat.interval) && repeat.interval > 0
    ? repeat.interval * 1000
    : DEFAULT_REPEAT_INTERVAL_MS;
  const clear = () => { clearTimeout(pending); pending = null; firstPosition = null; };
  const stopRepeat = () => {
    if (delayTimer !== null) { clearTimeout(delayTimer); delayTimer = null; }
    if (intervalTimer !== null) { clearTimeout(intervalTimer); intervalTimer = null; }
    if (pointer) pointer.repeatingPress = false;
  };
  const detach = () => {
    document.removeEventListener("pointermove", move, true);
    document.removeEventListener("pointerup", up, true);
    document.removeEventListener("pointercancel", cancel, true);
    pointer = null;
  };
  const outsideBounds = (event) => {
    const rect = node.getBoundingClientRect?.();
    if (!rect || rect.width <= 0 || rect.height <= 0) return false;
    const right = rect.right ?? (rect.left + rect.width);
    const bottom = rect.bottom ?? (rect.top + rect.height);
    return event.clientX < rect.left || event.clientX > right || event.clientY < rect.top || event.clientY > bottom;
  };
  const scheduleNextRepeat = () => {
    intervalTimer = setTimeout(() => {
      intervalTimer = null;
      if (!pointer?.repeatingPress || cancelled || !enabled() || !isRepeat?.() || !node.isConnected) {
        stopRepeat();
        return;
      }
      action?.();
      if (pointer?.repeatingPress && !cancelled && enabled() && isRepeat?.() && node.isConnected) {
        scheduleNextRepeat();
      }
    }, intervalMs);
  };
  const move = (event) => {
    if (!pointer || event.pointerId !== pointer.id) return;
    if (Math.hypot(event.clientX - pointer.x, event.clientY - pointer.y) > 10) {
      cancelled = true;
      clear();
      stopRepeat();
      return;
    }
    if (pointer.repeatingPress && outsideBounds(event)) {
      stopRepeat();
    }
  };
  const up = (event) => {
    if (event.pointerId !== pointer?.id) return;
    move(event);
    stopRepeat();
    detach();
  };
  const cancel = (event) => {
    if (event.pointerId !== pointer?.id) return;
    cancelled = true;
    clear();
    stopRepeat();
    detach();
  };
  node.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || node.disabled || !enabled()) return;
    if (pointer || event.isPrimary === false) {
      cancelled = true;
      clear();
      stopRepeat();
      detach();
      return;
    }
    detach();
    stopRepeat();
    cancelled = false;
    repeated = false;
    pointer = {
      id: event.pointerId,
      type: event.pointerType || "",
      x: event.clientX,
      y: event.clientY,
      repeatingPress: false,
    };
    document.addEventListener("pointermove", move, true);
    document.addEventListener("pointerup", up, true);
    document.addEventListener("pointercancel", cancel, true);
    if (isRepeat && isRepeat() && enabled() && node.isConnected) {
      pointer.repeatingPress = true;
      delayTimer = setTimeout(() => {
        delayTimer = null;
        if (!pointer?.repeatingPress || cancelled || !enabled() || !isRepeat() || !node.isConnected) {
          stopRepeat();
          return;
        }
        repeated = true;
        action?.();
        if (pointer?.repeatingPress && !cancelled && enabled() && isRepeat() && node.isConnected) {
          scheduleNextRepeat();
        }
      }, delayMs);
    }
  }, true);
  node.addEventListener("click", (event) => {
    if (!enabled() || event.defaultPrevented) { clear(); repeated = false; return; }
    if (event.detail === 0) { clear(); repeated = false; action?.(); return; }
    if (repeated) {
      repeated = false;
      event.preventDefault();
      event.stopImmediatePropagation();
      return;
    }
    if (cancelled) { event.preventDefault(); event.stopImmediatePropagation(); return; }
    if (!doubleTap) { action?.(); return; }
    if (pending !== null && Math.hypot(event.clientX - firstPosition.x, event.clientY - firstPosition.y) <= 20) {
      clear();
      doubleTap();
    } else {
      if (pending !== null) { clear(); action?.(); if (!node.isConnected) return; }
      firstPosition = { x: event.clientX, y: event.clientY };
      pending = setTimeout(() => {
        pending = null;
        firstPosition = null;
        if (enabled() && node.isConnected) action?.();
      }, DOUBLE_TAP_WINDOW_MS);
    }
  });
  const abort = () => { cancelled = true; clear(); stopRepeat(); detach(); };
  const onContextMenu = (event) => {
    if (isRepeat && (pointer?.repeatingPress || (repeated && isRepeat()))) {
      event.preventDefault();
      if (
        pointer?.repeatingPress &&
        (pointer.type === "touch" || event.pointerType === "touch" || event.button !== 2)
      ) {
        return;
      }
    }
    abort();
  };
  node.addEventListener("contextmenu", onContextMenu);
  globalThis.addEventListener("blur", abort);
  const hidden = () => { if (document.hidden) abort(); };
  document.addEventListener("visibilitychange", hidden);
  effect(() => { if (!enabled()) abort(); });
  if (isRepeat) {
    effect(() => {
      const active = isRepeat();
      node.classList.toggle("bern-repeat-button", active);
      if (!active) stopRepeat();
    });
  }
  onCleanup(() => {
    abort();
    if (isRepeat) node.classList.remove("bern-repeat-button");
    globalThis.removeEventListener("blur", abort);
    document.removeEventListener("visibilitychange", hidden);
  });
}

/// Long touches that started the menu of an element, which the elements
/// around it then leave.
const heldForMenu = new WeakSet();

/// An element's `ContextMenu`: a secondary click, a long touch, or the
/// menu key or Shift+F10 opens `items` where it happened, and the press
/// that opened it does not also press the element. Each item is a control
/// of its own, reached while the menu is closed. A menu of an element
/// inside opens instead of this one.
export function contextMenu(node, ctx, label, items) {
  if (!items?.length) return;
  for (const item of items) {
    if (!item) continue;
    const isEnabled = enabledOf(item.enabled);
    control(ctx, {
      target: () => target(ctx, item.id), role: "button", label: item.label, enabled: isEnabled,
      actions: {
        activate: item.action,
        ...(item.checked ? { value: () => (item.checked() ? "checked" : "unchecked") } : {}),
        ...(item.setFile ? { setFile: item.setFile, fileKinds: item.fileKinds } : {}),
      },
    });
  }
  const list = el("div", { class: "bern-menu", role: "menu", popover: "auto" });
  bindAttr(list, "aria-label", label);
  let menuOwner = null;
  let buttons = [];
  const mountItems = () => {
    if (menuOwner) return;
    menuOwner = new Scope(null);
    buttons = [];
    untrack(() => within(menuOwner, () => {
      const fragment = document.createDocumentFragment();
      for (const item of items) {
        if (!item) {
          fragment.append(el("div", { class: "bern-menu-separator", role: "separator" }));
          continue;
        }
        const itemText = el("span", { class: "bern-menu-text" });
        bindText(itemText, item.label);
        const check = item.checked ? icon("checkmark", 16) : null;
        if (check) check.classList.add("bern-menu-check");
        const button = el("button", {
          class: `bern-menu-item${item.role === "destructive" ? " bern-destructive" : ""}`, type: "button",
          role: item.checked ? "menuitemcheckbox" : "menuitem", tabindex: "-1",
        }, item.icon ? icon(item.icon, 16) : null, itemText, check);
        const isEnabled = enabledOf(item.enabled);
        effect(() => {
          button.disabled = !isEnabled();
          if (item.checked) button.setAttribute("aria-checked", item.checked() ? "true" : "false");
        });
        mark(button, ctx, item.id);
        button.addEventListener("click", () => {
          list.hidePopover();
          node.focus();
          item.action();
        });
        button.addEventListener("pointermove", () => {
          if (!button.disabled && document.activeElement !== button) button.focus();
        });
        fragment.append(button);
        buttons.push(button);
      }
      list.append(fragment);
    }));
  };
  const unmountItems = () => {
    menuOwner?.dispose();
    menuOwner = null;
    buttons = [];
    list.replaceChildren();
  };
  list.addEventListener("beforetoggle", (event) => {
    if (event.newState !== "open") unmountItems();
  });
  const openAt = (x, y) => {
    mountItems();
    list.style.left = `${x}px`;
    list.style.top = `${y}px`;
    list.showPopover();
    const rect = list.getBoundingClientRect();
    if (rect.right > innerWidth) list.style.left = `${Math.max(8, innerWidth - rect.width - 8)}px`;
    if (rect.bottom > innerHeight) list.style.top = `${Math.max(8, innerHeight - rect.height - 8)}px`;
    buttons.find((button) => !button.disabled)?.focus();
  };
  let timer = null;
  let start = null;
  let held = false;
  const cancel = () => {
    if (timer) clearTimeout(timer);
    timer = null;
  };
  node.addEventListener("contextmenu", (event) => {
    if (event.defaultPrevented) return;
    event.preventDefault();
    cancel();
    openAt(event.clientX, event.clientY);
  });
  node.addEventListener("pointerdown", (event) => {
    if (event.pointerType !== "touch" || heldForMenu.has(event)) return;
    heldForMenu.add(event);
    start = [event.clientX, event.clientY];
    timer = setTimeout(() => {
      timer = null;
      held = true;
      openAt(start[0], start[1]);
    }, 500);
  });
  node.addEventListener("pointermove", (event) => {
    if (timer && start && Math.hypot(event.clientX - start[0], event.clientY - start[1]) > 10) cancel();
  });
  node.addEventListener("pointerup", cancel);
  node.addEventListener("pointercancel", cancel);
  node.addEventListener("click", (event) => {
    if (!held) return;
    held = false;
    event.preventDefault();
    event.stopImmediatePropagation();
  }, true);
  node.addEventListener("keydown", (event) => {
    if (event.defaultPrevented) return;
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      event.preventDefault();
      const rect = node.getBoundingClientRect();
      openAt(rect.left + rect.width / 2, rect.top + rect.height / 2);
    }
  });
  list.addEventListener("keydown", (event) => {
    const available = buttons.filter((button) => !button.disabled);
    const at = available.indexOf(document.activeElement);
    const move = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: available.length - 1 }[event.key];
    if (move !== undefined && available.length) {
      event.preventDefault();
      available[(move + available.length) % available.length].focus();
    } else if (event.key === "Escape") {
      event.preventDefault();
      list.hidePopover();
      node.focus();
    }
  });
  document.body.append(list);
  onCleanup(() => {
    cancel();
    if (list.isConnected && list.matches(":popover-open")) list.hidePopover();
    unmountItems();
    list.remove();
  });
}

export function IconButton(p, ctx, { id, icon: name, label, enabled, repeat, repeatDelay, repeatInterval, style, setFile, fileKinds, fontSize, prominence, color, diameter, defaultFocus, iconProgress, badgeIcon, badgeVisible }, action) {
  const node = el("button", { class: `bern-icon-button${prominence === "prominent" ? " bern-icon-button-prominent" : prominence === "plain" ? " bern-icon-button-plain" : ""}`, type: "button" }, icon(name, fontSize ?? 16));
  if (color) node.style.setProperty("--bern-icon-color", `var(--bern-${color.replace(/[._]/g, "-")})`);
  if (fontSize != null) { node.firstElementChild.style.width = `${fontSize}px`; node.firstElementChild.style.height = `${fontSize}px`; }
  if (iconProgress != null || badgeIcon != null) {
    const base = node.firstElementChild;
    const glyph = el("span", { class: "bern-icon-glyph", "aria-hidden": "true" });
    Object.assign(glyph.style, { width: `${fontSize ?? 16}px`, height: `${fontSize ?? 16}px` });
    glyph.append(base);
    if (iconProgress != null) {
      const fill = icon(name, fontSize ?? 16);
      fill.classList.add("bern-icon-fill");
      glyph.append(fill);
      effect(() => {
        const value = Number(typeof iconProgress === "function" ? iconProgress() : iconProgress);
        const fraction = Number.isFinite(value) ? Math.max(0, Math.min(1, value)) : 0;
        fill.style.clipPath = `inset(0 0 ${(1 - fraction) * 100}% 0)`;
      });
    }
    if (badgeIcon != null) {
      const badge = el("span", { class: "bern-icon-badge" }, icon(badgeIcon));
      glyph.append(badge);
      effect(() => { badge.hidden = badgeVisible != null && !(typeof badgeVisible === "function" ? badgeVisible() : badgeVisible); });
    }
    node.append(glyph);
  }
  // A round button of an exact diameter.
  if (diameter != null) { Object.assign(node.style, { width: `${diameter}px`, height: `${diameter}px`, minWidth: `${diameter}px`, borderRadius: "50%", padding: "0" }); }
  bindAttr(node, "aria-label", label);
  bindAttr(node, "title", label);
  const isEnabled = enabledOf(enabled);
  effect(() => {
    node.disabled = !isEnabled();
  });
  mark(node, ctx, id);
  const repeatConfig = repeat ? { enabled: repeat, delay: repeatDelay, interval: repeatInterval } : null;
  buttonActivation(node, action, undefined, isEnabled, repeatConfig);
  control(ctx, {
    target: () => target(ctx, id), role: "button", label, enabled: isEnabled,
    actions: { activate: action, ...(setFile ? { setFile, fileKinds } : {}) },
  });
  if (style) hooks.style?.(node, style, {});
  p.append(node);
  if (defaultFocus) startFocus(node);
}

let fieldSequence = 0;

/// A form row: the label, then `display`, whose focusable part `input`
/// the label names.
export function labelled(display, label, stacked, input = display) {
  const id = `bern-field-${++fieldSequence}`;
  input.id = id;
  const caption = el("label", { class: "bern-row-label", for: id });
  bindText(caption, label);
  return el("div", { class: `bern-row${stacked ? " bern-row-stacked" : ""}` }, caption, display);
}

/// Text editing: input events update the draft except during input method
/// composition, which writes once when it ends.
/// Text editing of `field`. With `held`, the field shows engine state:
/// what the user types stays while the field has the focus, and the
/// engine's text shows again when it leaves.
function editable(input, field, held = false) {
  let composing = false;
  input.addEventListener("compositionstart", () => {
    composing = true;
  });
  input.addEventListener("compositionend", () => {
    composing = false;
    field.set(input.value);
  });
  input.addEventListener("input", () => {
    if (!composing) field.set(input.value);
  });
  effect(() => {
    const value = field.get();
    if (held && document.activeElement === input) return;
    if (!composing && input.value !== value) input.value = value;
  });
  if (held) {
    input.addEventListener("blur", () => {
      const value = field.peek();
      if (input.value !== value) input.value = value;
    });
  }
}

export function TextInput(p, ctx, { id, label, field, prompt, kind, labelHidden, controlled, autoFocus: autoFocusFlag }, submit) {
  const input = kind === "multiline"
    ? el("textarea", { class: "bern-field", rows: 3 })
    : el("input", { class: "bern-field", type: kind === "secure" ? "password" : "text", autocomplete: "off" });
  if (prompt) bindAttr(input, "placeholder", prompt);
  editable(input, field, Boolean(controlled));
  if (submit && kind !== "multiline") {
    input.addEventListener("keydown", (event) => {
      if (event.key === "Enter" && !event.isComposing) submit();
    });
  }
  mark(input, ctx, id);
  control(ctx, {
    target: () => target(ctx, id), role: "text_input", label,
    actions: { edit: (value) => field.set(value), submit, value: kind === "secure" ? null : () => field.peek(), focus: () => input.focus() },
  });
  if (labelHidden) { bindAttr(input, "aria-label", label); p.append(input); }
  else p.append(labelled(input, label, true));
  if (autoFocusFlag) autoFocus(input);
}

export function Search(p, ctx, { id, field, prompt, width, height, fontSize, suggest, autoFocus: autoFocusFlag }, submit, results) {
  const input = el("input", { class: "bern-search-input", type: "search", autocomplete: "off" });
  if (prompt) {
    bindAttr(input, "placeholder", prompt);
    bindAttr(input, "aria-label", prompt);
  }
  editable(input, field);
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && !event.isComposing) submit?.();
    if (event.key === "Escape" && field.peek() !== "") {
      event.preventDefault();
      field.set("");
    }
  });
  const clear = el("button", { class: "bern-search-clear", type: "button", tabindex: "-1" }, icon("xmark.circle.fill", 14));
  bindAttr(clear, "aria-label", () => tr("bern.search.clear"));
  clear.addEventListener("click", () => {
    field.set("");
    input.focus();
  });
  effect(() => {
    clear.hidden = field.get() === "";
  });
  mark(input, ctx, id);
  control(ctx, {
    target: () => target(ctx, id), role: "search", label: prompt ?? (() => ""),
    actions: { edit: (value) => field.set(value), submit, value: () => field.peek(), focus: () => input.focus() },
  });
  // The box always keeps its own height. In a page it keeps its width when
  // it has one and is otherwise as wide as its column and takes the room
  // left in a row, as the native fields are; in a toolbar it keeps the
  // toolbar's width. Flexible results in its popover change neither.
  const box = el("div", { class: "bern-search bern-sized-height" }, icon("magnifyingglass", 14), input, clear);
  if (width !== undefined) {
    box.style.width = `${width}px`;
    box.classList.add("bern-sized-width");
  } else if (!ctx.inToolbar) {
    box.classList.add("bern-fill-width");
  }
  if (height !== undefined) box.style.height = `${height}px`;
  if (fontSize !== undefined) input.style.fontSize = `${fontSize}px`;
  if (results) searchResults(box, input, field, ctx, results, suggest);
  p.append(box);
  if (autoFocusFlag) autoFocus(input);
}

/// Results of a search field in a popover below it, shown while the field
/// has focus and text; choosing a result moves focus into the panel, which
/// keeps it open until focus leaves both.
function searchResults(box, input, field, ctx, results, suggest) {
  const panel = el("div", { class: "bern-search-results", popover: "manual", role: "region" });
  results(panel, ctx);
  box.append(panel);
  const open = cell(false);
  // Choosing a result closes the list.
  panel.addEventListener("click", (event) => {
    if (event.target.closest("button, [role=button]")) open.set(false);
  });
  const inside = () => box.contains(document.activeElement);
  // With `suggest` the results show on focus, before anything is typed.
  const update = () => open.set(inside() && (suggest || field.peek() !== ""));
  input.addEventListener("focus", update);
  input.addEventListener("input", update);
  box.addEventListener("focusout", () => setTimeout(update, 120));
  input.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && open.peek()) {
      event.preventDefault();
      open.set(false);
    }
  });
  effect(() => {
    field.get();
    untrack(update);
  });
  effect(() => {
    const show = open.get();
    if (show && !panel.matches(":popover-open")) {
      placePopover(panel, box);
      // At least 280 wide, and within the window.
      const rect = box.getBoundingClientRect();
      const width = Math.min(Math.max(rect.width, 280), innerWidth - 16);
      panel.style.minWidth = `${width}px`;
      panel.style.left = `${Math.max(8, Math.min(rect.left, innerWidth - width - 8))}px`;
      panel.showPopover();
    } else if (!show && panel.matches(":popover-open")) {
      panel.hidePopover();
    }
  });
  onCleanup(() => {
    if (panel.matches(":popover-open")) panel.hidePopover();
  });
}

/// The search trigger and its keyboard-navigable, window-scoped palette.
/// Results own their effects only while the palette is visible.
export function SearchPalette(p, ctx, { id, field, prompt, panelPrompt, width, height, shortcut, iconOnly }, submit, results) {
  let trigger;
  if (iconOnly) {
    trigger = el("button", { class: "bern-icon-button", type: "button", "aria-haspopup": "dialog", "aria-expanded": "false" }, icon("magnifyingglass", 16));
    if (prompt) {
      bindAttr(trigger, "aria-label", prompt);
      bindAttr(trigger, "title", prompt);
    }
  } else {
    const caption = el("span", { class: "bern-search-palette-prompt" });
    bindText(caption, prompt ?? (() => ""));
    trigger = el("button", { class: "bern-search-palette-trigger", type: "button", "aria-haspopup": "dialog", "aria-expanded": "false" }, icon("magnifyingglass", 16), caption);
    if (shortcut) {
      const key = el("kbd", { class: "bern-search-palette-key", "aria-hidden": "true" });
      bindText(key, () => shortcutText(typeof shortcut === "function" ? shortcut() : shortcut));
      trigger.append(key);
    }
  }
  const dialog = el("dialog", { class: "bern-search-palette" });
  const input = el("input", { class: "bern-search-palette-input", type: "search", autocomplete: "off", "aria-autocomplete": "list" });
  if (panelPrompt ?? prompt) {
    bindAttr(input, "placeholder", panelPrompt ?? prompt);
    bindAttr(input, "aria-label", panelPrompt ?? prompt);
    bindAttr(dialog, "aria-label", panelPrompt ?? prompt);
  }
  editable(input, field);
  const closeButton = el("button", { class: "bern-icon-button", type: "button" }, icon("xmark", 16));
  bindAttr(closeButton, "aria-label", () => tr("bern.window.close"));
  const list = el("div", { class: "bern-search-palette-results", id: `bern-search-results-${++fieldSequence}` });
  input.setAttribute("aria-controls", list.id);
  dialog.append(el("div", { class: "bern-search-palette-header" }, icon("magnifyingglass", 18), input, closeButton), list);
  length(dialog, "width", width ?? 640);
  length(dialog, "height", height ?? 480);
  let owner = null;
  let active = null;
  let restoreFocus = null;
  const entries = () => [...list.querySelectorAll('[data-bern-search-navigation="true"]')];
  const select = (node) => {
    active?.classList.remove("bern-search-item-active");
    active = node;
    if (node) {
      node.classList.add("bern-search-item-active");
      input.setAttribute("aria-activedescendant", node.id);
      node.scrollIntoView({ block: "nearest" });
    } else input.removeAttribute("aria-activedescendant");
  };
  const refresh = () => {
    const available = entries();
    if (!available.includes(active)) select(available[0] ?? null);
  };
  const mutations = new MutationObserver(refresh);
  const release = () => {
    mutations.disconnect();
    owner?.dispose();
    owner = null;
    list.replaceChildren();
    active = null;
    input.removeAttribute("aria-activedescendant");
    trigger.setAttribute("aria-expanded", "false");
  };
  // The palette grows out of its field and goes back into it, on the
  // hero spring, the field hidden meanwhile; the page dims under it.
  let growth = null;
  const grow = (opening) => {
    growth?.cancel();
    growth = null;
    const from = trigger.getBoundingClientRect();
    const to = dialog.getBoundingClientRect();
    if (prefersReducedMotion() || !from.width || !to.width) return null;
    const radius = parseFloat(getComputedStyle(dialog).borderTopLeftRadius) || 0;
    const fieldRadius = parseFloat(getComputedStyle(trigger).borderTopLeftRadius) || 0;
    const folded = {
      transform: `translate(${from.left - to.left}px, ${from.top - to.top}px)`,
      clipPath: `inset(0 ${Math.max(0, to.width - from.width)}px ${Math.max(0, to.height - from.height)}px 0 round ${fieldRadius}px)`,
    };
    const open = { transform: "translate(0, 0)", clipPath: `inset(0 0 0 0 round ${radius}px)` };
    const { easing, duration } = springEasing(0.48, 0.86);
    growth = dialog.animate(opening ? [folded, open] : [open, folded], { duration, easing, fill: "both" });
    return growth;
  };
  const close = () => {
    if (!dialog.open) return;
    const finish = () => {
      growth?.cancel();
      growth = null;
      trigger.style.visibility = "";
      if (!dialog.open) return;
      dialog.close();
      release();
      if (restoreFocus?.isConnected) restoreFocus.focus();
    };
    dialog.classList.add("bern-search-palette-closing");
    const shrinking = grow(false);
    if (!shrinking) {
      dialog.classList.remove("bern-search-palette-closing");
      finish();
      return;
    }
    shrinking.finished.then(() => {
      dialog.classList.remove("bern-search-palette-closing");
      finish();
    }, () => {});
  };
  const open = () => {
    if (dialog.open || !dialog.isConnected) return;
    restoreFocus = document.activeElement;
    field.set("");
    owner = new Scope(null);
    within(owner, () => results?.(list, { ...ctx, inToolbar: false, inGroup: false, searchPalette: { close } }));
    dialog.showModal();
    trigger.setAttribute("aria-expanded", "true");
    mutations.observe(list, { childList: true, subtree: true });
    refresh();
    if (grow(true)) trigger.style.visibility = "hidden";
    input.focus();
  };
  trigger.addEventListener("click", open);
  closeButton.addEventListener("click", close);
  dialog.addEventListener("cancel", (event) => { event.preventDefault(); close(); });
  dialog.addEventListener("click", (event) => {
    if (event.target !== dialog) return;
    const rect = dialog.getBoundingClientRect();
    if (event.clientX < rect.left || event.clientX > rect.right || event.clientY < rect.top || event.clientY > rect.bottom) close();
  });
  dialog.addEventListener("keydown", (event) => {
    // Other window managers must not also close the window below a palette.
    if (event.key === "Escape" && !event.isComposing) { event.preventDefault(); close(); }
  });
  const activate = () => {
    refresh();
    if (active) active.click();
    else submit?.();
  };
  input.addEventListener("keydown", (event) => {
    if (event.isComposing) return;
    const available = entries();
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (!available.length) return;
      const at = available.indexOf(active);
      const next = Math.min(available.length - 1, Math.max(0, at + (event.key === "ArrowDown" ? 1 : -1)));
      select(available[next]);
    } else if (event.key === "Enter") {
      event.preventDefault();
      activate();
    }
  });
  list.addEventListener("pointermove", (event) => {
    const item = event.target.closest('[data-bern-search-navigation="true"]');
    if (item && active !== item) select(item);
  });
  mark(trigger, ctx, id);
  control(ctx, {
    target: () => target(ctx, id), role: "search", label: prompt ?? (() => ""),
    actions: { activate: open, edit: (value) => field.set(value), submit: activate, value: () => field.peek(), focus: open },
  });
  onCleanup(() => {
    close();
    release();
    dialog.remove();
  });
  p.append(trigger, dialog);
}

export function SearchItem(p, ctx, { id, label, icon: name, detail, hint, navigation, setFile, fileKinds }, action, children) {
  const node = el("button", { class: "bern-search-item", type: "button", id: `bern-search-item-${++fieldSequence}` });
  bindAttr(node, "aria-label", label);
  effect(() => {
    const navigable = navigation === undefined || Boolean(readValue(navigation));
    node.dataset.bernSearchNavigation = String(navigable);
    node.classList.toggle("bern-search-item-card", !navigable);
  });
  if (children) children(node, { ...ctx, inGroup: false });
  else {
    if (name) node.append(el("span", { class: "bern-search-item-icon" }, icon(name, 16)));
    const title = el("span", { class: "bern-search-item-title" });
    bindText(title, label);
    node.append(title);
    if (detail) {
      const caption = el("span", { class: "bern-search-item-detail" });
      bindText(caption, detail);
      node.append(caption);
    }
    if (hint) {
      const shortcut = el("span", { class: "bern-search-item-hint" });
      bindText(shortcut, hint);
      node.append(shortcut);
    }
  }
  const activate = () => { ctx.searchPalette?.close(); action?.(); };
  node.addEventListener("click", activate);
  mark(node, ctx, id);
  control(ctx, {
    target: () => target(ctx, id), role: "button", label,
    actions: { activate, ...(setFile ? { setFile: (value) => { ctx.searchPalette?.close(); setFile(value); }, fileKinds } : {}) },
  });
  p.append(node);
}

export function Switch(p, ctx, { id, label, field, style, look, labelHidden }) {
  let node;
  if (style === "checkbox") {
    node = el("button", { class: "bern-checkbox", type: "button", role: "checkbox" }, icon("checkmark", 12));
  } else {
    node = el("button", { class: "bern-switch", type: "button", role: "switch" }, el("span", { class: "bern-switch-thumb" }));
    if (look?.base?.foreground && hooks.cssColor) {
      node.style.setProperty("--bern-switch-knob-on", hooks.cssColor(look.base.foreground));
    }
  }
  effect(() => node.setAttribute("aria-checked", field.get() ? "true" : "false"));
  node.addEventListener("click", () => field.set(!field.peek()));
  mark(node, ctx, id);
  control(ctx, {
    target: () => target(ctx, id), role: "switch", label,
    actions: { setBool: (value) => field.set(value), value: () => (field.peek() ? "true" : "false") },
  });
  if (labelHidden) {
    bindAttr(node, "aria-label", label);
    p.append(node);
  } else p.append(labelled(node, label, false));
}

export function Slider(p, ctx, { id, label, field, hover, min, max, step, minIcon, maxIcon, axis, labelHidden, controlled, continuous }, commit) {
  const vertical = axis === "vertical";
  const input = el("input", {
    class: vertical ? "bern-slider bern-slider-vertical" : "bern-slider",
    type: "range",
    min,
    max,
    step: step ?? "any",
    ...(vertical ? { orient: "vertical" } : {}),
  });
  const fill = () => {
    const ratio = max > min ? (Number(input.value) - min) / (max - min) : 0;
    input.style.setProperty("--bern-fill", `${Math.min(1, Math.max(0, ratio)) * 100}%`);
  };
  let editing = false;
  input.addEventListener("pointerdown", () => editing = true);
  input.addEventListener("pointercancel", () => { editing = false; input.value = field.peek(); fill(); });
  effect(() => {
    const value = field.get();
    if (editing) return;
    if (Number(input.value) !== value) input.value = value;
    fill();
  });
  input.addEventListener("input", () => {
    if (!controlled || continuous) field.set(Number(input.value));
    fill();
  });
  input.addEventListener("change", () => { editing = false; if (controlled) field.set(Number(input.value)); commit?.(); });
  input.addEventListener("pointerup", () => { editing = false; });
  if (hover) sliderHover(input, hover, vertical);
  mark(input, ctx, id);
  control(ctx, {
    target: () => target(ctx, id), role: "slider", label,
    actions: {
      setNumber: (value) => {
        field.set(value);
        commit?.();
      },
      value: () => num(field.peek()),
    },
  });
  const track = vertical
    ? el("div", { class: "bern-slider-track bern-slider-track-vertical bern-fill-height" }, maxIcon ? icon(maxIcon, 14) : null, input, minIcon ? icon(minIcon, 14) : null)
    : el("div", { class: "bern-slider-track bern-fill-width" }, minIcon ? icon(minIcon, 14) : null, input, maxIcon ? icon(maxIcon, 14) : null);
  if (labelHidden) {
    bindAttr(input, "aria-label", label);
    p.append(track);
  } else p.append(labelled(track, label, true, input));
}

export function ColorPicker(p, ctx, { id, label, field, labelHidden, width, height, corner }, commit) {
  const input = el("input", { class: "bern-color-picker", type: "color" });
  if (width != null || height != null) {
    const w = width ?? height;
    const h = height ?? width;
    if (w != null) input.style.width = `${w}px`;
    if (h != null) input.style.height = `${h}px`;
    input.style.minWidth = "0";
    input.style.minHeight = "0";
    input.style.padding = "0";
  }
  if (corner != null) input.style.borderRadius = `${corner}px`;
  const toHex = (raw) => {
    const n = Math.min(0xffffff, Math.max(0, Math.round(Number(raw) || 0)));
    return `#${n.toString(16).padStart(6, "0")}`;
  };
  const fromHex = (hex) => parseInt(String(hex).replace(/^#/, ""), 16) || 0;
  effect(() => {
    const hex = toHex(field.get());
    if (input.value !== hex) input.value = hex;
  });
  input.addEventListener("input", () => {
    field.set(fromHex(input.value));
    commit?.();
  });
  mark(input, ctx, id);
  control(ctx, {
    target: () => target(ctx, id), role: "color_picker", label,
    actions: {
      setNumber: (value) => {
        field.set(Math.min(0xffffff, Math.max(0, Math.round(Number(value) || 0))));
        commit?.();
      },
      value: () => String(Math.round(Number(field.peek()) || 0)),
    },
  });
  if (labelHidden) {
    bindAttr(input, "aria-label", label);
    p.append(input);
  } else p.append(labelled(input, label, true, input));
}

/// `hover`: where a mouse or pen over the slider stands along its track,
/// from 0 at `min` to 1 at `max`, and `null` once it leaves. The thumb's
/// center travels the track less a thumb's width.
function sliderHover(input, hover, vertical = false) {
  let over = false;
  const write = (value) => {
    if (hover.peek() !== value) hover.set(value);
  };
  const track = (event) => {
    if (event.pointerType !== "mouse" && event.pointerType !== "pen") return;
    over = true;
    const rect = input.getBoundingClientRect();
    const style = getComputedStyle(input);
    const thumb =
      parseFloat(style.getPropertyValue?.("--bern-slider-thumb-w")) ||
      parseFloat(style.getPropertyValue?.("--bern-slider-thumb")) ||
      7;
    if (vertical) {
      const room = rect.height - thumb;
      const along = room > 0 ? Math.min(1, Math.max(0, 1 - (event.clientY - rect.top - thumb / 2) / room)) : 0;
      write(along);
    } else {
      const room = rect.width - thumb;
      const along = room > 0 ? Math.min(1, Math.max(0, (event.clientX - rect.left - thumb / 2) / room)) : 0;
      write(style.direction === "rtl" ? 1 - along : along);
    }
  };
  const leave = () => {
    if (!over) return;
    over = false;
    write(null);
  };
  input.addEventListener("pointerenter", track);
  input.addEventListener("pointermove", track);
  input.addEventListener("pointerleave", leave);
  onCleanup(leave);
}

let typeaheadReset = 0;

/// Place a popover below `anchor`, or above it when there is more room
/// there. It runs before the popover shows, from the anchor alone: the
/// popover's height is capped by the room it gets. A list of options or
/// commands is at most 328 high and opens upwards when less than 160 is
/// left below; a panel of other content is as high as its content, as a
/// native popover is, and opens upwards when only the room above holds it.
export function placePopover(popover, anchor, placement = null) {
  popover.bernAnchor = anchor;
  const rect = anchor.getBoundingClientRect();
  const below = innerHeight - rect.bottom - 12;
  const above = rect.top - 12;
  popover.style.minWidth = `${rect.width}px`;
  // A trigger in the trailing half opens the popover leftwards, its end on
  // the trigger's end, as a menu at the end of a toolbar does.
  const leftwards = rect.left + rect.width / 2 > innerWidth / 2;
  popover.style.maxWidth = `${Math.max(rect.width, leftwards ? rect.right - 8 : innerWidth - rect.left - 8)}px`;
  popover.style.left = leftwards ? "auto" : `${Math.max(8, Math.min(rect.left, innerWidth - 168))}px`;
  popover.style.right = leftwards ? `${Math.max(8, innerWidth - rect.right)}px` : "auto";
  const panel = popover.classList.contains("bern-popover-panel");
  const needed = panel ? naturalHeight(popover) : 160;
  const up = placement === "above"
    ? (above >= Math.min(needed, 80) || above >= below)
    : placement === "below"
      ? (below < Math.min(needed, 80) && above > below)
      : (below < needed && above > below);
  popover.style.top = up ? "auto" : `${rect.bottom + 4}px`;
  popover.style.bottom = up ? `${innerHeight - rect.top + 4}px` : "auto";
  popover.style.maxHeight = `${panel ? (up ? above : below) : Math.min(328, up ? above : below)}px`;
}

/// How high a popover that has not shown yet is with all its content.
function naturalHeight(popover) {
  const { display, visibility, maxHeight } = popover.style;
  Object.assign(popover.style, { display: "flex", visibility: "hidden", maxHeight: "none" });
  const height = popover.offsetHeight;
  Object.assign(popover.style, { display, visibility, maxHeight });
  return height;
}

/// How a key shortcut such as `cmd+k` reads on this computer: `⌘K` on
/// Apple's systems, modifiers as ⌃⌥⇧⌘ and named keys as their symbols;
/// `Ctrl+K` elsewhere. "" for a text that is no shortcut.
export function shortcutText(spec) {
  const apple = /Mac|iPhone|iPad/.test(globalThis.navigator?.platform ?? "");
  const parts = String(spec ?? "").toLowerCase().split("+").map((part) => part.trim());
  const key = parts.pop();
  if (!key) return "";
  const symbols = {
    escape: "⎋", return: "↩", tab: "⇥", delete: "⌫", up: "↑", down: "↓", left: "←", right: "→",
    home: "↖", end: "↘", pageup: "⇞", pagedown: "⇟",
  };
  const words = {
    escape: "Esc", return: "Enter", tab: "Tab", delete: "Backspace", up: "↑", down: "↓", left: "←", right: "→",
    home: "Home", end: "End", pageup: "PgUp", pagedown: "PgDn",
  };
  const shown = key === "space" ? tr("bern.shortcut.space")
    : (apple ? symbols[key] : words[key]) ?? key.toUpperCase();
  if (apple) {
    const mods = [["ctrl", "⌃"], ["alt", "⌥"], ["shift", "⇧"], ["cmd", "⌘"]]
      .filter(([name]) => parts.includes(name)).map(([, symbol]) => symbol);
    return [...mods, shown].join("");
  }
  const mods = [["cmd", "Ctrl"], ["alt", "Alt"], ["shift", "Shift"]]
    .filter(([name]) => parts.includes(name) || (name === "cmd" && parts.includes("ctrl")))
    .map(([, word]) => word);
  return [...mods, shown].join("+");
}

/// Menus and popovers open from their trigger: from 0.9 of their size to
/// full on a bouncy spring, fading in meanwhile; with less motion, a short
/// fade alone.
const popoverAnimations = new WeakMap();
function cancelPopoverAnimations(panel) {
  for (const animation of popoverAnimations.get(panel) ?? []) animation.cancel();
  popoverAnimations.delete(panel);
  panel.classList.remove("bern-popover-entering");
}
globalThis.document?.addEventListener("beforetoggle", (event) => {
  const panel = event.target;
  if (!(panel instanceof HTMLElement) || !panel.matches(".bern-menu, .bern-popover-panel")) return;
  cancelPopoverAnimations(panel);
  // toggle is deferred and may run after the first paint. Hold the entrance
  // start before the native popover becomes visible; its content and position
  // can then be measured without flashing the full panel first.
  if (event.newState === "open") panel.classList.add("bern-popover-entering");
}, true);
globalThis.document?.addEventListener("toggle", (event) => {
  const panel = event.target;
  if (event.newState !== "open" || !(panel instanceof HTMLElement)) return;
  if (!panel.matches(":popover-open") || !panel.classList.contains("bern-popover-entering")) return;
  if (prefersReducedMotion()) {
    popoverAnimations.set(panel, [panel.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 150, easing: "ease-out", fill: "backwards" })]);
    panel.classList.remove("bern-popover-entering");
    return;
  }
  const anchor = panel.bernAnchor;
  if (anchor?.isConnected) {
    const from = anchor.getBoundingClientRect(), to = panel.getBoundingClientRect();
    const x = Math.min(to.width, Math.max(0, from.left + from.width / 2 - to.left));
    panel.style.transformOrigin = `${x}px ${to.top >= from.bottom - 1 ? "0" : "100%"}`;
  }
  const { easing, duration } = springEasing(0.5, 0.62);
  popoverAnimations.set(panel, [
    panel.animate([{ transform: "scale(0.9)" }, { transform: "scale(1)" }], { duration, easing, fill: "backwards" }),
    panel.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 120, easing: "ease-out", fill: "backwards" }),
  ]);
  panel.classList.remove("bern-popover-entering");
}, true);

const dismissiblePopovers = new Set();
let listeningForPopoverDismissal = false;

/// Consume the whole outside press, including its compatibility mouse events
/// and click. Hiding a native popover alone still activates the control below it.
export function dismissPopoverOnOutsidePress(panel, trigger) {
  const entry = { panel, trigger };
  dismissiblePopovers.add(entry);
  onCleanup(() => {
    dismissiblePopovers.delete(entry);
    cancelPopoverAnimations(panel);
  });
  if (listeningForPopoverDismissal) return;
  listeningForPopoverDismissal = true;
  let pointer = null;
  const consume = (event) => {
    event.preventDefault();
    event.stopImmediatePropagation();
  };
  document.addEventListener("pointerdown", (event) => {
    pointer = null;
    if (event.button !== 0 || event.isPrimary === false) return;
    const open = [...dismissiblePopovers].reverse().find((one) => one.panel.matches(":popover-open"));
    if (!open || open.panel.contains(event.target) || open.trigger.contains(event.target)) return;
    // Another popup trigger is a switch, not a press on the content below.
    // Let its native click open the next panel in the same gesture.
    if ([...dismissiblePopovers].some((one) => one.trigger.contains(event.target))) {
      open.panel.hidePopover();
      return;
    }
    pointer = event.pointerId;
    consume(event);
    open.panel.hidePopover();
  }, true);
  for (const type of ["pointerup", "pointercancel", "mousedown", "mouseup", "click"]) {
    document.addEventListener(type, (event) => {
      if (pointer === null) return;
      if (type.startsWith("pointer") && event.pointerId !== pointer) return;
      // WebKit can give a touch's compatibility click a different pointerId.
      // Keyboard/programmatic activation does not belong to this press.
      if (type === "click" && event.detail === 0) return;
      consume(event);
      if (type === "click" || type === "pointercancel") pointer = null;
    }, true);
  }
}

/// Bern's own dropdown, a select-only combobox (WAI-ARIA APG). The list is
/// a popover in the browser's top layer, so cards, dialogs and scroll
/// containers never clip it. Focus stays on the trigger; the active option
/// is announced through `aria-activedescendant`. Choosing runs `select`,
/// the same closure touch and external entries use.
function dropdown(options, field, select) {
  const listId = `bern-listbox-${++fieldSequence}`;
  const value = el("span", { class: "bern-dropdown-value" });
  const trigger = el("button", {
    class: "bern-dropdown", type: "button", role: "combobox", "aria-haspopup": "listbox",
    "aria-expanded": "false", "aria-controls": listId, popovertarget: listId,
  }, value, icon("chevron.down", 16));
  const list = el("div", { class: "bern-menu", role: "listbox", id: listId, popover: "auto", tabindex: "-1" });
  dismissPopoverOnOutsidePress(list, trigger);
  let active = -1;
  // Keep the active option visible inside the list only.
  const reveal = () => {
    const item = items[active];
    if (!item) return;
    if (item.offsetTop < list.scrollTop) list.scrollTop = item.offsetTop - 4;
    else if (item.offsetTop + item.offsetHeight > list.scrollTop + list.clientHeight) {
      list.scrollTop = item.offsetTop + item.offsetHeight - list.clientHeight + 4;
    }
  };
  const setActive = (index) => {
    active = index;
    items.forEach((item, at) => item.classList.toggle("bern-menu-active", at === index));
    if (index >= 0) {
      trigger.setAttribute("aria-activedescendant", items[index].id);
      reveal();
    } else trigger.removeAttribute("aria-activedescendant");
  };
  const isOpen = () => list.matches(":popover-open");
  const selected = () => options.findIndex((option) => eq(option.value, field.peek()));
  const close = () => {
    if (isOpen()) list.hidePopover();
  };
  const choose = (index, refocus = true) => {
    if (index >= 0) select(options[index].name);
    close();
    if (refocus) trigger.focus();
  };
  const items = options.map((option, index) => {
    const text = el("span", { class: "bern-menu-text" });
    bindText(text, option.label);
    const check = icon("checkmark", 16);
    check.classList.add("bern-menu-check");
    const item = el("div", { class: "bern-menu-item", role: "option", id: `${listId}-${index}` }, text, check);
    item.addEventListener("pointermove", () => {
      if (active !== index) setActive(index);
    });
    item.addEventListener("click", () => choose(index));
    list.append(item);
    return item;
  });
  const place = () => placePopover(list, trigger);
  const dismiss = (event) => {
    if (!list.contains(event.target)) close();
  };
  list.addEventListener("beforetoggle", (event) => {
    const open = event.newState === "open";
    trigger.setAttribute("aria-expanded", open ? "true" : "false");
    if (open) {
      place();
      setActive(Math.max(0, selected()));
      addEventListener("scroll", dismiss, true);
      addEventListener("resize", close);
    } else {
      setActive(-1);
      removeEventListener("scroll", dismiss, true);
      removeEventListener("resize", close);
    }
  });
  list.addEventListener("toggle", (event) => {
    if (event.newState === "open") reveal();
  });
  // Typing jumps to the next option whose label starts with the typed text.
  let typed = "";
  const typeahead = (key) => {
    clearTimeout(typeaheadReset);
    typeaheadReset = setTimeout(() => {
      typed = "";
    }, 500);
    typed += key.toLowerCase();
    const start = typed.length === 1 ? active + 1 : Math.max(active, 0);
    for (let step = 0; step < options.length; step++) {
      const index = (start + step) % options.length;
      if (untrack(options[index].label).toLowerCase().startsWith(typed)) return index;
    }
    return -1;
  };
  trigger.addEventListener("keydown", (event) => {
    if (event.isComposing) return;
    const key = event.key;
    const printable = key.length === 1 && key !== " " && !event.ctrlKey && !event.metaKey && !event.altKey;
    if (!isOpen()) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(key) || printable) {
        event.preventDefault();
        list.showPopover();
        if (printable) {
          const found = typeahead(key);
          if (found >= 0) setActive(found);
        }
      }
      return;
    }
    const last = options.length - 1;
    const moves = { ArrowDown: Math.min(last, active + 1), ArrowUp: Math.max(0, active - 1), Home: 0, End: last };
    if (key in moves && !(event.altKey && key === "ArrowUp")) {
      event.preventDefault();
      setActive(moves[key]);
    } else if (key === "Enter" || key === " " || (event.altKey && key === "ArrowUp")) {
      event.preventDefault();
      choose(active);
    } else if (key === "Escape") {
      // Handled here, so an enclosing dialog does not also close.
      event.preventDefault();
      close();
    } else if (key === "Tab") {
      choose(active, false);
    } else if (printable) {
      event.preventDefault();
      const found = typeahead(key);
      if (found >= 0) setActive(found);
    }
  });
  effect(() => {
    const current = field.get();
    const index = options.findIndex((option) => eq(option.value, current));
    value.textContent = index >= 0 ? options[index].label() : "";
    items.forEach((item, at) => item.setAttribute("aria-selected", at === index ? "true" : "false"));
  });
  onCleanup(close);
  const node = el("div", { class: "bern-dropdown-wrap" }, trigger, list);
  node.control = trigger;
  return node;
}

export function Picker(p, ctx, { id, label, field, options, prompt, style, labelHidden, shape, height }) {
  const getOptions = typeof options === "function" ? options : () => options;
  let node;
  const select = (name) => {
    const cur = untrack(getOptions);
    const option = cur.find((candidate) => candidate.name === name);
    if (!option) return false;
    field.set(option.value);
    return true;
  };
  if (style === "combobox") {
    node = el("div", { class: "bern-combobox" });
    const input = el("input", {
      class: "bern-input bern-combobox-input",
      type: "search",
      role: "combobox",
      "aria-autocomplete": "list",
      "aria-expanded": "false",
    });
    const list = el("ul", { class: "bern-combobox-list", role: "listbox", hidden: "" });
    node.append(input, list);
    node.control = input;
    controlShape(input, shape, height);
    if (prompt) bindAttr(input, "placeholder", prompt);
    else if (label) bindAttr(input, "placeholder", label);
    let open = false;
    let query = "";
    const renderList = () => {
      const cur = untrack(getOptions);
      const selected = field.peek();
      const q = query.trim().toLowerCase();
      list.replaceChildren();
      const filtered = q ? cur.filter((opt) => readValue(opt.label).toLowerCase().includes(q)) : cur;
      for (const opt of filtered) {
        const isSel = eq(opt.value, selected);
        const li = el("li", { class: "bern-combobox-option", role: "option", "aria-selected": isSel ? "true" : "false" });
        li.textContent = readValue(opt.label);
        li.addEventListener("mousedown", (event) => {
          event.preventDefault();
          field.set(opt.value);
          query = "";
          open = false;
          list.hidden = true;
          input.setAttribute("aria-expanded", "false");
          input.value = readValue(opt.label);
        });
        list.append(li);
      }
      list.hidden = !open || filtered.length === 0;
      input.setAttribute("aria-expanded", list.hidden ? "false" : "true");
    };
    effect(() => {
      const cur = getOptions();
      const val = field.get();
      const hit = cur.find((opt) => eq(opt.value, val));
      if (!open) input.value = hit ? readValue(hit.label) : "";
      else renderList();
    });
    input.addEventListener("focus", () => {
      open = true;
      query = "";
      renderList();
    });
    input.addEventListener("input", () => {
      open = true;
      query = input.value;
      renderList();
    });
    input.addEventListener("keydown", (event) => {
      if (event.key === "Escape") {
        open = false;
        list.hidden = true;
        input.setAttribute("aria-expanded", "false");
        const hit = untrack(getOptions).find((opt) => eq(opt.value, field.peek()));
        input.value = hit ? readValue(hit.label) : "";
      } else if (event.key === "Enter" && open) {
        const first = list.querySelector(".bern-combobox-option");
        if (first) {
          event.preventDefault();
          first.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
        }
      }
    });
    input.addEventListener("blur", () => {
      open = false;
      list.hidden = true;
      input.setAttribute("aria-expanded", "false");
      const hit = untrack(getOptions).find((opt) => eq(opt.value, field.peek()));
      input.value = hit ? readValue(hit.label) : "";
    });
  } else if (style === "segmented" || style === "radio" || style === "inline" || style === "chips") {
    // Chips placed straight in a flow are items of the flow (bern.css).
    const [group, item] = {
      segmented: ["bern-segmented", "bern-segment"],
      chips: ["bern-chips", "bern-chip"],
    }[style] ?? ["bern-radio-group", "bern-radio"];
    node = el("div", { class: group, role: "radiogroup" });
    if (style === "segmented") {
      if (shape === "capsule") node.classList.add("bern-segmented-capsule");
      if (height != null) {
        node.classList.add("bern-segmented-sized");
        length(node, "height", height);
      }
    } else if (style === "chips" && shape === "capsule") {
      node.classList.add("bern-chips-capsule");
    }
    bindAttr(node, "aria-label", label);
    let currentOptions = [];
    let buttons = [];
    const buildButtons = (cur) => {
      currentOptions = cur;
      node.replaceChildren();
      buttons = cur.map((option, index) => {
        const text = el("span");
        bindText(text, option.label);
        const button = el(
          "button",
          { class: item, type: "button", role: "radio" },
          item === "bern-radio" ? el("span", { class: "bern-radio-mark" }) : null,
          text,
        );
        button.addEventListener("click", () => field.set(option.value));
        button.addEventListener("keydown", (event) => {
          const next = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
          if (next && currentOptions.length) {
            event.preventDefault();
            const nextIndex = (index + next + currentOptions.length) % currentOptions.length;
            field.set(currentOptions[nextIndex].value);
            buttons[nextIndex]?.focus();
          }
        });
        node.append(button);
        return button;
      });
    };
    const syncSelection = () => {
      const value = field.get();
      buttons.forEach((button, index) => {
        const selected = eq(currentOptions[index].value, value);
        button.setAttribute("aria-checked", selected ? "true" : "false");
        button.tabIndex = selected ? 0 : -1;
      });
    };
    if (typeof options === "function") {
      let childScope = null;
      onCleanup(() => childScope?.dispose());
      effect(() => {
        const cur = getOptions();
        childScope?.dispose();
        childScope = new Scope();
        within(childScope, () => {
          buildButtons(cur);
          effect(syncSelection);
        });
      });
    } else {
      buildButtons(options);
      effect(syncSelection);
    }
  } else if (typeof options === "function") {
    // Dynamic native <select> / styled dropdown rebuilding when items change.
    const selectEl = el("select", { class: "bern-select" });
    effect(() => {
      const cur = getOptions();
      const val = field.get();
      selectEl.replaceChildren();
      let matched = false;
      cur.forEach((opt, idx) => {
        const optionEl = el("option", { value: String(idx) });
        optionEl.textContent = readValue(opt.label);
        if (eq(opt.value, val)) {
          optionEl.selected = true;
          matched = true;
        }
        selectEl.append(optionEl);
      });
      if (!matched && prompt) {
        const ph = el("option", { value: "", disabled: "", selected: "" });
        ph.textContent = readValue(prompt);
        selectEl.prepend(ph);
      }
    });
    selectEl.addEventListener("change", () => {
      const idx = Number(selectEl.value);
      const cur = untrack(getOptions);
      if (Number.isInteger(idx) && cur[idx]) field.set(cur[idx].value);
    });
    controlShape(selectEl, shape, height);
    node = selectEl;
  } else {
    node = dropdown(options, field, select);
    controlShape(node.control, shape, height);
  }
  mark(node.control ?? node, ctx, id);
  control(ctx, {
    target: () => target(ctx, id), role: "picker", label,
    actions: {
      select,
      value: () => untrack(getOptions).find((option) => eq(option.value, field.peek()))?.name ?? null,
    },
  });
  if (ctx.inToolbar || labelHidden) {
    bindAttr(node.control ?? node, "aria-label", label);
    p.append(node);
  }
  else p.append(labelled(node, label, style === "radio" || style === "inline", node.control ?? node));
}

function readValue(value) {
  return typeof value === "function" ? value() : value;
}

function length(node, property, value) {
  if (value === undefined) return;
  effect(() => {
    const n = Number(readValue(value)) || 0;
    if (property === "maxWidth") {
      node.style.maxWidth = Number.isFinite(n) && n > 0 ? `${n}px` : "";
      return;
    }
    const px = `${Math.max(0, n)}px`;
    node.style[property] = px;
    // Children read their container's gap, as a toolbar group does to
    // keep its spacing from the next group.
    if (property === "gap") node.style.setProperty("--bern-gap", px);
  });
}

function paddingOf(node, { padding, paddingX, paddingY }) {
  length(node, "padding", padding);
  length(node, "paddingInline", paddingX);
  length(node, "paddingBlock", paddingY);
}

function controlShape(node, shape, height) {
  if (shape === "capsule") {
    node.classList.add("bern-control-capsule");
    return;
  }
  if (shape === "chip") node.classList.add("bern-chip-button");
  length(node, "height", height);
}

/// A layer that takes the size the other layers of its stack give: a rail,
/// or a canvas or cover image without a size, the stack's backdrop.
function backdropLayer(child) {
  return child.classList.contains("bern-rail") || child.classList.contains("bern-image-cover") ||
    (child.classList.contains("bern-canvas") && child.classList.contains("bern-fill-width") && child.classList.contains("bern-fill-height"));
}

/// A flexible descendant may offer its parent's size only until an
/// explicitly sized view stops that proposal. In particular, the Canvas
/// inside a fixed-size icon must not stretch the row containing that icon.
/// A dialog or a popover panel shows in the top layer, as the native
/// popovers show outside the window's layout: a scroll view or slider in
/// a split button's or popover button's panel leaves the button its size.
export function layoutIntent(node, dimension) {
  if (node.nodeType !== 1 || node.tagName === "DIALOG" || node.hasAttribute("popover") || node.classList.contains(`bern-sized-${dimension}`)) return false;
  if (node.classList.contains(`bern-fill-${dimension}`) || node.classList.contains("bern-image-cover")) return true;
  if (node.classList.contains("bern-split") || node.classList.contains("bern-tabs") || node.classList.contains("bern-nav-page") || node.classList.contains("bern-scale-box") || node.classList.contains("bern-native-view")) return true;
  // `Button(width: fill)` takes the row's or column's width.
  if (dimension === "width" && node.classList.contains("bern-button-fill")) return true;
  const children = layoutChildren(node);
  const axis = dimension === "width" ? "row" : "column";
  if (node.bernLayoutAxis === axis && children.some(isSpacer)) return true;
  return children.some((child) => layoutIntent(child, dimension));
}

const isSpacer = (node) => node.classList.contains("bern-spacer");

/// The children that decide how `node` fills.
function layoutChildren(node) {
  const children = [...node.children];
  if (node.bernLayoutAxis !== "layers") return children;
  // As in native BernLayers, rails and canvases without a size cover the
  // size established by other layers. A progress rail over a fixed image
  // must not turn the image button into a flexible item, nor a backdrop
  // a sidebar row into a column's whole height. A stack made only of
  // such layers can fill.
  const content = children.filter((child) => !backdropLayer(child));
  return content.length ? content : children;
}

/// Whether `node` takes free width only through `Spacer`s inside it: what
/// it holds still has a width of its own.
function spacedWidth(node) {
  if (node.classList.contains("bern-fill-width") || node.classList.contains("bern-button-fill")) return false;
  const children = layoutChildren(node);
  let spaced = node.bernLayoutAxis === "row" && children.some(isSpacer);
  for (const child of children) {
    if (!layoutIntent(child, "width")) continue;
    if (!spacedWidth(child)) return false;
    spaced = true;
  }
  return spaced;
}

/// Whether `node` starts from its own width in its row: `Spacer`s beside
/// it give way to what it holds, instead of all sharing the row equally.
export function keepsWidth(node) {
  const row = node.parentElement;
  return !!row && row.bernLayoutAxis === "row" && [...row.children].some(isSpacer) && layoutIntent(node, "width") && spacedWidth(node);
}

/// Whether `node` gives up width in a row too narrow for it: text, and
/// what holds text, but not controls.
function yieldsWidth(node) {
  if (node.classList.contains("bern-text") || node.classList.contains("bern-label")) return true;
  return node.tagName !== "BUTTON" && [...node.children].some(yieldsWidth);
}

/// Whether `node` keeps its width when its row is too narrow: a stack of
/// controls (whose buttons would otherwise be cut off), or a trailing item
/// after a single spacer when leading words before the spacer can give way.
export function firmWidth(node) {
  const row = node.parentElement;
  if (!row || row.bernLayoutAxis !== "row" || layoutIntent(node, "width")) return false;
  if (!!node.bernLayoutAxis && !yieldsWidth(node)) return true;
  const children = [...row.children];
  const spacers = children.filter(isSpacer);
  if (spacers.length === 1) {
    const at = children.indexOf(spacers[0]);
    if (children.indexOf(node) > at && children.slice(0, at).some(yieldsWidth)) return true;
  }
  return false;
}

/// Whether a stack's layers, rails and backdrops aside, all have a fixed
/// size in `dimension`: a native stack then keeps that size in a row or
/// column, where only its flexible neighbours give way.
export function fixedSize(node, dimension) {
  if (node.nodeType !== 1) return false;
  if (node.classList.contains(`bern-sized-${dimension}`)) return true;
  if (node.bernLayoutAxis !== "layers") return false;
  const content = [...node.children].filter((child) => !backdropLayer(child));
  return content.length > 0 && content.every((child) => fixedSize(child, dimension));
}

function applyRowChildClasses(element) {
  let changed = false;
  const keeps = keepsWidth(element);
  if (element.classList.contains("bern-keeps-width") !== keeps) {
    element.classList.toggle("bern-keeps-width", keeps);
    changed = true;
  }
  const firm = firmWidth(element);
  if (element.classList.contains("bern-firm-width") !== firm) {
    element.classList.toggle("bern-firm-width", firm);
    changed = true;
  }
  return changed;
}

function applyLayoutClasses(element) {
  let changed = false;
  for (const dimension of ["width", "height"]) {
    const className = `bern-layout-${dimension}`;
    const flexible = layoutIntent(element, dimension);
    if (element.classList.contains(className) !== flexible) {
      element.classList.toggle(className, flexible);
      changed = true;
    }
    if (element.bernLayoutAxis === "layers") {
      const fixedClass = `bern-fixed-${dimension}`;
      const fixed = fixedSize(element, dimension);
      if (element.classList.contains(fixedClass) !== fixed) {
        element.classList.toggle(fixedClass, fixed);
        changed = true;
      }
    }
  }
  if (applyRowChildClasses(element)) changed = true;
  return changed;
}

function propagateLayoutUp(node) {
  let cur = node.parentElement;
  while (cur) {
    const changed = applyLayoutClasses(cur);
    if (!changed && cur.bernLayoutTracked) break;
    cur = cur.parentElement;
  }
}

/// Annotate layout intent instead of using unrestricted CSS :has(), which
/// cannot distinguish a flexible drawing from one behind a fixed frame.
/// Observes direct children (and untracked wrapper children) without `subtree: true`
/// to avoid exponential ancestor observer storms on deep DOM updates.
export function trackLayout(node, axis) {
  node.bernLayoutAxis = axis;
  node.bernLayoutTracked = true;
  const observedWrappers = new WeakSet();
  let observer = null;
  const watchWrapper = (child) => {
    if (!observer || child.bernLayoutTracked || observedWrappers.has(child)) return;
    observedWrappers.add(child);
    observer.observe(child, { childList: true });
  };
  const visit = (element, isRoot) => {
    for (const child of element.children) {
      if (!child.bernLayoutTracked) {
        visit(child, false);
        if (isRoot) watchWrapper(child);
      } else if (isRoot && element.bernLayoutAxis === "row") {
        // Tracked Stack/Layers children run trackLayout before they are
        // appended to their parent row, so refresh row-dependent width classes
        // once the parent row is tracked or its direct children change.
        applyRowChildClasses(child);
      }
    }
    const changed = applyLayoutClasses(element);
    if (isRoot && element.parentElement?.bernLayoutAxis === "row") {
      for (const sibling of element.parentElement.children) {
        if (sibling !== element) applyRowChildClasses(sibling);
      }
    }
    if (isRoot && changed) propagateLayoutUp(element);
  };
  observer = new MutationObserver((records) => {
    let mutated = false;
    for (const record of records) {
      for (const child of record.addedNodes) {
        if (child.nodeType === 1) { mutated = true; break; }
      }
      if (!mutated) {
        for (const child of record.removedNodes) {
          if (child.nodeType === 1) { mutated = true; break; }
        }
      }
      if (mutated) break;
    }
    if (mutated) visit(node, true);
  });
  observer.observe(node, { childList: true });
  node._bernUpdateLayout = () => visit(node, true);
  visit(node, true);
  onCleanup(() => {
    delete node._bernUpdateLayout;
    observer.disconnect();
  });
}

const focusRegions = new Set();
let listeningForFocusDismissal = false;

export function FocusRegion(p, ctx, children) {
  const region = el("div", { class: "bern-focus-region" });
  // Preserve the child's layout and its participation in flex/grid parents.
  region.style.display = "contents";
  children(region, ctx);
  p.append(region);
  focusRegions.add(region);
  onCleanup(() => focusRegions.delete(region));
  if (listeningForFocusDismissal) return;
  listeningForFocusDismissal = true;
  let pointer = null;
  const consume = event => { event.preventDefault(); event.stopImmediatePropagation(); };
  document.addEventListener("pointerdown", event => {
    if (event.button !== 0 || event.isPrimary === false) return;
    pointer = null;
    const input = document.activeElement;
    if (!input?.matches('input:not([type="range"]):not([type="checkbox"]):not([type="radio"]):not([type="button"]):not([type="submit"]), textarea, [contenteditable="true"]')) return;
    let region = input.parentElement;
    while (region && !focusRegions.has(region)) region = region.parentElement;
    if (!region || region.contains(event.target)) return;
    pointer = event.pointerId;
    consume(event);
    input.blur();
  }, true);
  for (const type of ["pointerup", "pointercancel", "mousedown", "mouseup", "click"]) {
    document.addEventListener(type, event => {
      if (pointer === null) return;
      if (type.startsWith("pointer") && event.pointerId !== pointer) return;
      // WebKit touch clicks may use a different pointerId. Keyboard activation
      // is independent of the dismissed pointer gesture.
      if (type === "click" && event.detail === 0) return;
      consume(event);
      if (type === "click" || type === "pointercancel") pointer = null;
    }, true);
  }
}

export function WindowDragArea(p, ctx, children) {
  const handle = el("div", { class: "bern-window-drag-area", "data-bern-drag-handle": "1" });
  handle.style.display = "contents";
  children(handle, ctx);
  p.append(handle);
}

export function Stack(p, ctx, { axis, gap, padding, paddingX, paddingY, align, maxWidth }, children) {
  const node = el("div", {
    class: `bern-stack bern-${axis === "column" ? "vstack" : "hstack"} bern-align-${align ?? (axis === "column" ? "leading" : "center")}`,
  });
  length(node, "gap", gap);
  length(node, "maxWidth", maxWidth);
  paddingOf(node, { padding, paddingX, paddingY });
  children(node, { ...ctx, inGroup: false });
  trackLayout(node, axis === "column" ? "column" : "row");
  p.append(node);
}

/// Equal columns, as many as fit at `minWidth` or wider.
export function Grid(p, ctx, { minWidth, gap, rowGap, padding, paddingX, paddingY }, children) {
  const node = el("div", { class: "bern-grid bern-fill-width" });
  effect(() => node.style.gridTemplateColumns = `repeat(auto-fill, minmax(min(100%, ${Math.max(1, Number(readValue(minWidth)) || 1)}px), 1fr))`);
  length(node, "gap", gap ?? 8);
  length(node, "rowGap", rowGap);
  paddingOf(node, { padding, paddingX, paddingY });
  children(node, { ...ctx, inGroup: false });
  p.append(node);
}

export function Flow(p, ctx, { gap, align }, children) {
  const node = el("div", { class: `bern-flow bern-fill-width${align ? ` bern-flow-${align}` : ""}` });
  length(node, "gap", gap ?? 8);
  children(node, { ...ctx, inGroup: false });
  p.append(node);
}

/// Timers belong to their rendered scope. Disabling or removing one cancels
/// its pending tick, including when navigation replaces the enclosing page.
export function Timer(p, ctx, { interval, enabled }, action) {
  const pageActive = scope?.pageActive ?? ctx?.pageActive ?? null;
  effect(() => {
    if (pageActive && !pageActive.get()) return;
    if (enabled !== undefined && !readValue(enabled)) return;
    const delay = Math.max(50, (Number(readValue(interval)) || 1) * 1000);
    let pending;
    let cancelled = false;
    const tick = () => {
      if (cancelled) return;
      untrack(action);
      if (!cancelled) pending = setTimeout(tick, delay);
    };
    pending = setTimeout(tick, delay);
    onCleanup(() => { cancelled = true; clearTimeout(pending); });
  });
}

/// Runs its action when rendered and whenever `value` changes.
export function Watch(p, ctx, { value }, action) {
  let last, shown = false;
  effect(() => {
    const now = readValue(value);
    if (shown && eq(now, last)) return;
    shown = true;
    last = now;
    untrack(action);
  });
}

/// A view-owned blocking overlay, distinct from an application window.
/// Its lifetime is controlled by the declarative branch containing it.
export function Modal(p, ctx, { width, height, cover, onClose }, children) {
  const dialog = el("dialog", { class: "bern-modal", tabindex: "-1" });
  bindAttr(dialog, "aria-label", () => tr("app.name"));
  length(dialog, "width", width ?? 960);
  // Without a height, as tall as its content.
  if (height !== undefined) {
    dialog.classList.add("bern-sized-height");
    length(dialog, "height", height);
  }
  // `cover: compact`: the whole window where the window is compact.
  if (cover === "compact" && ctx.win) effect(() => {
    const covered = ctx.win.compact.get();
    dialog.classList.toggle("bern-modal-cover", covered);
    if (height === undefined) dialog.classList.toggle("bern-sized-height", covered);
  });
  const content = el("div", { class: "bern-modal-content" });
  children(content, { ...ctx, inToolbar: false, inGroup: false, nestedTabs: true });
  dialog.append(content);
  dialog.addEventListener("cancel", (event) => { event.preventDefault(); if (onClose) onClose(); });
  dialog.addEventListener("keydown", (event) => {
    if (event.key === "Escape") { event.preventDefault(); if (onClose) onClose(); }
  });
  if (onClose) {
    dialog.addEventListener("click", (event) => {
      if (event.target !== dialog) return;
      const rect = dialog.getBoundingClientRect();
      if (event.clientX < rect.left || event.clientX > rect.right || event.clientY < rect.top || event.clientY > rect.bottom) onClose();
    });
  }
  p.append(dialog);
  let disposed = false;
  const returnFocus = document.activeElement;
  const frame = requestAnimationFrame(() => {
    if (disposed || !dialog.isConnected) return;
    dialog.showModal();
    (focusables(dialog)[0] ?? dialog).focus();
  });
  onCleanup(() => {
    disposed = true;
    cancelAnimationFrame(frame);
    dialog.close();
    if (returnFocus?.isConnected) returnFocus.focus();
  });
}

/// Fixed collapsed columns share the available width with one expanded
/// column. Interpolating weights keeps the total width stable throughout.
export function accordionWidths(total, collapsedWidth, gap, weights) {
  if (!weights.length) return [];
  const available = Math.max(0, total - Math.max(0, gap) * (weights.length - 1));
  const collapsed = Math.min(Math.max(0, collapsedWidth), available / weights.length);
  const extra = Math.max(0, available - collapsed * weights.length);
  const widths = weights.map((weight) => Math.max(0, collapsed + extra * weight));
  const sum = widths.reduce((all, value) => all + value, 0);
  return sum > 0 ? widths.map((value) => value * available / sum) : widths;
}

export function Accordion(p, ctx, { count, selected, collapsedWidth, gap, height, corner, animate }, children) {
  const node = el("div", { class: "bern-accordion bern-fill-width" });
  node.classList.add(height === undefined ? "bern-fill-height" : "bern-sized-height");
  length(node, "height", height);
  length(node, "gap", gap ?? 8);
  if (corner !== undefined) effect(() => node.style.setProperty("--bern-accordion-corner", `${Math.max(0, Number(readValue(corner)) || 0)}px`));
  let totalWidth = 0;
  let weights = [];
  let springs = [];
  let lastCount = 0;
  const write = () => {
    const n = weights.length;
    if (!n) return;
    const widths = accordionWidths(totalWidth, Number(readValue(collapsedWidth)) || 0, Number(readValue(gap ?? 8)) || 0, weights);
    node.style.gridTemplateColumns = widths.map((value) => `${value}px`).join(" ");
  };
  effect(() => {
    const n = Math.max(0, Math.floor(Number(readValue(count)) || 0));
    const selection = Math.min(Math.max(0, Number(readValue(selected)) || 0), Math.max(0, n - 1));
    readValue(gap); readValue(collapsedWidth);
    if (n !== lastCount) {
      springs.forEach((spring) => spring?.set(spring.value));
      weights = Array.from({ length: n }, (_, at) => at === selection ? 1 : 0);
      springs = weights.map((value, at) => hooks.spring?.(value, (next) => { weights[at] = next; write(); }));
      lastCount = n;
    } else weights.forEach((value, at) => {
      const target = at === selection ? 1 : 0;
      if (springs[at]) springs[at].to(target, animate);
      else weights[at] = target;
    });
    write();
  });
  const resize = new ResizeObserver((entries) => {
    totalWidth = entries[0].contentRect.width;
    write();
  });
  resize.observe(node);
  onCleanup(() => { resize.disconnect(); springs.forEach((spring) => spring?.set(spring.value)); });
  children(node, { ...ctx, inGroup: false });
  p.append(node);
}

/// Where the layers of a `Stack` sit: `align-items` then `justify-items`.
const LAYER_PLACE = {
  top_leading: "start start", top: "start center", top_trailing: "start end",
  leading: "center start", center: "center center", trailing: "center end",
  bottom_leading: "end start", bottom: "end center", bottom_trailing: "end end",
};

/// `Stack`: children share one grid cell, later ones above earlier ones,
/// and the stack is as large as its largest layer.
export function Layers(p, ctx, { align, style, enabled, underBars }, children) {
  // `under_bars`: the layer fills the window to its top, under the header.
  const node = el("div", { class: underBars ? "bern-layers bern-under-bars" : "bern-layers" });
  node.style.placeItems = LAYER_PLACE[align ?? "center"];
  children(node, { ...ctx, inGroup: false });
  trackLayout(node, "layers");
  if (style) hooks.style?.(node, style, { enabled });
  if (enabled) effect(() => {
    node.inert = !enabled();
    node.setAttribute("aria-disabled", node.inert ? "true" : "false");
  });
  p.append(ctx.inGroup ? el("div", { class: "bern-row bern-row-media" }, node) : node);
}

/// A picture from a declared resource, served below `resources/`. With
/// one side given, the other follows the picture's aspect ratio. Without
/// a label it is decorative.
export function Image(p, ctx, { source, label, width, height, fit }) {
  const src = `resources/${source.split("/").map(encodeURIComponent).join("/")}`;
  const node = el("img", { class: "bern-image", src, alt: "", draggable: "false", decoding: "async", loading: "lazy" });
  node.style.objectFit = fit ?? "contain";
  if (width !== undefined) node.style.width = `${width}px`;
  if (height !== undefined) node.style.height = `${height}px`;
  if (label) bindAttr(node, "alt", label);
  p.append(ctx.inGroup ? el("div", { class: "bern-row bern-row-media" }, node) : node);
}

/// A progress bar of `value` out of `total`, or without a value an
/// indeterminate spinner. `ring`: an arc in the accent from the top,
/// clockwise, with round ends, `width` across and `strokeWidth` thick; at
/// nothing yet, a dot at the top. It lies over what it rings and takes no
/// input.
export function Progress(p, ctx, { value, total, label, ring, width, strokeWidth }) {
  if (ring && value) {
    // A width that follows the engine is read once: a ring keeps its size.
    const size = (typeof width === "function" ? width() : width) ?? 24, stroke = strokeWidth ?? 3, max = total ?? 1;
    const svg = document.createElementNS(SVG, "svg");
    for (const [attribute, v] of [["viewBox", `0 0 ${size} ${size}`], ["width", size], ["height", size],
      ["class", "bern-progress-ring"], ["role", "progressbar"], ["aria-valuemin", "0"], ["aria-valuemax", String(max)]]) svg.setAttribute(attribute, v);
    const arc = document.createElementNS(SVG, "circle");
    for (const [attribute, v] of [["cx", size / 2], ["cy", size / 2], ["r", (size - stroke) / 2], ["fill", "none"],
      ["stroke-width", stroke], ["stroke-linecap", "round"], ["pathLength", "100"],
      ["transform", `rotate(-90 ${size / 2} ${size / 2})`]]) arc.setAttribute(attribute, v);
    svg.append(arc);
    if (label) bindAttr(svg, "aria-label", label);
    effect(() => {
      const current = Math.min(Math.max(Number(value()) || 0, 0), max);
      arc.setAttribute("stroke-dasharray", `${Math.max((current / max) * 100, 0.01)} 100`);
      svg.setAttribute("aria-valuenow", String(current));
    });
    p.append(svg);
    return;
  }
  const caption = label ? el("span", { class: "bern-progress-label" }) : null;
  if (label) bindText(caption, label);
  let indicator;
  if (value) {
    const max = total ?? 1;
    const fill = el("div", { class: "bern-progress-fill" });
    indicator = el("div", { class: "bern-progress-track", role: "progressbar", "aria-valuemin": "0", "aria-valuemax": String(max) }, fill);
    effect(() => {
      const current = Math.min(Math.max(Number(value()) || 0, 0), max);
      const ratio = max > 0 ? current / max : 0;
      fill.style.setProperty("--bern-progress-ratio", String(ratio));
      indicator.setAttribute("aria-valuenow", String(current));
    });
  } else {
    indicator = el("span", { class: "bern-spinner", role: "progressbar" });
  }
  if (label) bindAttr(indicator, "aria-label", label);
  // A progress bar takes the width it gets, as on the native targets.
  const kind = value ? "bern-progress-bar bern-fill-width" : "bern-progress-indeterminate";
  p.append(el("div", { class: `bern-progress ${kind}` }, value ? caption : indicator, value ? indicator : caption));
}

export function Spacer(p) {
  p.append(el("div", { class: "bern-spacer" }));
}

export function Divider(p) {
  p.append(el("hr", { class: "bern-divider" }));
}

const fallbackScrollOffsets = new Map();

export function applyScrollClip(node, clip) {
  if (clip === undefined) return;
  if (typeof clip === "function") {
    effect(() => node.classList.toggle("bern-scroll-clipped", Boolean(clip())));
  } else {
    node.classList.toggle("bern-scroll-clipped", Boolean(clip));
  }
}

export function ScrollView(p, ctx, { axis, hideIndicators, mouseIndicators, openAt, openCenter, restoreKey, clip }, children) {
  // A scroll view takes the room it gets, as on the native targets;
  // horizontal strips keep their intrinsic height unless explicitly sized.
  const horizontal = axis === "horizontal";
  const node = el("div", {
    class: `bern-scroll bern-scroll-${axis ?? "vertical"} bern-fill-width${horizontal ? "" : " bern-fill-height"}`,
  });
  if (hideIndicators) node.classList.add("bern-scroll-indicators-hidden");
  if (mouseIndicators) followPointer(node);
  applyScrollClip(node, clip);
  children(node, ctx);
  p.append(node);
  const restored = restoreKey !== undefined ? restoreScroll(node, ctx, horizontal, restoreKey) : false;
  if (!restored) {
    if (openAt !== undefined) openScroll(node, horizontal, openAt);
    if (openCenter !== undefined) centerScroll(node, horizontal, openCenter);
  }
}

/// Persists and restores the scroll offset along the scroll axis for non-empty
/// keys within the enclosing window. Returns `true` when the initial key
/// already has a saved offset.
export function restoreScroll(node, ctx, horizontal, restoreKey) {
  const store = ctx?.win ? (ctx.win.scrollOffsets ??= new Map()) : fallbackScrollOffsets;
  const readKey = () => String((typeof restoreKey === "function" ? restoreKey() : restoreKey) ?? "");
  const getOffset = () => Math.max(0, horizontal ? (node.scrollLeft ?? 0) : (node.scrollTop ?? 0));
  const getMax = () => Math.max(0, horizontal
    ? ((node.scrollWidth ?? 0) - (node.clientWidth ?? 0))
    : ((node.scrollHeight ?? 0) - (node.clientHeight ?? 0)));
  const getPort = () => (horizontal ? (node.clientWidth ?? 0) : (node.clientHeight ?? 0));
  const saveOffset = (key, value) => {
    if (!key || !Number.isFinite(value)) return;
    store.set(key, Math.max(0, value));
  };

  const initialKey = untrack(readKey);
  const hasInitialSaved = initialKey !== "" && store.has(initialKey);

  let activeKey = "";
  let initialized = false;
  let pendingTarget = null;
  let lastApplied = null;
  let applying = false;
  let userInteracted = false;
  let live = true;

  const setOffset = (value) => {
    applying = true;
    if (horizontal) node.scrollLeft = value;
    else node.scrollTop = value;
    applying = false;
  };

  const applyPending = () => {
    if (!live || pendingTarget === null || userInteracted) return;
    if (getPort() <= 0) return;
    const target = pendingTarget;
    if (target <= 0) {
      setOffset(0);
      pendingTarget = null;
      lastApplied = null;
      return;
    }
    const max = getMax();
    if (max <= 0) return;
    const clamped = Math.min(target, max);
    lastApplied = clamped;
    setOffset(clamped);
    if (max >= target - 0.5) {
      pendingTarget = null;
      lastApplied = null;
    }
  };

  const cancelPending = () => {
    if (!live || pendingTarget === null) return;
    userInteracted = true;
    pendingTarget = null;
    lastApplied = null;
  };

  const onScroll = () => {
    if (!live || applying || activeKey === "") return;
    const now = getOffset();
    if (pendingTarget !== null) {
      const diverged = lastApplied !== null && Math.abs(now - lastApplied) > 2 && (now > 1 || lastApplied > 2);
      if (userInteracted || diverged) {
        userInteracted = true;
        pendingTarget = null;
        lastApplied = null;
        saveOffset(activeKey, now);
      }
      return;
    }
    saveOffset(activeKey, now);
  };

  node.addEventListener("scroll", onScroll, { passive: true });
  node.addEventListener("wheel", cancelPending, { passive: true });
  node.addEventListener("touchmove", cancelPending, { passive: true });

  const resize = typeof ResizeObserver === "function" ? new ResizeObserver(applyPending) : null;
  if (resize) {
    resize.observe(node);
    for (const child of node.children) resize.observe(child);
  }
  const mutation = typeof MutationObserver === "function"
    ? new MutationObserver(() => {
      if (resize) {
        for (const child of node.children) resize.observe(child);
      }
      applyPending();
    })
    : null;
  mutation?.observe(node, { childList: true, subtree: true });

  effect(() => {
    const nextKey = readKey();
    untrack(() => {
      if (!live) return;
      if (initialized && nextKey === activeKey) return;
      if (initialized && activeKey !== "" && pendingTarget === null) {
        saveOffset(activeKey, getOffset());
      }
      const hadKey = initialized && activeKey !== "";
      initialized = true;
      activeKey = nextKey;
      userInteracted = false;
      lastApplied = null;
      if (nextKey !== "") {
        if (store.has(nextKey)) {
          pendingTarget = Math.max(0, Number(store.get(nextKey)) || 0);
        } else if (hadKey) {
          pendingTarget = 0;
        } else {
          pendingTarget = null;
        }
        applyPending();
      } else {
        pendingTarget = null;
      }
    });
  });

  onCleanup(() => {
    if (live && activeKey !== "" && pendingTarget === null) {
      saveOffset(activeKey, getOffset());
    }
    live = false;
    node.removeEventListener("scroll", onScroll);
    node.removeEventListener("wheel", cancelPending);
    node.removeEventListener("touchmove", cancelPending);
    resize?.disconnect();
    mutation?.disconnect();
  });

  return hasInitialSaved;
}

/// The scroll bar follows the device in use: a mouse shows it, touch and
/// pen hide it. It opens shown where the main pointer is a mouse, so a
/// desktop page does not shift as the mouse first comes over it.
export function followPointer(node) {
  const follow = (mouse) => node.classList.toggle("bern-scroll-indicators-hidden", !mouse);
  follow(matchMedia("(pointer: fine)").matches);
  const seen = (event) => follow(event.pointerType === "mouse");
  node.addEventListener("pointerover", seen);
  node.addEventListener("pointerdown", seen);
}

/// Once the scroll view first knows how far it scrolls, it stands with the
/// point at `at` of the content in the middle of the view, or as near the
/// middle as the content reaches. A bound `at` is read once, untracked.
export function centerScroll(node, horizontal, at) {
  const fraction = Math.min(1, Math.max(0, Number(typeof at === "function" ? untrack(at) : at)));
  const observer = new ResizeObserver(() => {
    const length = horizontal ? node.scrollWidth : node.scrollHeight;
    const port = horizontal ? node.clientWidth : node.clientHeight;
    const room = length - port;
    if (room <= 0) return;
    observer.disconnect();
    const value = Math.min(room, Math.max(0, fraction * length - port / 2));
    if (horizontal) node.scrollLeft = value;
    else node.scrollTop = value;
  });
  observer.observe(node);
  for (const child of node.children) observer.observe(child);
}

/// Once the scroll view first knows how far it scrolls, it stands at
/// `at` of that: the point at that fraction of the content at the same
/// fraction of the view.
export function openScroll(node, horizontal, at) {
  const observer = new ResizeObserver(() => {
    const room = horizontal ? node.scrollWidth - node.clientWidth : node.scrollHeight - node.clientHeight;
    if (room <= 0) return;
    observer.disconnect();
    const value = Math.min(1, Math.max(0, at)) * room;
    if (horizontal) node.scrollLeft = value;
    else node.scrollTop = value;
  });
  observer.observe(node);
  for (const child of node.children) observer.observe(child);
}

export function Form(p, ctx, { title, gap, rowHeight, paddingX, paddingY }, children) {
  if (title) pageTitle(ctx, title);
  const node = el("div", { class: "bern-form" });
  if (gap !== undefined) node.style.gap = `${gap}px`;
  if (rowHeight !== undefined) node.style.setProperty("--bern-row-height", `${rowHeight}px`);
  if (paddingX !== undefined) node.style.setProperty("--bern-row-padding-x", `${paddingX}px`);
  if (paddingY !== undefined) node.style.setProperty("--bern-row-padding-y", `${paddingY}px`);
  children(node, { ...ctx, nestedTabs: true });
  // A form fills its column, as a scroll view does, whatever the column's
  // alignment; the rows stay at the form's width.
  p.append(el("div", { class: "bern-form-scroll bern-fill-width bern-fill-height" }, node));
}

export function Section(p, ctx, { title, footer, plain, paddingX, paddingY }, children) {
  const group = el("div", { class: plain ? "bern-group bern-group-plain" : "bern-group" });
  if (paddingX !== undefined) group.style.setProperty("--bern-row-padding-x", `${paddingX}px`);
  if (paddingY !== undefined) group.style.setProperty("--bern-row-padding-y", `${paddingY}px`);
  const node = el("section", { class: "bern-section" });
  if (title) {
    const heading = el("h3", { class: "bern-section-title" });
    bindText(heading, title);
    node.append(heading);
  }
  node.append(group);
  if (footer) {
    const note = el("p", { class: "bern-section-footer" });
    bindText(note, footer);
    node.append(note);
  }
  children(group, { ...ctx, inGroup: true, nestedTabs: true });
  p.append(node);
}

const KEEP_ALIVE_MAX_PAGES = 6;
const KEEP_ALIVE_TRIM_MS = 15000;

function walkElements(root, visit) {
  const stack = [...(root?.children ?? [])];
  while (stack.length) {
    const el = stack.pop();
    if (!el || el.nodeType !== 1) continue;
    visit(el);
    if (el.children?.length) {
      for (let i = el.children.length - 1; i >= 0; i--) stack.push(el.children[i]);
    }
  }
}

function queryOrWalk(root, selector, visit) {
  if (typeof window !== "undefined" && typeof HTMLElement !== "undefined" && root instanceof HTMLElement) {
    const list = root.querySelectorAll(selector);
    for (let i = 0; i < list.length; i++) visit(list[i]);
    return;
  }
  walkElements(root, visit);
}

function suspendKeepAliveSlot(slot) {
  if (typeof document !== "undefined" && document.activeElement && slot.contains?.(document.activeElement)) {
    document.activeElement.blur?.();
  }
  slot.hidden = true;
  slot.inert = true;
  slot.setAttribute("aria-hidden", "true");
  queryOrWalk(slot, "video, [data-bern-suspend]", (node) => {
    const tag = node.tagName?.toUpperCase?.();
    if (tag === "VIDEO" && typeof node.pause === "function" && !node.paused) {
      node._bernPausedByKeepAlive = true;
      node.pause();
    } else if (typeof node._bernSetSuspended === "function") {
      node._bernSetSuspended(true);
    }
  });
}

function trimKeepAliveSlot(entry) {
  if (entry.trimmed || entry.active.peek()) return;
  entry.trimmed = true;
  queryOrWalk(entry.slot, "[data-bern-trim], img", (node) => {
    if (typeof node._bernTrimHidden === "function") {
      node._bernTrimHidden();
    }
    const tag = node.tagName?.toUpperCase?.();
    if (tag === "IMG") {
      const src = node.getAttribute?.("src");
      if (src && !/^(?:data|blob):/i.test(src)) {
        node.dataset.bernDeferredSrc = src;
        node.removeAttribute("src");
      }
    }
  });
}

function resumeKeepAliveSlot(entry) {
  if (entry.trimTimer !== null) {
    clearTimeout(entry.trimTimer);
    entry.trimTimer = null;
  }
  entry.slot.hidden = false;
  entry.slot.inert = false;
  entry.slot.removeAttribute("aria-hidden");
  const wasTrimmed = entry.trimmed;
  entry.trimmed = false;
  const selector = wasTrimmed
    ? "video, [data-bern-suspend], [data-bern-trim], img[data-bern-deferred-src]"
    : "video, [data-bern-suspend]";
  queryOrWalk(entry.slot, selector, (node) => {
    if (typeof node.closest === "function") {
      const hiddenAncestor = node.closest(".bern-keepalive-slot[hidden]");
      if (hiddenAncestor && hiddenAncestor !== entry.slot) return;
    }
    if (wasTrimmed) {
      const tag = node.tagName?.toUpperCase?.();
      if (tag === "IMG" && node.dataset?.bernDeferredSrc) {
        if (!node.getAttribute("src")) {
          node.setAttribute("src", node.dataset.bernDeferredSrc);
        }
        delete node.dataset.bernDeferredSrc;
      }
      if (typeof node._bernRestoreHidden === "function") {
        node._bernRestoreHidden();
      }
    }
    if (node._bernPausedByKeepAlive) {
      delete node._bernPausedByKeepAlive;
      node.play?.().catch?.(() => {});
    } else if (typeof node._bernSetSuspended === "function") {
      node._bernSetSuspended(false);
    }
  });
}

/// Bounded LRU page cache for `Tabs` and top-level `SplitView` detail switches.
/// Hidden pages are isolated with `hidden` + `inert`, pause timers/shortcuts/
/// videos/SVGs, and release large virtualized list items and offscreen decoded
/// images after a delay (or when the document becomes hidden).
function createKeepAliveHost(insertSlot, maxPages = KEEP_ALIVE_MAX_PAGES) {
  const limit = Math.max(1, maxPages);
  const cache = new Map();
  let activeKey = Symbol("none");

  const disposeEntry = (entry) => {
    if (entry.trimTimer !== null) {
      clearTimeout(entry.trimTimer);
      entry.trimTimer = null;
    }
    entry.active.set(false);
    entry.owner.dispose();
    entry.slot.remove();
  };

  const hideKey = (key) => {
    const entry = cache.get(key);
    if (!entry) return;
    entry.active.set(false);
    suspendKeepAliveSlot(entry.slot);
    if (entry.trimTimer !== null) clearTimeout(entry.trimTimer);
    entry.trimTimer = setTimeout(() => {
      entry.trimTimer = null;
      trimKeepAliveSlot(entry);
    }, KEEP_ALIVE_TRIM_MS);
  };

  const evictOverflow = () => {
    for (const [key, entry] of cache) {
      if (cache.size <= limit) break;
      if (key === activeKey) continue;
      cache.delete(key);
      disposeEntry(entry);
    }
  };

  const untrim = registerMemoryTrim(() => {
    for (const [key, entry] of cache) {
      if (key !== activeKey) trimKeepAliveSlot(entry);
    }
  });

  return {
    show(key, build) {
      if (key === activeKey && cache.has(key)) return;
      if (cache.has(activeKey)) hideKey(activeKey);
      if (!build) {
        activeKey = Symbol("none");
        return;
      }
      let entry = cache.get(key);
      if (entry) {
        // Move hit to MRU position.
        cache.delete(key);
        cache.set(key, entry);
        activeKey = key;
        resumeKeepAliveSlot(entry);
        entry.active.set(true);
        return;
      }
      const slot = el("div", { class: "bern-keepalive-slot" });
      const active = cell(true);
      const owner = new Scope(null);
      owner.pageActive = active;
      entry = { slot, owner, active, trimmed: false, trimTimer: null };
      cache.set(key, entry);
      activeKey = key;
      insertSlot(slot);
      within(owner, () => build(slot, active));
      evictOverflow();
    },
    evict(key) {
      const entry = cache.get(key);
      if (!entry) return;
      cache.delete(key);
      if (activeKey === key) activeKey = Symbol("none");
      disposeEntry(entry);
    },
    trimHidden() {
      for (const [key, entry] of cache) {
        if (key !== activeKey) trimKeepAliveSlot(entry);
      }
    },
    dispose() {
      untrim();
      for (const entry of cache.values()) disposeEntry(entry);
      cache.clear();
      activeKey = Symbol("none");
    },
    size() {
      return cache.size;
    },
  };
}

/// Conditional content: `branch()` picks an arm; only a change of arm
/// rebuilds, and the arm's own bindings update in place. When `options.keepAlive`
/// is set (top-level page switches without `appear`/`disappear` transitions),
/// recently visited branches stay cached in a bounded LRU host.
export function When(p, ctx, branch, arms, options = false) {
  const immediate = typeof options === "boolean" ? options : Boolean(options?.immediate);
  const keepAlive = typeof options === "object" && Boolean(options?.keepAlive);
  const region = new Region(p);
  if (keepAlive) {
    const maxPages = typeof options?.maxPages === "number" ? options.maxPages : KEEP_ALIVE_MAX_PAGES;
    const host = createKeepAliveHost((slot) => region.end.before(slot), maxPages);
    const clock = hooks.clock?.() ?? null;
    let current = Symbol("none");
    let first = true;
    effect(() => {
      const next = branch();
      if (next === current) return;
      current = next;
      const animated = !first;
      first = false;
      const arm = arms[next];
      untrack(() => {
        host.show(next, arm ? (slot, pageActive) => {
          const pageCtx = { ...ctx, pageActive };
          structural(animated, () => withClock(clock, () => arm(slot, pageCtx)));
        } : null);
      });
    });
    onCleanup(() => host.dispose());
    return;
  }
  let current = Symbol("none");
  let owner = null;
  let first = true;
  const clock = hooks.clock?.() ?? null;
  effect(() => {
    const next = branch();
    if (next === current) return;
    current = next;
    const animated = !first;
    first = false;
    untrack(() => {
      owner?.dispose();
      region.clear(immediate);
      owner = new Scope(null);
      const arm = arms[next];
      if (arm) {
        within(owner, () => structural(animated, () => withClock(clock, () => region.fill((fragment) => arm(fragment, ctx)))));
      }
    });
  });
  onCleanup(() => owner?.dispose());
}

/// No hidden layout box, live region, focus target or exiting DOM.
export function presentWhen(p, ctx, condition, view) {
  When(p, ctx, () => condition() ? 0 : -1, [view], true);
}

/// Non-interactive theme-aware skeleton placeholder shape.
export function Skeleton(p, ctx, { width, height, fraction, maxWidth, aspect, corner = 8, shape = "rect", baseOpacity = 0.07, pulse = true } = {}) {
  const num = (v) => (typeof v === "function" ? v() : v);
  const node = el("div", {
    class: pulse ? "bern-skeleton bern-skeleton-pulse" : "bern-skeleton",
    "aria-hidden": "true",
  });
  node.style.setProperty("--bern-skeleton-opacity", String(baseOpacity));
  if (shape === "capsule" || shape === "circle") {
    node.style.borderRadius = "9999px";
  } else {
    const r = num(corner);
    if (r !== undefined) node.style.borderRadius = `${Math.max(0, r)}px`;
  }
  const w = num(width);
  const h = num(height);
  if (w !== undefined) {
    node.style.width = `${Math.max(0, w)}px`;
    if (h !== undefined) node.style.height = `${Math.max(0, h)}px`;
    else if (aspect && aspect > 0) node.style.height = `${Math.max(0, w / aspect)}px`;
    else if (shape === "circle") node.style.height = `${Math.max(0, w)}px`;
  } else if (fraction !== undefined) {
    node.classList.add("bern-skeleton-bar");
    const pct = `${(fraction * 100).toFixed(2)}%`;
    const mw = num(maxWidth);
    if (mw !== undefined) {
      node.style.width = `min(${pct}, ${(mw * fraction).toFixed(2)}px)`;
    } else {
      node.style.width = pct;
    }
    node.style.maxWidth = "100%";
    node.style.height = `${Math.max(0, h ?? 12)}px`;
  } else if (aspect && aspect > 0) {
    node.classList.add("bern-fill-width");
    node.style.width = "100%";
    node.style.aspectRatio = String(aspect);
  } else if (h !== undefined) {
    node.classList.add("bern-fill-width");
    node.style.width = "100%";
    node.style.height = `${Math.max(0, h)}px`;
  } else {
    node.classList.add("bern-fill");
    node.style.width = "100%";
    node.style.height = "100%";
  }
  p.append(node);
}

function fadeInNodes(nodes) {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  for (const node of nodes) {
    if (node.nodeType !== 1) continue;
    node.classList.add("bern-skeleton-fade-in");
    node.addEventListener("animationend", () => node.classList.remove("bern-skeleton-fade-in"), { once: true });
  }
}

function markSkeletonNodes(nodes, label) {
  let announced = false;
  for (const node of nodes) {
    if (node.nodeType !== 1) continue;
    node.style.pointerEvents = "none";
    if (!announced) {
      announced = true;
      node.setAttribute("aria-busy", "true");
      node.setAttribute("aria-label", label);
    } else {
      node.setAttribute("aria-hidden", "true");
    }
  }
}

/// Anti-flicker host switching between projected skeleton placeholders and real
/// content: waits 120 ms before revealing the skeleton so fast loads never flash,
/// and fades the real content in over 150 ms once ready.
export function SkeletonHost(p, ctx, active, skeleton, content) {
  const region = new Region(p);
  const clock = hooks.clock?.() ?? null;
  let owner = null;
  let timer = null;
  let started = false;
  let wasActive = false;
  let showingSkeleton = false;
  let disposed = false;

  const clearTimer = () => {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
  };

  effect(() => {
    const now = Boolean(active());
    if (started && wasActive === now) return;
    started = true;
    wasActive = now;
    clearTimer();
    untrack(() => {
      if (now) {
        timer = setTimeout(() => {
          timer = null;
          if (disposed || !wasActive) return;
          showingSkeleton = true;
          owner?.dispose();
          region.clear(true);
          owner = new Scope(null);
          within(owner, () => structural(true, () => withClock(clock, () => {
            const added = [];
            region.fill((fragment) => {
              skeleton(fragment, ctx);
              for (const child of fragment.childNodes) added.push(child);
            });
            markSkeletonNodes(added, tr("bern.query.loading"));
          })));
        }, 120);
      } else {
        const fromSkeleton = showingSkeleton;
        showingSkeleton = false;
        owner?.dispose();
        region.clear(true);
        owner = new Scope(null);
        within(owner, () => structural(fromSkeleton, () => withClock(clock, () => {
          const added = [];
          region.fill((fragment) => {
            content(fragment, ctx);
            for (const child of fragment.childNodes) added.push(child);
          });
          if (fromSkeleton) fadeInNodes(added);
        })));
      }
    });
  });

  onCleanup(() => {
    disposed = true;
    clearTimer();
    owner?.dispose();
  });
}

/// The nodes from `start` to `end`, inclusive.
const nodesBetween = (start, end) => range(start, end);
function range(start, end) {
  const nodes = [];
  for (let node = start; node; node = node.nextSibling) {
    nodes.push(node);
    if (node === end) break;
  }
  return nodes;
}

/// Keyed rows: a row keeps its DOM, controls and state while its key
/// stays; its value is a cell the row's bindings read. Each row is the
/// range between two markers, so rows add no wrapper elements.
export function Each(p, ctx, { items, key, stagger }, row) {
  const region = new Region(p);
  let rows = new Map();
  let first = true;
  // Rows added in one update appear one after another with `stagger`;
  // otherwise they follow the stagger of the container they are in.
  const clock = stagger ? hooks.makeClock?.(stagger) ?? null : hooks.clock?.() ?? null;
  // A staggering list that appears in an update plays its rows in turn.
  if (stagger && clock) clock.play = isUpdating();
  effect(() => {
    const list = items();
    const animated = !first;
    first = false;
    untrack(() => structural(animated, () => withClock(clock, () => {
      const next = new Map();
      for (const item of list) {
        const id = key(item);
        let entry = rows.get(id);
        if (entry) {
          entry.value.set(item);
          rows.delete(id);
        } else {
          const value = cell(item);
          const owner = new Scope(null);
          const fragment = document.createDocumentFragment();
          const start = document.createComment("");
          const end = document.createComment("");
          fragment.append(start);
          const rowKey = () => String(key(value.peek()));
          within(owner, () => row(fragment, { ...ctx, key: rowKey, keys: [...(ctx.keys ?? []), rowKey] }, () => value.get()));
          // The row's element, known by its key: scroll views find their
          // items this way.
          const element = [...fragment.childNodes].find((node) => node.nodeType === 1);
          if (element) {
            element.dataset.bernItem = "";
            element.bernKey = key(item);
          }
          fragment.append(end);
          region.end.before(fragment);
          entry = { value, owner, start, end };
        }
        next.set(id, entry);
      }
      for (const stale of rows.values()) {
        stale.owner.dispose();
        for (const node of range(stale.start, stale.end)) leave(node);
      }
      // Reorder in place: move only rows that are out of position.
      let anchor = region.start;
      for (const entry of next.values()) {
        if (anchor.nextSibling !== entry.start) anchor.after(...range(entry.start, entry.end));
        anchor = entry.end;
      }
      rows = next;
    })));
  });
  onCleanup(() => {
    for (const entry of rows.values()) entry.owner.dispose();
  });
}

/// A `Grid` whose items are one `ForEach`: in a vertical scroll view only
/// the rows near what is in sight are built, one view's height before and
/// after it; the rows above and below stand as space of their height, the
/// height of a row not yet built guessed from the first one built. Outside
/// a scroll view every row is built. A built row keeps its DOM, controls
/// and state while its key stays and it is near the view; `setup` binds the
/// grid's lengths, `outer` its padding.
const LAZY_SYNC_LIMIT = 8;
const LAZY_SLICE_BUDGET_MS = 1.6;
const LAZY_PREFETCH_BEFORE = 0.2;
const LAZY_PREFETCH_AFTER = 1.2;

export function LazyGrid(p, ctx, { minWidth, items, key, align }, setup, outer, row) {
  const node = el("div", { class: "bern-lazy-grid bern-fill-width" });
  const above = el("div", { class: "bern-lazy-space" });
  // A list from a column (`align`): rows keep their own width and stand
  // across it as the column says.
  const body = el("div", { class: `bern-grid bern-fill-width${align ? ` bern-column-list bern-column-list-${align}` : ""}` });
  const below = el("div", { class: "bern-lazy-space" });
  node.append(above, body, below);
  p.append(node);
  // A minimum width bound to state sets the columns itself (`setup`).
  if (minWidth !== undefined) {
    effect(() => body.style.gridTemplateColumns = `repeat(auto-fill, minmax(min(100%, ${Math.max(1, Number(readValue(minWidth)) || 1)}px), 1fr))`);
  }
  length(body, "gap", 8);
  setup?.(body);
  outer?.(node);
  let list = [];
  let keys = [];
  /// Built rows by key: their value cell, scope, markers and element.
  let built = new Map();
  /// Heights of built items by key; the guess for the rest.
  const heights = new Map();
  let guess = 0;
  let width = -1;
  let columns = 1;
  let gap = 0;
  let hiddenTrimmed = false;
  /// Where each row starts, and the whole height.
  let starts = [0];
  let total = 0;
  const scroller = () => {
    const found = node.parentElement?.closest(".bern-scroll");
    return found?.classList.contains("bern-scroll-vertical") ? found : null;
  };
  const measureColumns = () => {
    const style = getComputedStyle(body);
    const inner = body.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
    gap = parseFloat(style.rowGap) || 0;
    if (inner !== width) {
      // Another width wraps text otherwise: heights are measured again.
      width = inner;
      heights.clear();
      guess = 0;
    }
    // As many columns as the browser laid out.
    const tracks = style.gridTemplateColumns.split(" ").filter((track) => track && track !== "none");
    columns = Math.max(1, tracks.length);
  };
  const layout = () => {
    const rows = Math.ceil(keys.length / columns);
    starts = new Array(rows + 1);
    let at = 0;
    for (let r = 0; r < rows; r++) {
      starts[r] = at;
      let tallest = 0;
      for (let i = r * columns; i < Math.min(keys.length, (r + 1) * columns); i++) {
        tallest = Math.max(tallest, heights.get(keys[i]) ?? guess);
      }
      at += tallest + gap;
    }
    starts[rows] = at;
    total = rows ? at - gap : 0;
  };
  /// The first row whose bottom is below `y`.
  const rowAt = (y) => {
    let low = 0;
    let high = starts.length - 1;
    while (low < high) {
      const mid = (low + high) >> 1;
      if (starts[mid + 1] - gap <= y) low = mid + 1;
      else high = mid;
    }
    return low;
  };
  /// Number of leading rows whose items have all been measured with zero height.
  const measuredZeroRows = () => {
    const rows = starts.length - 1;
    for (let r = 0; r < rows; r++) {
      for (let i = r * columns; i < Math.min(keys.length, (r + 1) * columns); i++) {
        const h = heights.get(keys[i]);
        if (h === undefined || h > 0) return r;
      }
    }
    return rows;
  };
  /// The rows to build: those near the view ([-0.2, +1.2] viewport), or all outside a scroll view.
  const wanted = () => {
    const rows = starts.length - 1;
    const batch = Math.max(1, Math.ceil(LAZY_SYNC_LIMIT / columns));
    const first = [0, Math.min(rows, batch)];
    // Not on the page yet: a bounded initial slice until connected.
    if (!node.isConnected) return first;
    const view = scroller();
    if (!view) return [0, rows];
    if (!guess) return [0, Math.min(rows, measuredZeroRows() + batch)];
    const port = view.getBoundingClientRect();
    const top = port.top - above.getBoundingClientRect().top;
    const from = rowAt(Math.max(0, top - port.height * LAZY_PREFETCH_BEFORE));
    const to = Math.min(rows, rowAt(Math.max(0, top + port.height * LAZY_PREFETCH_AFTER)) + 1);
    return [Math.min(from, rows), Math.max(to, Math.min(from, rows))];
  };
  const resize = new ResizeObserver((entries) => {
    let changed = false;
    for (const entry of entries) {
      const id = entry.target.bernLazyKey;
      if (id === undefined || !built.has(id)) continue;
      const height = entry.contentRect?.height ?? entry.target.getBoundingClientRect().height;
      if (heights.get(id) !== height) {
        heights.set(id, height);
        if (!guess && height > 0) guess = height;
        changed = true;
      }
    }
    if (changed) schedule();
  });
  /// The heights of the rows built, as they are laid out now.
  const measureBuilt = () => {
    if (!node.isConnected) return;
    for (const [id, entry] of built) {
      if (!entry.element) {
        const found = nodesBetween(entry.start, entry.end).find((one) => one.nodeType === 1);
        if (found) {
          found.dataset.bernItem = "";
          found.bernLazyKey = id;
          resize.observe(found);
          entry.element = found;
        }
      }
      const height = entry.element?.getBoundingClientRect().height ?? 0;
      heights.set(id, height);
      if (!guess && height > 0) guess = height;
    }
  };
  const show = (syncAll = false) => {
    if (hiddenTrimmed) return;
    // Read phase: batch all layout reads strictly before DOM mutations.
    measureColumns();
    measureBuilt();
    layout();
    const [from, to] = wanted();
    const first = from * columns;
    const last = Math.min(keys.length, to * columns);
    const next = new Map();
    let created = 0;
    let deferred = false;
    const sliceStart = performance.now();
    // Write phase: build visible slice within sync cap and time budget.
    untrack(() => {
      for (let i = first; i < last; i++) {
        const id = keys[i];
        let entry = built.get(id);
        if (entry) {
          built.delete(id);
        } else {
          if (!syncAll && created > 0 && (created >= LAZY_SYNC_LIMIT || (performance.now() - sliceStart) >= LAZY_SLICE_BUDGET_MS)) {
            deferred = true;
            continue;
          }
          const value = cell(list[i]);
          const owner = new Scope(null);
          const fragment = document.createDocumentFragment();
          const start = document.createComment("");
          const end = document.createComment("");
          fragment.append(start);
          const rowKey = () => String(key(value.peek()));
          within(owner, () => row(fragment, { ...ctx, key: rowKey, keys: [...(ctx.keys ?? []), rowKey] }, () => value.get()));
          const element = [...fragment.childNodes].find((one) => one.nodeType === 1);
          if (element) {
            element.dataset.bernItem = "";
            element.bernKey = key(list[i]);
            element.bernLazyKey = id;
            resize.observe(element);
          }
          fragment.append(end);
          body.append(fragment);
          entry = { value, owner, start, end, element };
          created++;
        }
        next.set(id, entry);
      }
      // A row whose item is gone plays its `disappear` where it was; a
      // row only scrolled out of range goes at once.
      const present = new Set(keys);
      for (const [id, stale] of built) {
        if (stale.element) resize.unobserve(stale.element);
        stale.owner.dispose();
        for (const one of nodesBetween(stale.start, stale.end)) present.has(id) ? one.remove() : leave(one);
      }
      // Built rows in the order of the items.
      let anchor = null;
      for (const entry of next.values()) {
        const at = anchor ? anchor.nextSibling : body.firstChild;
        if (at !== entry.start) {
          if (anchor) anchor.after(...nodesBetween(entry.start, entry.end));
          else body.prepend(...nodesBetween(entry.start, entry.end));
        }
        anchor = entry.end;
      }
    });
    built = next;
    above.style.height = `${starts[from] ?? 0}px`;
    below.style.height = `${Math.max(0, total - (starts[to] ?? total) + (to < starts.length - 1 ? gap : 0))}px`;
    if (deferred || (!guess && created > 0)) schedule();
  };
  let pending = 0;
  const schedule = () => {
    if (pending || hiddenTrimmed) return;
    // Once a frame; a hidden page draws no frames, so a timer stands in.
    const run = () => {
      pending = 0;
      show(false);
    };
    pending = document.hidden ? setTimeout(run, 16) : requestAnimationFrame(run);
  };
  node.setAttribute?.("data-bern-trim", "1");
  node._bernTrimHidden = () => {
    hiddenTrimmed = true;
    if (pending) {
      cancelAnimationFrame(pending);
      clearTimeout(pending);
      pending = 0;
    }
    for (const stale of built.values()) {
      if (stale.element) resize.unobserve(stale.element);
      stale.owner.dispose();
      for (const one of nodesBetween(stale.start, stale.end)) one.remove();
    }
    built = new Map();
    above.style.height = `${total}px`;
    below.style.height = "0px";
  };
  node._bernRestoreHidden = () => {
    if (!hiddenTrimmed) return;
    hiddenTrimmed = false;
    schedule();
  };
  effect(() => {
    list = items();
    // A list without rows takes no place, nor a gap, in its column.
    if (align) node.hidden = list.length === 0;
    untrack(() => {
      keys = list.map((item) => String(key(item)));
      // Rows still near the view follow their items' new values.
      for (let i = 0; i < list.length; i++) built.get(keys[i])?.value.set(list[i]);
      show(false);
    });
  });
  // The view it scrolls in, once it is on the page.
  let watched = null;
  const watch = () => {
    const view = scroller();
    if (view === watched) return;
    watched?.removeEventListener("scroll", schedule);
    watched = view;
    view?.addEventListener("scroll", schedule, { passive: true });
    if (view) sized.observe(view);
    schedule();
  };
  const sized = new ResizeObserver(() => {
    watch();
    schedule();
  });
  sized.observe(node);
  /// Brings the row of `key` near the view and gives its element, for a
  /// scroll view's `position` to scroll to.
  node.bernReveal = (wantedKey) => {
    const i = keys.indexOf(String(wantedKey));
    const view = scroller();
    if (i < 0 || !view) return null;
    hiddenTrimmed = false;
    const rowTop = starts[Math.floor(i / columns)] ?? 0;
    view.scrollTop += above.getBoundingClientRect().top + rowTop - view.getBoundingClientRect().top;
    show(true);
    return built.get(keys[i])?.element ?? null;
  };
  onCleanup(() => {
    if (pending) {
      cancelAnimationFrame(pending);
      clearTimeout(pending);
    }
    watched?.removeEventListener("scroll", schedule);
    resize.disconnect();
    sized.disconnect();
    for (const entry of built.values()) entry.owner.dispose();
  });
}

/// A `Row` whose items are one `ForEach`: in a horizontal scroll view only
/// the items near what is in sight are built ([-0.2, +1.2] viewport);
/// the items before and after stand as space of their width, the width of an
/// item not yet built guessed from the first one built. Outside a horizontal
/// scroll view every item is built in bounded time slices.
export function LazyRow(p, ctx, { align, items, key }, setup, outer, item) {
  const node = el("div", { class: "bern-lazy-row" });
  const leading = el("div", { class: "bern-lazy-space" });
  const body = el("div", { class: `bern-stack bern-hstack bern-align-${align ?? "center"}` });
  const trailing = el("div", { class: "bern-lazy-space" });
  node.append(leading, body, trailing);
  p.append(node);
  setup?.(body);
  outer?.(node);
  trackLayout(body, "row");
  let list = [];
  let keys = [];
  /// Built items by key: their value cell, scope, markers and element.
  let built = new Map();
  /// Widths of built items by key; the guess for the rest.
  const widths = new Map();
  let guess = 0;
  let gap = 0;
  let hiddenTrimmed = false;
  /// Where each item starts, and the whole width.
  let starts = [0];
  let total = 0;
  const scroller = () => {
    const found = node.parentElement?.closest(".bern-scroll");
    return found?.classList.contains("bern-scroll-horizontal") ? found : null;
  };
  const measureGap = () => {
    const style = getComputedStyle(body);
    gap = parseFloat(style.columnGap || style.gap) || parseFloat(body.style.gap) || 0;
  };
  const layout = () => {
    starts = new Array(keys.length + 1);
    let at = 0;
    for (let i = 0; i < keys.length; i++) {
      starts[i] = at;
      at += (widths.get(keys[i]) ?? guess) + gap;
    }
    starts[keys.length] = at;
    total = keys.length ? at - gap : 0;
  };
  /// The first item whose trailing edge is past `x`.
  const itemAt = (x) => {
    let low = 0;
    let high = starts.length - 1;
    while (low < high) {
      const mid = (low + high) >> 1;
      if (starts[mid + 1] - gap <= x) low = mid + 1;
      else high = mid;
    }
    return low;
  };
  /// Number of leading items that have all been measured with zero width.
  const measuredZeroItems = () => {
    for (let i = 0; i < keys.length; i++) {
      const w = widths.get(keys[i]);
      if (w === undefined || w > 0) return i;
    }
    return keys.length;
  };
  /// The items to build: those near the view ([-0.2, +1.2] viewport), or all outside a horizontal scroll view.
  const wanted = () => {
    const count = keys.length;
    const initial = [0, Math.min(count, LAZY_SYNC_LIMIT)];
    // Not on the page yet: a bounded initial slice until connected.
    if (!node.isConnected) return initial;
    const view = scroller();
    if (!view) return [0, count];
    const viewWidth = view.clientWidth || view.getBoundingClientRect().width;
    if (!viewWidth) return initial;
    if (!guess) return [0, Math.min(count, measuredZeroItems() + LAZY_SYNC_LIMIT)];
    const offset = Math.max(0, (view.scrollLeft || 0) - (leading.offsetLeft || 0));
    const from = itemAt(Math.max(0, offset - viewWidth * LAZY_PREFETCH_BEFORE));
    const to = Math.min(count, itemAt(Math.max(0, offset + viewWidth * LAZY_PREFETCH_AFTER)) + 1);
    return [Math.min(from, count), Math.max(to, Math.min(from, count))];
  };
  const resize = new ResizeObserver((entries) => {
    let changed = false;
    for (const entry of entries) {
      const id = entry.target.bernLazyKey;
      if (id === undefined || !built.has(id)) continue;
      const width = entry.contentRect?.width ?? entry.target.getBoundingClientRect().width;
      if (widths.get(id) !== width) {
        widths.set(id, width);
        if (!guess && width > 0) guess = width;
        changed = true;
      }
    }
    if (changed) schedule();
  });
  /// The widths of the items built, as they are laid out now.
  const measureBuilt = () => {
    if (!node.isConnected) return;
    for (const [id, entry] of built) {
      if (!entry.element) {
        const found = nodesBetween(entry.start, entry.end).find((one) => one.nodeType === 1);
        if (found) {
          found.dataset.bernItem = "";
          found.bernLazyKey = id;
          resize.observe(found);
          entry.element = found;
        }
      }
      const width = entry.element?.getBoundingClientRect().width ?? 0;
      widths.set(id, width);
      if (!guess && width > 0) guess = width;
    }
  };
  const show = (syncAll = false) => {
    if (hiddenTrimmed) return;
    // Read phase: batch all layout reads strictly before DOM mutations.
    measureGap();
    measureBuilt();
    layout();
    const [from, to] = wanted();
    const next = new Map();
    let created = 0;
    let deferred = false;
    const sliceStart = performance.now();
    // Write phase: build visible slice within sync cap and time budget.
    untrack(() => {
      for (let i = from; i < to; i++) {
        const id = keys[i];
        let entry = built.get(id);
        if (entry) {
          built.delete(id);
        } else {
          if (!syncAll && created > 0 && (created >= LAZY_SYNC_LIMIT || (performance.now() - sliceStart) >= LAZY_SLICE_BUDGET_MS)) {
            deferred = true;
            continue;
          }
          const value = cell(list[i]);
          const owner = new Scope(null);
          const fragment = document.createDocumentFragment();
          const start = document.createComment("");
          const end = document.createComment("");
          fragment.append(start);
          const itemKey = () => String(key(value.peek()));
          within(owner, () => item(fragment, { ...ctx, key: itemKey, keys: [...(ctx.keys ?? []), itemKey] }, () => value.get()));
          const element = [...fragment.childNodes].find((one) => one.nodeType === 1);
          if (element) {
            element.dataset.bernItem = "";
            element.bernKey = key(list[i]);
            element.bernLazyKey = id;
            resize.observe(element);
          }
          fragment.append(end);
          body.append(fragment);
          entry = { value, owner, start, end, element };
          created++;
        }
        next.set(id, entry);
      }
      // An item whose key is gone plays its `disappear` where it was; an
      // item only scrolled out of range goes at once.
      const present = new Set(keys);
      for (const [id, stale] of built) {
        if (stale.element) resize.unobserve(stale.element);
        stale.owner.dispose();
        for (const one of nodesBetween(stale.start, stale.end)) present.has(id) ? one.remove() : leave(one);
      }
      // Built items in the order of the list.
      let anchor = null;
      for (const entry of next.values()) {
        const at = anchor ? anchor.nextSibling : body.firstChild;
        if (at !== entry.start) {
          if (anchor) anchor.after(...nodesBetween(entry.start, entry.end));
          else body.prepend(...nodesBetween(entry.start, entry.end));
        }
        anchor = entry.end;
      }
    });
    built = next;
    leading.style.width = `${Math.min(total, starts[from] ?? 0)}px`;
    trailing.style.width = `${Math.max(0, total - (starts[to] ?? total) + (to < starts.length - 1 ? gap : 0))}px`;
    // Defer initial width measurement to next frame instead of forcing synchronous reflow after DOM append.
    if (deferred || (!guess && created > 0)) schedule();
  };
  let pending = 0;
  const schedule = () => {
    if (pending || hiddenTrimmed) return;
    const run = () => {
      pending = 0;
      show(false);
    };
    pending = document.hidden ? setTimeout(run, 16) : requestAnimationFrame(run);
  };
  node.setAttribute?.("data-bern-trim", "1");
  node._bernTrimHidden = () => {
    hiddenTrimmed = true;
    if (pending) {
      cancelAnimationFrame(pending);
      clearTimeout(pending);
      pending = 0;
    }
    for (const stale of built.values()) {
      if (stale.element) resize.unobserve(stale.element);
      stale.owner.dispose();
      for (const one of nodesBetween(stale.start, stale.end)) one.remove();
    }
    built = new Map();
    leading.style.width = `${total}px`;
    trailing.style.width = "0px";
  };
  node._bernRestoreHidden = () => {
    if (!hiddenTrimmed) return;
    hiddenTrimmed = false;
    schedule();
  };
  effect(() => {
    list = items();
    untrack(() => {
      keys = list.map((one) => String(key(one)));
      for (let i = 0; i < list.length; i++) built.get(keys[i])?.value.set(list[i]);
      show(false);
    });
  });
  let watched = null;
  const watch = () => {
    const view = scroller();
    if (view === watched) return;
    watched?.removeEventListener("scroll", schedule);
    watched = view;
    view?.addEventListener("scroll", schedule, { passive: true });
    if (view) sized.observe(view);
    schedule();
  };
  const sized = new ResizeObserver(() => {
    watch();
    schedule();
  });
  sized.observe(node);
  watch();
  /// Brings the item of `key` near the view and gives its element, for a
  /// scroll view's `position` to scroll to.
  node.bernReveal = (wantedKey) => {
    const i = keys.indexOf(String(wantedKey));
    const view = scroller();
    if (i < 0 || !view) return null;
    hiddenTrimmed = false;
    const itemLeft = starts[i] ?? 0;
    view.scrollLeft = itemLeft + (leading.offsetLeft || 0);
    show(true);
    return built.get(keys[i])?.element ?? null;
  };
  onCleanup(() => {
    if (pending) {
      cancelAnimationFrame(pending);
      clearTimeout(pending);
    }
    watched?.removeEventListener("scroll", schedule);
    resize.disconnect();
    sized.disconnect();
    for (const entry of built.values()) entry.owner.dispose();
  });
}

/// The element of the item of `key` in a lazy grid or lazy row of `scroll`,
/// built and brought near the view for it.
export function revealLazy(scroll, wantedKey) {
  for (const lazy of scroll.querySelectorAll(".bern-lazy-grid, .bern-lazy-row")) {
    if (lazy.closest(".bern-scroll") !== scroll) continue;
    const found = lazy.bernReveal?.(wantedKey);
    if (found) return found;
  }
  return null;
}

export function List(p, ctx, children) {
  const node = el("div", { class: "bern-list" });
  children(node, ctx);
  p.append(node);
}

export function previewVisibleCount(total, height, itemHeight, gap = 0, moreHeight = 22) {
  if (!total || !Number.isFinite(height) || height <= 0 || !Number.isFinite(itemHeight) || itemHeight <= 0) return 0;
  gap = Math.max(0, gap); moreHeight = Math.max(0, moreHeight);
  if (total * itemHeight + (total - 1) * gap <= height) return total;
  return Math.min(total, Math.max(0, Math.floor((height - moreHeight) / (itemHeight + gap))));
}

// Keep omitted rows out of Each, so their images are never created. No rows
// mount before the viewport has been measured.
export function PreviewList(p, ctx, { items, key, itemHeight, gap = 0, moreHeight = 22 }, row) {
  const node = el("div", { class: "bern-preview-list bern-fill-height bern-fill-width" });
  const rows = el("div", { class: "bern-preview-rows" });
  const more = el("span", { class: "bern-preview-more" });
  node.style.setProperty("--bern-preview-gap", `${Math.max(0, gap)}px`);
  node.style.setProperty("--bern-preview-item-height", `${itemHeight}px`);
  more.style.height = `${Math.max(0, moreHeight)}px`;
  const height = cell(0);
  const visible = () => previewVisibleCount(items().length, height.get(), itemHeight, gap, moreHeight);
  Each(rows, ctx, { items: () => items().slice(0, visible()), key }, (p, ctx, item) => {
    const holder = el("div", { class: "bern-preview-row" });
    row(holder, ctx, item);
    p.append(holder);
  });
  effect(() => {
    const remaining = items().length - visible();
    more.hidden = remaining <= 0 || height.get() < moreHeight;
    more.textContent = `+${remaining}`;
  });
  node.append(rows, more);
  p.append(node);
  const resize = new ResizeObserver(([entry]) => height.set(entry.contentRect.height));
  resize.observe(node);
  onCleanup(() => resize.disconnect());
}

/// A sidebar and detail split. On narrow windows the sidebar is the first
/// page and choosing a destination shows the detail with a back button.
export function SplitView(p, ctx, spec, detail) {
  const { selection, sections, search, id, selectedLabel } = spec;
  const showingDetail = cell(false);
  const list = el("div", { class: "bern-sidebar-list", role: "listbox", tabindex: "0" });
  const sidebar = el("nav", { class: "bern-sidebar" });
  if (search) {
    const holder = el("div", { class: "bern-sidebar-search" });
    search(holder, ctx);
    sidebar.append(holder);
  }
  sidebar.append(list);
  const items = [];
  for (const section of sections) {
    const group = el("div", { class: "bern-sidebar-section", role: "group" });
    if (section.title) {
      const heading = el("div", { class: "bern-sidebar-heading" });
      bindText(heading, section.title);
      group.append(heading);
    }
    for (const item of section.items) {
      const text = el("span");
      bindText(text, item.label);
      const option = el("div", { class: "bern-sidebar-item", role: "option" }, item.icon ? icon(item.icon, 16) : null, text);
      option.addEventListener("click", () => {
        selection.set(item.value);
        showingDetail.set(true);
      });
      items.push({ item, option });
      group.append(option);
    }
    list.append(group);
  }
  effect(() => {
    const value = selection.get();
    for (const { item, option } of items) option.setAttribute("aria-selected", eq(item.value, value) ? "true" : "false");
  });
  list.addEventListener("keydown", (event) => {
    const index = items.findIndex(({ item }) => eq(item.value, selection.peek()));
    const move = { ArrowDown: 1, ArrowUp: -1, Home: -Infinity, End: Infinity }[event.key];
    if (move === undefined) return;
    event.preventDefault();
    const next = Math.min(items.length - 1, Math.max(0, move === -Infinity ? 0 : move === Infinity ? items.length - 1 : index + move));
    selection.set(items[next].item.value);
  });
  const select = (name) => {
    const found = items.find(({ item }) => item.name === name);
    if (!found) return false;
    selection.set(found.item.value);
    showingDetail.set(true);
    return true;
  };
  if (id) {
    mark(list, ctx, id);
    control(ctx, {
      target: () => target(ctx, id), role: "sidebar", label: selectedLabel,
      actions: { select, value: () => items.find(({ item }) => eq(item.value, selection.peek()))?.item.name ?? null },
    });
  }
  const inner = { ...ctx, page: page() };
  const header = pageHeader(inner, selectedLabel, true);
  const back = el("button", { class: "bern-icon-button bern-split-back", type: "button" }, icon("chevron.left", 18));
  bindAttr(back, "aria-label", () => tr("bern.navigation.back"));
  back.addEventListener("click", () => showingDetail.set(false));
  header.prepend(back);
  const body = el("div", { class: "bern-detail-body" });
  const column = el("div", { class: "bern-detail" }, header, body);
  detail(body, inner);
  const node = el("div", { class: "bern-split" }, sidebar, column);
  effect(() => node.classList.toggle("bern-split-detail", showingDetail.get()));
  p.append(node);
}

/// Push navigation over a typed route path; the top route's destination
/// replaces the content and the page header offers back.
export function Navigation(p, ctx, { id, path, reset }, content, destination) {
  // Watch owns this subscription, compares keys structurally and keeps the
  // path write untracked. Clear before mounting any root or destination.
  if (reset !== undefined) Watch(p, ctx, { value: reset }, () => path.set([]));
  const depth = () => path.get().length;
  const back = () => {
    const routes = path.peek();
    if (!routes.length) return false;
    path.set(routes.slice(0, -1));
    return true;
  };
  const inner = { ...ctx, path };
  const parentActive = ctx.navActive;
  const rootCtx = {
    ...inner,
    navActive: () => (parentActive ? parentActive() : true) && path.get().length === 0,
  };
  // The root page stays mounted under pushed destinations, so its
  // subscriptions, players and scroll position survive going back.
  const root = el("div", { class: "bern-nav-page bern-fill-width bern-fill-height", tabindex: "-1" });
  const top = el("div", { class: "bern-nav-page bern-fill-width bern-fill-height", tabindex: "-1" });
  top.addEventListener("keydown", (event) => {
    const escape = event.key === "Escape" && !event.isComposing;
    if ((escape || (event.altKey && event.key === "ArrowLeft")) && !event.defaultPrevented && back()) {
      event.preventDefault();
    }
  });
  p.append(root, top);
  content(root, rootCtx);
  const region = new Region(top);
  let shown = 0;
  let owner = null;
  // Focus moves into a pushed page and, going back, returns to what was
  // focused when that page was pushed.
  const returns = [];
  let mounted = false;
  effect(() => {
    const routes = path.get();
    root.hidden = routes.length > 0;
    top.hidden = routes.length === 0;
    if (routes.length === shown && routes.length === 0) {
      mounted = true;
      return;
    }
    const deeper = routes.length > shown;
    const shallower = routes.length < shown;
    if (deeper) returns.push(document.activeElement);
    shown = routes.length;
    if (mounted && (deeper || shallower)) {
      const back = shallower ? returns[routes.length] : null;
      if (shallower) returns.length = routes.length;
      requestAnimationFrame(() => {
        if (back?.isConnected && !back.closest("[hidden]")) back.focus({ preventScroll: true });
        else (routes.length ? top : root).focus({ preventScroll: true });
      });
    }
    untrack(() => {
      owner?.dispose();
      region.clear();
      owner = null;
      if (routes.length === 0) return;
      owner = new Scope(null);
      within(owner, () => {
        if (ctx.page) stackPush(ctx.page.backs, back);
        const route = routes[routes.length - 1];
        region.fill((fragment) => destination(fragment, inner, () => route));
      });
    });
    mounted = true;
  });
  onCleanup(() => owner?.dispose());
  if (id) {
    control(ctx, {
      target: () => target(ctx, id), role: "navigation", label: () => "",
      actions: { back, value: () => String(path.peek().length) },
    });
  }
  return depth;
}

export function NavLink(p, ctx, { id, route, label }, children) {
  const node = el("a", { class: "bern-navlink bern-fill-width", href: "#", role: "link" });
  const content = el("span", { class: "bern-navlink-content" });
  children(content, ctx);
  node.append(content, icon("chevron.right", 14));
  const activate = () => {
    if (ctx.path) ctx.path.set([...ctx.path.peek(), route()]);
  };
  node.addEventListener("click", (event) => {
    event.preventDefault();
    activate();
  });
  mark(node, ctx, id);
  if (ctx.path) {
    control(ctx, { target: () => target(ctx, id), role: "link", label, actions: { activate } });
  }
  p.append(node);
}

/// Underline tabs whose tabs may come and go with `if`, `match` and
/// `ForEach`: the children build into the tab bar, where each `Tab` puts
/// its button and takes part while it is mounted. When the selected tab
/// disappears, the selection moves to `fallback` or the first tab left. At
/// a wide dialog's root they become a vertical navigation beside the
/// content.
export function Tabs(p, ctx, { id, selection, fallback, accessory }, children) {
  const bar = el("div", { class: "bern-tabbar", role: "tablist" });
  const panels = el("div", { class: "bern-tabpanels", role: "tabpanel" });
  const node = el("div", { class: "bern-tabs" }, bar, panels);
  // `TabAccessory`: a raised bar under the pages, kept while it is shown.
  if (accessory) {
    const strip = el("div", { class: "bern-tab-accessory" });
    node.append(strip);
    accessory.build(strip, ctx);
    if (accessory.shown) effect(() => { strip.hidden = !accessory.shown(); });
  }
  const registry = { items: cell([]), selection };
  children(bar, { ...ctx, tabs: registry });
  /// Mounted tabs in the order their buttons show.
  const ordered = () => {
    const items = registry.items.peek();
    return [...bar.children].flatMap((button) => items.filter((item) => item.button === button));
  };
  bar.addEventListener("keydown", (event) => {
    const items = ordered();
    const index = items.findIndex((item) => item.button === event.target);
    const vertical = node.classList.contains("bern-tabs-vertical") || node.classList.contains("bern-tabs-rail");
    const keys = vertical ? { ArrowDown: 1, ArrowUp: -1 } : { ArrowRight: 1, ArrowLeft: -1 };
    const move = { ...keys, Home: -Infinity, End: Infinity }[event.key];
    if (index < 0 || move === undefined) return;
    event.preventDefault();
    const at = move === -Infinity ? 0 : move === Infinity ? items.length - 1 : (index + move + items.length) % items.length;
    selection.set(items[at].value);
    items[at].button.focus();
  });
  // A selection without a mounted tab moves on, once the update that
  // removed it has mounted whatever replaces it.
  let live = true;
  onCleanup(() => { live = false; });
  const settle = () => {
    const shown = registry.items.peek();
    if (!live || !shown.length || shown.some((item) => eq(item.value, selection.peek()))) return;
    const back = fallback !== undefined && shown.find((item) => eq(item.value, fallback));
    selection.set((back || ordered()[0]).value);
  };
  effect(() => {
    registry.items.get();
    selection.get();
    queueMicrotask(settle);
  });
  if (ctx.win?.dialog) {
    const observer = new ResizeObserver(() => {
      const content = node.parentElement;
      const vertical = !!content?.classList.contains("bern-window-content") && content.clientWidth >= 640;
      node.classList.toggle("bern-tabs-vertical", vertical);
      bar.setAttribute("aria-orientation", vertical ? "vertical" : "horizontal");
    });
    observer.observe(node);
    onCleanup(() => observer.disconnect());
  }
  const keepAlive = createKeepAliveHost((slot) => panels.append(slot), KEEP_ALIVE_MAX_PAGES);
  registry.evict = (tabEntry) => keepAlive.evict(tabEntry);
  let shown = null;
  effect(() => {
    const value = selection.get();
    const tab = registry.items.get().find((candidate) => eq(candidate.value, value));
    if (tab === shown) return;
    shown = tab;
    untrack(() => {
      keepAlive.show(tab, tab ? (slot, pageActive) => {
        tab.build(slot, { ...tab.ctx, pageActive, nestedTabs: true });
      } : null);
    });
  });
  onCleanup(() => keepAlive.dispose());
  if (id) {
    mark(bar, ctx, id);
    const selected = (value) => registry.items.get().find((tab) => eq(tab.value, value));
    control(ctx, {
      target: () => target(ctx, id), role: "tabs", label: () => selected(selection.get())?.label() ?? "",
      actions: {
        select: (name) => {
          const tab = registry.items.peek().find((candidate) => candidate.name === name);
          if (!tab) return false;
          selection.set(tab.value);
          return true;
        },
        value: () => untrack(() => selected(selection.peek()))?.name ?? null,
      },
    });
  }
  p.append(node);
  // Top-level shell tabs on phones place the bar along the bottom in portrait
  // and switch to a compact leading rail in short landscape viewports.
  if (ctx.win && !ctx.win.dialog && !ctx.win.floating && !ctx.nestedTabs) {
    const isNested = () => Boolean(node.closest?.(".bern-modal, .bern-bottom-sheet, .bern-popover-panel, .bern-group, .bern-form, .bern-tabpanels"));
    const applyShellLayout = (compact, short, tv) => {
      const shell = !tv && !isNested();
      const rail = shell && short;
      const bottom = shell && !short && compact;
      node.classList.toggle("bern-tabs-rail", rail);
      node.classList.toggle("bern-tabs-bottom", bottom);
      if (rail) bar.setAttribute("aria-orientation", "vertical");
      else if (bottom) bar.setAttribute("aria-orientation", "horizontal");
      else bar.removeAttribute("aria-orientation");
    };
    effect(() => {
      applyShellLayout(
        Boolean(ctx.win.compact?.get()),
        Boolean(ctx.win.short?.get()),
        Boolean(ctx.win.tv?.get()),
      );
    });
    queueMicrotask(() => {
      if (!live) return;
      applyShellLayout(
        Boolean(ctx.win.compact?.peek()),
        Boolean(ctx.win.short?.peek()),
        Boolean(ctx.win.tv?.peek()),
      );
    });
  }
}

/// One tab of the `Tabs` around it: its button where it is written, part
/// of the tabs while mounted. Its page is built while it is selected.
export function Tab(p, ctx, { value, name, label, icon: glyph, iconOnly, build }) {
  const registry = ctx.tabs;
  if (!registry) return;
  // `display: icon`: the icon alone, the label its name and tooltip.
  const alone = iconOnly && glyph;
  const text = alone ? null : el("span");
  if (text) bindText(text, label);
  const button = el("button", { class: `bern-tab${alone ? " bern-tab-icon-only" : ""}`, type: "button", role: "tab" }, glyph ? icon(glyph, 16) : null, text);
  if (alone) {
    bindAttr(button, "aria-label", label);
    bindAttr(button, "title", label);
  }
  button.addEventListener("click", () => registry.selection.set(value));
  effect(() => {
    const selected = eq(registry.selection.get(), value);
    button.setAttribute("aria-selected", selected ? "true" : "false");
    button.tabIndex = selected ? 0 : -1;
  });
  const entry = { value, name, label, build, ctx, button };
  registry.items.set([...registry.items.peek(), entry]);
  onCleanup(() => {
    registry.evict?.(entry);
    registry.items.set(registry.items.peek().filter((item) => item !== entry));
  });
  p.append(button);
}

/// Chooses one layout by the available width, or the `tv` layout on a
/// television. Engine state and session drafts live outside the view tree,
/// so switching keeps them; focus moves to the control with the same
/// identity in the new layout.
const SIZES = ["compact", "medium", "expanded", "large"];

/// Whether the page runs on a television: the browsers of television
/// platforms name them in their user agent.
export const television = typeof navigator !== "undefined"
  && /SMART-TV|SmartTV|Tizen|Web0S|webOS\.TV|HbbTV|CrKey|GoogleTV|Android TV|AFT[A-Z]|BRAVIA|Roku|AppleTV/i.test(navigator.userAgent ?? "");
// The stylesheet gives text styles their television sizes under this class.
if (television) globalThis.document?.documentElement?.classList.add("bern-television");

/// The size of a width by the breakpoints of `[layouts]`.
export function sizeOf(width, breakpoints) {
  if (width < breakpoints.compact) return "compact";
  if (breakpoints.medium && width < breakpoints.medium) return "medium";
  if (!breakpoints.expanded || width < breakpoints.expanded) return "expanded";
  return "large";
}

/// The width and height a window of `kind` gets in the desktop's `room`
/// before it is laid out: the page fills the room, a dialog takes its
/// declared size within it and a floating window its frame or declared
/// size; on a narrow desktop both fill it, as their styles do.
export function windowRoom(kind, { frame, maximized }, room, narrow) {
  if (narrow || kind.presentation === "page" || (kind.presentation === "floating" && maximized)) {
    return [room.width, room.height];
  }
  const [width, height] = kind.presentation === "dialog"
    ? [kind.width ?? 560, kind.height ?? room.height]
    : [frame?.width ?? kind.width ?? 640, frame?.height ?? kind.height ?? 480];
  return [Math.min(width, room.width), Math.min(height, room.height)];
}

/// The layout a size shows: its own, else the next larger declared one,
/// else the next smaller.
function layoutFor(size, layouts) {
  if (layouts[size]) return size;
  const at = SIZES.indexOf(size);
  return [...SIZES.slice(at + 1), ...SIZES.slice(0, at).reverse()].find((name) => layouts[name]);
}

export function Adaptive(p, ctx, { id, breakpoints, layouts }) {
  const node = el("div", { class: "bern-adaptive" });
  trackLayout(node, "column");
  // Until it has measured the room it is given, the window's width stands
  // in: the room is no wider, so a layout built as a phone's window opens,
  // or inserted into it later, is the phone's from its first build.
  const size = cell(sizeOf(ctx.win?.width || globalThis.innerWidth || Infinity, breakpoints));
  const observer = new ResizeObserver(() => {
    // A hidden container has no width to judge by; keep the last size.
    if (!node.getClientRects().length) return;
    size.set(sizeOf(node.clientWidth, breakpoints));
  });
  observer.observe(node);
  onCleanup(() => observer.disconnect());
  const region = new Region(node);
  let owner = null;
  let shown = null;
  effect(() => {
    const current = television && layouts.tv ? "tv" : layoutFor(size.get(), layouts);
    if (current === shown) return;
    shown = current;
    untrack(() => {
      const focused = node.contains(document.activeElement)
        ? document.activeElement.closest("[data-bern-target]")?.getAttribute("data-bern-target")
        : null;
      owner?.dispose();
      region.clear();
      owner = new Scope(null);
      within(owner, () => region.fill((fragment) => layouts[current](fragment, ctx)));
      if (focused) {
        // A control inside a closed menu is reached through its button.
        const next = node.querySelector(`[data-bern-target="${CSS.escape(focused)}"]`);
        const closed = next?.closest("[popover]:not(:popover-open)");
        (closed ? node.querySelector(`[popovertarget="${closed.id}"]`) : next)?.focus();
      }
    });
  });
  onCleanup(() => owner?.dispose());
  if (id) {
    control(ctx, {
      target: () => target(ctx, id), role: "adaptive", label: () => "",
      actions: { value: () => (television && layouts.tv ? "tv" : size.peek()) },
    });
  }
  p.append(node);
}

/// A menu button (WAI-ARIA APG Menu Button): the menu is a popover in the
/// top layer and takes focus while open. Each item runs its command through
/// the same closure external entries activate, open or not.
export function Menu(p, ctx, { id, label, icon: name, style, shape, height, bold = false, placement = null, hideDisabled = false }, items) {
  const menuId = `bern-menu-${++fieldSequence}`;
  const text = el("span");
  bindText(text, label);
  // In a toolbar a menu with an icon shows only the icon; an icon-less
  // `Menu(style: icon)` shows a plain text trigger without a chevron.
  const iconOnly = Boolean(name) && (ctx.inToolbar || style === "icon");
  const plainText = !name && style === "icon";
  const trigger = el("button", {
    class: iconOnly
      ? "bern-icon-button bern-menu-button"
      : plainText
        ? "bern-button bern-button-plain bern-menu-button bern-menu-text-only"
        : "bern-button bern-button-standard bern-menu-button",
    type: "button",
    "aria-haspopup": "menu", "aria-expanded": "false", "aria-controls": menuId, popovertarget: menuId,
  }, name ? icon(name, 16) : null, iconOnly ? null : text, (iconOnly || plainText) ? null : icon("chevron.down", 16));
  if (bold) trigger.classList.add("bern-menu-bold");
  if (iconOnly) {
    bindAttr(trigger, "aria-label", label);
    bindAttr(trigger, "title", label);
  }
  if (!iconOnly) controlShape(trigger, shape, height);
  const list = el("div", { class: "bern-menu", role: "menu", id: menuId, popover: "auto" });
  dismissPopoverOnOutsidePress(list, trigger);
  bindAttr(list, "aria-label", label);
  // Keep lightweight control registrations active so CLI and shortcuts can
  // activate menu items without building menu DOM until the popover opens.
  // `items` may be a static array or a factory `() => [...]` for dynamic menus.
  const dynamic = typeof items === "function";
  const resolveItems = dynamic ? () => (items(ctx) ?? []) : () => (items ?? []);
  const registerItems = (listItems) => {
    for (const item of listItems) {
      if (!item) continue;
      const itemCtx = item.ctx ?? ctx;
      const isEnabled = enabledOf(item.enabled);
      control(itemCtx, {
        target: () => target(itemCtx, item.id), role: "button", label: item.label, enabled: isEnabled,
        actions: {
          activate: item.action,
          ...(item.checked ? { value: () => (item.checked() ? "checked" : "unchecked") } : {}),
          ...(item.setFile ? { setFile: item.setFile, fileKinds: item.fileKinds } : {}),
        },
      });
      if (item.shortcut && item.action) {
        hooks.shortcut?.(
          item.shortcut,
          () => {
            if (list.matches(":popover-open")) list.hidePopover();
            untrack(() => item.action());
          },
          () => Boolean(untrack(isEnabled)),
        );
      }
    }
  };
  const pageActive = scope?.pageActive ?? ctx?.pageActive ?? null;
  let regOwner = null;
  if (dynamic) {
    effect(() => {
      const current = resolveItems();
      regOwner?.dispose();
      regOwner = new Scope(null);
      regOwner.pageActive = pageActive;
      untrack(() => within(regOwner, () => registerItems(current)));
    });
  } else {
    registerItems(items ?? []);
  }
  let menuOwner = null;
  let buttons = [];
  const mountItems = () => {
    if (menuOwner) return;
    menuOwner = new Scope(null);
    buttons = [];
    untrack(() => within(menuOwner, () => {
      const fragment = document.createDocumentFragment();
      for (const item of resolveItems()) {
        if (!item) {
          fragment.append(el("div", { class: "bern-menu-separator", role: "separator" }));
          continue;
        }
        const itemCtx = item.ctx ?? ctx;
        const itemText = el("span", { class: "bern-menu-text" });
        bindText(itemText, item.label);
        const check = item.checked ? icon("checkmark", 16) : null;
        if (check) check.classList.add("bern-menu-check");
        const button = el("button", {
          class: `bern-menu-item${item.role === "destructive" ? " bern-destructive" : ""}`, type: "button",
          role: item.checked ? "menuitemcheckbox" : "menuitem", tabindex: "-1",
        }, item.icon ? icon(item.icon, 16) : null, itemText, check);
        const isEnabled = enabledOf(item.enabled);
        effect(() => {
          button.disabled = !isEnabled();
          if (hideDisabled) button.style.display = button.disabled ? "none" : "";
          if (item.checked) button.setAttribute("aria-checked", item.checked() ? "true" : "false");
        });
        mark(button, itemCtx, item.id);
        button.addEventListener("click", () => {
          list.hidePopover();
          trigger.focus();
          item.action();
        });
        button.addEventListener("pointermove", () => {
          if (!button.disabled && document.activeElement !== button) button.focus();
        });
        fragment.append(button);
        buttons.push(button);
      }
      list.append(fragment);
    }));
  };
  const unmountItems = () => {
    menuOwner?.dispose();
    menuOwner = null;
    buttons = [];
    list.replaceChildren();
  };
  const enabled = () => buttons.filter((button) => !button.disabled);
  const focusAt = (index) => {
    const available = enabled();
    if (!available.length) return;
    available[(index + available.length) % available.length].focus();
  };
  let focusLast = false;
  list.addEventListener("beforetoggle", (event) => {
    const open = event.newState === "open";
    trigger.setAttribute("aria-expanded", open ? "true" : "false");
    if (open) {
      mountItems();
      placePopover(list, trigger, placement);
    } else {
      unmountItems();
    }
  });
  list.addEventListener("toggle", (event) => {
    if (event.newState === "open") focusAt(focusLast ? -1 : 0);
    focusLast = false;
  });
  trigger.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      focusLast = event.key === "ArrowUp";
      list.showPopover();
    }
  });
  list.addEventListener("keydown", (event) => {
    const available = enabled();
    const at = available.indexOf(document.activeElement);
    const move = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: available.length - 1 }[event.key];
    if (move !== undefined) {
      event.preventDefault();
      focusAt(move);
    } else if (event.key === "Escape") {
      // Handled here, so an enclosing dialog does not also close.
      event.preventDefault();
      list.hidePopover();
      trigger.focus();
    } else if (event.key === "Tab") {
      list.hidePopover();
    } else if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
      const letter = event.key.toLowerCase();
      const from = Math.max(at, 0);
      for (let step = 1; step <= available.length; step++) {
        const candidate = available[(from + step) % available.length];
        if (candidate.textContent.trim().toLowerCase().startsWith(letter)) {
          candidate.focus();
          break;
        }
      }
    }
  });
  onCleanup(() => {
    if (list.matches(":popover-open")) list.hidePopover();
    unmountItems();
    regOwner?.dispose();
    regOwner = null;
  });
  mark(trigger, ctx, id);
  control(ctx, {
    target: () => target(ctx, id), role: "menu", label,
    actions: { value: () => (list.matches(":popover-open") ? "open" : "closed") },
  });
  const holder = el("div", { class: "bern-menu-wrap" }, trigger, list);
  p.append(ctx.inGroup && !ctx.inToolbar ? el("div", { class: "bern-row bern-row-button" }, holder) : holder);
}

/// Rows of data in columns: a `table` of role `grid`. The selection is a
/// draft of the rows' keys: a click chooses a row, the platform's toggle
/// modifier adds or removes one, Shift extends from the last one chosen;
/// a double click or Enter runs the action; a secondary click or the menu
/// key opens the row menu over the selection, which the row under the
/// pointer joins first. A heading's button runs its column's action, and
/// `aria-sort` shows the order the rows are in.
export function Table(p, ctx, { id, label, selection, items, key }, columns, menu, action) {
  const table = el("table", { class: "bern-table", role: "grid", "aria-multiselectable": "true", tabindex: "0" });
  bindAttr(table, "aria-label", label);
  const head = el("tr", { role: "row" });
  for (const column of columns) {
    const title = el("span");
    bindText(title, column.title);
    const arrow = el("span", { class: "bern-table-arrow", "aria-hidden": "true" });
    const th = el("th", { role: "columnheader", scope: "col" });
    if (column.width !== undefined) th.style.width = `${column.width}px`;
    if (column.sort) {
      const button = el("button", { class: "bern-table-heading", type: "button" }, title, arrow);
      button.addEventListener("click", () => column.sort());
      th.append(button);
    } else {
      th.append(el("span", { class: "bern-table-heading" }, title, arrow));
    }
    effect(() => {
      const sorted = column.sorted?.() ?? false;
      const down = sorted && (column.descending?.() ?? false);
      th.setAttribute("aria-sort", sorted ? (down ? "descending" : "ascending") : "none");
      arrow.replaceChildren(sorted ? icon(down ? "chevron.down" : "chevron.up", 12) : "");
    });
    head.append(th);
  }
  const body = el("tbody");
  table.append(el("thead", {}, head), body);

  const chosen = selection ?? cell([]);
  let anchor = null;
  const keyText = (value) => String(value);
  const isChosen = (k) => chosen.get().some((other) => keyText(other) === keyText(k));
  const choose = (keys) => chosen.set(keys);
  let rows = new Map();
  let order = [];
  const rowEntries = new WeakMap();
  const rowFromEvent = (event) => {
    let cur = event.target;
    if (cur?.closest) {
      const tr = cur.closest("tr");
      return tr && tr.parentNode === body ? rowEntries.get(tr) ?? null : null;
    }
    while (cur && cur !== body) {
      if (cur.parentNode === body && rowEntries.has(cur)) return rowEntries.get(cur);
      cur = cur.parentNode;
    }
    return null;
  };
  body.addEventListener("mousedown", (event) => {
    if (event.button !== 0) return;
    const entry = rowFromEvent(event);
    if (entry) pick(entry, event);
  });
  body.addEventListener("dblclick", (event) => {
    if (rowFromEvent(event)) action?.();
  });
  body.addEventListener("contextmenu", (event) => {
    const entry = rowFromEvent(event);
    if (!entry) return;
    event.preventDefault();
    if (!isChosen(entry.key())) choose([entry.key()]);
    anchor = entry.key();
    openMenu(event.clientX, event.clientY);
  });
  effect(() => {
    const list = items();
    untrack(() => {
      const next = new Map();
      order = [];
      for (const item of list) {
        const k = key(item);
        const id = keyText(k);
        let entry = rows.get(id);
        if (entry) {
          entry.value.set(item);
          rows.delete(id);
        } else {
          const value = cell(item);
          const owner = new Scope(null);
          const tr = el("tr", { role: "row", "aria-selected": "false" });
          const rowKey = () => keyText(key(value.peek()));
          const rowCtx = { ...ctx, key: rowKey, keys: [...(ctx.keys ?? []), rowKey] };
          within(owner, () => {
            for (const column of columns) {
              const td = el("td", { role: "gridcell" });
              column.cell(td, rowCtx, () => value.get());
              tr.append(td);
            }
            effect(() => tr.setAttribute("aria-selected", isChosen(key(value.get())) ? "true" : "false"));
          });
          entry = { value, owner, tr, key: () => key(value.peek()) };
          rowEntries.set(tr, entry);
        }
        next.set(id, entry);
        order.push(entry);
      }
      for (const stale of rows.values()) {
        stale.owner.dispose();
        stale.tr.remove();
      }
      let before = null;
      for (const entry of order) {
        const expected = before ? before.nextSibling : body.firstChild;
        if (expected !== entry.tr) {
          if (before) before.after(entry.tr);
          else body.prepend(entry.tr);
        }
        before = entry.tr;
      }
      rows = next;
    });
  });
  onCleanup(() => {
    for (const entry of rows.values()) entry.owner.dispose();
  });

  function indexOf(k) {
    return order.findIndex((entry) => keyText(entry.key()) === keyText(k));
  }
  function pick(entry, event) {
    const k = entry.key();
    const toggle = navigator.platform.startsWith("Mac") ? event.metaKey : event.ctrlKey;
    if (event.shiftKey && anchor !== null && indexOf(anchor) >= 0) {
      const [from, to] = [indexOf(anchor), indexOf(k)].sort((a, b) => a - b);
      choose(order.slice(from, to + 1).map((row) => row.key()));
      return;
    }
    if (toggle) {
      choose(isChosen(k) ? chosen.peek().filter((other) => keyText(other) !== keyText(k)) : [...chosen.peek(), k]);
    } else {
      choose([k]);
    }
    anchor = k;
  }
  table.addEventListener("keydown", (event) => {
    if (event.target !== table) return;
    if (event.key === "Enter") {
      event.preventDefault();
      action?.();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (!order.length) return;
      const at = anchor === null ? -1 : indexOf(anchor);
      const next = Math.max(0, Math.min(order.length - 1, at + (event.key === "ArrowDown" ? 1 : -1)));
      const k = order[next].key();
      if (event.shiftKey && anchor !== null) {
        if (!isChosen(k)) choose([...chosen.peek(), k]);
      } else {
        choose([k]);
      }
      anchor = k;
      order[next].tr.scrollIntoView({ block: "nearest" });
    } else if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      event.preventDefault();
      const row = order[Math.max(0, indexOf(anchor))]?.tr ?? table;
      const box = row.getBoundingClientRect();
      openMenu(box.left + 24, box.bottom);
    } else if ((event.key === "a" || event.key === "A") && (event.metaKey || event.ctrlKey)) {
      event.preventDefault();
      choose(order.map((row) => row.key()));
    }
  });

  // The row menu: build DOM lazily when opened and keep control registrations active.
  for (const item of menu) {
    if (!item) continue;
    const isEnabled = enabledOf(item.enabled);
    control(ctx, {
      target: () => target(ctx, item.id), role: "button", label: item.label, enabled: isEnabled,
      actions: {
        activate: item.action,
        ...(item.checked ? { value: () => (item.checked() ? "checked" : "unchecked") } : {}),
        ...(item.setFile ? { setFile: item.setFile, fileKinds: item.fileKinds } : {}),
      },
    });
  }
  const hasMenuItems = menu.some(Boolean);
  const list = el("div", { class: "bern-menu", role: "menu", popover: "auto" });
  bindAttr(list, "aria-label", label);
  let menuOwner = null;
  let buttons = [];
  const mountMenu = () => {
    if (menuOwner) return;
    menuOwner = new Scope(null);
    buttons = [];
    untrack(() => within(menuOwner, () => {
      const fragment = document.createDocumentFragment();
      for (const item of menu) {
        if (!item) {
          fragment.append(el("div", { class: "bern-menu-separator", role: "separator" }));
          continue;
        }
        const itemText = el("span", { class: "bern-menu-text" });
        bindText(itemText, item.label);
        const check = item.checked ? icon("checkmark", 16) : null;
        if (check) check.classList.add("bern-menu-check");
        const button = el("button", {
          class: `bern-menu-item${item.role === "destructive" ? " bern-destructive" : ""}`, type: "button",
          role: item.checked ? "menuitemcheckbox" : "menuitem", tabindex: "-1",
        }, item.icon ? icon(item.icon, 16) : null, itemText, check);
        const isEnabled = enabledOf(item.enabled);
        effect(() => {
          button.disabled = !isEnabled();
          if (item.checked) button.setAttribute("aria-checked", item.checked() ? "true" : "false");
        });
        mark(button, ctx, item.id);
        button.addEventListener("click", () => {
          list.hidePopover();
          table.focus();
          item.action();
        });
        button.addEventListener("pointermove", () => {
          if (!button.disabled && document.activeElement !== button) button.focus();
        });
        fragment.append(button);
        buttons.push(button);
      }
      list.append(fragment);
    }));
  };
  const unmountMenu = () => {
    menuOwner?.dispose();
    menuOwner = null;
    buttons = [];
    list.replaceChildren();
  };
  list.addEventListener("beforetoggle", (event) => {
    if (event.newState !== "open") unmountMenu();
  });
  function openMenu(x, y) {
    if (!hasMenuItems) return;
    mountMenu();
    if (!buttons.length) return;
    list.style.left = `${x}px`;
    list.style.top = `${y}px`;
    list.showPopover();
    const rect = list.getBoundingClientRect();
    if (rect.right > innerWidth) list.style.left = `${Math.max(8, innerWidth - rect.width - 8)}px`;
    if (rect.bottom > innerHeight) list.style.top = `${Math.max(8, innerHeight - rect.height - 8)}px`;
    buttons.find((button) => !button.disabled)?.focus();
  }
  list.addEventListener("keydown", (event) => {
    const available = buttons.filter((button) => !button.disabled);
    const at = available.indexOf(document.activeElement);
    const move = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: available.length - 1 }[event.key];
    if (move !== undefined && available.length) {
      event.preventDefault();
      available[(move + available.length) % available.length].focus();
    } else if (event.key === "Escape") {
      event.preventDefault();
      list.hidePopover();
      table.focus();
    }
  });
  onCleanup(() => {
    if (list.matches(":popover-open")) list.hidePopover();
    unmountMenu();
  });

  mark(table, ctx, id);
  control(ctx, {
    target: () => target(ctx, id), role: "table", label,
    actions: {
      activate: action,
      select: (text) => {
        const wanted = String(text).split(",").map((part) => part.trim()).filter(Boolean);
        const keys = order.filter((row) => wanted.includes(keyText(row.key()))).map((row) => row.key());
        if (keys.length !== wanted.length) return false;
        choose(keys);
        return true;
      },
      value: () => chosen.peek().map(keyText).join(","),
    },
  });
  p.append(el("div", { class: "bern-table-scroll" }, table, list));
}

/// Switches the interface language among the supported languages, with a
/// leading “Follow System” choice; each language is listed by its own name.
export function LanguagePicker(p, ctx, { id, label, labelHidden = false }) {
  const options = [
    { value: "system", name: "system", label: () => tr("bern.language.system") },
    ...supportedLanguages.map((tag) => ({ value: tag, name: tag, label: () => autonym(tag) })),
  ];
  const field = {
    get: () => (followsSystemCell.get() ? "system" : languageCell.get()),
    peek: () => (followsSystemCell.peek() ? "system" : languageCell.peek()),
    set: setLanguage,
  };
  const select = (name) => {
    if (name !== "system" && !supportedLanguages.includes(name)) return false;
    setLanguage(name);
    return true;
  };
  const node = dropdown(options, field, select);
  mark(node.control, ctx, id);
  control(ctx, {
    target: () => target(ctx, id), role: "picker", label,
    actions: { select, value: () => field.peek() },
  });
  if (ctx.inToolbar || labelHidden) {
    if (labelHidden) bindAttr(node.control, "aria-label", label);
    p.append(node);
  } else p.append(labelled(node, label, false, node.control));
}

/// The result of an asynchronous query. The subscription belongs to the
/// window instance and ends with this view; parameters are sent again only
/// when they change.
export function Query(p, ctx, spec, template, statusHeader) {
  ownQuery(ctx, spec, template, statusHeader)(p, ctx);
}

/// The current page owns the subscription; the returned builder owns only UI.
export function ownQuery(ctx, spec, template, statusHeader) {
  const { query, params, decode } = spec;
  const state = cell({ version: 0n, phase: 0, data: null, error: null });
  let subscription = null;
  const receive = (bytes) => {
    const reader = new Reader(bytes);
    const version = reader.u64();
    if (version < state.peek().version) return;
    const phase = reader.u8();
    let data = null;
    let error = null;
    let hasPrevious = false;
    if (phase === 2 || phase === 3) data = decode(reader);
    if (phase === 4) {
      hasPrevious = reader.u8() === 1;
      if (hasPrevious) data = decode(reader); // An optional answer can itself be null.
      error = { code: reader.text(), message: reader.text() };
    }
    state.set({ version, phase, data, error, hasPrevious });
  };
  try {
    subscription = host.queryOpen(ctx.win, query, receive);
  } catch (error) {
    state.set({ version: 0n, phase: 4, data: null, error: { code: error.code ?? "failed", message: error.message } });
  }
  onCleanup(() => {
    if (subscription !== null) host.queryClose(subscription);
  });
  let sent = null;
  const request = (bytes) => {
    if (subscription === null) return;
    try {
      receive(host.queryRequest(subscription, bytes));
    } catch (error) {
      reportError(error);
    }
  };
  effect(() => {
    const bytes = params();
    const key = bytes.join(",");
    if (key === sent) return;
    sent = key;
    untrack(() => request(bytes));
  });
  const retry = () => {
    sent = null;
    const bytes = untrack(params);
    sent = bytes.join(",");
    request(bytes);
  };
  return (p, at) => presentQuery(p, at, spec, template, state, retry, statusHeader);
}

function presentQuery(p, ctx, spec, template, state, retry, statusHeader) {
  const node = el("div", { class: "bern-query" });
  const answered = (parent, c) => queryBody(parent, c, spec, template, state, retry);
  if (statusHeader) {
    // Dispose the whole outgoing layout before mounting its alternative. The
    // query control itself stays registered until the presentation ends.
    When(node, ctx, () => {
      const { phase, hasPrevious } = state.get();
      return phase === 0 || phase === 1 || (phase === 4 && !hasPrevious) ? 0 : 1;
    }, [(parent, c) => {
      statusHeader(parent, c);
      queryBody(parent, c, spec, null, state, retry);
    }, answered], true);
  } else {
    answered(node, ctx);
  }
  trackLayout(node, "column");
  if (spec.id) {
    control(ctx, {
      target: () => target(ctx, spec.id), role: "query", label: () => "",
      actions: {
        activate: retry,
        value: () => {
          const { phase, version, data } = state.peek();
          const name = ["idle", "loading", "ready", "refreshing", "failed"][phase];
          const n = data === null ? null : spec.count(data);
          return n === null ? `${name} v${version}` : `${name} v${version} (${n})`;
        },
      },
    });
  }
  p.append(node);
}

function queryBody(p, ctx, { loading, failed, empty, emptyIcon, shown, skeleton }, template, state, retry) {
  const status = el("div", { class: "bern-query-status" });
  p.append(status);
  let showedSkeleton = false;
  const retryButton = () => {
    const text = el("span");
    bindText(text, () => tr("bern.query.retry"));
    const button = el("button", { class: "bern-button bern-button-standard", type: "button" }, text);
    button.addEventListener("click", retry);
    return button;
  };
  const spinner = () => el("span", { class: "bern-spinner", "aria-hidden": "true" });
  const phaseKey = () => {
    const { phase, data } = state.get();
    const visible = data === null ? null : shown(data);
    if (phase === 1 || (phase === 0 && data === null)) return "loading";
    if (phase === 4 && data === null) return "failed";
    if ((phase === 2 || phase === 3 || phase === 4) && visible === null && empty) return "empty";
    return "data";
  };
  When(status, ctx, () => {
    const { phase } = state.get();
    const key = phaseKey();
    if (key === "data" && phase === 3) return "refreshing";
    if (key === "data" && phase === 4) return "stale";
    return key === "data" ? "none" : key;
  }, {
    loading: (f) => {
      if (skeleton) {
        const slot = el("div", { class: "bern-query-skeleton" });
        f.append(slot);
        let alive = true;
        let inner = null;
        const clock = hooks.clock?.() ?? null;
        const timer = setTimeout(() => {
          if (!alive) return;
          showedSkeleton = true;
          inner = new Scope(null);
          within(inner, () => structural(true, () => withClock(clock, () => {
            const added = [];
            const frag = document.createDocumentFragment();
            skeleton(frag, ctx);
            for (const child of frag.childNodes) added.push(child);
            slot.append(frag);
            markSkeletonNodes(added, loading());
          })));
        }, 120);
        onCleanup(() => {
          alive = false;
          clearTimeout(timer);
          inner?.dispose();
        });
        return;
      }
      const text = el("span");
      bindText(text, loading);
      f.append(el("div", { class: "bern-query-center", role: "status" }, spinner(), text));
    },
    failed: (f) => {
      const text = el("p", { class: "bern-query-message" });
      bindText(text, failed);
      f.append(el("div", { class: "bern-query-center", role: "alert" }, icon("exclamationmark.triangle", 32), text, retryButton()));
    },
    empty: (f) => {
      const text = el("p", { class: "bern-query-message" });
      bindText(text, empty);
      f.append(el("div", { class: "bern-query-center" }, icon(emptyIcon ?? "tray", 32), text));
    },
    refreshing: (f) => {
      const text = el("span");
      bindText(text, loading);
      f.append(el("div", { class: "bern-query-line", role: "status" }, spinner(), text));
    },
    stale: (f) => {
      const text = el("span");
      bindText(text, failed);
      f.append(el("div", { class: "bern-query-line bern-query-error", role: "alert" }, icon("exclamationmark.triangle", 14), text, retryButton()));
    },
  });
  if (!template) return; // A cold layout never builds or observes the result template.
  const content = el("div", { class: "bern-query-content" });
  p.append(content);
  When(content, ctx, () => (phaseKey() === "data" ? "data" : "none"), {
    data: (f) => {
      const added = [];
      template(f, ctx, () => {
        const { data } = state.get();
        return data === null ? null : shown(data);
      });
      if (showedSkeleton) {
        showedSkeleton = false;
        for (const child of f.childNodes) added.push(child);
        fadeInNodes(added);
      }
    },
  });
  // Carry the result's layout intent through its wrapper when data changes.
  trackLayout(content, "column");
}

// MARK: - Media

const MEDIA = { players: 0, state: 1, open: 2, play: 3, pause: 4, seek: 5, set_volume: 6, set_muted: 7 };
const PHASES = ["Idle", "Loading", "Ready", "Playing", "Paused", "Buffering", "Ended", "Failed", "Unavailable"];
const PHASE = Object.fromEntries(PHASES.map((name, index) => [name, index]));

/// One `MediaPlayer` record of the media contract, in its field order.
function readPlayer(r) {
  const state = {
    id: r.text(), owner: r.text(), sourceBound: r.bool(), source: readOptional(r, (r) => r.text()),
    sourceVersion: r.i64(), phase: r.u32(), positionMs: r.i64(), durationMs: readOptional(r, (r) => r.i64()),
    seekable: r.bool(), volume: r.f64(), muted: r.bool(), error: readOptional(r, (r) => r.text()), views: r.i64(),
  };
  // The latest request is only shown to external entries.
  readOptional(r, (r) => [r.text(), r.u32(), r.i64(), readOptional(r, (r) => r.text())]);
  return state;
}

/// Runs the hub's requests with one HTML video element per player and
/// reports what the element does as observations, never as commands.
class HtmlPlayer {
  constructor(id) {
    this.id = id;
    this.version = 0n;
    this.ended = false;
    this.started = false;
    this.waiting = false;
    const video = document.createElement("video");
    video.className = "bern-video-element";
    video.playsInline = true;
    video.preload = "auto";
    // Native controls change playback before scripts hear of it; the Bern
    // control bar sends commands instead.
    video.controls = false;
    video.disablePictureInPicture = true;
    video.setAttribute("aria-hidden", "true");
    this.video = video;
    const report = () => this.report();
    for (const name of ["loadedmetadata", "durationchange", "canplay", "playing", "pause", "seeked", "volumechange", "emptied"]) {
      video.addEventListener(name, report);
    }
    video.addEventListener("waiting", () => {
      this.waiting = true;
      this.report();
    });
    video.addEventListener("playing", () => {
      this.waiting = false;
      this.started = true;
      this.report();
    });
    video.addEventListener("ended", () => {
      this.ended = true;
      this.report();
    });
    video.addEventListener("error", report);
    let last = 0;
    video.addEventListener("timeupdate", () => {
      const now = performance.now();
      if (now - last >= 500) {
        last = now;
        this.report();
      }
    });
  }

  load(url, version) {
    this.version = version;
    this.reset();
    this.video.pause();
    this.video.src = url;
    this.video.load();
    this.report();
  }

  unload(version) {
    this.version = version;
    this.reset();
    this.video.pause();
    this.video.removeAttribute("src");
    this.video.load();
    this.report();
  }

  reset() {
    this.ended = false;
    this.started = false;
    this.waiting = false;
  }

  /// `play()` settles once playback really starts or is refused.
  play() {
    if (this.ended) {
      this.ended = false;
      this.video.currentTime = 0;
    }
    this.started = true;
    return this.video.play().catch(error => {
      this.started = false;
      this.report();
      throw error;
    });
  }

  pause() { this.video.pause(); }
  seek(position) {
    this.ended = false;
    return new Promise((resolve, reject) => {
      const done = () => { cleanup(); resolve(); };
      const failed = () => { cleanup(); reject(new Error("Media seek failed")); };
      const cleanup = () => { this.video.removeEventListener("seeked", done); this.video.removeEventListener("error", failed); };
      this.video.addEventListener("seeked", done, { once: true });
      this.video.addEventListener("error", failed, { once: true });
      try { this.video.currentTime = position; } catch (error) { cleanup(); reject(error); }
    });
  }
  setVolume(value) { this.video.volume = Math.min(1, Math.max(0, value)); }
  setMuted(value) { this.video.muted = value; }

  release() {
    this.video.pause();
    this.video.removeAttribute("src");
    this.video.load();
    this.video.remove();
  }

  report() {
    const video = this.video;
    let phase;
    let error = null;
    if (!video.getAttribute("src")) phase = PHASE.Idle;
    else if (video.error) {
      phase = PHASE.Failed;
      error = video.error.message || `media error ${video.error.code}`;
    } else if (video.readyState < 1) phase = PHASE.Loading;
    else if (this.ended) phase = PHASE.Ended;
    else if (!video.paused) phase = this.waiting || video.readyState < 3 ? PHASE.Buffering : PHASE.Playing;
    else phase = this.started ? PHASE.Paused : PHASE.Ready;
    const duration = Number.isFinite(video.duration) ? Math.round(video.duration * 1000) : null;
    mediaObservation(this.id, this.version, {
      phase, position: video.currentTime || 0, duration: duration === null ? null : duration / 1000,
      seekable: duration !== null && video.seekable.length > 0, volume: video.volume, muted: video.muted, error,
    });
  }
}

function mediaObservation(id, version, state) {
  const writer = new Writer();
  writer.text(id);
  writer.u64(version);
  writer.u32(typeof state.phase === "string" ? PHASE[state.phase] : state.phase);
  writer.i64(BigInt(Math.max(0, Math.round((state.position || 0) * 1000))));
  writeOptional(writer, state.duration == null ? null : BigInt(Math.round(state.duration * 1000)), (w, v) => w.i64(v));
  writer.u8(state.seekable ? 1 : 0);
  writer.f64(Math.round((state.volume ?? 1) * 1000) / 1000);
  writer.u8(state.muted ? 1 : 0);
  writeOptional(writer, state.error ?? null, (w, v) => w.text(v));
  host.mediaPost("bern_media_event", writer.finish());
}

/// Player identities, merged states and the commands of the media hub.
const media = {
  players: cell(new Map()),
  revision: 0n,
  backend: new Map(),

  attach() {
    const writer = new Writer();
    writer.text(webExtension?.media?.name ?? "html-media-element");
    writer.text("1");
    writer.u8(1); // keeps playing without a view
    writer.u8(0); // one view per player
    host.mediaCall("bern_media_executor_attached", writer.finish());
    host.withBuffer("bern_media_snapshot", [host.app], (bytes) => this.receive(bytes));
  },

  receive(bytes) {
    const reader = new Reader(bytes);
    const revision = reader.u64();
    if (revision < this.revision) return;
    this.revision = revision;
    const players = new Map();
    const count = reader.u32();
    for (let i = 0; i < count; i++) {
      const player = readPlayer(reader);
      players.set(player.id, player);
    }
    this.players.set(players);
  },

  player(id) {
    let player = this.backend.get(id);
    if (!player) {
      player = webExtension?.media?.create(id, (version, state) => mediaObservation(id, version, state)) ?? new HtmlPlayer(id);
      this.backend.set(id, player);
    }
    return player;
  },

  /// Synchronously decode one hub request from a zero-copy WASM memory view.
  decodeRequest(bytes) {
    const reader = new Reader(bytes);
    const request = reader.u64();
    try {
      const id = reader.text();
      const version = reader.u64();
      const operation = reader.u32();
      let arg = undefined;
      if (operation === 0) arg = reader.text();
      else if (operation === 4) arg = Number(reader.i64()) / 1000;
      else if (operation === 5) arg = reader.f64();
      else if (operation === 6) arg = reader.u8() !== 0;
      return { request, id, version, operation, arg, decodeError: null };
    } catch (error) {
      return { request, id: "", version: 0n, operation: -1, arg: undefined, decodeError: error };
    }
  },

  /// Perform one decoded hub request: request, player, source version, operation.
  runRequest(req) {
    const { request, id, version, operation, arg, decodeError } = req;
    const complete = (failure) => {
      const writer = new Writer();
      writer.u64(request);
      if (failure) {
        writer.u8(1);
        writer.text(failure.code);
        writer.text(failure.message);
      } else writer.u8(0);
      host.mediaPost("bern_media_complete", writer.finish());
    };
    const fail = (error) => complete(new CommandFailure(
      error?.name === "NotAllowedError" ? "user_activation_required" : "media_failed",
      String(error?.message ?? error),
    ));
    if (decodeError) {
      complete(new CommandFailure("invalid_request", String(decodeError?.message ?? decodeError)));
      return;
    }
    try {
      if (operation === 0) {
        Promise.resolve(this.player(id).load(new URL(arg, document.baseURI).href, version)).then(() => complete(null), fail);
        return;
      }
      if (operation === 1) {
        Promise.resolve(this.player(id).unload(version)).then(() => complete(null), fail);
        return;
      }
      if (operation === 7) {
        const releasing = this.backend.get(id)?.release();
        this.backend.delete(id);
        Promise.resolve(releasing).then(() => complete(null), fail);
        return;
      }
      const player = this.player(id);
      if (player.version !== version) {
        return complete(new CommandFailure("stale_source", "a newer source is loaded"));
      }
      let result;
      switch (operation) {
        case 2: result = player.play(); break;
        case 3: result = player.pause(); break;
        case 4: result = player.seek(arg); break;
        case 5: result = player.setVolume(arg); break;
        case 6: result = player.setMuted(arg); break;
        default: return complete(new CommandFailure("unknown_command", `unknown media operation ${operation}`));
      }
      Promise.resolve(result).then(() => complete(null), fail);
    } catch (error) {
      complete(new CommandFailure("invalid_request", String(error?.message ?? error)));
    }
  },

  /// Perform one hub request directly from bytes.
  request(bytes) {
    this.runRequest(this.decodeRequest(bytes));
  },

  command(ctx, command, player, encode = () => {}) {
    host.dispatchMedia(MEDIA[command], (writer) => {
      writer.text(player);
      encode(writer);
    }, ctx?.win ?? null);
  },

  create(player, owner) {
    const writer = new Writer();
    writer.text(player);
    writer.text(owner);
    return host.status(host.mediaCall("bern_media_create", writer.finish()));
  },

  bind(player, url) {
    const writer = new Writer();
    writer.text(player);
    writeOptional(writer, url, (w, v) => w.text(v));
    return host.status(host.mediaCall("bern_media_bind", writer.finish()));
  },

  release(player) {
    const writer = new Writer();
    writer.text(player);
    host.mediaPost("bern_media_release", writer.finish());
  },

  view(token, player, window) {
    const writer = new Writer();
    writer.text(token);
    writer.u8(player ? 1 : 0);
    if (player) {
      writer.text(player);
      writer.text(window);
    }
    host.mediaPost("bern_media_view", writer.finish());
  },
};

/// A field of a player's state a declaration reads, such as
/// `players.preview.position`, following the hub's state. Before the hub
/// reports the player, the state of one that has loaded nothing.
export function playerState(id, field) {
  const s = media.players.get().get(id) ?? null;
  const position = s ? Number(s.positionMs) / 1000 : 0;
  const duration = s?.durationMs != null ? Number(s.durationMs) / 1000 : 0;
  const phase = s?.phase ?? PHASE.Idle;
  switch (field) {
    case "position": return position;
    case "duration": return duration;
    case "progress": return duration > 0 ? Math.min(1, Math.max(0, position / duration)) : 0;
    case "position_ms": return s?.positionMs ?? 0n;
    case "duration_ms": return s?.durationMs ?? null;
    case "playing": return phase === PHASE.Playing;
    case "paused": return phase === PHASE.Paused;
    case "buffering": return phase === PHASE.Loading || phase === PHASE.Buffering;
    case "ended": return phase === PHASE.Ended;
    case "failed": return phase === PHASE.Failed;
    case "seekable": return s?.seekable ?? false;
    case "volume": return s?.volume ?? 1;
    case "muted": return s?.muted ?? false;
    default: throw new DecodeError(`unknown player field ${field}`);
  }
}

export function mediaOpen(ctx, player, url) {
  media.command(ctx, "open", player, (writer) => writer.text(url));
}

export function mediaCommand(ctx, command, player, value) {
  media.command(ctx, command, player, (writer) => {
    if (command === "seek") writer.i64(value);
    if (command === "set_volume") writer.f64(value);
    if (command === "set_muted") writer.u8(value ? 1 : 0);
  });
}

function time(milliseconds) {
  const seconds = Math.floor(Math.max(Number(milliseconds), 0) / 1000);
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const rest = String(seconds % 60).padStart(2, "0");
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, "0")}:${rest}` : `${minutes}:${rest}`;
}

function describe(state) {
  const duration = state.durationMs === null ? "--:--" : time(state.durationMs);
  return `${PHASES[state.phase]} ${time(state.positionMs)} / ${duration}`;
}

let viewSequence = 0;

/// A video of a declaration's own player (`source`) or of an application
/// player, with the standard command-driven control bar.
export function Video(p, ctx, { id, source, player, label, controls, fit, sizing, corner, animate }) {
  const name = label ?? (() => tr("bern.media.video"));
  const playerID = player ?? `${sessionPrefix()}${ctx.win.id}/${target(ctx, id)}`;
  const state = () => media.players.get().get(playerID) ?? null;
  if (source) {
    const failure = media.create(playerID, ctx.win.id);
    if (failure) ctx.win.fail(failure);
    else {
      onCleanup(() => media.release(playerID));
      let bound;
      effect(() => {
        const url = source();
        if (url === bound) return;
        bound = url;
        const failed = untrack(() => media.bind(playerID, url));
        if (failed) ctx.win.fail(failed);
      });
    }
  }
  const surface = el("div", { class: `bern-video-surface bern-video-${fit ?? "contain"}` });
  bindAttr(surface, "aria-label", name);
  surface.setAttribute("role", "img");
  const status = el("div", { class: "bern-video-status" });
  surface.append(status);
  // The player's element shows here while this view is attached.
  const token = `view-${++viewSequence}`;
  const element = media.player(playerID).video;
  surface.prepend(element);
  media.view(token, playerID, ctx.win.id);
  onCleanup(() => {
    media.view(token, null, null);
    if (element.parentNode === surface) element.remove();
  });
  const shows = (s) => s && [PHASE.Ready, PHASE.Playing, PHASE.Paused, PHASE.Buffering, PHASE.Ended].includes(s.phase);
  effect(() => {
    const s = state();
    element.style.visibility = shows(s) ? "visible" : "hidden";
    status.replaceChildren();
    if (!s || s.phase === PHASE.Unavailable) {
      status.append(icon("play.rectangle", 32), el("span", {}, tr("bern.media.unavailable")));
    } else if (s.phase === PHASE.Idle) {
      status.append(icon("play.rectangle", 32), el("span", {}, tr("bern.media.empty")));
    } else if (s.phase === PHASE.Loading) {
      status.append(el("span", { class: "bern-spinner", role: "status" }));
    } else if (s.phase === PHASE.Failed) {
      status.append(icon("exclamationmark.triangle", 32), el("strong", {}, tr("bern.media.failed")), el("span", {}, s.error ?? ""));
    }
    status.hidden = status.childElementCount === 0;
    surface.setAttribute("aria-description", s ? describe(s) : "");
  });
  control(ctx, {
    target: () => target(ctx, id), role: "video", label: name,
    actions: { value: () => {
      const s = media.players.peek().get(playerID);
      return s ? describe(s) : null;
    } },
  });
  const node = el("div", { class: "bern-video bern-fill-width" }, surface);
  if (sizing === "fill") node.classList.add("bern-video-expand", "bern-fill");
  if (controls !== false) node.append(videoControls(ctx, id, playerID, state));
  // A rounded picture: the surface clips the video to its corners.
  if (corner !== undefined) {
    surface.classList.add("bern-video-rounded");
    hooks.length?.(surface, "borderRadius", corner, animate);
  }
  p.append(node);
}

/// The media progress bar, a control of its own rather than the Slider:
/// neutral progress and a capsule knob. Pointer drags and keys update a
/// preview; releasing the pointer or the key commits once.
function scrubber({ label, text, step, page, preview, commit }) {
  const fill = el("div", { class: "bern-scrubber-fill" });
  const knob = el("div", { class: "bern-scrubber-knob" });
  const node = el("div", { class: "bern-scrubber", role: "slider", tabindex: "0", "aria-valuemin": "0" },
    el("div", { class: "bern-scrubber-track" }, fill), knob);
  bindAttr(node, "aria-label", label);
  let max = 1;
  let value = 0;
  let pending = null;
  let disabled = false;
  const clamp = (number) => Math.min(max, Math.max(0, number));
  const render = () => {
    const shown = pending ?? value;
    node.style.setProperty("--bern-progress", String(max > 0 ? clamp(shown) / max : 0));
    node.setAttribute("aria-valuemax", String(max));
    node.setAttribute("aria-valuenow", String(Math.round(shown * 1000) / 1000));
    node.setAttribute("aria-valuetext", text(shown));
  };
  const move = (next) => {
    pending = clamp(next);
    preview?.(pending);
    render();
  };
  const finish = () => {
    if (pending === null) return;
    const next = pending;
    pending = null;
    commit(next);
    render();
  };
  const at = (event) => {
    const rect = node.getBoundingClientRect();
    const half = knob.offsetWidth / 2;
    return ((event.clientX - rect.left - half) / Math.max(1, rect.width - 2 * half)) * max;
  };
  node.addEventListener("pointerdown", (event) => {
    if (disabled || event.button !== 0) return;
    event.preventDefault();
    node.focus();
    node.setPointerCapture(event.pointerId);
    node.classList.add("bern-scrubber-dragging");
    move(at(event));
  });
  node.addEventListener("pointermove", (event) => {
    if (node.hasPointerCapture(event.pointerId)) move(at(event));
  });
  const release = (event) => {
    if (!node.hasPointerCapture(event.pointerId)) return;
    node.releasePointerCapture(event.pointerId);
    node.classList.remove("bern-scrubber-dragging");
    finish();
  };
  node.addEventListener("pointerup", release);
  node.addEventListener("pointercancel", release);
  const KEYS = ["ArrowLeft", "ArrowDown", "ArrowRight", "ArrowUp", "PageDown", "PageUp", "Home", "End"];
  node.addEventListener("keydown", (event) => {
    if (disabled || !KEYS.includes(event.key)) return;
    event.preventDefault();
    const from = pending ?? value;
    const by = { ArrowLeft: -step, ArrowDown: -step, ArrowRight: step, ArrowUp: step, PageDown: -page(max), PageUp: page(max) };
    move(event.key === "Home" ? 0 : event.key === "End" ? max : from + by[event.key]);
  });
  node.addEventListener("keyup", (event) => {
    if (KEYS.includes(event.key)) finish();
  });
  node.addEventListener("blur", finish);
  return {
    node,
    previewing: () => pending !== null,
    update(next) {
      max = Math.max(next.max, 0);
      if (pending === null) value = next.value;
      disabled = next.disabled;
      node.setAttribute("aria-disabled", disabled ? "true" : "false");
      node.tabIndex = disabled ? -1 : 0;
      render();
    },
  };
}

function videoControls(ctx, id, playerID, state) {
  const current = () => media.players.peek().get(playerID) ?? null;
  const playing = (s) => s && (s.phase === PHASE.Playing || s.phase === PHASE.Buffering);
  const playable = (s) => s && s.source !== null && ![PHASE.Idle, PHASE.Failed, PHASE.Unavailable].includes(s.phase);
  const seekable = (s) => playable(s) && s.seekable && s.durationMs !== null;
  const controllable = (s) => s && s.phase !== PHASE.Unavailable;

  const togglePlayback = () => media.command(ctx, playing(current()) ? "pause" : "play", playerID);
  const seek = (ms) => media.command(ctx, "seek", playerID, (w) => w.i64(BigInt(Math.round(ms))));
  const setMuted = (muted) => media.command(ctx, "set_muted", playerID, (w) => w.u8(muted ? 1 : 0));
  const setVolume = (volume) => media.command(ctx, "set_volume", playerID, (w) => w.f64(Math.min(1, Math.max(0, volume))));

  const play = el("button", { class: "bern-icon-button", type: "button" });
  play.addEventListener("click", togglePlayback);
  const positionText = el("span", { class: "bern-video-time" });
  const durationText = el("span", { class: "bern-video-time" });
  const position = scrubber({
    label: () => tr("bern.media.position"), text: time, step: 5000, page: (max) => max / 10,
    preview: (ms) => {
      positionText.textContent = time(ms);
    },
    commit: seek,
  });
  position.node.classList.add("bern-video-position");
  const mute = el("button", { class: "bern-icon-button", type: "button" });
  mute.addEventListener("click", () => setMuted(!(current()?.muted ?? false)));
  const volume = scrubber({
    label: () => tr("bern.media.volume"), text: (level) => `${Math.round(level * 100)}%`, step: 0.05,
    page: () => 0.1, commit: setVolume,
  });
  volume.node.classList.add("bern-video-volume");
  registerGatedTitle(play);
  registerGatedTitle(mute);
  effect(() => {
    const s = state();
    const isPlaying = playing(s);
    const playLabel = tr(isPlaying ? "bern.media.pause" : "bern.media.play");
    play.replaceChildren(icon(isPlaying ? "pause.fill" : "play.fill", 16));
    play.setAttribute("aria-label", playLabel);
    setGatedTitle(play, playLabel);
    play.disabled = !playable(s);
    const duration = s?.durationMs === null || !s ? 0 : Number(s.durationMs);
    const at = s ? Number(s.positionMs) : 0;
    position.update({ value: Math.min(at, duration), max: duration, disabled: !seekable(s) });
    if (!position.previewing()) positionText.textContent = time(at);
    durationText.textContent = s?.durationMs != null ? time(s.durationMs) : playable(s) ? tr("bern.media.live") : "--:--";
    const muted = s?.muted ?? false;
    const muteLabel = tr(muted ? "bern.media.unmute" : "bern.media.mute");
    mute.replaceChildren(icon(muted ? "speaker.slash.fill" : "speaker.wave.3.fill", 16));
    mute.setAttribute("aria-label", muteLabel);
    setGatedTitle(mute, muteLabel);
    mute.disabled = !controllable(s);
    volume.update({ value: s?.volume ?? 1, max: 1, disabled: !controllable(s) });
  });
  const register = (name, entry) => control(ctx, { ...entry, target: () => `${target(ctx, id)}.${name}` });
  register("play_pause", {
    role: "button", label: () => tr(playing(state()) ? "bern.media.pause" : "bern.media.play"),
    enabled: () => playable(state()), actions: { activate: togglePlayback },
  });
  register("position", {
    role: "slider", label: () => tr("bern.media.position"), enabled: () => seekable(state()),
    actions: { setNumber: seek, value: () => num(Number(current()?.positionMs ?? 0)) },
  });
  register("mute", {
    role: "switch", label: () => tr("bern.media.mute"), enabled: () => controllable(state()),
    actions: {
      activate: () => setMuted(!(current()?.muted ?? false)), setBool: setMuted,
      value: () => ((current()?.muted ?? false) ? "true" : "false"),
    },
  });
  register("volume", {
    role: "slider", label: () => tr("bern.media.volume"), enabled: () => controllable(state()),
    actions: { setNumber: setVolume, value: () => num(current()?.volume ?? 1) },
  });
  return el("div", { class: "bern-video-controls" }, play, positionText, position.node, durationText, mute, volume.node);
}

/// Direct touchscreen support is a device capability, not a breakpoint or
/// a coarse-pointer heuristic (hybrid laptops can also have a mouse).
export function touchCapability(field) {
  const update = () => field.set(navigator.maxTouchPoints > 0);
  update();
  for (const name of ["focus", "pointerdown"]) globalThis.addEventListener(name, update);
  onCleanup(() => {
    for (const name of ["focus", "pointerdown"]) globalThis.removeEventListener(name, update);
  });
}

// MARK: - Windows

const VISIBLE = 0;
const MINIMIZED = 1;
const HIDDEN = 2;
const ACTION = { activate: 0, close: 1, minimize: 2, restore: 3, maximize: 4, move: 5, resize: 6 };

/// One window instance: its kind, generation, sessions and frame. The main
/// window is the page, other windows are dialogs, and only a declared
/// `presentation: floating` gets a movable frame.
class Win {
  constructor(manager, index, kind, key = "") {
    this.manager = manager;
    this.kind = index;
    this.spec = kind;
    this.key = key || "";
    this.slot = this.key ? `${kind.id}\0${this.key}` : kind.id;
    this.generation = 0n;
    this.id = "";
    this.sessions = {};
    this.state = cell({ visibility: VISIBLE, maximized: false, frame: null });
    this.pendingClose = cell(null);
    this.failure = cell(null);
    this.commandInFlight = false;
    this.allowsClose = false;
    /// `window.idle`: no input for the window's `idle_after` seconds.
    this.idle = cell(false);
    /// `window.hovered`: pointer is currently inside the window.
    this.hovered = cell(false);
    this.fullscreen = cell(false);
    this.pseudoFullscreen = cell(false);
    const onPseudoEscape = (event) => {
      if (event.key !== "Escape" || event.isComposing || event.defaultPrevented || !this.pseudoFullscreen.peek()) return;
      if (document.querySelector?.('[popover="auto"]:popover-open, .bern-menubar-panel, .bern-menu-popover:not([hidden]), .bern-combobox-list:not([hidden]), dialog[open], .bern-window-dialog, .bern-alert')) return;
      event.preventDefault();
      this.setPseudoFullscreen(false);
    };
    const syncRootPseudoClass = () => {
      const any = this.manager
        ? [...this.manager.windows.values()].some((candidate) => candidate.pseudoFullscreen?.peek())
        : this.pseudoFullscreen.peek();
      document.documentElement?.classList?.toggle("bern-pseudo-fullscreen", any);
    };
    const clearPseudoClasses = () => {
      this.pseudoFullscreen.set(false);
      this.element?.classList.toggle("bern-window-fullscreen", false);
      syncRootPseudoClass();
      document.removeEventListener("keydown", onPseudoEscape);
    };
    const syncFullscreen = () => {
      const target = document.fullscreenElement || document.webkitFullscreenElement || null;
      const native = Boolean(
        target?.dataset?.bernWindowSlot === this.slot ||
        (!this.key && target?.dataset?.bernWindowKind === this.spec.id),
      );
      if (native && this.pseudoFullscreen.peek()) clearPseudoClasses();
      this.fullscreen.set(native || this.pseudoFullscreen.peek());
    };
    this._syncFullscreen = syncFullscreen;
    this.setPseudoFullscreen = (active) => {
      const next = Boolean(active);
      if (this.pseudoFullscreen.peek() === next) return;
      if (next) {
        this.pseudoFullscreen.set(true);
        this.element?.classList.toggle("bern-window-fullscreen", true);
        syncRootPseudoClass();
        document.addEventListener("keydown", onPseudoEscape);
        try { globalThis.scrollTo?.(0, 1); } catch {}
      } else {
        clearPseudoClasses();
      }
      syncFullscreen();
    };
    this.disposeFullscreen = () => {
      this.setPseudoFullscreen(false);
      document.removeEventListener("fullscreenchange", syncFullscreen);
      document.removeEventListener("webkitfullscreenchange", syncFullscreen);
    };
    document.addEventListener("fullscreenchange", syncFullscreen);
    document.addEventListener("webkitfullscreenchange", syncFullscreen);
    /// `window.compact` and its siblings: the size of the window's width.
    this.compact = cell(false);
    this.medium = cell(false);
    this.expanded = cell(true);
    this.large = cell(false);
    /// `window.short`: shorter than the compact breakpoint.
    this.short = cell(false);
    /// `window.rail`, `window.unfolded`, `window.tabletop`, `window.fold`:
    /// what a page does not have.
    this.rail = cell(false);
    this.unfolded = cell(false);
    this.tabletop = cell(false);
    this.fold = cell(0);
    /// `window.tv`: the page is on a television.
    this.tv = cell(television);
    this.touch = cell(navigator.maxTouchPoints > 0);
    /// `window.low_ram`: the host reports a low-RAM device.
    this.low_ram = cell(false);
    /// `window.keyboard`: a hardware keyboard is attached. A browser does
    /// not say so: a page with a fine pointer has one, and a key a
    /// keyboard presses shows one; an on-screen keyboard's keys name no
    /// key.
    this.keyboard = cell(!matchMedia("(pointer: coarse)").matches);
    document.addEventListener("keydown", (event) => {
      if (event.key !== "Unidentified" && event.keyCode !== 229) this.keyboard.set(true);
    }, { capture: true });
    /// `window.menu_bar`: true while the top desktop menu bar is shown.
    this.menu_bar = {
      get: () => Boolean(this.manager.app.menuBar) && !this.manager.narrow.get(),
      peek: () => Boolean(this.manager.app.menuBar) && !this.manager.narrow.peek(),
    };
    /// The width of the window's content: measured, or before the window
    /// is laid out the room it gets. Layouts chosen by width go by it until
    /// they measure themselves.
    this.width = Infinity;
  }

  get floating() {
    return this.spec.presentation === "floating";
  }

  get dialog() {
    return this.spec.presentation === "dialog";
  }

  fail(failure) {
    this.failure.set(failure);
  }

  /// Write one session field through Rust, which validates it.
  set(session, field, encode, value) {
    const writer = new Writer();
    encode(writer, value);
    return host.sessionSet(this, session, field, writer.finish());
  }

  /// Window actions available now, as bits in `WindowAction` order. The
  /// page and dialogs only activate and close.
  actions() {
    const always = (1 << ACTION.activate) | (1 << ACTION.close);
    if (!this.floating) return always;
    const { visibility, maximized } = this.state.peek();
    const narrow = this.manager.narrow.peek();
    const resizable = this.spec.resizable;
    const normal = visibility !== MINIMIZED;
    const bits = [
      [ACTION.minimize, normal],
      [ACTION.restore, visibility === MINIMIZED || (maximized && resizable)],
      [ACTION.maximize, normal && resizable && !maximized],
      [ACTION.move, normal && !maximized && !narrow],
      [ACTION.resize, normal && resizable && !maximized && !narrow],
    ];
    return bits.reduce((all, [bit, on]) => (on ? all | (1 << bit) : all), always);
  }

  /// The window's frame in the page area, from layout: an opening
  /// animation's scale does not change it.
  frame() {
    const desktop = this.manager.desktop.getBoundingClientRect();
    const rect = this.element.getBoundingClientRect();
    const width = this.element.offsetWidth;
    const height = this.element.offsetHeight;
    return {
      x: rect.left + (rect.width - width) / 2 - desktop.left,
      y: rect.top + (rect.height - height) / 2 - desktop.top,
      width,
      height,
    };
  }

  reportFacts() {
    if (!this.generation || !this.element) return;
    const { visibility, maximized } = this.state.peek();
    host.windowFacts(this, {
      visibility: document.hidden ? HIDDEN : visibility,
      size: maximized && visibility !== MINIMIZED ? 1 : 0,
      ...this.frame(),
      focused: this.manager.active.peek() === this && document.hasFocus() && visibility !== MINIMIZED,
      actions: this.actions(),
    });
  }
}

const FOCUSABLE = "button, [href], input, select, textarea, [tabindex]:not([tabindex=\"-1\"])";

/// Whether the last input was a key rather than a pointer.
let keyboardLast = false;
globalThis.addEventListener?.("keydown", () => { keyboardLast = true; }, true);
globalThis.addEventListener?.("pointerdown", () => { keyboardLast = false; }, true);

function focusables(container) {
  return [...container.querySelectorAll(FOCUSABLE)].filter((node) => !node.disabled && node.getClientRects().length > 0);
}

/// Keep Tab and Shift+Tab inside a modal container.
function trapFocus(container, event) {
  const items = focusables(container);
  if (!items.length) {
    event.preventDefault();
    return;
  }
  const first = items[0];
  const last = items[items.length - 1];
  if (!container.contains(document.activeElement)) {
    event.preventDefault();
    first.focus();
  } else if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}

// MARK: - Menu bar

function menuRoleInfo(role) {
  switch (role) {
    case "file": return { bucket: "file", label: () => tr("bern.menu.file") };
    case "edit": return { bucket: "edit", label: () => tr("bern.menu.edit") };
    case "view": return { bucket: "view", label: () => tr("bern.menu.view") };
    case "window": return { bucket: "window", label: () => tr("bern.menu.window") };
    case "help":
    case "about": return { bucket: "help", label: () => tr("bern.menu.help") };
    case "app": return { bucket: "app", label: () => tr("app.name") };
    default: return { bucket: role, label: () => role };
  }
}

function resolveTopMenus(rawMenus) {
  const merged = [];
  const byBucket = new Map();
  for (const menu of rawMenus ?? []) {
    if (!menu) continue;
    if (menu.role) {
      const info = menuRoleInfo(menu.role);
      const existing = byBucket.get(info.bucket);
      if (existing) {
        existing.sources.push(menu.items);
      } else {
        const entry = {
          bucket: info.bucket,
          role: menu.role,
          label: menu.label ?? info.label,
          sources: [menu.items],
        };
        byBucket.set(info.bucket, entry);
        merged.push(entry);
      }
    } else {
      merged.push({
        bucket: null,
        role: null,
        label: menu.label ?? (() => ""),
        sources: [menu.items],
      });
    }
  }
  return merged;
}

function normalizeMenuEntries(entries) {
  const out = [];
  for (const entry of entries ?? []) {
    if (!entry) continue;
    if (entry.kind === "submenu") {
      if (normalizeMenuEntries(entry.items?.() ?? []).length === 0) continue;
      out.push(entry);
      continue;
    }
    if (entry.kind === "divider") {
      if (out.length === 0 || out[out.length - 1].kind === "divider") continue;
      out.push(entry);
    } else {
      out.push(entry);
    }
  }
  while (out.length > 0 && out[out.length - 1].kind === "divider") out.pop();
  return out;
}

function collectMenuSources(sources) {
  const combined = [];
  for (const fn of sources) {
    const chunk = fn?.() ?? [];
    if (!chunk.length) continue;
    if (combined.length > 0) combined.push({ kind: "divider" });
    combined.push(...chunk);
  }
  return normalizeMenuEntries(combined);
}

function positionMenuPanel(panel, anchor, isSubmenu) {
  const vw = globalThis.innerWidth || 1024;
  const vh = globalThis.innerHeight || 768;
  const margin = 6;
  const rect = anchor.getBoundingClientRect();
  const panelRect = panel.getBoundingClientRect();
  const width = panelRect.width || panel.offsetWidth || 200;
  const height = panelRect.height || panel.offsetHeight || 160;
  let left;
  let top;
  if (!isSubmenu) {
    left = Math.max(margin, Math.min(rect.left, vw - width - margin));
    top = Math.max(margin, rect.bottom + 2);
    const maxHeight = Math.max(120, vh - top - margin);
    panel.style.left = `${Math.round(left)}px`;
    panel.style.top = `${Math.round(top)}px`;
    panel.style.maxHeight = `${Math.round(maxHeight)}px`;
    return;
  }
  const rightSpace = vw - rect.right - margin;
  const leftSpace = rect.left - margin;
  if (width <= rightSpace || rightSpace >= leftSpace) {
    left = Math.max(margin, Math.min(rect.right - 2, vw - width - margin));
  } else {
    left = Math.max(margin, rect.left - width + 2);
  }
  top = rect.top - 4;
  if (top + height > vh - margin) {
    top = Math.max(margin, vh - height - margin);
  }
  const maxHeight = Math.max(120, vh - top - margin);
  panel.style.left = `${Math.round(left)}px`;
  panel.style.top = `${Math.round(top)}px`;
  panel.style.maxHeight = `${Math.round(maxHeight)}px`;
}

/// Mounts the desktop menu bar inside `nav`, rendering dropdown and submenu
/// panels into `portal` and wiring global shortcuts through `hooks.shortcut`.
export function mountMenuBar(nav, portal, ctx, menuBarFn) {
  const barCtx = { ...ctx, comp: "menu_bar" };
  let topMenus = [];
  let topTriggers = [];
  let activeTopIndex = -1;
  const openStack = [];
  let rawScope = null;
  let topScope = null;
  let shortcutScope = null;

  const isRtl = () => (nav.ownerDocument?.documentElement?.dir || "") === "rtl";

  const closeFrom = (level) => {
    while (openStack.length > level) {
      const entry = openStack.pop();
      entry.triggerButton?.classList.remove("bern-menubar-item-open");
      entry.triggerButton?.setAttribute("aria-expanded", "false");
      entry.scope?.dispose();
      entry.panel.remove();
    }
  };

  const closeAll = (restoreFocus = false) => {
    const lastTop = activeTopIndex >= 0 ? topTriggers[activeTopIndex] : null;
    closeFrom(0);
    for (const btn of topTriggers) {
      btn.classList.remove("bern-menubar-trigger-open");
      btn.setAttribute("aria-expanded", "false");
    }
    activeTopIndex = -1;
    if (restoreFocus) lastTop?.focus?.();
  };

  const focusPanelItem = (entry, mode) => {
    const enabled = entry.buttons.filter((btn) => !btn.disabled);
    if (!enabled.length) return;
    if (mode === "last") enabled[enabled.length - 1].focus();
    else if (mode === "first") enabled[0].focus();
  };

  const openPanel = (level, getEntries, anchor, triggerButton, focusMode = "none") => {
    closeFrom(level);
    const panel = el("div", { class: "bern-menubar-panel", role: "menu" });
    panel.style.zIndex = String(2100 + level);
    const panelScope = new Scope(null);
    const stackEntry = { level, panel, scope: panelScope, anchor, triggerButton, buttons: [] };
    openStack.push(stackEntry);
    if (level > 0 && triggerButton) {
      triggerButton.classList.add("bern-menubar-item-open");
      triggerButton.setAttribute("aria-expanded", "true");
    }

    within(panelScope, () => {
      let innerScope = null;
      effect(() => {
        const entries = getEntries();
        innerScope?.dispose();
        innerScope = new Scope(null);
        panel.replaceChildren();
        stackEntry.buttons = [];
        within(innerScope, () => {
          for (const item of entries) {
            if (item.kind === "divider") {
              panel.append(el("div", { class: "bern-menubar-separator", role: "separator" }));
              continue;
            }
            if (item.kind === "submenu") {
              const check = el("span", { class: "bern-menubar-check", "aria-hidden": "true" });
              const labelEl = el("span", { class: "bern-menubar-label" });
              bindText(labelEl, item.label);
              const arrow = el("span", { class: "bern-menubar-arrow", "aria-hidden": "true" });
              arrow.textContent = "›";
              const btn = el("button", {
                class: "bern-menubar-item bern-menubar-submenu",
                type: "button",
                role: "menuitem",
                "aria-haspopup": "menu",
                "aria-expanded": "false",
                tabindex: "-1",
              }, check, labelEl, arrow);
              const openSub = (mode) => openPanel(
                level + 1,
                () => normalizeMenuEntries(item.items?.() ?? []),
                btn,
                btn,
                mode,
              );
              btn._bernSubmenu = openSub;
              btn.addEventListener("pointerenter", () => {
                btn.focus();
                if (openStack[level + 1]?.triggerButton !== btn) openSub("none");
              });
              btn.addEventListener("click", (event) => {
                event.stopPropagation();
                openSub("first");
              });
              panel.append(btn);
              stackEntry.buttons.push(btn);
              continue;
            }
            const check = el("span", { class: "bern-menubar-check", "aria-hidden": "true" });
            if (item.checked) check.append(icon("checkmark", 13));
            const labelEl = el("span", { class: "bern-menubar-label" });
            bindText(labelEl, item.label ?? (() => ""));
            const shortcutEl = item.shortcut
              ? el("kbd", { class: "bern-menubar-shortcut", "aria-hidden": "true" })
              : null;
            const btn = el("button", {
              class: "bern-menubar-item",
              type: "button",
              role: item.checked ? "menuitemcheckbox" : "menuitem",
              tabindex: "-1",
            }, check, labelEl, shortcutEl);
            const isEnabled = enabledOf(item.enabled);
            effect(() => {
              btn.disabled = !isEnabled();
              if (item.checked) {
                const on = Boolean(item.checked());
                btn.setAttribute("aria-checked", on ? "true" : "false");
                check.classList.toggle("bern-menubar-check-on", on);
              }
              if (shortcutEl) {
                const shown = shortcutText(typeof item.shortcut === "function" ? item.shortcut() : item.shortcut);
                shortcutEl.textContent = shown;
                shortcutEl.hidden = !shown;
              }
            });
            if (item.id && barCtx.win) mark(btn, barCtx, item.id);
            btn.addEventListener("pointerenter", () => {
              closeFrom(level + 1);
              if (!btn.disabled) btn.focus();
            });
            btn.addEventListener("click", (event) => {
              event.stopPropagation();
              if (btn.disabled) return;
              closeAll();
              untrack(() => item.action?.());
            });
            panel.append(btn);
            stackEntry.buttons.push(btn);
          }
        });
        if (panel.isConnected) positionMenuPanel(panel, anchor, level > 0);
      });
      onCleanup(() => innerScope?.dispose());
    });

    panel.addEventListener("keydown", (event) => {
      const available = stackEntry.buttons.filter((btn) => !btn.disabled);
      const current = available.indexOf(document.activeElement);
      const nextDir = isRtl() ? "ArrowLeft" : "ArrowRight";
      const prevDir = isRtl() ? "ArrowRight" : "ArrowLeft";
      if (event.key === "ArrowDown") {
        event.preventDefault();
        if (available.length) available[(current + 1 + available.length) % available.length].focus();
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        if (available.length) available[(current - 1 + available.length) % available.length].focus();
      } else if (event.key === "Home") {
        event.preventDefault();
        available[0]?.focus();
      } else if (event.key === "End") {
        event.preventDefault();
        available[available.length - 1]?.focus();
      } else if (event.key === nextDir) {
        event.preventDefault();
        const focused = available[current];
        if (focused?._bernSubmenu) {
          focused._bernSubmenu("first");
        } else if (topMenus.length > 1) {
          openTop((activeTopIndex + 1 + topMenus.length) % topMenus.length, "first");
        }
      } else if (event.key === prevDir) {
        event.preventDefault();
        if (level > 0) {
          const parentBtn = triggerButton;
          closeFrom(level);
          parentBtn?.focus?.();
        } else if (topMenus.length > 1) {
          openTop((activeTopIndex - 1 + topMenus.length) % topMenus.length, "first");
        }
      } else if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation?.();
        closeAll(true);
      } else if (event.key === "Tab") {
        closeAll();
      } else if (event.key === "Enter" || event.key === " ") {
        const focused = available[current];
        if (focused?._bernSubmenu) {
          event.preventDefault();
          focused._bernSubmenu("first");
        }
      }
    });

    portal.append(panel);
    positionMenuPanel(panel, anchor, level > 0);
    if (focusMode !== "none") focusPanelItem(stackEntry, focusMode);
  };

  const openTop = (index, focusMode = "none") => {
    if (index < 0 || index >= topMenus.length) return;
    const menu = topMenus[index];
    const trigger = topTriggers[index];
    if (!menu || !trigger) return;
    for (let i = 0; i < topTriggers.length; i++) {
      const on = i === index;
      topTriggers[i].classList.toggle("bern-menubar-trigger-open", on);
      topTriggers[i].setAttribute("aria-expanded", on ? "true" : "false");
    }
    activeTopIndex = index;
    openPanel(0, () => collectMenuSources(menu.sources), trigger, trigger, focusMode);
  };

  // Render top-level triggers reactively, omitting menus whose items are empty.
  effect(() => {
    const resolved = resolveTopMenus(menuBarFn(barCtx));
    rawScope?.dispose();
    rawScope = new Scope(null);
    within(rawScope, () => {
      const tracked = resolved.map((menu) => {
        const nonEmpty = cell(false);
        effect(() => {
          nonEmpty.set(collectMenuSources(menu.sources).length > 0);
        });
        return { menu, nonEmpty };
      });
      effect(() => {
        const nextMenus = tracked.filter((entry) => entry.nonEmpty.get()).map((entry) => entry.menu);
        closeAll();
        topScope?.dispose();
        topScope = new Scope(null);
        nav.replaceChildren();
        topMenus = nextMenus;
        topTriggers = [];
        within(topScope, () => {
          nextMenus.forEach((menu, index) => {
            const text = el("span");
            bindText(text, menu.label);
            const trigger = el("button", {
              class: "bern-menubar-trigger",
              type: "button",
              role: "menuitem",
              "aria-haspopup": "menu",
              "aria-expanded": "false",
              tabindex: index === 0 ? "0" : "-1",
            }, text);
            trigger.addEventListener("click", (event) => {
              event.stopPropagation();
              if (activeTopIndex === index) closeAll();
              else openTop(index, "none");
            });
            trigger.addEventListener("pointerenter", () => {
              if (activeTopIndex >= 0 && activeTopIndex !== index) openTop(index, "none");
            });
            trigger.addEventListener("keydown", (event) => {
              const nextDir = isRtl() ? "ArrowLeft" : "ArrowRight";
              const prevDir = isRtl() ? "ArrowRight" : "ArrowLeft";
              if (event.key === "ArrowDown" || event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                openTop(index, "first");
              } else if (event.key === "ArrowUp") {
                event.preventDefault();
                openTop(index, "last");
              } else if (event.key === nextDir) {
                event.preventDefault();
                const targetIndex = (index + 1) % topTriggers.length;
                if (activeTopIndex >= 0) openTop(targetIndex, "first");
                else topTriggers[targetIndex]?.focus();
              } else if (event.key === prevDir) {
                event.preventDefault();
                const targetIndex = (index - 1 + topTriggers.length) % topTriggers.length;
                if (activeTopIndex >= 0) openTop(targetIndex, "first");
                else topTriggers[targetIndex]?.focus();
              } else if (event.key === "Home") {
                event.preventDefault();
                if (activeTopIndex >= 0) openTop(0, "first");
                else topTriggers[0]?.focus();
              } else if (event.key === "End") {
                event.preventDefault();
                const last = topTriggers.length - 1;
                if (activeTopIndex >= 0) openTop(last, "first");
                else topTriggers[last]?.focus();
              } else if (event.key === "Escape" && activeTopIndex >= 0) {
                event.preventDefault();
                event.stopImmediatePropagation?.();
                closeAll(true);
              }
            });
            nav.append(trigger);
            topTriggers.push(trigger);
          });
        });
      });
    });
  });

  // Register global shortcuts and automation entries reactively across all levels.
  effect(() => {
    const menus = resolveTopMenus(menuBarFn(barCtx));
    const items = [];
    const walk = (entries) => {
      for (const entry of entries ?? []) {
        if (!entry || entry.kind === "divider") continue;
        if (entry.kind === "submenu") walk(entry.items?.());
        else if (entry.kind === "item") items.push(entry);
      }
    };
    for (const menu of menus) walk(collectMenuSources(menu.sources));
    shortcutScope?.dispose();
    shortcutScope = new Scope(null);
    within(shortcutScope, () => {
      for (const item of items) {
        const isEnabled = enabledOf(item.enabled);
        if (item.shortcut && item.action) {
          hooks.shortcut?.(
            item.shortcut,
            () => {
              closeAll();
              untrack(() => item.action());
            },
            () => Boolean(untrack(isEnabled)),
          );
        }
        if (item.id && barCtx.win) {
          control(barCtx, {
            target: () => target(barCtx, item.id),
            role: "button",
            label: item.label ?? (() => ""),
            enabled: isEnabled,
            actions: {
              activate: () => {
                closeAll();
                item.action?.();
              },
              ...(item.checked ? { value: () => (item.checked() ? "checked" : "unchecked") } : {}),
              ...(item.setFile ? { setFile: item.setFile, fileKinds: item.fileKinds } : {}),
            },
          });
        }
      }
    });
  });

  const onDocPointerDown = (event) => {
    if (openStack.length === 0) return;
    if (nav.contains(event.target) || openStack.some((entry) => entry.panel.contains(event.target))) return;
    closeAll();
  };
  const onDocKeyDown = (event) => {
    if (openStack.length === 0) return;
    if (event.key === "Escape" && !event.isComposing) {
      event.preventDefault();
      event.stopImmediatePropagation?.();
      closeAll(true);
    }
  };
  const onBlurOrResize = () => {
    if (openStack.length > 0) closeAll();
  };
  document.addEventListener("pointerdown", onDocPointerDown, true);
  document.addEventListener("keydown", onDocKeyDown, true);
  globalThis.addEventListener?.("blur", onBlurOrResize);
  globalThis.addEventListener?.("resize", onBlurOrResize);
  onCleanup(() => {
    closeAll();
    rawScope?.dispose();
    topScope?.dispose();
    shortcutScope?.dispose();
    document.removeEventListener("pointerdown", onDocPointerDown, true);
    document.removeEventListener("keydown", onDocKeyDown, true);
    globalThis.removeEventListener?.("blur", onBlurOrResize);
    globalThis.removeEventListener?.("resize", onBlurOrResize);
  });

  return {
    closeAll,
    isOpen: () => openStack.length > 0,
  };
}

export class WindowManager {
  constructor(app, root) {
    this.app = app;
    this.primary = app.primary;
    this.windows = new Map();
    this.order = cell([]);
    this.active = cell(null);
    this.narrow = cell(false);
    this.primaryCtx = cell(null);
    this.menuBarClose = null;
    this.menuBarOpen = () => false;
    this.root = root;
    this.desktop = el("main", { class: "bern-desktop" });
    const hasMenuBar = Boolean(app.menuBar);
    const name = el("span", { class: "bern-appname" });
    bindText(name, () => tr("app.name"));
    const bar = el("header", { class: hasMenuBar ? "bern-appbar bern-appbar-menubar" : "bern-appbar" });
    if (hasMenuBar) {
      this.menuBarNav = el("nav", { class: "bern-menubar", role: "menubar" });
      this.menuBarPortal = el("div", { class: "bern-menubar-portal" });
      bar.append(this.menuBarNav);
    }
    // The window switcher exists only for explicit floating windows (not utility tool panels),
    // the ones that can be minimized or hidden behind each other.
    if (app.windows.some((kind) => kind.presentation === "floating" && (kind.switcher ?? !kind.utility))) {
      this.switcher = el("div", { class: "bern-switcher", role: "toolbar" });
      bindAttr(this.switcher, "aria-label", () => tr("bern.window.switcher"));
    }
    const trailing = el("div", { class: "bern-appbar-trailing" });
    const settings = app.windows.find((kind) => kind.settings);
    if (settings) {
      const button = el("button", { class: "bern-icon-button", type: "button" }, icon("gearshape", 16));
      bindAttr(button, "aria-label", () => tr("bern.window.settings"));
      bindAttr(button, "title", () => tr("bern.window.settings"));
      button.addEventListener("click", () => this.open(settings.id));
      trailing.append(button);
      document.addEventListener("keydown", (event) => {
        if ((event.metaKey || event.ctrlKey) && event.key === ",") {
          event.preventDefault();
          this.open(settings.id);
        }
      });
    }
    const hasAppBarControls = Boolean(this.switcher || settings);
    if (hasAppBarControls) {
      if (hasMenuBar) bar.classList.add("bern-appbar-combined");
      bar.prepend(name);
      if (this.switcher) bar.append(this.switcher);
      bar.append(trailing);
      if (this.switcher) effect(() => this.renderSwitcher());
    }
    // With nothing to switch to, open, or show in a menu bar, the bar would
    // only repeat the name the tab already shows: the page starts at the
    // window's content, as an application's window does under its own title bar.
    if (hasMenuBar || hasAppBarControls) root.append(bar);
    root.append(this.desktop);
    if (this.menuBarPortal) root.append(this.menuBarPortal);
    if (hasMenuBar) {
      effect(() => {
        const isNarrow = this.narrow.get();
        if (isNarrow) this.menuBarClose?.();
        this.menuBarNav.hidden = isNarrow;
        if (!hasAppBarControls) bar.hidden = isNarrow;
      });
      let menuBarScope = null;
      effect(() => {
        const ctx = this.primaryCtx.get();
        menuBarScope?.dispose();
        menuBarScope = null;
        this.menuBarClose = null;
        this.menuBarOpen = () => false;
        this.menuBarNav.replaceChildren();
        this.menuBarPortal.replaceChildren();
        if (!ctx) return;
        menuBarScope = new Scope(null);
        within(menuBarScope, () => {
          const ctrl = mountMenuBar(this.menuBarNav, this.menuBarPortal, ctx, app.menuBar);
          this.menuBarClose = ctrl.closeAll;
          this.menuBarOpen = ctrl.isOpen;
        });
      });
    }
    // Closing the main window by a command leaves the page with a way back.
    const main = app.windows.find((kind) => kind.presentation === "page");
    if (main) {
      const title = el("h1", { class: "bern-empty-title" });
      bindText(title, () => tr("app.name"));
      const reopen = el("button", { class: "bern-button bern-button-prominent", type: "button" });
      bindText(reopen, () => fmt("bern.window.reopen", { title: tr(main.title) }));
      reopen.addEventListener("click", () => this.open(main.id));
      const empty = el("div", { class: "bern-empty-page" }, title, reopen);
      this.desktop.append(empty);
      effect(() => {
        empty.hidden = this.order.get().some((win) => win.spec === main);
      });
    }
    document.addEventListener("keydown", (event) => this.keydown(event));
    const measure = () => this.narrow.set(this.desktop.clientWidth < 768);
    new ResizeObserver(() => {
      measure();
      for (const win of this.windows.values()) win.reportFacts();
    }).observe(this.desktop);
    measure();
    effect(() => root.classList.toggle("bern-narrow", this.narrow.get()));
    const refresh = () => {
      for (const win of this.windows.values()) win.reportFacts();
    };
    document.addEventListener("visibilitychange", refresh);
    globalThis.addEventListener?.("focus", refresh);
    globalThis.addEventListener?.("blur", refresh);
  }

  windowSlot(id, key = "") {
    const normalized = key ? String(key) : "";
    return normalized ? `${id}\0${normalized}` : id;
  }

  findSlot(id, key = "") {
    return this.windows.get(this.windowSlot(id, key)) ?? null;
  }

  renderSwitcher() {
    const active = this.active.get();
    this.order.get();
    this.switcher.replaceChildren();
    for (const kind of this.app.windows) {
      if (kind.presentation !== "floating" || !(kind.switcher ?? !kind.utility)) continue;
      const openInstances = [...this.windows.values()].filter((candidate) => candidate.spec === kind);
      const entries = openInstances.length ? openInstances : [null];
      for (const win of entries) {
        const state = win?.state.get();
        const text = el("span");
        bindText(text, () => (win?.key ? `${tr(kind.title)} — ${win.key}` : tr(kind.title)));
        const button = el("button", { class: "bern-switch-item", type: "button" }, text);
        button.setAttribute("aria-pressed", win && win === active && state.visibility !== MINIMIZED ? "true" : "false");
        if (!win) button.classList.add("bern-switch-closed");
        if (state?.visibility === MINIMIZED) button.classList.add("bern-switch-minimized");
        button.addEventListener("click", () => this.open(kind.id, win?.key ?? ""));
        this.switcher.append(button);
      }
    }
  }

  /// The topmost open dialog, which holds keyboard focus.
  topDialog() {
    const dialogs = [...this.windows.values()].filter((win) => win.dialog);
    return dialogs.sort((a, b) => Number(a.root.style.zIndex) - Number(b.root.style.zIndex)).pop() ?? null;
  }

  /// Escape closes the top dialog through the close protocol; Tab stays
  /// inside it. Its own confirmation or alert handles keys first.
  keydown(event) {
    // Native view overlays and open menu bar panels manage their own Escape.
    if (event.target.closest?.("dialog[open]") || this.menuBarOpen?.()) return;
    const top = this.topDialog();
    if (!top || event.defaultPrevented) return;
    if (top.pendingClose.peek() || top.failure.peek()) return;
    if (event.key === "Escape" && !event.isComposing) {
      event.preventDefault();
      this.close(top);
    } else if (event.key === "Tab") {
      trapFocus(top.element, event);
    }
  }

  /// Open a window kind (or a keyed instance of a multi-instance window),
  /// or bring its existing instance forward.
  open(id, key = "") {
    const index = this.app.windows.findIndex((kind) => kind.id === id);
    if (index < 0) return null;
    const kind = this.app.windows[index];
    const instanceKey = kind.multi === false ? "" : (key ? String(key) : "");
    const slot = this.windowSlot(id, instanceKey);
    const existing = this.windows.get(slot);
    if (existing) {
      if (existing.state.peek().visibility === MINIMIZED) this.setState(existing, { visibility: VISIBLE });
      this.activate(existing);
      return existing;
    }
    const win = new Win(this, index, kind, instanceKey);
    const openedBytes = instanceKey ? host.windowOpenedKeyed(index, instanceKey) : host.windowOpened(index);
    const reader = new Reader(openedBytes);
    if (reader.u8() !== 0) {
      reportError(`${reader.text()}: ${reader.text()}`);
      return null;
    }
    win.generation = reader.u64();
    win.id = reader.text();
    const count = reader.u32();
    for (let i = 0; i < count; i++) {
      const sessionIndex = reader.u32();
      const type = this.app.sessions[sessionIndex];
      win.sessions[type.name] = new SessionState(win, sessionIndex, type, reader);
    }
    win.returnFocus = document.activeElement;
    this.windows.set(slot, win);
    this.mount(win);
    this.order.set([...this.order.peek(), win]);
    this.activate(win);
    if (win.dialog) {
      // Focus moves into the dialog: from the keyboard to its first
      // control, from a pointer to the dialog itself, so a field it opens
      // with does not stand focused under the pointer.
      requestAnimationFrame(() => {
        const content = win.element.querySelector(".bern-window-content");
        ((keyboardLast && focusables(content)[0]) || win.element).focus();
      });
    }
    return win;
  }

  /// Bring an open window (or keyed instance) forward, opening it if closed.
  activateSlot(id, key = "") {
    return this.open(id, key);
  }

  mount(win) {
    const kind = win.spec;
    win.scope = new Scope(null);
    const ctx = { win, s: win.sessions, comp: kind.id, key: null, page: page(), path: null };
    const body = el("div", { class: "bern-window-body" });
    const content = el("div", { class: "bern-window-content" });
    within(win.scope, () => {
      touchCapability(win.touch);
      if (win.dialog) this.mountDialog(win, ctx, body);
      else if (win.floating) this.mountFloating(win, body);
      else {
        win.element = el("div", { class: "bern-window bern-window-page", "data-bern-window": kind.id }, body);
        win.root = win.element;
      }
      if (!win.dialog) body.append(pageHeader(ctx, null, false));
      body.append(content);
      if (this.app.layouts) this.sizeWindow(win);
      if (kind.id === this.primary) {
        this.primaryCtx.set(ctx);
        onCleanup(() => {
          if (this.primaryCtx.peek() === ctx) this.primaryCtx.set(null);
        });
      }
      kind.render(content, ctx);
      if (kind.idleAfter) hooks.idle?.(win, kind.idleAfter, () => kind.idleEnabled ? kind.idleEnabled(ctx) : true);
      let hoverLeaveTimer = null;
      const onPointerEnter = () => {
        if (hoverLeaveTimer !== null) {
          clearTimeout(hoverLeaveTimer);
          hoverLeaveTimer = null;
        }
        win.hovered.set(true);
      };
      const onPointerLeave = () => {
        const delayMs = Math.max(0, Number(kind.hoverLeaveDelay ?? 0) * 1000);
        if (delayMs > 0) {
          if (hoverLeaveTimer !== null) clearTimeout(hoverLeaveTimer);
          hoverLeaveTimer = setTimeout(() => {
            hoverLeaveTimer = null;
            win.hovered.set(false);
          }, delayMs);
        } else {
          win.hovered.set(false);
        }
      };
      win.element.addEventListener("pointerenter", onPointerEnter);
      win.element.addEventListener("pointerleave", onPointerLeave);
      onCleanup(() => {
        if (hoverLeaveTimer !== null) {
          clearTimeout(hoverLeaveTimer);
          hoverLeaveTimer = null;
        }
        win.element.removeEventListener("pointerenter", onPointerEnter);
        win.element.removeEventListener("pointerleave", onPointerLeave);
      });
      // Immersive: the page header and its toolbar hide, and the pointer
      // once the window is idle.
      if (kind.immersive) effect(() => win.element.classList.toggle("bern-immersive", kind.immersive(ctx) === true));
      // Landscape: a phone turns the page while it holds.
      if (kind.landscape) hooks.landscape?.(() => kind.landscape(ctx) === true);
      // `keep_screen_on`: hold a Screen Wake Lock while requested and the window & tab are active and visible.
      if (kind.keepScreenOn) {
        let sentinel = null;
        let disposed = false;
        let seq = 0;
        const tabVisible = cell(typeof document === "undefined" || document.visibilityState === "visible");
        const tabFocused = cell(typeof document === "undefined" || typeof document.hasFocus !== "function" || document.hasFocus());
        const releaseLock = () => {
          seq += 1;
          const active = sentinel;
          sentinel = null;
          if (active && typeof active.release === "function") {
            try { active.release().catch(() => {}); } catch {}
          }
        };
        const shouldHold = () => {
          if (disposed || !tabVisible.peek() || !tabFocused.peek()) return false;
          if (this.active.peek() !== win) return false;
          if (win.state.peek().visibility !== VISIBLE) return false;
          if (win.root.classList.contains("bern-hidden-on-deactivate")) return false;
          return kind.keepScreenOn(ctx) === true;
        };
        const syncLock = (want) => {
          if (disposed || !want) {
            releaseLock();
            return;
          }
          if (sentinel) return;
          const wakeLock = typeof navigator !== "undefined" ? navigator.wakeLock : null;
          if (!wakeLock || typeof wakeLock.request !== "function") return;
          const ticket = ++seq;
          try {
            Promise.resolve(wakeLock.request("screen")).then((lock) => {
              if (disposed || ticket !== seq || !shouldHold()) {
                try { lock?.release?.().catch?.(() => {}); } catch {}
                return;
              }
              sentinel = lock;
              lock?.addEventListener?.("release", () => {
                if (sentinel === lock) sentinel = null;
              });
            }).catch(() => {});
          } catch {}
        };
        const onVisibility = () => tabVisible.set(typeof document === "undefined" || document.visibilityState === "visible");
        const onFocus = () => tabFocused.set(true);
        const onBlur = () => tabFocused.set(false);
        if (typeof document !== "undefined") {
          document.addEventListener("visibilitychange", onVisibility);
        }
        globalThis.addEventListener?.("focus", onFocus);
        globalThis.addEventListener?.("blur", onBlur);
        onCleanup(() => {
          disposed = true;
          if (typeof document !== "undefined") {
            document.removeEventListener("visibilitychange", onVisibility);
          }
          globalThis.removeEventListener?.("focus", onFocus);
          globalThis.removeEventListener?.("blur", onBlur);
          releaseLock();
        });
        effect(() => {
          const want = tabVisible.get() && tabFocused.get() &&
            this.active.get() === win &&
            win.state.get().visibility === VISIBLE &&
            kind.keepScreenOn(ctx) === true;
          syncLock(want);
        });
      }
      // `hide_on_deactivate`: hide the window while the browser tab/window is inactive.
      if (kind.hideOnDeactivate) {
        const deactivated = cell(false);
        const onBlur = () => deactivated.set(true);
        const onFocus = () => deactivated.set(false);
        globalThis.addEventListener?.("blur", onBlur);
        globalThis.addEventListener?.("focus", onFocus);
        onCleanup(() => {
          globalThis.removeEventListener?.("blur", onBlur);
          globalThis.removeEventListener?.("focus", onFocus);
        });
        effect(() => {
          const hidden = deactivated.get() && kind.hideOnDeactivate(ctx) === true;
          win.root.classList.toggle("bern-hidden-on-deactivate", hidden);
        });
      }
      if (kind.closeCheck) win.closeCheck = kind.closeCheck(win);
      if (win.floating) effect(() => this.place(win));
      effect(() => this.dialog(win));
      effect(() => this.alert(win));
    });
    win.element.addEventListener("pointerdown", () => this.activate(win), true);
    this.desktop.append(win.root);
    requestAnimationFrame(() => win.reportFacts());
  }

  /// Keeps `window.compact` and its siblings to the width of the window.
  /// Before the window is laid out they follow the room it gets, so its
  /// first content is already built for that size.
  sizeWindow(win) {
    const apply = (width, height) => {
      win.width = width;
      const size = sizeOf(width, this.app.layouts);
      batch(() => {
        for (const name of SIZES) win[name].set(name === size);
        win.short.set(height > 0 && height < this.app.layouts.compact);
      });
    };
    const update = () => {
      const width = win.element.clientWidth;
      if (width) apply(width, win.element.clientHeight);
    };
    const observer = new ResizeObserver(update);
    observer.observe(win.element);
    onCleanup(() => observer.disconnect());
    if (win.element.clientWidth) update();
    else {
      const desktop = this.desktop.getBoundingClientRect();
      // A page not laid out yet has no size to go by: the widest then.
      const room = {
        width: desktop.width || globalThis.innerWidth || Infinity,
        height: desktop.height || globalThis.innerHeight || Infinity,
      };
      apply(...windowRoom(win.spec, win.state.peek(), room, this.narrow.peek()));
    }
  }

  /// A modal dialog over a scrim: the title and toolbar in its header with
  /// a close button, and no minimize or maximize.
  mountDialog(win, ctx, body) {
    const kind = win.spec;
    const header = pageHeader(ctx, () => tr(kind.title), true);
    header.classList.add("bern-dialog-header");
    header.querySelector(".bern-page-title").id = `bern-title-${kind.id}`;
    const close = el("button", { class: "bern-icon-button", type: "button" }, icon("xmark", 16));
    bindAttr(close, "aria-label", () => tr("bern.window.close"));
    bindAttr(close, "title", () => tr("bern.window.close"));
    close.addEventListener("click", () => this.close(win));
    header.append(close);
    const element = el("section", {
      class: "bern-window bern-window-dialog", role: "dialog", "aria-modal": "true",
      "aria-labelledby": `bern-title-${kind.id}`, "data-bern-window": kind.id, tabindex: "-1",
    }, header, body);
    element.style.setProperty("--bern-dialog-width", `${kind.width ?? 560}px`);
    if (kind.height) {
      element.classList.add("bern-sized-height");
      element.style.setProperty("--bern-dialog-height", `${kind.height}px`);
    }
    const layer = el("div", { class: "bern-dialog-layer" }, element);
    // A click that starts and ends on the scrim requests closing.
    let fromScrim = false;
    layer.addEventListener("pointerdown", (event) => {
      fromScrim = event.target === layer;
    });
    layer.addEventListener("click", (event) => {
      if (fromScrim && event.target === layer) this.close(win);
      fromScrim = false;
    });
    win.element = element;
    win.root = layer;
  }

  /// A floating window: a movable, resizable panel with its own title bar
  /// (or borderless when `chrome: borderless`, dragged via `WindowDragArea`).
  mountFloating(win, body) {
    const kind = win.spec;
    if (kind.borderless) {
      const element = el("section", {
        class: "bern-window bern-window-floating bern-window-borderless",
        role: "dialog",
        "data-bern-window": kind.id,
      }, body);
      bindAttr(element, "aria-label", () => tr(kind.title));
      win.element = element;
      win.root = element;
      this.draggableRegion(win, body);
      if (kind.resizable) this.resizable(win);
      return;
    }
    const title = el("h1", { class: "bern-window-title", id: `bern-title-${kind.id}` });
    bindText(title, () => tr(kind.title));
    const button = (name, label, action) => {
      const node = el("button", { class: "bern-icon-button bern-window-control", type: "button" }, icon(name, 16));
      bindAttr(node, "aria-label", label);
      bindAttr(node, "title", label);
      node.addEventListener("click", (event) => {
        event.stopPropagation();
        action();
      });
      return node;
    };
    const controlsBox = el("div", { class: "bern-window-controls" });
    controlsBox.append(button("minus", () => tr("bern.window.minimize"), () => this.command(win, "minimize")));
    if (kind.resizable) {
      const toggle = button("square", () => tr(win.state.get().maximized ? "bern.window.restore" : "bern.window.maximize"),
        () => this.command(win, win.state.peek().maximized ? "restore" : "maximize"));
      effect(() => toggle.replaceChildren(icon(win.state.get().maximized ? "square.on.square" : "square", 16)));
      controlsBox.append(toggle);
    }
    controlsBox.append(button("xmark", () => tr("bern.window.close"), () => this.close(win)));
    const titlebar = el("div", { class: "bern-titlebar" }, title, controlsBox);
    const element = el("section", {
      class: "bern-window bern-window-floating", role: "dialog", "aria-labelledby": `bern-title-${kind.id}`,
      "data-bern-window": kind.id,
    }, titlebar, body);
    win.element = element;
    win.root = element;
    titlebar.addEventListener("dblclick", () => {
      if (kind.resizable) this.command(win, win.state.peek().maximized ? "restore" : "maximize");
    });
    this.draggable(win, titlebar);
    this.draggableRegion(win, body);
    if (kind.resizable) this.resizable(win);
  }

  /// A floating window's size and position, from its frame or declaration.
  place(win) {
    const { visibility, maximized, frame } = win.state.get();
    const element = win.element;
    element.hidden = visibility === MINIMIZED;
    element.classList.toggle("bern-maximized", maximized);
    if (maximized || this.narrow.get()) {
      element.style.left = element.style.top = element.style.width = element.style.height = "";
      return;
    }
    const kind = win.spec;
    const desktop = this.desktop.getBoundingClientRect();
    const width = Math.min(frame?.width ?? kind.width ?? 640, desktop.width);
    const height = Math.min(frame?.height ?? kind.height ?? 480, desktop.height);
    const x = frame?.x ?? Math.max(0, (desktop.width - width) / 2);
    const y = frame?.y ?? Math.max(16, (desktop.height - height) / 3);
    element.style.left = `${x}px`;
    element.style.top = `${y}px`;
    element.style.width = `${width}px`;
    element.style.height = `${height}px`;
    if (kind.minWidth) element.style.minWidth = `${kind.minWidth}px`;
    if (kind.minHeight) element.style.minHeight = `${kind.minHeight}px`;
  }

  setState(win, change) {
    win.state.set({ ...win.state.peek(), ...change });
    requestAnimationFrame(() => win.reportFacts());
  }

  /// Bring a window forward: the page stays at the bottom, floating
  /// windows above it and dialogs above everything.
  activate(win) {
    const order = this.order.peek().filter((candidate) => candidate !== win);
    order.push(win);
    this.order.set(order);
    order.forEach((candidate, index) => {
      const layer = candidate.dialog ? 1000 : candidate.floating ? 10 : 0;
      candidate.root.style.zIndex = String(layer + index);
      candidate.element.classList.toggle("bern-window-active", candidate === win);
    });
    const previous = this.active.peek();
    this.active.set(win);
    previous?.reportFacts();
    win.reportFacts();
  }

  /// A window command, run the same way for the window's own controls and
  /// for every entry; it reports the facts it causes as caused by a command.
  command(win, action, args = {}) {
    const actions = win.actions();
    if (!(actions & (1 << ACTION[action]))) {
      throw new CommandFailure("target_unavailable", `\`${win.id}\` cannot ${action} now`);
    }
    win.commandInFlight = true;
    try {
      const { visibility, maximized, frame } = win.state.peek();
      switch (action) {
        case "minimize":
          win.state.set({ visibility: MINIMIZED, maximized, frame });
          this.activateTop(win);
          break;
        case "restore":
          if (visibility === MINIMIZED) {
            win.state.set({ visibility: VISIBLE, maximized, frame });
            this.activate(win);
          } else win.state.set({ visibility, maximized: false, frame });
          break;
        case "maximize":
          win.state.set({ visibility, maximized: true, frame: this.frameOf(win) });
          break;
        case "move":
        case "resize": {
          const current = this.frameOf(win);
          const next = { ...current, ...args };
          win.state.set({ visibility, maximized, frame: next });
          break;
        }
      }
      win.reportFacts();
    } finally {
      win.commandInFlight = false;
    }
  }

  frameOf(win) {
    return win.frame();
  }

  activateTop(except) {
    const order = this.order.peek().filter((win) => win !== except && win.state.peek().visibility !== MINIMIZED);
    if (order.length) this.activate(order[order.length - 1]);
    else {
      this.active.set(null);
      except.reportFacts();
    }
  }

  /// Start dragging a floating window: the preview moves the element;
  /// releasing commits one `move`.
  startDrag(win, captureTarget, event) {
    const { maximized } = win.state.peek();
    if (maximized || this.narrow.peek() || !(win.actions() & (1 << ACTION.move))) return;
    const start = this.frameOf(win);
    const origin = { x: event.clientX, y: event.clientY };
    captureTarget.setPointerCapture?.(event.pointerId);
    const desktop = this.desktop.getBoundingClientRect();
    const position = (e) => ({
      x: Math.min(desktop.width - 80, Math.max(80 - start.width, start.x + e.clientX - origin.x)),
      y: Math.min(desktop.height - 36, Math.max(0, start.y + e.clientY - origin.y)),
    });
    const move = (e) => {
      const next = position(e);
      win.element.style.left = `${next.x}px`;
      win.element.style.top = `${next.y}px`;
    };
    const up = (e) => {
      captureTarget.removeEventListener("pointermove", move);
      captureTarget.removeEventListener("pointerup", up);
      captureTarget.removeEventListener("pointercancel", up);
      const next = position(e);
      if (next.x !== start.x || next.y !== start.y) this.command(win, "move", next);
    };
    captureTarget.addEventListener("pointermove", move);
    captureTarget.addEventListener("pointerup", up);
    captureTarget.addEventListener("pointercancel", up);
  }

  /// Drag a floating window from any descendant `WindowDragArea`
  /// (`[data-bern-drag-handle="1"]`), ignoring interactive controls.
  draggableRegion(win, container) {
    container.addEventListener("pointerdown", (event) => {
      if (event.button !== 0) return;
      const target = event.target;
      if (!target?.closest?.('[data-bern-drag-handle="1"], .bern-window-drag-area')) return;
      if (target.closest?.('button, a, input, textarea, select, [role="button"], [contenteditable="true"]')) return;
      this.startDrag(win, container, event);
    });
  }

  /// Drag the title bar: the preview only moves the element; releasing it
  /// commits one `move`.
  draggable(win, handle) {
    handle.addEventListener("pointerdown", (event) => {
      if (event.button !== 0 || event.target.closest("button")) return;
      this.startDrag(win, handle, event);
    });
    handle.addEventListener("keydown", (event) => {
      const step = { ArrowLeft: [-8, 0], ArrowRight: [8, 0], ArrowUp: [0, -8], ArrowDown: [0, 8] }[event.key];
      if (!step) return;
      event.preventDefault();
      const frame = this.frameOf(win);
      try {
        if (event.shiftKey) {
          this.command(win, "resize", { width: Math.max(win.spec.minWidth ?? 200, frame.width + step[0]), height: Math.max(win.spec.minHeight ?? 120, frame.height + step[1]) });
        } else this.command(win, "move", { x: frame.x + step[0], y: Math.max(0, frame.y + step[1]) });
      } catch (error) {
        reportError(error);
      }
    });
    handle.tabIndex = 0;
  }

  /// Resize from the edges and corners; releasing commits one `resize`.
  resizable(win) {
    for (const edge of ["n", "e", "s", "w", "ne", "nw", "se", "sw"]) {
      const grip = el("div", { class: `bern-grip bern-grip-${edge}`, "aria-hidden": "true" });
      grip.addEventListener("pointerdown", (event) => {
        if (!(win.actions() & (1 << ACTION.resize))) return;
        event.preventDefault();
        event.stopPropagation();
        grip.setPointerCapture(event.pointerId);
        const start = this.frameOf(win);
        const origin = { x: event.clientX, y: event.clientY };
        const minWidth = win.spec.minWidth ?? 240;
        const minHeight = win.spec.minHeight ?? 160;
        const frame = (e) => {
          const dx = e.clientX - origin.x;
          const dy = e.clientY - origin.y;
          let { x, y, width, height } = start;
          if (edge.includes("e")) width = Math.max(minWidth, start.width + dx);
          if (edge.includes("s")) height = Math.max(minHeight, start.height + dy);
          if (edge.includes("w")) {
            width = Math.max(minWidth, start.width - dx);
            x = start.x + start.width - width;
          }
          if (edge.includes("n")) {
            height = Math.max(minHeight, start.height - dy);
            y = Math.max(0, start.y + start.height - height);
          }
          return { x, y, width, height };
        };
        const move = (e) => {
          const next = frame(e);
          Object.assign(win.element.style, { left: `${next.x}px`, top: `${next.y}px`, width: `${next.width}px`, height: `${next.height}px` });
        };
        const up = (e) => {
          grip.removeEventListener("pointermove", move);
          grip.removeEventListener("pointerup", up);
          this.command(win, "resize", frame(e));
        };
        grip.addEventListener("pointermove", move);
        grip.addEventListener("pointerup", up);
      });
      win.element.append(grip);
    }
  }

  /// Request closing through the close protocol: close now, or show the
  /// window's confirmation and wait for a decision.
  close(win) {
    try {
      return this.requestClose(win);
    } catch (error) {
      win.fail(error);
      return null;
    }
  }

  requestClose(win) {
    const check = win.closeCheck;
    const needs = check ? untrack(check.needsConfirmation) : false;
    const reader = host.requestClose(win, needs, !!check?.save);
    if (reader.u8() !== 0) throw new CommandFailure(reader.text(), reader.text());
    if (reader.u8() === 0) {
      this.finishClose(win);
      return { outcome: 0, window: win.id };
    }
    const confirmation = reader.text();
    const draftRevision = reader.u64();
    const pending = {
      id: confirmation, draftRevision, message: untrack(check.message), canSave: !!check.save,
    };
    win.pendingClose.set(pending);
    return { outcome: 2, window: win.id, ...pending };
  }

  /// Decide a pending confirmation, as its dialog does.
  confirmClose(win, confirmation, decision, done) {
    const reader = host.confirmClose(win, confirmation, decision);
    if (reader.u8() !== 0) {
      done(new CommandFailure(reader.text(), reader.text()));
      return;
    }
    const step = reader.u8();
    win.pendingClose.set(null);
    if (step === 0) {
      this.finishClose(win);
      done(null, { outcome: 0, window: win.id });
    } else if (step === 2) {
      done(null, { outcome: 1, window: win.id, reason: "cancelled" });
    } else {
      win.closeCheck.save((failure) => {
        if (failure) done(null, { outcome: 1, window: win.id, reason: `save_failed: ${failure.code}` });
        else {
          this.finishClose(win);
          done(null, { outcome: 0, window: win.id });
        }
      });
    }
  }

  finishClose(win) {
    win.disposeFullscreen?.();
    win.scope.dispose();
    win.root.remove();
    this.windows.delete(win.slot);
    this.order.set(this.order.peek().filter((candidate) => candidate !== win));
    host.windowClosed(win.kind, win.generation);
    if (this.active.peek() === win) this.activateTop(win);
    // Focus returns to what opened the dialog.
    if (win.dialog && win.returnFocus?.isConnected) win.returnFocus.focus();
  }

  needsBeforeUnload() {
    for (const win of this.windows.values()) {
      if (win.allowsClose) continue;
      if (win.pendingClose.peek()) return true;
      const check = win.closeCheck;
      if (check && untrack(check.needsConfirmation)) return true;
    }
    return false;
  }

  /// A modal alert over its own window; Escape chooses `cancel` and Tab
  /// stays inside.
  modal(win, title, detail, buttons, cancel, initial) {
    const heading = el("h2", { class: "bern-alert-title", id: `bern-alert-${win.spec.id}` }, title);
    const box = el("div", {
      class: "bern-alert", role: "alertdialog", "aria-modal": "true", "aria-labelledby": `bern-alert-${win.spec.id}`,
    }, heading, el("p", { class: "bern-alert-detail" }, detail), el("div", { class: "bern-alert-buttons" }, ...buttons));
    const scrim = el("div", { class: "bern-scrim" }, box);
    scrim.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && !event.isComposing) {
        event.preventDefault();
        cancel.click();
      } else if (event.key === "Tab") trapFocus(box, event);
    });
    win.element.append(scrim);
    queueMicrotask(() => initial.focus());
    onCleanup(() => scrim.remove());
  }

  /// The close confirmation: Save, Don't Save and Cancel, or Discard and
  /// Cancel, with the main choice last.
  dialog(win) {
    const pending = win.pendingClose.get();
    if (!pending) return;
    const choice = (label, decision, kind) => {
      const node = el("button", { class: `bern-button bern-button-${kind}`, type: "button" }, tr(label));
      node.addEventListener("click", () => this.confirmClose(win, pending.id, decision, (failure) => {
        if (failure) win.fail(failure);
      }));
      return node;
    };
    const cancel = choice("bern.close.cancel", 2, "standard");
    const detail = tr(pending.canSave ? "bern.close.save_detail" : "bern.close.discard_detail");
    if (pending.canSave) {
      const save = choice("bern.close.save", 0, "prominent");
      const discard = choice("bern.close.dont_save", 1, "destructive-plain");
      discard.classList.add("bern-alert-aside");
      this.modal(win, pending.message, detail, [discard, cancel, save], cancel, save);
    } else {
      this.modal(win, pending.message, detail, [cancel, choice("bern.close.discard", 1, "destructive")], cancel, cancel);
    }
  }

  /// A failed command shows an alert in its window.
  alert(win) {
    const failure = win.failure.get();
    if (!failure) return;
    const ok = el("button", { class: "bern-button bern-button-prominent", type: "button" }, tr("bern.alert.ok"));
    ok.addEventListener("click", () => win.failure.set(null));
    this.modal(win, tr("bern.alert.failed"), failure.message || failure.code || String(failure), [ok], ok, ok);
  }
}

/// Drafts of one session type in one window instance. Fields are cells;
/// writes go through Rust and apply only when accepted.
class SessionState {
  constructor(win, index, type, reader) {
    for (const [field, spec] of type.fields.entries()) {
      const value = cell(spec.codec[0](reader));
      this[spec.name] = {
        get: () => value.get(),
        peek: () => value.peek(),
        set: (next) => {
          if (win.set(index, field, spec.codec[1], next)) value.set(next);
        },
      };
    }
  }
}

let manager = null;

/// Run commands of the window that owns a control.
export function windowOf(ctx) {
  return ctx.win;
}

export function openWindow(id, key = "") {
  manager.open(id, key);
}

export function activateWindow(id, key = "") {
  manager.activateSlot(id, key);
}

export async function toggleFullscreen(id, key = "") {
  const win = manager.findSlot(id, key);
  const element = win?.element;
  if (!element) return;
  const activeElement = document.fullscreenElement || document.webkitFullscreenElement || null;
  if (activeElement) {
    try {
      const exit = document.exitFullscreen ?? document.webkitExitFullscreen;
      if (exit) await exit.call(document);
    } catch (error) { console.error("Fullscreen exit failed", error); }
    win.setPseudoFullscreen?.(false);
    return;
  }
  if (win.pseudoFullscreen?.peek()) {
    win.setPseudoFullscreen(false);
    return;
  }
  element.dataset.bernWindowKind = id;
  element.dataset.bernWindowSlot = win.slot;
  const request = element.requestFullscreen ?? element.webkitRequestFullscreen;
  const enabled = (document.fullscreenEnabled ?? document.webkitFullscreenEnabled ?? true) !== false;
  if (enabled && typeof request === "function") {
    try {
      const pending = Promise.resolve(request.call(element));
      pending.catch(() => {});
      await Promise.race([
        pending,
        new Promise((resolve) => setTimeout(resolve, 250)),
      ]);
      if (document.fullscreenElement || document.webkitFullscreenElement) return;
    } catch {
      // Mobile browsers such as iOS Safari refuse non-video Fullscreen API;
      // fall back to viewport-filling fullscreen so canvas playback keeps overlays.
    }
  }
  win.setPseudoFullscreen?.(true);
}

export function closeWindow(id, key = "") {
  const win = manager.findSlot(id, key);
  if (win) manager.close(win);
}

// MARK: - Startup

/// Start the page: load the runtime, start the engine, open the windows
/// that open at launch.
export async function start(app) {
  icons = app.icons;
  appIcons = app.appIcons ?? {};
  supportedLanguages = app.languages;
  defaultLanguage = app.defaultLanguage;
  allStrings = app.strings;
  let kept = null;
  try {
    kept = localStorage.getItem("bern.language");
  } catch {}
  const initial = chooseLanguage(app.languages, app.defaultLanguage);
  followsSystemCell.set(!(kept && app.languages.includes(kept)));
  languageCell.set(initial);
  stringsCell.set(app.strings[initial] ?? app.strings[app.defaultLanguage] ?? {});
  effect(() => {
    document.documentElement.lang = languageCell.get();
    document.title = tr("app.name");
  });
  engine = app.engine;
  const root = document.getElementById("bern-host");
  try {
    await host.load(app.wasm, app.mode);
    if (app.mode === "ui") {
      // The channel credential travels in the address fragment, which the
      // browser never sends to the server.
      const token = new URLSearchParams(location.hash.slice(1)).get("token") ?? "";
      host.startRemote(token);
      linkBanner(root);
      const connected = new Promise((resolve, reject) => {
        link.firstConnect = { resolve, reject };
      });
      link.open();
      await connected;
    } else {
      host.start(app.fingerprint, app.resources);
      host.setLanguage(languageCell.get());
    }
    media.attach();
    await webExtension?.start?.();
  } catch (error) {
    root.replaceChildren(el("div", { class: "bern-startup-failure", role: "alert" },
      el("h1", {}, tr("bern.startup.failed")), el("p", {}, host.lastPanic ?? String(error.message ?? error))));
    throw error;
  }
  manager = new WindowManager(app, root);
  if (!window.__bernBeforeUnloadInstalled) {
    window.__bernBeforeUnloadInstalled = true;
    window.addEventListener("beforeunload", (event) => {
      if (manager?.needsBeforeUnload()) {
        event.preventDefault();
        event.returnValue = "";
      }
    });
  }
  for (const kind of app.windows) {
    if (kind.initial) manager.open(kind.id);
  }
  // Development handle for inspecting the running page.
  window.bern = { host, manager, link, controls: controlEntries };
  if (app.mode !== "ui" && host.exports.bern_app_control) {
    const wasm = new URL(app.wasm, location.href);
    const url = new URL('control.js', wasm);
    url.search = wasm.search;
    const { connectControl } = await import(url.href);
    connectControl(host);
  }
}

/// Dispatch an engine command for a control in `ctx`'s window.
export function dispatch(ctx, command, encode, completion) {
  host.dispatch(command, encode, ctx?.win ?? null, completion);
}

export function svgCached(key) {
  if (!host.exports?.bern_svg_cached) return false;
  const keyBytes = textEncoder().encode(key);
  return host.withBytes(keyBytes, (kPtr, kLen) => host.exports.bern_svg_cached(kPtr, kLen) !== 0);
}

export function svgOpen(key, dataBytes) {
  if (!host.exports?.bern_svg_open) return 0;
  const keyBytes = textEncoder().encode(key);
  return host.withBytes(keyBytes, (kPtr, kLen) => {
    if (!dataBytes || dataBytes.length === 0) {
      return host.exports.bern_svg_open(kPtr, kLen, 0, 0);
    }
    return host.withBytes(dataBytes, (dPtr, dLen) => host.exports.bern_svg_open(kPtr, kLen, dPtr, dLen));
  });
}

export function svgFree(player) {
  if (player && host.exports?.bern_svg_free) host.exports.bern_svg_free(player);
}

export function svgConfigure(player, playing, speed, restart, fit, interactive, dark, reducedMotion, textRgba) {
  if (!player || !host.exports?.bern_svg_configure) return 0;
  return host.exports.bern_svg_configure(
    player, playing ? 1 : 0, speed, restart, fit, interactive ? 1 : 0, dark ? 1 : 0, reducedMotion ? 1 : 0, textRgba >>> 0,
  );
}

export function svgPointer(player, kind, x, y) {
  if (!player || !host.exports?.bern_svg_pointer) return 0;
  return host.exports.bern_svg_pointer(player, kind, x, y);
}

export function svgRender(player, nowSecs, widthPx, heightPx) {
  if (!player || !host.exports?.bern_svg_render) return { status: 0, pixels: null };
  const status = host.exports.bern_svg_render(player, nowSecs, widthPx, heightPx, 2);
  let pixels = null;
  if ((status & 1) !== 0) {
    const ptr = host.exports.bern_svg_pixels_ptr(player);
    const len = host.exports.bern_svg_pixels_len(player);
    if (ptr && len === widthPx * heightPx * 4) {
      // Zero-copy view into WASM linear memory; callers consume synchronously.
      pixels = new Uint8ClampedArray(host.exports.memory.buffer, ptr, len);
    }
  }
  return { status, pixels };
}


export function ScaleBox(p, ctx, { width, height }, children) {
  const host = el("div", { class: "bern-scale-box bern-fill-width bern-fill-height" });
  const scene = el("div", { class: "bern-scale-scene" });
  host.append(scene); p.append(host);
  const size = cell({ width: 0, height: 0 });
  const observer = new ResizeObserver(([entry]) => size.set(entry.contentRect));
  observer.observe(host); onCleanup(() => observer.disconnect());
  // The scene's size and the room around it on each side, in scene
  // points, for the layers that bleed into it.
  const room = cell({ width: 0, height: 0, x: 0, y: 0 });
  effect(() => {
    const w = Math.max(1, Number(readValue(width))), h = Math.max(1, Number(readValue(height)));
    const available = size.get(), scale = Math.min(available.width / w, available.height / h);
    Object.assign(scene.style, { width: `${w}px`, height: `${h}px`, transform: `scale(${scale})`, left: `${(available.width-w*scale)/2}px`, top: `${(available.height-h*scale)/2}px` });
    const fit = scale > 0 && Number.isFinite(scale);
    room.set({
      width: w, height: h,
      x: fit ? Math.max(0, (available.width / scale - w) / 2) : 0,
      y: fit ? Math.max(0, (available.height / scale - h) / 2) : 0,
    });
  });
  children(scene, { ...ctx, scene: room });
}
export function Positioned(p, ctx, props, children) {
  const node = el("div", { class: "bern-positioned bern-sized-width bern-sized-height" });
  // The scene the layer is placed in; layers inside it are placed in the
  // layer's own space, which has no room around it to bleed into.
  node.bernScene = ctx.scene;
  p.append(node); children(node, { ...ctx, scene: undefined });
}

export function Marquee(p, ctx, { duration, phase = 0, paused, opacity, mode = "ticker", align = "leading", resetKey }, children) {
  if (mode === "overflow") {
    const host = el("div", { class: "bern-marquee bern-marquee-overflow bern-fill-width" });
    const line = el("div", { class: "bern-marquee-line" });
    host.append(line); p.append(host); children(line, ctx);
    let elapsed = 0;
    let raf = null;
    let lastTs = null;
    let hasResetKey = false;
    let prevResetKey = undefined;
    let viewportWidth = 0;
    let contentWidth = 0;
    let currentDuration = 12;
    let currentPaused = false;
    let currentReduced = false;
    let disposed = false;

    const stop = () => {
      if (raf !== null) {
        cancelAnimationFrame(raf);
        raf = null;
      }
      lastTs = null;
    };

    const computeX = () => {
      const ov = contentWidth - viewportWidth;
      if (ov <= 1 || viewportWidth <= 1) {
        const slack = Math.max(0, viewportWidth - contentWidth);
        if (align === "center") return slack * 0.5;
        if (align === "trailing") return slack;
        return 0;
      }
      if (currentReduced) return 0;
      const d = Math.max(1, currentDuration);
      const hold = Math.min(1.2, Math.max(0.45, d * 0.16));
      const budget = Math.max(0.6, d - 2 * hold);
      const travel = Math.max(0.5, Math.min(budget, ov / 28));
      const cycle = 2 * hold + 2 * travel;
      let pos = elapsed % cycle;
      if (pos < 0) pos += cycle;
      let u;
      if (pos < hold) u = 0;
      else if (pos < hold + travel) u = (pos - hold) / travel;
      else if (pos < 2 * hold + travel) u = 1;
      else u = 1 - (pos - 2 * hold - travel) / travel;
      const eased = u * u * (3 - 2 * u);
      return -ov * eased;
    };

    const apply = () => {
      line.style.transform = `translateX(${computeX()}px)`;
    };

    const tick = (ts) => {
      if (disposed) {
        stop();
        return;
      }
      const ov = contentWidth - viewportWidth;
      if (ov <= 1 || viewportWidth <= 1 || currentPaused || currentReduced) {
        stop();
        apply();
        return;
      }
      if (lastTs !== null) {
        const dt = Math.min(0.1, Math.max(0, (ts - lastTs) / 1000));
        elapsed += dt;
      }
      lastTs = ts;
      apply();
      raf = requestAnimationFrame(tick);
    };

    const sync = () => {
      if (disposed) return;
      const ov = contentWidth - viewportWidth;
      if (ov <= 1 || viewportWidth <= 1) {
        elapsed = 0;
        stop();
        apply();
        return;
      }
      apply();
      if (!currentPaused && !currentReduced) {
        if (raf === null) {
          lastTs = null;
          raf = requestAnimationFrame(tick);
        }
      } else {
        stop();
      }
    };

    const measure = () => {
      viewportWidth = host.clientWidth || host.getBoundingClientRect().width;
      contentWidth = line.scrollWidth || line.getBoundingClientRect().width;
      sync();
    };

    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        if (entry.target === host) viewportWidth = entry.contentRect.width;
        else if (entry.target === line) contentWidth = entry.contentRect.width;
      }
      sync();
    });
    observer.observe(host);
    observer.observe(line);

    const reducedQuery = typeof matchMedia === "function"
      ? matchMedia("(prefers-reduced-motion: reduce)")
      : null;
    const onReducedChange = () => {
      currentReduced = Boolean(hooks.reduced?.()) || Boolean(reducedQuery?.matches);
      sync();
    };
    reducedQuery?.addEventListener?.("change", onReducedChange);

    onCleanup(() => {
      disposed = true;
      stop();
      observer.disconnect();
      reducedQuery?.removeEventListener?.("change", onReducedChange);
    });

    effect(() => {
      const rawDuration = Number(readValue(duration));
      currentDuration = Number.isFinite(rawDuration) ? Math.max(1, rawDuration) : 12;
      currentPaused = Boolean(readValue(paused));
      currentReduced = Boolean(hooks.reduced?.()) || Boolean(reducedQuery?.matches);
      line.style.opacity = opacity === undefined ? 1 : Math.min(1, Math.max(0, Number(readValue(opacity))));
      const nextResetKey = resetKey === undefined ? undefined : readValue(resetKey);
      if (hasResetKey && nextResetKey !== prevResetKey) {
        elapsed = 0;
        lastTs = null;
      }
      hasResetKey = true;
      prevResetKey = nextResetKey;
      sync();
    });
    measure();
    return;
  }
  const host = el("div", { class: "bern-marquee bern-fill-width bern-fill-height" });
  const line = el("div", { class: "bern-marquee-line" });
  host.append(line); p.append(host); children(line, ctx);
  const observer = new ResizeObserver(([e]) => host.style.setProperty("--marquee-width", `${e.contentRect.width}px`));
  observer.observe(host); onCleanup(() => observer.disconnect());
  let hasTickerKey = false;
  let prevTickerKey;
  effect(() => {
    const seconds = Math.max(1, Number(readValue(duration)) || 12);
    line.style.animationDuration = `${seconds}s`;
    line.style.animationDelay = `${-seconds * phase}s`;
    line.style.animationPlayState = readValue(paused) ? "paused" : "running";
    line.classList.toggle("bern-marquee-reduced", hooks.reduced?.() ?? false);
    line.style.opacity = opacity === undefined ? 1 : Math.min(1, Math.max(0, Number(readValue(opacity))));
    const nextKey = resetKey === undefined ? undefined : readValue(resetKey);
    if (hasTickerKey && nextKey !== prevTickerKey) {
      line.style.animationName = "none";
      void line.offsetWidth;
      line.style.animationName = "";
    }
    hasTickerKey = true;
    prevTickerKey = nextKey;
  });
}

let tooltipsEnabledValue = true;
const tooltipRefreshCallbacks = new Set();
const gatedTitles = new WeakMap();

export function tooltipsEnabled() {
  return tooltipsEnabledValue;
}

export function setTooltipsEnabled(enabled) {
  const next = !!enabled;
  if (next === tooltipsEnabledValue) return;
  tooltipsEnabledValue = next;
  for (const callback of tooltipRefreshCallbacks) {
    try { callback(next); } catch {}
  }
}

function registerGatedTitle(node) {
  if (!node) return null;
  let entry = gatedTitles.get(node);
  if (!entry) {
    entry = {
      text: "",
      apply: () => {
        if (node.dataset?.bernTooltipCustom === "1") {
          if ("title" in node) node.title = "";
          node.removeAttribute?.("title");
          return;
        }
        if (entry.text && tooltipsEnabledValue) {
          node.setAttribute?.("title", entry.text);
          if (node.title !== entry.text) node.title = entry.text;
        } else {
          if ("title" in node) node.title = "";
          node.removeAttribute?.("title");
        }
      },
    };
    gatedTitles.set(node, entry);
    tooltipRefreshCallbacks.add(entry.apply);
    onCleanup(() => {
      if (gatedTitles.get(node) === entry) {
        tooltipRefreshCallbacks.delete(entry.apply);
        gatedTitles.delete(node);
      }
    });
  }
  return entry;
}

export function setGatedTitle(node, text) {
  const entry = registerGatedTitle(node);
  if (!entry) return;
  const normalized = (text === null || text === undefined || text === false || text === true)
    ? ""
    : String(text);
  const currentTitle = node.getAttribute?.("title") ?? node.title ?? "";
  const expectedTitle = (node.dataset?.bernTooltipCustom === "1" || !tooltipsEnabledValue)
    ? ""
    : normalized;
  if (entry.text === normalized && currentTitle === expectedTitle && (node.title ?? "") === expectedTitle) {
    return;
  }
  entry.text = normalized;
  entry.apply();
}

globalThis.__bernTooltipsEnabled = tooltipsEnabled;
globalThis.__bernSetTooltipsEnabled = setTooltipsEnabled;
globalThis.__bernTooltipListeners = tooltipRefreshCallbacks;

export function Tooltip(p, ctx, { content, keys, placement, detail, detailDelay }, children) {
  const before = p.childNodes.length;
  children(p, ctx);
  if (!content) return;
  const targets = [];
  for (let i = before; i < p.childNodes.length; i++) {
    const child = p.childNodes[i];
    if (child && child.nodeType === 1) targets.push(child);
  }
  if (!targets.length) return;
  const progressive = detail !== undefined;
  const custom = keys !== undefined || placement !== undefined || progressive;
  if (!custom) {
    for (const node of targets) registerGatedTitle(node);
    effect(() => {
      const text = readValue(content) ?? "";
      for (const node of targets) {
        setGatedTitle(node, text);
        node.dataset.bernTooltip = text;
      }
    });
    return;
  }
  const tipId = `bern-tooltip-${++fieldSequence}`;
  const labelSpan = el("span");
  const kbdEl = el("kbd", { class: "bern-tooltip-kbd" });
  const detailEl = progressive ? el("div", { class: "bern-tooltip-detail" }) : null;
  if (detailEl) detailEl.hidden = true;
  const tip = progressive
    ? el(
        "div",
        { class: "bern-tooltip bern-tooltip-progressive", id: tipId, role: "tooltip", popover: "manual" },
        el("div", { class: "bern-tooltip-header" }, labelSpan, kbdEl),
        detailEl,
      )
    : el("div", { class: "bern-tooltip", id: tipId, role: "tooltip", popover: "manual" }, labelSpan, kbdEl);
  let anchor = null;
  let open = false;
  let expanded = false;
  let hasDetailText = false;
  let expandTimer = null;
  const delayMs = Math.max(0, Number(detailDelay ?? 500));
  const clearExpandTimer = () => {
    if (expandTimer !== null) {
      clearTimeout(expandTimer);
      expandTimer = null;
    }
  };
  const position = () => {
    if (!anchor?.getBoundingClientRect) return;
    const rect = anchor.getBoundingClientRect();
    tip.style.left = "0px";
    tip.style.top = "0px";
    const tipRect = tip.getBoundingClientRect?.() ?? { width: 0, height: 28 };
    const viewportW = globalThis.innerWidth ?? 1024;
    const viewportH = globalThis.innerHeight ?? 768;
    const cx = Math.max(8, Math.min(rect.left + rect.width / 2 - tipRect.width / 2, viewportW - tipRect.width - 8));
    const below = viewportH - rect.bottom - 8;
    const above = rect.top - 8;
    const preferBelow = placement === "below";
    const placeAbove = preferBelow ? (below < tipRect.height + 6 && above > below) : (above >= tipRect.height + 6 || above >= below);
    const rawTop = placeAbove ? rect.top - tipRect.height - 6 : rect.bottom + 6;
    const clampedTop = Math.max(6, Math.min(rawTop, Math.max(6, viewportH - tipRect.height - 6)));
    tip.style.left = `${cx}px`;
    tip.style.top = `${clampedTop}px`;
  };
  const show = (node) => {
    if (!tooltipsEnabledValue) return;
    anchor = node;
    clearExpandTimer();
    expanded = progressive && hasDetailText && delayMs === 0;
    if (detailEl) detailEl.hidden = !expanded;
    if (!tip.isConnected && document.body?.append) document.body.append(tip);
    if (!open && tip.showPopover) {
      try { tip.showPopover(); } catch {}
    }
    open = true;
    position();
    if (progressive && hasDetailText && delayMs > 0) {
      expandTimer = setTimeout(() => {
        expandTimer = null;
        if (!open || !hasDetailText) return;
        expanded = true;
        if (detailEl) detailEl.hidden = false;
        position();
      }, delayMs);
    }
  };
  const hide = () => {
    clearExpandTimer();
    expanded = false;
    if (detailEl) detailEl.hidden = true;
    if (!open) return;
    open = false;
    if (tip.hidePopover) {
      try { tip.hidePopover(); } catch {}
    }
  };
  effect(() => {
    const text = readValue(content) ?? "";
    const formatted = keys === undefined ? "" : shortcutText(readValue(keys) ?? "");
    const extra = progressive ? String(readValue(detail) ?? "").trim() : "";
    hasDetailText = extra.length > 0;
    labelSpan.textContent = text;
    kbdEl.textContent = formatted;
    kbdEl.hidden = !formatted;
    if (detailEl) {
      detailEl.textContent = extra;
      detailEl.hidden = !(expanded && hasDetailText);
    }
    for (const node of targets) {
      node.dataset.bernTooltipCustom = "1";
      if ("title" in node) node.title = "";
      node.removeAttribute?.("title");
      node.dataset.bernTooltip = text;
      node.dataset.bernTooltipKeys = formatted;
      node.dataset.bernTooltipPlacement = placement ?? "above";
      if (progressive) node.dataset.bernTooltipDetail = extra;
      node.setAttribute?.("aria-describedby", tipId);
    }
    if (open) position();
  });
  const onTooltipToggle = (enabled) => { if (!enabled) hide(); };
  tooltipRefreshCallbacks.add(onTooltipToggle);
  for (const node of targets) {
    node.addEventListener("pointerenter", () => show(node));
    node.addEventListener("focusin", () => show(node));
    node.addEventListener("pointerleave", hide);
    node.addEventListener("focusout", hide);
    node.addEventListener("pointerdown", hide);
  }
  onCleanup(() => {
    tooltipRefreshCallbacks.delete(onTooltipToggle);
    hide();
    tip.remove?.();
  });
}

export function Banner(p, ctx, { id, severity = "info", title, content, icon: iconName, dismissLabel }, dismiss, actions) {
  const defaultIcon = severity === "success" ? "checkmark.circle"
    : severity === "warning" ? "exclamationmark.triangle"
    : severity === "error" ? "xmark.circle.fill"
    : "info.circle";
  const node = el("div", {
    class: `bern-banner bern-banner-${severity} bern-fill-width`,
    role: severity === "error" || severity === "warning" ? "alert" : "status",
  });
  const glyph = icon(iconName ?? defaultIcon, 18);
  glyph.classList.add("bern-banner-icon");
  const body = el("div", { class: "bern-banner-body" });
  if (title) {
    const titleEl = el("div", { class: "bern-banner-title" });
    bindText(titleEl, title);
    body.append(titleEl);
  }
  if (content) {
    const textEl = el("div", { class: "bern-banner-content" });
    bindText(textEl, content);
    body.append(textEl);
  }
  node.append(glyph, body);
  if (actions) {
    const actRow = el("div", { class: "bern-banner-actions" });
    actions(actRow, ctx);
    node.append(actRow);
  }
  if (dismiss) {
    const close = el("button", { class: "bern-banner-close", type: "button" }, icon("xmark", 14));
    const closeLabel = dismissLabel ?? content;
    bindAttr(close, "aria-label", closeLabel ?? (() => "Dismiss"));
    bindAttr(close, "title", closeLabel ?? (() => "Dismiss"));
    close.addEventListener("click", () => dismiss());
    node.append(close);
    if (id) {
      mark(close, ctx, id);
      control(ctx, {
        target: () => target(ctx, id),
        role: "button",
        label: closeLabel ?? (() => "Dismiss"),
        actions: { activate: () => dismiss() },
      });
    }
  }
  p.append(node);
}

export function Disclosure(p, ctx, { id, label, icon: iconName, field, onToggle }, children) {
  const local = cell(false);
  const read = () => (field ? !!field.get() : !!local.get());
  const peek = () => (field ? !!field.peek() : !!local.peek());
  const write = (next) => {
    const boolNext = !!next;
    if (field) {
      if (!!field.peek() !== boolNext) field.set(boolNext);
    } else if (!!local.peek() !== boolNext) {
      local.set(boolNext);
      if (onToggle) onToggle();
    }
  };
  const details = el("details", { class: "bern-disclosure bern-fill-width" });
  const summary = el("summary", { class: "bern-disclosure-summary" });
  if (iconName) summary.append(icon(iconName, 16));
  const titleEl = el("span", { class: "bern-disclosure-label" });
  bindText(titleEl, label);
  summary.append(titleEl);
  const body = el("div", { class: "bern-disclosure-body" });
  children(body, ctx);
  details.append(summary, body);
  let syncing = false;
  effect(() => {
    const open = read();
    if (details.open !== open) {
      syncing = true;
      details.open = open;
      syncing = false;
    }
  });
  details.addEventListener("toggle", () => {
    if (!syncing) write(details.open);
  });
  mark(summary, ctx, id);
  control(ctx, {
    target: () => target(ctx, id),
    role: "disclosure",
    label,
    actions: {
      activate: () => write(!peek()),
      setBool: (on) => write(on),
      value: () => (peek() ? "true" : "false"),
    },
  });
  p.append(details);
}

export function NumberInput(p, ctx, { id, label, field, min, max, step = 1, precision = 0, enabled, labelHidden }, commit) {
  if (!field) return;
  const prec = Math.max(0, Math.min(6, Number(precision) || 0));
  const factor = Math.pow(10, prec);
  const clampRound = (raw) => {
    let v = Number(raw);
    if (!Number.isFinite(v)) return Number(field.peek()) || 0;
    if (min !== undefined) v = Math.max(v, min);
    if (max !== undefined) v = Math.min(v, max);
    return Math.round(v * factor) / factor;
  };
  const fmt = (v) => (prec === 0 ? String(Math.round(v)) : v.toFixed(prec));
  const apply = (raw) => {
    const next = clampRound(raw);
    field.set(next);
    if (commit) commit();
  };
  const group = el("div", { class: "bern-number-group" });
  const dec = el("button", { class: "bern-number-step", type: "button", "aria-label": "Decrease" }, icon("minus", 14));
  const input = el("input", {
    class: "bern-input bern-number-input",
    type: "number",
    step: String(step),
  });
  if (min !== undefined) input.min = String(min);
  if (max !== undefined) input.max = String(max);
  const inc = el("button", { class: "bern-number-step", type: "button", "aria-label": "Increase" }, icon("plus", 14));
  group.append(dec, input, inc);
  effect(() => {
    const val = Number(field.get()) || 0;
    if (document.activeElement !== input) input.value = fmt(val);
    const isEn = enabled ? !!enabled() : true;
    input.disabled = !isEn;
    dec.disabled = !isEn || (min !== undefined && val <= min);
    inc.disabled = !isEn || (max !== undefined && val >= max);
  });
  const commitInput = () => {
    const parsed = Number(input.value.trim());
    if (Number.isFinite(parsed)) {
      apply(parsed);
      input.value = fmt(clampRound(parsed));
    } else {
      input.value = fmt(Number(field.peek()) || 0);
    }
  };
  input.addEventListener("change", commitInput);
  input.addEventListener("blur", commitInput);
  dec.addEventListener("click", () => apply((Number(field.peek()) || 0) - step));
  inc.addEventListener("click", () => apply((Number(field.peek()) || 0) + step));
  mark(input, ctx, id);
  control(ctx, {
    target: () => target(ctx, id),
    role: "number_input",
    label,
    enabled: enabled ? () => !!enabled() : undefined,
    actions: {
      edit: (text) => {
        const parsed = Number(String(text).trim());
        if (Number.isFinite(parsed)) apply(parsed);
      },
      setNumber: (v) => { if (Number.isFinite(v)) apply(v); },
      value: () => String(Number(field.peek()) || 0),
    },
  });
  if (ctx.inToolbar || labelHidden) {
    bindAttr(input, "aria-label", label);
    p.append(group);
  } else {
    p.append(labelled(group, label, false, input));
  }
}

export function Alert(p, ctx, { title, message, actions = [], onDismiss }) {
  const dialog = el("dialog", { class: "bern-alert", role: "alertdialog", tabindex: "-1" });
  const heading = el("h2", { class: "bern-alert-title" });
  bindText(heading, title);
  dialog.append(heading);
  if (message) {
    const msg = el("p", { class: "bern-alert-message" });
    bindText(msg, message);
    dialog.append(msg);
  }
  const footer = el("div", { class: "bern-alert-actions" });
  let didAct = false;
  const cancelAct = actions.find((a) => a.role === "cancel");
  for (const act of actions) {
    const cls = act.role === "destructive"
      ? "bern-button bern-button-destructive"
      : act.role === "cancel"
        ? "bern-button"
        : "bern-button bern-button-prominent";
    const btn = el("button", { class: cls, type: "button" });
    bindText(btn, act.label);
    if (act.enabled) effect(() => { btn.disabled = !act.enabled(); });
    const trigger = () => {
      didAct = true;
      if (typeof dialog.close === "function") dialog.close();
      if (act.action) act.action();
    };
    btn.addEventListener("click", trigger);
    mark(btn, ctx, act.id);
    control(ctx, {
      target: () => target(ctx, act.id),
      role: "button",
      label: act.label,
      enabled: act.enabled ? () => !!act.enabled() : undefined,
      actions: { activate: trigger },
    });
    footer.append(btn);
  }
  dialog.append(footer);
  const handleDismiss = () => {
    if (didAct) return;
    didAct = true;
    if (onDismiss) onDismiss();
    else if (cancelAct && (!cancelAct.enabled || cancelAct.enabled()) && cancelAct.action) cancelAct.action();
  };
  dialog.addEventListener("cancel", (event) => {
    event.preventDefault();
    handleDismiss();
  });
  p.append(dialog);
  let disposed = false;
  const returnFocus = document.activeElement;
  const frame = requestAnimationFrame(() => {
    if (disposed || !dialog.isConnected) return;
    if (typeof dialog.showModal === "function") dialog.showModal();
    (focusables(dialog)[0] ?? dialog).focus();
  });
  onCleanup(() => {
    disposed = true;
    cancelAnimationFrame(frame);
    if (typeof dialog.close === "function") dialog.close();
    if (returnFocus?.isConnected) returnFocus.focus();
  });
}

function normalizeYmd(rec) {
  const rawY = Number(rec?.year ?? 2026);
  const rawM = Number(rec?.month ?? 1);
  const rawD = Number(rec?.day ?? 1);
  const y = Number.isFinite(rawY) && rawY >= 1 && rawY <= 9999 ? Math.trunc(rawY) : 2026;
  const m = Number.isFinite(rawM) ? Math.min(12, Math.max(1, Math.trunc(rawM))) : 1;
  const d = Number.isFinite(rawD) ? Math.min(31, Math.max(1, Math.trunc(rawD))) : 1;
  return { y, m, d };
}

function formatIsoDate(rec) {
  const { y, m, d } = normalizeYmd(rec);
  return `${String(y).padStart(4, "0")}-${String(m).padStart(2, "0")}-${String(d).padStart(2, "0")}`;
}

function parseIsoDate(raw) {
  const m = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(String(raw ?? "").trim());
  if (!m) return null;
  const y = Number(m[1]);
  const mo = Number(m[2]);
  const d = Number(m[3]);
  if (y < 1 || y > 9999 || mo < 1 || mo > 12 || d < 1 || d > 31) return null;
  const dt = new Date(Date.UTC(y, mo - 1, d));
  if (Number.isNaN(dt.getTime())) return null;
  return { y: dt.getUTCFullYear(), m: dt.getUTCMonth() + 1, d: dt.getUTCDate() };
}

function cmpYmd(a, b) {
  if (a.y !== b.y) return a.y - b.y;
  if (a.m !== b.m) return a.m - b.m;
  return a.d - b.d;
}

export function DatePicker(p, ctx, { id, label, field, min, max, enabled, labelHidden }, commit) {
  const input = el("input", { class: "bern-input bern-date-input", type: "date" });
  const clamp = (ymd) => {
    let cur = ymd;
    if (min) {
      const lo = normalizeYmd(min());
      if (cmpYmd(cur, lo) < 0) cur = lo;
    }
    if (max) {
      const hi = normalizeYmd(max());
      if (cmpYmd(cur, hi) > 0) cur = hi;
    }
    return cur;
  };
  const applyIso = (raw) => {
    const parsed = parseIsoDate(raw);
    if (!parsed) return;
    const clamped = clamp(parsed);
    const rec = { year: BigInt(clamped.y), month: BigInt(clamped.m), day: BigInt(clamped.d) };
    if (formatIsoDate(field.peek()) !== formatIsoDate(rec)) {
      field.set(rec);
      if (commit) commit();
    }
    input.value = formatIsoDate(rec);
  };
  effect(() => {
    input.value = formatIsoDate(field.get());
  });
  if (min) effect(() => { input.min = formatIsoDate(min()); });
  if (max) effect(() => { input.max = formatIsoDate(max()); });
  if (enabled) effect(() => { input.disabled = !enabled(); });
  input.addEventListener("change", () => applyIso(input.value));
  mark(input, ctx, id);
  control(ctx, {
    target: () => target(ctx, id),
    role: "date_picker",
    label,
    enabled: enabled ? () => !!enabled() : undefined,
    actions: {
      edit: (text) => applyIso(text),
      value: () => formatIsoDate(field.peek()),
    },
  });
  if (labelHidden) {
    bindAttr(input, "aria-label", label);
    p.append(input);
  } else {
    p.append(labelled(input, label, false, input));
  }
}

function clampTimeMinutes(raw, lo, hi, st) {
  if (!Number.isFinite(raw)) return lo;
  const step = Math.max(1, Math.round(st));
  const clamped = Math.min(hi, Math.max(lo, raw));
  const snapped = lo + Math.round((clamped - lo) / step) * step;
  return Math.min(hi, Math.max(lo, Math.round(snapped)));
}

function formatTimeMinutes(mins) {
  const total = Number.isFinite(Number(mins)) ? Math.min(1439, Math.max(0, Math.round(Number(mins)))) : 0;
  return `${String(Math.floor(total / 60)).padStart(2, "0")}:${String(total % 60).padStart(2, "0")}`;
}

function parseTimeMinutes(raw) {
  const trimmed = String(raw ?? "").trim();
  const match = /^(\d{1,2}):(\d{2})$/.exec(trimmed);
  if (match) {
    const h = Number(match[1]);
    const m = Number(match[2]);
    if (h >= 0 && h <= 23 && m >= 0 && m <= 59) return h * 60 + m;
  }
  const n = Number(trimmed);
  return trimmed !== "" && Number.isFinite(n) ? n : null;
}

export function TimePicker(p, ctx, { id, label, field, min = 0, max = 1439, step = 1, enabled, labelHidden }, commit) {
  const lo = Math.min(1439, Math.max(0, Number(min)));
  const hi = Math.min(1439, Math.max(lo, Number(max)));
  const st = Math.min(60, Math.max(1, Math.round(Number(step))));
  const input = el("input", {
    class: "bern-input bern-time-input",
    type: "time",
    min: formatTimeMinutes(lo),
    max: formatTimeMinutes(hi),
    step: String(st * 60),
  });
  const applyMinutes = (raw) => {
    const parsed = typeof raw === "number" ? raw : parseTimeMinutes(raw);
    if (parsed === null || !Number.isFinite(parsed)) return;
    const next = clampTimeMinutes(parsed, lo, hi, st);
    if (Math.abs(Number(field.peek()) - next) > 1e-6) {
      field.set(next);
      if (commit) commit();
    }
    input.value = formatTimeMinutes(next);
  };
  effect(() => {
    input.value = formatTimeMinutes(clampTimeMinutes(Number(field.get()), lo, hi, st));
  });
  if (enabled) effect(() => { input.disabled = !enabled(); });
  input.addEventListener("change", () => applyMinutes(input.value));
  mark(input, ctx, id);
  control(ctx, {
    target: () => target(ctx, id),
    role: "time_picker",
    label,
    enabled: enabled ? () => !!enabled() : undefined,
    actions: {
      edit: (text) => applyMinutes(text),
      setNumber: (v) => applyMinutes(Number(v)),
      value: () => formatTimeMinutes(Number(field.peek())),
    },
  });
  if (labelHidden) {
    bindAttr(input, "aria-label", label);
    p.append(input);
  } else {
    p.append(labelled(input, label, false, input));
  }
}

export function EmptyState(p, ctx, { title, message, icon: iconName }, actions) {
  const section = el("section", { class: "bern-empty-state", role: "status" });
  if (iconName) {
    const holder = el("span", { class: "bern-empty-state-icon", "aria-hidden": "true" }, icon(iconName));
    section.append(holder);
  }
  const heading = el("h3", { class: "bern-empty-state-title" });
  bindText(heading, title);
  section.append(heading);
  if (message) {
    const msg = el("p", { class: "bern-empty-state-message" });
    bindText(msg, message);
    section.append(msg);
  }
  if (actions) {
    const row = el("div", { class: "bern-empty-state-actions" });
    actions(row, ctx);
    if (row.childNodes.length) section.append(row);
  }
  p.append(section);
}

export function Badge(p, ctx, { content, tone = "neutral", icon: iconName }) {
  const pill = el("span", { class: `bern-badge bern-badge-${tone}` });
  if (iconName) pill.append(icon(iconName));
  const text = el("span");
  bindText(text, content);
  pill.append(text);
  p.append(pill);
}

function avatarInitials(raw) {
  const trimmed = String(raw ?? "").trim();
  if (!trimmed) return "?";
  const words = trimmed.split(/\s+/).filter(Boolean);
  if (words.length >= 2) return `${[...words[0]][0]}${[...words[1]][0]}`.toUpperCase();
  const chars = [...trimmed];
  if (chars.length >= 2 && chars[0].charCodeAt(0) < 128 && chars[1].charCodeAt(0) < 128) {
    return `${chars[0]}${chars[1]}`.toUpperCase();
  }
  return chars[0].toUpperCase();
}

export function Avatar(p, ctx, { label, source, url, size = 40, shape = "circle" }) {
  const palette = ["#3b82f6", "#10b981", "#f59e0b", "#8b5cf6", "#ec4899", "#14b8a6"];
  const root = el("span", {
    class: `bern-avatar${shape === "rounded" ? " bern-avatar-rounded" : ""}`,
    role: "img",
  });
  const text = el("span", { "aria-hidden": "true" });
  root.append(text);
  let img = null;
  if (source || url) {
    img = el("img", { class: "bern-avatar-img", alt: "" });
    img.addEventListener("error", () => { img.hidden = true; });
    img.addEventListener("load", () => { img.hidden = false; });
    root.append(img);
  }
  effect(() => {
    const s = Math.max(8, Number(readValue(size) ?? 40));
    root.style.width = `${s}px`;
    root.style.height = `${s}px`;
    root.style.fontSize = `${Math.max(10, Math.round(s * 0.38))}px`;
  });
  effect(() => {
    const lbl = String(readValue(label) ?? "");
    root.setAttribute("aria-label", lbl);
    text.textContent = avatarInitials(lbl);
    let h = 2166136261;
    for (let i = 0; i < lbl.length; i += 1) {
      h ^= lbl.charCodeAt(i);
      h = Math.imul(h, 16777619);
    }
    const color = palette[Math.abs(h) % palette.length];
    root.style.background = `color-mix(in srgb, ${color} 22%, transparent)`;
    root.style.color = color;
  });
  if (img) {
    if (source) {
      img.src = `resources/${source.split("/").map(encodeURIComponent).join("/")}`;
    } else if (url) {
      effect(() => {
        const src = url();
        if (src) {
          img.hidden = false;
          img.src = src;
        } else {
          img.hidden = true;
          img.removeAttribute("src");
        }
      });
    }
  }
  p.append(root);
}

export function TreeView(p, ctx, { id, label, items, key, parent, selection, expanded }, row, action) {
  const root = el("div", { class: "bern-tree bern-fill-width", role: "tree", tabindex: "0" });
  bindAttr(root, "aria-label", label);
  const localSelection = cell(null);
  const selectedField = selection ?? localSelection;
  const expandedField = expanded ?? cell([]);
  const keyText = (value) => String(value);
  const isExpanded = (k) => expandedField.get().some((other) => keyText(other) === keyText(k));
  const toggleExpanded = (k) => {
    const cur = expandedField.peek();
    const kt = keyText(k);
    if (cur.some((other) => keyText(other) === kt)) {
      expandedField.set(cur.filter((other) => keyText(other) !== kt));
    } else {
      expandedField.set([...cur, k]);
    }
  };
  let allItems = [];
  let visible = [];
  let rows = new Map();
  effect(() => {
    const list = items() ?? [];
    allItems = list;
    const byKey = new Map();
    for (const item of list) byKey.set(keyText(key(item)), item);
    const childrenOf = new Map();
    const roots = [];
    for (const item of list) {
      const pid = parent(item);
      if (pid === null || pid === undefined || !byKey.has(keyText(pid))) {
        roots.push(item);
      } else {
        const pk = keyText(pid);
        let bucket = childrenOf.get(pk);
        if (!bucket) { bucket = []; childrenOf.set(pk, bucket); }
        bucket.push(item);
      }
    }
    const expandedSet = new Set((expandedField.get() ?? []).map(keyText));
    const flat = [];
    const visited = new Set();
    const walk = (item, depth) => {
      const k = key(item);
      const kt = keyText(k);
      if (visited.has(kt)) return;
      visited.add(kt);
      const kids = childrenOf.get(kt) ?? [];
      const hasChildren = kids.length > 0;
      const open = hasChildren && expandedSet.has(kt);
      flat.push({ item, k, kt, depth, hasChildren, open });
      if (open) {
        for (const kid of kids) walk(kid, depth + 1);
      }
    };
    for (const r of roots) walk(r, 0);
    visible = flat;

    untrack(() => {
      const next = new Map();
      const frag = document.createDocumentFragment();
      for (const entry of flat) {
        let state = rows.get(entry.kt);
        if (state) {
          state.value.set(entry.item);
          rows.delete(entry.kt);
        } else {
          const value = cell(entry.item);
          const owner = new Scope(null);
          const rowEl = el("div", { class: "bern-tree-row", role: "treeitem", "aria-selected": "false" });
          const toggle = el("button", { class: "bern-tree-toggle", type: "button", tabindex: "-1" }, icon("chevron.right", 14));
          const spacer = el("span", { class: "bern-tree-spacer", "aria-hidden": "true" });
          const content = el("div", { class: "bern-tree-content" });
          const rowKey = () => keyText(key(value.peek()));
          const rowCtx = { ...ctx, key: rowKey, keys: [...(ctx.keys ?? []), rowKey] };
          within(owner, () => {
            row(content, rowCtx, () => value.get());
            effect(() => {
              const sel = selectedField.get();
              rowEl.setAttribute("aria-selected", sel !== null && sel !== undefined && keyText(sel) === keyText(key(value.get())) ? "true" : "false");
            });
          });
          toggle.addEventListener("click", (event) => {
            event.stopPropagation();
            toggleExpanded(key(value.peek()));
          });
          rowEl.addEventListener("click", () => {
            selectedField.set(key(value.peek()));
          });
          rowEl.addEventListener("dblclick", () => {
            selectedField.set(key(value.peek()));
            action?.();
          });
          rowEl.append(toggle, spacer, content);
          state = { value, owner, rowEl, toggle, spacer };
        }
        state.rowEl.setAttribute("aria-level", String(entry.depth + 1));
        state.rowEl.style.paddingInlineStart = `${8 + entry.depth * 18}px`;
        state.toggle.hidden = !entry.hasChildren;
        state.spacer.hidden = entry.hasChildren;
        if (entry.hasChildren) state.rowEl.setAttribute("aria-expanded", entry.open ? "true" : "false");
        else state.rowEl.removeAttribute("aria-expanded");
        next.set(entry.kt, state);
        frag.append(state.rowEl);
      }
      for (const stale of rows.values()) {
        stale.owner.dispose();
        stale.rowEl.remove();
      }
      root.replaceChildren(frag);
      rows = next;
    });
  });
  root.addEventListener("keydown", (event) => {
    if (!visible.length) return;
    const cur = selectedField.peek();
    const idx = cur == null ? -1 : visible.findIndex((e) => e.kt === keyText(cur));
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const next = Math.max(0, Math.min(visible.length - 1, idx + (event.key === "ArrowDown" ? 1 : -1)));
      selectedField.set(visible[next].k);
    } else if (event.key === "ArrowRight" && idx >= 0 && visible[idx].hasChildren && !isExpanded(visible[idx].k)) {
      event.preventDefault();
      toggleExpanded(visible[idx].k);
    } else if (event.key === "ArrowLeft" && idx >= 0 && visible[idx].hasChildren && isExpanded(visible[idx].k)) {
      event.preventDefault();
      toggleExpanded(visible[idx].k);
    } else if (event.key === "Enter" && idx >= 0) {
      event.preventDefault();
      action?.();
    }
  });
  onCleanup(() => {
    for (const state of rows.values()) state.owner.dispose();
  });
  mark(root, ctx, id);
  control(ctx, {
    target: () => target(ctx, id),
    role: "tree_view",
    label,
    actions: {
      activate: action,
      select: (text) => {
        const wanted = String(text).trim();
        const found = allItems.find((item) => keyText(key(item)) === wanted);
        if (!found) return false;
        selectedField.set(key(found));
        return true;
      },
      edit: (text) => {
        const wanted = String(text).trim();
        const found = allItems.find((item) => keyText(key(item)) === wanted);
        if (found) toggleExpanded(key(found));
      },
      value: () => {
        const cur = selectedField.peek();
        return cur === null || cur === undefined ? "" : keyText(cur);
      },
    },
  });
  p.append(root);
}

export function SplitPane(p, ctx, { id, axis = "horizontal", ratio, minFirst = 120, minSecond = 120 }, first, second) {
  const vertical = axis === "vertical";
  const ratioField = ratio ?? cell(0.5);
  const clampRatio = (raw, total) => {
    let r = Number(raw);
    if (!Number.isFinite(r)) r = 0.5;
    let lo = 0.05;
    let hi = 0.95;
    const minA = Math.max(0, Number(readValue(minFirst) ?? 120));
    const minB = Math.max(0, Number(readValue(minSecond) ?? 120));
    const minSum = minA + minB;
    if (total > 0) {
      if (total > minSum) {
        lo = Math.min(0.90, Math.max(lo, minA / total));
        hi = Math.max(lo, Math.min(hi, 1 - minB / total));
      } else if (minSum > 0) {
        const share = Math.min(0.95, Math.max(0.05, minA / minSum));
        lo = share;
        hi = share;
      }
    }
    return Math.min(hi, Math.max(lo, r));
  };
  const root = el("div", { class: `bern-split-pane bern-split-pane-${vertical ? "vertical" : "horizontal"} bern-fill-width bern-fill-height` });
  const paneA = el("div", { class: "bern-split-first" });
  const handle = el("div", {
    class: "bern-split-handle",
    role: "separator",
    tabindex: "0",
    "aria-orientation": vertical ? "horizontal" : "vertical",
    "aria-valuemin": "0",
    "aria-valuemax": "100",
  });
  const paneB = el("div", { class: "bern-split-second" });
  first(paneA, ctx);
  second(paneB, ctx);
  root.append(paneA, handle, paneB);

  const usableExtent = cell(0);
  if (typeof ResizeObserver !== "undefined" && typeof root.getClientRects === "function") {
    const observer = new ResizeObserver(() => {
      if (!root.getClientRects().length) return;
      const extent = vertical ? root.clientHeight : root.clientWidth;
      if (extent > 0) usableExtent.set(Math.max(1, extent - 8));
    });
    observer.observe(root);
    onCleanup(() => observer.disconnect());
  }

  effect(() => {
    const r = clampRatio(ratioField.get(), usableExtent.get());
    paneA.style.flex = `${r.toFixed(4)} 1 0%`;
    paneB.style.flex = `${(1 - r).toFixed(4)} 1 0%`;
    const minA = Math.max(0, Number(readValue(minFirst) ?? 120));
    const minB = Math.max(0, Number(readValue(minSecond) ?? 120));
    const minSum = minA + minB;
    const shareA = minSum > 0 ? minA / minSum : 0.5;
    const shareB = 1 - shareA;
    const boundA = minA > 0 ? `min(${minA}px, calc((100% - 8px) * ${shareA.toFixed(4)}))` : "0px";
    const boundB = minB > 0 ? `min(${minB}px, calc((100% - 8px) * ${shareB.toFixed(4)}))` : "0px";
    if (vertical) {
      paneA.style.minHeight = boundA;
      paneB.style.minHeight = boundB;
    } else {
      paneA.style.minWidth = boundA;
      paneB.style.minWidth = boundB;
    }
    handle.setAttribute("aria-valuenow", String(Math.round(r * 100)));
  });

  let dragging = false;
  const updateFromEvent = (event) => {
    const rect = root.getBoundingClientRect();
    const total = vertical ? rect.height : rect.width;
    if (total <= 0) return;
    const usable = Math.max(1, total - 8);
    const pos = (vertical ? event.clientY - rect.top : event.clientX - rect.left) - 4;
    ratioField.set(clampRatio(pos / usable, usable));
  };
  handle.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    dragging = true;
    handle.setPointerCapture?.(event.pointerId);
    event.preventDefault();
  });
  handle.addEventListener("pointermove", (event) => {
    if (!dragging) return;
    updateFromEvent(event);
  });
  const stopDrag = (event) => {
    if (!dragging) return;
    dragging = false;
    if (event?.pointerId != null && event.type !== "lostpointercapture") {
      try {
        handle.releasePointerCapture?.(event.pointerId);
      } catch {}
    }
  };
  handle.addEventListener("pointerup", stopDrag);
  handle.addEventListener("pointercancel", stopDrag);
  handle.addEventListener("lostpointercapture", stopDrag);
  handle.addEventListener("keydown", (event) => {
    const cur = clampRatio(ratioField.peek(), 0);
    if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      event.preventDefault();
      ratioField.set(clampRatio(cur - 0.05, 0));
    } else if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      event.preventDefault();
      ratioField.set(clampRatio(cur + 0.05, 0));
    }
  });

  if (id) {
    mark(handle, ctx, id);
    control(ctx, {
      target: () => target(ctx, id),
      role: "split_pane",
      label: () => id,
      actions: {
        setNumber: (v) => ratioField.set(clampRatio(Number(v), 0)),
        value: () => String(clampRatio(ratioField.peek(), 0)),
      },
    });
  }
  p.append(root);
}

export function Reorderable(p, ctx, { id, label, items, key, from, to, moveButtons = true }, row, onMove) {
  const root = el("div", { class: "bern-reorderable bern-fill-width", role: "list" });
  bindAttr(root, "aria-label", label);
  const keyText = (value) => String(value);
  let rows = new Map();
  let order = [];
  let dragFrom = null;

  const commitMove = (src, dst) => {
    if (!Number.isInteger(src) || !Number.isInteger(dst)) return;
    if (src < 0 || dst < 0 || src >= order.length || dst >= order.length || src === dst) return;
    batch(() => {
      from.set(BigInt(src));
      to.set(BigInt(dst));
    });
    onMove?.();
  };

  effect(() => {
    const list = items() ?? [];
    untrack(() => {
      const next = new Map();
      const frag = document.createDocumentFragment();
      order = [];
      for (let idx = 0; idx < list.length; idx += 1) {
        const item = list[idx];
        const kt = keyText(key(item));
        let state = rows.get(kt);
        if (state) {
          state.value.set(item);
          rows.delete(kt);
        } else {
          const value = cell(item);
          const owner = new Scope(null);
          const rowEl = el("div", { class: "bern-reorder-row", role: "listitem", draggable: "true" });
          const grip = el("span", { class: "bern-reorder-grip", "aria-hidden": "true" }, icon("chevron.up.chevron.down", 14));
          const content = el("div", { class: "bern-reorder-content" });
          const upBtn = moveButtons
            ? el("button", { class: "bern-reorder-btn", type: "button", "aria-label": "Move up" }, icon("chevron.up", 14))
            : null;
          const downBtn = moveButtons
            ? el("button", { class: "bern-reorder-btn", type: "button", "aria-label": "Move down" }, icon("chevron.down", 14))
            : null;
          const actions = moveButtons
            ? el("div", { class: "bern-reorder-actions" }, upBtn, downBtn)
            : null;
          const rowKey = () => keyText(key(value.peek()));
          const rowCtx = { ...ctx, key: rowKey, keys: [...(ctx.keys ?? []), rowKey] };
          within(owner, () => row(content, rowCtx, () => value.get()));
          state = { value, owner, rowEl, upBtn, downBtn, index: idx };
          upBtn?.addEventListener("click", () => commitMove(state.index, state.index - 1));
          downBtn?.addEventListener("click", () => commitMove(state.index, state.index + 1));
          rowEl.addEventListener("dragstart", (event) => {
            dragFrom = state.index;
            event.dataTransfer?.setData("text/plain", String(state.index));
          });
          rowEl.addEventListener("dragover", (event) => {
            event.preventDefault();
            rowEl.classList.add("bern-reorder-over");
          });
          rowEl.addEventListener("dragleave", () => rowEl.classList.remove("bern-reorder-over"));
          rowEl.addEventListener("drop", (event) => {
            event.preventDefault();
            rowEl.classList.remove("bern-reorder-over");
            if (dragFrom !== null) {
              const src = dragFrom;
              dragFrom = null;
              commitMove(src, state.index);
            }
          });
          rowEl.addEventListener("dragend", () => { dragFrom = null; });
          if (actions) {
            rowEl.append(grip, content, actions);
          } else {
            rowEl.append(grip, content);
          }
        }
        state.index = idx;
        if (state.upBtn) state.upBtn.disabled = idx === 0;
        if (state.downBtn) state.downBtn.disabled = idx === list.length - 1;
        next.set(kt, state);
        order.push(state);
        frag.append(state.rowEl);
      }
      for (const stale of rows.values()) {
        stale.owner.dispose();
        stale.rowEl.remove();
      }
      root.replaceChildren(frag);
      rows = next;
    });
  });

  onCleanup(() => {
    for (const state of rows.values()) state.owner.dispose();
  });
  mark(root, ctx, id);
  control(ctx, {
    target: () => target(ctx, id),
    role: "reorderable",
    label,
    actions: {
      edit: (text) => {
        const m = /^(\d+)\s*[:,\->]+\s*(\d+)$/.exec(String(text).trim());
        if (!m) return;
        commitMove(Number(m[1]), Number(m[2]));
      },
      value: () => String(order.length),
    },
  });
  p.append(root);
}

export function BottomSheet(p, ctx, { detents = "both", dragIndicator = true }, children, onDismiss) {
  const dialog = el("dialog", { class: `bern-bottom-sheet bern-bottom-sheet-${detents}`, tabindex: "-1" });
  if (dragIndicator !== false) {
    dialog.append(el("div", { class: "bern-bottom-sheet-handle", "aria-hidden": "true" }));
  }
  const content = el("div", { class: "bern-bottom-sheet-content" });
  children(content, { ...ctx, nestedTabs: true });
  dialog.append(content);
  let dismissed = false;
  const dismiss = () => {
    if (dismissed) return;
    dismissed = true;
    if (typeof dialog.close === "function") dialog.close();
    onDismiss?.();
  };
  dialog.addEventListener("cancel", (event) => {
    event.preventDefault();
    dismiss();
  });
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) dismiss();
  });
  p.append(dialog);
  let disposed = false;
  const returnFocus = document.activeElement;
  const frame = requestAnimationFrame(() => {
    if (disposed || !dialog.isConnected) return;
    if (typeof dialog.showModal === "function") dialog.showModal();
    (focusables(dialog)[0] ?? dialog).focus();
  });
  onCleanup(() => {
    disposed = true;
    cancelAnimationFrame(frame);
    if (typeof dialog.close === "function") dialog.close();
    if (returnFocus?.isConnected) returnFocus.focus();
  });
}

export function Refreshable(p, ctx, { id, refreshing }, children, onRefresh) {
  const root = el("div", { class: "bern-refreshable bern-fill-width" });
  const bar = el("div", { class: "bern-refreshable-bar", role: "status", "aria-live": "polite" });
  const spin = el("span", { class: "bern-refreshable-spin", "aria-hidden": "true" }, icon("arrow.clockwise", 14));
  bar.append(spin);
  const body = el("div", { class: "bern-refreshable-body" });
  children(body, ctx);
  root.append(bar, body);
  trackLayout(root, "column");

  effect(() => {
    bar.hidden = !(refreshing ? !!refreshing() : false);
  });

  let startY = null;
  body.addEventListener("touchstart", (event) => {
    if (body.scrollTop <= 0 && event.touches?.length === 1) {
      startY = event.touches[0].clientY;
    }
  }, { passive: true });
  body.addEventListener("touchend", (event) => {
    if (startY === null) return;
    const endY = event.changedTouches?.[0]?.clientY ?? startY;
    const delta = endY - startY;
    startY = null;
    if (delta >= 56 && !(refreshing ? !!refreshing() : false)) {
      onRefresh?.();
    }
  }, { passive: true });

  mark(root, ctx, id);
  control(ctx, {
    target: () => target(ctx, id),
    role: "refreshable",
    label: () => id,
    actions: {
      activate: () => onRefresh?.(),
      value: () => (refreshing && refreshing() ? "true" : "false"),
    },
  });
  p.append(root);
}
