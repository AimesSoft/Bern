import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import test from "node:test";
import vm from "node:vm";
import { Writer, Reader } from "../templates/bern.js";

const bernSrc = readFileSync(new URL("../templates/bern.js", import.meta.url), "utf8");
const featuresSrc = readFileSync(new URL("../templates/features.js", import.meta.url), "utf8");
const svgSrc = readFileSync(new URL("../templates/svg.js", import.meta.url), "utf8");
const bernCss = readFileSync(new URL("../templates/bern.css", import.meta.url), "utf8");
const featuresCss = readFileSync(new URL("../templates/features.css", import.meta.url), "utf8");

function createRuntime() {
  class Element {
    constructor(tag, nodeType = 1) {
      this.tagName = String(tag).toUpperCase();
      this.nodeType = nodeType;
      this.childNodes = [];
      this.attributes = {};
      this.dataset = {};
      this.events = {};
      this.hidden = false;
      this.inert = false;
      this.disabled = false;
      this.style = {
        setProperty(name, value) { this[name] = value; },
        getPropertyValue(name) { return this[name] ?? ""; },
        removeProperty(name) { delete this[name]; },
      };
      this.classes = new Set();
      this.classList = {
        add: (...names) => names.forEach((name) => this.classes.add(name)),
        remove: (...names) => names.forEach((name) => this.classes.delete(name)),
        toggle: (name, enabled) => enabled ? this.classes.add(name) : this.classes.delete(name),
        contains: (name) => this.classes.has(name),
      };
    }
    set className(value) { this.classes = new Set(String(value).split(/\s+/).filter(Boolean)); }
    get className() { return [...this.classes].join(" "); }
    setAttribute(name, value) { this.attributes[name] = String(value); }
    getAttribute(name) { return this.attributes[name] ?? null; }
    removeAttribute(name) { delete this.attributes[name]; }
    hasAttribute(name) { return name in this.attributes; }
    addEventListener(name, cb) { (this.events[name] ??= []).push(cb); }
    removeEventListener(name, cb) { this.events[name] = (this.events[name] ?? []).filter((f) => f !== cb); }
    get children() { return this.childNodes.filter((c) => c.nodeType === 1); }
    get firstChild() { return this.childNodes[0] ?? null; }
    get firstElementChild() { return this.children[0] ?? null; }
    get lastElementChild() { return this.children.at(-1) ?? null; }
    get nextSibling() {
      const sibs = this.parentNode?.childNodes ?? [];
      return sibs[sibs.indexOf(this) + 1] ?? null;
    }
    querySelectorAll(selector) {
      const all = this.children.flatMap((c) => [c, ...c.querySelectorAll(selector)]);
      if (selector === "ruby") return all.filter((c) => c.tagName === "RUBY");
      if (selector === ".bern-lazy-grid, .bern-lazy-row") {
        return all.filter((c) => c.classes.has("bern-lazy-grid") || c.classes.has("bern-lazy-row"));
      }
      return [];
    }
    closest(selector) {
      const parts = selector.split(",").map((s) => s.trim());
      for (const part of parts) {
        if (part.startsWith(".") && this.classes.has(part.slice(1))) return this;
        if (!part.startsWith(".") && this.tagName === part.toUpperCase()) return this;
      }
      return this.parentElement?.closest(selector) ?? null;
    }
    get clientWidth() { return this.rect?.width ?? 300; }
    get clientHeight() { return this.rect?.height ?? 200; }
    get offsetWidth() { return this.rect?.width ?? 100; }
    getBoundingClientRect() { return this.rect ?? { left: 0, top: 0, width: 100, height: 40 }; }
    getClientRects() { return [this.getBoundingClientRect()]; }
    before(...nodes) {
      const parent = this.parentNode;
      const placed = nodes.flatMap((n) => (n.nodeType === 11 ? n.childNodes.splice(0) : [n]));
      for (const n of placed) n.remove();
      parent.childNodes.splice(parent.childNodes.indexOf(this), 0, ...placed);
      for (const n of placed) { n.parentNode = parent; n.parentElement = parent.nodeType === 1 ? parent : null; }
    }
    after(...nodes) {
      const parent = this.parentNode;
      const placed = nodes.flatMap((n) => (n.nodeType === 11 ? n.childNodes.splice(0) : [n]));
      for (const n of placed) n.remove();
      parent.childNodes.splice(parent.childNodes.indexOf(this) + 1, 0, ...placed);
      for (const n of placed) { n.parentNode = parent; n.parentElement = parent.nodeType === 1 ? parent : null; }
    }
    contains(other) {
      for (let n = other; n; n = n.parentNode) if (n === this) return true;
      return false;
    }
    remove() {
      if (this.parentNode) this.parentNode.childNodes = this.parentNode.childNodes.filter((c) => c !== this);
      this.parentNode = this.parentElement = null;
    }
    append(...children) {
      for (const raw of children) {
        if (raw == null) continue;
        const child = typeof raw === "string" ? document.createTextNode(raw) : raw;
        if (child.nodeType === 11) this.append(...child.childNodes.splice(0));
        else { this.childNodes.push(child); child.parentNode = this; child.parentElement = this.nodeType === 1 ? this : null; }
      }
    }
    prepend(...children) {
      const placed = children.flatMap((n) => (n.nodeType === 11 ? n.childNodes.splice(0) : [n]));
      for (const n of placed) n.remove();
      this.childNodes.unshift(...placed);
      for (const n of placed) { n.parentNode = this; n.parentElement = this.nodeType === 1 ? this : null; }
    }
    replaceChildren(...children) {
      for (const c of [...this.childNodes]) c.remove();
      this.append(...children);
    }
    matches() { return false; }
    showPopover() { this.open = true; this.dispatch("beforetoggle", { newState: "open" }); }
    hidePopover() { this.open = false; this.dispatch("beforetoggle", { newState: "closed" }); }
    focus() { this.focused = true; document.activeElement = this; }
    blur() { this.focused = false; if (document.activeElement === this) document.activeElement = null; }
    get isConnected() {
      if (this.connected !== undefined) return this.connected;
      if (!this.parentNode) return false;
      for (let p = this.parentNode; p; p = p.parentNode) if (p.nodeType === 11) return false;
      return true;
    }
    set isConnected(v) { this.connected = v; }
    dispatch(name, init = {}) {
      let prevented = false;
      for (const cb of [...(this.events[name] ?? [])]) {
        cb({ target: this, ...init, get defaultPrevented() { return prevented; }, preventDefault() { prevented = true; }, stopImmediatePropagation() {} });
      }
      return prevented;
    }
  }

  const timers = [];
  const frames = [];
  const microtasks = [];
  const mutationObservers = [];
  const resizeObservers = [];
  const probes = [];
  const docListeners = {};

  class FakeObserver {
    constructor(cb, list) { this.cb = cb; this.calls = []; list.push(this); }
    observe(target, opts) { this.calls.push({ target, opts }); }
    unobserve() {}
    disconnect() { this.disconnected = true; }
  }

  class ProbeImage {
    constructor() {
      this.events = {};
      this.attrs = {};
      probes.push(this);
    }
    addEventListener(name, cb) { (this.events[name] ??= []).push(cb); }
    removeEventListener(name, cb) { this.events[name] = (this.events[name] ?? []).filter((f) => f !== cb); }
    removeAttribute(name) { delete this[name]; delete this.attrs[name]; }
    load() {
      this.naturalWidth = 64;
      this.naturalHeight = 64;
      this.onload?.();
      for (const cb of [...(this.events.load ?? [])]) cb({});
    }
  }

  const document = {
    hidden: false,
    activeElement: null,
    documentElement: new Element("html"),
    body: new Element("body"),
    createElement: (tag) => {
      const node = new Element(tag);
      if (tag === "canvas") {
        node.getContext = () => ({
          clearRect() {},
          drawImage() {},
          getImageData: () => ({ data: new Uint8ClampedArray(32 * 32 * 4).fill(120) }),
        });
      }
      return node;
    },
    createElementNS: (_ns, tag) => new Element(tag),
    createTextNode: (text) => ({ nodeType: 3, data: String(text), textContent: String(text), remove() {
      if (this.parentNode) this.parentNode.childNodes = this.parentNode.childNodes.filter((c) => c !== this);
      this.parentNode = null;
    } }),
    createComment: () => ({ nodeType: 8, remove() {
      if (this.parentNode) this.parentNode.childNodes = this.parentNode.childNodes.filter((c) => c !== this);
      this.parentNode = null;
    }, get nextSibling() {
      const sibs = this.parentNode?.childNodes ?? [];
      return sibs[sibs.indexOf(this) + 1] ?? null;
    }, before(...nodes) {
      const parent = this.parentNode;
      const placed = nodes.flatMap((n) => (n.nodeType === 11 ? n.childNodes.splice(0) : [n]));
      for (const n of placed) n.remove();
      parent.childNodes.splice(parent.childNodes.indexOf(this), 0, ...placed);
      for (const n of placed) { n.parentNode = parent; n.parentElement = parent.nodeType === 1 ? parent : null; }
    }, after(...nodes) {
      const parent = this.parentNode;
      const placed = nodes.flatMap((n) => (n.nodeType === 11 ? n.childNodes.splice(0) : [n]));
      for (const n of placed) n.remove();
      parent.childNodes.splice(parent.childNodes.indexOf(this) + 1, 0, ...placed);
      for (const n of placed) { n.parentNode = parent; n.parentElement = parent.nodeType === 1 ? parent : null; }
    } }),
    createDocumentFragment: () => new Element("#fragment", 11),
    addEventListener(name, cb) { (docListeners[name] ??= []).push(cb); },
    removeEventListener(name, cb) { docListeners[name] = (docListeners[name] ?? []).filter((f) => f !== cb); },
    querySelector: () => null,
    fonts: { ready: Promise.resolve() },
    listeners: docListeners,
  };

  let now = 100;
  let nextFrame = 1;
  const frameMap = new Map();
  const context = vm.createContext({
    console, TextEncoder, TextDecoder, Uint8Array, Uint8ClampedArray, Int16Array, DataView, ArrayBuffer, URL, URLSearchParams,
    document,
    location: { origin: "https://app.test", search: "" },
    navigator: { platform: "MacIntel", language: "en", languages: ["en"] },
    innerWidth: 1280,
    innerHeight: 800,
    Image: ProbeImage,
    performance: { now: () => now },
    getComputedStyle: (node) => ({
      fontSize: node.style.fontSize || "16px",
      position: node.style.position || "static",
      borderRadius: node.style.borderRadius || "0px",
      paddingLeft: "0px",
      paddingRight: "0px",
      rowGap: "8px",
      columnGap: "8px",
      gap: "8px",
      gridTemplateColumns: node.style.gridTemplateColumns || "100px 100px",
      colorScheme: "light",
    }),
    matchMedia: () => ({ matches: false, addEventListener() {}, removeEventListener() {} }),
    MutationObserver: class extends FakeObserver { constructor(cb) { super(cb, mutationObservers); } },
    ResizeObserver: class extends FakeObserver { constructor(cb) { super(cb, resizeObservers); } },
    queueMicrotask: (fn) => microtasks.push(fn),
    requestAnimationFrame: (fn) => {
      const id = nextFrame++;
      frameMap.set(id, fn);
      frames.push({ id, fn });
      return id;
    },
    cancelAnimationFrame: (id) => { frameMap.delete(id); },
    setTimeout: (fn, delay) => {
      const entry = { fn, delay, cancelled: false };
      timers.push(entry);
      return entry;
    },
    clearTimeout: (entry) => { if (entry) entry.cancelled = true; },
  });

  const stripExports = (src) => src.replace(/^import .*$/gm, "").replace(/^export /gm, "");
  vm.runInContext(
    `${stripExports(bernSrc)}\nglobalThis.B = { Scope, within, cell, effect, onCleanup, batch, untrack, el, eq, When, Tabs, Tab, Menu, contextMenu, Table, LazyGrid, LazyRow, Image, Progress, Timer, bindRubyText, trackLayout, control, controlEntries, currentPageActive, registerMemoryTrim, runMemoryTrim, hooks, host };`,
    context,
  );
  context.Image = ProbeImage;
  vm.runInContext(
    `(() => {\n${stripExports(featuresSrc)}\nglobalThis.F = { applyStyle, glow, averageColor, shortcut, Image };\n})();`,
    context,
  );

  return {
    B: context.B,
    F: context.F,
    context,
    Element,
    document,
    timers,
    frames,
    frameMap,
    mutationObservers,
    resizeObservers,
    probes,
    advanceNow(ms) { now += ms; },
    flushFrames() {
      const pending = frames.splice(0);
      for (const item of pending) {
        if (frameMap.delete(item.id)) item.fn(now);
      }
    },
    flushMicrotasks() { while (microtasks.length) microtasks.shift()(); },
  };
}

