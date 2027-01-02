import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import vm from "node:vm";

// Evaluate the actual runtime in a small DOM fixture. These tests exercise
// reactive effects and lifetimes without starting a browser or a WASM app.
function runtime(search = "", { localStorage } = {}) {
  class Element {
    constructor(tag, nodeType = 1) {
      this.tagName = tag;
      this.nodeType = nodeType;
      this.childNodes = [];
      this.attributes = {};
      this.dataset = {};
      this.events = {};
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
    set className(value) { this.classes = new Set(value.split(/\s+/)); }
    get className() { return [...this.classes].join(" "); }
    setAttribute(name, value) { this.attributes[name] = String(value); }
    getAttribute(name) { return this.attributes[name] ?? null; }
    removeAttribute(name) { delete this.attributes[name]; }
    hasAttribute(name) { return name in this.attributes; }
    addEventListener(name, callback, options) { (this.events[name] ??= []).push(callback); (this.listenerOptions ??= {})[name] = options; }
    removeEventListener(name, callback) { this.events[name] = (this.events[name] ?? []).filter(one => one !== callback); }
    get children() { return this.childNodes.filter((child) => child.nodeType === 1); }
    querySelectorAll(selector) {
      const all = this.children.flatMap((child) => [child, ...child.querySelectorAll(selector)]);
      if (selector === ".bern-lazy-grid, .bern-lazy-row") {
        return all.filter((child) => child.classes.has("bern-lazy-grid") || child.classes.has("bern-lazy-row"));
      }
      return all.filter((child) => selector === "[data-bern-item]" && child.attributes["data-bern-item"] !== undefined);
    }
    closest(selector) {
      const hit = selector.split(",").some((part) => {
        const trimmed = part.trim();
        if (trimmed.startsWith(".")) return this.classes.has(trimmed.slice(1));
        if (trimmed === "[data-bern-tint]") return this.dataset.bernTint !== undefined;
        return false;
      });
      if (hit) return this;
      return this.parentElement?.closest(selector) ?? null;
    }
    get clientWidth() { return this.rect?.width ?? 100; }
    get clientHeight() { return this.rect?.height ?? 40; }
    scrollTo(options) {
      this.lastScroll = options;
      if (options.top !== undefined) this.scrollTop = options.top;
      if (options.left !== undefined) this.scrollLeft = options.left;
    }
    getBoundingClientRect() { return this.rect ?? { left: 0, top: 0, width: 100, height: 40 }; }
    getClientRects() { return [this.getBoundingClientRect()]; }
    get firstChild() { return this.childNodes[0] ?? null; }
    get nextSibling() {
      const siblings = this.parentNode?.childNodes ?? [];
      return siblings[siblings.indexOf(this) + 1] ?? null;
    }
    before(...nodes) {
      const parent = this.parentNode;
      const placed = nodes.flatMap((node) => node.nodeType === 11 ? node.childNodes.splice(0) : [node]);
      for (const node of placed) node.remove();
      parent.childNodes.splice(parent.childNodes.indexOf(this), 0, ...placed);
      for (const node of placed) { node.parentNode = parent; node.parentElement = parent.nodeType === 1 ? parent : null; }
    }
    after(...nodes) {
      const parent = this.parentNode;
      const placed = nodes.flatMap((node) => node.nodeType === 11 ? node.childNodes.splice(0) : [node]);
      for (const node of placed) node.remove();
      parent.childNodes.splice(parent.childNodes.indexOf(this) + 1, 0, ...placed);
      for (const node of placed) { node.parentNode = parent; node.parentElement = parent.nodeType === 1 ? parent : null; }
    }
    contains(other) {
      for (let node = other; node; node = node.parentNode) if (node === this) return true;
      return false;
    }
    remove() {
      if (this.parentNode) this.parentNode.childNodes = this.parentNode.childNodes.filter((child) => child !== this);
      this.parentNode = this.parentElement = null;
    }
    append(...children) {
      for (const child of children) {
        if (child.nodeType === 11) this.append(...child.childNodes.splice(0));
        else { this.childNodes.push(child); child.parentNode = this; child.parentElement = this.nodeType === 1 ? this : null; }
      }
    }
    prepend(...children) {
      const placed = children.flatMap((child) => child.nodeType === 11 ? child.childNodes.splice(0) : [child]);
      for (const child of placed) child.remove();
      this.childNodes.unshift(...placed);
      for (const child of placed) { child.parentNode = this; child.parentElement = this.nodeType === 1 ? this : null; }
    }
    replaceChildren(...children) {
      for (const child of [...this.childNodes]) child.remove();
      this.append(...children);
    }
    matches() { return false; }
    setPointerCapture(id) { this.captured = id; }
    hasPointerCapture(id) { return this.captured === id; }
    releasePointerCapture(id) { if (this.captured === id) this.captured = null; }
    get isConnected() {
      if (this.connected !== undefined) return this.connected;
      if (!this.parentNode) return false;
      for (let p = this.parentNode; p; p = p.parentNode) if (p.nodeType === 11) return false;
      return true;
    }
    set isConnected(value) { this.connected = value; }
    focus() { this.focused = true; }
    /// Runs this element's listeners for `name`; returns whether one
    /// prevented the default.
    dispatch(name, init = {}) {
      let prevented = false;
      for (const callback of [...(this.events[name] ?? [])]) callback({ target: this, ...init, get defaultPrevented() { return prevented; }, preventDefault() { prevented = true; }, stopImmediatePropagation() {} });
      return prevented;
    }
  }
  const probes = [];
  class Probe {
    constructor() { probes.push(this); this.events = {}; }
    addEventListener(name, callback) { (this.events[name] ??= []).push(callback); }
    removeEventListener(name, callback) { this.events[name] = this.events[name]?.filter((one) => one !== callback); }
    removeAttribute(name) { delete this[name]; }
    dispatch(name) { for (const callback of [...(this.events[name] ?? [])]) callback({}); }
    load(width, height) {
      this.naturalWidth = width;
      this.naturalHeight = height;
      this.onload?.();
      this.dispatch("load");
    }
  }
  const queries = new Map();
  const timers = [];
  const frames = [];
  const microtasks = [];
  const resizeObservers = [];
  const mutationObservers = [];
  class Observer {
    constructor(callback, instances) { this.callback = callback; this.targets = new Set(); instances.push(this); }
    observe(target, options) { this.targets.add(target); this.options = options; }
    unobserve(target) { this.targets.delete(target); }
    disconnect() { this.targets.clear(); this.disconnected = true; }
  }
  let blobs = 0;
  const fetches = [];
  const listeners = {};
  const globals = {
    AbortController,
    fetch: (url, options) => new Promise((resolve, reject) => fetches.push({ url, options, resolve, reject })),
    addEventListener(name, callback) { (listeners[name] ??= []).push(callback); },
    removeEventListener(name, callback) { listeners[name] = (listeners[name] ?? []).filter(one => one !== callback); },
    TextEncoder, TextDecoder, URLSearchParams, performance, innerWidth: 1280, innerHeight: 800, devicePixelRatio: 1, HTMLElement: Element,
    URL: { createObjectURL: () => `blob:page/${++blobs}`, revokeObjectURL() {} }, Blob: class {},
    navigator: { platform: "MacIntel" }, location: { search }, Image: Probe, screen: {},
    Node: { ELEMENT_NODE: 1, DOCUMENT_POSITION_FOLLOWING: 4 },
    document: {
      documentElement: new Element("html"),
      head: new Element("head"),
      body: new Element("body"),
      listeners: {},
      addEventListener(name, callback) { (this.listeners[name] ??= []).push(callback); },
      removeEventListener(name, callback) { this.listeners[name] = (this.listeners[name] ?? []).filter(one => one !== callback); },
      getElementById(id) {
        const walk = (node) => {
          for (const child of node.children) {
            if (child.attributes.id === id) return child;
            const nested = walk(child);
            if (nested) return nested;
          }
          return null;
        };
        return walk(this.body) ?? walk(this.head);
      },
      querySelector(selector) {
        if (!selector.startsWith(".")) return null;
        const name = selector.slice(1);
        const walk = (node) => {
          for (const child of node.children) {
            if (child.classes.has(name)) return child;
            const nested = walk(child);
            if (nested) return nested;
          }
          return null;
        };
        return walk(this.body);
      },
      createElement: (tag) => new Element(tag),
      createElementNS: (_, tag) => new Element(tag),
      createDocumentFragment: () => new Element("fragment", 11),
      createComment: () => new Element("comment", 8),
    },
    ResizeObserver: class extends Observer {
      constructor(callback) { super(callback, resizeObservers); }
      observe(target) {
        assert.equal(target.nodeType, 1, "ResizeObserver requires an Element");
        super.observe(target);
      }
    },
    MutationObserver: class extends Observer { constructor(callback) { super(callback, mutationObservers); } },
    matchMedia(query) {
      if (!queries.has(query)) queries.set(query, {
        matches: false,
        addEventListener(_, callback) { this.change = callback; },
        removeEventListener(_, callback) { if (this.change === callback) this.change = null; },
      });
      return queries.get(query);
    },
    getComputedStyle: (node) => ({
      colorScheme: node.style.colorScheme ?? "light",
      direction: node.style.direction ?? "ltr",
      paddingTop: node.style.paddingBlock ?? "0px",
      paddingLeft: node.style.paddingInline ?? "0px",
      getPropertyValue: (name) => node.style[name] ?? (name.startsWith("--bern-") ? "#808080" : ""),
    }),
    requestAnimationFrame: (callback) => { frames.push(callback); return frames.length; },
    cancelAnimationFrame() {},
    setTimeout: (callback, delay) => { timers.push({ callback, delay }); return timers.length; },
    clearTimeout(id) { if (timers[id - 1]) timers[id - 1].cancelled = true; },
    queueMicrotask: (callback) => microtasks.push(callback),
    reportError(error) { throw error; },
    ...(localStorage !== undefined ? { localStorage } : {}),
  };
  const context = vm.createContext(globals);
  for (const [name, extra] of [["bern", ["chooseLanguage", "host", "media"]], ["features", ["transitionFrom"]]]) {
    const source = readFileSync(new URL(`../templates/${name}.js`, import.meta.url), "utf8");
    const exported = [...source.matchAll(/^export (?:async )?(?:class|function|const) (\w+)/gm)].map((match) => match[1]);
    const plain = source.replace(/^import .+;$/gm, "").replace(/^export /gm, "");
    vm.runInContext(`globalThis.${name === "bern" ? "B" : "F"} = (() => { ${plain}\nreturn { ${[...exported, ...extra].join(", ")} }; })();`, context, { filename: `${name}.js` });
  }
  const flushMicrotasks = () => { while (microtasks.length) microtasks.shift()(); };
  return { B: context.B, F: context.F, Element, document: globals.document, navigator: globals.navigator, screen: globals.screen, probes, queries, timers, frames, flushMicrotasks, resizeObservers, mutationObservers, fetches, listeners };
}

// Replace only the engine transport. The scopes, query decoder, controls,
// conditional branches, DOM construction and teardown are the runtime's.
function queryPages({ optional = false } = {}) {
  const { B, Element } = runtime();
  const live = new Map(), opened = [], closed = [], requests = [];
  function packet(version, phase, data) {
    const w = new B.Writer();
    const rows = () => {
      if (optional) w.u8(data === null ? 0 : 1);
      if (data === null) return;
      w.u8(data.length); for (const n of data) w.u8(n);
    };
    w.u64(version); w.u8(phase);
    if (phase === 2 || phase === 3) rows();
    if (phase === 4) {
      w.u8(data === undefined ? 0 : 1);
      if (data !== undefined) rows();
      w.text("offline"); w.text("Offline");
    }
    return w.finish();
  }
  B.host.queryOpen = (win, _, receive) => {
    const id = opened.push(win);
    live.set(id, { receive, version: 0 });
    return id;
  };
  B.host.queryRequest = (id, bytes) => {
    requests.push([id, ...bytes]);
    return packet(++live.get(id).version, 1);
  };
  B.host.queryClose = (id) => { live.delete(id); closed.push(id); };
  function deliver(id, version, phase, data) {
    const sub = live.get(id);
    sub.version = Math.max(sub.version, version);
    sub.receive(packet(version, phase, data));
  }
  function mount(win, initiallyShown, { header = false } = {}) {
    const root = new Element("main"), window = new B.Scope(null);
    const onPage = B.cell(true), selected = B.cell(initiallyShown), arg = B.cell(10);
    const built = [];
    const ctx = { win, comp: "page" };
    const controls = id => B.controlEntries().filter(e => e.window === win && e.target() === `page.${id}`);
    function navigation(parent, c) {
      // Check at mount time, not just after both branches have finished switching.
      assert.equal(controls("view").length, 0);
      B.Button(parent, c, { id: "view", label: () => "Settings" }, () => selected.set(false));
    }
    B.within(window, () => B.When(root, ctx, () => onPage.get() ? 0 : -1, [(p) => {
      const view = B.ownQuery(ctx, {
        id: "results", query: 0, params: () => [arg.get()],
        decode: r => optional && r.u8() === 0 ? null : Array.from({ length: r.u8() }, () => r.u8()),
        shown: data => optional || data.length ? data : null, count: data => optional ? Number(data !== null) : data.length,
        loading: () => { built.push("loading"); return "Loading"; },
        empty: () => { built.push("empty"); return "No items"; },
        failed: () => { built.push("failed"); return "Offline"; },
      }, (parent, c, data) => {
        built.push("data");
        if (header) navigation(parent, c);
        const row = new Element("button");
        B.bindText(row, () => data().join(","));
        parent.append(row);
      }, header ? (parent, c) => { built.push("header"); navigation(parent, c); } : undefined);
      B.presentWhen(p, ctx, () => selected.get(), view);
    }]));
    return { root, window, arg, onPage, selected, built, controls, control: () => controls("results")[0] };
  }
  return { mount, deliver, opened, closed, requests };
}

test("a page follows replies, parameter changes and invalidation while the result tab has no UI", () => {
  const { mount, deliver, opened, closed, requests } = queryPages();
  const p = mount("main", false);
  deliver(1, 1, 2, [4]);
  assert.equal(p.root.children.length, 0);
  assert.deepEqual(p.built, []);
  assert.equal(p.control(), undefined);
  p.selected.set(true);
  assert.deepEqual(p.built, ["data"]);
  assert.equal(p.control().actions.value(), "ready v1 (1)");
  for (let i = 0; i < 3; i++) {
    p.selected.set(false);
    assert.equal(p.root.children.length, 0);
    assert.equal(p.control(), undefined);
    p.selected.set(true);
  }
  assert.deepEqual(opened, ["main"]);
  assert.deepEqual(requests, [[1, 10]]);
  assert.ok(!p.built.includes("loading"));
  p.selected.set(false);
  p.built.length = 0;
  p.arg.set(20);
  deliver(1, 2, 2, [8]);
  // A new version published by an engine dependency invalidation, not a tab switch.
  deliver(1, 3, 3, [8]);
  deliver(1, 3, 2, []);
  deliver(1, 2, 2, [99]);
  assert.deepEqual(p.built, []);
  p.selected.set(true);
  assert.deepEqual(p.built, ["empty"]);
  assert.equal(p.control().actions.value(), "ready v3 (0)");
  assert.deepEqual(requests, [[1, 10], [1, 20]]);
  p.onPage.set(false);
  assert.deepEqual(closed, [1]);
  assert.equal(p.control(), undefined);
  p.arg.set(30);
  assert.equal(requests.length, 2);
  p.window.dispose();
  assert.deepEqual(closed, [1]);
});

test("a hidden refresh can return with its previous data and retry side by side", () => {
  const { mount, deliver, requests } = queryPages();
  const p = mount("main", false);
  deliver(1, 1, 2, [6]);
  deliver(1, 2, 3, [6]);
  p.selected.set(true);
  assert.equal(p.control().actions.value(), "refreshing v2 (1)");
  assert.deepEqual(p.built, ["loading", "data"]);
  p.selected.set(false);
  p.built.length = 0;
  deliver(1, 2, 4, [6]);
  assert.deepEqual(p.built, []);
  assert.equal(p.root.children.length, 0);
  p.selected.set(true);
  assert.equal(p.control().actions.value(), "failed v2 (1)");
  assert.deepEqual(p.built, ["failed", "data"]);
  const [status, content] = p.root.children[0].children;
  assert.ok(status.children[0].children.some(node => node.tagName === "button"));
  assert.equal(content.children[0].textContent, "6");
  assert.deepEqual(requests, [[1, 10]]);
  p.window.dispose();
});

test("cold loading and retry stay real; windows with the same target have independent owners", () => {
  const { mount, deliver, opened, closed, requests } = queryPages();
  const a = mount("first", true), b = mount("second", false);
  assert.deepEqual(a.built, ["loading"]);
  assert.equal(a.control().actions.value(), "loading v1");
  a.selected.set(false);
  deliver(1, 1, 4);
  deliver(2, 1, 2, [7]);
  assert.deepEqual(a.built, ["loading"]);
  assert.equal(a.control(), undefined);
  a.selected.set(true);
  assert.deepEqual(a.built, ["loading", "failed"]);
  assert.equal(a.control().actions.value(), "failed v1");
  const descendants = node => node.children.flatMap(child => [child, ...descendants(child)]);
  const retry = descendants(a.root).find(n => n.tagName === "button");
  retry.dispatch("click");
  assert.equal(a.control().actions.value(), "loading v2");
  assert.deepEqual(requests, [[1, 10], [2, 10], [1, 10]]);
  a.selected.set(false);
  assert.equal(a.root.children.length, 0);
  a.window.dispose();
  assert.deepEqual(closed, [1]);
  b.selected.set(true);
  assert.deepEqual(b.built, ["data"]);
  assert.equal(b.control().actions.value(), "ready v1 (1)");
  assert.deepEqual(opened, ["first", "second"]);
  b.window.dispose();
  assert.deepEqual(closed, [1, 2]);
  assert.equal(b.control(), undefined);
});

test("the unanswered header precedes progress and retry; the answered layout owns its own navigation", () => {
  const { mount, deliver, opened, requests, closed } = queryPages();
  const p = mount("main", true, { header: true });
  const query = p.root.children[0], control = p.control();
  const [header, status] = query.children;
  assert.equal(query.children.length, 2);
  assert.equal(header.getAttribute("data-bern-target"), "page.view");
  assert.equal(status.children[0].getAttribute("role"), "status");
  assert.deepEqual(p.built, ["header", "loading"]);

  deliver(1, 1, 4);
  assert.equal(query.children[0], header);
  const error = status.children[0];
  assert.equal(error.getAttribute("role"), "alert");
  error.children.find(n => n.tagName === "button").dispatch("click");
  assert.equal(control.actions.value(), "loading v2");
  assert.deepEqual(p.built, ["header", "loading", "failed", "loading"]);

  deliver(1, 2, 2, [6]);
  const content = query.children[1];
  const nav = content.children[0];
  assert.equal(nav.getAttribute("data-bern-target"), "page.view");
  assert.equal(query.contains(header), false);
  assert.equal(content.children[1].textContent, "6");
  assert.equal(p.controls("view").length, 1);
  deliver(1, 3, 3, [6]);
  deliver(1, 3, 4, [6]);
  assert.equal(content.children[0], nav);
  assert.equal(p.control(), control);
  assert.deepEqual(p.built, ["header", "loading", "failed", "loading", "data", "loading", "failed"]);

  p.controls("view")[0].actions.activate();
  assert.equal(p.controls("view").length, 0);
  assert.equal(p.control(), undefined);
  assert.equal(p.root.children.length, 0);
  p.built.length = 0;
  deliver(1, 4, 2, []);
  deliver(1, 3, 4); // late cold failure cannot replace the empty answer
  assert.deepEqual(p.built, []);
  p.selected.set(true);
  assert.deepEqual(p.built, ["empty"]);
  assert.equal(p.controls("view").length, 0);
  assert.deepEqual(opened, ["main"]);
  assert.deepEqual(requests, [[1, 10], [1, 10]]);
  p.window.dispose();
  assert.deepEqual(closed, [1]);
});

test("an absent optional value is a previous answer, not a first failure", () => {
  const { mount, deliver } = queryPages({ optional: true });
  const p = mount("main", false, { header: true });
  deliver(1, 1, 2, null);
  p.selected.set(true);
  assert.deepEqual(p.built, ["empty"]);
  deliver(1, 2, 3, null);
  deliver(1, 2, 4, null); // hasPrevious = 1, but the decoded answer is null
  assert.equal(p.controls("view").length, 0);
  assert.ok(!p.built.includes("header") && !p.built.includes("data"));
  deliver(1, 3, 4); // hasPrevious = 0
  assert.equal(p.controls("view").length, 1);
  assert.equal(p.root.children[0].children[0].getAttribute("data-bern-target"), "page.view");
  p.controls("view")[0].actions.activate();
  assert.equal(p.root.children.length, 0);
  assert.equal(p.control(), undefined);
  p.window.dispose();
});

/// An `<img>` of `url` in a scope of its own, with what a test does to it:
/// `failAsked` is the browser failing a try and `fetch` answering why.
function picture(env, url = "https://pictures.test/a.png") {
  const { B, F, Element, fetches, timers } = env;
  const settle = () => new Promise((done) => setImmediate(done));
  const root = new Element("root");
  const scope = new B.Scope();
  B.within(scope, () => F.Image(root, {}, { url: () => url, width: 24, height: 24 }));
  const image = root.childNodes[0];
  // Tries after the first, which `F.Image` began.
  const tries = [];
  Object.defineProperty(image, "src", { get: () => tries.at(-1), set: (value) => tries.push(value) });
  return {
    image, scope, tries, settle,
    /// The next wait: the one timer left running.
    wait() { const live = timers.filter((one) => !one.cancelled && !one.done); assert.equal(live.length, 1); return live[0]; },
    run(timer) { timer.done = true; timer.callback(); },
    async failAsked(...answers) {
      image.dispatch("error");
      for (const answer of answers) {
        const asked = fetches.shift();
        assert.equal(asked.url, url);
        if (answer instanceof Error) asked.reject(answer);
        else asked.resolve(answer);
        await settle();
      }
    },
  };
}

const answer = (status, type = "text/html") => ({
  status, ok: status >= 200 && status < 300, headers: { get: () => type },
});
const unreachable = new TypeError("failed");

test("preview creates only rows fitting the viewport and releases rows when it shrinks", () => {
  const { B, Element, flushMicrotasks, resizeObservers } = runtime();
  const scope = new B.Scope();
  const root = new Element("div");
  const items = B.cell(Array.from({ length: 1000 }, (_, id) => ({ id })));
  const active = new Set(), created = [];
  B.within(scope, () => B.PreviewList(root, {}, {
    items: () => items.get(), key: item => item.id, itemHeight: 97, gap: 10, moreHeight: 22,
  }, (parent, ctx, item) => {
    const id = item().id;
    active.add(id); created.push(id);
    parent.append(new Element("img"));
    B.onCleanup(() => active.delete(id));
  }));
  const preview = root.children[0];
  const more = preview.children[1];
  const observer = resizeObservers.find(one => one.targets.has(preview));
  const resize = (height) => { observer.callback([{ contentRect: { height } }]); flushMicrotasks(); };
  assert.equal(active.size, 0, "unmeasured previews must not request images");
  resize(650);
  assert.deepEqual([...active], [0, 1, 2, 3, 4]);
  assert.equal(more.textContent, "+995");
  resize(900);
  assert.equal(active.size, 8);
  assert.equal(created.length, 8, "kept rows retain their identity");
  resize(300);
  assert.deepEqual([...active], [0, 1]);
  assert.equal(more.textContent, "+998");
  items.set(items.get().slice(0, 3)); flushMicrotasks();
  resize(311);
  assert.equal(active.size, 3);
  assert.equal(more.hidden, true, "no badge or reserved gap when everything fits");
  items.set([]); flushMicrotasks();
  assert.equal(active.size, 0);
  assert.equal(more.hidden, true);
  scope.dispose();
  assert.equal(observer.disconnected, true);
});

test("a watch runs when rendered and when its value changes, not when it is set equal", () => {
  const { B, Element, flushMicrotasks } = runtime();
  const scope = new B.Scope();
  const chosen = B.cell(["a"]);
  const seen = [];
  B.within(scope, () => B.Watch(new Element("div"), {}, { value: () => chosen.get() }, () => seen.push(chosen.get().join())));
  flushMicrotasks();
  assert.deepEqual(seen, ["a"]);
  chosen.set(["a", "b"]); flushMicrotasks();
  assert.deepEqual(seen, ["a", "a,b"]);
  chosen.set(["a", "b"]); flushMicrotasks();
  assert.deepEqual(seen, ["a", "a,b"], "an equal value is no change");
  const opened = B.cell(1n);
  const ids = [];
  B.within(scope, () => B.Watch(new Element("div"), {}, { value: () => opened.get() }, () => ids.push(opened.get())));
  opened.set(1n); flushMicrotasks();
  opened.set(2n); flushMicrotasks();
  assert.deepEqual(ids, [1n, 2n], "64-bit numbers compare by value");
  scope.dispose();
  chosen.set([]); flushMicrotasks();
  assert.deepEqual(seen, ["a", "a,b"], "a removed watch runs no more");
});

test("a notice shows again for a new key or text, not when what it reads changes otherwise", () => {
  const { F, B, Element, flushMicrotasks } = runtime();
  const scope = new B.Scope();
  const holder = new Element("div");
  holder.querySelector = () => holder.children[0] ?? null;
  const state = B.cell({ notice: "Installed", key: 1n, position: 0 });
  B.within(scope, () => F.Toast(new Element("div"), { win: { element: holder } }, {
    content: () => state.get().notice,
    key: () => state.get().key,
  }));
  flushMicrotasks();
  const shown = () => holder.children[0].children.length;
  assert.equal(shown(), 1);
  const first = holder.children[0].children[0];
  state.set({ notice: "Installed", key: 1n, position: 1 }); flushMicrotasks();
  assert.equal(holder.children[0].children[0], first, "the same notice stays as it is");
  state.set({ notice: "Installed", key: 2n, position: 2 }); flushMicrotasks();
  assert.notEqual(holder.children[0].children[0], first, "a new key shows it again");
  scope.dispose();
});

test("a spinning element turns while its condition holds and stops where it is", () => {
  const { B, F, Element, flushMicrotasks } = runtime();
  const scope = new B.Scope();
  const on = B.cell(false);
  const node = new Element("div");
  B.within(scope, () => F.spin(node, () => on.get(), -15));
  flushMicrotasks();
  assert.equal(node.style.animation, "bern-spin 15s linear infinite reverse", "counterclockwise below zero");
  assert.equal(node.style.animationPlayState, "paused");
  on.set(true); flushMicrotasks();
  assert.equal(node.style.animationPlayState, "running");
  on.set(false); flushMicrotasks();
  assert.equal(node.style.animationPlayState, "paused", "it stops where it is");
  scope.dispose();
});

test("a glowing element lights under the pointer, even beneath other elements", () => {
  const { B, F, Element, document, frames } = runtime();
  const scope = new B.Scope();
  const node = new Element("div");
  node.rect = { left: 10, top: 20, width: 200, height: 100 };
  B.within(scope, () => F.glow(node, 1.05, 0.22));
  const send = (type, x, y, more = {}) => {
    (document.listeners[type] ?? []).forEach((listener) => listener({ type, pointerType: "mouse", clientX: x, clientY: y, buttons: 0, ...more }));
    while (frames.length) frames.shift()();
  };
  const light = () => node.children.find((child) => child.classes.has("bern-glow-light"));
  send("pointermove", 60, 50);
  assert.ok(light(), "the light goes inside the element");
  assert.ok(light().classes.has("bern-lit"));
  assert.equal(light().style["--bern-glow-x"], "50px");
  assert.equal(light().style["--bern-glow-y"], "30px");
  assert.equal(light().style["--bern-glow-radius"], "105px", "1.05 times the shorter side");
  assert.equal(light().style["--bern-glow-opacity"], "0.22");
  send("pointermove", 300, 50);
  assert.ok(!light().classes.has("bern-lit"), "dark once the pointer leaves");
  send("pointerdown", 60, 50, { pointerType: "touch", buttons: 1 });
  assert.ok(light().classes.has("bern-lit"), "a finger lights it while it presses");
  send("pointerup", 60, 50, { pointerType: "touch" });
  assert.ok(!light().classes.has("bern-lit"), "and not after");
  scope.dispose();
  assert.ok(!light(), "the light goes with the element");
});

test("a blurred element keeps its style's shadow and is cut to its box", () => {
  const { B, F, Element, resizeObservers } = runtime();
  const scope = new B.Scope();
  const node = new Element("div");
  // As a style leaves it: the shadow in the filter and kept apart for the blur.
  node.bernShadow = node.style.filter = "drop-shadow(0 2px 6px rgb(0 0 0 / 0.2))";
  let clipWrites = 0;
  let clipValue = "";
  Object.defineProperty(node.style, "clipPath", {
    get() { return clipValue; },
    set(v) { clipWrites += 1; clipValue = v; },
    configurable: true,
    enumerable: true,
  });
  B.within(scope, () => F.blur(node, 28));
  assert.equal(node.style.filter, "drop-shadow(0 2px 6px rgb(0 0 0 / 0.2)) blur(28px)");
  const observer = resizeObservers.at(-1);
  observer.callback([]);
  assert.equal(node.style.clipPath, "inset(0 round 0px)");
  assert.equal(clipWrites, 1);
  // Repeated ResizeObserver ticks with unchanged corner radius do not rewrite clipPath.
  observer.callback([]);
  assert.equal(clipWrites, 1);
  node.style.borderRadius = "12px";
  observer.callback([]);
  assert.equal(node.style.clipPath, "inset(0 round 12px)");
  assert.equal(clipWrites, 2);
  scope.dispose();
});

test("dynamic blur on layout containers avoids clip-path, stabilizes compositor layer, and quantizes radius", () => {
  const { B, F, Element, resizeObservers } = runtime();
  const scope = new B.Scope();
  const stack = new Element("div");
  stack.className = "bern-stack bern-vstack";
  stack.style.transform = "scale(1.05)";
  const radius = B.cell(1.23);
  const observersBefore = resizeObservers.length;
  let filterWrites = 0;
  let filterValue = "";
  Object.defineProperty(stack.style, "filter", {
    get() { return filterValue; },
    set(v) { filterWrites += 1; filterValue = v; },
    configurable: true,
    enumerable: true,
  });
  B.within(scope, () => F.blur(stack, () => radius.get()));
  assert.equal(resizeObservers.length, observersBefore, "dynamic layout blur does not register a clip-path ResizeObserver");
  assert.equal(stack.style.clipPath, undefined);
  assert.equal(stack.style.willChange, "filter");
  assert.equal(stack.style.isolation, "isolate");
  assert.equal(stack.style.transform, "scale(1.05)", "blur never overwrites transform");
  assert.equal(stack.style.filter, "blur(1.25px)", "radius quantizes to 0.05px steps");
  assert.equal(filterWrites, 1);

  // Tiny sub-step delta that quantizes to the same value does not rewrite filter.
  radius.set(1.24);
  assert.equal(stack.style.filter, "blur(1.25px)");
  assert.equal(filterWrites, 1);

  // Near-zero radius clears the blur term while preserving compositor hints.
  radius.set(0.01);
  assert.equal(stack.style.filter, "");
  assert.equal(stack.style.willChange, "filter");
  assert.equal(filterWrites, 2);

  // Existing willChange hints are preserved rather than replaced.
  const preserved = new Element("div");
  preserved.className = "bern-layers";
  preserved.style.willChange = "transform";
  preserved.style.isolation = "auto";
  B.within(scope, () => F.blur(preserved, () => 2));
  assert.equal(preserved.style.willChange, "transform, filter");
  assert.equal(preserved.style.isolation, "auto", "existing isolation is preserved");
  assert.equal(preserved.style.clipPath, undefined);

  // Static unstyled layout containers skip clip-path; bounded cards and images keep it.
  const unstyledStatic = new Element("div");
  unstyledStatic.className = "bern-stack bern-vstack";
  const beforeStatic = resizeObservers.length;
  B.within(scope, () => F.blur(unstyledStatic, 6));
  assert.equal(resizeObservers.length, beforeStatic);
  assert.equal(unstyledStatic.style.clipPath, undefined);

  const styledCard = new Element("div");
  styledCard.className = "bern-stack bern-styled-look";
  styledCard.style.borderRadius = "10px";
  B.within(scope, () => F.blur(styledCard, 6));
  assert.equal(resizeObservers.length, beforeStatic + 1);
  resizeObservers.at(-1).callback([]);
  assert.equal(styledCard.style.clipPath, "inset(0 round 10px)");

  const img = new Element("img");
  B.within(scope, () => F.blur(img, () => 4));
  assert.equal(resizeObservers.length, beforeStatic + 2, "dynamic blur on images still clips blur bleed");
  assert.equal(img.style.willChange, "filter");
  resizeObservers.at(-1).callback([]);
  assert.equal(img.style.clipPath, "inset(0 round 0px)");

  scope.dispose();
});

test("the interface language follows the browser's preferences in order", () => {
  const { B, navigator } = runtime();
  const choose = (languages, supported) => {
    Object.assign(navigator, { languages, language: languages[0] });
    return B.chooseLanguage(supported, "en");
  };
  assert.equal(choose(["de-DE", "en"], ["en", "de"]), "de", "an earlier language wins over a later exact match");
  assert.equal(choose(["zh-CN", "en"], ["en", "zh-Hans"]), "zh-Hans");
  assert.equal(choose(["zh-TW", "en"], ["en", "zh-Hans", "zh-Hant"]), "zh-Hant");
  assert.equal(choose(["pt-BR", "en"], ["pt", "pt-BR"]), "pt-BR", "an exact match still wins within one language");
  assert.equal(choose(["EN-us"], ["fr", "en-US"]), "en-US");
  assert.equal(choose(["ja"], ["de", "fr"]), "en");
});

test("transparent surfaces and plain controls shadow their content while filled controls keep box shadows", () => {
  const { B, F, Element } = runtime();
  for (const className of ["bern-layers", "bern-button-plain", "bern-icon-button", "bern-icon-button bern-icon-button-prominent", "bern-button"]) {
    const node = new Element("div");
    node.className = className;
    const scope = new B.Scope();
    B.within(scope, () => F.applyStyle(node, {
      base: { shadow: [3, 1, 0.9] },
      hover: { background: { role: "fill.subtle" } },
    }));
    const content = ["bern-layers", "bern-button-plain", "bern-icon-button"].includes(className);
    assert.equal(node.style.filter, content ? "drop-shadow(0 1px 3px rgb(0 0 0 / 0.9))" : "");
    assert.equal(node.style.boxShadow, content ? "" : "0 1px 3px rgb(0 0 0 / 0.9)");
    node.dispatch("pointerenter", { pointerType: "mouse" });
    assert.equal(node.style.filter, "");
    assert.equal(node.style.boxShadow, "0 1px 3px rgb(0 0 0 / 0.9)");
    node.dispatch("pointerleave");
    assert.equal(node.style.filter, content ? "drop-shadow(0 1px 3px rgb(0 0 0 / 0.9))" : "");
    scope.dispose();
  }
});

test("neutral sidebar selection pairs text with its replacement fill through hover and selection changes", () => {
  const { B, F, Element } = runtime();
  const row = new Element("div");
  row.className = "bern-sidebar-item";
  const selected = B.cell(false);
  const scope = new B.Scope();
  B.within(scope, () => F.applyStyle(row, {
    base: {},
    selected: { fill: { role: "fill.strong" } },
    hover: { background: { role: "fill.subtle" } },
  }, { selected: () => selected.get() }));
  const hover = (value) => row.events[value ? "pointerenter" : "pointerleave"][0]({ pointerType: "mouse" });
  assert.equal(row.style.color, "");
  hover(true);
  assert.equal(row.style.background, "var(--bern-fill-subtle)");
  assert.equal(row.style.color, "var(--bern-text-primary)");
  selected.set(true);
  assert.equal(row.style.background, "var(--bern-fill-strong)");
  assert.equal(row.style.color, "var(--bern-text-primary)");
  assert.ok(row.classes.has("bern-styled-foreground"));
  hover(false);
  assert.equal(row.style.color, "var(--bern-text-primary)");
  selected.set(false);
  assert.equal(row.style.background, "");
  assert.equal(row.style.color, "");
  assert.equal(row.classes.has("bern-styled-foreground"), false);
  scope.dispose();
  const css = readFileSync(new URL("../templates/bern.css", import.meta.url), "utf8");
  assert.match(css, /\.bern-sidebar-item\[aria-selected="true"\] \.bern-icon,[^{]+\{[^}]*color:\s*inherit;/);
});

test("fill pairing preserves accent selections and an explicit foreground", () => {
  const { B, F, Element } = runtime();
  for (const [fill, expected] of [
    ["fill.subtle", "text-primary"], ["fill.strong", "text-primary"],
    ["surface.canvas", "text-primary"], ["surface.panel", "text-primary"], ["surface.raised", "text-primary"],
    ["accent", "on-accent"], ["selection.background", "selection-foreground"],
  ]) {
    const row = new Element("div");
    const scope = new B.Scope();
    B.within(scope, () => F.applyStyle(row, { base: {}, selected: { fill: { role: fill } } }, { selected: () => true }));
    assert.equal(row.style.color, `var(--bern-${expected})`, fill);
    scope.dispose();
  }
  const row = new Element("div");
  const scope = new B.Scope();
  B.within(scope, () => F.applyStyle(row, {
    base: { foreground: { role: "text.secondary" } },
    selected: { fill: { role: "fill.strong" } },
  }, { selected: () => true }));
  assert.equal(row.style.color, "var(--bern-text-secondary)");
  scope.dispose();
});

test("template images derive their missing side from the source aspect ratio", () => {
  const { B, F, Element, probes } = runtime();
  const root = new Element("root");
  const size = B.cell(84);
  const scope = new B.Scope();
  B.within(scope, () => F.Image(root, {}, { rendering: "template", height: () => size.get(), url: () => "wordmark.png", fit: "fill" }));
  const image = root.childNodes[0];
  probes[0].load(600, 100);
  assert.equal(image.style.width, "504px");
  assert.equal(image.style.height, "84px");
  assert.equal(image.style.maskSize, "100% 100%");
  size.set(72);
  assert.equal(image.style.width, "432px");
  assert.equal(image.style.height, "72px");
  scope.dispose();
  assert.equal(probes[0].onload, null);
  const css = readFileSync(new URL("../templates/features.css", import.meta.url), "utf8");
  assert.match(css, /\.bern-image-template\s*\{[^}]*background:\s*currentColor/);
});

test("a picture the network failed is tried again, each wait longer, then rests until the network changes", async () => {
  const env = runtime();
  const shown = picture(env);
  const tries = [];
  for (const expected of [1, 2, 4, 8, 16, 32]) {
    await shown.failAsked(unreachable);
    const wait = shown.wait();
    assert.ok(wait.delay >= expected * 750 && wait.delay <= expected * 1250, `${wait.delay} for ${expected}`);
    shown.run(wait);
    tries.push(shown.tries.length);
    assert.equal(shown.tries.at(-1), "https://pictures.test/a.png");
  }
  assert.deepEqual(tries, [1, 2, 3, 4, 5, 6]);
  await shown.failAsked(unreachable);
  assert.equal(env.timers.filter((one) => !one.cancelled && !one.done).length, 0, "it rests");
  env.listeners.online[0]();
  assert.equal(shown.tries.length, 7);
  shown.image.dispatch("load");
  assert.equal(env.timers.filter((one) => !one.cancelled && !one.done).length, 0, "a picture that came is left alone");
  shown.scope.dispose();
});

test("a page shown again tries at once what it put off", async () => {
  const env = runtime();
  const shown = picture(env);
  await shown.failAsked(unreachable);
  env.document.hidden = true;
  for (const callback of env.document.listeners.visibilitychange) callback();
  assert.equal(shown.tries.length, 0);
  env.document.hidden = false;
  for (const callback of env.document.listeners.visibilitychange) callback();
  assert.equal(shown.tries.length, 1);
  shown.scope.dispose();
});

test("a server that cannot answer now is asked again, and one that refused is not", async () => {
  for (const status of [408, 429, 500, 503]) {
    const env = runtime();
    const shown = picture(env);
    await shown.failAsked(answer(status));
    shown.run(shown.wait());
    assert.equal(shown.tries.length, 1, `after ${status}`);
    shown.scope.dispose();
  }
  for (const refusal of [answer(404), answer(403), answer(200)]) {
    const env = runtime();
    const shown = picture(env);
    await shown.failAsked(refusal);
    assert.equal(env.timers.filter((one) => !one.cancelled).length, 0);
    shown.scope.dispose();
    // Nor by a view that appears later, until the network changes.
    const later = picture(env);
    await later.settle();
    assert.equal(env.timers.filter((one) => !one.cancelled).length, 0);
    assert.equal(later.image.src, undefined);
    env.listeners.online[0]();
    assert.equal(later.tries.length, 1);
    later.scope.dispose();
  }
});

test("a picture that came broken is tried again", async () => {
  const env = runtime();
  const shown = picture(env);
  await shown.failAsked(answer(200, "image/png"));
  shown.run(shown.wait());
  assert.equal(shown.tries.length, 1);
  shown.scope.dispose();
});

test("a try that shows nothing counts as failed, unless the picture has begun to come", async () => {
  const env = runtime();
  const shown = picture(env);
  const first = shown.wait();
  assert.equal(first.delay, 15000);
  shown.image.attributes.src = "https://pictures.test/a.png";
  shown.run(first);
  assert.equal(shown.image.attributes.src, undefined, "the stalled read is let go");
  const wait = shown.wait();
  assert.ok(wait.delay >= 750 && wait.delay <= 1250);
  shown.run(wait);
  assert.equal(shown.tries.length, 1);
  // Each try has longer: a slow network is not a stalled one.
  const second = shown.wait();
  assert.equal(second.delay, 30000);
  shown.image.naturalWidth = 300;
  shown.image.attributes.src = "https://pictures.test/a.png";
  shown.run(second);
  assert.equal(shown.image.attributes.src, "https://pictures.test/a.png");
  assert.equal(env.timers.filter((one) => !one.cancelled && !one.done).length, 0);
  shown.scope.dispose();
});

test("a view that leaves stops trying, and one that appears starts over at once", async () => {
  const env = runtime();
  const shown = picture(env);
  await shown.failAsked(unreachable);
  const wait = shown.wait();
  shown.scope.dispose();
  assert.equal(wait.cancelled, true);
  env.listeners.online?.[0]();
  assert.equal(shown.tries.length, 0);
  const again = picture(env);
  assert.equal(again.wait().delay, 15000, "its first try is under way");
  again.scope.dispose();
});

test("a view that leaves while the reason is asked for does not try again", async () => {
  const env = runtime();
  const shown = picture(env);
  shown.image.dispatch("error");
  shown.scope.dispose();
  env.fetches.shift().resolve(answer(503));
  await shown.settle();
  assert.equal(env.timers.filter((one) => !one.cancelled && !one.done).length, 0);
});

test("only a download is tried again", async () => {
  const env = runtime();
  const shown = picture(env, "blob:page/1");
  shown.image.dispatch("error");
  await shown.settle();
  assert.equal(env.fetches.length, 0);
  assert.equal(env.timers.filter((one) => !one.cancelled).length, 0);
  shown.scope.dispose();
});

test("a template whose picture failed shows it once a later try brings it", async () => {
  const { B, F, Element, probes, fetches, timers } = runtime();
  const root = new Element("root");
  const scope = new B.Scope();
  B.within(scope, () => F.Image(root, {}, { rendering: "template", width: 24, height: 24, aspect: 1, url: () => "https://pictures.test/a.png" }));
  const node = root.childNodes[0];
  assert.match(node.style.maskImage, /a\.png/);
  probes[0].dispatch("error");
  assert.equal(node.style.maskImage, "none");
  fetches.shift().resolve(answer(503));
  await new Promise((done) => setImmediate(done));
  const wait = timers.filter((one) => !one.cancelled).at(-1);
  wait.callback();
  probes[0].load(10, 10);
  assert.match(node.style.maskImage, /a\.png/);
  scope.dispose();
});

test("a fill waits for its picture through failed tries", async () => {
  const { F, probes, fetches, timers } = runtime();
  assert.equal(F.averageColor("https://pictures.test/a.png"), null);
  const image = probes[0];
  assert.equal(image.src, "https://pictures.test/a.png");
  image.src = "";
  image.dispatch("error");
  fetches.shift().resolve(answer(503));
  await new Promise((done) => setImmediate(done));
  timers.filter((one) => !one.cancelled).at(-1).callback();
  assert.equal(image.src, "https://pictures.test/a.png");
});

test("pictures with a dark one show it where they are dark, once laid out", () => {
  const { B, F, Element, resizeObservers } = runtime();
  const root = new Element("root");
  const scope = new B.Scope();
  B.within(scope, () => F.Image(root, {}, { source: "logo.png", darkSource: "logo.dark.png", width: 24, height: 24 }));
  const image = root.childNodes[0];
  // Its appearance is not known before it is laid out in the page.
  assert.equal(image.src, undefined);
  const observer = resizeObservers.find((one) => one.targets.has(image));
  observer.callback([]);
  assert.match(image.src, /logo\.png$/);
  image.style.colorScheme = "dark";
  F.themeTick.set(F.themeTick.peek() + 1);
  assert.match(image.src, /logo\.dark\.png$/);
  image.style.colorScheme = "light";
  F.themeTick.set(F.themeTick.peek() + 1);
  assert.match(image.src, /logo\.png$/);
  scope.dispose();
  assert.equal(observer.disconnected, true);
});

test("content capsules are the standard button and keep their children", () => {
  const { B, F, Element } = runtime();
  const root = new Element("root");
  const height = B.cell(30);
  const enabled = B.cell(true);
  const scope = new B.Scope();
  const child = new Element("span");
  let activations = 0;
  B.within(scope, () => F.ContentButton(root, { comp: "demo" }, {
    id: "capsule", label: () => "Enable", shape: "capsule", height: () => height.get(), enabled: () => enabled.get(),
  }, () => activations++, (node) => node.append(child)));
  B.within(scope, () => F.ContentButton(root, { comp: "demo" }, {
    id: "plain", label: () => "Open", height: () => height.get(),
  }, () => {}, () => {}));
  const [button, plain] = root.childNodes;
  // The web has no capsule buttons: the standard one, at its own height.
  assert.ok(button.classes.has("bern-control-capsule"));
  assert.equal(button.style.borderRadius, undefined);
  assert.equal(button.style.height, undefined);
  assert.equal(button.childNodes[0], child);
  assert.equal(button.attributes["aria-label"], "Enable");
  // Any other content button takes the height it declares.
  assert.equal(plain.style.height, "30px");
  height.set(42);
  enabled.set(false);
  assert.equal(plain.style.height, "42px");
  assert.equal(button.disabled, true);
  const control = B.controlEntries().find((entry) => entry.target() === "demo.capsule");
  control.actions.activate();
  assert.equal(activations, 1);
  scope.dispose();
  assert.equal(B.controlEntries().length, 0);
});

test("an icon-only tab shows its icon alone, named by its label", () => {
  const { B, Element } = runtime();
  const root = new Element("root");
  const selection = B.cell("about");
  const label = B.cell("About");
  const scope = new B.Scope();
  B.within(scope, () => B.Tabs(root, {}, { selection }, (p, ctx) => {
    B.Tab(p, ctx, { value: "about", name: "about", label: () => label.get(), icon: "info.circle", iconOnly: true, build: () => {} });
    B.Tab(p, ctx, { value: "keys", name: "keys", label: () => "Shortcuts", icon: null, build: () => {} });
  }));
  const [about, keys] = root.childNodes[0].childNodes[0].children;
  assert.ok(about.classes.has("bern-tab-icon-only"));
  assert.deepEqual(about.childNodes.map((child) => child.tagName), ["svg"]);
  assert.equal(about.attributes["aria-label"], "About");
  assert.equal(about.attributes.title, "About");
  label.set("Info");
  assert.equal(about.attributes["aria-label"], "Info");
  assert.equal(about.attributes.title, "Info");
  assert.ok(!keys.classes.has("bern-tab-icon-only"));
  assert.equal(keys.attributes["aria-label"], undefined);
  assert.deepEqual(keys.childNodes.map((child) => child.textContent), ["Shortcuts"]);
  scope.dispose();
});

test("declared sidebar widths stay overridable by compact layout CSS", () => {
  const { B, F, Element } = runtime();
  const root = new Element("root");
  const width = B.cell(224);
  F.SplitView(root, {}, { selection: B.cell(0), width: () => width.get(), titled: () => false }, () => {}, () => {});
  const sidebar = root.childNodes[0].childNodes[0];
  assert.equal(sidebar.style.width, undefined);
  assert.equal(sidebar.style["--bern-sidebar-width"], "224px");
  width.set(260);
  assert.equal(sidebar.style["--bern-sidebar-width"], "260px");
  const css = readFileSync(new URL("../templates/bern.css", import.meta.url), "utf8") + readFileSync(new URL("../templates/features.css", import.meta.url), "utf8");
  assert.match(css, /width:\s*var\(--bern-sidebar-width/);
  assert.match(css, /@container\s*\(max-width:\s*767px\)\s*\{\s*\.bern-sidebar\s*\{\s*width:\s*100%/);
  // A declared width is exact and has nothing to drag.
  assert.deepEqual(root.childNodes[0].children.map((child) => child.className), ["bern-sidebar", "bern-detail"]);
  assert.doesNotMatch(css.match(/\n\.bern-sidebar \{[^}]*\}/)[0], /min-width|max-width/);
});

test("a sidebar of no declared width drags and steps between 200 and 320", () => {
  const { B, F, Element } = runtime();
  const root = new Element("root");
  F.SplitView(root, {}, { selection: B.cell(0), titled: () => false }, () => {}, () => {});
  const split = root.childNodes[0];
  const [sidebar, handle] = split.children;
  assert.equal(handle.className, "bern-split-handle");
  assert.equal(handle.attributes.role, "separator");
  assert.equal(handle.attributes.tabindex, "0");
  assert.equal(handle.attributes["aria-orientation"], "vertical");
  assert.equal(handle.attributes["aria-label"], "bern.navigation.sidebar");
  assert.equal(handle.attributes["aria-controls"], sidebar.attributes.id);
  assert.deepEqual([handle.attributes["aria-valuemin"], handle.attributes["aria-valuenow"], handle.attributes["aria-valuemax"]], ["200", "232", "320"]);
  assert.equal(sidebar.style["--bern-sidebar-width"], "232px");

  // A pointer drags it from where it was pressed, held to the range.
  assert.equal(handle.dispatch("pointerdown", { button: 2, clientX: 232, pointerId: 1 }), false, "only the main button drags");
  assert.equal(handle.dispatch("pointerdown", { button: 0, clientX: 232, pointerId: 7 }), true);
  assert.equal(handle.captured, 7);
  assert.equal(split.classes.has("bern-split-resizing"), true);
  handle.dispatch("pointermove", { clientX: 290.4 });
  assert.equal(sidebar.style["--bern-sidebar-width"], "290px");
  assert.equal(handle.attributes["aria-valuenow"], "290");
  handle.dispatch("pointermove", { clientX: 900 });
  assert.equal(sidebar.style["--bern-sidebar-width"], "320px");
  handle.dispatch("pointermove", { clientX: -50 });
  assert.equal(sidebar.style["--bern-sidebar-width"], "200px");
  handle.dispatch("pointermove", { clientX: 270 });
  handle.dispatch("lostpointercapture");
  assert.equal(split.classes.has("bern-split-resizing"), false);
  handle.dispatch("pointermove", { clientX: 300 });
  assert.equal(sidebar.style["--bern-sidebar-width"], "270px", "released, it no longer follows the pointer");

  // The arrow keys step it by 10, Home and End take it to either end.
  const key = (name) => handle.dispatch("keydown", { key: name });
  assert.equal(key("ArrowRight"), true);
  assert.equal(handle.attributes["aria-valuenow"], "280");
  key("ArrowLeft");
  key("ArrowLeft");
  assert.equal(handle.attributes["aria-valuenow"], "260");
  key("End");
  key("ArrowRight");
  assert.equal(handle.attributes["aria-valuenow"], "320");
  key("Home");
  key("ArrowLeft");
  assert.equal(handle.attributes["aria-valuenow"], "200");
  assert.equal(key("Tab"), false, "other keys pass through");

  // Right to left, the sidebar is on the right and grows to the left.
  split.style.direction = "rtl";
  key("ArrowLeft");
  assert.equal(handle.attributes["aria-valuenow"], "210");
  handle.dispatch("pointerdown", { button: 0, clientX: 500, pointerId: 2 });
  handle.dispatch("pointermove", { clientX: 450 });
  assert.equal(sidebar.style["--bern-sidebar-width"], "260px");

  const css = readFileSync(new URL("../templates/bern.css", import.meta.url), "utf8");
  assert.match(css, /\.bern-split-handle \{[^}]*cursor:\s*col-resize/);
  assert.match(css, /\.bern-split-handle:focus-visible::after \{[^}]*background:\s*var\(--bern-focus-indicator\)/);
});

test("Sidebar(persist_width: true) saves and restores dragged width via localStorage safely", () => {
  const bag = new Map();
  const storage = {
    getItem: (k) => (bag.has(k) ? bag.get(k) : null),
    setItem: (k, v) => { bag.set(k, String(v)); },
  };
  {
    const { B, F, Element } = runtime("", { localStorage: storage });
    const root = new Element("root");
    F.SplitView(
      root,
      { win: "main" },
      { selection: B.cell(0), titled: () => false, persistWidth: true, persistKey: "nav" },
      () => {},
      () => {},
    );
    const [sidebar, handle] = root.childNodes[0].children;
    assert.equal(sidebar.style["--bern-sidebar-width"], "232px");
    handle.dispatch("pointerdown", { button: 0, clientX: 232, pointerId: 1 });
    handle.dispatch("pointermove", { clientX: 280 });
    handle.dispatch("lostpointercapture");
    assert.equal(sidebar.style["--bern-sidebar-width"], "280px");
    assert.equal(bag.get("bern.sidebarWidth.main.nav"), "280");
    handle.dispatch("keydown", { key: "ArrowRight" });
    assert.equal(bag.get("bern.sidebarWidth.main.nav"), "290");
  }
  // Remount restores saved width and clamps out-of-range values.
  {
    const { B, F, Element } = runtime("", { localStorage: storage });
    const root = new Element("root");
    F.SplitView(
      root,
      { win: "main" },
      { selection: B.cell(0), titled: () => false, persistWidth: true, persistKey: "nav" },
      () => {},
      () => {},
    );
    assert.equal(root.childNodes[0].children[0].style["--bern-sidebar-width"], "290px");
  }
  bag.set("bern.sidebarWidth.main.nav", "999");
  {
    const { B, F, Element } = runtime("", { localStorage: storage });
    const root = new Element("root");
    F.SplitView(
      root,
      { win: "main" },
      { selection: B.cell(0), titled: () => false, persistWidth: true, persistKey: "nav" },
      () => {},
      () => {},
    );
    assert.equal(root.childNodes[0].children[0].style["--bern-sidebar-width"], "320px");
  }
  // Private browsing / throwing localStorage degrades safely without throwing.
  const brokenStorage = {
    getItem() { throw new Error("SecurityError"); },
    setItem() { throw new Error("QuotaExceededError"); },
  };
  {
    const { B, F, Element } = runtime("", { localStorage: brokenStorage });
    const root = new Element("root");
    F.SplitView(
      root,
      { win: "main" },
      { selection: B.cell(0), titled: () => false, persistWidth: true, persistKey: "nav" },
      () => {},
      () => {},
    );
    const [sidebar, handle] = root.childNodes[0].children;
    assert.equal(sidebar.style["--bern-sidebar-width"], "232px");
    handle.dispatch("pointerdown", { button: 0, clientX: 232, pointerId: 1 });
    handle.dispatch("pointermove", { clientX: 260 });
    handle.dispatch("lostpointercapture");
    assert.equal(sidebar.style["--bern-sidebar-width"], "260px");
  }
});

test("the sidebar button hides the whole sidebar and shows it again from the page header", () => {
  for (const [search, fold] of [["", "0.25s"], ["?motion=reduce", "0s"]]) {
    const { B, F, Element } = runtime(search);
    const root = new Element("root");
    F.SplitView(root, {}, { selection: B.cell(0), titled: () => false }, () => {}, () => {});
    const split = root.childNodes[0];
    const [sidebar, , detail] = split.children;
    const header = detail.children[0];
    const [back, toggle] = header.children;
    assert.equal(back.className, "bern-icon-button bern-split-back");
    assert.equal(toggle.className, "bern-icon-button bern-split-toggle");
    assert.equal(toggle.attributes["aria-controls"], sidebar.attributes.id);
    assert.equal(toggle.attributes["aria-label"], "bern.navigation.hide_sidebar");
    assert.equal(toggle.attributes.title, "bern.navigation.hide_sidebar");
    toggle.dispatch("click");
    assert.equal(split.classes.has("bern-split-collapsed"), true);
    assert.equal(split.style["--bern-sidebar-fold"], fold, "reduced motion hides it at once");
    assert.equal(toggle.attributes["aria-label"], "bern.navigation.show_sidebar");
    assert.equal(header.children[1], toggle, "the button keeps its place, and focus with it");
    toggle.dispatch("click");
    assert.equal(split.classes.has("bern-split-collapsed"), false);
    assert.equal(toggle.attributes.title, "bern.navigation.hide_sidebar");
  }
  const css = readFileSync(new URL("../templates/bern.css", import.meta.url), "utf8");
  const wide = css.match(/@container \(min-width: 768px\) \{[\s\S]*?\n\}/)[0];
  assert.match(wide, /\.bern-split-collapsed > \.bern-sidebar \{[^}]*margin-inline-start:\s*calc\(-1 \* var\(--bern-sidebar-width[^}]*visibility:\s*hidden/);
  assert.match(wide, /\.bern-split-collapsed > \.bern-split-handle \{\s*display:\s*none/);
  // On narrow windows the sidebar is a page of its own: no button, no splitter.
  assert.match(css, /@container \(max-width: 767px\) \{[\s\S]*?\.bern-split-handle,\s*\.bern-icon-button\.bern-split-toggle \{\s*display:\s*none/);
});

test("tabs under conditions come and go in their written order, and a selection without its tab moves on", () => {
  const { B, Element, flushMicrotasks } = runtime();
  const root = new Element("root");
  const anime = B.cell(true);
  const library = B.cell(false);
  const selection = B.cell("home");
  const built = [];
  const tab = (value) => (p, ctx) => B.Tab(p, ctx, {
    value, name: value, label: () => value, icon: null,
    build: (p) => { built.push(value); p.append(new Element(value)); },
  });
  B.Tabs(root, { comp: "shell" }, { id: "tabs", selection, fallback: "new" }, (p, ctx) => {
    B.When(p, ctx, () => (anime.get() ? 0 : -1), [(p, ctx) => { tab("home")(p, ctx); tab("new")(p, ctx); }]);
    B.When(p, ctx, () => (library.get() ? 0 : -1), [tab("library")]);
    tab("search")(p, ctx);
  });
  const [bar, panels] = root.childNodes[0].children;
  const names = () => bar.children.map((button) => button.children.at(-1).textContent);
  const page = () => panels.children.filter((slot) => !slot.hidden).flatMap((slot) => slot.children.map((child) => child.tagName));
  const selected = () => names().filter((_, index) => bar.children[index].attributes["aria-selected"] === "true");
  const control = () => B.controlEntries().find((entry) => entry.role === "tabs");
  flushMicrotasks();
  assert.deepEqual(names(), ["home", "new", "search"]);
  assert.deepEqual(selected(), ["home"]);
  assert.deepEqual(page(), ["home"]);
  assert.equal(control().label(), "home");

  // A tab whose condition turns on takes its written place, before `search`.
  library.set(true);
  flushMicrotasks();
  assert.deepEqual(names(), ["home", "new", "library", "search"]);
  bar.children[2].dispatch("click");
  assert.equal(selection.peek(), "library");
  assert.deepEqual(page(), ["library"]);
  assert.equal(control().actions.value(), "library");

  // The arrow keys move along the tabs shown, wrapping at the ends.
  bar.dispatch("keydown", { key: "ArrowRight", target: bar.children[2] });
  assert.equal(selection.peek(), "search");
  assert.equal(bar.children[3].focused, true);
  bar.dispatch("keydown", { key: "ArrowRight", target: bar.children[3] });
  assert.equal(selection.peek(), "home");
  assert.equal(control().actions.select("library"), true);

  // The selected tab goes away: the fallback, while it is shown.
  library.set(false);
  flushMicrotasks();
  assert.deepEqual(names(), ["home", "new", "search"]);
  assert.equal(selection.peek(), "new");
  assert.deepEqual(page(), ["new"]);
  assert.equal(control().actions.select("library"), false, "a tab that is not mounted cannot be chosen");

  // With the fallback gone too, the first tab left.
  anime.set(false);
  flushMicrotasks();
  assert.deepEqual(names(), ["search"]);
  assert.equal(selection.peek(), "search");
  assert.deepEqual(page(), ["search"]);
  // Bounded LRU keep-alive reuses recently visited tabs without rebuilding them,
  // while evicting unmounted tabs immediately.
  assert.deepEqual(built, ["home", "library", "search", "new"]);
});

test("a stack holding a form or a scroll view fills a page's room as it fills a column", () => {
  // A navigation page, a tab's page and the layout an `Adaptive` chose are
  // the page's room: a flexible child stretches across and grows down it.
  const css = readFileSync(new URL("../templates/features.css", import.meta.url), "utf8");
  const rule = (body) => css.split("}").map((block) => block.split("{")).filter(([selector, rest]) => rest?.includes(body)).map(([selector]) => selector);
  const across = rule("align-self: stretch;\n  width: auto;\n").find((selector) => selector.includes(":is(.bern-fill-width, .bern-layout-width)"));
  const down = rule("flex: 1 1 auto;\n  min-height: 0;").find((selector) => selector.includes(":is(.bern-fill-height, .bern-layout-height)") && selector.includes(".bern-detail-body"));
  for (const host of [".bern-detail-body", ".bern-nav-page", ".bern-tabpanels", ".bern-adaptive"]) {
    assert.ok(across.includes(host), `${host} stretches a flexible child across`);
    assert.ok(down.includes(host), `${host} grows a flexible child down`);
  }
});

test("a search field without a width is as wide as its column, and a toolbar's keeps its width", () => {
  const { B, Element } = runtime();
  const root = new Element("root");
  const scope = new B.Scope();
  // Results whose list stretches across and down their popover.
  const results = (panel) => {
    const list = new Element("div");
    list.classList.add("bern-fill-width", "bern-fill-height");
    panel.append(list);
  };
  B.within(scope, () => B.Stack(root, { comp: "demo" }, { axis: "column" }, (column, ctx) => {
    B.Search(column, ctx, { id: "plain", field: B.cell(""), prompt: () => "Search", height: 34 }, null, results);
    B.Search(column, ctx, { id: "sized", field: B.cell(""), width: 240 }, null, results);
  }));
  B.within(scope, () => B.Search(root, { comp: "demo", inToolbar: true }, { id: "tool", field: B.cell("") }));
  const [column, tool] = root.childNodes;
  const [plain, sized] = column.childNodes;
  // In a page: as wide as its column, and in a row the room left.
  assert.ok(plain.classes.has("bern-fill-width"));
  assert.ok(plain.classes.has("bern-layout-width"));
  assert.equal(plain.style.width, undefined);
  assert.equal(plain.style.height, "34px");
  // A width of its own stays, however its results stretch.
  assert.ok(sized.classes.has("bern-sized-width"));
  assert.ok(!sized.classes.has("bern-fill-width"));
  assert.ok(!sized.classes.has("bern-layout-width"));
  assert.equal(sized.style.width, "240px");
  // Neither grows down its column.
  for (const box of [plain, sized]) {
    assert.ok(box.classes.has("bern-sized-height"));
    assert.ok(!box.classes.has("bern-layout-height"));
  }
  // In a toolbar: the toolbar's width.
  assert.ok(!tool.classes.has("bern-fill-width"));
  assert.ok(!tool.classes.has("bern-sized-width"));
  scope.dispose();
  const css = readFileSync(new URL("../templates/bern.css", import.meta.url), "utf8");
  assert.doesNotMatch(css.match(/\n\.bern-search \{[^}]*\}/)[0], /width/, "the box takes its width from its place");
});

test("Adaptive keeps its content height for a header row and grows for a scroll view", () => {
  const { B, Element } = runtime();
  const root = new Element("root");
  const scope = new B.Scope();
  B.within(scope, () => B.Stack(root, { comp: "demo", win: { width: 1280 } }, { axis: "column" }, (col, ctx) => {
    B.Adaptive(col, ctx, {
      breakpoints: { compact: 600, medium: 1024, expanded: 1440 },
      layouts: { expanded: (p, ctx) => B.Stack(p, ctx, { axis: "row" }, () => {}) },
    });
    B.Adaptive(col, ctx, {
      breakpoints: { compact: 600, medium: 1024, expanded: 1440 },
      layouts: { expanded: (p, ctx) => B.ScrollView(p, ctx, {}, () => {}) },
    });
  }));
  const [column] = root.children;
  const [headerAdaptive, scrollAdaptive] = column.children;
  assert.ok(!headerAdaptive.classes.has("bern-layout-height"));
  assert.ok(scrollAdaptive.classes.has("bern-layout-height"));
  scope.dispose();
});

test("opt-in glass marks controls and search palette dialogs while leaving triggers neutral", () => {
  const { B, F, Element } = runtime();
  const root = new Element("root");
  const scope = new B.Scope();
  const glass = B.cell(true);
  B.within(scope, () => {
    F.Decorate(root, { comp: "demo" }, { glass: () => glass.get() }, (p, ctx) => {
      B.IconButton(p, ctx, { id: "back", icon: "chevron.left", label: () => "Back" }, () => {});
      B.SearchPalette(p, ctx, { id: "search", field: B.cell("") }, null, () => {});
    });
  });
  const [iconBtn, trigger, dialog] = root.children;
  assert.ok(iconBtn.classes.has("bern-glass"));
  assert.ok(!trigger.classes.has("bern-glass"));
  assert.ok(dialog.classes.has("bern-glass"));
  glass.set(false);
  assert.ok(!iconBtn.classes.has("bern-glass"));
  assert.ok(!dialog.classes.has("bern-glass"));
  scope.dispose();
});

test("a scroll view in a split button's or popover button's panel leaves the button its size", () => {
  const { B, F, Element, document, mutationObservers } = runtime();
  const root = new Element("root");
  const scope = new B.Scope();
  // A scroll view across and down its panel.
  const scrolled = (panel) => {
    const view = new Element("div");
    view.classList.add("bern-scroll", "bern-fill-width", "bern-fill-height");
    panel.append(view);
  };
  B.within(scope, () => B.Stack(root, { comp: "demo" }, { axis: "row" }, (row, ctx) => {
    F.SplitButton(row, ctx, { id: "caption", label: () => "Caption", field: B.cell(true) }, scrolled);
    F.PopoverButton(row, ctx, { id: "listed", label: () => "Listed" }, scrolled);
  }));
  const [row] = root.children;
  const [split, wrap] = row.children;
  const panelOf = (node) => {
    const trigger = node.children.find((child) => child.hasAttribute("popovertarget"));
    return document.getElementById(trigger.getAttribute("popovertarget"));
  };
  const flexible = (node) => ["width", "height"].filter((dimension) => node.classes.has(`bern-layout-${dimension}`));
  // The split button's panel mounts on document.body with its body container.
  const splitPanel = panelOf(split);
  assert.equal(splitPanel.parentNode, document.body);
  assert.equal(splitPanel.children[0].className, "bern-popover-body");
  assert.equal(splitPanel.children[0].children.length, 1);
  assert.deepEqual(flexible(split), []);
  assert.deepEqual(flexible(row), []);
  // The popover button's content mounts into `.bern-popover-body` as its panel opens.
  const panel = panelOf(wrap);
  assert.equal(panel.parentNode, document.body);
  assert.equal(panel.children[0].className, "bern-popover-body");
  panel.dispatch("beforetoggle", { newState: "open" });
  assert.equal(panel.children[0].children.length, 1);
  mutationObservers.find((observer) => observer.targets.has(row)).callback([{ addedNodes: panel.children, removedNodes: [] }]);
  assert.deepEqual(flexible(wrap), []);
  assert.deepEqual(flexible(row), []);
  // In its panel body the scroll view retains its fill classes.
  for (const holder of [splitPanel, panel]) {
    const view = holder.children[0].children[0];
    assert.ok(view.classes.has("bern-fill-width") && view.classes.has("bern-fill-height"));
  }
  scope.dispose();
  assert.equal(document.body.children.length, 0);
});

test("popup surface follows the window theme without recoloring its dark trigger", () => {
  const { B, F, Element, document } = runtime();
  const player = new Element("player"), scope = new B.Scope();
  player.classList.add("bern-appearance-dark");
  B.within(scope, () => F.PopoverButton(player, { comp: "player" }, {
    id: "rate", label: () => "Rate", windowTheme: true,
    style: { base: { background: { light: "#F2F2F2", dark: "#1E1E1E" }, foreground: { role: "text.primary" } } },
  }, () => {}));
  const [trigger] = player.children[0].children;
  const panel = document.getElementById(trigger.getAttribute("popovertarget"));
  assert.equal(panel.classList.contains("bern-appearance-light"), true);
  assert.equal(panel.style.background, "light-dark(#F2F2F2, #1E1E1E)");
  assert.equal(panel.style.color, "var(--bern-text-primary)");
  assert.equal(trigger.style.background, undefined);
  document.documentElement.style.colorScheme = "dark";
  F.themeTick.set(F.themeTick.peek() + 1);
  assert.equal(panel.classList.contains("bern-appearance-dark"), true);
  assert.equal(panel.classList.contains("bern-appearance-light"), false);
  document.documentElement.style.colorScheme = "light";
  F.themeTick.set(F.themeTick.peek() + 1);
  assert.equal(panel.classList.contains("bern-appearance-light"), true);
  assert.equal(player.classList.contains("bern-appearance-dark"), true);
  scope.dispose();
});

test("controlled popovers publish native changes before deferred toggle and release every content scope", () => {
  const { B, F, Element, document, flushMicrotasks } = runtime();
  const root = new Element("root"), scope = new B.Scope();
  const state = B.cell({ open: false, tick: 0 });
  const writes = [];
  let mounted = 0, released = 0;
  B.within(scope, () => F.PopoverButton(root, { comp: "demo" }, {
    id: "settings", label: () => "Settings",
    presented: {
      get: () => state.get().open, peek: () => state.peek().open,
      set: (open) => { writes.push(open); state.set({ ...state.peek(), open }); },
    },
  }, (panel) => {
    mounted++;
    B.onCleanup(() => released++);
    panel.append(new Element("content"));
  }));
  const [trigger] = root.children[0].children;
  const panel = document.getElementById(trigger.getAttribute("popovertarget"));
  const body = panel.children[0];
  panel.isConnected = true;
  let showing = false;
  let transitioning = false;
  panel.matches = () => showing;
  const nativeChange = (next) => {
    if (showing === next) return;
    assert.equal(transitioning, false, "native popovers reject reentrant show operations");
    transitioning = true;
    panel.dispatch("beforetoggle", { newState: next ? "open" : "closed" });
    // Engine microtasks may flush before the browser completes its show/hide.
    state.set({ ...state.peek() });
    showing = next;
    transitioning = false;
  };
  panel.showPopover = () => nativeChange(true);
  panel.hidePopover = () => nativeChange(false);
  flushMicrotasks();
  panel.showPopover();
  assert.equal(state.peek().open, true, "opening publishes without waiting for toggle");
  for (let tick = 1; tick <= 3; tick++) {
    panel.hidePopover();
    assert.equal(state.peek().open, false, "native dismissal publishes synchronously");
    assert.equal(body.children.length, 0);
    state.set({ ...state.peek(), tick });
    assert.equal(showing, false, "a player tick must not reopen dismissed settings");
    state.set({ ...state.peek(), open: true });
    assert.equal(body.children.length, 1);
    assert.equal(mounted - released, 1);
    // Browsers may coalesce close/reopen into one delayed toggle event.
    panel.dispatch("toggle", { oldState: "open", newState: "open" });
    assert.equal(body.children.length, 1);
  }
  assert.equal(trigger.attributes["aria-expanded"], "true");
  assert.deepEqual(writes, [true, false, false, false]);
  scope.dispose();
  assert.equal(mounted, released);
  assert.equal(state.peek().open, true, "unmounting must not overwrite the next layout's binding");
  flushMicrotasks();
  assert.equal(showing, false);
});

test("engine popovers keep the latest native intent until its command completes", () => {
  const { B, F, Element, document, flushMicrotasks } = runtime();
  const root = new Element("root"), scope = new B.Scope();
  const state = B.cell({ open: false, tick: 0 });
  const requests = [];
  const commit = (open, done) => requests.push({ open, done });
  let mounted = 0, released = 0;
  B.within(scope, () => F.PopoverButton(root, { comp: "demo" }, {
    id: "settings", label: () => "Settings",
    presented: { get: () => state.get().open, peek: () => state.peek().open, set: commit, commit },
  }, panel => {
    mounted++;
    B.onCleanup(() => released++);
    panel.append(new Element("content"));
  }));
  const [trigger] = root.children[0].children;
  const panel = document.getElementById(trigger.getAttribute("popovertarget"));
  let showing = false;
  panel.isConnected = true;
  panel.matches = () => showing;
  const change = next => {
    if (showing === next) return;
    panel.dispatch("beforetoggle", { newState: next ? "open" : "closed" });
    showing = next;
  };
  panel.showPopover = () => change(true);
  panel.hidePopover = () => change(false);
  const tick = () => state.set({ ...state.peek(), tick: state.peek().tick + 1 });
  const ack = (index, error = null) => {
    const request = requests[index];
    if (!error) state.set({ ...state.peek(), open: request.open });
    request.done?.(error);
    flushMicrotasks();
  };
  flushMicrotasks();
  panel.showPopover();
  tick();
  assert.equal(showing, true, "stale player frames cannot close newly opened settings");
  assert.equal(mounted, 1, "no duplicate mount or entrance animation during acknowledgement");
  panel.hidePopover();
  assert.deepEqual(requests.map(r => r.open), [true, false], "closing must supersede an in-flight open even when the record still says closed");
  ack(0);
  tick();
  assert.equal(showing, false, "an earlier acknowledgement cannot reopen dismissed settings");
  ack(1);
  assert.equal(showing, false);
  panel.showPopover();
  ack(2);
  tick();
  assert.equal(showing, true);
  panel.hidePopover();
  ack(3, new Error("rejected"));
  assert.equal(showing, true, "failed commits reconcile with authoritative state");
  state.set({ ...state.peek(), open: false });
  assert.equal(showing, false, "external commands still control the popover after completion");
  assert.equal(trigger.attributes["aria-expanded"], "false");
  panel.showPopover();
  scope.dispose();
  ack(4);
  assert.equal(showing, false, "late completion cannot reopen an unmounted panel");
  assert.equal(mounted, released);
});

test("popover entrance animations are cancelled on closing and replaced on reopening", () => {
  const { Element, document } = runtime();
  const panel = new Element("div"), animations = [];
  let open = false;
  panel.matches = selector => selector === ":popover-open" ? open : true;
  panel.animate = (_keyframes, options) => {
    assert.ok(panel.classes.has("bern-popover-entering"), "the first-paint guard stays until animation creation");
    assert.equal(options.fill, "backwards", "the animation start applies while its timeline is pending");
    const animation = { cancelled: false, cancel() { this.cancelled = true; } };
    animations.push(animation);
    return animation;
  };
  const toggle = (type, state) => {
    for (const listener of document.listeners[type] ?? []) listener({ target: panel, newState: state });
  };
  toggle("beforetoggle", "open");
  assert.ok(panel.classes.has("bern-popover-entering"), "arm the invisible first frame before the browser shows the panel");
  assert.equal(animations.length, 0, "position and content are measured before animating");
  open = true;
  toggle("toggle", "open");
  assert.equal(animations.length, 2);
  assert.equal(panel.classes.has("bern-popover-entering"), false);
  toggle("beforetoggle", "closed");
  open = false;
  assert.ok(animations.every(a => a.cancelled), "a closed popup must not retain scale/fade animations");
  assert.equal(panel.classes.has("bern-popover-entering"), false);
  toggle("toggle", "open");
  assert.equal(animations.length, 2, "stale deferred open events must not animate a hidden panel");
  toggle("beforetoggle", "open");
  open = true;
  toggle("toggle", "open");
  toggle("toggle", "open");
  assert.equal(animations.length, 4, "duplicate deferred toggles cannot restart the entrance");
  assert.ok(animations.slice(0, -2).every(a => a.cancelled));
});

for (const kind of ["popover", "split", "menu", "picker"]) {
test(`${kind} outside dismissal consumes a complete press and leaves the next press and inside controls usable`, () => {
  const { B, F, Element, document } = runtime();
  const root = new Element("root"), scope = new B.Scope();
  B.within(scope, () => {
    const ctx = { comp: "demo" }, spec = { id: "settings", label: () => "Settings" };
    if (kind === "popover") F.PopoverButton(root, ctx, spec, () => {});
    if (kind === "split") F.SplitButton(root, ctx, { ...spec, field: B.cell(true) }, () => {});
    if (kind === "menu") B.Menu(root, ctx, spec, []);
    if (kind === "picker") B.Picker(root, ctx, { ...spec, field: B.cell(1), options: [
      { value: 1, name: "one", label: () => "One" },
    ], style: "menu", labelHidden: true });
  });
  const children = root.children[0].children;
  const trigger = kind === "popover" || kind === "split" ? children.at(-1) : children.at(-2);
  const panel = kind === "popover" || kind === "split"
    ? document.getElementById(trigger.getAttribute("popovertarget"))
    : children.at(-1);
  const otherTrigger = new Element("button"), otherPanel = new Element("div");
  const otherIcon = new Element("svg");
  otherTrigger.append(otherIcon);
  B.within(scope, () => B.dismissPopoverOnOutsidePress(otherPanel, otherTrigger));
  let showing = true, closed = 0;
  panel.matches = () => showing;
  panel.hidePopover = () => { showing = false; closed++; };
  const outside = new Element("video"), inside = new Element("slider");
  panel.append(inside);
  const press = (type, target, pointerId = 7) => {
    let prevented = false, stopped = false;
    for (const listener of document.listeners[type] ?? []) {
      listener({ target, button: 0, pointerId, isPrimary: true,
        preventDefault() { prevented = true; }, stopImmediatePropagation() { stopped = true; },
      });
      if (stopped) break;
    }
    assert.equal(prevented, stopped);
    return prevented;
  };
  assert.equal(press("pointerdown", inside), false);
  assert.equal(press("pointerdown", trigger), false);
  assert.equal(closed, 0);
  for (const type of ["pointerdown", "mousedown", "pointerup", "mouseup", "click"]) {
    assert.equal(press(type, outside, type === "click" ? 1 : 7), true, type);
  }
  assert.equal(closed, 1);
  for (const type of ["pointerdown", "pointerup", "click"]) assert.equal(press(type, outside), false, type);
  showing = true;
  assert.equal(press("pointerdown", outside), true);
  assert.equal(press("pointercancel", outside), true);
  assert.equal(press("click", outside), false);
  showing = true;
  for (const type of ["pointerdown", "mousedown", "pointerup", "mouseup", "click"]) {
    assert.equal(press(type, otherIcon), false, "switching popup triggers must reach the new trigger");
  }
  assert.equal(showing, false, "switching closes the old popover");
  scope.dispose();
  showing = true;
  assert.equal(press("pointerdown", outside), false, "disposed panels are unregistered");
});
}

test("focus regions dismiss editing with one complete press and preserve inside controls", () => {
  const { B, Element, document } = runtime();
  const root = new Element("root"), scope = new B.Scope();
  const input = new Element("input"), send = new Element("button"), outside = new Element("video");
  input.value = "unsent draft";
  input.matches = () => true;
  input.blur = () => { document.activeElement = null; };
  B.within(scope, () => B.FocusRegion(root, {}, p => p.append(input, send)));
  const press = (type, target, detail = 1) => {
    let consumed = false;
    for (const listener of document.listeners[type] ?? []) {
      listener({ type, target, button: 0, pointerId: type === "click" ? 1 : 7, isPrimary: true, detail,
        preventDefault() {}, stopImmediatePropagation() { consumed = true; } });
      if (consumed) break;
    }
    return consumed;
  };
  document.activeElement = input;
  assert.equal(press("pointerdown", input), false);
  assert.equal(press("pointerdown", send), false);
  assert.equal(document.activeElement, input);
  assert.equal(press("pointerdown", outside), true);
  assert.equal(document.activeElement, null);
  assert.equal(input.value, "unsent draft");
  assert.equal(press("click", send, 0), false, "keyboard activation remains independent");
  for (const type of ["mousedown", "pointerup", "mouseup", "click"]) assert.equal(press(type, outside), true, type);
  assert.equal(press("pointerdown", outside), false, "next press works");
  document.activeElement = input;
  assert.equal(press("pointerdown", outside), true);
  assert.equal(press("pointercancel", outside), true);
  assert.equal(press("click", outside), false);
  scope.dispose();
  document.activeElement = input;
  assert.equal(press("pointerdown", outside), false, "unmounted regions unregister");
});

test("a toolbar appearing under a stationary mouse keeps the window awake", () => {
  const { B, Element, document, timers } = runtime();
  const root = new Element("div");
  const picture = new Element("button");
  const toolbar = new Element("button");
  picture.dataset = { idleAfter: "1" };
  picture.closest = selector => selector === ".bern-idle-area" ? picture : null;
  root.querySelector = selector => selector === ".bern-idle-area" ? picture : null;
  let hit = picture;
  document.elementFromPoint = () => hit;
  const win = { element: root, idle: B.cell(true) };
  const scope = new B.Scope();
  B.within(scope, () => B.hooks.idle(win, 3));
  const move = () => root.dispatch("pointermove", {
    target: picture, pointerType: "mouse", clientX: 110, clientY: 40,
  });
  move();
  assert.equal(win.idle.peek(), false);
  assert.equal(timers.at(-1).delay, 1000);
  // The entrance finishes without another mouse move. The original event
  // hit the picture, but the button now occupies that same screen position.
  hit = toolbar;
  timers.at(-1).callback();
  assert.equal(win.idle.peek(), false, "the appearing toolbar must not hide before it can be clicked");
  // Moving back onto the picture still hides the controls normally.
  hit = picture;
  move();
  timers.at(-1).callback();
  assert.equal(win.idle.peek(), true);
  // Leaving the window while a hide is pending replaces the area's 1s timer
  // with the window's own 3s `idle_after` fallback.
  move();
  root.dispatch("pointerleave", { pointerType: "mouse" });
  assert.equal(win.idle.peek(), false);
  assert.equal(timers.at(-1).delay, 3000);
  timers.at(-1).callback();
  assert.equal(win.idle.peek(), true);
  scope.dispose();
});

test("a window held in landscape locks the screen while it holds", () => {
  const { B, document, screen } = runtime();
  const calls = [];
  screen.orientation = {
    // Like a phone's browser: locking works only in fullscreen.
    lock(kind) {
      calls.push(`lock ${kind}`);
      return document.fullscreenElement ? Promise.resolve() : Promise.reject(new Error("NotSupportedError"));
    },
    unlock() { calls.push("unlock"); },
  };
  document.removeEventListener = function (name, callback) {
    this.listeners[name] = (this.listeners[name] ?? []).filter((one) => one !== callback);
  };
  const wanted = B.cell(false);
  const scope = new B.Scope();
  B.within(scope, () => B.hooks.landscape(() => wanted.get()));
  assert.deepEqual(calls, [], "a window that does not hold landscape leaves the orientation alone");
  wanted.set(true);
  assert.deepEqual(calls, ["lock landscape"]);
  // Refused outside fullscreen, the lock is asked for again once it begins.
  document.fullscreenElement = {};
  for (const callback of document.listeners.fullscreenchange) callback();
  assert.deepEqual(calls, ["lock landscape", "lock landscape"]);
  wanted.set(false);
  assert.equal(calls.at(-1), "unlock");
  for (const callback of document.listeners.fullscreenchange) callback();
  assert.equal(calls.at(-1), "unlock", "fullscreen does not lock a window that let go");
  wanted.set(true);
  scope.dispose();
  assert.equal(calls.at(-1), "unlock", "a closed window gives the orientation back");
  assert.equal(document.listeners.fullscreenchange.length, 0);
});

test("edge grow keeps its opacity and anchors the scaling edge", () => {
  const { F, Element } = runtime();
  const node = new Element("div");
  const from = F.transitionFrom({ kind: "grow", edge: "top" }, node);
  assert.equal(from.opacity, 1);
  assert.equal(from.sy, 0);
  assert.equal(from.sx, 1);
  assert.equal(node.style.transformOrigin, "center top");
});

test("application reduce-motion preference follows state and its mounted lifetime", () => {
  const { B, F, Element, queries } = runtime();
  const root = new Element("root");
  const preference = B.cell(false);
  const scope = new B.Scope();
  B.within(scope, () => F.Decorate(root, {}, { reduceMotion: () => preference.get() }, () => {}));
  assert.equal(F.reduceMotion(), false);
  preference.set(true);
  assert.equal(F.reduceMotion(), true);
  preference.set(false);
  assert.equal(F.reduceMotion(), false);
  preference.set(true);
  scope.dispose();
  assert.equal(F.reduceMotion(), false);
  const system = queries.get("(prefers-reduced-motion: reduce)");
  system.matches = true;
  system.change();
  assert.equal(F.reduceMotion(), true);
});

test("appear delay uses seconds and is bypassed by reduced motion", () => {
  for (const reduced of [false, true]) {
    const { B, F, Element, timers } = runtime(reduced ? "?motion=reduce" : "");
    const root = new Element("root");
    B.structural(true, () => F.Decorate(root, {}, {
      appear: { kind: "fade", motion: [0.2, 1] }, appearDelay: 0.25,
    }, (p) => p.append(new Element("div"))));
    assert.equal(timers.length, reduced ? 0 : 1);
    if (!reduced) assert.equal(timers[0].delay, 250);
  }
});

test("fragment reflow observes its mounted parent and animates relocated rows", () => {
  const { B, F, Element, flushMicrotasks, resizeObservers, mutationObservers } = runtime();
  const root = new Element("root");
  const fragment = new Element("fragment", 11);
  const scope = new B.Scope();
  const row = new Element("row");
  row.rect = { left: 0, top: 0, width: 100, height: 40 };
  B.within(scope, () => F.reflow(fragment, [0.2, 1]));
  fragment.append(row);
  assert.equal(resizeObservers.length, 0);
  root.append(fragment);
  flushMicrotasks();
  assert.equal(resizeObservers.length, 1);
  assert.ok(resizeObservers[0].targets.has(root));
  assert.ok(resizeObservers[0].targets.has(row));
  row.rect = { ...row.rect, top: 60 };
  mutationObservers[0].callback();
  const layer = row.bernLayers.layers.get("reflow");
  assert.equal(layer.y.value, -60);
  assert.equal(layer.y.target, 0);
  row.remove();
  mutationObservers[0].callback();
  assert.equal(resizeObservers[0].targets.has(row), false);
  scope.dispose();
  assert.equal(resizeObservers[0].disconnected, true);
  assert.equal(mutationObservers[0].disconnected, true);
  assert.equal(root.bernReflow, undefined);
  assert.equal(root.childNodes.length, 0);
});

test("reflow registrations share observers and remount after the last owner leaves", () => {
  const { B, F, Element, flushMicrotasks, resizeObservers } = runtime();
  const root = new Element("root");
  const owners = [new B.Scope(), new B.Scope()];
  for (const owner of owners) {
    const fragment = new Element("fragment", 11);
    B.within(owner, () => F.reflow(fragment, [0.2, 1]));
    root.append(fragment);
  }
  flushMicrotasks();
  assert.equal(resizeObservers.length, 1);
  assert.equal(root.bernReflow.users, 2);
  owners[0].dispose();
  assert.equal(root.bernReflow.users, 1);
  assert.equal(resizeObservers[0].disconnected, undefined);
  owners[1].dispose();
  assert.equal(resizeObservers[0].disconnected, true);
  const replacement = new B.Scope();
  B.within(replacement, () => F.reflow(root, [0.2, 1]));
  assert.equal(resizeObservers.length, 2);
  replacement.dispose();
  assert.equal(root.bernReflow, undefined);
});

test("disposing a fragment before mounting never starts reflow observers", () => {
  const { B, F, Element, flushMicrotasks, resizeObservers } = runtime();
  const fragment = new Element("fragment", 11);
  const scope = new B.Scope();
  B.within(scope, () => F.reflow(fragment, [0.2, 1]));
  scope.dispose();
  const root = new Element("root");
  root.append(fragment);
  flushMicrotasks();
  assert.equal(resizeObservers.length, 0);
  assert.equal(root.childNodes.length, 0);
});

test("flexible content of a vertical scroll view fills its width before snap spacing is measured", () => {
  const css = readFileSync(new URL("../templates/features.css", import.meta.url), "utf8");
  assert.match(css, /\.bern-scroll-vertical > :is\(\.bern-fill-width, \.bern-layout-width\):not\(\.bern-sized-width\)\s*\{\s*width: 100%;\s*max-width: none;/);
});

for (const horizontal of [false, true]) {
  test(`start snapping reserves only trailing room and updates it with ${horizontal ? "horizontal" : "vertical"} items`, () => {
    const { B, F, Element, frames, resizeObservers, mutationObservers } = runtime();
    const root = new Element("root"), scope = new B.Scope(), position = B.cell(1);
    const property = horizontal ? "paddingInline" : "paddingBlock";
    let viewport = 600;
    const sizes = [220, 300, 160];
    B.within(scope, () => F.ScrollView(root, {}, {
      axis: horizontal ? "horizontal" : "vertical", snap: "start", position,
    }, node => {
      node.scrollLeft = node.scrollTop = 0;
      node.getBoundingClientRect = () => ({ left: 0, top: 0, width: horizontal ? viewport : 400, height: horizontal ? 400 : viewport });
      Object.defineProperty(node, horizontal ? "clientWidth" : "clientHeight", { get: () => viewport });
      sizes.forEach((_, index) => {
        const row = new Element("row");
        row.setAttribute("data-bern-item", index + 1);
        row.bernKey = index + 1;
        row.getBoundingClientRect = () => {
          const offset = sizes.slice(0, index).reduce((sum, size) => sum + size + 30, 0) - (horizontal ? node.scrollLeft : node.scrollTop);
          return { left: horizontal ? offset : 0, top: horizontal ? 0 : offset, width: horizontal ? sizes[index] : 400, height: horizontal ? 400 : sizes[index] };
        };
        node.append(row);
      });
    }));
    const scroll = root.children[0];
    const resize = () => resizeObservers[0].callback();
    while (frames.length) frames.shift()(0);
    assert.equal(scroll.style[property], "0px 440px", "use the last item, not the largest item");
    assert.equal(horizontal ? scroll.lastScroll.left : scroll.lastScroll.top, 0, "the first item has no leading gap");
    position.set(3);
    assert.equal(horizontal ? scroll.lastScroll.left : scroll.lastScroll.top, 580);
    // The real content end is 740. With 440 trailing space, max scroll
    // is 580, exactly the last item's start rather than the old 140 cap.
    assert.equal(740 + parseFloat(scroll.style[property].split(" ")[1]) - viewport, 580);
    viewport = 800;
    resize();
    assert.equal(scroll.style[property], "0px 640px");
    sizes[2] = 900;
    resize();
    assert.equal(scroll.style[property], "0px 0px", "an oversized last item needs no extra space");
    scroll.children[2].remove();
    mutationObservers[0].callback();
    assert.equal(scroll.style[property], "0px 500px", "removal measures the new end");
    scroll.children[1].remove();
    mutationObservers[0].callback();
    assert.equal(scroll.style[property], "0px 580px", "a single short item still starts at the leading edge");
    scroll.children[0].remove();
    mutationObservers[0].callback();
    assert.equal(scroll.style[property], "0px 0px", "an empty list has no reserved space");
    scope.dispose();
  });
}

test("position-only scrolling aligns the leading item without carousel padding", () => {
  const { B, F, Element, frames, resizeObservers } = runtime();
  const root = new Element("root");
  const position = B.cell(1);
  const scope = new B.Scope();
  B.within(scope, () => F.ScrollView(root, {}, { position }, (node) => {
    node.rect = { left: 0, top: 0, width: 600, height: 400 };
    node.scrollTop = 0;
    for (let index = 1; index <= 2; index++) {
      const row = new Element("row");
      row.setAttribute("data-bern-item", index);
      row.bernKey = index;
      row.getBoundingClientRect = () => ({ left: 0, top: (index - 1) * 200 - node.scrollTop, width: 120, height: 180 });
      node.append(row);
    }
  }));
  const scroll = root.childNodes[0];
  while (frames.length) frames.shift()(0);
  for (let repeat = 0; repeat < 8; repeat++) resizeObservers[0].callback();
  assert.equal(scroll.style.paddingBlock, undefined);
  assert.equal(scroll.lastScroll.top, 0);
  position.set(2);
  assert.equal(scroll.lastScroll.top, 200);
  assert.equal(scroll.lastScroll.behavior, "smooth");
  scope.dispose();
});

test("non-snapping ScrollView reports position while scrolling without scrolling back", () => {
  const { B, F, Element, frames } = runtime();
  const root = new Element("root");
  const position = B.cell(1);
  const scope = new B.Scope();
  let scrollCalls = 0;
  B.within(scope, () => F.ScrollView(root, {}, { position, anchor: 0 }, (node) => {
    node.rect = { left: 0, top: 0, width: 600, height: 400 };
    node.scrollTop = 0;
    const origScrollTo = node.scrollTo.bind(node);
    node.scrollTo = (opts) => { scrollCalls++; return origScrollTo(opts); };
    for (let index = 1; index <= 3; index++) {
      const row = new Element("row");
      row.setAttribute("data-bern-item", index);
      row.bernKey = index;
      row.getBoundingClientRect = () => ({ left: 0, top: (index - 1) * 200 - node.scrollTop, width: 120, height: 180 });
      node.append(row);
    }
  }));
  const scroll = root.childNodes[0];
  while (frames.length) frames.shift()(0);
  const initialScrolls = scrollCalls;
  // Scroll mid-gesture (before any 140 ms rest timer fires): position updates immediately.
  scroll.scrollTop = 210;
  scroll.dispatch("scroll", {});
  assert.equal(position.peek(), 2);
  assert.equal(scrollCalls, initialScrolls, "self-reported position must not trigger scrollTo");
  scroll.scrollTop = 410;
  scroll.dispatch("scroll", {});
  assert.equal(position.peek(), 3);
  assert.equal(scrollCalls, initialScrolls);
  scope.dispose();
});

test("center snapping remains stable when its own padding contributes to intrinsic viewport size", () => {
  const { B, F, Element, resizeObservers } = runtime();
  const root = new Element("root");
  const scope = new B.Scope();
  B.within(scope, () => F.ScrollView(root, {}, { snap: "center" }, (node) => {
    // Model WebKit's intrinsic flex sizing: padding adds to this view's
    // measured size instead of subtracting from a fixed outer height.
    Object.defineProperty(node, "clientHeight", { get: () => 400 + 2 * parseFloat(node.style.paddingBlock ?? "0") });
    node.getBoundingClientRect = () => ({ left: 0, top: 0, width: 600, height: node.clientHeight });
    const row = new Element("row");
    row.setAttribute("data-bern-item", "first");
    row.rect = { left: 0, top: 0, width: 120, height: 200 };
    node.append(row);
  }));
  const scroll = root.childNodes[0];
  for (let repeat = 0; repeat < 20; repeat++) {
    resizeObservers[0].callback();
    assert.equal(scroll.style.paddingBlock, "100px");
    assert.equal(scroll.clientHeight, 600);
  }
  scope.dispose();
});

test("center snapping measures the fixed viewport and leaves an empty list unpadded", () => {
  const { B, F, Element, resizeObservers, mutationObservers } = runtime();
  const root = new Element("root");
  const scope = new B.Scope();
  B.within(scope, () => F.ScrollView(root, {}, { axis: "horizontal", snap: "center" }, (node) => {
    node.rect = { left: 0, top: 0, width: 600, height: 300 };
    const row = new Element("row");
    row.setAttribute("data-bern-item", "first");
    row.rect = { left: 0, top: 0, width: 200, height: 300 };
    node.append(row);
  }));
  const scroll = root.childNodes[0];
  resizeObservers[0].callback();
  assert.equal(scroll.style.paddingInline, "200px");
  scroll.children[0].remove();
  mutationObservers[0].callback();
  assert.equal(scroll.style.paddingInline, "0px");
  scope.dispose();
});


test("controlled seek keeps the drag preview across engine ticks and commits on release", () => {
  const { B, Element } = runtime();
  const host = new Element("div");
  const current = B.cell(0.25);
  const commits = [];
  const scope = new B.Scope();
  const field = { get: () => current.get(), peek: () => current.peek(), set: value => { commits.push(value); current.set(value); } };
  B.within(scope, () => B.Slider(host, {}, { id: "seek", label: () => "Seek", field, min: 0, max: 1, controlled: true, labelHidden: true }));
  const input = host.children[0].children[0];
  input.events.pointerdown[0]();
  input.value = 0.6;
  input.events.input[0]();
  current.set(0.26);
  assert.equal(Number(input.value), 0.6);
  assert.deepEqual(commits, []);
  input.events.change[0]();
  assert.deepEqual(commits, [0.6]);
  current.set(0.61);
  assert.equal(Number(input.value), 0.61);
  scope.dispose();
});

test("positioned captions preserve negative offsets", () => {
  const { B, F, Element } = runtime();
  const node = new Element("div");
  const offset = B.cell(-68);
  const scope = new B.Scope();
  B.within(scope, () => F.bindPosition(node, "left", () => offset.get(), null));
  assert.equal(node.style.left, "-68px");
  offset.set(24);
  assert.equal(node.style.left, "24px");
  scope.dispose();
});

test("idle timeout survives unrelated playback ticks, pauses and cleans up", () => {
  const { B, Element, timers } = runtime();
  const state = B.cell({ paused: false, position: 0 });
  const win = { element: new Element("div"), idle: B.cell(false) };
  const scope = new B.Scope();
  B.within(scope, () => B.hooks.idle(win, 3, () => !state.get().paused));
  const count = timers.length;
  state.set({ paused: false, position: 1 });
  assert.equal(timers.length, count, "playback ticks must not restart the timeout");
  timers.at(-1).callback();
  assert.equal(win.idle.get(), true);
  state.set({ paused: true, position: 1 });
  assert.equal(win.idle.get(), false);
  assert.ok(timers.at(-1).cancelled);
  state.set({ paused: false, position: 1 });
  assert.equal(timers.length, count + 1);
  scope.dispose();
  assert.ok(timers.at(-1).cancelled);
  assert.equal(win.element.events.pointermove.length, 0);
});

test("Escape belongs to an open native popover before the underlying page shortcut", () => {
  const { B, F, Element, document } = runtime();
  const scope = new B.Scope(), target = new Element("button");
  let ran = 0, prevented = false, open = true;
  document.querySelector = selector => selector === '[popover="auto"]:popover-open' && open ? target : null;
  B.within(scope, () => F.KeyShortcut(null, {}, { key: "escape" }, () => ran++));
  const press = () => {
    for (const listener of document.listeners.keydown) listener({ key: "Escape", target,
      preventDefault() { prevented = true; },
    });
  };
  press();
  assert.equal(ran, 0);
  assert.equal(prevented, false, "native dismissal must still receive Escape");
  open = false;
  press();
  assert.equal(ran, 1);
  assert.equal(prevented, true);
  scope.dispose();
});

test("a disabled shortcut leaves its key to the one under it, and unmounting removes it", () => {
  const { B, F, Element, document } = runtime();
  const ran = [];
  const outer = new B.Scope();
  B.within(outer, () => F.KeyShortcut(null, {}, { key: "escape" }, () => ran.push("page")));
  const open = B.cell(true);
  const inner = new B.Scope();
  B.within(inner, () => F.KeyShortcut(null, {}, { key: "escape", enabled: () => open.get() }, () => ran.push("details")));
  const press = (key) => {
    const event = { key, code: key, target: new Element("div"), prevented: false, preventDefault() { this.prevented = true; } };
    for (const listener of document.listeners.keydown ?? []) listener(event);
    return event.prevented;
  };
  assert.equal(document.listeners.keydown.length, 1, "one listener for every shortcut");
  assert.equal(press("Escape"), true);
  assert.deepEqual(ran, ["details"], "the shortcut mounted last takes the key");
  open.set(false);
  press("Escape");
  assert.deepEqual(ran, ["details", "page"], "a disabled shortcut leaves the key to the one under it");
  inner.dispose();
  open.set(true);
  press("Escape");
  assert.deepEqual(ran, ["details", "page", "page"]);
  outer.dispose();
  assert.equal(press("Escape"), false, "no shortcut, no key taken");
});

test("a shortcut that follows state takes the keys its text names now", () => {
  const { B, F, Element, document } = runtime();
  const keys = B.cell("cmd+o");
  let ran = 0;
  const scope = new B.Scope();
  B.within(scope, () => F.shortcut(() => keys.get(), () => ran++));
  const press = (init) => {
    const event = { target: new Element("div"), prevented: false, preventDefault() { this.prevented = true; }, ...init };
    for (const listener of document.listeners.keydown ?? []) listener(event);
    return event.prevented;
  };
  assert.equal(press({ key: "o", code: "KeyO", metaKey: true }), true);
  keys.set("alt+p");
  assert.equal(press({ key: "o", code: "KeyO", metaKey: true }), false, "the old keys are free again");
  assert.equal(press({ key: "π", code: "KeyP", altKey: true }), true);
  keys.set("");
  assert.equal(press({ key: "π", code: "KeyP", altKey: true }), false, "an empty text is no shortcut");
  assert.equal(ran, 2);
  scope.dispose();
});

test("quiet shortcuts (bare, modified, and self-disabling) do not wake an idle window", () => {
  const { B, F, Element, document, timers } = runtime();
  const root = new Element("div");
  const win = { element: root, idle: B.cell(false) };
  const active = B.cell(true);
  let seeks = 0, toggles = 0, ordinary = 0;
  const scope = new B.Scope();
  B.within(scope, () => {
    B.hooks.idle(win, 3);
    F.KeyShortcut(null, {}, { key: "right", quiet: true }, () => seeks++);
    F.KeyShortcut(null, {}, { key: "cmd+left", quiet: true }, () => seeks++);
    F.KeyShortcut(null, {}, { key: "j", enabled: () => active.get(), quiet: true }, () => {
      toggles++;
      active.set(false);
    });
    F.KeyShortcut(null, {}, { key: "space" }, () => ordinary++);
  });
  timers.at(-1).callback();
  assert.equal(win.idle.peek(), true, "window starts idle after timeout");
  const press = (init) => {
    const event = { target: root, prevented: false, preventDefault() { this.prevented = true; }, ...init };
    for (const listener of document.listeners.keydown ?? []) listener(event);
    for (const listener of [...(root.events.keydown ?? [])]) listener(event);
    return event.prevented;
  };
  assert.equal(press({ key: "ArrowRight", code: "ArrowRight" }), true);
  assert.equal(seeks, 1);
  assert.equal(win.idle.peek(), true, "bare quiet shortcut leaves window idle");
  // Pressing the modifier key ahead of a modified quiet shortcut must not wake either.
  press({ key: "Meta", code: "MetaLeft", metaKey: true });
  assert.equal(win.idle.peek(), true, "modifier for enabled quiet shortcut leaves window idle");
  assert.equal(press({ key: "ArrowLeft", code: "ArrowLeft", metaKey: true }), true);
  assert.equal(seeks, 2);
  assert.equal(win.idle.peek(), true, "modified quiet shortcut leaves window idle");
  // A quiet shortcut whose action disables itself synchronously must still stay quiet.
  assert.equal(press({ key: "j", code: "KeyJ" }), true);
  assert.equal(toggles, 1);
  assert.equal(win.idle.peek(), true, "self-disabling quiet shortcut still leaves window idle");
  // Now disabled, pressing the same key again wakes the window.
  assert.equal(press({ key: "j", code: "KeyJ" }), false);
  assert.equal(win.idle.peek(), false, "disabled quiet shortcut wakes the window");
  timers.at(-1).callback();
  assert.equal(win.idle.peek(), true);
  // Ordinary shortcut wakes the window.
  assert.equal(press({ key: " ", code: "Space" }), true);
  assert.equal(ordinary, 1);
  assert.equal(win.idle.peek(), false, "ordinary shortcut wakes an idle window");
  scope.dispose();
});

test("a consumed shortcut stops propagation while still waking an idle window", () => {
  const { B, F, Element, document, timers } = runtime();
  const root = new Element("div");
  const child = new Element("div");
  root.append(child);
  root.contains = (node) => node === root || node === child;
  const win = { element: root, idle: B.cell(false) };
  let shortcutRuns = 0;
  let bubbleRuns = 0;
  const scope = new B.Scope();
  B.within(scope, () => {
    B.hooks.idle(win, 3);
    F.shortcut("cmd+z", () => shortcutRuns++);
  });
  timers.at(-1).callback();
  assert.equal(win.idle.peek(), true, "window starts idle after timeout");
  const dispatch = (init) => {
    const event = {
      target: child,
      prevented: false,
      stopped: false,
      preventDefault() { this.prevented = true; },
      stopPropagation() { this.stopped = true; },
      ...init,
    };
    for (const listener of document.listeners.keydown ?? []) listener(event);
    if (!event.stopped) {
      for (const listener of [...(root.events.keydown ?? [])]) listener(event);
      bubbleRuns++;
    }
    return event;
  };
  const matched = dispatch({ key: "z", code: "KeyZ", metaKey: true });
  assert.equal(matched.prevented, true);
  assert.equal(matched.stopped, true, "consumed shortcut stops propagation before descendant/window listeners");
  assert.equal(shortcutRuns, 1);
  assert.equal(bubbleRuns, 0, "downstream keydown listener must not run twice for a consumed shortcut");
  assert.equal(win.idle.peek(), false, "non-quiet consumed shortcut still wakes an idle window");
  const unmatched = dispatch({ key: "x", code: "KeyX" });
  assert.equal(unmatched.stopped, false, "unmatched key continues propagating normally");
  assert.equal(bubbleRuns, 1);
  scope.dispose();
});

test("a shortcut input takes the next keys, keeps the shortcut on Escape and clears it on Delete", () => {
  const { B, F, Element, document } = runtime();
  document.removeEventListener = function (name, callback) {
    this.listeners[name] = (this.listeners[name] ?? []).filter((one) => one !== callback);
  };
  const root = new Element("root");
  const keys = B.cell("cmd+o");
  const chosen = [];
  const field = { get: () => keys.get(), peek: () => keys.peek(), set: (value) => { chosen.push(value); keys.set(value); } };
  let played = 0;
  const scope = new B.Scope();
  B.within(scope, () => {
    F.shortcut("space", () => played++);
    F.ShortcutInput(root, { comp: "settings" }, { id: "open_key", label: () => "Open", field, labelHidden: true });
  });
  const button = root.childNodes[0];
  const text = () => button.childNodes.map((node) => node.textContent ?? node.data ?? "").join("") || button.textContent;
  assert.equal(text(), "⌘O");
  const press = (init) => {
    const event = { target: new Element("div"), preventDefault() {}, stopImmediatePropagation() {}, ...init };
    for (const listener of [...(document.listeners.keydown ?? [])]) listener(event);
  };
  button.dispatch("click");
  assert.equal(text(), "bern.shortcut.prompt", "waiting shows the prompt");
  press({ key: " ", code: "Space" });
  assert.equal(played, 0, "the keys being chosen run nothing");
  assert.deepEqual(chosen, ["space"]);
  button.dispatch("click");
  press({ key: "Escape", code: "Escape" });
  assert.deepEqual(chosen, ["space"], "Escape leaves the shortcut");
  button.dispatch("click");
  press({ key: "Shift", code: "ShiftLeft", shiftKey: true });
  press({ key: "K", code: "KeyK", metaKey: true, shiftKey: true });
  assert.deepEqual(chosen, ["space", "cmd+shift+k"], "modifiers alone wait for a key");
  assert.equal(text(), "⇧⌘K");
  button.dispatch("click");
  press({ key: "Backspace", code: "Backspace" });
  assert.deepEqual(chosen, ["space", "cmd+shift+k", ""], "Delete alone clears it");
  assert.equal(text(), "bern.shortcut.none");
  press({ key: " ", code: "Space" });
  assert.equal(played, 1, "shortcuts take their keys once it stops waiting");
  const entry = B.controlEntries().find((one) => one.target() === "settings.open_key");
  entry.actions.edit("Ctrl+Alt+Left");
  // On a Mac, Control is a modifier of its own.
  assert.equal(keys.peek(), "ctrl+alt+left", "ui.edit sets a shortcut in Bern's form");
  scope.dispose();
  assert.equal((document.listeners.keydown ?? []).length, 1, "the input stops listening once gone");
});

test("chip pickers in a flow are its items and mark the chosen option", () => {
  const { B, Element } = runtime();
  const root = new Element("root");
  const field = B.cell("all");
  const options = [
    { name: "all", value: "all", label: () => "All" },
    { name: "tools", value: "tools", label: () => "Tools" },
  ];
  const scope = new B.Scope();
  B.within(scope, () => B.Flow(root, { comp: "demo" }, { gap: 10 }, (flow, ctx) => {
    B.Spacer(flow);
    B.Picker(flow, ctx, { id: "category", label: () => "Category", field, options, style: "chips", labelHidden: true });
  }));
  const flow = root.childNodes[0];
  const [spacer, chips] = flow.childNodes;
  assert.ok(spacer.classes.has("bern-spacer"));
  assert.ok(chips.classes.has("bern-chips"));
  assert.equal(chips.attributes.role, "radiogroup");
  assert.equal(chips.attributes["aria-label"], "Category");
  const [all, tools] = chips.childNodes;
  assert.ok(all.classes.has("bern-chip"));
  assert.equal(all.attributes.role, "radio");
  assert.equal(all.attributes["aria-checked"], "true");
  tools.events.click[0]();
  assert.equal(field.peek(), "tools");
  assert.equal(all.attributes["aria-checked"], "false");
  assert.equal(tools.attributes["aria-checked"], "true");
  const control = B.controlEntries().find((entry) => entry.target() === "demo.category");
  assert.equal(control.actions.value(), "tools");
  assert.equal(control.actions.select("all"), true);
  assert.equal(all.attributes["aria-checked"], "true");
  scope.dispose();
  const css = readFileSync(new URL("../templates/bern.css", import.meta.url), "utf8");
  // In a flow the group takes no box, so each chip wraps on its own; a
  // spacer takes the room left on its line, and items centre in it.
  assert.match(css, /\.bern-flow > \.bern-chips\s*\{\s*display:\s*contents;/);
  assert.match(css, /\.bern-flow\s*\{[^}]*flex-flow:\s*row wrap;[^}]*align-items:\s*center;/);
  assert.match(css, /\.bern-spacer\s*\{\s*flex:\s*1;/);
});

test("a layout chosen by width is built for its window's width before it measures itself", () => {
  const { B, Element, resizeObservers } = runtime();
  const breakpoints = { compact: 600, medium: null, expanded: null };
  const built = [];
  const layouts = {
    compact: (p) => { built.push("compact"); p.append(new Element("div")); },
    expanded: (p) => { built.push("expanded"); p.append(new Element("div")); },
  };
  const mount = (width) => {
    const root = new Element("root");
    const scope = new B.Scope();
    B.within(scope, () => B.Adaptive(root, { win: { width }, comp: "demo" }, { id: "layout", breakpoints, layouts }));
    return { node: root.childNodes[0], scope, observer: resizeObservers.at(-1) };
  };
  const size = () => B.controlEntries().find((entry) => entry.target() === "demo.layout").actions.value();
  // A phone's window: only the phone's layout is ever built.
  const phone = mount(390);
  assert.deepEqual(built, ["compact"]);
  assert.equal(size(), "compact");
  phone.node.rect = { left: 0, top: 0, width: 390, height: 300 };
  phone.observer.callback([]);
  assert.deepEqual(built, ["compact"]);
  phone.scope.dispose();
  // A wide window never builds the narrow layout first; measured narrower
  // than the window, as beside a sidebar, the layout follows its room.
  built.length = 0;
  const wide = mount(1000);
  assert.deepEqual(built, ["expanded"]);
  assert.equal(size(), "expanded");
  wide.node.rect = { left: 0, top: 0, width: 500, height: 300 };
  wide.observer.callback([]);
  assert.deepEqual(built, ["expanded", "compact"]);
  assert.equal(size(), "compact");
  wide.scope.dispose();
});

test("a window is sized for the room it gets before it is laid out", () => {
  const { B } = runtime();
  // Arrays from the runtime's realm, compared as plain ones.
  const room = (...args) => Array.from(B.windowRoom(...args));
  const state = { frame: null, maximized: false };
  const phone = { width: 390, height: 844 };
  const desktop = { width: 1440, height: 900 };
  const page = { presentation: "page", width: 1100, height: 720 };
  assert.deepEqual(room(page, state, phone, true), [390, 844]);
  assert.deepEqual(room(page, state, desktop, false), [1440, 900]);
  const dialog = { presentation: "dialog", width: 480, height: 360 };
  assert.deepEqual(room(dialog, state, desktop, false), [480, 360]);
  assert.deepEqual(room({ presentation: "dialog", width: null, height: null }, state, desktop, false), [560, 900]);
  assert.deepEqual(room(dialog, state, phone, true), [390, 844], "a narrow desktop's dialog fills it");
  const floating = { presentation: "floating", width: 900, height: 600 };
  assert.deepEqual(room(floating, state, { width: 800, height: 700 }, false), [800, 600]);
  assert.deepEqual(room(floating, { frame: { width: 700, height: 500 }, maximized: false }, desktop, false), [700, 500]);
  assert.deepEqual(room(floating, { frame: { width: 700, height: 500 }, maximized: true }, desktop, false), [1440, 900]);
});

test("a popover panel is as high as its content and opens on the side that holds it", () => {
  const { B, Element } = runtime();
  // In a window 800 high, a trigger 36 high whose top is at `top`.
  const anchor = (top) => Object.assign(new Element("button"), { rect: { left: 40, right: 120, top, bottom: top + 36, width: 80, height: 36 } });
  const panel = () => {
    const node = new Element("div");
    node.classList.add("bern-popover-panel");
    // Shown with all its content it is 347 high; hidden it has no box.
    Object.defineProperty(node, "offsetHeight", { get: () => (node.style.display === "flex" ? 347 : 0) });
    return node;
  };
  // 152 below the trigger, 588 above: upwards, as high as the room.
  const low = panel();
  B.placePopover(low, anchor(600));
  assert.equal(low.style.top, "auto");
  assert.equal(low.style.bottom, "204px");
  assert.equal(low.style.maxHeight, "588px", "a panel has no list's 328 cap, so content that fits does not scroll");
  assert.equal(low.style.display, undefined, "measuring leaves the panel hidden");
  assert.equal(low.style.visibility, undefined);
  // 290 below, 450 above: only the room above holds the panel.
  const middle = panel();
  B.placePopover(middle, anchor(462));
  assert.equal(middle.style.top, "auto");
  assert.equal(middle.style.maxHeight, "450px");
  // 652 below: downwards.
  const high = panel();
  B.placePopover(high, anchor(100));
  assert.equal(high.style.top, "140px");
  assert.equal(high.style.bottom, "auto");
  assert.equal(high.style.maxHeight, "652px");
  // A list of options is at most 328 high and opens upwards only when
  // less than 160 is left below.
  const list = new Element("div");
  B.placePopover(list, anchor(600));
  assert.equal(list.style.top, "auto");
  assert.equal(list.style.maxHeight, "328px");
  B.placePopover(list, anchor(462));
  assert.equal(list.style.top, "502px");
  assert.equal(list.style.maxHeight, "290px");
});

test("scroll views scroll along their axis only and a segmented control narrows to its room", () => {
  const { B, Element } = runtime();
  const root = new Element("root");
  const options = ["Danmaku", "Subtitles", "Picture"].map((name) => ({ name, value: name, label: () => name }));
  const scope = new B.Scope();
  B.within(scope, () => B.Picker(root, { comp: "demo" }, { id: "tab", label: () => "Tab", field: B.cell("Danmaku"), options, style: "segmented", labelHidden: true }));
  const segmented = root.childNodes[0];
  assert.ok(segmented.classes.has("bern-segmented"));
  // Each segment holds its label alone, the middle track of its grid.
  for (const segment of segmented.childNodes) {
    assert.ok(segment.classes.has("bern-segment"));
    assert.deepEqual(segment.childNodes.map((child) => child.tagName), ["span"]);
  }
  scope.dispose();
  const features = readFileSync(new URL("../templates/features.css", import.meta.url), "utf8");
  const css = readFileSync(new URL("../templates/bern.css", import.meta.url), "utf8") + features;
  assert.match(css, /\.bern-scroll-vertical\s*\{\s*overflow-x:\s*hidden;/);
  assert.match(css, /\.bern-scroll-horizontal\s*\{\s*overflow-y:\s*hidden;/);
  assert.match(features.match(/\n\.bern-inspector \{[^}]*\}/)[0], /overflow:\s*hidden auto;/);
  assert.match(css.match(/\n\.bern-segmented \{[^}]*\}/)[0], /max-width:\s*100%;/);
  const segment = css.match(/\n\.bern-segment \{[^}]*\}/)[0];
  // 12 beside the label at full width: 4 of padding and an outer track of
  // 8 that gives way first; the label's track does not.
  assert.match(segment, /grid-template-columns:\s*minmax\(0, 8px\) minmax\(min-content, max-content\) minmax\(0, 8px\);/);
  assert.match(segment, /padding:\s*0 4px;/);
  assert.doesNotMatch(segment, /min-width/, "a fixed least width would keep the control from narrowing");
  // At least 56 wide with its 1 of border: 30 + 2 × 8 + 2 × 4 + 2.
  assert.match(css, /\.bern-segment > span\s*\{\s*grid-column:\s*2;\s*min-width:\s*30px;/);
});

test("a canvas with nothing to draw keeps no bitmap however it resizes, and draws once it has something", () => {
  const { B, F, Element, resizeObservers } = runtime();
  // The fixture's window, reached through a function made in it.
  F.Canvas.constructor("return globalThis")().devicePixelRatio = 2;
  const root = new Element("root");
  const ops = B.cell([]);
  const scope = new B.Scope();
  B.within(scope, () => F.Canvas(root, {}, {}, () => ops.get()));
  const node = root.childNodes[0];
  const canvas = node.childNodes[0];
  const cleared = [];
  canvas.getContext = () => ({ setTransform() {}, clearRect(...rect) { cleared.push(rect); } });
  const observer = resizeObservers.find((one) => one.targets.has(node));
  for (const width of [86, 120, 300]) {
    node.rect = { left: 0, top: 0, width, height: 15 };
    observer.callback([]);
  }
  assert.equal(canvas.width ?? 0, 0);
  assert.deepEqual(cleared, []);
  ops.set([{}]);
  assert.equal(canvas.width, 600);
  assert.equal(canvas.height, 30);
  assert.equal(cleared.length, 1);
  ops.set([]);
  assert.equal(canvas.width, 0);
  assert.equal(canvas.height, 0);
  scope.dispose();
});


test("continuous controlled slider commits during the drag without losing its preview", () => {
  const { B, Element } = runtime();
  const host = new Element("div");
  const current = B.cell(0.8);
  const commits = [];
  const scope = new B.Scope();
  const field = { get: () => current.get(), peek: () => current.peek(), set: value => { commits.push(value); current.set(value); } };
  B.within(scope, () => B.Slider(host, {}, { id: "opacity", label: () => "Opacity", field, min: 0, max: 1, controlled: true, continuous: true, labelHidden: true }));
  const input = host.children[0].children[0];
  input.events.pointerdown[0]();
  for (const value of [0.3, 0.4, 0.5]) {
    input.value = value;
    input.events.input[0]();
  }
  assert.deepEqual(commits, [0.3, 0.4, 0.5]);
  current.set(0.4); // An older engine response must not move the held thumb.
  assert.equal(Number(input.value), 0.5);
  input.value = 0.6;
  input.events.change[0]();
  assert.equal(commits.at(-1), 0.6);
  scope.dispose();
});

test("menus can hide disabled items and restore them without replacing the menu", () => {
  for (const hideDisabled of [false, true]) {
    const { B, Element, document } = runtime();
    const scope = new B.Scope();
    const root = new Element("root");
    const available = B.cell(false);
    B.within(scope, () => B.Menu(root, { comp: "player" }, { id: "more", label: () => "More", hideDisabled }, [
      { id: "chapters", label: () => "Chapters", enabled: () => available.get(), action() {} },
      { id: "info", label: () => "Information", action() {} },
    ]));
    const menu = root.children[0].children[1];
    assert.equal(menu.children.length, 0, "menu items mount lazily when opened");
    menu.dispatch("beforetoggle", { newState: "open" });
    const [chapters, info] = menu.children;
    assert.equal(chapters.disabled, true);
    assert.equal(chapters.style.display === "none", hideDisabled);
    menu.dispatch("keydown", { key: "Home" });
    assert.equal(info.focused, true, "keyboard navigation skips the unavailable entry");
    available.set(true);
    assert.equal(chapters.disabled, false);
    assert.notEqual(chapters.style.display, "none");
    document.activeElement = info;
    menu.dispatch("keydown", { key: "Home" });
    assert.equal(chapters.focused, true, "restored entries rejoin keyboard navigation");
    available.set(false);
    assert.equal(chapters.style.display === "none", hideDisabled);
    assert.equal(root.children[0].children[1], menu);
    menu.dispatch("beforetoggle", { newState: "closed" });
    assert.equal(menu.children.length, 0, "menu items release DOM when closed");
    scope.dispose();
    assert.equal(B.controlEntries().length, 0);
  }
});

test("a picked folder is held by the page as the engine lists it", () => {
  const { B, F } = runtime();
  const file = (path, size, modified) => ({ name: path.split("/").pop(), webkitRelativePath: path, size, lastModified: modified });
  const picked = [file("Music/b.mp3", 3, 1700000000000), file("Music/Live/c.flac", 7, 5), file("Music/a.mp3", 1, 2)];
  const url = F.folderURL(picked);
  const top = B.pageFolders.get(url);
  assert.equal(top.name, "Music");
  const [b, live, a] = top.entries;
  assert.deepEqual([b.name, live.name, a.name], ["b.mp3", "Live", "a.mp3"]);
  assert.equal(B.pageFiles.get(b.url), picked[0], "each file is read through its own URL");
  assert.equal(B.folderText(top), `${b.url}\0b.mp3\0f\x003\x001700000000000\0${live.url}\0Live\0d\x000\0\0${a.url}\0a.mp3\0f\x001\x002\0`);
  const inside = B.pageFolders.get(live.url);
  assert.equal(inside.name, "Live");
  assert.deepEqual(Array.from(inside.entries, (entry) => [entry.name, entry.folder, entry.size]), [["c.flac", false, 7]]);
  assert.equal(F.folderURL([]), null, "the browser names no folder without files");
});


for (const [kind, first, same, next] of [
  ["Int", 0n, 0n, 1n],
  ["Text", "", "", "other"],
  ["Enum", 0, 0, 1],
  ["structural Enum", { tag: 0, fields: ["root"] }, { tag: 0, fields: ["root"] }, { tag: 0, fields: ["other"] }],
]) {
  test(`Navigation reset clears only on mount and changed ${kind} keys`, () => {
    const { B, Element } = runtime();
    const key = B.cell(first);
    const unrelated = B.cell(0);
    const routes = B.cell(["stale"]);
    let writes = 0, roots = 0, destinations = 0, disposed = 0;
    const path = {
      get: () => routes.get(), peek: () => routes.peek(),
      set(value) { writes++; routes.set(value); },
    };
    const parent = new Element("root");
    const owner = new B.Scope();
    B.within(owner, () => B.Navigation(parent, {}, {
      path, reset: () => { unrelated.get(); return key.get(); },
    }, () => {
      roots++;
      assert.equal(routes.peek().length, 0, "clear before the root is built");
    }, (_, __, route) => {
      destinations++;
      assert.notEqual(route(), "stale", "never mount a stale destination");
      B.onCleanup(() => disposed++);
    }));
    assert.equal(writes, 1);
    assert.equal(roots, 1);
    assert.equal(destinations, 0);
    assert.equal(key.readers.size, 1, "one reset watch per mount");
    assert.equal(routes.readers.size, 1, "only navigation rendering subscribes to path");

    routes.set(["child"]);
    assert.equal(destinations, 1);
    assert.equal(parent.children[0].hidden, true);
    assert.equal(writes, 1, "pushing does not reset");
    key.set(same);
    unrelated.set(1);
    assert.equal(writes, 1, "equal keys and ordinary reactive reruns do not reset");
    assert.deepEqual(routes.peek(), ["child"]);

    B.batch(() => { key.set(next); unrelated.set(2); });
    assert.equal(writes, 2, "coalesced dependencies reset only once");
    assert.equal(routes.peek().length, 0);
    assert.equal(parent.children[0].hidden, false);
    assert.equal(parent.children[1].hidden, true);
    assert.equal(disposed, 1, "the old destination scope is released");
    assert.equal(roots, 1, "changing the key does not rebuild the root");
    routes.set(["new child"]);
    unrelated.set(3);
    assert.equal(writes, 2);
    assert.equal(destinations, 2);
    key.set(first);
    assert.equal(writes, 3, "returning to an earlier key is still a change");
    assert.equal(routes.peek().length, 0);
    unrelated.set(4);
    assert.equal(writes, 3, "clearing an empty path never loops");

    owner.dispose();
    assert.equal(key.readers.size, 0);
    assert.equal(routes.readers.size, 0);
    routes.set(["unmounted"]);
    key.set(next);
    assert.equal(writes, 3, "an unmounted Navigation no longer watches");
    const remount = new B.Scope();
    B.within(remount, () => B.Navigation(new Element("root"), {}, {
      path, reset: () => key.get(),
    }, () => {}, () => assert.fail("remount must clear first")));
    assert.equal(writes, 4, "a new mount clears even the same key");
    assert.equal(routes.peek().length, 0);
    remount.dispose();
  });
}

test("Navigation without reset preserves its path and other Navigation resets are isolated", () => {
  const { B, Element } = runtime();
  const routes = B.cell(["restored"]);
  const untouched = B.cell(["another navigation"]);
  const key = B.cell("home");
  const owner = new B.Scope();
  const shown = [];
  B.within(owner, () => {
    B.Navigation(new Element("root"), {}, { path: routes }, () => {}, (_, __, route) => shown.push(route()));
    B.Navigation(new Element("root"), {}, { path: untouched, reset: () => key.get() }, () => {}, () => {});
  });
  assert.deepEqual(routes.peek(), ["restored"]);
  assert.deepEqual(shown, ["restored"]);
  untouched.set(["child"]);
  key.set("other");
  assert.equal(untouched.peek().length, 0);
  assert.deepEqual(routes.peek(), ["restored"]);
  routes.set(["restored", "next"]);
  assert.deepEqual(shown, ["restored", "next"]);
  owner.dispose();
});


function gestureFixture(props = {}, action = null) {
  const env = runtime();
  const { B, F, Element } = env;
  const field = B.cell(0.5), active = B.cell(false), calls = [];
  const scope = new B.Scope(), root = new Element("root");
  B.within(scope, () => F.Swipe(root, {}, {
    field, active, axis: "horizontal", onCommit: () => calls.push("commit"), ...props,
  }, action ?? (() => calls.push(field.peek())), () => {}));
  const node = root.children[0];
  const event = (type, x, y = 0, id = 1) => {
    const init = { button: 0, pointerId: id, pointerType: "touch", clientX: x, clientY: y };
    if (type === "pointerdown" || type === "lostpointercapture") return node.dispatch(type, init);
    let prevented = false;
    for (const callback of [...(env.document.listeners[type] ?? [])]) callback({ ...init,
      get defaultPrevented() { return prevented; }, preventDefault() { prevented = true; },
    });
    return prevented;
  };
  return { ...env, scope, root, node, field, active, calls, event };
}

test("Swipe locks intent, uses the down value and default distance 300, and commits once", () => {
  const f = gestureFixture();
  f.event("pointerdown", 0);
  f.event("pointermove", 9);
  assert.equal(f.active.peek(), false);
  f.field.set(0.2);
  assert.equal(f.event("pointermove", 60), true);
  assert.equal(f.active.peek(), true);
  assert.equal(f.field.peek(), 0.7);
  assert.deepEqual(f.calls, []);
  f.event("pointerup", 90);
  assert.equal(f.field.peek(), 0.8);
  assert.equal(f.active.peek(), false);
  assert.deepEqual(f.calls, [0.8, "commit"]);
  assert.equal(f.node.captured, null);
});

test("Swipe continuous actions observe each new value and clear active after OnCommit", () => {
  const f = gestureFixture({ continuous: true });
  f.event("pointerdown", 0);
  f.event("pointermove", 30);
  f.event("pointermove", 30);
  f.event("pointermove", 60);
  f.event("pointerup", 90);
  assert.deepEqual(f.calls, [0.6, 0.7, 0.8, "commit"]);
  assert.equal(f.active.peek(), false);
});

test("Swipe releases cross-axis and diagonal intent, ignores other pointers, retains capture outside", () => {
  for (const [x, y] of [[12, 30], [20, 20]]) {
    const f = gestureFixture();
    f.event("pointerdown", 0);
    assert.equal(f.event("pointermove", x, y), false);
    f.event("pointermove", 90);
    f.event("pointerup", 90);
    assert.equal(f.field.peek(), 0.5);
    assert.deepEqual(f.calls, []);
  }
  const f = gestureFixture({ axis: "vertical" });
  f.event("pointerdown", 0);
  f.event("pointermove", 0, -90, 2);
  assert.equal(f.active.peek(), false);
  f.event("pointermove", 0, -60);
  assert.equal(f.node.captured, 1);
  f.event("pointermove", 1000, -1000);
  f.event("pointerup", 1000, -1000);
  assert.deepEqual(f.calls, [1, "commit"]);
});

test("Swipe cancellation, capture loss, blur and disposal clear active without ending actions", () => {
  for (const how of ["pointercancel", "lostpointercapture", "blur", "dispose"]) {
    const f = gestureFixture();
    f.event("pointerdown", 0);
    f.event("pointermove", 30);
    assert.equal(f.active.peek(), true);
    if (how === "dispose") f.scope.dispose();
    else if (how === "blur") for (const callback of [...f.listeners.blur]) callback();
    else f.event(how, 30);
    f.event("pointerup", 30);
    assert.equal(f.active.peek(), false, how);
    assert.deepEqual(f.calls, [], how);
    assert.equal(f.node.captured, null, how);
  }
});

test("Swipe track mode jumps on press, drags with clamping, commits pure click, supports vertical and RTL, and cancels cleanly", () => {
  const f = gestureFixture({ min: 0, max: 100, track: true, continuous: true });
  f.node.getBoundingClientRect = () => ({ left: 10, top: 20, width: 200, height: 40 });
  // Pure click without movement: press sets active, value, continuous action; release runs OnCommit and clears active.
  f.event("pointerdown", 60, 30);
  assert.equal(f.active.peek(), true);
  assert.equal(f.field.peek(), 25);
  assert.equal(f.node.captured, 1);
  assert.deepEqual(f.calls, [25]);
  f.event("pointerup", 60, 30);
  assert.equal(f.active.peek(), false);
  assert.equal(f.node.captured, null);
  assert.deepEqual(f.calls, [25, "commit"]);

  // Dragging across and outside bounds clamps to [min, max].
  f.calls.length = 0;
  f.event("pointerdown", 110, 30);
  f.event("pointermove", 260, 30);
  f.event("pointermove", 300, 30);
  f.event("pointermove", -50, 30);
  f.event("pointerup", -50, 30);
  assert.deepEqual(f.calls, [50, 100, 0, "commit"]);
  assert.equal(f.active.peek(), false);

  // Non-continuous pure click triggers action once on release plus OnCommit; cancel triggers neither.
  const nc = gestureFixture({ min: 0, max: 100, track: true, continuous: false });
  nc.node.getBoundingClientRect = () => ({ left: 0, top: 0, width: 200, height: 40 });
  nc.event("pointerdown", 50, 10);
  assert.equal(nc.active.peek(), true);
  assert.equal(nc.field.peek(), 25);
  assert.deepEqual(nc.calls, []);
  nc.event("pointerup", 50, 10);
  assert.deepEqual(nc.calls, [25, "commit"]);
  nc.calls.length = 0;
  nc.event("pointerdown", 150, 10);
  nc.event("pointercancel", 150, 10);
  assert.equal(nc.active.peek(), false);
  assert.deepEqual(nc.calls, []);

  // Vertical track maps bottom=min, top=max.
  const vert = gestureFixture({ axis: "vertical", min: 0, max: 100, track: true, continuous: false });
  vert.node.getBoundingClientRect = () => ({ left: 0, top: 10, width: 40, height: 100 });
  vert.event("pointerdown", 20, 35);
  vert.event("pointerup", 20, 35);
  assert.deepEqual(vert.calls, [75, "commit"]);

  // RTL horizontal track mirrors fraction.
  const rtl = gestureFixture({ axis: "horizontal", min: 0, max: 100, track: true, continuous: false });
  rtl.node.getBoundingClientRect = () => ({ left: 0, top: 0, width: 200, height: 40 });
  rtl.node.dir = "rtl";
  rtl.event("pointerdown", 50, 10);
  rtl.event("pointerup", 50, 10);
  assert.deepEqual(rtl.calls, [75, "commit"]);
});

function buttonFixture(content = false) {
  const env = runtime();
  const { B, F, Element } = env;
  const root = new Element("root"), scope = new B.Scope(), calls = [], enabled = B.cell(true);
  B.within(scope, () => (content ? F.ContentButton : B.Button)(root, {}, {
    label: () => "Playback", enabled: () => enabled.get(), doubleTap: () => calls.push("double"),
  }, () => calls.push("single"), () => {}));
  const node = root.children[0];
  const tap = (detail = 1) => node.dispatch("click", { detail, clientX: 1, clientY: 1 });
  const tick = () => { for (const timer of env.timers) if (!timer.cancelled && !timer.done) { timer.done = true; timer.callback(); } };
  return { ...env, node, root, scope, calls, enabled, tap, tick };
}

test("Button and ContentButton dispatch single/double exclusively; keyboard is immediate", () => {
  for (const content of [false, true]) {
    const f = buttonFixture(content);
    f.tap();
    assert.deepEqual(f.calls, []);
    assert.equal(f.timers.at(-1).delay, 500);
    f.tap(2);
    f.tick();
    assert.deepEqual(f.calls, ["double"]);
    f.tap();
    f.tick();
    f.tap(2); // native dblclick classification after Bern's window expired
    f.tick();
    assert.deepEqual(f.calls, ["double", "single", "single"]);
    f.tap();
    f.tap(0);
    f.tick();
    assert.deepEqual(f.calls, ["double", "single", "single", "single"]);
  }
});

test("Button pending tap is cancelled by drag, pointer cancellation, disable, blur and unmount", () => {
  for (const how of ["pointermove", "pointercancel", "disabled", "blur", "dispose"]) {
    const f = buttonFixture();
    f.tap();
    f.node.dispatch("pointerdown", { button: 0, pointerId: 1, clientX: 0, clientY: 0 });
    if (how === "disabled") { f.enabled.set(false); f.flushMicrotasks(); }
    else if (how === "dispose") f.scope.dispose();
    else if (how === "blur") for (const callback of [...f.listeners.blur]) callback();
    else for (const callback of [...f.document.listeners[how]]) callback({ pointerId: 1, clientX: 40, clientY: 0 });
    f.tick();
    assert.deepEqual(f.calls, [], how);
    if (how === "pointermove" || how === "pointercancel") {
      assert.equal(f.tap(), true);
      f.tick();
      assert.deepEqual(f.calls, [], how);
    }
  }
});

test("A Button within Swipe cancels its click when the parent accepts the drag", () => {
  const f = gestureFixture();
  const { B, node, scope, document } = f;
  const calls = [];
  B.within(scope, () => B.Button(node, {}, { label: () => "Play", doubleTap: () => calls.push("double") }, () => calls.push("single")));
  const button = node.children[0];
  button.dispatch("pointerdown", { button: 0, pointerId: 1, clientX: 0, clientY: 0 });
  f.event("pointerdown", 0);
  f.event("pointermove", 30);
  f.event("pointerup", 30);
  button.dispatch("click", { detail: 1, clientX: 30, clientY: 0 });
  for (const timer of f.timers) if (!timer.cancelled) timer.callback();
  assert.deepEqual(calls, []);
  assert.deepEqual(f.calls, [0.6, "commit"]);
  scope.dispose();
  assert.equal(document.listeners.pointermove.length, 0);
});


test("window.touch is direct device capability, not window width or touchpad precision", () => {
  const f = runtime();
  const owner = new f.B.Scope(), touch = f.B.cell(true);
  const before = { focus: f.listeners.focus?.length ?? 0, pointerdown: f.listeners.pointerdown?.length ?? 0 };
  f.navigator.maxTouchPoints = 0;
  f.B.within(owner, () => f.B.touchCapability(touch));
  assert.equal(touch.peek(), false);
  f.navigator.maxTouchPoints = 5;
  for (const callback of f.listeners.focus) callback();
  assert.equal(touch.peek(), true);
  f.navigator.maxTouchPoints = 0;
  for (const callback of f.listeners.pointerdown) callback();
  assert.equal(touch.peek(), false);
  owner.dispose();
  assert.equal(f.listeners.focus.length, before.focus);
  assert.equal(f.listeners.pointerdown.length, before.pointerdown);
});

test("ScreenBrightness reports unavailable on Web without changing the value or DOM", () => {
  const f = runtime();
  const owner = new f.B.Scope(), root = new f.Element("root"), available = f.B.cell(true), value = f.B.cell(0.75);
  f.B.within(owner, () => f.F.ScreenBrightness(root, {}, { value, available }));
  assert.equal(available.peek(), false);
  assert.equal(value.peek(), 0.75);
  assert.equal(root.children.length, 0);
  value.set(Number.NaN);
  owner.dispose();
  assert.equal(Number.isNaN(value.peek()), true);
});


test("Swipe ignores bubbled capture loss when taking ownership from a button", () => {
  const f = gestureFixture();
  const child = new f.Element("button");
  f.node.append(child);
  f.event("pointerdown", 0);
  f.event("pointermove", 30);
  f.node.dispatch("lostpointercapture", { pointerId: 1, target: child });
  assert.equal(f.active.peek(), true);
  f.event("pointermove", 60);
  f.event("pointerup", 60);
  assert.deepEqual(f.calls, [0.7, "commit"]);
});

test("Swipe initializes stale active state false and Button rejects multi-touch", () => {
  const env = runtime(), active = env.B.cell(true), owner = new env.B.Scope();
  env.B.within(owner, () => env.F.Swipe(new env.Element("root"), {}, { field: env.B.cell(0.5), active }, () => {}, () => {}));
  assert.equal(active.peek(), false);
  owner.dispose();
  const f = buttonFixture();
  f.node.dispatch("pointerdown", { button: 0, pointerId: 1, clientX: 0, clientY: 0 });
  f.node.dispatch("pointerdown", { button: 0, pointerId: 2, isPrimary: false, clientX: 0, clientY: 0 });
  f.tap();
  f.tick();
  assert.deepEqual(f.calls, []);
});


test("Swipe commits its final value before active=false lets a Watch restore old engine state", () => {
  for (const continuous of [false, true]) {
    const committed = [];
    const f = gestureFixture({ continuous, onCommit: () => {
      committed.push([f.field.peek(), f.active.peek()]);
      f.event("pointerup", 90); // cannot reenter an already-ending drag
    } });
    f.B.within(f.scope, () => f.B.effect(() => {
      if (!f.active.get()) f.field.set(0.1);
    }));
    f.field.set(0.5);
    f.event("pointerdown", 0);
    f.event("pointermove", 60);
    f.event("pointerup", 90);
    assert.deepEqual(committed, [[0.8, true]]);
    assert.deepEqual(f.calls, continuous ? [0.7, 0.8] : [0.8]);
    assert.equal(f.field.peek(), 0.1);
    assert.equal(f.active.peek(), false);
    assert.equal(f.node.captured, null);
  }
});

test("Swipe external setNumber batches both actions ahead of an inactive Watch", () => {
  const committed = [];
  const f = gestureFixture({ onCommit: () => committed.push(f.field.peek()) });
  f.B.within(f.scope, () => f.B.effect(() => {
    const value = f.field.get();
    if (!f.active.get() && value !== 0.1) f.field.set(0.1);
  }));
  f.B.controlEntries().find(entry => entry.role === "swipe").actions.setNumber(0.9);
  assert.deepEqual(f.calls, [0.9]);
  assert.deepEqual(committed, [0.9]);
  assert.equal(f.field.peek(), 0.1);
  assert.equal(f.active.peek(), false);
});

test("Swipe defers unmount cleanup until OnCommit and always cleans up on action failure", () => {
  for (const fails of [false, true]) {
    const seen = [];
    const f = gestureFixture({ onCommit: () => seen.push(["commit", f.field.peek()]) }, () => {
      seen.push(["action", f.field.peek()]);
      f.scope.dispose();
      if (fails) throw new Error("failed action");
    });
    const setActive = f.active.set.bind(f.active);
    f.active.set = value => {
      setActive(value);
      if (!value) f.field.set(0.1);
    };
    f.event("pointerdown", 0);
    f.event("pointermove", 60);
    if (fails) assert.throws(() => f.event("pointerup", 90), /failed action/);
    else f.event("pointerup", 90);
    assert.deepEqual(seen, fails ? [["action", 0.8]] : [["action", 0.8], ["commit", 0.8]]);
    assert.equal(f.active.peek(), false);
    assert.equal(f.node.captured, null);
  }
});

function pointerFixture(spec, build = (p) => p.append(new p.constructor("div"))) {
  const env = runtime();
  const { B, F, Element } = env;
  env.document.body = new Element("body");
  Element.prototype.showPopover = function () { this.open = true; };
  Element.prototype.hidePopover = function () { this.open = false; };
  const root = new Element("root"), scope = new B.Scope(), calls = [];
  B.within(scope, () => F.PointerEvents(root, {}, spec(calls), build));
  return { ...env, root, node: root.children[0], scope, calls };
}

test("wheel over any element runs its action once per notch and takes the scrolling", () => {
  const { node, calls } = pointerFixture((calls) => ({ wheelUp: () => calls.push("up"), wheelDown: () => calls.push("down") }));
  assert.equal(node.listenerOptions.wheel.passive, false, "only an active listener can keep the page from scrolling");
  const wheel = (deltaY, deltaMode = 0, init = {}) => node.dispatch("wheel", { deltaY, deltaMode, ...init });
  assert.equal(wheel(40), true);
  assert.deepEqual(calls, [], "trackpad pixels add up to a notch");
  wheel(60);
  assert.deepEqual(calls, ["down"]);
  wheel(250);
  assert.deepEqual(calls, ["down", "down", "down"], "every notch runs once");
  wheel(-10);
  wheel(-90);
  assert.deepEqual(calls.slice(3), ["up"], "turning back starts a new notch");
  wheel(-3, 1);
  wheel(2, 2);
  assert.deepEqual(calls.slice(4), ["up", "down", "down"], "three lines or one page are a notch");
  calls.length = 0;
  for (const one of [0.3, 0.3, 0.4]) wheel(one * 3, 1);
  assert.deepEqual(calls, ["down"], "fractions summed in floating point still make a notch");
  calls.length = 0;
  assert.equal(wheel(100, 0, { ctrlKey: true }), false, "Ctrl and pinches zoom the page");
  assert.equal(wheel(0, 0, { deltaX: 100 }), false, "horizontal scrolling goes on");
  let prevented = false;
  node.events.wheel[0]({ deltaY: 100, deltaMode: 0, defaultPrevented: true, preventDefault() { prevented = true; } });
  assert.equal(prevented, false);
  assert.deepEqual(calls, [], "an element inside took the turn");
  const upOnly = pointerFixture((calls) => ({ wheelUp: () => calls.push("up") }));
  assert.equal(upOnly.node.dispatch("wheel", { deltaY: 100, deltaMode: 0 }), false, "an unhandled direction passes through");
  assert.equal(upOnly.node.dispatch("wheel", { deltaY: -100, deltaMode: 0 }), true);
  assert.deepEqual(upOnly.calls, ["up"]);
});

test("a double click or double tap on an element other than a button runs its DoubleTap, single presses reach the content", () => {
  const { node, calls, Element } = pointerFixture((calls) => ({ doubleTap: () => calls.push("double") }));
  assert.equal(node.events.click, undefined, "single clicks are the content's");
  node.dispatch("dblclick", { timeStamp: 10 });
  assert.deepEqual(calls, ["double"]);
  const inner = new Element("button");
  node.append(inner);
  node.dispatch("dblclick", { timeStamp: 20, target: { closest: () => inner } });
  assert.deepEqual(calls, ["double"], "a control inside keeps its own presses");
  const touch = (type, time, x = 5) => node.dispatch(type, { pointerType: "touch", isPrimary: true, clientX: x, clientY: 5, timeStamp: time });
  touch("pointerdown", 1000); touch("pointerup", 1050);
  touch("pointerdown", 1300); touch("pointerup", 1350);
  assert.deepEqual(calls, ["double", "double"]);
  node.dispatch("dblclick", { timeStamp: 1400 });
  assert.deepEqual(calls, ["double", "double"], "the browser's own dblclick after the taps runs nothing more");
  touch("pointerdown", 3000); touch("pointerup", 3050);
  touch("pointerdown", 3800); touch("pointerup", 3850);
  assert.deepEqual(calls, ["double", "double"], "taps too far apart in time are single");
  touch("pointerdown", 5000); touch("pointerup", 5050);
  touch("pointerdown", 5100, 60); touch("pointerup", 5150, 60);
  assert.deepEqual(calls, ["double", "double"], "or in place");
  const slider = pointerFixture((calls) => ({ doubleTap: () => calls.push("double"), control: true }));
  const input = new slider.Element("input");
  slider.node.append(input);
  slider.node.dispatch("dblclick", { timeStamp: 10, target: { closest: () => input } });
  assert.deepEqual(slider.calls, ["double"], "a slider's own input is the element");
});

test("a context menu opens on an element other than a button, unless one inside opened", () => {
  const { node, calls, document, timers } = pointerFixture((calls) => ({
    label: () => "Clip", menu: [{ id: "remove", label: () => "Remove", action: () => calls.push("remove") }],
  }));
  const list = document.body.children[0];
  assert.equal(list.attributes["aria-label"], "Clip");
  assert.equal(node.dispatch("contextmenu", { clientX: 10, clientY: 20 }), true);
  assert.equal(list.open, true);
  assert.equal(list.style.left, "10px");
  list.children[0].dispatch("click");
  assert.deepEqual(calls, ["remove"]);
  assert.equal(list.open, false);
  node.events.contextmenu.at(-1)({ clientX: 0, clientY: 0, defaultPrevented: true, preventDefault() {} });
  assert.equal(list.open, false, "a menu inside opened instead");
  const held = { pointerType: "touch", clientX: 3, clientY: 4 };
  const before = timers.length;
  for (const listener of node.events.pointerdown) listener(held);
  assert.equal(timers.length, before + 1);
  for (const listener of node.events.pointerdown) listener(held);
  assert.equal(timers.length, before + 1, "a long touch opens one menu, the innermost");
  timers.at(-1).callback();
  assert.equal(list.open, true);
});

test("a slider holds where a mouse hovers along its track and clears it when it leaves", () => {
  const { B, Element } = runtime();
  const host = new Element("div");
  const value = B.cell(5), shown = B.cell(null);
  const values = [], writes = [];
  const field = { get: () => value.get(), peek: () => value.peek(), set: (next) => { values.push(next); value.set(next); } };
  const hover = { get: () => shown.get(), peek: () => shown.peek(), set: (next) => { writes.push(next); shown.set(next); } };
  const scope = new B.Scope();
  B.within(scope, () => B.Slider(host, {}, { id: "seek", label: () => "Seek", field, hover, min: 0, max: 10, labelHidden: true }));
  const input = host.children[0].children[0];
  // A 7 pixel vertical pill thumb's center travels 200 of the track's 207 pixels.
  input.rect = { left: 100, top: 0, width: 207, height: 20 };
  const move = (clientX, pointerType = "mouse") => input.dispatch("pointermove", { clientX, pointerType });
  input.dispatch("pointerenter", { clientX: 103.5, pointerType: "mouse" });
  move(203.5);
  move(203.5);
  move(400, "pen");
  move(50);
  assert.deepEqual(writes, [0, 0.5, 1, 0], "the same place is written once");
  move(153.5, "touch");
  assert.deepEqual(writes, [0, 0.5, 1, 0], "a touch does not hover");
  input.dispatch("pointerleave", { pointerType: "mouse" });
  input.dispatch("pointerleave", { pointerType: "mouse" });
  assert.deepEqual(writes, [0, 0.5, 1, 0, null]);
  input.style.direction = "rtl";
  move(153.5);
  assert.equal(shown.peek(), 0.75, "a right-to-left track starts at its right");
  assert.deepEqual(values, [], "hovering never sets the value");
  assert.equal(Number(input.value), 5);
  scope.dispose();
  assert.equal(shown.peek(), null, "a slider that goes while hovered clears it");
});

test("player state in declarations follows the media hub", () => {
  const { B } = runtime();
  const scope = new B.Scope();
  const fields = ["position", "duration", "progress", "position_ms", "duration_ms", "playing", "paused", "buffering", "ended", "failed", "seekable", "volume", "muted"];
  const seen = [];
  B.within(scope, () => B.effect(() => seen.push(Object.fromEntries(fields.map((field) => [field, B.playerState("preview", field)])))));
  assert.deepEqual(seen.at(-1), {
    position: 0, duration: 0, progress: 0, position_ms: 0n, duration_ms: null, playing: false, paused: false,
    buffering: false, ended: false, failed: false, seekable: false, volume: 1, muted: false,
  });
  const report = (state) => B.media.players.set(new Map([["preview", { id: "preview", positionMs: 0n, durationMs: null, seekable: false, volume: 1, muted: false, ...state }]]));
  report({ phase: 3, positionMs: 30000n, durationMs: 120000n, seekable: true, volume: 0.5, muted: true });
  assert.deepEqual(seen.at(-1), {
    position: 30, duration: 120, progress: 0.25, position_ms: 30000n, duration_ms: 120000n, playing: true, paused: false,
    buffering: false, ended: false, failed: false, seekable: true, volume: 0.5, muted: true,
  });
  report({ phase: 5, positionMs: 130000n, durationMs: 120000n });
  assert.equal(seen.at(-1).buffering, true);
  assert.equal(seen.at(-1).playing, false);
  assert.equal(seen.at(-1).progress, 1, "progress stops at the end");
  report({ phase: 1, positionMs: 4000n });
  assert.equal(seen.at(-1).buffering, true, "loading is buffering");
  assert.equal(seen.at(-1).progress, 0, "no progress while the duration is unknown");
  assert.equal(seen.at(-1).duration, 0);
  assert.equal(seen.at(-1).duration_ms, null);
  for (const [phase, name] of [[4, "paused"], [6, "ended"], [7, "failed"]]) {
    report({ phase });
    assert.equal(seen.at(-1)[name], true, name);
  }
  const count = seen.length;
  B.media.players.set(new Map([["other", { phase: 3 }]]));
  assert.equal(seen.at(-1).playing, false, "another player's state is not this one's");
  scope.dispose();
  B.media.players.set(new Map());
  assert.equal(seen.length, count + 1);
});

test("Skeleton renders proportional and fixed placeholders with accessibility hidden", () => {
  const { B, Element } = runtime();
  const root = new Element("div");
  const ctx = { win: "main", comp: "app" };
  B.Skeleton(root, ctx, { fraction: 0.72, maxWidth: 240, height: 13, shape: "capsule", baseOpacity: 0.09, pulse: true });
  B.Skeleton(root, ctx, { width: 44, height: 44, corner: 8, baseOpacity: 0.07, pulse: false });
  assert.equal(root.children.length, 2);
  const [bar, thumb] = root.children;
  assert.equal(bar.attributes["aria-hidden"], "true");
  assert.equal(bar.classList.contains("bern-skeleton-bar"), true);
  assert.equal(bar.classList.contains("bern-skeleton-pulse"), true);
  assert.equal(bar.style.borderRadius, "9999px");
  assert.equal(bar.style.width, "min(72.00%, 172.80px)");
  assert.equal(bar.style.height, "13px");
  assert.equal(thumb.classList.contains("bern-skeleton-pulse"), false);
  assert.equal(thumb.style.width, "44px");
  assert.equal(thumb.style.height, "44px");
  assert.equal(thumb.style.borderRadius, "8px");
});

test("SkeletonHost delays 120 ms to prevent flicker and fades real content in after slow loads", () => {
  const { B, Element, timers } = runtime();
  const root = new Element("div");
  const loading = B.cell(true);
  const scope = new B.Scope();
  const ctx = { win: "main", comp: "app" };
  B.within(scope, () => {
    B.SkeletonHost(
      root,
      ctx,
      () => loading.get(),
      (p) => { const s = new Element("div"); s.className = "skel"; p.append(s); },
      (p) => { const c = new Element("div"); c.className = "real"; p.append(c); },
    );
  });
  // Before 120 ms: nothing flashed yet, one 120 ms timer pending.
  assert.equal(root.children.filter((n) => n.className === "skel").length, 0);
  assert.equal(timers.length, 1);
  assert.equal(timers[0].delay, 120);
  // Fast load (< 120 ms): cancels timer and mounts real content without fade-in.
  loading.set(false);
  assert.equal(timers[0].cancelled, true);
  const fastReal = root.children.find((n) => n.className === "real");
  assert.ok(fastReal);
  assert.equal(fastReal.classList.contains("bern-skeleton-fade-in"), false);
  // Slow reload (>= 120 ms): keeps real content during wait, then swaps to skeleton.
  loading.set(true);
  assert.equal(timers.length, 2);
  assert.ok(root.children.find((n) => n.className === "real"), "existing content stays visible during anti-flicker delay");
  timers[1].callback();
  const skel = root.children.find((n) => n.className === "skel");
  assert.ok(skel);
  assert.equal(skel.attributes["aria-busy"], "true");
  assert.equal(skel.style.pointerEvents, "none");
  // Ready after skeleton was shown: fades real content in over 150 ms.
  loading.set(false);
  const slowReal = root.children.find((n) => n.classList?.contains("real"));
  assert.ok(slowReal);
  assert.equal(slowReal.classList.contains("bern-skeleton-fade-in"), true);
  scope.dispose();
});

test("M2 controls: Tooltip, Banner, Disclosure, NumberInput, Alert and dynamic combobox Picker", () => {
  const { B, Element, frames } = runtime();
  const root = new Element("div");
  const scope = new B.Scope();
  const ctx = { win: "main", comp: "demo" };
  let dismissed = 0;
  let alertChoice = null;
  const open = B.cell(false);
  const count = B.cell(10);
  const picked = B.cell(2n);
  const items = B.cell([
    { name: "1", value: 1n, label: () => "Alpha" },
    { name: "2", value: 2n, label: () => "Beta" },
    { name: "3", value: 3n, label: () => "Gamma" },
  ]);

  B.within(scope, () => {
    B.Tooltip(root, ctx, { content: () => "Helpful tip" }, (p) => {
      const btn = new Element("button");
      p.append(btn);
    });
    B.Banner(root, ctx, { id: "notice", severity: "warning", title: () => "Heads up", content: () => "Low disk" }, () => { dismissed += 1; });
    B.Disclosure(root, ctx, { id: "more", label: () => "Advanced", field: open }, (p) => {
      const inner = new Element("p");
      p.append(inner);
    });
    B.NumberInput(root, ctx, { id: "port", label: () => "Port", field: count, min: 1, max: 12, step: 2, precision: 0 });
    B.Picker(root, ctx, { id: "item", label: () => "Item", field: picked, options: () => items.get(), style: "combobox", prompt: () => "Filter" });
    B.Alert(root, ctx, {
      title: () => "Confirm",
      message: () => "Delete item?",
      actions: [
        { id: "cancel", label: () => "Cancel", role: "cancel", action: () => { alertChoice = "cancel"; } },
        { id: "delete", label: () => "Delete", role: "destructive", action: () => { alertChoice = "delete"; } },
      ],
    });
  });

  // Tooltip attached title + dataset to child.
  assert.equal(root.children[0].title, "Helpful tip");
  assert.equal(root.children[0].dataset.bernTooltip, "Helpful tip");

  // Banner exposes role=alert and CLI dismiss control.
  const banner = root.children[1];
  assert.equal(banner.attributes.role, "alert");
  const dismissCtrl = B.controlEntries().find((e) => e.target() === "demo.notice");
  dismissCtrl.actions.activate();
  assert.equal(dismissed, 1);

  // Disclosure syncs field and CLI toggle.
  const discCtrl = B.controlEntries().find((e) => e.target() === "demo.more");
  assert.equal(discCtrl.actions.value(), "false");
  discCtrl.actions.setBool(true);
  assert.equal(open.peek(), true);
  assert.equal(discCtrl.actions.value(), "true");

  // NumberInput clamps to [min, max] and supports CLI setNumber.
  const numCtrl = B.controlEntries().find((e) => e.target() === "demo.port");
  numCtrl.actions.setNumber(25);
  assert.equal(count.peek(), 12);
  numCtrl.actions.setNumber(-5);
  assert.equal(count.peek(), 1);

  // Dynamic combobox Picker filters & selects by BigInt key.
  const pickCtrl = B.controlEntries().find((e) => e.target() === "demo.item");
  assert.equal(pickCtrl.actions.value(), "2");
  assert.equal(pickCtrl.actions.select("3"), true);
  assert.equal(picked.peek(), 3n);

  // Alert registers AlertAction CLI controls and invokes chosen action.
  while (frames.length) frames.shift()();
  const delCtrl = B.controlEntries().find((e) => e.target() === "demo.delete");
  delCtrl.actions.activate();
  assert.equal(alertChoice, "delete");
  scope.dispose();
});

test("M3 controls: selectable Text, DatePicker, TimePicker, EmptyState, Badge, Avatar", () => {
  const { B, Element } = runtime();
  const root = new Element("div");
  const scope = new B.Scope();
  const ctx = { win: "main", comp: "demo" };
  const date = B.cell({ year: 2026n, month: 5n, day: 14n });
  const time = B.cell(570);
  let emptyClicked = 0;

  B.within(scope, () => {
    B.Text(root, ctx, { content: () => "Selectable line", selectable: true });
    B.DatePicker(root, ctx, {
      id: "date",
      label: () => "Date",
      field: date,
      min: () => ({ year: 2026n, month: 1n, day: 1n }),
      max: () => ({ year: 2026n, month: 12n, day: 31n }),
    });
    B.TimePicker(root, ctx, {
      id: "time",
      label: () => "Reminder",
      field: time,
      min: 480,
      max: 1080,
      step: 15,
    });
    B.EmptyState(
      root,
      ctx,
      { title: () => "Empty", message: () => "Nothing yet", icon: "tray" },
      (p) => {
        B.Button(p, ctx, { id: "add", label: () => "Add" }, () => { emptyClicked += 1; });
      },
    );
    B.Badge(root, ctx, { content: () => "Synced", tone: "success", icon: "checkmark.circle" });
    B.Avatar(root, ctx, { label: () => "Ada Lovelace", size: 40, shape: "rounded" });
  });

  // Selectable text carries bern-selectable class.
  assert.equal(root.children[0].classList.contains("bern-selectable"), true);

  // DatePicker formats ISO date and supports CLI edit with min/max clamping.
  const dateCtrl = B.controlEntries().find((e) => e.target() === "demo.date");
  assert.equal(dateCtrl.actions.value(), "2026-05-14");
  dateCtrl.actions.edit("2026-11-20");
  assert.deepEqual({ ...date.peek() }, { year: 2026n, month: 11n, day: 20n });
  dateCtrl.actions.edit("2028-01-01");
  assert.deepEqual({ ...date.peek() }, { year: 2026n, month: 12n, day: 31n });

  // TimePicker formats HH:MM, clamps and snaps step via CLI edit & setNumber.
  const timeCtrl = B.controlEntries().find((e) => e.target() === "demo.time");
  assert.equal(timeCtrl.actions.value(), "09:30");
  timeCtrl.actions.edit("10:08");
  assert.equal(time.peek(), 615);
  timeCtrl.actions.setNumber(1200);
  assert.equal(time.peek(), 1080);

  // EmptyState renders title, message, and action child.
  const addCtrl = B.controlEntries().find((e) => e.target() === "demo.add");
  addCtrl.actions.activate();
  assert.equal(emptyClicked, 1);

  // Badge carries tone class and Avatar computes initials + rounded shape.
  const badge = root.children[4];
  assert.equal(badge.classList.contains("bern-badge-success"), true);
  const avatar = root.children[5];
  assert.equal(avatar.classList.contains("bern-avatar-rounded"), true);
  assert.equal(avatar.getAttribute("aria-label"), "Ada Lovelace");
  assert.equal(avatar.children[0].textContent, "AL");
  scope.dispose();
});

test("M4 controls: TreeView, SplitPane, Reorderable, BottomSheet, Refreshable", () => {
  const { B, Element, frames } = runtime();
  const root = new Element("div");
  const scope = new B.Scope();
  const ctx = { win: "main", comp: "demo" };

  const treeItems = B.cell([
    { id: 1n, parentId: null, name: "Root" },
    { id: 2n, parentId: 1n, name: "Child A" },
    { id: 3n, parentId: 1n, name: "Child B" },
  ]);
  const treeSelection = B.cell(1n);
  const treeExpanded = B.cell([]);
  let treeActivated = 0;

  const splitRatio = B.cell(0.4);

  const queueItems = B.cell([
    { id: 10n, title: "First" },
    { id: 20n, title: "Second" },
    { id: 30n, title: "Third" },
  ]);
  const moveFrom = B.cell(0n);
  const moveTo = B.cell(0n);
  const moves = [];

  let sheetDismissed = 0;
  const refreshing = B.cell(false);
  let refreshed = 0;

  B.within(scope, () => {
    B.TreeView(
      root,
      ctx,
      {
        id: "files",
        label: () => "Files",
        items: () => treeItems.get(),
        key: (v) => v.id,
        parent: (v) => v.parentId,
        selection: treeSelection,
        expanded: treeExpanded,
      },
      (p, _ctx, item) => {
        const span = new Element("span");
        B.bindText(span, () => item().name);
        p.append(span);
      },
      () => { treeActivated += 1; },
    );

    B.SplitPane(
      root,
      ctx,
      { id: "panes", axis: "horizontal", ratio: splitRatio, minFirst: 100, minSecond: 100 },
      (p) => { p.append(new Element("div")); },
      (p) => { p.append(new Element("div")); },
    );

    B.Reorderable(
      root,
      ctx,
      {
        id: "queue",
        label: () => "Queue",
        items: () => queueItems.get(),
        key: (v) => v.id,
        from: moveFrom,
        to: moveTo,
      },
      (p, _ctx, item) => {
        const span = new Element("span");
        B.bindText(span, () => item().title);
        p.append(span);
      },
      () => { moves.push([Number(moveFrom.peek()), Number(moveTo.peek())]); },
    );

    B.BottomSheet(
      root,
      ctx,
      { detents: "medium", dragIndicator: true },
      (p) => { p.append(new Element("p")); },
      () => { sheetDismissed += 1; },
    );

    B.Refreshable(
      root,
      ctx,
      { id: "feed", refreshing: () => refreshing.get() },
      (p) => { p.append(new Element("div")); },
      () => { refreshed += 1; },
    );
  });

  // TreeView starts collapsed (only 1 root visible), expands via CLI edit, selects child, activates.
  const treeEl = root.children[0];
  assert.equal(treeEl.children.length, 1);
  const treeCtrl = B.controlEntries().find((e) => e.target() === "demo.files");
  treeCtrl.actions.edit("1");
  assert.equal(treeEl.children.length, 3);
  assert.equal(treeCtrl.actions.select("2"), true);
  assert.equal(treeSelection.peek(), 2n);
  treeCtrl.actions.activate();
  assert.equal(treeActivated, 1);

  // SplitPane clamps and updates ratio via CLI setNumber.
  const splitCtrl = B.controlEntries().find((e) => e.target() === "demo.panes");
  splitCtrl.actions.setNumber(0.7);
  assert.equal(splitRatio.peek(), 0.7);
  splitCtrl.actions.setNumber(5.0);
  assert.equal(splitRatio.peek(), 0.95);

  // Reorderable emits from/to BigInt indices via CLI edit("from:to") and renders move buttons by default.
  const reorderEl = root.children[2];
  assert.equal(reorderEl.children[0].children.length, 3);
  const reorderCtrl = B.controlEntries().find((e) => e.target() === "demo.queue");
  reorderCtrl.actions.edit("2:0");
  assert.deepEqual(moves, [[2, 0]]);
  assert.equal(moveFrom.peek(), 2n);
  assert.equal(moveTo.peek(), 0n);

  // Reorderable with moveButtons: false omits the trailing up/down buttons while keeping drag rows intact.
  const compactRoot = new Element("div");
  B.within(scope, () => {
    B.Reorderable(
      compactRoot,
      ctx,
      {
        id: "compact_queue",
        label: () => "Compact Queue",
        items: () => queueItems.get(),
        key: (v) => v.id,
        from: moveFrom,
        to: moveTo,
        moveButtons: false,
      },
      (p, _ctx, item) => {
        const span = new Element("span");
        B.bindText(span, () => item().title);
        p.append(span);
      },
      () => { moves.push([Number(moveFrom.peek()), Number(moveTo.peek())]); },
    );
  });
  assert.equal(compactRoot.children[0].children[0].children.length, 2);

  // BottomSheet opens on frame, exposes drag indicator, and triggers dismiss on cancel.
  while (frames.length) frames.shift()();
  const sheet = root.children[3];
  assert.equal(sheet.classList.contains("bern-bottom-sheet-medium"), true);
  sheet.dispatch("cancel");
  assert.equal(sheetDismissed, 1);

  // Refreshable toggles busy bar with refreshing state and fires action on CLI activate.
  const refreshEl = root.children[4];
  assert.equal(refreshEl.children[0].hidden, true);
  refreshing.set(true);
  assert.equal(refreshEl.children[0].hidden, false);
  const refreshCtrl = B.controlEntries().find((e) => e.target() === "demo.feed");
  refreshCtrl.actions.activate();
  assert.equal(refreshed, 1);

  scope.dispose();
});

test("SplitView collapsed, MenuItem checked, PopoverButton shape/height, Label/IconButton color, opacity and Image saturation", () => {
  const { B, F, Element } = runtime();
  const root = new Element("root");
  const scope = new B.Scope();
  const ctx = { win: "main", comp: "demo" };
  const collapsed = B.cell(true);
  const checked = B.cell(true);
  const alpha = B.cell(0.4);
  const sat = B.cell(0);

  const find = (node, predicate) => {
    if (predicate(node)) return node;
    for (const child of node.childNodes ?? []) {
      const hit = find(child, predicate);
      if (hit) return hit;
    }
    return null;
  };

  B.within(scope, () => {
    F.SplitView(root, ctx, { selection: B.cell(0), collapsed, titled: () => false }, () => {}, (body, inner) => {
      F.Decorate(body, inner, { opacity: () => alpha.get() }, (p, c) => {
        B.Label(p, c, { title: () => "Done", icon: "checkmark", color: "status.success" });
        B.IconButton(p, c, { id: "fav", icon: "heart.fill", label: () => "Fav", color: "status.error" }, () => {});
        B.Menu(p, c, { id: "sort", label: () => "Sort" }, [
          { id: "opt", label: () => "Active", checked: () => checked.get(), action: () => checked.set(!checked.peek()) },
        ]);
        F.PopoverButton(p, c, { id: "pop", label: () => "Filter", icon: "slider.horizontal.3", shape: "capsule", height: 32 }, () => {});
        F.Image(p, c, { source: "images/cover.png", saturation: () => sat.get() });
      });
    });
  });

  // SplitView starts collapsed from the bound session cell and toggles it bidirectionally.
  const split = root.children[0];
  assert.equal(split.classes.has("bern-split-collapsed"), true);
  const toggle = find(split, (n) => n.classes?.has("bern-split-toggle"));
  toggle.dispatch("click");
  assert.equal(collapsed.peek(), false);
  assert.equal(split.classes.has("bern-split-collapsed"), false);
  collapsed.set(true);
  assert.equal(split.classes.has("bern-split-collapsed"), true);

  // Opacity applies to each decorated node and updates reactively.
  const label = find(split, (n) => n.classes?.has("bern-label"));
  assert.equal(label.style.opacity, "0.4");
  assert.equal(label.style.color, "var(--bern-status-success)");
  assert.equal(label.classes.has("bern-label-colored"), true);
  alpha.set(0.8);
  assert.equal(label.style.opacity, "0.8");

  // IconButton color custom property.
  const fav = find(split, (n) => n.classes?.has("bern-icon-button") && n.attributes?.["aria-label"] === "Fav");
  assert.equal(fav.style["--bern-icon-color"], "var(--bern-status-error)");

  // MenuItem checked sets role, aria-checked, and control value (control stays active even before opening).
  const itemCtrl = B.controlEntries().find((e) => e.target() === "demo.opt");
  assert.equal(itemCtrl.actions.value(), "checked");
  const menuList = find(split, (n) => n.classes?.has("bern-menu"));
  assert.equal(menuList.children.length, 0, "menu DOM builds lazily on open");
  menuList.dispatch("beforetoggle", { newState: "open" });
  const menuItem = find(split, (n) => n.classes?.has("bern-menu-item"));
  assert.equal(menuItem.attributes.role, "menuitemcheckbox");
  assert.equal(menuItem.attributes["aria-checked"], "true");
  checked.set(false);
  assert.equal(menuItem.attributes["aria-checked"], "false");
  assert.equal(itemCtrl.actions.value(), "unchecked");
  menuList.dispatch("beforetoggle", { newState: "closed" });
  assert.equal(menuList.children.length, 0, "menu DOM releases on close");

  // PopoverButton icon + shape: capsule + height: 32 becomes a 32px circle.
  const pop = find(split, (n) => n.classes?.has("bern-popover-button"));
  assert.equal(pop.style.width, "32px");
  assert.equal(pop.style.height, "32px");
  assert.equal(pop.style.borderRadius, "50%");

  // Image saturation sets CSS saturate(...) and clears at 1.
  const img = find(split, (n) => n.classes?.has("bern-image"));
  assert.equal(img.style.filter, "saturate(0)");
  sat.set(1);
  assert.equal(img.style.filter, "");

  scope.dispose();
});

test("player controls: hold shortcuts, placement, tooltip keys, switch knob, bold/iconless menu, vertical slider", () => {
  const { B, F, Element, document, timers } = runtime();
  const root = new Element("div");
  const ctx = { window: { id: "demo" }, scope: () => "demo" };
  const scope = new B.Scope();
  const hold = B.cell(false);
  const volume = B.cell(0.5);
  const hover = B.cell(null);
  const playKey = B.cell("space");
  const checked = B.cell(true);
  let taps = 0;

  B.within(scope, () => {
    F.KeyShortcut(root, ctx, { key: "right", quiet: true, hold, holdAfter: 0.35 }, () => { taps += 1; });
    B.Tooltip(root, ctx, { content: () => "Play", keys: () => playKey.get(), placement: "above" }, (p) => {
      p.append(new Element("button"));
    });
    B.Menu(root, ctx, { id: "speed", label: () => "1.0x", style: "icon", bold: true, placement: "above" }, [
      { id: "x2", label: () => "2.0x", action: () => {} },
    ]);
    F.Switch(root, ctx, {
      id: "sw",
      label: () => "Bright",
      field: checked,
      look: { base: { foreground: { role: "accent" } } },
    });
    B.Slider(root, ctx, {
      id: "vol",
      label: () => "Volume",
      labelHidden: true,
      field: volume,
      hover,
      min: 0,
      max: 1,
      axis: "vertical",
      minIcon: "speaker.fill",
      maxIcon: "speaker.wave.3.fill",
    });
  });

  // Short press runs tap action without setting hold.
  const dispatchDoc = (name, event) => {
    for (const fn of [...(document.listeners[name] ?? [])]) fn(event);
  };
  const down = { target: root, key: "ArrowRight", code: "ArrowRight", repeat: false, preventDefault() {} };
  const up = { target: root, key: "ArrowRight", code: "ArrowRight", preventDefault() {} };
  dispatchDoc("keydown", down);
  assert.equal(hold.peek(), false);
  assert.equal(timers.at(-1).delay, 350);
  dispatchDoc("keyup", up);
  assert.equal(taps, 1);
  assert.equal(hold.peek(), false);

  // Holding past holdAfter sets hold true, ignores repeats, and clears on keyup without tapping.
  dispatchDoc("keydown", down);
  timers.at(-1).callback();
  assert.equal(hold.peek(), true);
  dispatchDoc("keydown", { ...down, repeat: true });
  dispatchDoc("keyup", up);
  assert.equal(hold.peek(), false);
  assert.equal(taps, 1);

  // Tooltip tracks reactive keys and placement.
  const tipTarget = root.children[0];
  assert.equal(tipTarget.dataset.bernTooltip, "Play");
  assert.equal(tipTarget.dataset.bernTooltipPlacement, "above");
  assert.ok(tipTarget.dataset.bernTooltipKeys.length > 0);
  playKey.set("cmd+k");
  assert.ok(tipTarget.dataset.bernTooltipKeys.includes("K"));

  // Icon-less Menu(style: icon, bold: true) has bold class and no chevron icon.
  const menuWrap = root.children[1];
  const trigger = menuWrap.children[0];
  assert.equal(trigger.classes.has("bern-menu-bold"), true);
  assert.equal(trigger.classes.has("bern-menu-text-only"), true);
  assert.equal(trigger.children.length, 1);

  // Switch knob CSS variable set from style foreground.
  const swNode = root.children[2].children[1];
  assert.equal(swNode.style["--bern-switch-knob-on"], "var(--bern-accent)");

  // Vertical slider places maxIcon before input and minIcon after, and maps vertical hover.
  const sliderTrack = root.children[3];
  assert.equal(sliderTrack.classes.has("bern-slider-track-vertical"), true);
  const input = sliderTrack.children[1];
  assert.equal(input.classes.has("bern-slider-vertical"), true);
  input.getBoundingClientRect = () => ({ left: 0, top: 100, width: 28, height: 107 });
  input.dispatch("pointermove", { pointerType: "mouse", clientX: 14, clientY: 103.5 });
  assert.equal(hover.peek(), 1);
  input.dispatch("pointermove", { pointerType: "mouse", clientX: 14, clientY: 203.5 });
  assert.equal(hover.peek(), 0);
  input.dispatch("pointerleave", { pointerType: "mouse" });
  assert.equal(hover.peek(), null);

  // placePopover honors explicit placement: "above" even when room below is ample.
  const pop = new Element("div");
  pop.classes.add("bern-menu");
  const anchor = { getBoundingClientRect: () => ({ left: 40, right: 120, top: 240, bottom: 270, width: 80, height: 30 }) };
  B.placePopover(pop, anchor, "above");
  assert.equal(pop.style.top, "auto");
  assert.notEqual(pop.style.bottom, "auto");

  scope.dispose();
});

test("Image with placeholder fades in over 250ms on async load and reveals cached hits immediately", () => {
  const env = runtime();
  const { B, F, Element, queries } = env;
  const root = new Element("root");
  const scope = new B.Scope();
  const url = B.cell("https://pictures.test/first.png");
  B.within(scope, () => F.Image(root, {}, {
    url: () => url.get(),
    width: 120,
    height: 80,
  }, (p) => p.append(new Element("skeleton"))));
  const wrap = root.children[0];
  assert.equal(wrap.classes.has("bern-image-wrap"), true);
  assert.equal(wrap.style.position, "relative");
  const [slot, img] = wrap.children;
  assert.equal(slot.hidden, false);
  assert.equal(img.style.opacity, "0");

  // Async load fades in over 250ms ease-out and hides placeholder.
  img.dispatch("load");
  assert.equal(img.style.transition, "opacity 250ms ease-out");
  assert.equal(img.style.opacity, "1");
  assert.equal(slot.hidden, true);

  // Switching to an uncached non-empty URL retains the previous image (stale-while-revalidate)
  // without flashing the placeholder or dropping opacity back to 0.
  url.set("https://pictures.test/second.png");
  assert.equal(slot.hidden, true);
  assert.equal(img.style.opacity, "1");
  assert.equal(img.style.transition, "");

  // When the replacement finishes loading, it swaps cleanly without re-fading.
  img.dispatch("load");
  assert.equal(img.style.transition, "");
  assert.equal(img.style.opacity, "1");
  assert.equal(slot.hidden, true);

  // Explicit load failure clears the stale image and restores the placeholder.
  url.set("https://pictures.test/broken.png");
  assert.equal(slot.hidden, true);
  assert.equal(img.style.opacity, "1");
  img.dispatch("error");
  assert.equal(slot.hidden, false);
  assert.equal(img.style.opacity, "0");

  // Reduced motion skips the transition when loading from empty/failed state.
  const reduce = queries.get("(prefers-reduced-motion: reduce)");
  reduce.matches = true;
  reduce.change({ matches: true });
  url.set("https://pictures.test/recovered.png");
  assert.equal(slot.hidden, false);
  assert.equal(img.style.opacity, "0");
  img.dispatch("load");
  assert.equal(img.style.transition, "");
  assert.equal(img.style.opacity, "1");
  assert.equal(slot.hidden, true);

  // Switching to an empty URL clears the image and restores the placeholder immediately.
  url.set("");
  assert.equal(slot.hidden, false);
  assert.equal(img.style.opacity, "0");
  assert.equal(img.hidden, true);

  // A second Image pointing at a previously loaded URL reveals synchronously at opacity 1 without transition.
  const secondRoot = new Element("root");
  B.within(scope, () => F.Image(secondRoot, {}, {
    url: () => "https://pictures.test/first.png",
    width: 120,
    height: 80,
  }, (p) => p.append(new Element("skeleton"))));
  const [secondSlot, secondImg] = secondRoot.children[0].children;
  assert.equal(secondSlot.hidden, true);
  assert.equal(secondImg.style.opacity, "1");
  assert.equal(secondImg.style.transition, "");

  // Synchronous hit via complete && naturalWidth > 0 reveals immediately too.
  const origCreate = env.document.createElement;
  env.document.createElement = (tag) => {
    const el = origCreate(tag);
    if (tag === "img") {
      Object.defineProperty(el, "src", {
        set(v) {
          this.attributes.src = v;
          this.complete = true;
          this.naturalWidth = 320;
        },
        get() { return this.attributes.src; },
      });
    }
    return el;
  };
  const thirdRoot = new Element("root");
  B.within(scope, () => F.Image(thirdRoot, {}, {
    url: () => "https://pictures.test/cached.png",
    width: 120,
    height: 80,
  }, (p) => p.append(new Element("skeleton"))));
  const [thirdSlot, thirdImg] = thirdRoot.children[0].children;
  assert.equal(thirdSlot.hidden, true);
  assert.equal(thirdImg.style.opacity, "1");
  assert.equal(thirdImg.style.transition, "");

  scope.dispose();
});

test("PointerEvents Hover runs after delay for non-touch pointers and cancels on leave, cancel, or unmount", () => {
  const { node, calls, timers, scope } = pointerFixture((calls) => ({
    hover: () => calls.push("hovered"),
    hoverDelay: 0.4,
  }));

  // Touch pointerenter is ignored.
  node.dispatch("pointerenter", { pointerType: "touch" });
  assert.equal(timers.length, 0);

  // Mouse pointerenter schedules delay * 1000 and pointerleave cancels it.
  node.dispatch("pointerenter", { pointerType: "mouse" });
  assert.equal(timers.length, 1);
  assert.equal(timers[0].delay, 400);
  node.dispatch("pointerleave", { pointerType: "mouse" });
  assert.equal(timers[0].cancelled, true);

  // Re-entering and letting the timer fire triggers the action.
  node.dispatch("pointerenter", { pointerType: "pen" });
  assert.equal(timers.length, 2);
  timers[1].callback();
  assert.deepEqual(calls, ["hovered"]);

  // pointercancel and unmount cancel pending timers.
  node.dispatch("pointerenter", { pointerType: "mouse" });
  assert.equal(timers.length, 3);
  node.dispatch("pointercancel", { pointerType: "mouse" });
  assert.equal(timers[2].cancelled, true);

  node.dispatch("pointerenter", { pointerType: "mouse" });
  assert.equal(timers.length, 4);
  scope.dispose();
  assert.equal(timers[3].cancelled, true);
});

test("PointerEvents Hover(hovered:) tracks pointer enter/leave, ignores touch, resets on cancel/unmount, and combines with delayed hover action", () => {
  const { B, F, Element, timers } = runtime();
  const root = new Element("div");
  const hovered = B.cell(false);
  const calls = [];
  const scope = new B.Scope();
  B.within(scope, () => F.PointerEvents(root, {}, {
    hovered,
    hover: () => calls.push("rested"),
    hoverDelay: 0.25,
  }, (p) => p.append(new Element("div"))));
  const node = root.children[0];

  assert.equal(node.classList.contains("bern-pointer-target"), true);
  assert.equal(hovered.peek(), false);

  // Touch input does not mark hovered.
  node.dispatch("pointerenter", { pointerType: "touch" });
  assert.equal(hovered.peek(), false);
  assert.equal(timers.length, 0);

  // Mouse enter writes true immediately and schedules delayed action.
  node.dispatch("pointerenter", { pointerType: "mouse" });
  assert.equal(hovered.peek(), true);
  assert.equal(timers.length, 1);
  assert.equal(timers[0].delay, 250);

  // Mouse leave writes false and cancels pending action.
  node.dispatch("pointerleave", { pointerType: "mouse" });
  assert.equal(hovered.peek(), false);
  assert.equal(timers[0].cancelled, true);

  // Re-enter + fire timer triggers delayed action while hovered stays true.
  node.dispatch("pointerenter", { pointerType: "mouse" });
  assert.equal(hovered.peek(), true);
  timers[1].callback();
  assert.deepEqual(calls, ["rested"]);

  // pointercancel resets hovered to false.
  node.dispatch("pointercancel", { pointerType: "mouse" });
  assert.equal(hovered.peek(), false);

  // Unmount resets hovered to false.
  node.dispatch("pointerenter", { pointerType: "mouse" });
  assert.equal(hovered.peek(), true);
  scope.dispose();
  assert.equal(hovered.peek(), false);
});

test("LazyRow mounts only items within +/-1 horizontal viewport and updates as scrollLeft changes", () => {
  const { B, Element, frames } = runtime();
  const scroll = new Element("div");
  scroll.classList.add("bern-scroll", "bern-scroll-horizontal");
  scroll.rect = { left: 0, top: 0, width: 300, height: 120 };
  scroll.scrollLeft = 0;
  scroll.isConnected = true;

  const items = B.cell(Array.from({ length: 30 }, (_, id) => ({ id })));
  const active = new Set();
  const scope = new B.Scope();
  B.within(scope, () => B.LazyRow(scroll, {}, {
    align: "top",
    items: () => items.get(),
    key: (one) => one.id,
  }, (p) => { p.style.gap = "10px"; }, () => {}, (p, ctx, item) => {
    const id = item().id;
    active.add(id);
    const card = new Element("div");
    card.rect = { left: 0, top: 0, width: 100, height: 80 };
    p.append(card);
    B.onCleanup(() => active.delete(id));
  }));

  while (frames.length) frames.shift()();
  const lazy = scroll.children[0];
  assert.equal(lazy.classes.has("bern-lazy-row"), true);
  const [leading, body, trailing] = lazy.children;
  assert.equal(body.classes.has("bern-hstack"), true);
  assert.equal(body.classes.has("bern-align-top"), true);

  // At scrollLeft = 0, clientWidth = 300, item = 100 + 10 gap: +/-1 viewport covers [0, 600], so items 0..6.
  const initialCount = active.size;
  assert.ok(initialCount > 0 && initialCount < 15, `expected windowed mount, got ${initialCount}`);
  assert.equal(leading.style.width, "0px");
  assert.ok(parseFloat(trailing.style.width) > 0);

  // Scroll to x = 1500: window is [1200, 2100] -> items around 11..19.
  scroll.scrollLeft = 1500;
  scroll.dispatch("scroll");
  while (frames.length) frames.shift()();
  assert.ok(!active.has(0), "off-screen leading items should unmount");
  assert.ok(active.has(15), "center item at scrollLeft 1500 should be mounted");
  assert.ok(parseFloat(leading.style.width) > 0);

  // revealLazy finds LazyRow items too.
  const found = B.revealLazy(scroll, 25);
  assert.ok(found);
  assert.ok(active.has(25));

  // Outside a horizontal scroll view, every item is mounted.
  const plainHost = new Element("div");
  plainHost.isConnected = true;
  const plainActive = new Set();
  B.within(scope, () => B.LazyRow(plainHost, {}, {
    items: () => Array.from({ length: 12 }, (_, id) => ({ id })),
    key: (one) => one.id,
  }, null, null, (p, ctx, item) => {
    const id = item().id;
    plainActive.add(id);
    const card = new Element("div");
    card.rect = { left: 0, top: 0, width: 80, height: 60 };
    p.append(card);
  }));
  while (frames.length) frames.shift()();
  assert.equal(plainActive.size, 12);

  scope.dispose();
  assert.equal(active.size, 0);
});

test("ScrollView page steps by viewport items, supports rapid clicks, and syncs position", () => {
  const { B, F, Element, frames, timers } = runtime();
  const root = new Element("root");
  const page = B.cell(0);
  const position = B.cell(1);
  const scope = new B.Scope();
  let scrollCalls = 0;
  // 6 items: width 200, gap 20, leading margin 16, content total 1332, viewport 500 -> maxOffset 832.
  const starts = [16, 236, 456, 676, 896, 1116];
  B.within(scope, () => F.ScrollView(root, {}, {
    axis: "horizontal",
    page,
    position,
  }, (node) => {
    node.rect = { left: 0, top: 0, width: 500, height: 200 };
    node.scrollLeft = 0;
    node.scrollWidth = 1332;
    const origScrollTo = node.scrollTo.bind(node);
    node.scrollTo = (opts) => { scrollCalls++; return origScrollTo(opts); };
    starts.forEach((start, index) => {
      const card = new Element("div");
      card.setAttribute("data-bern-item", index + 1);
      card.bernKey = index + 1;
      card.getBoundingClientRect = () => ({
        left: start - node.scrollLeft,
        top: 0,
        width: 200,
        height: 160,
      });
      node.append(card);
    });
  }));
  const scroll = root.children[0];
  while (frames.length) frames.shift()(0);
  const afterMount = scrollCalls;

  // Step +1 from 0 -> aligns item 3 (start 456) and syncs position = 3 without looping.
  page.set(1);
  assert.equal(scroll.lastScroll.left, 456);
  assert.equal(scroll.lastScroll.behavior, "smooth");
  assert.equal(position.peek(), 3);
  assert.equal(scrollCalls, afterMount + 1, "position sync must not trigger another scrollTo");

  // Simulate rapid second click mid-animation (scrollLeft still at 120, pendingTargetOffset = 456):
  scroll.scrollLeft = 120;
  page.set(2);
  assert.equal(scroll.lastScroll.left, 832);
  assert.equal(position.peek(), 5);

  // Already at end -> another +1 stays unchanged.
  const callsAtEnd = scrollCalls;
  page.set(3);
  assert.equal(scrollCalls, callsAtEnd);

  // Let page animation settle via timer, then step backward twice.
  for (const timer of timers.splice(0)) if (!timer.cancelled) timer.callback();
  page.set(2);
  assert.equal(scroll.lastScroll.left, 456);
  assert.equal(position.peek(), 3);

  page.set(1);
  assert.equal(scroll.lastScroll.left, 0);
  assert.equal(position.peek(), 1);

  // Slightly past leading margin (cur == 0, origin > eps) -> back to 0.
  for (const timer of timers.splice(0)) if (!timer.cancelled) timer.callback();
  scroll.scrollLeft = 16;
  page.set(0);
  assert.equal(scroll.lastScroll.left, 0);
  assert.equal(position.peek(), 1);

  scope.dispose();
});

test("ScrollView crossWheel maps vertical mouse wheel to horizontal scroll and preserves trackpad/modifiers", () => {
  const { B, F, Element } = runtime();
  const root = new Element("root");
  const scope = new B.Scope();
  B.within(scope, () => F.ScrollView(root, {}, {
    axis: "horizontal",
    crossWheel: true,
  }, (node) => {
    node.rect = { left: 0, top: 0, width: 400, height: 200 };
    node.scrollLeft = 0;
    node.scrollWidth = 1000;
  }));
  const scroll = root.children[0];
  assert.equal(scroll.listenerOptions.wheel?.passive, false);

  // Pure vertical pixel wheel moves scrollLeft and prevents default.
  assert.equal(scroll.dispatch("wheel", { deltaX: 0, deltaY: 120, deltaMode: 0 }), true);
  assert.equal(scroll.scrollLeft, 120);

  // Line mode scales deltaY.
  assert.equal(scroll.dispatch("wheel", { deltaX: 0, deltaY: 2, deltaMode: 1 }), true);
  assert.equal(scroll.scrollLeft, 200);

  // Modifier keys are skipped.
  assert.equal(scroll.dispatch("wheel", { deltaX: 0, deltaY: 100, ctrlKey: true }), false);
  assert.equal(scroll.dispatch("wheel", { deltaX: 0, deltaY: 100, metaKey: true }), false);
  assert.equal(scroll.dispatch("wheel", { deltaX: 0, deltaY: 100, shiftKey: true }), false);
  assert.equal(scroll.scrollLeft, 200);

  // Trackpad diagonal/horizontal events (deltaX !== 0) pass untouched.
  assert.equal(scroll.dispatch("wheel", { deltaX: 15, deltaY: 40, deltaMode: 0 }), false);
  assert.equal(scroll.scrollLeft, 200);

  // Non-overflowing container passes vertical wheel through.
  scroll.scrollWidth = 400;
  assert.equal(scroll.dispatch("wheel", { deltaX: 0, deltaY: 100, deltaMode: 0 }), false);

  scope.dispose();
});

test("ScrollView scrollTo + scrollKey skips mount, scrolls to anchor, nudges on arrival or clamp, and cancels on user wheel", () => {
  const { B, F, Element, timers } = runtime();
  const root = new Element("root");
  const target = B.cell(5);
  const tick = B.cell(0);
  const scope = new B.Scope();
  let scrollCalls = 0;
  const rows = [];
  // 6 items, each height 120, content total 720, viewport 300 -> maxOffset 420.
  B.within(scope, () => F.ScrollView(root, {}, {
    scrollTo: () => target.get(),
    scrollKey: () => tick.get(),
    arrival: "nudge",
    nudgeMotion: [0.35, 0.72],
  }, (node) => {
    node.rect = { left: 0, top: 0, width: 400, height: 300 };
    node.scrollTop = 0;
    node.scrollHeight = 720;
    const origScrollTo = node.scrollTo.bind(node);
    node.scrollTo = (opts) => { scrollCalls++; return origScrollTo(opts); };
    for (let index = 1; index <= 6; index++) {
      const row = new Element("div");
      row.setAttribute("data-bern-item", index);
      row.bernKey = index;
      row.getBoundingClientRect = () => ({
        left: 0,
        top: (index - 1) * 120 - node.scrollTop,
        width: 400,
        height: 120,
      });
      node.append(row);
      rows.push(row);
    }
  }));
  const scroll = root.children[0];

  // Initial mount must not scroll or nudge.
  assert.equal(scrollCalls, 0);
  assert.equal(rows[4].bernLayers, undefined);

  // Changing scrollKey scrolls item 5 (top 480, height 120) to default center anchor (0.5):
  // raw = 480 - (300 - 120) * 0.5 = 390, clamped to [0, 420] -> 390.
  tick.set(1);
  assert.equal(scrollCalls, 1);
  assert.equal(scroll.lastScroll.top, 390);
  assert.equal(scroll.lastScroll.behavior, "smooth");

  // Scroll event + rest timer settles arrival and triggers nudge on item 5.
  scroll.dispatch("scroll", {});
  for (const timer of timers.splice(0)) if (!timer.cancelled) timer.callback();
  assert.equal(rows[4].bernLayers?.layers.get("nudge")?.sx.target, 1.06);

  // Re-triggering with the same scrollTo (already at 390, delta < 1) still nudges directly.
  rows[4].bernLayers.layers.get("nudge").sx.target = 1;
  tick.set(2);
  assert.equal(scrollCalls, 1, "already at target offset should not re-issue scrollTo");
  assert.equal(rows[4].bernLayers.layers.get("nudge").sx.target, 1.06);

  // Clamped tail item (item 6: raw = 600 - 90 = 510 -> clamped 420) still nudges on arrival.
  target.set(6);
  tick.set(3);
  assert.equal(scroll.lastScroll.top, 420);
  scroll.dispatch("scroll", {});
  for (const timer of timers.splice(0)) if (!timer.cancelled) timer.callback();
  assert.equal(rows[5].bernLayers?.layers.get("nudge")?.sx.target, 1.06);

  // User wheel interrupts pending scrollTo arrival and suppresses nudge on item 1.
  target.set(1);
  tick.set(4);
  assert.equal(scroll.lastScroll.top, 0);
  scroll.dispatch("wheel", { deltaY: 20 });
  scroll.dispatch("scroll", {});
  for (const timer of timers.splice(0)) if (!timer.cancelled) timer.callback();
  assert.equal(rows[0].bernLayers, undefined);

  scope.dispose();
});

test("ScrollView dragScroll drags horizontally with threshold, restores snap, and suppresses synthetic click", () => {
  const { B, F, Element, document, timers } = runtime();
  const root = new Element("root");
  const browsing = B.cell(false);
  const scope = new B.Scope();
  let card;
  let input;
  B.within(scope, () => F.ScrollView(root, {}, {
    axis: "horizontal",
    snap: "start",
    browsing,
    dragScroll: true,
  }, (node) => {
    node.rect = { left: 0, top: 0, width: 400, height: 200 };
    node.scrollLeft = 0;
    node.scrollWidth = 1000;
    node.style.scrollSnapType = "x mandatory";
    card = new Element("div");
    input = new Element("input");
    node.append(card, input);
  }));
  const scroll = root.children[0];
  const emitDoc = (name, init = {}) => {
    let prevented = false;
    let stopped = false;
    for (const cb of [...(document.listeners[name] ?? [])]) {
      cb({
        ...init,
        get defaultPrevented() { return prevented; },
        preventDefault() { prevented = true; },
        stopPropagation() { stopped = true; },
      });
    }
    return { prevented, stopped };
  };

  // Editable target does not start drag.
  scroll.dispatch("pointerdown", { target: input, pointerType: "mouse", button: 0, pointerId: 1, clientX: 200, clientY: 50 });
  emitDoc("pointermove", { pointerId: 1, clientX: 120, clientY: 50 });
  assert.equal(scroll.scrollLeft, 0);

  // Non-mouse pointer does not start drag.
  scroll.dispatch("pointerdown", { target: card, pointerType: "touch", button: 0, pointerId: 2, clientX: 200, clientY: 50 });
  emitDoc("pointermove", { pointerId: 2, clientX: 120, clientY: 50 });
  assert.equal(scroll.scrollLeft, 0);

  // Mouse left-button drag below 5px threshold does not scroll or suppress click.
  scroll.dispatch("pointerdown", { target: card, pointerType: "mouse", button: 0, pointerId: 3, clientX: 200, clientY: 50 });
  emitDoc("pointermove", { pointerId: 3, clientX: 197, clientY: 50 });
  assert.equal(scroll.scrollLeft, 0);
  assert.equal(browsing.peek(), false);
  emitDoc("pointerup", { pointerId: 3, clientX: 197, clientY: 50 });
  assert.equal(emitDoc("click").stopped, false);

  // Mouse left-button drag >= 5px along main axis scrolls 1:1, disables snap/select, restores on up, and blocks next click.
  scroll.dispatch("pointerdown", { target: card, pointerType: "mouse", button: 0, pointerId: 4, clientX: 200, clientY: 50 });
  const moved = emitDoc("pointermove", { pointerId: 4, clientX: 140, clientY: 52 });
  assert.equal(moved.prevented, true);
  assert.equal(scroll.scrollLeft, 60);
  assert.equal(scroll.style.scrollSnapType, "none");
  assert.equal(scroll.style.userSelect, "none");
  assert.equal(browsing.peek(), true);

  emitDoc("pointerup", { pointerId: 4, clientX: 140, clientY: 52 });
  assert.equal(scroll.style.scrollSnapType, "x mandatory");
  assert.equal(scroll.style.userSelect, "");
  assert.equal(browsing.peek(), false);

  // Immediate synthetic click is swallowed once; subsequent click is allowed.
  const synthetic = emitDoc("click");
  assert.equal(synthetic.prevented, true);
  assert.equal(synthetic.stopped, true);
  const nextClick = emitDoc("click");
  assert.equal(nextClick.stopped, false);

  for (const timer of timers.splice(0)) if (!timer.cancelled) timer.callback();
  scope.dispose();
});

test("NavLink propagates width fill intent through columns and card stacks", () => {
  const { B, Element } = runtime();
  const root = new Element("root");
  const scope = new B.Scope();
  const path = B.cell([]);
  B.within(scope, () => {
    B.Layers(root, { comp: "demo", path }, {}, (card, ctx) => {
      B.Stack(card, ctx, { axis: "column" }, (column, colCtx) => {
        B.NavLink(column, colCtx, { id: "row", route: () => "detail", label: () => "Detail" }, (p) => {
          p.append(new Element("span"));
        });
      });
    });
  });
  const layers = root.children[0];
  const column = layers.children[0];
  const link = column.children[0];
  assert.equal(link.classes.has("bern-navlink"), true);
  assert.equal(link.classes.has("bern-fill-width"), true);
  assert.equal(column.classes.has("bern-layout-width"), true);
  assert.equal(layers.classes.has("bern-layout-width"), true);
  scope.dispose();
});

test("Navigation root and top pages carry explicit width and height fill classes", () => {
  const { B, Element } = runtime();
  const root = new Element("root");
  const scope = new B.Scope();
  const path = B.cell([]);
  B.within(scope, () => {
    B.Navigation(root, { comp: "demo" }, { id: "nav", path }, (p) => p.append(new Element("div")), (p) => p.append(new Element("div")));
  });
  assert.equal(root.children.length, 2);
  for (const page of root.children) {
    assert.equal(page.classes.has("bern-nav-page"), true);
    assert.equal(page.classes.has("bern-fill-width"), true);
    assert.equal(page.classes.has("bern-fill-height"), true);
  }
  scope.dispose();
});

test("Canvas drawShape with fillFrom: null and no explicit fill does not fall back to fill.strong", () => {
  const env = runtime();
  const { B, F, Element, resizeObservers } = env;
  const fills = [];
  const origCreate = env.document.createElement;
  env.document.createElement = (tag) => {
    const node = origCreate(tag);
    if (tag === "canvas") {
      node.getContext = () => ({
        setTransform() {},
        clearRect() {},
        beginPath() {},
        roundRect() {},
        fill() { fills.push(this.fillStyle); },
        stroke() {},
        setLineDash() {},
        fillStyle: "",
        globalAlpha: 1,
      });
    }
    return node;
  };
  const root = new Element("root");
  const scope = new B.Scope();
  const sample = B.cell(null);
  B.within(scope, () => {
    F.Canvas(root, {}, { width: 100, height: 100 }, () => [
      { shape: "rect", fillFrom: sample.get() },
      { shape: "rect", fillFrom: sample.get(), fill: { role: "accent" } },
      { shape: "rect" },
    ]);
  });
  const canvasBox = root.children[0];
  canvasBox.rect = { left: 0, top: 0, width: 100, height: 100 };
  resizeObservers[0].callback([{ contentRect: { width: 100, height: 100 } }]);
  // First op has fillFrom: null and no fill -> skipped; second uses explicit fill; third uses default fill.strong.
  assert.equal(fills.length, 2);
  fills.length = 0;
  sample.set("rgb(12 34 56)");
  assert.equal(fills.length, 3);
  assert.equal(fills[0], "rgb(12 34 56)");
  scope.dispose();
});

test("Image normalizes file:// URLs with servedFile so unchanged ticks never reload or flicker", () => {
  const env = runtime();
  const { B, F, Element } = env;
  const srcWrites = [];
  const srcRemovals = [];
  const origCreate = env.document.createElement;
  env.document.createElement = (tag) => {
    const node = origCreate(tag);
    if (tag === "img") {
      Object.defineProperty(node, "src", {
        set(value) {
          srcWrites.push(value);
          this.attributes.src = value;
        },
        get() { return this.attributes.src; },
      });
      const origRemove = node.removeAttribute.bind(node);
      node.removeAttribute = (name) => {
        if (name === "src") srcRemovals.push(true);
        return origRemove(name);
      };
    }
    return node;
  };
  const root = new Element("root");
  const scope = new B.Scope();
  const state = B.cell({ url: "file:///tmp/artwork.jpg", tick: 0 });
  B.within(scope, () => {
    F.Image(root, {}, { url: () => state.get().url });
  });
  const img = root.children[0];
  assert.equal(srcWrites.length, 1);
  assert.equal(srcWrites[0], "__bern/file?url=file%3A%2F%2F%2Ftmp%2Fartwork.jpg");
  img.dispatch("load");
  assert.equal(img.style.visibility, "");
  assert.equal(img.classes.has("bern-image-loading"), false);

  // Unrelated reactive ticks returning the exact same file:// URL must not remove src, hide, or reload.
  const removalsBefore = srcRemovals.length;
  state.set({ url: "file:///tmp/artwork.jpg", tick: 1 });
  state.set({ url: "file:///tmp/artwork.jpg", tick: 2 });
  assert.equal(srcWrites.length, 1);
  assert.equal(srcRemovals.length, removalsBefore);
  assert.equal(img.style.visibility, "");
  assert.equal(img.classes.has("bern-image-loading"), false);
  assert.equal(img.hidden, false);

  // Switching to a different file:// URL reloads without removing src or flashing skeleton.
  state.set({ url: "file:///tmp/other.jpg", tick: 3 });
  assert.equal(srcWrites.length, 2);
  assert.equal(srcWrites[1], "__bern/file?url=file%3A%2F%2F%2Ftmp%2Fother.jpg");
  assert.equal(srcRemovals.length, removalsBefore);
  assert.equal(img.classes.has("bern-image-loading"), false);
  assert.equal(img.style.visibility, "");
  assert.equal(img.hidden, false);

  // Explicit error clears stale src and hides the image.
  img.dispatch("error");
  assert.equal(srcRemovals.length, removalsBefore + 1);
  assert.equal(img.style.visibility, "hidden");

  // Reloading after failure shows loading state until load fires, then clears on empty URL.
  state.set({ url: "file:///tmp/third.jpg", tick: 4 });
  assert.equal(img.classes.has("bern-image-loading"), true);
  img.dispatch("load");
  assert.equal(img.classes.has("bern-image-loading"), false);
  state.set({ url: "", tick: 5 });
  assert.equal(img.hidden, true);
  scope.dispose();
});

test("PointerEvents marks target class and sheet move appear waits until node is connected", () => {
  const { B, F, Element, flushMicrotasks } = runtime();
  const root = new Element("root");
  const scope = new B.Scope();
  B.within(scope, () => {
    F.PointerEvents(root, {}, { doubleTap: () => {} }, (p) => p.append(new Element("div")));
  });
  assert.equal(root.children[0].classes.has("bern-pointer-target"), true);

  // A move-appear node built into a detached fragment measures offsetHeight once connected.
  const host = new Element("host");
  const sheet = new Element("div");
  Object.defineProperty(sheet, "offsetHeight", { get() { return this.isConnected ? 600 : 0; } });
  Object.defineProperty(sheet, "offsetWidth", { get() { return this.isConnected ? 800 : 0; } });
  const detached = new Element("fragment", 11);
  B.within(scope, () => {
    B.structural(true, () => {
      F.Decorate(detached, {}, { appear: { kind: "move", edge: "bottom", motion: [0.3, 0.9] } }, (p) => {
        p.append(sheet);
      });
    });
  });
  assert.equal(sheet.bernLayers, undefined, "does not read offsetHeight === 0 while detached");
  host.append(detached);
  flushMicrotasks();
  assert.ok(sheet.bernLayers, "starts move entrance once connected");
  const enter = sheet.bernLayers.layers.get("enter");
  assert.equal(enter.y.value, 600);
  assert.equal(enter.y.target, 0);
  scope.dispose();
});

test("PopoverButton mounts on document.body, separates scrolling body, and syncs glass, appearance, and tint", () => {
  const { B, F, Element, document } = runtime();
  const host = new Element("div");
  host.classList.add("bern-glass", "bern-appearance-dark");
  host.dataset.bernTint = "accent";
  host.style.setProperty("--bern-accent", "var(--bern-accent)");
  host.style.setProperty("--bern-focus-indicator", "var(--bern-accent)");
  const scope = new B.Scope();
  B.within(scope, () => {
    F.PopoverButton(host, { comp: "demo" }, { id: "queue", label: () => "Queue" }, (body) => {
      const item = new Element("div");
      item.classList.add("bern-text");
      body.append(item);
    });
  });
  const wrap = host.children[0];
  assert.equal(wrap.children.length, 1, "popover panel does not live inside the clipped wrap");
  const panel = document.querySelector(".bern-popover-panel");
  assert.ok(panel, "popover panel is discoverable from document.body");
  assert.equal(panel.parentNode, document.body);
  assert.equal(panel.children.length, 1);
  assert.equal(panel.children[0].className, "bern-popover-body");

  panel.dispatch("beforetoggle", { newState: "open" });
  assert.equal(panel.classes.has("bern-glass"), true);
  assert.equal(panel.classes.has("bern-appearance-dark"), true);
  assert.equal(panel.classes.has("bern-appearance-light"), false);
  assert.equal(panel.style.getPropertyValue("--bern-accent"), "var(--bern-accent)");
  assert.equal(panel.children[0].children.length, 1);

  panel.dispatch("beforetoggle", { newState: "closed" });
  assert.equal(panel.children[0].children.length, 0);

  scope.dispose();
  assert.equal(document.querySelector(".bern-popover-panel"), null, "panel removed on cleanup");
});

test("stylesheets include layer isolation, transparent stack pass-through, transparent detail, and Safari glass popover rules", () => {
  const bernCss = readFileSync(new URL("../templates/bern.css", import.meta.url), "utf8");
  const featuresCss = readFileSync(new URL("../templates/features.css", import.meta.url), "utf8");

  // Item 2: nav-page stretches in .bern-layers and height-filling .bern-layers constrains grid tracks.
  assert.ok(bernCss.includes(".bern-layers > .bern-nav-page"));
  assert.ok(featuresCss.includes(":is(.bern-detail-body, .bern-nav-page, .bern-tabpanels, .bern-adaptive, .bern-window-content, .bern-modal-content) > .bern-layers:is(.bern-fill-height, .bern-layout-height):not(.bern-sized-height)"));

  // Item 3: capsule dropdown does not force width: 100%; non-fill buttons keep shrink 0 and ellipsis span.
  assert.equal(bernCss.includes(".bern-dropdown-wrap:has(> .bern-control-capsule) { width: 100%; }"), false);
  assert.ok(bernCss.includes(".bern-button:not(.bern-button-fill) {\n  flex-shrink: 0;\n}"));
  assert.ok(bernCss.includes(".bern-button > span {\n  overflow: hidden;\n  text-overflow: ellipsis;\n}"));

  // Item 4: .bern-detail has no opaque canvas background blocking under_bars backdrops.
  const detailBlock = bernCss.match(/\.bern-detail\s*\{[^}]*\}/)?.[0] ?? "";
  assert.equal(detailBlock.includes("background:"), false);

  // Item 5: layer stacking context isolation, Stack containing block, and zero-specificity pass-through before explicit pointer-events: none rules.
  const layersBlock = bernCss.match(/^\.bern-layers\s*\{[^}]*\}/m)?.[0] ?? "";
  assert.ok(layersBlock.includes("position: relative;"));
  assert.equal(layersBlock.includes("z-index"), false);
  assert.ok(featuresCss.includes(".bern-layers > * {\n  isolation: isolate;\n}"));
  assert.ok(featuresCss.includes(".bern-layers > :not(.bern-positioned) {\n  position: relative;\n}"));
  const passThroughAt = featuresCss.indexOf(":where(.bern-layers :is(.bern-stack, .bern-layers, .bern-spacer)");
  const glowAt = featuresCss.indexOf(".bern-glow-light {");
  const railAt = featuresCss.indexOf(".bern-rail {");
  assert.ok(passThroughAt > 0 && passThroughAt < glowAt && passThroughAt < railAt);

  // Item 6: frosted-glass popover shell separated from scrolling body and supports top-level .bern-popover-panel.bern-glass.
  assert.ok(featuresCss.includes(".bern-popover-panel {\n  padding: 0;\n  overflow: hidden;\n}"));
  assert.ok(featuresCss.includes(".bern-popover-body {\n  flex: 1 1 auto;\n  min-height: 0;\n  max-height: inherit;\n  padding: 12px;\n  overflow: auto;"));
  assert.ok(featuresCss.includes(".bern-popover-panel.bern-glass"));
});

test("bern.css semantic text styles use unitless proportional line-height so overridden fontSize scales cleanly", () => {
  const bernCss = readFileSync(new URL("../templates/bern.css", import.meta.url), "utf8");
  const expected = [
    ["html,\\s*body", "1.4286"],
    ["\\.bern-large-title", "1.2143"],
    ["\\.bern-title", "1.3333"],
    ["\\.bern-title2", "1.4"],
    ["\\.bern-title3", "1.4118"],
    ["\\.bern-callout", "1.5385"],
    ["\\.bern-subheadline", "1.3846"],
    ["\\.bern-footnote,\\s*\\.bern-caption", "1.3333"],
    ["\\.bern-caption2", "1.4545"],
    ["\\.bern-code", "1.5"],
  ];
  for (const [selectorPattern, ratio] of expected) {
    const matches = [...bernCss.matchAll(new RegExp(`^${selectorPattern}\\s*\\{([^}]*)\\}`, "gm"))];
    const lineHeight = matches.map((m) => m[1].match(/line-height:\s*([^;]+);/)?.[1]?.trim()).find(Boolean);
    assert.equal(lineHeight, ratio, `${selectorPattern} should use unitless line-height ${ratio}`);
  }
});

test("Tooltip(detail:) shows title immediately on pointerenter, expands detail after detailDelay, and hides on leave/press", () => {
  const { B, Element, document, timers } = runtime();
  const root = new Element("div");
  const ctx = { win: "main", comp: "demo" };
  const scope = new B.Scope();

  B.within(scope, () => {
    B.Tooltip(
      root,
      ctx,
      {
        content: () => "Brush",
        keys: () => "b",
        placement: "below",
        detail: () => "Paint smooth strokes along the pointer path.",
        detailDelay: 400,
      },
      (p) => {
        p.append(new Element("button"));
      },
    );
  });

  const btn = root.children[0];
  assert.equal(btn.dataset.bernTooltip, "Brush");
  assert.equal(btn.dataset.bernTooltipDetail, "Paint smooth strokes along the pointer path.");

  btn.dispatch("pointerenter", {});
  const tip = document.body.children.find((n) => n.attributes?.role === "tooltip");
  assert.ok(tip, "expected progressive tooltip popover in document.body");
  assert.equal(tip.classes.has("bern-tooltip-progressive"), true);
  const detailNode = tip.children[1];
  assert.equal(detailNode.hidden, true, "detail should stay collapsed at 0ms");

  // Fire scheduled timer to expand detail.
  const pending = timers.filter((t) => !t.cancelled);
  assert.equal(pending.length, 1);
  assert.equal(pending[0].delay, 400);

  // Anchor near bottom-right of the 1280x800 viewport: positioning before expand
  // must reset left/top before measuring so multiline detail does not measure at
  // a narrow viewport edge, then clamp within the viewport.
  btn.getBoundingClientRect = () => ({ left: 1216, right: 1272, top: 752, bottom: 788, width: 56, height: 36 });
  let measuredAtOrigin = false;
  tip.getBoundingClientRect = () => {
    measuredAtOrigin = tip.style.left === "0px" && tip.style.top === "0px";
    return { width: 282, height: 64 };
  };
  pending[0].callback();
  assert.equal(detailNode.hidden, false, "detail should expand after detailDelay");
  assert.equal(measuredAtOrigin, true, "position() should reset left/top to 0px before measuring");
  assert.equal(tip.style.left, `${1280 - 282 - 8}px`);
  assert.equal(tip.style.top, `${752 - 64 - 6}px`);

  // Pressing pointer hides and collapses detail immediately.
  btn.dispatch("pointerdown", {});
  assert.equal(detailNode.hidden, true);
  scope.dispose();
});

test("nested Column -> Stack -> Column -> ScrollView and Refreshable -> ScrollView propagate layout-height and track rules", () => {
  const { B, Element } = runtime();
  const featuresCss = readFileSync(new URL("../templates/features.css", import.meta.url), "utf8");

  assert.ok(
    featuresCss.includes(
      ":is(.bern-vstack, .bern-layers, .bern-query, .bern-query-content, .bern-drop, .bern-gesture, .bern-refreshable-body) > .bern-layers:is(.bern-fill-height, .bern-layout-height):not(.bern-sized-height)"
    ),
    "flexible .bern-layers inside .bern-vstack / nested containers must constrain grid tracks to minmax(0, 100%)"
  );
  assert.ok(
    featuresCss.includes(".bern-refreshable-body, .bern-popover-body) > :is(.bern-fill-height, .bern-layout-height):not(.bern-inspector, .bern-sized-height)"),
    ".bern-refreshable-body must flex-stretch height-filling children with min-height: 0"
  );

  const host = new Element("div");
  const ctx = { win: "main", comp: "demo" };
  const scope = new B.Scope();
  B.within(scope, () => {
    B.Stack(host, ctx, { axis: "column" }, (outer) => {
      B.Text(outer, ctx, { content: () => "Header" });
      B.Layers(outer, ctx, {}, (layers) => {
        B.Stack(layers, ctx, { axis: "column" }, (inner) => {
          B.Text(inner, ctx, { content: () => "Tabs" });
          B.Refreshable(inner, ctx, { id: "pull", refreshing: () => false }, (body) => {
            B.ScrollView(body, ctx, {}, (scroll) => {
              B.Text(scroll, ctx, { content: () => "Item" });
            });
          }, () => {});
        });
      });
    });
  });

  const outerCol = host.children[0];
  const layersNode = outerCol.children[1];
  const innerCol = layersNode.children[0];
  const refreshable = innerCol.children[1];
  assert.equal(outerCol.classes.has("bern-layout-height"), true);
  assert.equal(layersNode.classes.has("bern-layout-height"), true);
  assert.equal(innerCol.classes.has("bern-layout-height"), true);
  assert.equal(refreshable.classes.has("bern-layout-height"), true);
  scope.dispose();
});

test("runtime palette injects scoped theme variables, aliases, and clears on invalid JSON", () => {
  const { B, F, document } = runtime();
  const appearance = B.cell("system");
  const palette = B.cell(JSON.stringify({
    accent: { light: "#112233", dark: "#445566" },
    "surface.canvas": { light: "#fafafa", dark: "#121314cc" },
    "bad role!": { light: "#ffffff", dark: "#000000" },
    "text.primary": { light: "red", dark: "#eeeeee" },
  }));

  const tickBefore = F.themeTick.peek();
  F.theme(null, () => appearance.get(), () => palette.get());
  const style = document.getElementById("bern-runtime-palette");
  assert.ok(style, "expected <style id=\"bern-runtime-palette\"> to be mounted");
  assert.equal(style.parentNode, document.head);
  assert.ok(F.themeTick.peek() > tickBefore, "themeTick should bump on initial apply");

  const css = style.textContent;
  assert.ok(css.includes("--bern-accent: #112233;"), css);
  assert.ok(css.includes("--bern-selection-background: #112233;"), css);
  assert.ok(css.includes("--bern-surface-canvas: #121314cc;"), css);
  assert.ok(css.includes("--bern-text-primary: #eeeeee;"), css);
  assert.ok(!css.includes("bad role"), css);
  assert.ok(!css.includes("red"), css);
  assert.ok(css.includes("@media (prefers-color-scheme: dark)"), css);
  assert.ok(css.includes('[data-bern-appearance="light"]'), css);
  assert.ok(css.includes('[data-bern-appearance="dark"]'), css);
  assert.ok(css.includes(".bern-appearance-light"), css);
  assert.ok(css.includes(".bern-appearance-dark"), css);

  const tickBeforeClear = F.themeTick.peek();
  palette.set("{not-json");
  assert.equal(style.textContent, "");
  assert.ok(F.themeTick.peek() > tickBeforeClear, "themeTick should bump when palette updates");

  palette.set("");
  assert.equal(style.textContent, "");
});

test("menu bar merges roles, opens nested submenus, fires reactive shortcuts, and closes cleanly", () => {
  const { B, F, Element, document, navigator, listeners } = runtime();
  const nav = new Element("nav");
  nav.className = "bern-menubar";
  const portal = new Element("div");
  portal.className = "bern-menubar-portal";
  const scope = new B.Scope();

  const canSave = B.cell(true);
  const gridOn = B.cell(false);
  const showExtra = B.cell(true);
  const saveKey = B.cell("cmd+s");
  let saved = 0;
  let extraRuns = 0;
  let subRuns = 0;

  const menuBarFn = () => [
    {
      role: "file",
      label: null,
      items: () => {
        const out = [
          {
            kind: "item",
            id: "save",
            label: () => "Save",
            shortcut: () => saveKey.get(),
            enabled: () => canSave.get(),
            action: () => { saved += 1; },
          },
          { kind: "divider" },
          {
            kind: "submenu",
            label: () => "Export",
            items: () => [
              {
                kind: "item",
                id: "export_png",
                label: () => "PNG",
                action: () => { subRuns += 1; },
              },
            ],
          },
        ];
        if (showExtra.get()) {
          out.push({
            kind: "item",
            id: "extra",
            label: () => "Extra",
            shortcut: "cmd+e",
            action: () => { extraRuns += 1; },
          });
        }
        return out;
      },
    },
    {
      role: "view",
      label: null,
      items: () => [
        {
          kind: "item",
          id: "grid",
          label: () => "Grid",
          checked: () => gridOn.get(),
          action: () => { gridOn.set(!gridOn.peek()); },
        },
      ],
    },
    {
      role: "help",
      label: null,
      items: () => [{ kind: "item", id: "docs", label: () => "Docs", action: () => {} }],
    },
    {
      role: "about",
      label: null,
      items: () => [{ kind: "item", id: "about", label: () => "About", action: () => {} }],
    },
  ];

  let ctrl;
  B.within(scope, () => {
    ctrl = B.mountMenuBar(nav, portal, {}, menuBarFn);
  });

  // `help` and `about` merge into a single top-level menu bucket, giving 3 triggers.
  assert.equal(nav.children.length, 3);
  const [fileTrigger, viewTrigger, helpTrigger] = nav.children;
  assert.equal(fileTrigger.classes.has("bern-menubar-trigger"), true);

  // Global shortcut fires without opening the menu, respects `enabled`, and unregisters when hidden.
  const dispatchKey = (key, code, mods = {}) => {
    const event = {
      target: nav,
      key,
      code,
      ctrlKey: Boolean(mods.ctrl),
      metaKey: Boolean(mods.meta),
      altKey: Boolean(mods.alt),
      shiftKey: Boolean(mods.shift),
      isComposing: false,
      preventDefault() {},
      stopImmediatePropagation() {},
    };
    for (const fn of [...(document.listeners.keydown ?? [])]) fn(event);
  };
  const cmdMod = /Mac|iPhone|iPad/.test(navigator?.platform ?? "") ? { meta: true } : { ctrl: true };
  dispatchKey("s", "KeyS", cmdMod);
  assert.equal(saved, 1);

  canSave.set(false);
  dispatchKey("s", "KeyS", cmdMod);
  assert.equal(saved, 1, "disabled item shortcut must not run");
  canSave.set(true);

  dispatchKey("e", "KeyE", cmdMod);
  assert.equal(extraRuns, 1);
  showExtra.set(false);
  dispatchKey("e", "KeyE", cmdMod);
  assert.equal(extraRuns, 1, "hidden conditional item shortcut must unregister");

  // Clicking trigger opens dropdown panel; hovering adjacent trigger switches panels.
  fileTrigger.dispatch("click", { stopPropagation() {} });
  assert.equal(ctrl.isOpen(), true);
  assert.equal(portal.children.length, 1);
  const filePanel = portal.children[0];
  assert.equal(filePanel.classes.has("bern-menubar-panel"), true);

  // Hovering submenu item opens nested panel with higher z-index; clicking submenu item runs action & closes.
  const submenuBtn = filePanel.children.find((node) => node.classes.has("bern-menubar-submenu"));
  assert.ok(submenuBtn, "expected submenu trigger in panel");
  submenuBtn.dispatch("pointerenter");
  assert.equal(portal.children.length, 2);
  const subPanel = portal.children[1];
  assert.ok(Number(subPanel.style.zIndex) > Number(filePanel.style.zIndex));
  const pngBtn = subPanel.children[0];
  pngBtn.dispatch("click", { stopPropagation() {} });
  assert.equal(subRuns, 1);
  assert.equal(ctrl.isOpen(), false);
  assert.equal(portal.children.length, 0);

  // Hover-switching between top-level menus while open, and reactive checked state.
  fileTrigger.dispatch("click", { stopPropagation() {} });
  viewTrigger.dispatch("pointerenter");
  assert.equal(portal.children.length, 1);
  const gridBtn = portal.children[0].children[0];
  assert.equal(gridBtn.getAttribute("aria-checked"), "false");
  gridOn.set(true);
  assert.equal(gridBtn.getAttribute("aria-checked"), "true");

  // Merged help+about menu contains separator between the two sources.
  helpTrigger.dispatch("pointerenter");
  assert.equal(portal.children[0].children.some((n) => n.classes.has("bern-menubar-separator")), true);

  // Escape closes open menu bar panels.
  dispatchKey("Escape", "Escape");
  assert.equal(ctrl.isOpen(), false);
  assert.equal(portal.children.length, 0);

  // Window blur closes open menu bar panels.
  fileTrigger.dispatch("click", { stopPropagation() {} });
  assert.equal(ctrl.isOpen(), true);
  for (const fn of [...(listeners.blur ?? [])]) fn({});
  assert.equal(ctrl.isOpen(), false);

  // Empty top-level CommandMenu (e.g. conditional role menu) and empty nested
  // submenus omit their triggers until an item becomes available.
  const showAppItem = B.cell(false);
  const dynamicNav = new Element("nav");
  const dynamicPortal = new Element("div");
  const dynamicScope = new B.Scope();
  B.within(dynamicScope, () => {
    B.mountMenuBar(dynamicNav, dynamicPortal, {}, () => [
      {
        role: "app",
        label: null,
        items: () => (showAppItem.get()
          ? [{ kind: "item", id: "prefs", label: () => "Settings…", action: () => {} }]
          : []),
      },
      {
        role: null,
        label: () => "Controls",
        items: () => [
          { kind: "submenu", label: () => "Empty Sub", items: () => [{ kind: "divider" }] },
          { kind: "item", id: "play", label: () => "Play", action: () => {} },
        ],
      },
    ]);
  });
  assert.equal(dynamicNav.children.length, 1, "empty top-level role menu must not mount a trigger");
  const controlsTrigger = dynamicNav.children[0];
  controlsTrigger.dispatch("click", { stopPropagation() {} });
  assert.equal(dynamicPortal.children[0].children.some((n) => n.classes.has("bern-menubar-submenu")), false);
  for (const fn of [...(listeners.blur ?? [])]) fn({});

  showAppItem.set(true);
  assert.equal(dynamicNav.children.length, 2, "top-level role menu mounts once an item is present");
  showAppItem.set(false);
  assert.equal(dynamicNav.children.length, 1, "top-level role menu unmounts when items become empty");
  dynamicScope.dispose();

  scope.dispose();
});

test("WindowManager fuses menu bar with settings, updates window.menu_bar reactively, and stylesheet defines menubar rules", () => {
  const { B, Element, resizeObservers } = runtime();
  const root = new Element("div");
  root.className = "bern-host";

  const appSpec = {
    primary: "main",
    menuBar: () => [
      { role: "file", label: null, items: () => [{ kind: "item", id: "open", label: () => "Open", action: () => {} }] },
    ],
    windows: [
      { id: "main", title: "app.name", presentation: "page", settings: false },
      { id: "prefs", title: "bern.window.settings", presentation: "dialog", settings: true },
    ],
  };

  const wm = new B.WindowManager(appSpec, root);
  // Single header strip combining menubar and settings (never two stacked headers).
  const headers = root.children.filter((n) => n.tagName === "header");
  assert.equal(headers.length, 1);
  const header = headers[0];
  assert.equal(header.classes.has("bern-appbar-menubar"), true);
  assert.equal(header.classes.has("bern-appbar-combined"), true);
  assert.equal(wm.menuBarNav.tagName, "nav");
  assert.equal(wm.menuBarNav.getAttribute("role"), "menubar");

  // Simulate desktop-width viewport (>= 768) vs narrow viewport (< 768) via ResizeObserver.
  const win = {
    manager: wm,
    menu_bar: {
      get: () => Boolean(wm.app.menuBar) && !wm.narrow.get(),
      peek: () => Boolean(wm.app.menuBar) && !wm.narrow.peek(),
    },
  };
  const seen = [];
  const scope = new B.Scope();
  B.within(scope, () => {
    B.effect(() => seen.push(win.menu_bar.get()));
  });

  wm.desktop.rect = { left: 0, top: 0, width: 1280, height: 800 };
  for (const obs of resizeObservers) obs.callback([]);
  assert.equal(wm.narrow.peek(), false);
  assert.equal(wm.menuBarNav.hidden, false);
  assert.equal(win.menu_bar.peek(), true);

  wm.desktop.rect = { left: 0, top: 0, width: 480, height: 800 };
  for (const obs of resizeObservers) obs.callback([]);
  assert.equal(wm.narrow.peek(), true);
  assert.equal(wm.menuBarNav.hidden, true);
  assert.equal(win.menu_bar.peek(), false);
  assert.equal(seen.includes(true) && seen.at(-1) === false, true);

  // When a menu bar exists without switcher or settings, narrow hides the header entirely.
  const soloRoot = new Element("div");
  const soloWm = new B.WindowManager({
    primary: "main",
    menuBar: appSpec.menuBar,
    windows: [{ id: "main", title: "app.name", presentation: "page", settings: false }],
  }, soloRoot);
  const soloHeader = soloRoot.children.find((n) => n.tagName === "header");
  soloWm.desktop.rect = { left: 0, top: 0, width: 1280, height: 800 };
  for (const obs of resizeObservers) obs.callback([]);
  assert.equal(soloHeader.hidden, false);
  soloWm.desktop.rect = { left: 0, top: 0, width: 480, height: 800 };
  for (const obs of resizeObservers) obs.callback([]);
  assert.equal(soloHeader.hidden, true);

  // Verify bern.css ships all menubar semantic styles using --bern-* variables.
  const css = readFileSync(new URL("../templates/bern.css", import.meta.url), "utf8");
  for (const selector of [
    ".bern-menubar",
    ".bern-menubar-trigger",
    ".bern-menubar-panel",
    ".bern-menubar-item",
    ".bern-menubar-submenu",
    ".bern-menubar-shortcut",
  ]) {
    assert.ok(css.includes(selector), `bern.css missing ${selector}`);
  }
  scope.dispose();
});

test("SplitPane -> Row -> Stack -> Column -> ScrollView/NativeView layout chain, NativeView layoutIntent, and Row vertical Divider rules", () => {
  const { B, Element } = runtime();
  const bernCss = readFileSync(new URL("../templates/bern.css", import.meta.url), "utf8");
  const featuresCss = readFileSync(new URL("../templates/features.css", import.meta.url), "utf8");

  // Unsized NativeView fills both axes; explicit sizing stops propagation per axis.
  const unsizedNative = new Element("div");
  unsizedNative.className = "bern-native-view";
  assert.equal(B.layoutIntent(unsizedNative, "width"), true);
  assert.equal(B.layoutIntent(unsizedNative, "height"), true);

  const sizedWidthNative = new Element("div");
  sizedWidthNative.className = "bern-native-view bern-sized-width";
  assert.equal(B.layoutIntent(sizedWidthNative, "width"), false);
  assert.equal(B.layoutIntent(sizedWidthNative, "height"), true);

  const sizedHeightNative = new Element("div");
  sizedHeightNative.className = "bern-native-view bern-sized-height";
  assert.equal(B.layoutIntent(sizedHeightNative, "width"), true);
  assert.equal(B.layoutIntent(sizedHeightNative, "height"), false);

  // Nested SplitPane -> Row -> Stack -> (Column -> ScrollView + footer) & (Stack -> NativeView)
  // propagates layout intent cleanly through trackLayout.
  const host = new Element("div");
  const ctx = { win: "main", comp: "demo" };
  const scope = new B.Scope();
  B.within(scope, () => {
    B.SplitPane(
      host,
      ctx,
      { id: "mainSplit", axis: "horizontal" },
      (paneA) => {
        B.Stack(paneA, ctx, { axis: "row" }, (row) => {
          B.Layers(row, ctx, {}, (sideStack) => {
            sideStack.classList.add("bern-sized-width");
            B.Stack(sideStack, ctx, { axis: "column" }, (col) => {
              B.ScrollView(col, ctx, {}, (scroll) => {
                B.Text(scroll, ctx, { content: () => "List item" });
              });
              B.Text(col, ctx, { content: () => "Footer" });
            });
          });
          B.Divider(row, ctx);
          B.Layers(row, ctx, {}, (canvasStack) => {
            const nativeHost = new Element("div");
            nativeHost.className = "bern-native-view";
            canvasStack.append(nativeHost);
          });
        });
      },
      (paneB) => {
        B.Layers(paneB, ctx, {}, (detailStack) => {
          B.ScrollView(detailStack, ctx, {}, (scroll) => {
            B.Text(scroll, ctx, { content: () => "Detail" });
          });
        });
      },
    );
  });

  const splitPane = host.children[0];
  const paneA = splitPane.children[0];
  const paneB = splitPane.children[2];
  const row = paneA.children[0];
  const sideStack = row.children[0];
  const divider = row.children[1];
  const canvasStack = row.children[2];
  const sideCol = sideStack.children[0];
  const detailStack = paneB.children[0];

  assert.equal(row.classes.has("bern-layout-height"), true);
  assert.equal(row.classes.has("bern-layout-width"), true);
  assert.equal(sideStack.classes.has("bern-layout-height"), true);
  assert.equal(sideStack.classes.has("bern-layout-width"), false, "explicitly width-sized Stack must not gain bern-layout-width");
  assert.equal(sideCol.classes.has("bern-layout-height"), true);
  assert.equal(divider.classes.has("bern-divider"), true);
  assert.equal(canvasStack.classes.has("bern-layout-width"), true, "Stack holding unsized NativeView must gain bern-layout-width");
  assert.equal(canvasStack.classes.has("bern-layout-height"), true, "Stack holding unsized NativeView must gain bern-layout-height");
  assert.equal(detailStack.classes.has("bern-layout-height"), true);

  // Verify bounded height & track CSS rules in features.css.
  assert.ok(
    featuresCss.includes(":is(.bern-split-first, .bern-split-second) > .bern-layers:is(.bern-fill-height, .bern-layout-height):not(.bern-sized-height)"),
    "SplitPane pane direct .bern-layers must constrain grid tracks"
  );
  assert.ok(
    featuresCss.includes(".bern-hstack > .bern-layers:is(.bern-fill-height, .bern-layout-height):not(.bern-sized-height) {\n  grid-template-rows: minmax(0, 100%);\n}"),
    "Row direct height-filling .bern-layers must constrain row track without forcing column track on intrinsic-width stacks"
  );
  assert.ok(
    featuresCss.includes(".bern-hstack > .bern-layers:is(.bern-fill-height, .bern-layout-height):not(.bern-sized-height):is(.bern-fill-width, .bern-layout-width):not(.bern-sized-width) {\n  grid-template-columns: minmax(0, 100%);\n}"),
    "Row direct width+height-filling .bern-layers must also constrain column track"
  );
  assert.ok(
    featuresCss.includes(":is(.bern-split-first, .bern-split-second) > :is(.bern-fill-height, .bern-layout-height):not(.bern-inspector, .bern-sized-height) {\n  flex: 1 1 0;\n  min-height: 0;\n}"),
    "SplitPane panes must flex-bound height-filling children with flex: 1 1 0 and min-height: 0"
  );
  assert.ok(
    featuresCss.includes(".bern-vstack > :is(.bern-scroll:not(.bern-scroll-horizontal), .bern-split-pane):not(.bern-sized-height) {\n  flex: 1 1 0;\n  min-height: 0;\n}"),
    "Vertical ScrollView and SplitPane inside Column must use flex: 1 1 0; min-height: 0"
  );
  assert.ok(
    featuresCss.includes(".bern-vstack > .bern-scroll-horizontal:not(.bern-sized-height) {\n  flex: 0 0 auto;\n}"),
    "Horizontal ScrollView inside Column must keep intrinsic height without collapsing or stealing space"
  );
  assert.ok(
    featuresCss.includes(":is(.bern-modal, .bern-window-dialog):not(.bern-sized-height) .bern-vstack > .bern-scroll:not(.bern-scroll-horizontal, .bern-sized-height) {\n  flex: 1 1 auto;\n}"),
    "Unsized modals and dialogs must keep flex: 1 1 auto for vertical ScrollView inside Column"
  );
  assert.ok(
    featuresCss.includes(".bern-popover-panel:not(.bern-sized-height) .bern-vstack:not(.bern-sized-height) > .bern-scroll:not(.bern-scroll-horizontal, .bern-sized-height) {\n  flex: 1 1 auto;\n}"),
    "Unsized popovers must keep flex: 1 1 auto for vertical ScrollView inside unsized Column"
  );
  assert.ok(
    featuresCss.includes(".bern-hstack > :is(.bern-fill-height, .bern-layout-height):not(.bern-sized-height) {\n  align-self: stretch;\n  min-height: 0;\n}"),
    "Row height-filling children must set min-height: 0"
  );
  assert.ok(
    featuresCss.includes(".bern-vstack > .bern-layers:not(.bern-fill-height, .bern-layout-height) {\n  flex-shrink: 0;\n}"),
    "Non-flexible Stack in Column must keep its intrinsic height beside ScrollView"
  );

  // Verify SplitPane height override, NativeView min-size, and Row vertical Divider rules in bern.css.
  assert.ok(bernCss.includes(".bern-vstack > .bern-split-pane:not(.bern-sized-height) {\n  height: auto;\n}"));
  assert.ok(bernCss.includes(".bern-native-view:not(.bern-sized-width) {\n  min-width: 0;\n}"));
  assert.ok(bernCss.includes(".bern-native-view:not(.bern-sized-height) {\n  min-height: 0;\n}"));
  assert.ok(bernCss.includes(".bern-divider {\n  flex: none;"));
  assert.ok(
    bernCss.includes(
      ".bern-hstack > .bern-divider {\n  flex: none;\n  align-self: stretch;\n  width: 1px;\n  height: auto;\n  border-top: 0;\n  border-left: 1px solid var(--bern-separator);\n}"
    )
  );
  assert.ok(bernCss.includes(".bern-tool-group > .bern-divider {\n  align-self: center;\n  height: 20px;"));
  assert.ok(bernCss.includes(".bern-layers > .bern-divider {\n  justify-self: stretch;\n  align-self: auto;\n}"));

  scope.dispose();
});

async function saveRuntime() {
  const memory = new WebAssembly.Memory({ initial: 1 });
  let imports;
  let blobSeq = 0;
  const blobs = new Map();
  const revoked = [];
  const downloads = [];
  const timers = [];
  const errors = [];

  class MockBlob {
    constructor(parts) {
      this.parts = parts;
      this.bytes = parts[0] instanceof Uint8Array ? new Uint8Array(parts[0]) : new Uint8Array();
    }
  }

  class MockAnchor {
    constructor(tag) {
      this.tagName = tag;
      this.style = {};
      this.parentNode = null;
      this.clicked = false;
      this.wasAttachedOnClick = false;
    }
    click() {
      this.clicked = true;
      this.wasAttachedOnClick = this.parentNode !== null;
      downloads.push({
        download: this.download,
        href: this.href,
        display: this.style.display,
        wasAttachedOnClick: this.wasAttachedOnClick,
        blob: blobs.get(this.href),
        anchor: this,
      });
    }
    remove() {
      if (this.parentNode) {
        this.parentNode.children = this.parentNode.children.filter((child) => child !== this);
        this.parentNode = null;
      }
    }
  }

  const body = {
    children: [],
    append(node) {
      this.children.push(node);
      node.parentNode = this;
    },
  };

  const globals = {
    console: { ...console, error: (...args) => errors.push(args) },
    TextEncoder,
    TextDecoder,
    URLSearchParams,
    Uint8Array,
    DataView,
    location: { search: "" },
    navigator: { platform: "MacIntel" },
    Blob: MockBlob,
    URL: {
      createObjectURL: (blob) => {
        const url = `blob:download/${++blobSeq}`;
        blobs.set(url, blob);
        return url;
      },
      revokeObjectURL: (url) => revoked.push(url),
    },
    document: {
      body,
      documentElement: body,
      createElement: (tag) => new MockAnchor(tag),
      addEventListener() {},
      removeEventListener() {},
    },
    matchMedia: () => ({ matches: false, addEventListener() {}, removeEventListener() {} }),
    setTimeout: (callback, delay) => {
      timers.push({ callback, delay });
      return timers.length;
    },
    clearTimeout() {},
    fetch: async () => ({ ok: true, arrayBuffer: async () => new ArrayBuffer(0) }),
    WebAssembly: {
      compile: async () => ({}),
      Module: { imports: () => [], exports: () => [] },
      instantiate: async (_, provided) => {
        imports = provided.bern;
        return { exports: { memory, bern_bytes_alloc: () => 0 } };
      },
    },
  };
  globals.window = globals;

  const context = vm.createContext(globals);
  for (const [name, extra] of [["bern", ["host"]], ["features", []]]) {
    const source = readFileSync(new URL(`../templates/${name}.js`, import.meta.url), "utf8");
    const exported = [...source.matchAll(/^export (?:async )?(?:class|function|const) (\w+)/gm)].map((m) => m[1]);
    const plain = source.replace(/^import .+;$/gm, "").replace(/^export /gm, "");
    vm.runInContext(
      `globalThis.${name === "bern" ? "B" : "F"} = (() => { ${plain}\nreturn { ${[...exported, ...extra].join(", ")} }; })();`,
      context,
      { filename: `${name}.js` },
    );
  }
  await context.B.host.load("test.wasm");

  const mem = () => new Uint8Array(memory.buffer);
  const putText = (offset, text) => {
    const encoded = new TextEncoder().encode(text);
    mem().set(encoded, offset);
    return [offset, encoded.length];
  };
  const readFileName = (url) => {
    const [ptr, len] = putText(64, url);
    const outLen = imports.file_name(ptr, len, 512, 256);
    if (outLen < 0) return null;
    return new TextDecoder().decode(mem().slice(512, 512 + outLen));
  };
  const writeBytes = (target, payload) => {
    const [tPtr, tLen] = putText(64, target);
    const bytes = payload instanceof Uint8Array ? payload : new TextEncoder().encode(payload);
    mem().set(bytes, 1024);
    return imports.file_write(tPtr, tLen, 1024, bytes.length);
  };
  const settle = () => new Promise((resolve) => setImmediate(resolve));

  return { B: context.B, F: context.F, window: globals, body, imports, downloads, revoked, timers, errors, readFileName, writeBytes, settle };
}

test("saveFile retains File System Access handles for repeated file_write and falls back to browser download on failure", async () => {
  const env = await saveRuntime();
  env.F.fileKinds({ image: ["png", "jpg"] });

  const pickerOpts = [];
  const writes = [];
  let failWrite = false;
  const fakeHandle = {
    name: "scene #1.png",
    async createWritable() {
      if (failWrite) throw new Error("permission revoked");
      const entry = { chunks: [], closed: false };
      writes.push(entry);
      return {
        async write(data) { entry.chunks.push(new Uint8Array(data)); },
        async close() { entry.closed = true; },
      };
    },
  };
  env.window.showSaveFilePicker = async (opts) => {
    pickerOpts.push(opts);
    return fakeHandle;
  };

  const results = [];
  env.F.saveFile("image", "draft.png", (url, name) => results.push({ url, name }));
  await env.settle();

  assert.equal(pickerOpts.length, 1);
  assert.equal(pickerOpts[0].suggestedName, "draft.png");
  assert.deepEqual(
    JSON.parse(JSON.stringify(pickerOpts[0].types)),
    [{ accept: { "image/png": [".png"], "image/jpeg": [".jpg"] } }],
  );

  assert.equal(results.length, 1);
  assert.equal(results[0].url, "save:page/1/scene%20%231.png");
  assert.equal(results[0].name, "scene #1.png");
  assert.equal(env.B.pageSaveHandles.get(results[0].url)?.handle, fakeHandle);
  assert.equal(env.readFileName(results[0].url), "scene #1.png");
  assert.equal(env.readFileName("save:page/99/other%20doc.json"), "other doc.json");
  assert.equal(env.readFileName("download:export%20%E5%BD%B1.bin"), "export 影.bin");

  // First and second writes reuse the stored handle to overwrite the same file.
  assert.equal(env.writeBytes(results[0].url, "first"), 0);
  assert.equal(env.writeBytes(results[0].url, "second"), 0);
  await env.settle();

  assert.equal(writes.length, 2);
  assert.equal(writes[0].closed, true);
  assert.equal(new TextDecoder().decode(writes[0].chunks[0]), "first");
  assert.equal(writes[1].closed, true);
  assert.equal(new TextDecoder().decode(writes[1].chunks[0]), "second");
  assert.equal(env.downloads.length, 0);
  assert.equal(env.B.pageSaveHandles.has(results[0].url), true);

  // If writing through the handle fails asynchronously, log and fall back to <a download>.
  failWrite = true;
  assert.equal(env.writeBytes(results[0].url, "fallback-bytes"), 0);
  await env.settle();

  assert.equal(env.errors.length, 1);
  assert.equal(env.downloads.length, 1);
  assert.equal(env.downloads[0].download, "scene #1.png");
  assert.equal(env.downloads[0].display, "none");
  assert.equal(env.downloads[0].wasAttachedOnClick, true);
  assert.equal(env.body.children.length, 0, "anchor removed immediately after click");
  assert.equal(new TextDecoder().decode(env.downloads[0].blob.bytes), "fallback-bytes");
  assert.equal(env.timers.length, 1);
  assert.equal(env.timers[0].delay, 60000);
  env.timers[0].callback();
  assert.deepEqual(env.revoked, [env.downloads[0].href]);
});

test("saveFile ignores AbortError, degrades non-abort errors and unsupported browsers to download:, and file_write triggers downloads", async () => {
  const env = await saveRuntime();

  // 1. User cancels picker (AbortError): callback must NOT fire.
  env.window.showSaveFilePicker = async () => {
    const err = new Error("User aborted");
    err.name = "AbortError";
    throw err;
  };
  const aborted = [];
  env.F.saveFile("any", "cancel.txt", (url, name) => aborted.push({ url, name }));
  await env.settle();
  assert.deepEqual(aborted, []);
  assert.equal(env.B.pageSaveHandles.size, 0);

  // 2. Non-AbortError (e.g. SecurityError / NotAllowedError in headless or sandbox): degrades to download:.
  env.window.showSaveFilePicker = async () => {
    const err = new Error("Not allowed");
    err.name = "SecurityError";
    throw err;
  };
  const degraded = [];
  env.F.saveFile("any", "my report.txt", (url, name) => degraded.push({ url, name }));
  await env.settle();
  assert.deepEqual(degraded, [{ url: "download:my%20report.txt", name: "my report.txt" }]);

  // 3. Synchronous throw (non-AbortError) also degrades cleanly.
  env.window.showSaveFilePicker = () => {
    throw new TypeError("Unsupported options");
  };
  const syncDegraded = [];
  env.F.saveFile(".custom", () => "data.custom", (url, name) => syncDegraded.push({ url, name }));
  assert.deepEqual(syncDegraded, [{ url: "download:data.custom", name: "data.custom" }]);

  // 4. Browser without showSaveFilePicker (Safari / Firefox / plain HTTP): immediate download: fallback.
  delete env.window.showSaveFilePicker;
  const noApi = [];
  env.F.saveFile("any", "notes #2.md", (url, name) => noApi.push({ url, name }));
  assert.deepEqual(noApi, [{ url: "download:notes%20%232.md", name: "notes #2.md" }]);

  // 5. file_write handles download:, file:, plain filenames, and rejects empty targets.
  assert.equal(env.writeBytes("", "nope"), -1);
  assert.equal(env.writeBytes(noApi[0].url, "hello markdown"), 0);
  assert.equal(env.writeBytes("file:///tmp/out%20file.bin", "bin"), 0);
  assert.equal(env.writeBytes("plain.json", "{}"), 0);
  assert.equal(env.writeBytes("download:", "empty"), 0);

  assert.deepEqual(
    env.downloads.map((d) => d.download),
    ["notes #2.md", "out file.bin", "plain.json", "download"],
  );
  assert.equal(env.body.children.length, 0);
  assert.equal(new TextDecoder().decode(env.downloads[0].blob.bytes), "hello markdown");
  assert.equal(env.timers.length, 4);
  for (const timer of env.timers) {
    assert.equal(timer.delay, 60000);
    timer.callback();
  }
  assert.deepEqual(env.revoked, env.downloads.map((d) => d.href));
});

test("Text(align:) applies optional alignment classes and maxWidth binds cleanly without locking width", () => {
  const { B, F, Element } = runtime();
  const root = new Element("div");
  const scope = new B.Scope();
  const ctx = { win: "main", comp: "demo" };
  const cap = B.cell(480);

  B.within(scope, () => {
    B.Text(root, ctx, { content: () => "Plain" });
    B.Text(root, ctx, { content: () => "Lead", align: "leading" });
    B.Text(root, ctx, { content: () => "Mid", align: "center" });
    B.Text(root, ctx, { content: () => "End", align: "trailing" });
    F.MarkedText(root, ctx, { content: () => "Marked", mark: "accent", align: "center" });
    B.Stack(root, ctx, { axis: "column" }, (p) => {
      F.bindLength(p, "maxWidth", () => cap.get(), null);
    });
    B.Stack(root, ctx, { axis: "row", maxWidth: () => cap.get() }, () => {});
  });

  const [plain, lead, mid, end, marked, col, row] = root.children;
  assert.equal(plain.classList.contains("bern-text-align-leading"), false);
  assert.equal(plain.classList.contains("bern-text-align-center"), false);
  assert.equal(plain.classList.contains("bern-text-align-trailing"), false);
  assert.equal(lead.classList.contains("bern-text-align-leading"), true);
  assert.equal(mid.classList.contains("bern-text-align-center"), true);
  assert.equal(end.classList.contains("bern-text-align-trailing"), true);
  assert.equal(marked.children.some((child) => child.classList.contains("bern-text-align-center")), true);

  // Positive maxWidth sets CSS maxWidth without adding bern-sized-width.
  assert.equal(col.style.maxWidth, "480px");
  assert.equal(col.classList.contains("bern-sized-width"), false);
  assert.equal(row.style.maxWidth, "480px");
  assert.equal(row.classList.contains("bern-sized-width"), false);

  // Zero or negative maxWidth clears the cap.
  cap.set(0);
  assert.equal(col.style.maxWidth, "");
  assert.equal(row.style.maxWidth, "");
  cap.set(-120);
  assert.equal(col.style.maxWidth, "");
  assert.equal(row.style.maxWidth, "");

  // Returning to positive restores the cap.
  cap.set(360);
  assert.equal(col.style.maxWidth, "360px");
  assert.equal(row.style.maxWidth, "360px");

  scope.dispose();
});

test("WindowDragArea drags floating windows without blocking buttons, and WindowManager supports keyed multi-instance windows, SessionCommand trailing keys, and hideOnDeactivate", () => {
  const bernSource = readFileSync(new URL("../templates/bern.js", import.meta.url), "utf8");
  class Element {
    constructor(tag, nodeType = 1) {
      this.tagName = tag;
      this.nodeType = nodeType;
      this.childNodes = [];
      this.attributes = {};
      this.dataset = {};
      this.events = {};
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
    set className(value) { this.classes = new Set(value.split(/\s+/).filter(Boolean)); }
    get className() { return [...this.classes].join(" "); }
    setAttribute(name, value) { this.attributes[name] = String(value); }
    getAttribute(name) { return this.attributes[name] ?? null; }
    removeAttribute(name) { delete this.attributes[name]; }
    hasAttribute(name) { return name in this.attributes; }
    addEventListener(name, callback) { (this.events[name] ??= []).push(callback); }
    removeEventListener(name, callback) { this.events[name] = (this.events[name] ?? []).filter((one) => one !== callback); }
    get children() { return this.childNodes.filter((child) => child.nodeType === 1); }
    get offsetWidth() { return this.rect?.width ?? 320; }
    get offsetHeight() { return this.rect?.height ?? 200; }
    get clientWidth() { return this.rect?.width ?? 1200; }
    get clientHeight() { return this.rect?.height ?? 800; }
    getBoundingClientRect() {
      const left = Number.parseFloat(this.style.left) || (this.rect?.left ?? 0);
      const top = Number.parseFloat(this.style.top) || (this.rect?.top ?? 0);
      return { left, top, width: this.offsetWidth, height: this.offsetHeight };
    }
    closest(selector) {
      const hit = selector.split(",").some((part) => {
        const t = part.trim();
        if (t.startsWith(".")) return this.classes.has(t.slice(1));
        if (t === '[data-bern-drag-handle="1"]') return this.attributes["data-bern-drag-handle"] === "1";
        if (t === '[role="button"]') return this.attributes.role === "button";
        if (t === '[contenteditable="true"]') return this.attributes.contenteditable === "true";
        return this.tagName.toLowerCase() === t.toLowerCase();
      });
      if (hit) return this;
      return this.parentElement?.closest(selector) ?? null;
    }
    querySelector() { return null; }
    setPointerCapture(id) { this.captured = id; }
    remove() {
      if (this.parentNode) this.parentNode.childNodes = this.parentNode.childNodes.filter((c) => c !== this);
      this.parentNode = this.parentElement = null;
    }
    append(...children) {
      for (const child of children) {
        if (child.nodeType === 11) this.append(...child.childNodes.splice(0));
        else { this.childNodes.push(child); child.parentNode = this; child.parentElement = this.nodeType === 1 ? this : null; }
      }
    }
    prepend(...children) {
      for (const child of children.reverse()) {
        this.childNodes.unshift(child);
        child.parentNode = this;
        child.parentElement = this.nodeType === 1 ? this : null;
      }
    }
    replaceChildren(...children) {
      for (const child of [...this.childNodes]) child.remove();
      this.append(...children);
    }
    dispatch(name, init = {}) {
      for (const cb of [...(this.events[name] ?? [])]) {
        cb({ target: this, preventDefault() {}, stopPropagation() {}, ...init });
      }
    }
  }

  const globalListeners = {};
  const globals = {
    console, TextEncoder, TextDecoder, Uint8Array, DataView,
    addEventListener(name, cb) { (globalListeners[name] ??= []).push(cb); },
    removeEventListener(name, cb) { globalListeners[name] = (globalListeners[name] ?? []).filter((f) => f !== cb); },
    requestAnimationFrame() {},
    matchMedia: () => ({ matches: false, addEventListener() {} }),
    navigator: { maxTouchPoints: 0, userAgent: "" },
    ResizeObserver: class { observe() {} disconnect() {} },
    MutationObserver: class { observe() {} disconnect() {} },
    document: {
      fullscreenElement: null,
      activeElement: null,
      visibilityState: "visible",
      hasFocus: () => true,
      createElement: (tag) => new Element(tag),
      createElementNS: (_, tag) => new Element(tag),
      createTextNode: (text) => ({ nodeType: 3, textContent: text, remove() {} }),
      createDocumentFragment: () => new Element("#fragment", 11),
      addEventListener() {},
      removeEventListener() {},
    },
  };
  globals.window = globals;
  globals.globalThis = globals;
  const context = vm.createContext(globals);
  vm.runInContext(
    bernSource.replace(/^export /gm, "") +
      "\nglobalThis.__test = { Writer, Reader, cell, WindowManager, WindowDragArea, host, sessionRequest, setManager: (m) => { manager = m; }, openWindow, closeWindow, activateWindow };",
    context,
  );
  const T = context.__test;

  // Stub WASM host calls to verify keyed vs unkeyed window opening and session replies.
  let nextGen = 1n;
  const openedCalls = [];
  const closedCalls = [];
  const sessionReplies = [];
  const encodeOpened = (kind, key) => {
    const w = new T.Writer();
    const gen = nextGen++;
    w.u8(0);
    w.u64(gen);
    w.text(key ? `tool@${key}#${gen}` : `win${kind}#${gen}`);
    w.u32(0);
    return w.finish();
  };
  T.host.windowOpened = (kind) => {
    openedCalls.push({ kind, key: "" });
    return encodeOpened(kind, "");
  };
  T.host.windowOpenedKeyed = (kind, key) => {
    openedCalls.push({ kind, key });
    return encodeOpened(kind, key);
  };
  T.host.windowClosed = (kind, generation) => closedCalls.push({ kind, generation });
  T.host.windowFacts = () => {};
  T.host.requestClose = () => {
    const w = new T.Writer();
    w.u8(0);
    w.u8(0);
    return new T.Reader(w.finish());
  };
  T.host.sessionComplete = (request, bytes) => sessionReplies.push({ request, bytes });

  const autoHide = T.cell(true);
  const renderedKeys = [];
  const renderedHandles = new Map();
  const root = new Element("div");
  const wm = new T.WindowManager({
    primary: "main",
    sessions: [],
    windows: [
      { id: "main", title: "app.name", presentation: "page", settings: false, multi: false, render() {} },
      {
        id: "tool",
        title: "win.tool",
        presentation: "floating",
        settings: false,
        resizable: true,
        multi: true,
        width: 320,
        height: 200,
        hideOnDeactivate: () => autoHide.get(),
        render(p, ctx) {
          renderedKeys.push(ctx.win.key);
          T.WindowDragArea(p, ctx, (handle) => {
            const title = new Element("span");
            const btn = new Element("button");
            handle.append(title, btn);
            renderedHandles.set(ctx.win.key, { handle, title, btn });
          });
        },
      },
    ],
  }, root);
  wm.desktop.rect = { left: 0, top: 0, width: 1200, height: 800 };
  T.setManager(wm);

  // 1. Multi-instance keyed open creates distinct slots, invokes windowOpenedKeyed, and populates win.key.
  const winA = wm.open("tool", "card-a");
  const winB = wm.open("tool", "card-b");
  assert.equal(winA.key, "card-a");
  assert.equal(winB.key, "card-b");
  assert.equal(winA.slot, "tool\0card-a");
  assert.equal(winB.slot, "tool\0card-b");
  assert.equal(wm.windows.get("tool\0card-a"), winA);
  assert.equal(wm.windows.get("tool\0card-b"), winB);
  assert.deepEqual(openedCalls, [
    { kind: 1, key: "card-a" },
    { kind: 1, key: "card-b" },
  ]);
  assert.deepEqual(renderedKeys, ["card-a", "card-b"]);

  // Reopening an existing key activates it without opening a duplicate.
  const sameA = wm.open("tool", "card-a");
  assert.equal(sameA, winA);
  assert.equal(wm.active.peek(), winA);
  assert.equal(openedCalls.length, 2);

  // 2. WindowDragArea carries data-bern-drag-handle="1" and drags the floating panel, while inner buttons do not drag.
  const partsA = renderedHandles.get("card-a");
  assert.equal(partsA.handle.getAttribute("data-bern-drag-handle"), "1");
  winA.element.style.left = "100px";
  winA.element.style.top = "100px";
  winA.element.rect = { left: 100, top: 100, width: 320, height: 200 };
  const bodyA = winA.element.children.find((c) => c.classList.contains("bern-window-body"));
  // Clicking the inner button must not start dragging.
  bodyA.dispatch("pointerdown", { button: 0, pointerId: 1, clientX: 110, clientY: 110, target: partsA.btn });
  bodyA.dispatch("pointermove", { pointerId: 1, clientX: 210, clientY: 160 });
  bodyA.dispatch("pointerup", { pointerId: 1, clientX: 210, clientY: 160 });
  assert.equal(winA.element.style.left, "100px");
  assert.equal(winA.element.style.top, "100px");
  // Dragging from non-interactive child inside WindowDragArea moves the window.
  bodyA.dispatch("pointerdown", { button: 0, pointerId: 2, clientX: 110, clientY: 110, target: partsA.title });
  bodyA.dispatch("pointermove", { pointerId: 2, clientX: 210, clientY: 160 });
  bodyA.dispatch("pointerup", { pointerId: 2, clientX: 210, clientY: 160 });
  assert.equal(winA.element.style.left, "200px");
  assert.equal(winA.element.style.top, "150px");
  assert.equal(winA.state.peek().frame.x, 200);
  assert.equal(winA.state.peek().frame.y, 150);

  // 3. hideOnDeactivate toggles .bern-hidden-on-deactivate on window blur/focus and reacts to condition changes.
  for (const fn of [...(globalListeners.blur ?? [])]) fn({});
  assert.equal(winA.root.classList.contains("bern-hidden-on-deactivate"), true);
  assert.equal(winB.root.classList.contains("bern-hidden-on-deactivate"), true);
  autoHide.set(false);
  assert.equal(winA.root.classList.contains("bern-hidden-on-deactivate"), false);
  autoHide.set(true);
  assert.equal(winA.root.classList.contains("bern-hidden-on-deactivate"), true);
  for (const fn of [...(globalListeners.focus ?? [])]) fn({});
  assert.equal(winA.root.classList.contains("bern-hidden-on-deactivate"), false);

  // 4. SessionCommand 8 (WindowOpen), 10 (WindowActivate), 9 (WindowClose) decode optional trailing key.
  const openCmd = new T.Writer();
  openCmd.u32(8);
  openCmd.text("tool");
  openCmd.u8(1);
  openCmd.text("card-c");
  T.sessionRequest(101n, openCmd.finish());
  assert.ok(wm.windows.has("tool\0card-c"));
  const openReply = new T.Reader(sessionReplies.at(-1).bytes);
  assert.equal(openReply.u8(), 0);
  assert.equal(openReply.u32(), 8);
  assert.equal(openReply.text(), "tool@card-c#3");

  const actCmd = new T.Writer();
  actCmd.u32(10);
  actCmd.text("tool");
  actCmd.u8(1);
  actCmd.text("card-b");
  T.sessionRequest(102n, actCmd.finish());
  assert.equal(wm.active.peek(), winB);

  const closeCmd = new T.Writer();
  closeCmd.u32(9);
  closeCmd.text("tool");
  closeCmd.u8(1);
  closeCmd.text("card-a");
  T.sessionRequest(103n, closeCmd.finish());
  assert.equal(wm.windows.has("tool\0card-a"), false);
  assert.equal(wm.windows.has("tool\0card-b"), true);
  assert.equal(wm.windows.has("tool\0card-c"), true);
  assert.equal(closedCalls.length, 1);

  // Clean up remaining instances via exported helper.
  T.closeWindow("tool", "card-b");
  T.closeWindow("tool", "card-c");
  assert.equal(wm.windows.size, 0);
});

test("a styled Stack layers surface paints its hover background from the semantic role", () => {
  const { B, Element } = runtime();
  const root = new Element("div");
  const scope = new B.Scope();
  B.within(scope, () => {
    B.Layers(root, { comp: "demo" }, {
      style: {
        draws: true,
        base: { background: { role: "surface.raised" } },
        hover: { background: { role: "fill.subtle" } },
      },
    }, () => {});
  });
  const layers = root.children[0];
  assert.equal(layers.style.background, "var(--bern-surface-raised)");
  layers.dispatch("pointerenter", { pointerType: "mouse" });
  assert.equal(layers.style.background, "var(--bern-fill-subtle)");
  layers.dispatch("pointerleave", { pointerType: "mouse" });
  assert.equal(layers.style.background, "var(--bern-surface-raised)");
  scope.dispose();
});

function repeatButtonFixture(kind = "button", { delay, interval, initialRepeat = true } = {}) {
  const env = runtime();
  const { B, F, Element } = env;
  const root = new Element("root"), scope = new B.Scope();
  const calls = [], enabled = B.cell(true), repeat = B.cell(initialRepeat);
  const props = {
    label: () => "Step",
    enabled: () => enabled.get(),
    repeat: () => repeat.get(),
    ...(delay !== undefined ? { repeatDelay: delay } : {}),
    ...(interval !== undefined ? { repeatInterval: interval } : {}),
  };
  B.within(scope, () => {
    if (kind === "content") {
      F.ContentButton(root, {}, props, () => calls.push("step"), () => {});
    } else if (kind === "icon") {
      B.IconButton(root, {}, { ...props, icon: "plus" }, () => calls.push("step"));
    } else {
      B.Button(root, {}, props, () => calls.push("step"));
    }
  });
  const node = root.children[0];
  node.rect = { left: 10, top: 10, width: 40, height: 40 };
  const fireNextTimer = () => {
    const next = env.timers.find((t) => !t.cancelled && !t.done);
    if (!next) return null;
    next.done = true;
    next.callback();
    return next.delay;
  };
  const pendingTimers = () => env.timers.filter((t) => !t.cancelled && !t.done);
  return { ...env, node, root, scope, calls, enabled, repeat, fireNextTimer, pendingTimers };
}

test("Button, ContentButton and IconButton support press-and-hold repeat without release double-fire", () => {
  for (const kind of ["button", "content", "icon"]) {
    const f = repeatButtonFixture(kind);
    assert.equal(f.node.classList.contains("bern-repeat-button"), true, kind);

    // Short press (released before delay): single normal click.
    f.node.dispatch("pointerdown", { button: 0, pointerId: 1, clientX: 20, clientY: 20 });
    assert.equal(f.pendingTimers().length, 1, kind);
    assert.equal(f.pendingTimers()[0].delay, 350, kind);
    for (const cb of [...f.document.listeners.pointerup]) cb({ pointerId: 1, clientX: 20, clientY: 20 });
    assert.equal(f.pendingTimers().length, 0, kind);
    assert.equal(f.node.dispatch("click", { detail: 1, clientX: 20, clientY: 20 }), false, kind);
    assert.equal(f.calls.length, 1, kind);

    // Hold past delay -> initial fire + repeated interval fires; release click suppressed.
    f.calls.length = 0;
    f.node.dispatch("pointerdown", { button: 0, pointerId: 2, clientX: 20, clientY: 20 });
    assert.equal(f.fireNextTimer(), 350, kind);
    assert.equal(f.calls.length, 1, kind);
    assert.equal(f.fireNextTimer(), 100, kind);
    assert.equal(f.fireNextTimer(), 100, kind);
    assert.equal(f.calls.length, 3, kind);
    for (const cb of [...f.document.listeners.pointerup]) cb({ pointerId: 2, clientX: 20, clientY: 20 });
    assert.equal(f.pendingTimers().length, 0, kind);
    assert.equal(f.node.dispatch("click", { detail: 1, clientX: 20, clientY: 20 }), true, kind);
    assert.equal(f.calls.length, 3, kind);

    // Keyboard activation (detail === 0) always fires once immediately.
    assert.equal(f.node.dispatch("click", { detail: 0 }), false, kind);
    assert.equal(f.calls.length, 4, kind);

    f.scope.dispose();
  }
});

test("Repeat timers stop immediately on drag, leaving bounds, cancel, contextmenu, blur, hidden, disable, repeat=false and cleanup", () => {
  const fCustom = repeatButtonFixture("button", { delay: 0.5, interval: 0.05 });
  fCustom.node.dispatch("pointerdown", { button: 0, pointerId: 1, clientX: 20, clientY: 20 });
  assert.equal(fCustom.fireNextTimer(), 500);
  assert.equal(fCustom.fireNextTimer(), 50);
  assert.equal(fCustom.calls.length, 2);
  fCustom.scope.dispose();
  assert.equal(fCustom.pendingTimers().length, 0);

  // Touch long-press contextmenu must prevent default menu WITHOUT aborting repeat.
  {
    const f = repeatButtonFixture("icon");
    f.node.dispatch("pointerdown", { button: 0, pointerType: "touch", pointerId: 1, clientX: 12, clientY: 12 });
    assert.equal(f.fireNextTimer(), 350);
    assert.equal(f.calls.length, 1);
    assert.equal(f.node.dispatch("contextmenu", { button: 0, pointerType: "touch" }), true);
    assert.equal(f.pendingTimers().length, 1, "touch contextmenu must keep repeat running");
    assert.equal(f.fireNextTimer(), 100);
    assert.equal(f.calls.length, 2);
    for (const cb of [...f.document.listeners.pointerup]) cb({ pointerId: 1, clientX: 12, clientY: 12 });
    assert.equal(f.node.dispatch("click", { detail: 1 }), true, "release click after touch repeat stays suppressed");
    assert.equal(f.calls.length, 2);
    f.scope.dispose();
  }

  for (const how of ["drag", "outside", "pointercancel", "contextmenu", "blur", "hidden", "disabled", "repeatOff", "dispose"]) {
    const f = repeatButtonFixture("icon");
    f.node.dispatch("pointerdown", { button: 0, pointerType: "mouse", pointerId: 1, clientX: 12, clientY: 12 });
    assert.equal(f.fireNextTimer(), 350, how);
    assert.equal(f.calls.length, 1, how);
    assert.equal(f.pendingTimers().length, 1, how);
    const repeatTimer = f.pendingTimers()[0];

    if (how === "drag") {
      for (const cb of [...f.document.listeners.pointermove]) cb({ pointerId: 1, clientX: 30, clientY: 12 });
    } else if (how === "outside") {
      // Moved only 4px (< 10px threshold) but outside left edge (rect.left = 10).
      for (const cb of [...f.document.listeners.pointermove]) cb({ pointerId: 1, clientX: 8, clientY: 12 });
    } else if (how === "pointercancel") {
      for (const cb of [...f.document.listeners.pointercancel]) cb({ pointerId: 1, clientX: 12, clientY: 12 });
    } else if (how === "contextmenu") {
      assert.equal(f.node.dispatch("contextmenu", { button: 2, pointerType: "mouse" }), true, "secondary mouse contextmenu must prevent default and stop repeat");
    } else if (how === "blur") {
      for (const cb of [...f.listeners.blur]) cb();
    } else if (how === "hidden") {
      f.document.hidden = true;
      for (const cb of [...f.document.listeners.visibilitychange]) cb();
      f.document.hidden = false;
    } else if (how === "disabled") {
      f.enabled.set(false);
      f.flushMicrotasks();
    } else if (how === "repeatOff") {
      f.repeat.set(false);
      f.flushMicrotasks();
      assert.equal(f.node.classList.contains("bern-repeat-button"), false);
    } else if (how === "dispose") {
      f.scope.dispose();
    }

    assert.equal(repeatTimer.cancelled, true, how);
    if (how !== "hidden") {
      assert.equal(f.pendingTimers().length, 0, how);
    }
    assert.equal(f.calls.length, 1, how);
    // Even after leaving bounds without a click, a subsequent keyboard activation still works.
    if (how === "outside") {
      for (const cb of [...f.document.listeners.pointerup]) cb({ pointerId: 1, clientX: 8, clientY: 12 });
      assert.equal(f.node.dispatch("click", { detail: 0 }), false);
      assert.equal(f.calls.length, 2);
    }
    f.scope.dispose();
  }

  // Non-repeating state never starts repeat timers or prevents contextmenu.
  const fOff = repeatButtonFixture("button", { initialRepeat: false });
  assert.equal(fOff.node.classList.contains("bern-repeat-button"), false);
  fOff.node.dispatch("pointerdown", { button: 0, pointerId: 1, clientX: 20, clientY: 20 });
  assert.equal(fOff.pendingTimers().length, 0);
  assert.equal(fOff.node.dispatch("contextmenu"), false);
  fOff.scope.dispose();
});

test("Menu evaluates dynamic item factories on open and keeps controls and shortcuts reactive", () => {
  const { B, Element, document } = runtime();
  const scope = new B.Scope();
  const root = new Element("root");
  const showExtra = B.cell(false);
  const rows = B.cell([{ id: "a", title: "Alpha" }]);
  const hits = [];
  const baseCtx = { comp: "panel" };

  B.within(scope, () => {
    B.Menu(root, baseCtx, { id: "actions", label: () => "Actions", hideDisabled: true }, () => {
      const out = [];
      if (showExtra.get()) {
        out.push({
          id: "extra",
          label: () => "Extra",
          shortcut: "cmd+e",
          action: () => hits.push("extra"),
          ctx: baseCtx,
        });
        out.push(null);
      }
      for (const row of rows.get()) {
        const key = () => String(row.id);
        const rowCtx = { ...baseCtx, key, keys: [...(baseCtx.keys ?? []), key] };
        out.push({
          id: "pick",
          label: () => row.title,
          action: () => hits.push(row.id),
          ctx: rowCtx,
        });
      }
      return out;
    });
  });

  const menu = root.children[0].children[1];
  menu.hidePopover = () => menu.dispatch("beforetoggle", { newState: "closed" });
  assert.equal(menu.children.length, 0, "dynamic menu items stay lazy until opened");
  assert.deepEqual(
    Array.from(B.controlEntries(), (e) => e.target()),
    ["panel.pick[a]", "panel.actions"],
  );

  // First open shows initial row with keyed target.
  menu.dispatch("beforetoggle", { newState: "open" });
  assert.equal(menu.children.length, 1);
  assert.equal(menu.children[0].getAttribute("data-bern-target"), "panel.pick[a]");
  menu.dispatch("beforetoggle", { newState: "closed" });
  assert.equal(menu.children.length, 0);

  // Mutating state updates control registrations while closed and rebuilds DOM on next open.
  showExtra.set(true);
  rows.set([
    { id: "b", title: "Beta" },
    { id: "c", title: "Gamma" },
  ]);
  assert.deepEqual(
    Array.from(B.controlEntries(), (e) => e.target()),
    ["panel.actions", "panel.extra", "panel.pick[b]", "panel.pick[c]"],
  );

  // Shortcut on dynamically mounted item fires while menu is closed.
  for (const fn of [...(document.listeners.keydown ?? [])]) {
    fn({ target: root, key: "e", code: "KeyE", metaKey: true, ctrlKey: false, altKey: false, shiftKey: false, repeat: false, preventDefault() {} });
  }
  assert.deepEqual(hits, ["extra"]);

  // Reopen renders latest items: Extra, separator, Beta, Gamma.
  menu.dispatch("beforetoggle", { newState: "open" });
  assert.equal(menu.children.length, 4);
  assert.equal(menu.children[0].getAttribute("data-bern-target"), "panel.extra");
  assert.equal(menu.children[1].getAttribute("role"), "separator");
  assert.equal(menu.children[2].getAttribute("data-bern-target"), "panel.pick[b]");
  assert.equal(menu.children[3].getAttribute("data-bern-target"), "panel.pick[c]");

  menu.children[2].dispatch("click");
  assert.deepEqual(hits, ["extra", "b"]);

  menu.dispatch("beforetoggle", { newState: "closed" });
  scope.dispose();
  assert.equal(B.controlEntries().length, 0);
});

test("Menu dynamic item shortcuts respect keep-alive pageActive scope guard", () => {
  const { B, Element, document } = runtime();
  const pageActive = B.cell(true);
  const scope = new B.Scope();
  scope.pageActive = pageActive;
  const root = new Element("root");
  const showItem = B.cell(true);
  const hits = [];
  const baseCtx = { comp: "kept", pageActive };

  B.within(scope, () => {
    B.Menu(root, baseCtx, { id: "actions", label: () => "Actions" }, () => {
      if (!showItem.get()) return [];
      return [
        {
          id: "ping",
          label: () => "Ping",
          shortcut: "cmd+e",
          action: () => hits.push("ping"),
          ctx: baseCtx,
        },
      ];
    });
  });

  const fireShortcut = () => {
    for (const fn of [...(document.listeners.keydown ?? [])]) {
      fn({ target: root, key: "e", code: "KeyE", metaKey: true, ctrlKey: false, altKey: false, shiftKey: false, repeat: false, preventDefault() {} });
    }
  };

  fireShortcut();
  assert.deepEqual(hits, ["ping"]);

  // Backgrounded keep-alive page must suppress dynamic menu shortcuts even after reactive rebuild.
  pageActive.set(false);
  showItem.set(false);
  showItem.set(true);
  fireShortcut();
  assert.deepEqual(hits, ["ping"]);

  // Returning to the page restores the shortcut.
  pageActive.set(true);
  fireShortcut();
  assert.deepEqual(hits, ["ping", "ping"]);

  scope.dispose();
});

test("horizontal ScrollView omits bern-fill-height while vertical keeps it", () => {
  const { B, F, Element } = runtime();
  const root = new Element("root");
  B.ScrollView(root, {}, { axis: "horizontal" }, () => {});
  B.ScrollView(root, {}, { axis: "vertical" }, () => {});
  F.ScrollView(root, {}, { axis: "horizontal" }, () => {});
  F.ScrollView(root, {}, { axis: "vertical" }, () => {});
  assert.equal(root.children[0].classList.contains("bern-fill-height"), false);
  assert.equal(root.children[0].classList.contains("bern-fill-width"), true);
  assert.equal(root.children[1].classList.contains("bern-fill-height"), true);
  assert.equal(root.children[2].classList.contains("bern-fill-height"), false);
  assert.equal(root.children[3].classList.contains("bern-fill-height"), true);
});

test("Navigation hides root toolbar and title when a destination is pushed", () => {
  const { B, Element } = runtime();
  const scope = new B.Scope();
  const page = B.page();
  const root = new Element("root");
  const path = B.cell([]);
  let header;

  B.within(scope, () => {
    header = B.pageHeader({ page }, null, false);
    B.Navigation(root, { comp: "settings", page }, { id: "stack", path }, (p, ctx) => {
      B.pageTitle(ctx, () => "Settings");
      B.tools(ctx, (holder) => holder.append(new Element("button")), { placement: "leading" });
      p.append(new Element("div"));
    }, (p, ctx, route) => {
      B.pageTitle(ctx, () => `Sub ${route()}`);
      p.append(new Element("div"));
    });
  });

  const backBtn = header.children[0];
  const leadingGroup = page.leadingTools.children[0];
  const titleEl = header.children[2];

  assert.equal(backBtn.hidden, true);
  assert.equal(leadingGroup.hidden, false);
  assert.equal(titleEl.textContent, "Settings");
  assert.equal(page.toolCount.peek(), 1);

  path.set(["general"]);
  assert.equal(backBtn.hidden, false);
  assert.equal(leadingGroup.hidden, true);
  assert.equal(titleEl.textContent, "Sub general");
  assert.equal(page.toolCount.peek(), 0);

  path.set([]);
  assert.equal(backBtn.hidden, true);
  assert.equal(leadingGroup.hidden, false);
  assert.equal(titleEl.textContent, "Settings");
  assert.equal(page.toolCount.peek(), 1);

  scope.dispose();
});

test("shell Tabs switch between bottom bar (portrait compact), rail (short landscape), and default top bar", () => {
  const { B, Element } = runtime();
  const scope = new B.Scope();
  const win = {
    dialog: false,
    compact: B.cell(true),
    short: B.cell(false),
    tv: B.cell(false),
  };
  const selection = B.cell("a");
  const root = new Element("root");
  const modalHost = new Element("root");
  const sheetHost = new Element("root");
  const formHost = new Element("root");
  const nestedShellHost = new Element("root");
  let modalTabs = null;
  let sheetTabs = null;
  let formTabs = null;
  let innerPanelTabs = null;
  const floatingWin = { dialog: false, floating: true, compact: B.cell(true), short: B.cell(false), tv: B.cell(false) };
  const floatingRoot = new Element("root");

  B.within(scope, () => {
    B.Tabs(root, { comp: "shell", win }, { id: "tabs", selection }, (bar, ctx) => {
      B.Tab(bar, ctx, { value: "a", name: "a", label: () => "Home", build: () => {} });
      B.Tab(bar, ctx, { value: "b", name: "b", label: () => "Library", build: () => {} });
    });
    // Real container wrappers build children before appending to the host dialog/form/panel.
    B.Modal(modalHost, { comp: "modal", win }, { width: 400 }, (p, ctx) => {
      B.Stack(p, ctx, { axis: "column" }, (sp, sctx) => {
        B.Tabs(sp, sctx, { id: "modal_tabs", selection }, (bar, tctx) => {
          B.Tab(bar, tctx, { value: "a", name: "a", label: () => "A", build: () => {} });
        });
        modalTabs = sp.children[0];
      });
    });
    B.BottomSheet(sheetHost, { comp: "sheet", win }, {}, (p, ctx) => {
      B.Tabs(p, ctx, { id: "sheet_tabs", selection }, (bar, tctx) => {
        B.Tab(bar, tctx, { value: "a", name: "a", label: () => "A", build: () => {} });
      });
      sheetTabs = p.children[0];
    });
    B.Form(formHost, { comp: "form", win }, {}, (p, ctx) => {
      B.Tabs(p, ctx, { id: "form_tabs", selection }, (bar, tctx) => {
        B.Tab(bar, tctx, { value: "a", name: "a", label: () => "A", build: () => {} });
      });
      formTabs = p.children[0];
    });
    B.Tabs(nestedShellHost, { comp: "outer", win }, { id: "outer_tabs", selection }, (bar, ctx) => {
      B.Tab(bar, ctx, {
        value: "a",
        name: "a",
        label: () => "Outer",
        build: (slot, pctx) => {
          B.Stack(slot, pctx, { axis: "column" }, (sp, sctx) => {
            B.Tabs(sp, sctx, { id: "inner_tabs", selection }, (ib, itctx) => {
              B.Tab(ib, itctx, { value: "a", name: "a", label: () => "Inner", build: () => {} });
            });
            innerPanelTabs = sp.children[0];
          });
        },
      });
    });
    B.Tabs(floatingRoot, { comp: "float", win: floatingWin }, { id: "float_tabs", selection }, (bar, ctx) => {
      B.Tab(bar, ctx, { value: "a", name: "a", label: () => "A", build: () => {} });
    });
  });

  const shellTabs = root.children[0];
  assert.equal(shellTabs.classList.contains("bern-tabs-bottom"), true);
  assert.equal(shellTabs.classList.contains("bern-tabs-rail"), false);
  assert.equal(modalTabs.classList.contains("bern-tabs-bottom"), false);
  assert.equal(sheetTabs.classList.contains("bern-tabs-bottom"), false);
  assert.equal(formTabs.classList.contains("bern-tabs-bottom"), false);
  assert.equal(innerPanelTabs.classList.contains("bern-tabs-bottom"), false);
  assert.equal(floatingRoot.children[0].classList.contains("bern-tabs-bottom"), false);

  win.compact.set(false);
  win.short.set(true);
  assert.equal(shellTabs.classList.contains("bern-tabs-rail"), true);
  assert.equal(shellTabs.classList.contains("bern-tabs-bottom"), false);

  win.short.set(false);
  assert.equal(shellTabs.classList.contains("bern-tabs-rail"), false);
  assert.equal(shellTabs.classList.contains("bern-tabs-bottom"), false);

  modalHost.children[0].close = () => {};
  scope.dispose();
});

test("Pinch tracks layout intent so width propagates to enclosing Stack", () => {
  const { B, F, Element } = runtime();
  const scope = new B.Scope();
  const root = new Element("root");
  const field = B.cell(100);

  B.within(scope, () => {
    F.Pinch(root, { comp: "lib" }, { id: "zoom", label: () => "Zoom", field, min: 64, max: 150 }, () => {}, (p) => {
      const child = new Element("div");
      child.classList.add("bern-fill-width", "bern-fill-height");
      p.append(child);
    });
  });

  const gesture = root.children[0];
  assert.equal(gesture.classList.contains("bern-layout-width"), true);
  assert.equal(gesture.classList.contains("bern-layout-height"), true);
  scope.dispose();
});

test("fixed-width Canvas without height never grows horizontally inside Row", () => {
  const featuresCss = readFileSync(new URL("../templates/features.css", import.meta.url), "utf8");
  assert.ok(
    featuresCss.includes(".bern-canvas.bern-fill-height {\n  align-self: stretch;\n}"),
    "bern-canvas.bern-fill-height must not apply generic flex: 1 1 auto that expands horizontally in rows",
  );
  assert.ok(
    featuresCss.includes(".bern-hstack > .bern-sized-width,\n.bern-vstack > .bern-sized-height,\n.bern-hstack > .bern-fixed-width,\n.bern-vstack > .bern-fixed-height {\n  flex-grow: 0;\n  flex-shrink: 0;\n}"),
    "Sized and fixed items must neither grow nor shrink along their sized axis",
  );
});

test("pseudo-fullscreen stays below dialog/menubar layers and guards Escape against composing and popups", () => {
  const bernCss = readFileSync(new URL("../templates/bern.css", import.meta.url), "utf8");
  const bernJs = readFileSync(new URL("../templates/bern.js", import.meta.url), "utf8");
  assert.ok(
    bernCss.includes(".bern-window.bern-window-fullscreen {") && bernCss.includes("z-index: 900 !important;"),
    "Pseudo-fullscreen window must stay below dialog layers (1000+) and menubar portal (2100)",
  );
  assert.ok(
    bernJs.includes("event.isComposing") && bernJs.includes(".bern-combobox-list:not([hidden])"),
    "onPseudoEscape must respect IME composition and open combobox/popover overlays",
  );
});

test("TextInput and Search autoFocus focus once on mount even when another control is focused, while startFocus still yields", () => {
  const { B, Element, document, frames } = runtime();
  const scope = new B.Scope();
  const root = new Element("root");
  const existing = new Element("button");
  document.activeElement = existing;

  B.within(scope, () => {
    B.Button(root, { comp: "demo" }, { id: "btn", label: () => "Go", defaultFocus: true }, () => {});
    B.TextInput(root, { comp: "demo" }, {
      id: "focused_input",
      label: () => "Note",
      labelHidden: true,
      field: B.cell(""),
      autoFocus: true,
    }, null);
    B.TextInput(root, { comp: "demo" }, {
      id: "plain_input",
      label: () => "Plain",
      labelHidden: true,
      field: B.cell(""),
    }, null);
    B.Search(root, { comp: "demo" }, {
      id: "focused_search",
      field: B.cell(""),
      prompt: () => "Find",
      autoFocus: true,
    }, null);
    B.Search(root, { comp: "demo" }, {
      id: "plain_search",
      field: B.cell(""),
      prompt: () => "Other",
    }, null);
  });

  const [button, focusedInput, plainInput, focusedSearchBox, plainSearchBox] = root.children;
  const focusedSearchInput = focusedSearchBox.children[1];
  const plainSearchInput = plainSearchBox.children[1];
  while (frames.length) frames.shift()(0);

  assert.equal(button.focused, undefined, "defaultFocus / startFocus must still yield when another control is active");
  assert.equal(focusedInput.focused, true, "TextInput(autoFocus: true) focuses even when another control is active");
  assert.equal(plainInput.focused, undefined, "plain TextInput must not auto-focus");
  assert.equal(focusedSearchInput.focused, true, "Search(autoFocus: true) focuses its inner search input");
  assert.equal(plainSearchInput.focused, undefined, "plain Search must not auto-focus");

  // Disconnected nodes must not steal focus when the animation frame fires.
  const detached = new Element("input");
  B.autoFocus(detached);
  while (frames.length) frames.shift()(0);
  assert.equal(detached.focused, undefined, "autoFocus skips disconnected nodes");

  scope.dispose();
});

test("Escape shortcut fires while a text input is focused, while plain keys, IME composition, and open overlays still yield", () => {
  const { B, F, Element, document } = runtime();
  const input = new Element("INPUT");
  input.setAttribute("type", "search");
  input.closest = (selector) => selector.includes("input") ? input : null;
  const overlay = new Element("div");
  const escEnabled = B.cell(true);
  let escRuns = 0, spaceRuns = 0, letterRuns = 0, shiftEscRuns = 0, selectAllRuns = 0;
  let openSearchResults = false, openCombobox = false, openDialog = false;

  document.querySelector = (selector) => {
    if (selector.includes(".bern-search-results:popover-open") && openSearchResults) return overlay;
    if (selector.includes(".bern-combobox-list:not([hidden])") && openCombobox) return overlay;
    if (selector.includes("dialog[open]") && openDialog) return overlay;
    return null;
  };

  const scope = new B.Scope();
  B.within(scope, () => {
    F.KeyShortcut(null, {}, { key: "escape", enabled: () => escEnabled.get() }, () => escRuns++);
    F.KeyShortcut(null, {}, { key: "shift+escape" }, () => shiftEscRuns++);
    F.KeyShortcut(null, {}, { key: "space" }, () => spaceRuns++);
    F.KeyShortcut(null, {}, { key: "k" }, () => letterRuns++);
    F.KeyShortcut(null, {}, { key: "cmd+a" }, () => selectAllRuns++);
  });

  const dispatch = (init) => {
    const event = {
      target: input,
      prevented: false,
      stopped: false,
      preventDefault() { this.prevented = true; },
      stopPropagation() { this.stopped = true; },
      ...init,
    };
    for (const listener of document.listeners.keydown ?? []) listener(event);
    return event;
  };

  // Plain keys and standard text-edit shortcuts must still yield to the focused input.
  assert.equal(dispatch({ key: " ", code: "Space" }).prevented, false);
  assert.equal(dispatch({ key: "k", code: "KeyK" }).prevented, false);
  assert.equal(dispatch({ key: "Escape", code: "Escape", shiftKey: true }).prevented, false);
  assert.equal(dispatch({ key: "a", code: "KeyA", metaKey: true }).prevented, false);
  assert.equal(spaceRuns, 0);
  assert.equal(letterRuns, 0);
  assert.equal(shiftEscRuns, 0);
  assert.equal(selectAllRuns, 0);

  // Active IME composition (either isComposing or keyCode 229) must consume Escape first.
  assert.equal(dispatch({ key: "Escape", code: "Escape", isComposing: true }).prevented, false);
  assert.equal(dispatch({ key: "Escape", code: "Escape", keyCode: 229 }).prevented, false);
  assert.equal(escRuns, 0);

  // Open search suggestions, combobox dropdown, or dialog/search palette must consume Escape first.
  openSearchResults = true;
  assert.equal(dispatch({ key: "Escape", code: "Escape" }).prevented, false);
  openSearchResults = false;
  openCombobox = true;
  assert.equal(dispatch({ key: "Escape", code: "Escape" }).prevented, false);
  openCombobox = false;
  openDialog = true;
  assert.equal(dispatch({ key: "Escape", code: "Escape" }).prevented, false);
  openDialog = false;
  assert.equal(escRuns, 0);

  // Non-composing pure Escape with no open overlay fires the mounted Escape shortcut.
  const fired = dispatch({ key: "Escape", code: "Escape" });
  assert.equal(fired.prevented, true);
  assert.equal(fired.stopped, true);
  assert.equal(escRuns, 1);

  // When no Escape shortcut is enabled, Escape passes through untouched for native input behavior.
  escEnabled.set(false);
  const passthrough = dispatch({ key: "Escape", code: "Escape" });
  assert.equal(passthrough.prevented, false);
  assert.equal(passthrough.stopped, false);
  assert.equal(escRuns, 1);

  scope.dispose();
});

test("transparent hover Stack keeps pointer target class, applies hover scale + shadow, and resets on inert disable", () => {
  const { B, Element, frames, mutationObservers } = runtime();
  const root = new Element("div");
  const scope = new B.Scope();
  const enabled = B.cell(true);
  const stepFrames = (count = 40) => {
    let now = 0;
    for (let i = 0; i < count && frames.length; i++) {
      now += 16;
      frames.shift()(now);
    }
  };

  B.within(scope, () => {
    // 1. Plain transparent Stack without hover keeps pointer-events passthrough (neither styled-look nor styled-hover).
    B.Layers(root, { comp: "demo" }, {}, () => {});
    // 2. Transparent Stack with corner + hover scale + shadow (no background/draws) gets bern-styled-hover.
    B.Layers(root, { comp: "demo" }, {
      enabled: () => enabled.get(),
      style: {
        corner: 12,
        base: {},
        hover: { scaleX: 1.04, scaleY: 1.04, shadow: [14, 6, 0.2], motion: [0.18, 0.9] },
        settle: [0.22, 1.0],
      },
    }, () => {});
    // 3. Filled Stack without reactive enabled prop: disabled externally via node.inert + MutationObserver.
    B.Layers(root, { comp: "demo" }, {
      style: {
        draws: true,
        corner: 10,
        base: { background: { role: "surface.raised" } },
        hover: { background: { role: "fill.subtle" }, scaleX: 1.03, scaleY: 1.03, shadow: [12, 4, 0.18], motion: [0.18, 0.9] },
        settle: [0.22, 1.0],
      },
    }, () => {});
  });

  const [plainStack, transparentHoverStack, inertHoverStack] = root.children;
  assert.equal(plainStack.classes.has("bern-styled-look"), false);
  assert.equal(plainStack.classes.has("bern-styled-hover"), false);

  assert.equal(transparentHoverStack.classes.has("bern-styled-look"), false);
  assert.equal(transparentHoverStack.classes.has("bern-styled-hover"), true);
  assert.equal(transparentHoverStack.style.borderRadius, "12px");
  assert.equal(transparentHoverStack.style.overflow, "clip");

  // Hover enters: scale spring moves toward 1.04 and transparent Stack casts drop-shadow filter.
  transparentHoverStack.dispatch("pointerenter", { pointerType: "mouse" });
  stepFrames();
  assert.equal(transparentHoverStack.style.transform, "translate(0px, 0px) scale(1.04, 1.04)");
  assert.equal(transparentHoverStack.style.filter, "drop-shadow(0 6px 14px rgb(0 0 0 / 0.2))");
  assert.equal(transparentHoverStack.style.boxShadow, "");

  // Disabling via reactive enabled sets node.inert = true, clears hover, and resets scale + shadow.
  enabled.set(false);
  stepFrames();
  assert.equal(transparentHoverStack.inert, true);
  assert.equal(transparentHoverStack.style.transform, "");
  assert.equal(transparentHoverStack.style.filter, "");

  // Pointer enter while disabled/inert stays at rest.
  transparentHoverStack.dispatch("pointerenter", { pointerType: "mouse" });
  stepFrames();
  assert.equal(transparentHoverStack.style.transform, "");
  assert.equal(transparentHoverStack.style.filter, "");

  // Re-enabling keeps rest until the next pointerenter, then hovers cleanly again.
  enabled.set(true);
  stepFrames();
  assert.equal(transparentHoverStack.style.transform, "");
  transparentHoverStack.dispatch("pointerenter", { pointerType: "mouse" });
  stepFrames();
  assert.equal(transparentHoverStack.style.transform, "translate(0px, 0px) scale(1.04, 1.04)");
  transparentHoverStack.dispatch("pointerleave");
  stepFrames();
  assert.equal(transparentHoverStack.style.transform, "");
  assert.equal(transparentHoverStack.style.filter, "");

  // External inert mutation while hovered resets background, boxShadow, and scale via MutationObserver.
  const obsCountBefore = mutationObservers.length;
  inertHoverStack.dispatch("pointerenter", { pointerType: "mouse" });
  stepFrames();
  assert.equal(mutationObservers.length, obsCountBefore + 1);
  const hoverObserver = mutationObservers.at(-1);
  assert.equal(hoverObserver.options.attributes, true);
  assert.deepEqual([...hoverObserver.options.attributeFilter], ["disabled", "inert"]);
  assert.equal(inertHoverStack.style.background, "var(--bern-fill-subtle)");
  assert.equal(inertHoverStack.style.boxShadow, "0 4px 12px rgb(0 0 0 / 0.18)");
  assert.equal(inertHoverStack.style.transform, "translate(0px, 0px) scale(1.03, 1.03)");

  inertHoverStack.inert = true;
  hoverObserver.callback([]);
  stepFrames();
  assert.equal(hoverObserver.disconnected, true);
  assert.equal(inertHoverStack.style.background, "var(--bern-surface-raised)");
  assert.equal(inertHoverStack.style.boxShadow, "");
  assert.equal(inertHoverStack.style.transform, "");

  // Clearing inert allows hovering again cleanly.
  inertHoverStack.inert = false;
  inertHoverStack.dispatch("pointerenter", { pointerType: "mouse" });
  stepFrames();
  assert.equal(inertHoverStack.style.background, "var(--bern-fill-subtle)");
  assert.equal(inertHoverStack.style.transform, "translate(0px, 0px) scale(1.03, 1.03)");
  inertHoverStack.dispatch("pointerleave");
  stepFrames();
  assert.equal(inertHoverStack.style.transform, "");

  // CSS keeps transparent hover Stacks interactive while leaving plain transparent Stacks pass-through.
  const css = readFileSync(new URL("../templates/features.css", import.meta.url), "utf8");
  assert.ok(
    css.includes(":not(.bern-styled-look, .bern-styled-hover, .bern-pointer-target")
      && css.includes(":is(.bern-styled-look, .bern-styled-hover, .bern-pointer-target"),
    "features.css must exempt .bern-styled-hover from transparent Stack pointer-events: none passthrough",
  );

  scope.dispose();
});