test("all template JS modules pass node --check syntax validation", () => {
  for (const name of ["bern.js", "features.js", "svg.js", "control.js"]) {
    const file = fileURLToPath(new URL(`../templates/${name}`, import.meta.url));
    execFileSync(process.execPath, ["--check", file]);
  }
});

test("Writer/Reader round-trip uses growing Uint8Array buffer and singleton TextEncoder/TextDecoder", () => {
  const writer = new Writer(64);
  writer.u8(255);
  writer.u32(0x12345678);
  writer.u64(0x1122334455667788n);
  writer.i64(-9876543210n);
  writer.f64(3.141592653589793);
  const longText = "Hello 世界 🚀 ".repeat(40);
  writer.text(longText);
  const bytes = writer.finish();
  assert.ok(bytes instanceof Uint8Array);
  assert.ok(bytes.length > 256, "buffer grows smoothly past initial capacity");

  const reader = new Reader(bytes);
  assert.equal(reader.u8(), 255);
  assert.equal(reader.u32(), 0x12345678);
  assert.equal(reader.u64(), 0x1122334455667788n);
  assert.equal(reader.i64(), -9876543210n);
  assert.equal(reader.f64(), 3.141592653589793);
  assert.equal(reader.text(), longText);
  assert.equal(reader.done, true);

  // Confirm bern.js constructs TextEncoder/TextDecoder only inside lazy singleton factories.
  const encoderMatches = bernSrc.match(/new TextEncoder\(/g) ?? [];
  const decoderMatches = bernSrc.match(/new TextDecoder\(/g) ?? [];
  assert.equal(encoderMatches.length, 1);
  assert.equal(decoderMatches.length, 2);
});

test("WASM storage writes Base64 and remains backward-compatible with legacy JSON byte arrays", async () => {
  const values = new Map([["bern:app:legacy", "[10,20,255,0]"], ["bern:app:legacy-empty", "[]"]]);
  const storage = { getItem: (k) => values.get(k) ?? null, setItem: (k, v) => values.set(k, v) };
  const memory = new WebAssembly.Memory({ initial: 1 });
  let imports;
  const ctx = vm.createContext({
    console, TextDecoder, TextEncoder, Uint8Array, Int16Array, DataView, setTimeout, clearTimeout,
    localStorage: storage,
    fetch: async () => ({ ok: true, arrayBuffer: async () => new ArrayBuffer(0) }),
    WebAssembly: {
      compile: async () => ({}),
      Module: { imports: () => [], exports: () => [] },
      instantiate: async (_, provided) => {
        imports = provided.bern;
        return { exports: { memory, bern_bytes_alloc: () => 0 } };
      },
    },
  });
  vm.runInContext(bernSrc.replace(/^export /gm, "") + "\nglobalThis.testHost = host;", ctx);
  await ctx.testHost.load("test.wasm");
  const mem = new Uint8Array(memory.buffer);
  const putStr = (str, off) => { const b = new TextEncoder().encode(str); mem.set(b, off); return [off, b.length]; };
  const [aPtr, aLen] = putStr("app", 16);
  const [lPtr, lLen] = putStr("legacy", 32);
  const [ePtr, eLen] = putStr("legacy-empty", 48);
  const [nPtr, nLen] = putStr("new-key", 80);

  // Legacy JSON array reads cleanly.
  assert.equal(imports.storage_read(aPtr, aLen, lPtr, lLen, 256, 16), 4);
  assert.deepEqual([...mem.slice(256, 260)], [10, 20, 255, 0]);
  assert.equal(imports.storage_read(aPtr, aLen, ePtr, eLen, 256, 16), 0);

  // New writes store compact Base64.
  mem.set([0, 1, 2, 128, 254, 255], 300);
  assert.equal(imports.storage_write(aPtr, aLen, nPtr, nLen, 300, 6), 0);
  assert.ok(values.get("bern:app:new-key").startsWith("b64:"));
  mem.fill(0, 320, 326);
  assert.equal(imports.storage_read(aPtr, aLen, nPtr, nLen, 320, 16), 6);
  assert.deepEqual([...mem.slice(320, 326)], [0, 1, 2, 128, 254, 255]);

  // Corrupt Base64 is rejected with -2.
  values.set("bern:app:bad-b64", "b64:%%%");
  const [bPtr, bLen] = putStr("bad-b64", 100);
  assert.equal(imports.storage_read(aPtr, aLen, bPtr, bLen, 320, 16), -2);
});

test("WASM loader prefers instantiateStreaming and falls back cleanly on non-WASM MIME", async () => {
  const memory = new WebAssembly.Memory({ initial: 1 });
  const exports = { memory, bern_bytes_alloc: () => 0 };

  // Case 1: application/wasm uses WebAssembly.instantiateStreaming in one pass.
  const calls1 = [];
  const ctx1 = vm.createContext({
    console, TextDecoder, TextEncoder, Uint8Array, Int16Array, DataView, setTimeout, clearTimeout,
    fetch: async () => ({
      ok: true,
      headers: { get: () => "application/wasm" },
      clone() { return this; },
      arrayBuffer: async () => { calls1.push("arrayBuffer"); return new ArrayBuffer(0); },
    }),
    WebAssembly: {
      instantiateStreaming: async () => { calls1.push("instantiateStreaming"); return { module: {}, instance: { exports } }; },
      compile: async () => { calls1.push("compile"); return {}; },
      Module: { imports: () => [], exports: () => [] },
      instantiate: async () => { calls1.push("instantiate"); return { exports }; },
    },
  });
  vm.runInContext(bernSrc.replace(/^export /gm, "") + "\nglobalThis.testHost = host;", ctx1);
  await ctx1.testHost.load("app.wasm");
  assert.deepEqual(calls1, ["instantiateStreaming"]);

  // Case 2: non-WASM MIME falls back to arrayBuffer + compile + instantiate.
  const calls2 = [];
  const ctx2 = vm.createContext({
    console, TextDecoder, TextEncoder, Uint8Array, Int16Array, DataView, setTimeout, clearTimeout,
    fetch: async () => ({
      ok: true,
      headers: { get: () => "application/octet-stream" },
      clone() { return this; },
      arrayBuffer: async () => { calls2.push("arrayBuffer"); return new ArrayBuffer(0); },
    }),
    WebAssembly: {
      instantiateStreaming: async () => { calls2.push("instantiateStreaming"); throw new TypeError("bad mime"); },
      compile: async () => { calls2.push("compile"); return {}; },
      Module: { imports: () => [], exports: () => [] },
      instantiate: async () => { calls2.push("instantiate"); return { exports }; },
    },
  });
  vm.runInContext(bernSrc.replace(/^export /gm, "") + "\nglobalThis.testHost = host;", ctx2);
  await ctx2.testHost.load("app.wasm");
  assert.deepEqual(calls2, ["arrayBuffer", "compile", "instantiate"]);
});

test("bindRubyText batches reads and writes in two passes without per-annotation reflow thrashing", () => {
  const { B, Element, context, flushFrames } = createRuntime();
  const ops = [];
  const host = new Element("p");
  for (let i = 0; i < 3; i++) {
    const ruby = new Element("ruby");
    const base = new Element("span");
    base.getBoundingClientRect = () => { ops.push("read-rect"); return { width: 20 }; };
    const rt = new Element("rt");
    let fs = "";
    Object.defineProperty(rt.style, "fontSize", {
      get() { return fs; },
      set(v) { ops.push("write-fontSize"); fs = v; },
    });
    const ink = new Element("span");
    ink.getBoundingClientRect = () => { ops.push("read-rect"); return { width: 40 }; };
    rt.append(ink);
    ruby.append(base, rt);
    host.append(ruby);
  }
  const origGetStyle = context.getComputedStyle;
  context.getComputedStyle = (node) => { ops.push("read-style"); return origGetStyle(node); };

  const scope = new B.Scope();
  B.within(scope, () => {
    B.bindRubyText(host, () => "abc", () => "[]");
  });
  // Re-attach mock ruby elements after initial renderPlain cleared children, then trigger rAF fit.
  for (let i = 0; i < 3; i++) {
    const ruby = new Element("ruby");
    const base = new Element("span");
    base.getBoundingClientRect = () => { ops.push("read-rect"); return { width: 20 }; };
    const rt = new Element("rt");
    let fs = "";
    Object.defineProperty(rt.style, "fontSize", {
      get() { return fs; },
      set(v) { ops.push("write-fontSize"); fs = v; },
    });
    const ink = new Element("span");
    ink.getBoundingClientRect = () => { ops.push("read-rect"); return { width: 40 }; };
    rt.append(ink);
    ruby.append(base, rt);
    host.append(ruby);
  }
  ops.length = 0;
  flushFrames();

  // Expect 3 read-style -> 3 write-fontSize -> 6 read-rect -> 3 write-fontSize (strictly batched!).
  assert.deepEqual(ops, [
    "read-style", "read-style", "read-style",
    "write-fontSize", "write-fontSize", "write-fontSize",
    "read-rect", "read-rect", "read-rect", "read-rect", "read-rect", "read-rect",
    "write-fontSize", "write-fontSize", "write-fontSize",
  ]);
  scope.dispose();
});

test("lightGlows coalesces rapid pointermove events into one rAF with batched reads before writes", () => {
  const { B, F, Element, document, frames, flushFrames } = createRuntime();
  const scope = new B.Scope();
  const ops = [];
  const nodes = [0, 1].map((i) => {
    const n = new Element("div");
    n.rect = { left: 0, top: 0, width: 200, height: 100 };
    n.getBoundingClientRect = () => { ops.push(`read-${i}`); return n.rect; };
    const origAppend = n.append.bind(n);
    n.append = (...args) => { ops.push(`write-${i}`); return origAppend(...args); };
    B.within(scope, () => F.glow(n, 1.0, 0.2));
    return n;
  });

  // Fire 5 rapid pointermove events: should only queue 1 rAF frame!
  for (let k = 0; k < 5; k++) {
    for (const cb of document.listeners.pointermove) {
      cb({ type: "pointermove", pointerType: "mouse", clientX: 40 + k, clientY: 50, buttons: 0 });
    }
  }
  assert.equal(frames.length, 1, "rapid pointermove events coalesce to a single rAF");
  flushFrames();
  // All reads happen before any DOM writes.
  assert.equal(ops[0], "read-0");
  assert.equal(ops[1], "read-1");
  assert.equal(ops[2], "write-0");
  assert.equal(ops[3], "write-1");
  assert.equal(nodes[0].children[0].style["--bern-glow-x"], "44px");
  scope.dispose();
});

test("Svg caches ResizeObserver dimensions and reuses ImageData across animation frames", async () => {
  let rectReads = 0;
  let imageDataAllocs = 0;
  const rafs = new Map();
  let nextRaf = 1;
  let roCb = null;

  class CanvasEl {
    constructor(tag, attrs = {}) {
      this.tagName = tag.toUpperCase();
      this.attributes = { ...attrs };
      this.style = {};
      this.width = 0;
      this.height = 0;
      this.drawn = [];
    }
    setAttribute(k, v) { this.attributes[k] = String(v); }
    addEventListener() {}
    getBoundingClientRect() { rectReads++; return { left: 0, top: 0, width: 80, height: 60 }; }
    getContext() { return { putImageData: (img) => this.drawn.push(img) }; }
  }

  const ctx = vm.createContext({
    B: {
      bindAttr() {},
      svgCached: () => true,
      svgOpen: () => 7,
      svgFree() {},
      svgConfigure: () => 3,
      svgPointer: () => 0,
      svgRender: (_p, _t, w, h) => ({ status: 3, pixels: new Uint8ClampedArray(w * h * 4) }),
    },
    el: (tag, attrs) => new CanvasEl(tag, attrs),
    bindLength() {},
    dark: () => false,
    reduceMotion: () => false,
    themeTick: { get() {} },
    resource: (s) => s,
    effect: (fn) => fn(),
    onCleanup() {},
    AbortController: class { constructor() { this.signal = {}; } abort() {} },
    IntersectionObserver: class { observe() {} disconnect() {} },
    ResizeObserver: class { constructor(cb) { roCb = cb; } observe() {} disconnect() {} },
    ImageData: class { constructor(data, w, h) { imageDataAllocs++; this.data = data; this.width = w; this.height = h; } },
    window: { devicePixelRatio: 2 },
    document: { hidden: false, addEventListener() {}, removeEventListener() {} },
    performance: { now: () => 100 },
    requestAnimationFrame: (fn) => { const id = nextRaf++; rafs.set(id, fn); return id; },
    cancelAnimationFrame: (id) => rafs.delete(id),
    Uint8ClampedArray, Boolean, Number, Math, console,
  });
  vm.runInContext(svgSrc.replace(/^export function /gm, "function ") + "\nglobalThis.Svg = Svg;", ctx);
  const mounted = [];
  ctx.Svg({ append: (n) => mounted.push(n) }, {}, { source: "a.bsvg", width: 80, height: 60 });

  // Initial render measured once; subsequent animation ticks must NOT call getBoundingClientRect or reallocate ImageData!
  assert.equal(rectReads, 1);
  assert.equal(imageDataAllocs, 1);
  for (let frame = 0; frame < 4; frame++) {
    const [[id, fn]] = [...rafs.entries()];
    rafs.delete(id);
    fn(200 + frame * 16);
  }
  assert.equal(rectReads, 1, "animation ticks reuse cached ResizeObserver size without getBoundingClientRect");
  assert.equal(imageDataAllocs, 1, "same ImageData buffer is reused across identical-size frames");
  assert.equal(mounted[0].drawn[0], mounted[0].drawn[4]);

  // ResizeObserver updates cached size and reallocates ImageData once.
  roCb([{ contentRect: { width: 120, height: 90 } }]);
  assert.equal(rectReads, 1, "ResizeObserver contentRect avoids getBoundingClientRect");
  assert.equal(imageDataAllocs, 2, "ImageData reallocates only when pixel dimensions change");
});

test("trackLayout observes direct children without subtree: true", () => {
  const { B, Element, mutationObservers } = createRuntime();
  const root = new Element("div");
  const scope = new B.Scope();
  B.within(scope, () => B.trackLayout(root, "column"));
  assert.ok(mutationObservers.length > 0);
  for (const obs of mutationObservers) {
    for (const call of obs.calls) {
      assert.equal(call.opts?.subtree, undefined, "trackLayout must not use subtree: true");
      assert.equal(call.opts?.childList, true);
    }
  }
  scope.dispose();
});

test("KeepAlive When caches up to 3 pages LRU, isolates hidden focus/timers/shortcuts/controls/media, and trims hidden images", () => {
  const { B, F, Element, document, timers } = createRuntime();
  const host = new Element("div");
  const page = B.cell(0);
  const builds = [];
  const disposes = [];
  let timerTicks = 0;
  let shortcutFires = 0;
  let videoPaused = 0;
  let videoPlayed = 0;
  let svgSuspended = null;
  let inputEl = null;
  let imgEl = null;

  const scope = new B.Scope();
  B.within(scope, () => {
    B.When(host, { comp: "main", win: { id: "w" } }, () => page.get(), [
      (p, ctx) => {
        builds.push(0);
        B.onCleanup(() => disposes.push(0));
        inputEl = new Element("input");
        inputEl.focus();
        const video = new Element("video");
        video.paused = false;
        video.pause = () => { video.paused = true; videoPaused++; };
        video.play = () => { video.paused = false; videoPlayed++; return Promise.resolve(); };
        const svg = new Element("canvas");
        svg._bernSetSuspended = (flag) => { svgSuspended = flag; };
        imgEl = new Element("img");
        imgEl.setAttribute("src", "https://cdn.test/photo.jpg");
        p.append(inputEl, video, svg, imgEl);
        B.Timer(p, ctx, { interval: 0.1 }, () => { timerTicks++; });
        F.shortcut("k", () => { shortcutFires++; });
        B.control(ctx, { target: () => "main.btn0", role: "button", label: () => "Btn0", actions: {} });
      },
      (p, ctx) => { builds.push(1); B.onCleanup(() => disposes.push(1)); B.control(ctx, { target: () => "main.btn1", role: "button", label: () => "Btn1", actions: {} }); },
      (p, ctx) => { builds.push(2); B.onCleanup(() => disposes.push(2)); },
      (p, ctx) => { builds.push(3); B.onCleanup(() => disposes.push(3)); },
    ], { keepAlive: true, maxPages: 3 });
  });

  assert.deepEqual(builds, [0]);
  assert.equal(B.controlEntries().map((c) => c.target()).includes("main.btn0"), true);

  // Switch to page 1: page 0 is kept alive, hidden + inert, blurs focus, pauses video/svg/timer, hides controls & shortcuts.
  page.set(1);
  const slot0 = host.children[0];
  assert.equal(slot0.hidden, true);
  assert.equal(slot0.inert, true);
  assert.equal(slot0.attributes["aria-hidden"], "true");
  assert.equal(inputEl.focused, false);
  assert.equal(videoPaused, 1);
  assert.equal(svgSuspended, true);
  assert.equal(B.controlEntries().map((c) => c.target()).includes("main.btn0"), false, "hidden keep-alive controls excluded");
  assert.equal(B.controlEntries().map((c) => c.target()).includes("main.btn1"), true);

  // Shortcut on hidden page 0 must not fire.
  for (const cb of document.listeners.keydown ?? []) {
    cb({ key: "k", code: "KeyK", preventDefault() {}, stopPropagation() {} });
  }
  assert.equal(shortcutFires, 0, "hidden keep-alive shortcut must not fire");

  // Pending timer from page 0 was cancelled on hide.
  const activeTimers = timers.filter((t) => !t.cancelled && t.delay === 100);
  assert.equal(activeTimers.length, 0);
  assert.equal(timerTicks, 0);

  // Trigger background memory trim: hidden page 0 releases img src to data-bern-deferred-src.
  B.runMemoryTrim();
  assert.equal(imgEl.getAttribute("src"), null);
  assert.equal(imgEl.dataset.bernDeferredSrc, "https://cdn.test/photo.jpg");

  // Switch back to page 0: cache hit (not rebuilt), restores img src, resumes video & svg!
  page.set(0);
  assert.deepEqual(builds, [0, 1]);
  assert.equal(slot0.hidden, false);
  assert.equal(slot0.inert, false);
  assert.equal(imgEl.getAttribute("src"), "https://cdn.test/photo.jpg");
  assert.equal(videoPlayed, 1);
  assert.equal(svgSuspended, false);

  // Visit pages 2 and 3 -> cache exceeds maxPages (3), so LRU page 1 is evicted!
  page.set(2);
  page.set(3);
  assert.deepEqual(disposes, [1], "LRU page 1 evicted when 4th page mounts");
  scope.dispose();
});

test("Table uses single-point tbody event delegation instead of per-tr listeners and lazy row menu", () => {
  const { B, Element } = createRuntime();
  const host = new Element("div");
  const selection = B.cell([]);
  let activated = 0;
  let menuRun = 0;
  const scope = new B.Scope();
  B.within(scope, () => {
    B.Table(
      host,
      { comp: "demo", win: { id: "w" } },
      { id: "tbl", label: () => "Files", selection, items: () => [{ id: 1, name: "A" }, { id: 2, name: "B" }], key: (x) => x.id },
      [{ title: () => "Name", cell: (td, _c, row) => { const s = new Element("span"); s.textContent = row().name; td.append(s); } }],
      [{ id: "open", label: () => "Open", action: () => { menuRun++; } }],
      () => { activated++; },
    );
  });

  const scroll = host.children[0];
  const table = scroll.children[0];
  const tbody = table.children[1];
  const menuList = scroll.children[1];

  // Zero listeners on individual <tr> rows; listeners live on <tbody>.
  assert.equal(tbody.children.length, 2);
  for (const tr of tbody.children) {
    assert.equal(Object.keys(tr.events).length, 0, "no per-row listeners on <tr>");
  }
  assert.equal(tbody.events.mousedown.length, 1);
  assert.equal(tbody.events.dblclick.length, 1);
  assert.equal(tbody.events.contextmenu.length, 1);

  // Row menu DOM is lazy (empty until opened), but control entry is already registered.
  assert.equal(menuList.children.length, 0);
  const openCtrl = B.controlEntries().find((c) => c.target() === "demo.open");
  assert.ok(openCtrl);
  openCtrl.actions.activate();
  assert.equal(menuRun, 1);

  // Delegated mousedown & dblclick on a cell inside row 2 select row 2 and fire action.
  const cellSpan = tbody.children[1].children[0].children[0];
  tbody.dispatch("mousedown", { button: 0, target: cellSpan });
  assert.deepEqual([...selection.peek()], [2]);
  tbody.dispatch("dblclick", { target: cellSpan });
  assert.equal(activated, 1);

  scope.dispose();
});

test("applyStyle binds listeners and MutationObserver strictly on demand per declared style state", () => {
  const { B, F, Element, mutationObservers } = createRuntime();
  const scope = new B.Scope();

  // Base-only style: 0 DOM listeners, 0 MutationObservers.
  const staticCard = new Element("div");
  const obsBefore = mutationObservers.length;
  B.within(scope, () => F.applyStyle(staticCard, { base: { corner: 8, background: { role: "surface.raised" } } }));
  assert.equal(Object.keys(staticCard.events).length, 0, "static card binds zero event listeners");
  assert.equal(mutationObservers.length, obsBefore, "static card creates zero MutationObservers");

  // Hover-only style: only pointerenter + pointerleave, zero key/focus/MutationObserver.
  const hoverCard = new Element("div");
  B.within(scope, () => F.applyStyle(hoverCard, { base: {}, hover: { background: { role: "fill.subtle" } } }));
  assert.deepEqual(Object.keys(hoverCard.events).sort(), ["pointerenter", "pointerleave"]);
  assert.equal(mutationObservers.length, obsBefore);

  // Disabled style: creates exactly 1 MutationObserver.
  const disabledBtn = new Element("button");
  B.within(scope, () => F.applyStyle(disabledBtn, { base: {}, disabled: { opacity: 0.5 } }));
  assert.equal(mutationObservers.length, obsBefore + 1);
  scope.dispose();
});

test("LazyGrid enforces initial sync cap <= 8 and completes remaining items via time-sliced rAF", () => {
  const { B, Element, frames, flushFrames, advanceNow } = createRuntime();
  const host = new Element("div");
  host.isConnected = true;
  const created = [];
  const scope = new B.Scope();
  B.within(scope, () => {
    B.LazyGrid(
      host,
      {},
      { items: () => Array.from({ length: 20 }, (_, id) => ({ id })), key: (x) => x.id },
      null,
      null,
      (p, _ctx, item) => {
        created.push(item().id);
        advanceNow(0.4); // 20 items would exceed 1.6ms budget if built synchronously.
        const card = new Element("div");
        card.rect = { left: 0, top: 0, width: 100, height: 80 };
        p.append(card);
      },
    );
  });

  // First synchronous pass stops within <= 8 items and schedules continuation rAF!
  assert.ok(created.length > 0 && created.length <= 8, `expected <= 8 sync items, got ${created.length}`);
  assert.ok(frames.length > 0, "remaining items scheduled in next rAF slice");

  let guard = 0;
  while (frames.length && guard++ < 20) flushFrames();
  assert.equal(created.length, 20, "all items finish mounting across frames");
  scope.dispose();
});

test("averageColor enforces bounded LRU (256), uses createImageBitmap when available, and Image defaults to lazy async", async () => {
  const { B, F, Element, context, probes } = createRuntime();
  let bitmapCalls = 0;
  let bitmapClosed = 0;
  context.createImageBitmap = async (_img, opts) => {
    bitmapCalls++;
    assert.equal(opts.resizeWidth, 32);
    assert.equal(opts.resizeHeight, 32);
    return { close() { bitmapClosed++; } };
  };

  const c1 = F.averageColor("https://img.test/0.png");
  assert.equal(c1, null);
  probes[0].load();
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(bitmapCalls, 1);
  assert.equal(bitmapClosed, 1);
  assert.equal(F.averageColor("https://img.test/0.png"), "rgb(120 120 120)");

  // Fill beyond 256 LRU limit: oldest entry gets evicted and re-fetched when queried again.
  for (let i = 1; i <= 260; i++) F.averageColor(`https://img.test/${i}.png`);
  const probesBefore = probes.length;
  F.averageColor("https://img.test/1.png");
  assert.equal(probes.length, probesBefore + 1, "LRU evicted entry beyond 256 cap");

  // Image sets loading="lazy" and decoding="async".
  const host = new Element("div");
  const scope = new B.Scope();
  B.within(scope, () => {
    B.Image(host, {}, { source: "pic.png" });
    F.Image(host, {}, { source: "card.png" });
    F.Image(host, {}, { source: "hero.png", covers: true });
  });
  assert.equal(host.children[0].attributes.loading, "lazy");
  assert.equal(host.children[0].attributes.decoding, "async");
  assert.equal(host.children[1].attributes.loading, "lazy");
  assert.equal(host.children[1].attributes.decoding, "async");
  assert.equal(host.children[2].attributes.loading, undefined, "hero cover image stays eager");
  scope.dispose();
});

test("CSS includes compositor Progress scaleX, safe content-visibility containment, and KeepAlive layout rules", () => {
  assert.match(bernCss, /\.bern-progress-fill\s*\{[^}]*transform:\s*scaleX\(var\(--bern-progress-ratio/);
  assert.match(bernCss, /\.bern-list > \*\s*\{[^}]*contain:\s*layout style;[^}]*content-visibility:\s*auto;[^}]*contain-intrinsic-size:/);
  assert.match(bernCss, /\[popover\] \.bern-list > \*,\s*dialog \.bern-list > \*,\s*\.bern-window-dialog \.bern-list > \*\s*\{[^}]*content-visibility:\s*visible;/);
  assert.match(bernCss, /\.bern-table tbody tr\s*\{[^}]*contain:\s*layout style;[^}]*content-visibility:\s*auto;/);
  assert.match(bernCss, /\.bern-keepalive-slot\[hidden\]\s*\{\s*display:\s*none !important;/);
  assert.ok(featuresCss.includes(".bern-keepalive-slot"));
});
