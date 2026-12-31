// Bern Web runtime: drawing, motion, styles and the controls media
// applications need. The page imports it next to `bern.js`, whose cells,
// effects and DOM helpers it builds on.

import * as B from "./bern.js?v=__BERN_VERSION__";

const { cell, effect, onCleanup, el, untrack, eq } = B;

// MARK: - Motion

/// Whether the system asks for less motion: springs then settle at once
/// and transitions become a short fade.
const reduceQuery = matchMedia("(prefers-reduced-motion: reduce)");
const forceReduced = new URLSearchParams(location.search).get("motion") === "reduce";
const motionPreferences = new Map();
let reduced = reduceQuery.matches || forceReduced;
function updateReducedMotion() {
  reduced = reduceQuery.matches || forceReduced || [...motionPreferences.values()].some(Boolean);
}
reduceQuery.addEventListener("change", (event) => {
  updateReducedMotion();
});

export function reduceMotion() {
  return reduced;
}

/// Springs being driven, stepped together once per frame.
const running = new Set();
let lastFrame = 0;

function frame(now) {
  const elapsed = lastFrame ? Math.min(0.064, (now - lastFrame) / 1000) : 1 / 60;
  lastFrame = now;
  for (const spring of [...running]) spring.step(elapsed);
  if (running.size) requestAnimationFrame(frame);
  else lastFrame = 0;
}

/// A value that moves to its target as a spring of period `T` and
/// damping ratio `ζ` (mass 1): stiffness (2π / T)², damping 4πζ / T. A new
/// target starts from the current value and velocity, so motion can be
/// interrupted without a jump.
export class Spring {
  constructor(value, apply) {
    this.value = value;
    this.target = value;
    this.velocity = 0;
    this.apply = apply;
    this.done = null;
  }

  /// Jump to `value`, ending any motion.
  set(value) {
    running.delete(this);
    this.value = this.target = value;
    this.velocity = 0;
    this.apply(value);
    const done = this.done;
    this.done = null;
    done?.();
  }

  to(target, motion, done) {
    const previous = this.done;
    this.done = null;
    previous?.();
    if (!motion || reduced) {
      this.target = target;
      this.set(target);
      done?.();
      return;
    }
    const [period, damping] = motion;
    this.stiffness = (2 * Math.PI / period) ** 2;
    this.damping = (4 * Math.PI * damping) / period;
    this.target = target;
    this.done = done ?? null;
    this.epsilon = Math.max(1e-4, Math.abs(target - this.value) * 1e-4);
    if (Math.abs(target - this.value) < this.epsilon && Math.abs(this.velocity) < this.epsilon) {
      this.set(target);
      return;
    }
    running.add(this);
    if (running.size === 1) requestAnimationFrame(frame);
  }

  /// Give the spring a push, as a nudge does.
  kick(velocity, motion) {
    this.velocity += velocity;
    this.to(this.target, motion, this.done);
  }

  step(elapsed) {
    let left = elapsed;
    while (left > 0) {
      const h = Math.min(left, 1 / 240);
      const force = -this.stiffness * (this.value - this.target) - this.damping * this.velocity;
      this.velocity += force * h;
      this.value += this.velocity * h;
      left -= h;
    }
    if (Math.abs(this.value - this.target) < this.epsilon && Math.abs(this.velocity) < this.epsilon * 10) {
      this.set(this.target);
      return;
    }
    this.apply(this.value);
  }
}

/// The transform of an element is the sum of the moves and the product of
/// the scales and opacities of independent layers — the style's state,
/// an appearing transition, a shared element, reflow, a nudge, scroll
/// effects — so each can spring on its own. Scales are about the center.
class Layers {
  constructor(node) {
    this.node = node;
    this.layers = new Map();
    this.scheduled = false;
  }

  layer(name) {
    let layer = this.layers.get(name);
    if (!layer) {
      const write = () => this.write();
      layer = {
        x: new Spring(0, write), y: new Spring(0, write),
        sx: new Spring(1, write), sy: new Spring(1, write), opacity: new Spring(1, write),
      };
      this.layers.set(name, layer);
    }
    return layer;
  }

  write() {
    let x = 0;
    let y = 0;
    let sx = 1;
    let sy = 1;
    let opacity = 1;
    for (const layer of this.layers.values()) {
      x += layer.x.value;
      y += layer.y.value;
      sx *= layer.sx.value;
      sy *= layer.sy.value;
      opacity *= layer.opacity.value;
    }
    const style = this.node.style;
    const still = x === 0 && y === 0 && sx === 1 && sy === 1;
    style.transform = still ? "" : `translate(${x}px, ${y}px) scale(${sx}, ${sy})`;
    style.opacity = opacity === 1 ? "" : String(Math.max(0, Math.min(1, opacity)));
  }

  /// The scale and move all layers but `except` apply now.
  current(except) {
    let x = 0;
    let y = 0;
    let sx = 1;
    let sy = 1;
    for (const [name, layer] of this.layers) {
      if (name === except) continue;
      x += layer.x.value;
      y += layer.y.value;
      sx *= layer.sx.value;
      sy *= layer.sy.value;
    }
    return { x, y, sx, sy };
  }
}

export function layers(node) {
  if (!node.bernLayers) node.bernLayers = new Layers(node);
  return node.bernLayers;
}

/// Where `node` lies without the transforms Bern put on it, in the
/// viewport.
export function layoutRect(node) {
  const rect = node.getBoundingClientRect();
  const { x, y, sx, sy } = node.bernLayers ? node.bernLayers.current(null) : { x: 0, y: 0, sx: 1, sy: 1 };
  const width = rect.width / (sx || 1);
  const height = rect.height / (sy || 1);
  const cx = rect.left + rect.width / 2 - x;
  const cy = rect.top + rect.height / 2 - y;
  return { left: cx - width / 2, top: cy - height / 2, width, height };
}

/// A number that follows a getter, springing to each new value with
/// `motion` (or at once without one), written by `write`.
function bindNumber(value, motion, write) {
  if (value === undefined || value === null) return;
  if (typeof value !== "function") {
    write(value);
    return;
  }
  const spring = new Spring(Number(value()) || 0, write);
  write(spring.value);
  let first = true;
  effect(() => {
    const next = Number(value()) || 0;
    if (first) {
      first = false;
      return;
    }
    untrack(() => spring.to(next, motion));
  });
}

/// A length of `node`, such as its padding, bound to a getter. The
/// browser drops a negative padding or size, so a spring overshooting zero
/// stops there.
export function bindLength(node, property, value, motion) {
  if (value === undefined || value === null) return;
  // A side with a size of its own does not stretch with flexible content.
  if (property === "width") node.classList.add("bern-sized-width");
  if (property === "height") node.classList.add("bern-sized-height");
  bindNumber(value, motion, (v) => {
    if (property === "maxWidth") {
      node.style.maxWidth = Number.isFinite(v) && v > 0 ? `${v}px` : "";
      return;
    }
    node.style[property] = `${Math.max(0, v)}px`;
    // Children read their container's gap, as a toolbar group does.
    if (property === "gap") node.style.setProperty("--bern-gap", `${Math.max(0, v)}px`);
  });
}

/// The narrowest column of a `Grid`, bound to a getter: as many columns as
/// fit at that width.
export function bindGridMinWidth(node, value, motion) {
  bindNumber(value, motion, (v) => {
    node.style.gridTemplateColumns = `repeat(auto-fill, minmax(min(100%, ${Math.max(0, v)}px), 1fr))`;
    node.bernFitCells?.();
  });
}

/// `Grid(masonry)`: each item as tall as it is, under the column that ends
/// highest so far — rows a pixel tall, each item spanning its height and
/// the gap below it, kept as the items change size.
export function bindMasonry(grid, gap) {
  grid.style.rowGap = "0px";
  grid.style.gridAutoRows = "1px";
  grid.style.alignItems = "start";
  const spans = new ResizeObserver((entries) => {
    const below = Number(typeof gap === "function" ? gap() : gap) || 0;
    for (const entry of entries) {
      const height = entry.target.getBoundingClientRect().height;
      entry.target.style.gridRowEnd = `span ${Math.max(1, Math.ceil(height + below))}`;
    }
  });
  const watch = () => {
    for (const child of grid.children) spans.observe(child);
  };
  new MutationObserver(watch).observe(grid, { childList: true });
  watch();
}

/// Rows of a `Grid` as tall as the column width ÷ `ratio` + `extra`, its
/// items at their tops; content taller than that runs into the gap below.
export function bindGridCells(node, ratio, extra, motion) {
  node.classList.add("bern-grid-cells");
  let add = 0;
  const fit = () => {
    const column = parseFloat(getComputedStyle(node).gridTemplateColumns.split(" ")[0]) || 0;
    node.style.gridAutoRows = `${Math.max(0, column / ratio + add)}px`;
  };
  node.bernFitCells = fit;
  bindNumber(extra, motion, (v) => {
    add = v;
    fit();
  });
  new ResizeObserver(fit).observe(node);
}

// MARK: - Theme

/// Bumped when the colors behind role variables change: the system's
/// appearance or contrast, or the application's accent and appearance.
export const themeTick = cell(0);
for (const query of ["(prefers-color-scheme: dark)", "(prefers-contrast: more)"]) {
  matchMedia(query).addEventListener("change", () => themeTick.set(themeTick.peek() + 1));
}

/// The CSS color of a role (`accent`, `fill.subtle`) or a fixed pair, as
/// seen from `node`.
export function color(node, value) {
  if (!value) return null;
  if (value.role) {
    const name = `--bern-${value.role.replace(/[._]/g, "-")}`;
    return getComputedStyle(node).getPropertyValue(name).trim() || null;
  }
  return dark(node) ? value.dark : value.light;
}

/// Whether `node` shows the dark appearance.
export function dark(node) {
  return getComputedStyle(node).colorScheme.includes("dark");
}

/// A CSS `var(…)` for a role, for styles the browser keeps current.
export function roleVar(role) {
  return `var(--bern-${role.replace(/[._]/g, "-")})`;
}

// MARK: - Pictures

/// Seconds before each further try at a picture, give or take a quarter,
/// so that pictures that failed together do not all return together.
const pictureWaits = [1, 2, 4, 8, 16, 32];
/// Seconds a try may show nothing before it counts as failed, doubling with
/// each try. A stalled connection reports no error, and the browser reports
/// no progress: the try may only be queued behind other pictures.
const pictureSilence = 15;
/// Addresses the server answered without a picture, on this network.
const refusedPictures = new Set();
/// Loads waiting for their next try.
const pausedPictures = new Set();
let listeningForNetwork = false;

/// Every load waiting for its next try goes now.
function tryPicturesAgain() {
  const waiting = [...pausedPictures];
  pausedPictures.clear();
  for (const go of waiting) go();
}

/// Once the network is back or another, a new way out may answer what the
/// last one could not; a page shown again tries what it put off.
function listenForNetwork() {
  if (listeningForNetwork) return;
  listeningForNetwork = true;
  const changed = () => {
    if (navigator.onLine === false) return;
    refusedPictures.clear();
    tryPicturesAgain();
  };
  globalThis.addEventListener?.("online", changed);
  navigator.connection?.addEventListener?.("change", changed);
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) tryPicturesAgain();
  });
}

/// Why the browser could not show `url`, which an image does not tell:
/// `refused` when the server answered and another try would only repeat
/// it, else `unreachable`. An answer from another origin without CORS
/// cannot be read, so it is tried like a failed network, a limited number
/// of times.
async function pictureFailure(url) {
  const abort = new AbortController();
  const timer = setTimeout(() => abort.abort(), pictureSilence * 1000);
  try {
    const response = await fetch(url, { cache: "no-store", signal: abort.signal });
    if (response.ok) return response.headers.get("content-type")?.startsWith("image/") ? "unreachable" : "refused";
    return [408, 429].includes(response.status) || response.status >= 500 ? "unreachable" : "refused";
  } catch {
    return "unreachable";
  } finally {
    clearTimeout(timer);
    abort.abort();
  }
}

/// Loads the picture at `url` into `image`, an `<img>` or a probe, through
/// `show`, and answers what stops it. An address the network could not
/// reach, or that stays silent, is tried again, each wait longer than the
/// one before. After the last wait it rests until the network changes or
/// the page is shown again; a view that appears again starts over at once.
/// An address the server answered without a picture is not asked again on
/// the same network. `failed` hears of each failed try, `loaded` of the
/// picture.
function loadPicture(image, url, show, { failed, loaded, hadImage = false } = {}) {
  url = servedFile(url);
  listenForNetwork();
  let tries = 0;
  let trying = false;
  let timer = 0;
  let go = null;
  const pause = (seconds) => {
    go = () => {
      clearTimeout(timer);
      pausedPictures.delete(go);
      start();
    };
    pausedPictures.add(go);
    if (seconds !== undefined) timer = setTimeout(go, seconds * (0.75 + Math.random() / 2) * 1000);
  };
  const again = () => {
    const wait = pictureWaits[tries];
    tries = wait === undefined ? 0 : tries + 1;
    pause(wait);
  };
  const watch = () => {
    timer = setTimeout(() => {
      // Its size has come, so its data is coming. When `hadImage` is true,
      // `naturalWidth` may still belong to the previous image.
      if (!hadImage && image.naturalWidth) return;
      trying = false;
      // Waits before asking again: a browser joins a new try to a read of
      // the same address that it has not let go of yet.
      image.removeAttribute("src");
      failed?.();
      again();
    }, pictureSilence * 2 ** tries * 1000);
  };
  const start = () => {
    if (refusedPictures.has(url)) return pause();
    trying = true;
    show(url);
    watch();
  };
  const stop = () => {
    trying = false;
    clearTimeout(timer);
    pausedPictures.delete(go);
    image.removeEventListener("load", arrived);
    image.removeEventListener("error", missed);
    url = null;
  };
  const arrived = () => {
    const shown = url;
    stop();
    loaded?.(shown);
  };
  const missed = async () => {
    if (!trying) return;
    trying = false;
    clearTimeout(timer);
    failed?.();
    // Only a download can come another time.
    if (/^(?:data|blob|file):/i.test(url)) return stop();
    const asked = url;
    const failure = await pictureFailure(asked);
    if (url !== asked) return;
    if (failure === "refused") {
      refusedPictures.add(url);
      pause();
    } else again();
  };
  image.addEventListener("load", arrived);
  image.addEventListener("error", missed);
  start();
  return stop;
}

/// Pictures read at run time, and the average color of each, for shapes
/// filled from a picture. Bounded LRU avoids unbounded decoded/cache growth.
const MAX_PICTURE_COLORS = 256;
const pictures = new Map();
let averageCanvasCtx = null;

function getAverageCanvasContext() {
  if (averageCanvasCtx) return averageCanvasCtx;
  const canvas = document.createElement("canvas");
  canvas.width = 32;
  canvas.height = 32;
  averageCanvasCtx = canvas.getContext("2d", { willReadFrequently: true });
  return averageCanvasCtx;
}

B.registerMemoryTrim?.(() => {
  for (const [key, entry] of pictures) {
    if (entry.average.readers.size === 0) pictures.delete(key);
  }
  while (pictures.size > 64) {
    const oldest = pictures.keys().next().value;
    if (oldest === undefined) break;
    pictures.delete(oldest);
  }
  while (loadedPictures.size > 64) {
    const oldest = loadedPictures.values().next().value;
    if (oldest === undefined) break;
    loadedPictures.delete(oldest);
  }
});

function picture(url) {
  let entry = pictures.get(url);
  if (entry) {
    // Refresh LRU order.
    pictures.delete(url);
    pictures.set(url, entry);
    return entry;
  }
  entry = { average: cell(null) };
  if (pictures.size >= MAX_PICTURE_COLORS) {
    const oldest = pictures.keys().next().value;
    if (oldest !== undefined) pictures.delete(oldest);
  }
  pictures.set(url, entry);
  const image = new globalThis.Image();
  if (/^https?:/.test(url) && !url.startsWith(location.origin)) image.crossOrigin = "anonymous";
  image.decoding = "async";
  const sampleSource = (source) => {
    const context = getAverageCanvasContext();
    context.clearRect?.(0, 0, 32, 32);
    context.drawImage(source, 0, 0, 32, 32);
    const data = context.getImageData(0, 0, 32, 32).data;
    let red = 0;
    let green = 0;
    let blue = 0;
    for (let at = 0; at < data.length; at += 4) {
      red += data[at];
      green += data[at + 1];
      blue += data[at + 2];
    }
    const count = data.length / 4;
    entry.average.set(`rgb(${Math.round(red / count)} ${Math.round(green / count)} ${Math.round(blue / count)})`);
  };
  const releaseProbe = () => {
    image.onload = null;
    image.removeAttribute?.("src");
  };
  image.onload = () => {
    if (typeof globalThis.createImageBitmap === "function") {
      globalThis.createImageBitmap(image, { resizeWidth: 32, resizeHeight: 32, resizeQuality: "low" })
        .then((bitmap) => {
          try { sampleSource(bitmap); }
          catch { /* Cross-origin without CORS keeps fallback fill. */ }
          finally {
            bitmap.close?.();
            releaseProbe();
          }
        })
        .catch(() => {
          try { sampleSource(image); }
          catch { /* Cross-origin without CORS keeps fallback fill. */ }
          finally { releaseProbe(); }
        });
    } else {
      try { sampleSource(image); }
      catch { /* Cross-origin without CORS keeps fallback fill. */ }
      finally { releaseProbe(); }
    }
  };
  loadPicture(image, url, (value) => { image.src = value; });
  return entry;
}

/// The average color of the picture at `url`, once read; `null` before.
/// A file of the device the engine runs on, as a WebUI page reaches it: by
/// its server, which keeps to the app's own folders.
function servedFile(url) {
  return typeof url === "string" && /^file:/i.test(url)
    ? `__bern/file?url=${encodeURIComponent(url)}`
    : url;
}

export function averageColor(url) {
  url = servedFile(url);
  if (!url) return null;
  return picture(url).average.get();
}

/// A page-relative URL for a declared resource.
export function resource(name) {
  return `resources/${name.split("/").map(encodeURIComponent).join("/")}`;
}

// MARK: - Drawing

/// A canvas's frame: its declared size, filling the space otherwise.
function frameNode(width, height, animate) {
  const node = el("div", { class: "bern-canvas" });
  if (width === undefined) node.classList.add("bern-fill-width");
  if (height === undefined) node.classList.add("bern-fill-height");
  bindLength(node, "width", width, animate);
  bindLength(node, "height", height, animate);
  return node;
}

/// `Canvas`: shapes, series and patterns drawn in order, in CSS pixels.
/// `ops()` reads the state the drawing shows, so it redraws when that
/// changes, as it does when the canvas resizes or the colors change.
export function Canvas(p, ctx, { width, height, label, animate }, ops) {
  const node = frameNode(width, height, animate);
  const canvas = el("canvas", { class: "bern-canvas-surface" });
  node.append(canvas);
  if (label) {
    node.setAttribute("role", "img");
    effect(() => node.setAttribute("aria-label", label()));
  } else {
    node.setAttribute("aria-hidden", "true");
  }
  const size = cell({ width: 0, height: 0, ratio: devicePixelRatio });
  const observer = new ResizeObserver(() => {
    const rect = node.getBoundingClientRect();
    size.set({ width: node.clientWidth || rect.width, height: node.clientHeight || rect.height, ratio: devicePixelRatio });
  });
  observer.observe(node);
  onCleanup(() => observer.disconnect());
  effect(() => {
    const list = ops();
    // Nothing to draw, nothing drawn: a canvas that only holds a place
    // keeps no bitmap, however often it resizes.
    if (!list.length) {
      if (canvas.width || canvas.height) canvas.width = canvas.height = 0;
      return;
    }
    const { width: w, height: h, ratio } = size.get();
    themeTick.get();
    if (!w || !h) return;
    canvas.width = Math.round(w * ratio);
    canvas.height = Math.round(h * ratio);
    const context = canvas.getContext("2d");
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    context.clearRect(0, 0, w, h);
    for (const op of list) {
      if (op.shape) drawShape(context, node, op, w, h);
      else if (op.series) drawSeries(context, node, op, w, h);
      else if (op.pattern) drawPattern(context, node, op, w, h);
    }
  });
  p.append(node);
}

function roundedPath(context, x, y, width, height, radius) {
  const r = Math.max(0, Math.min(radius, width / 2, height / 2));
  context.beginPath();
  context.roundRect(x, y, width, height, r);
}

function drawShape(context, node, op, w, h) {
  const x = op.x ?? 0;
  const y = op.y ?? 0;
  const width = op.width ?? w - x;
  const height = op.height ?? h - y;
  const radius = op.shape === "rounded" ? op.corner ?? 8 : op.shape === "capsule" ? Math.min(width, height) / 2 : 0;
  const path = () => {
    if (op.shape === "ellipse") {
      context.beginPath();
      context.ellipse(x + width / 2, y + height / 2, Math.max(0, width / 2), Math.max(0, height / 2), 0, 0, Math.PI * 2);
    } else {
      roundedPath(context, x, y, width, height, radius);
    }
  };
  context.globalAlpha = op.opacity ?? 1;
  const filled = "fillFrom" in op
    ? (op.fillFrom ?? (op.fill ? color(node, op.fill) : null))
    : (op.fill || !op.stroke ? color(node, op.fill ?? { role: "fill.strong" }) : null);
  if (filled) {
    if (op.fade) {
      const [x0, y0, x1, y1] = {
        up: [x, y + height, x, y], down: [x, y, x, y + height],
        left: [x + width, y, x, y], right: [x, y, x + width, y],
      }[op.fade];
      const gradient = context.createLinearGradient(x0, y0, x1, y1);
      gradient.addColorStop(0, filled);
      gradient.addColorStop(1, transparent(filled));
      context.fillStyle = gradient;
    } else {
      context.fillStyle = filled;
    }
    path();
    context.fill();
  }
  if (op.stroke) {
    context.strokeStyle = color(node, op.stroke);
    context.lineWidth = op.strokeWidth ?? 1;
    // Dashes `dash` long with gaps of `dashGap`, by default as long.
    context.setLineDash(op.dash ? [op.dash, op.dashGap ?? op.dash] : []);
    path();
    context.stroke();
    context.setLineDash([]);
  }
  context.globalAlpha = 1;
}

/// The same color with no opacity, for a fill that fades out.
function transparent(css) {
  const probe = document.createElement("canvas").getContext("2d");
  probe.fillStyle = css;
  const value = probe.fillStyle;
  if (value.startsWith("#")) {
    const n = parseInt(value.slice(1), 16);
    return `rgb(${(n >> 16) & 255} ${(n >> 8) & 255} ${n & 255} / 0)`;
  }
  return value.replace(/rgba?\(([^)]*)\)/, (_, inner) => {
    const parts = inner.split(/[\s,/]+/).filter(Boolean).slice(0, 3);
    return `rgb(${parts.join(" ")} / 0)`;
  });
}

/// Values across the full width, scaled so `max` (or the largest value)
/// reaches the top.
function drawSeries(context, node, op, w, h) {
  const values = (op.series ?? []).map(Number);
  if (!values.length) return;
  const peak = op.max ?? Math.max(...values);
  const scale = peak > 0 ? peak : 1;
  const step = values.length > 1 ? w / (values.length - 1) : 0;
  const points = values.map((value, index) => [
    values.length > 1 ? index * step : w / 2,
    h - h * Math.min(1, Math.max(0, value / scale)),
  ]);
  const line = () => {
    context.beginPath();
    context.moveTo(...points[0]);
    for (const point of points.slice(1)) context.lineTo(...point);
  };
  context.globalAlpha = op.opacity ?? 1;
  context.lineJoin = "round";
  context.lineCap = "round";
  context.lineWidth = op.strokeWidth ?? 2;
  if (op.area) {
    line();
    context.lineTo(points[points.length - 1][0], h);
    context.lineTo(points[0][0], h);
    context.closePath();
    context.fillStyle = color(node, op.fill ?? { role: "accent" });
    context.fill();
    if (op.stroke) {
      line();
      context.strokeStyle = color(node, op.stroke);
      context.stroke();
    }
  } else {
    line();
    context.strokeStyle = color(node, op.stroke ?? { role: "accent" });
    context.stroke();
  }
  context.globalAlpha = 1;
}

/// A woven check: the bands repeat across and down, and where colored
/// bands cross both show; with `twill`, fine diagonal lines over it.
function drawPattern(context, node, op, w, h) {
  const pattern = op.pattern;
  const sett = pattern.bands.reduce((sum, band) => sum + Math.max(band.width, 0), 0);
  if (sett <= 0) return;
  const alpha = op.opacity ?? 1;
  for (const across of [true, false]) {
    const extent = across ? w : h;
    let offset = 0;
    while (offset < extent) {
      for (const band of pattern.bands) {
        if (band.width <= 0) continue;
        if (band.color) {
          context.globalAlpha = alpha * band.opacity;
          context.fillStyle = color(node, band.color);
          if (across) context.fillRect(offset, 0, band.width, h);
          else context.fillRect(0, offset, w, band.width);
        }
        offset += band.width;
        if (offset >= extent) break;
      }
    }
  }
  if (pattern.twill) {
    context.globalAlpha = alpha * 0.05;
    context.strokeStyle = color(node, { role: "text.primary" });
    context.lineWidth = 0.5;
    context.beginPath();
    for (let start = -h; start < w; start += 3) {
      context.moveTo(start, h);
      context.lineTo(start + h, 0);
    }
    context.stroke();
  }
  context.globalAlpha = 1;
}

// MARK: - Text marks

/// `Text(mark:)`: a capsule of the mark color under each line of the text,
/// from 74 % to 98 % of the line's height and 0.4 em longer than the line,
/// drawn behind the text without taking space.
export function markText(node, text, role) {
  node.classList.add("bern-marked");
  const layer = el("span", { class: "bern-marks", "aria-hidden": "true" });
  node.prepend(layer);
  const draw = () => {
    layer.replaceChildren();
    if (!text.firstChild) return;
    const range = document.createRange();
    const rects = [];
    const walker = document.createTreeWalker(text, NodeFilter.SHOW_TEXT, {
      acceptNode: child => child.parentElement.closest("rt") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT,
    });
    let child;
    while ((child = walker.nextNode())) {
      range.selectNodeContents(child);
      rects.push(...range.getClientRects());
    }
    const origin = node.getBoundingClientRect();
    const em = parseFloat(getComputedStyle(node).fontSize) || 16;
    for (const rect of rects) {
      if (!rect.width) continue;
      const band = rect.height * 0.24;
      const mark = el("span", { class: "bern-mark" });
      mark.style.left = `${rect.left - origin.left}px`;
      mark.style.top = `${rect.top - origin.top + rect.height * 0.74}px`;
      mark.style.width = `${rect.width + em * 0.4}px`;
      mark.style.height = `${band}px`;
      mark.style.borderRadius = `${band / 2}px`;
      mark.style.background = roleVar(role);
      layer.append(mark);
    }
  };
  const observer = new ResizeObserver(draw);
  observer.observe(node);
  onCleanup(() => observer.disconnect());
  document.fonts?.ready.then(draw);
  return draw;
}

export function MarkedText(p, ctx, props) {
  const holder = document.createDocumentFragment();
  B.Text(holder, ctx, props);
  const text = holder.firstChild;
  const node = el("div", { class: "bern-marked" });
  text.classList.add("bern-marked-text");
  node.append(text);
  const draw = markText(node, text, props.mark);
  const changes = new MutationObserver(draw);
  changes.observe(text, { childList: true, subtree: true, characterData: true, attributes: true });
  onCleanup(() => changes.disconnect());
  p.append(node);
}

// MARK: - Styles

/// The text color a fill pairs with.
function pairOf(fill) {
  if (!fill?.role) return null;
  if (fill.role === "accent") return { role: "on_accent" };
  if (fill.role === "status.error") return { role: "on_error" };
  if (fill.role === "selection.background") return { role: "selection.foreground" };
  if (fill.role === "selection.container" || fill.role === "selection.container.hover") {
    return { role: "selection.on_container" };
  }
  // Neutral surfaces and state fills use the theme's primary text. In
  // particular, a styled sidebar may replace its accent background with
  // fill.strong; retaining the default on_accent would make dark text sit
  // on a dark neutral fill. These pairings are checked by the theme kernel.
  if (["fill.subtle", "fill.strong", "surface.canvas", "surface.panel", "surface.raised"].includes(fill.role)) {
    return { role: "text.primary" };
  }
  return null;
}

function cssColor(value) {
  if (!value) return "";
  if (value.role) return roleVar(value.role);
  return `light-dark(${value.light}, ${value.dark})`;
}
B.hooks.cssColor = cssColor;

const INDICATOR = {
  leading: (w) => `inset ${w}px 0 0 0`, trailing: (w) => `inset -${w}px 0 0 0`,
  top: (w) => `inset 0 ${w}px 0 0`, bottom: (w) => `inset 0 -${w}px 0 0`,
};

/// A form style's background is its rows': the form itself shows the
/// page around it.
export function formRows(node, style) {
  const row = style?.base?.background;
  if (row) node.style.setProperty("--bern-form-row", cssColor(row));
}

/// A `style!` override on a control: its base look, and the looks of its
/// states — hover, pressed, focus, disabled, selected — merged in that
/// order, later ones winning. Colors change with a short CSS transition;
/// scale, offset and opacity spring with the state's motion and settle
/// back with `settle`.
export function applyStyle(node, style, { selected, enabled } = {}) {
  node.classList.add("bern-styled");
  if (style.draws) node.classList.add("bern-styled-look");
  // Native :active can apply even when a popup consumes pointerdown before
  // the control receives it. Honor pressed:none without waiting for a JS
  // state update, so a picture beneath a dismissed popup never dims.
  if (style.pressed?.quiet) node.classList.add("bern-styled-pressed-quiet");
  if (style.size) node.classList.add(`bern-size-${style.size}`);
  if (style.corner !== undefined) {
    node.style.borderRadius = `${style.corner}px`;
    // A stack's or a content button's corner clips what it holds, as on the
    // other targets: a picture, a progress bar, a person's shoulders.
    if (node.classList.contains("bern-layers") || node.classList.contains("bern-content-button")) node.style.overflow = "clip";
  }
  if (style.padding !== undefined) node.style.padding = `${style.padding}px`;
  // TrackState mask: only bind event listeners, MutationObserver, and Spring
  // layers for interaction states this style actually declares.
  const needHover = Boolean(style.hover);
  const needPressed = Boolean(style.pressed);
  const needFocus = Boolean(style.focus);
  const needDisabled = Boolean(style.disabled);
  const needSelected = Boolean(selected && style.selected);
  if (needHover) node.classList.add("bern-styled-hover");
  const hasMotion = [style.base, style.hover, style.pressed, style.focus, style.disabled, style.selected].some(
    (s) => s && (s.scaleX !== undefined || s.scaleY !== undefined || s.offsetX !== undefined || s.offsetY !== undefined || s.opacity !== undefined || s.motion),
  );
  const isDisabled = () =>
    node.disabled === true
    || node.inert === true
    || node.hasAttribute("inert")
    || (typeof enabled === "function" && !enabled());
  const state = {
    hover: false,
    pressed: false,
    focus: false,
    disabled: (needDisabled || needHover || needPressed) ? isDisabled() : false,
    selected: false,
  };
  const layer = hasMotion ? layers(node).layer("state") : null;
  let lastMotion = null;
  const update = () => {
    const looks = [style.base];
    for (const name of ["selected", "hover", "pressed", "focus", "disabled"]) {
      if ((name === "hover" || name === "pressed") && state.disabled) continue;
      if (state[name] && style[name]) looks.push(style[name]);
    }
    const look = Object.assign({}, ...looks);
    // The browser's own hover and pressed looks stay unless a state says
    // `none`, or the style draws the control.
    node.classList.toggle("bern-styled-quiet", looks.some((one) => one.quiet));
    const fill = look.fill;
    node.style.background = cssColor(fill ?? look.background);
    // Text on a fill or background pairs with it unless the style says.
    const foreground = cssColor(look.foreground ?? pairOf(fill ?? look.background));
    node.style.color = foreground;
    // Icons inside follow the text color the style sets.
    node.classList.toggle("bern-styled-foreground", foreground !== "");
    node.style.border = look.border ? `${look.borderWidth ?? 1}px solid ${cssColor(look.border)}` : "";
    const shadows = [];
    // Transparent content surfaces and plain controls cast the shape of
    // their text/icons, not a rectangular shadow around an empty box.
    const contentShadow = !fill && !look.background && !look.border && (
      node.classList.contains("bern-layers") || node.classList.contains("bern-button-plain") ||
      (node.classList.contains("bern-icon-button") && !node.classList.contains("bern-icon-button-prominent"))
    );
    let filter = "";
    if (look.shadow) {
      const [radius, y, opacity] = look.shadow;
      const shadow = `0 ${y}px ${radius}px rgb(0 0 0 / ${opacity})`;
      if (contentShadow) filter = `drop-shadow(${shadow})`;
      else shadows.push(shadow);
    }
    node.bernShadow = filter;
    writeFilter(node);
    if (look.indicator) shadows.push(`${INDICATOR[look.indicatorEdge ?? "leading"](look.indicatorWidth ?? 3)} ${cssColor(look.indicator)}`);
    node.style.boxShadow = shadows.join(", ");
    if (layer) {
      // The motion of the topmost state that moves; back at rest, `settle`.
      const moving = [...looks].reverse().find((one) => one.motion);
      const motion = moving ? moving.motion : style.settle ?? lastMotion;
      if (moving) lastMotion = moving.motion;
      const to = (spring, value) => {
        if (spring.target !== value) spring.to(value, motion);
      };
      to(layer.sx, look.scaleX ?? 1);
      to(layer.sy, look.scaleY ?? 1);
      to(layer.x, look.offsetX ?? 0);
      to(layer.y, look.offsetY ?? 0);
      to(layer.opacity, look.opacity ?? 1);
    }
  };
  const set = (name, value) => {
    if (state[name] === value) return;
    state[name] = value;
    update();
  };
  let hoverObserver = null;
  const stopHoverObserver = () => {
    if (!hoverObserver) return;
    hoverObserver.disconnect();
    hoverObserver = null;
  };
  const syncDisabled = () => {
    const next = isDisabled();
    let changed = state.disabled !== next;
    state.disabled = next;
    if (next) {
      if (state.hover) { state.hover = false; changed = true; }
      if (state.pressed) { state.pressed = false; changed = true; }
      stopHoverObserver();
    }
    if (changed) update();
  };
  if (needHover) {
    node.addEventListener("pointerenter", (event) => {
      if (event.pointerType !== "mouse") return;
      if (isDisabled()) {
        syncDisabled();
        return;
      }
      state.disabled = false;
      if (!needDisabled && !hoverObserver) {
        hoverObserver = new MutationObserver(syncDisabled);
        hoverObserver.observe(node, { attributes: true, attributeFilter: ["disabled", "inert"] });
      }
      set("hover", true);
    });
  }
  if (needHover || needPressed) {
    node.addEventListener("pointerleave", () => {
      stopHoverObserver();
      let changed = false;
      if (needHover && state.hover) { state.hover = false; changed = true; }
      if (needPressed && state.pressed) { state.pressed = false; changed = true; }
      if (changed) update();
    });
  }
  if (needPressed) {
    node.addEventListener("pointerdown", (event) => {
      if (event.button !== 0) return;
      if (isDisabled()) {
        syncDisabled();
        return;
      }
      state.disabled = false;
      set("pressed", true);
    });
    for (const name of ["pointerup", "pointercancel"]) node.addEventListener(name, () => set("pressed", false));
    node.addEventListener("keydown", (event) => {
      if (event.key !== " " && event.key !== "Enter") return;
      if (isDisabled()) {
        syncDisabled();
        return;
      }
      state.disabled = false;
      set("pressed", true);
    });
    node.addEventListener("keyup", () => set("pressed", false));
  }
  if (needFocus) {
    node.addEventListener("focusin", () => set("focus", node.matches(":focus-visible")));
    node.addEventListener("focusout", () => set("focus", false));
  }
  if (needDisabled) {
    const disabled = new MutationObserver(syncDisabled);
    disabled.observe(node, { attributes: true, attributeFilter: ["disabled", "inert"] });
    onCleanup(() => disabled.disconnect());
  } else if (needHover) {
    onCleanup(stopHoverObserver);
  }
  if (typeof enabled === "function" && (needHover || needPressed || needDisabled)) {
    effect(() => syncDisabled());
  }
  if (needSelected) effect(() => set("selected", selected()));
  update();
}

B.hooks.style = applyStyle;
B.hooks.length = (node, property, value, motion) => bindLength(node, property, value, motion);
B.hooks.accepts = (url, kinds) => accepts(url, "", kinds);
B.hooks.spring = (value, apply) => new Spring(value, apply);
B.hooks.reduced = reduceMotion;

// MARK: - Split view and sidebar

/// The widths a person drags a sidebar of no declared width between, as
/// the Web design gives them: 232 to start, 200 to 320, in steps of 10
/// from the keyboard.
export const SIDEBAR_WIDTHS = { initial: 232, min: 200, max: 320, step: 10 };
/// How long the sidebar takes to slide away or back.
const SIDEBAR_FOLD = 0.25;
let sidebarSequence = 0;

/// A sidebar and detail split whose items may come and go with `if`,
/// `match` and `ForEach`: each item registers while it is mounted. When
/// the selected item disappears, the selection moves to `fallback` or the
/// first item left. On narrow windows the sidebar is the first page.
///
/// On wide windows a button leading the detail's page header hides the
/// whole sidebar and shows it again, as the toolbar's button does on
/// macOS; the button stays where it is, so focus stays on it. A sidebar
/// of no declared width has a Window Splitter over its edge that drags or
/// steps it between `SIDEBAR_WIDTHS`; a declared width stays fixed.
function loadPersistedSidebarWidth(key) {
  try {
    const store = typeof localStorage !== "undefined" ? localStorage : globalThis.localStorage;
    const raw = store?.getItem(key);
    if (raw == null || raw === "") return null;
    const value = Number(raw);
    if (!Number.isFinite(value) || value <= 0) return null;
    return Math.round(Math.min(SIDEBAR_WIDTHS.max, Math.max(SIDEBAR_WIDTHS.min, value)));
  } catch {
    return null;
  }
}

function savePersistedSidebarWidth(key, width) {
  if (!Number.isFinite(width) || width <= 0) return;
  const clamped = Math.round(Math.min(SIDEBAR_WIDTHS.max, Math.max(SIDEBAR_WIDTHS.min, width)));
  try {
    const store = typeof localStorage !== "undefined" ? localStorage : globalThis.localStorage;
    store?.setItem(key, String(clamped));
  } catch {
    // Ignore storage errors in private browsing or restricted contexts.
  }
}

export function SplitView(p, ctx, spec, sidebarContent, detail) {
  const { selection, fallback, search, footer, detailFooter, header: sidebarHeader, width, titled, id, sidebarStyle, detailStyle, collapsed: collapsedField, persistWidth, persistKey } = spec;
  const showingDetail = cell(false);
  const collapsed = collapsedField ?? cell(false);
  const list = el("div", { class: "bern-sidebar-list", role: "listbox", tabindex: "0" });
  const sidebarId = `bern-sidebar-${++sidebarSequence}`;
  const sidebar = el("nav", { class: "bern-sidebar", id: sidebarId });
  if (sidebarStyle?.base?.background) sidebar.style.background = cssColor(sidebarStyle.base.background);
  const storageKey = persistWidth && width === undefined
    ? `bern.sidebarWidth.${ctx?.windowId ?? ctx?.win ?? "main"}.${persistKey || id || "sidebar"}`
    : null;
  const initialWidth = storageKey ? (loadPersistedSidebarWidth(storageKey) ?? SIDEBAR_WIDTHS.initial) : SIDEBAR_WIDTHS.initial;
  const dragged = cell(initialWidth);
  effect(() => sidebar.style.setProperty("--bern-sidebar-width", `${width === undefined ? dragged.get() : Number(typeof width === "function" ? width() : width)}px`));
  if (sidebarHeader) {
    const holder = el("div", { class: "bern-sidebar-header" });
    sidebarHeader(holder, ctx);
    sidebar.append(holder);
  }
  if (search) {
    const holder = el("div", { class: "bern-sidebar-search" });
    search(holder, ctx);
    sidebar.append(holder);
  }
  sidebar.append(list);
  const registry = {
    items: cell([]),
    selection,
    choose(value) {
      selection.set(value);
      showingDetail.set(true);
    },
  };
  sidebarContent(list, { ...ctx, sidebar: registry });
  if (footer) {
    const holder = el("div", { class: "bern-sidebar-footer" });
    footer(holder, ctx);
    sidebar.append(holder);
  }
  /// Mounted items in the order they show.
  const ordered = () => [...registry.items.get()].sort((a, b) =>
    a.option.compareDocumentPosition(b.option) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1);
  // A selection without a mounted item moves on, once the update that
  // removed it has mounted whatever replaces it.
  const settle = () => {
    const shown = registry.items.peek();
    if (!shown.length || shown.some((item) => eq(item.value, selection.peek()))) return;
    const back = fallback !== undefined && shown.find((item) => eq(item.value, fallback));
    selection.set((back || ordered()[0]).value);
  };
  effect(() => {
    registry.items.get();
    selection.get();
    queueMicrotask(settle);
  });
  list.addEventListener("keydown", (event) => {
    const items = ordered();
    const index = items.findIndex((item) => eq(item.value, selection.peek()));
    const move = { ArrowDown: 1, ArrowUp: -1, Home: -Infinity, End: Infinity }[event.key];
    if (move === undefined || !items.length) return;
    event.preventDefault();
    const next = Math.min(items.length - 1, Math.max(0, move === -Infinity ? 0 : move === Infinity ? items.length - 1 : index + move));
    selection.set(items[next].value);
  });
  const selectedLabel = () => {
    const value = selection.get();
    return registry.items.get().find((item) => eq(item.value, value))?.label?.() ?? "";
  };
  const select = (name) => {
    const found = registry.items.peek().find((item) => item.name === name);
    if (!found) return false;
    registry.choose(found.value);
    return true;
  };
  if (id) {
    B.mark(list, ctx, id);
    B.control(ctx, {
      target: () => B.target(ctx, id), role: "sidebar", label: selectedLabel,
      actions: { select, value: () => registry.items.peek().find((item) => eq(item.value, selection.peek()))?.name ?? null },
    });
  }
  const inner = { ...ctx, page: B.page() };
  const header = B.pageHeader(inner, () => titled && !titled() ? "" : selectedLabel(), true);
  const back = el("button", { class: "bern-icon-button bern-split-back", type: "button" }, B.icon("chevron.left", 18));
  B.bindAttr(back, "aria-label", () => B.tr("bern.navigation.back"));
  back.addEventListener("click", () => showingDetail.set(false));
  const toggle = el("button", { class: "bern-icon-button bern-split-toggle", type: "button", "aria-controls": sidebarId }, B.icon("sidebar.left", 18));
  const toggleLabel = () => B.tr(collapsed.get() ? "bern.navigation.show_sidebar" : "bern.navigation.hide_sidebar");
  B.bindAttr(toggle, "aria-label", toggleLabel);
  B.bindAttr(toggle, "title", toggleLabel);
  toggle.addEventListener("click", () => {
    collapsed.set(!collapsed.peek());
  });
  header.prepend(toggle);
  header.prepend(back);
  const body = el("div", { class: "bern-detail-body" });
  const column = el("div", { class: "bern-detail" }, header, body);
  if (detailStyle?.base?.background) column.style.background = cssColor(detailStyle.base.background);
  detail(body, inner);
  if (detailFooter) {
    const footerEl = el("div", { class: "bern-detail-footer" });
    detailFooter(footerEl, ctx);
    column.append(footerEl);
  }
  const node = el("div", { class: "bern-split" }, sidebar);
  const persistCommit = storageKey ? (w) => savePersistedSidebarWidth(storageKey, w) : null;
  if (width === undefined) node.append(splitter(node, sidebarId, dragged, persistCommit));
  node.append(column);
  effect(() => node.classList.toggle("bern-split-detail", showingDetail.get()));
  let firstFold = true;
  effect(() => {
    const folded = Boolean(collapsed.get());
    if (firstFold) firstFold = false;
    else node.style.setProperty("--bern-sidebar-fold", `${reduceMotion() ? 0 : SIDEBAR_FOLD}s`);
    node.classList.toggle("bern-split-collapsed", folded);
  });
  p.append(node);
}

/// The Window Splitter over a sidebar's trailing edge: an invisible strip
/// with the resize cursor that a pointer drags and the arrow keys step,
/// Home and End taking it to the narrowest and widest. Its value is the
/// sidebar's width; right to left, the sidebar grows to the left.
function splitter(split, sidebarId, dragged, onCommit = null) {
  const { min, max, step } = SIDEBAR_WIDTHS;
  const handle = el("div", {
    class: "bern-split-handle", role: "separator", tabindex: "0", "aria-orientation": "vertical",
    "aria-controls": sidebarId, "aria-valuemin": String(min), "aria-valuemax": String(max),
  });
  B.bindAttr(handle, "aria-label", () => B.tr("bern.navigation.sidebar"));
  effect(() => handle.setAttribute("aria-valuenow", String(dragged.get())));
  let lastCommitted = dragged.peek();
  const commit = () => {
    if (!onCommit) return;
    const current = dragged.peek();
    if (Math.abs(current - lastCommitted) < 1) return;
    lastCommitted = current;
    onCommit(current);
  };
  const resize = (to) => dragged.set(Math.round(Math.min(max, Math.max(min, to))));
  const outward = () => getComputedStyle(split).direction === "rtl" ? -1 : 1;
  handle.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    handle.focus?.({ preventScroll: true });
    const from = event.clientX;
    const start = dragged.peek();
    const sign = outward();
    handle.setPointerCapture(event.pointerId);
    split.classList.add("bern-split-resizing");
    const move = (moved) => resize(start + sign * (moved.clientX - from));
    const end = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("lostpointercapture", end);
      split.classList.remove("bern-split-resizing");
      commit();
    };
    handle.addEventListener("pointermove", move);
    // Capture ends with the button's release or a cancelled pointer.
    handle.addEventListener("lostpointercapture", end);
  });
  handle.addEventListener("keydown", (event) => {
    const width = dragged.peek();
    const to = {
      ArrowLeft: width - outward() * step, ArrowRight: width + outward() * step, Home: min, End: max,
    }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    resize(to);
    commit();
  });
  return handle;
}


/// A titled group of sidebar items.
export function SidebarSection(p, ctx, { title }, children) {
  const group = el("div", { class: "bern-sidebar-section", role: "group" });
  if (title) {
    const heading = el("div", { class: "bern-sidebar-heading" });
    B.bindText(heading, title);
    group.append(heading);
  }
  children(group, ctx);
  p.append(group);
}

/// One sidebar destination; it is part of the selection while mounted.
export function SidebarItem(p, ctx, { value, name, label, icon: glyph, style, badge }) {
  const registry = ctx.sidebar;
  const text = el("span");
  if (label) B.bindText(text, label);
  const option = el("div", { class: "bern-sidebar-item", role: "option" }, glyph ? B.icon(glyph, 16) : null, text);
  text.classList.add("bern-sidebar-label");
  if (badge !== undefined) {
    const counter = el("span", { class: "bern-sidebar-badge" });
    effect(() => {
      const value = typeof badge === "function" ? badge() : badge;
      counter.textContent = String(value);
      counter.hidden = Number(value) <= 0;
    });
    option.append(counter);
  }
  option.addEventListener("click", () => registry.choose(value));
  const entry = { value, name, label, option };
  registry.items.set([...registry.items.peek(), entry]);
  onCleanup(() => registry.items.set(registry.items.peek().filter((item) => item !== entry)));
  const selected = () => eq(registry.selection.get(), value);
  effect(() => option.setAttribute("aria-selected", selected() ? "true" : "false"));
  if (style) applyStyle(option, style, { selected });
  p.append(option);
}

// MARK: - Structural motion

const QUICK_FADE = [0.15, 1];

/// The start (or end) of a transition as layer values.
function transitionFrom(transition, node) {
  const from = { x: 0, y: 0, sx: 1, sy: 1, opacity: 0 };
  if (transition.kind === "pop") {
    from.sx = from.sy = transition.from;
  } else if (transition.kind === "grow") {
    from.opacity = 1;
    const edge = transition.edge;
    const rtl = getComputedStyle(node).direction === "rtl";
    const vertical = edge === "top" || edge === "bottom";
    node.style.transformOrigin = vertical ? `center ${edge}` : `${edge === "leading" ? (rtl ? "right" : "left") : (rtl ? "left" : "right")} center`;
    from[vertical ? "sy" : "sx"] = transition.from ?? 0;
  } else if (transition.kind === "slide") {
    const distance = transition.distance;
    const rtl = getComputedStyle(node).direction === "rtl";
    const edge = transition.edge;
    if (edge === "top") from.y = -distance;
    else if (edge === "bottom") from.y = distance;
    else if (edge === "leading") from.x = rtl ? distance : -distance;
    else if (edge === "trailing") from.x = rtl ? -distance : distance;
  } else if (transition.kind === "move") {
    // A sheet: its whole size beyond the edge, without fading.
    from.opacity = 1;
    const rtl = getComputedStyle(node).direction === "rtl";
    const edge = transition.edge;
    const height = node.offsetHeight;
    const width = node.offsetWidth;
    if (edge === "top") from.y = -height;
    else if (edge === "bottom") from.y = height;
    else if (edge === "leading") from.x = rtl ? width : -width;
    else if (edge === "trailing") from.x = rtl ? -width : width;
  }
  return from;
}

function playTransition(node, transition, entering, done, delay = 0) {
  const layer = layers(node).layer(entering ? "enter" : "exit");
  // With less motion, only a short fade.
  const motion = reduced ? QUICK_FADE : transition.motion;
  const from = reduced ? { x: 0, y: 0, sx: 1, sy: 1, opacity: 0 } : transitionFrom(transition, node);
  const start = entering ? from : { x: 0, y: 0, sx: 1, sy: 1, opacity: 1 };
  const end = entering ? { x: 0, y: 0, sx: 1, sy: 1, opacity: 1 } : from;
  for (const key of ["x", "y", "sx", "sy", "opacity"]) layer[key].set(start[key]);
  let left = 5;
  const finish = () => {
    if (--left === 0) done?.();
  };
  const play = () => {
    // A fade with less motion still moves; the spring settles quickly.
    for (const key of ["x", "y", "sx", "sy", "opacity"]) {
      if (reduced && key === "opacity") {
        fade(layer.opacity, start.opacity, end.opacity, 150, finish);
      } else {
        layer[key].to(end[key], motion, finish);
      }
    }
  };
  // A staggered element waits at its start, hidden, for its turn.
  if (delay > 0 && !reduced) setTimeout(play, delay * 1000);
  else play();
}

// MARK: - Stagger

/// The stagger clock of the container being built: its direct children
/// that appear take turns, `step` seconds apart. The count starts over
/// with each update. `play` says whether the container itself appeared in
/// an update, so its children play `appear` with it.
let clock = null;

function makeClock(step) {
  return { step, next: 0, resetting: false, play: false };
}

/// The delay of the next child to appear on `turns`.
function turn(turns) {
  const delay = turns.next * turns.step;
  turns.next += 1;
  if (!turns.resetting) {
    turns.resetting = true;
    queueMicrotask(() => {
      turns.next = 0;
      turns.resetting = false;
    });
  }
  return delay;
}

function withClock(next, body) {
  const saved = clock;
  clock = next;
  try {
    return body();
  } finally {
    clock = saved;
  }
}

B.hooks.clock = () => clock;
B.hooks.makeClock = makeClock;
B.hooks.withClock = withClock;

/// The children `body` builds are the staggering children of a container.
export function staggered(step, body) {
  const turns = makeClock(step);
  turns.play = B.isUpdating();
  return withClock(turns, body);
}

/// A plain timed fade, for reduced motion.
function fade(spring, from, to, duration, done) {
  const begin = performance.now();
  const step = (now) => {
    const t = Math.min(1, (now - begin) / duration);
    spring.set(from + (to - from) * t);
    if (t < 1) requestAnimationFrame(step);
    else done?.();
  };
  spring.set(from);
  requestAnimationFrame(step);
}

/// Waits for the disappearing transitions of removed nodes before they
/// leave the page.
B.hooks.exit = (node, done) => {
  if (!node.bernDisappear) return false;
  node.bernExiting = true;
  // Its scope has already been disposed. Keep the fading picture, but no
  // stale controls in keyboard/accessibility navigation or descendant hit
  // targets that override pointer-events while a replacement enters.
  node.inert = true;
  node.setAttribute("aria-hidden", "true");
  node.style.pointerEvents = "none";
  playTransition(node, node.bernDisappear, false, done);
  return true;
};

// MARK: - Shared elements

/// Elements that carry a `hero` key while mounted, and the last place of
/// those that just left, for the next one with the same key to grow from.
const heroes = new Map();
const departed = new Map();
const heroFlights = new Map();

function heroLeave(key, node) {
  const active = heroes.get(key) ?? [];
  const remaining = active.filter((item) => item !== node && item.isConnected);
  if (remaining.length) heroes.set(key, remaining); else heroes.delete(key);
  if (!node.isConnected) return;
  const rect = node.getBoundingClientRect();
  if (!rect.width || !rect.height) return;
  departed.set(key, { rect, node, ghost: ghostOf(node) });
  setTimeout(() => {
    if (departed.get(key)?.node === node) departed.delete(key);
    const flight = heroFlights.get(key);
    if (flight?.node === node && !node.isConnected) flight.cancel();
  }, 0);
}

/// A copy of `node` for the cross-fade, keeping the text look it inherits.
/// Media and drawings do not copy, so they get no ghost.
function ghostOf(node) {
  if (node.querySelector?.("video, canvas") || node.matches?.("video, canvas")) return null;
  const ghost = node.cloneNode(true);
  const style = getComputedStyle(node);
  ghost.style.font = style.font;
  ghost.style.color = style.color;
  ghost.style.letterSpacing = style.letterSpacing;
  ghost.style.borderRadius = style.borderRadius;
  ghost.style.margin = "0";
  ghost.removeAttribute("data-bern-target");
  ghost.setAttribute("aria-hidden", "true");
  for (const marked of ghost.querySelectorAll?.("[data-bern-target]") ?? []) marked.removeAttribute("data-bern-target");
  return ghost;
}

function heroEnter(key, node, motion) {
  const active = heroes.get(key) ?? [];
  const previous = active.at(-1);
  heroes.set(key, [...active.filter((item) => item !== node && item.isConnected), node]);
  queueMicrotask(() => {
    let from = departed.get(key) ?? (previous && previous !== node && previous.isConnected
      ? { rect: previous.getBoundingClientRect(), node: previous, ghost: ghostOf(previous) } : null);
    const flight = heroFlights.get(key);
    if (flight) { from = flight.snapshot(); flight.cancel(); }
    if (!from || !node.isConnected || reduced) return;
    departed.delete(key);
    // ScaleBox receives its first size from ResizeObserver, after the
    // mounting microtask. Keep the destination hidden until it has a
    // usable viewport rectangle; never discard a flight for a zero size.
    const visibility = node.style.visibility;
    node.style.visibility = "hidden";
    let attempts = 0;
    const ready = () => {
      if (!node.isConnected || reduced) { node.style.visibility = visibility; return; }
      const rect = node.getBoundingClientRect();
      if ((!rect.width || !rect.height) && ++attempts < 8) { requestAnimationFrame(ready); return; }
      node.style.visibility = visibility;
      if (!rect.width || !rect.height) return;
      if (node.matches("img") && from.ghost?.matches("img")) growPicture(key, node, from, motion);
      else grow(node, from, motion);
    };
    ready();
  });
}

/// Images fly entirely in viewport space using FLIP compositor-only transforms
/// (`translate3d` + `scale` + `opacity`) so no per-frame layout is triggered.
function growPicture(key, node, from, motion) {
  const to = node.getBoundingClientRect();
  const ghost = ghostOf(node);
  const old = from.ghost;
  const a = from.rect;
  const dstW = Math.max(1, to.width);
  const dstH = Math.max(1, to.height);
  const radius = (element, rect) => (parseFloat(element.style.borderRadius) || 0)
    * rect.width / (parseFloat(element.style.width) || rect.width);
  const r0 = radius(old, a), r1 = radius(ghost, to);
  for (const picture of [old, ghost]) {
    Object.assign(picture.style, {
      position: "fixed", margin: "0", maxWidth: "none", maxHeight: "none",
      minWidth: "0", minHeight: "0", visibility: "visible", pointerEvents: "none",
      zIndex: "2147483000", boxSizing: "border-box",
      left: `${to.left}px`, top: `${to.top}px`, width: `${dstW}px`, height: `${dstH}px`,
      transformOrigin: "0 0", willChange: "transform, opacity",
      borderRadius: `${Math.max(0, r1)}px`,
    });
    document.body.append(picture);
  }
  if (r0 > 0 && a.width > 0) {
    old.style.borderRadius = `${Math.max(0, r0 * (dstW / a.width))}px`;
  }
  const sourceVisibility = from.node?.style.visibility;
  const destinationVisibility = node.style.visibility;
  if (from.node) from.node.style.visibility = "hidden";
  node.style.visibility = "hidden";
  let curRect = { left: a.left, top: a.top, width: Math.max(1, a.width), height: Math.max(1, a.height) };
  let stopped = false;
  const cleanup = () => {
    if (stopped) return;
    stopped = true;
    old.remove(); ghost.remove();
    if (from.node) from.node.style.visibility = sourceVisibility;
    node.style.visibility = destinationVisibility;
    if (heroFlights.get(key)?.node === node) heroFlights.delete(key);
  };
  const progress = new Spring(0, (t) => {
    if (!node.isConnected || reduced) { running.delete(progress); progress.done = null; cleanup(); return; }
    const mix = (start, end) => start + (end - start) * t;
    const left = mix(a.left, to.left);
    const top = mix(a.top, to.top);
    const width = Math.max(1, mix(a.width, dstW));
    const height = Math.max(1, mix(a.height, dstH));
    curRect = { left, top, width, height };
    const tx = left - to.left;
    const ty = top - to.top;
    const sx = width / dstW;
    const sy = height / dstH;
    const transform = `translate3d(${tx}px, ${ty}px, 0) scale(${sx}, ${sy})`;
    old.style.transform = transform;
    ghost.style.transform = transform;
    old.style.opacity = "1";
    ghost.style.opacity = String(Math.max(0, Math.min(1, t)));
  });
  heroFlights.set(key, {
    node,
    snapshot: () => ({ rect: { ...curRect }, ghost: ghostOf(ghost), node }),
    cancel: () => { running.delete(progress); progress.done = null; cleanup(); },
  });
  progress.apply(0);
  progress.to(1, motion, cleanup);
}

/// The new element grows from the old one's place and size while the old
/// one's copy moves along and fades out: one spring drives both.
function grow(node, from, motion) {
  const to = layoutRect(node);
  if (!to.width || !to.height || reduced) return;
  const a = from.rect;
  const dx = a.left + a.width / 2 - (to.left + to.width / 2);
  const dy = a.top + a.height / 2 - (to.top + to.height / 2);
  const sx = a.width / to.width;
  const sy = a.height / to.height;
  const layer = layers(node).layer("hero");
  let ghost = null;
  if (from.ghost) {
    ghost = from.ghost;
    Object.assign(ghost.style, {
      position: "fixed", left: `${a.left}px`, top: `${a.top}px`, width: `${a.width}px`, height: `${a.height}px`,
      transform: "", opacity: "1", pointerEvents: "none", zIndex: "2147483000", boxSizing: "border-box",
    });
    document.body.append(ghost);
  }
  const progress = new Spring(0, (t) => {
    const u = 1 - t;
    layer.x.set(dx * u);
    layer.y.set(dy * u);
    layer.sx.set(1 + (sx - 1) * u);
    layer.sy.set(1 + (sy - 1) * u);
    layer.opacity.set(Math.max(0, Math.min(1, t)));
    if (ghost) {
      ghost.style.transform = `translate(${-dx * t}px, ${-dy * t}px) scale(${1 + (1 / sx - 1) * t}, ${1 + (1 / sy - 1) * t})`;
      ghost.style.opacity = String(Math.max(0, Math.min(1, 1 - t)));
    }
  });
  progress.apply(0);
  progress.to(1, motion, () => ghost?.remove());
}

// MARK: - Element decoration

/// The motion and appearance props any element takes, applied to the
/// element `build` makes: `appear` and `disappear` transitions, a `hero`
/// key, `reveal: hover`, `appearance`, `nudge`, and following scroll with
/// `scrollScale` and `scrollOpacity`.
export function Decorate(p, ctx, spec, build) {
  if (spec.reduceMotion) {
    const key = {};
    effect(() => {
      motionPreferences.set(key, Boolean(spec.reduceMotion()));
      updateReducedMotion();
    });
    onCleanup(() => {
      motionPreferences.delete(key);
      updateReducedMotion();
    });
  }
  const fragment = document.createDocumentFragment();
  // Elements inside this one enter with it, not on their own; a staggering
  // container's clock is only for its direct children.
  const animated = B.isEntering();
  const turns = clock;
  const inner = spec.appearance ? { ...ctx, appearance: spec.appearance } : ctx;
  B.structural(false, () => withClock(null, () => build(fragment, inner)));
  const nodes = [...fragment.childNodes].filter((node) => node.nodeType === Node.ELEMENT_NODE);
  for (const node of nodes) {
    if (spec.appearance) node.classList.add(`bern-appearance-${spec.appearance}`);
    if (spec.glass && !node.classList.contains("bern-search-palette-trigger")) {
      effect(() => node.classList.toggle("bern-glass", Boolean(spec.glass())));
    }
    if (spec.tint) {
      const tint = `var(--bern-${spec.tint.replace(/[._]/g, "-")})`;
      node.dataset.bernTint = spec.tint;
      node.style.setProperty("--bern-accent", tint);
      node.style.setProperty("--bern-focus-indicator", tint);
      node.style.setProperty("--bern-selection-background", tint);
      node.style.setProperty("--bern-on-accent", "var(--bern-surface-canvas)");
      node.style.setProperty("--bern-selection-foreground", "var(--bern-surface-canvas)");
    }
    if (spec.idleArea !== undefined) {
      node.classList.add("bern-idle-area");
      node.dataset.idleAfter = spec.idleArea;
    }
    if (spec.cursorHidden) {
      effect(() => node.classList.toggle("bern-cursor-hidden", Boolean(spec.cursorHidden())));
    }
    if (spec.reveal) {
      node.classList.add("bern-reveal");
      queueMicrotask(() => node.parentElement?.classList.add("bern-reveal-host"));
    }
    if (spec.disappear) node.bernDisappear = spec.disappear;
    if (spec.appear && (animated || turns?.play || spec.appearDelay !== undefined)) {
      const delay = (turns ? turn(turns) : 0) + (spec.appearDelay ?? 0);
      if (spec.appear.kind === "move" && !node.isConnected) {
        const start = () => {
          if (!node.isConnected || node.bernExiting) return;
          playTransition(node, spec.appear, true, null, delay);
        };
        queueMicrotask(() => {
          if (node.isConnected) start();
          else requestAnimationFrame(start);
        });
      } else {
        playTransition(node, spec.appear, true, null, delay);
      }
    }
    if (spec.hero) {
      const key = spec.hero;
      let current = null;
      effect(() => {
        const next = `${ctx?.win?.id ?? "root"}:${key()}`;
        untrack(() => {
          if (current !== null) heroLeave(current, node);
          current = next;
          heroEnter(next, node, spec.heroMotion);
        });
      });
      onCleanup(() => {
        if (current !== null) heroLeave(current, node);
      });
    }
    if (spec.spin) spin(node, spec.spin, spec.spinPeriod ?? 1);
    if (spec.glow !== undefined) glow(node, spec.glow, spec.glowOpacity ?? 0.4);
    if (spec.blur !== undefined) blur(node, spec.blur, spec.blurMotion);
    if (spec.opacity !== undefined) opacity(node, spec.opacity, spec.opacityMotion);
    if (spec.nudge) nudge(node, spec.nudge, spec.nudgeMotion);
    if (spec.nudgeKey) nudge(node, spec.nudgeKey, spec.nudgeMotion, spec.nudgeScale ?? 1.06, true);
    if (spec.scrollScale !== undefined || spec.scrollOpacity !== undefined) {
      scrollEffect(node, spec.scrollScale ?? 1, spec.scrollOpacity ?? 1, spec.scrollOriginX ?? 0.5, spec.scrollOriginY ?? 0.5);
    }
  }
  p.append(fragment);
}

// MARK: - Pointer events

/// Presses that belong to a control inside an element rather than to it.
const CONTROL_PRESS = 'button, a[href], input, select, textarea, [contenteditable="true"], [role="slider"]';
/// Double taps an element inside another took first.
const doubleTaken = new WeakSet();
/// The wheel deltas of one notch, by `deltaMode`: 100 pixels, what
/// Chromium reports for a notch and what trackpad scrolling adds up to;
/// 3 lines, what browsers reporting lines scroll for a notch; one page.
const WHEEL_NOTCH = [100, 3, 1];

/// `DoubleTap`, `ContextMenu`, `WheelUp` and `WheelDown` of the element
/// `build` makes, attached to its nodes as they are, so it lays out as it
/// would without them. A `Button` passes only its wheel; an element inside
/// another takes an event first.
export function PointerEvents(p, ctx, { doubleTap, label, menu, wheelUp, wheelDown, hover, hoverDelay, hovered, control }, build) {
  const fragment = document.createDocumentFragment();
  build(fragment, ctx);
  for (const node of [...fragment.children]) {
    const inControl = (event) => {
      if (control) return false;
      const pressed = event.target?.closest?.(CONTROL_PRESS);
      return Boolean(pressed && pressed !== node && node.contains(pressed));
    };
    if (doubleTap || menu || wheelUp || wheelDown || hover || hovered) node.classList.add("bern-pointer-target");
    if (doubleTap) doubleTapOn(node, doubleTap, inControl);
    if (menu) B.contextMenu(node, ctx, label ?? (() => null), menu);
    if (wheelUp || wheelDown) wheelOn(node, wheelUp, wheelDown);
    if (hover || hovered) hoverOn(node, hover, hoverDelay, hovered);
  }
  p.append(fragment);
}

/// Tracks pointer hover over `node`: writes `hovered` on enter/leave and/or
/// runs `action` after resting for `delay` seconds, ignoring touch input and
/// cancelling/resetting on leave, cancel, or unmount.
function hoverOn(node, action, delay = 0, hovered = null) {
  let timer = 0;
  let inside = false;
  const cancelTimer = () => {
    if (!timer) return;
    clearTimeout(timer);
    timer = 0;
  };
  const leave = () => {
    cancelTimer();
    if (!inside) return;
    inside = false;
    if (hovered && Boolean(hovered.peek())) hovered.set(false);
  };
  node.addEventListener("pointerenter", (event) => {
    if (event.pointerType === "touch") return;
    cancelTimer();
    if (!inside) {
      inside = true;
      if (hovered && !Boolean(hovered.peek())) hovered.set(true);
    }
    if (action) {
      timer = setTimeout(() => {
        timer = 0;
        action();
      }, Math.max(0, Number(delay) || 0) * 1000);
    }
  });
  node.addEventListener("pointerleave", leave);
  node.addEventListener("pointercancel", leave);
  onCleanup(leave);
}

/// A double click, or two touch taps close in time and place, runs
/// `action`; single presses go on to the content unchanged.
function doubleTapOn(node, action, inControl) {
  let down = null;
  let tap = null;
  // A browser may follow two touch taps with a dblclick of its own.
  let quietUntil = -Infinity;
  const run = (event) => {
    doubleTaken.add(event);
    action();
  };
  node.addEventListener("dblclick", (event) => {
    if (doubleTaken.has(event) || inControl(event) || event.timeStamp < quietUntil) return;
    run(event);
  });
  node.addEventListener("pointerdown", (event) => {
    down = event.pointerType === "touch" && event.isPrimary !== false ? { x: event.clientX, y: event.clientY } : null;
    if (!down) tap = null;
  });
  node.addEventListener("pointerup", (event) => {
    if (event.pointerType !== "touch" || !down) return;
    const moved = Math.hypot(event.clientX - down.x, event.clientY - down.y) > 10;
    down = null;
    if (moved || doubleTaken.has(event) || inControl(event)) {
      tap = null;
      return;
    }
    const at = { x: event.clientX, y: event.clientY, time: event.timeStamp };
    if (tap && at.time - tap.time <= B.DOUBLE_TAP_WINDOW_MS && Math.hypot(at.x - tap.x, at.y - tap.y) <= 20) {
      tap = null;
      quietUntil = at.time + B.DOUBLE_TAP_WINDOW_MS;
      run(event);
    } else tap = at;
  });
  node.addEventListener("pointercancel", () => {
    down = null;
    tap = null;
  });
}

/// Vertical wheel and trackpad scrolling over `node` runs `up` or `down`
/// once per notch it adds up to, and scrolls nothing around it.
function wheelOn(node, up, down) {
  let notches = 0;
  node.addEventListener("wheel", (event) => {
    // With Ctrl, and as a trackpad pinch, the wheel zooms the page.
    if (event.ctrlKey || event.defaultPrevented || !event.deltaY) return;
    if (Math.abs(event.deltaY) < Math.abs(event.deltaX ?? 0)) return;
    if (!(event.deltaY < 0 ? up : down)) return;
    event.preventDefault();
    const delta = event.deltaY / (WHEEL_NOTCH[event.deltaMode] ?? WHEEL_NOTCH[0]);
    if (Math.sign(delta) !== Math.sign(notches)) notches = 0;
    notches += delta;
    // Fractions of a notch summed in floating point fall just short.
    while (Math.abs(notches) >= 1 - 1e-9) {
      const toward = Math.sign(notches);
      notches -= toward;
      if (Math.abs(notches) < 1e-9) notches = 0;
      (toward < 0 ? up : down)?.();
    }
  }, { passive: false });
}

// MARK: - Reflow

/// Children of `container` slide to new places with `motion` instead of
/// jumping there, whatever moved them: rows coming and going, a sibling
/// growing.
export function reflow(container, motion) {
  // Conditional branches and keyed rows build into a fragment. A comment
  // travels with that fragment and identifies its real layout parent once
  // the synchronous mounting pass has finished.
  const anchor = container.nodeType === Node.ELEMENT_NODE ? null : document.createComment("bern-reflow");
  if (anchor) container.append(anchor);
  let disposed = false;
  let release = null;
  const attach = (parent) => {
    if (disposed || !parent) return;
    let controller = parent.bernReflow;
    if (!controller) {
      const places = new Map();
      const observed = new Set();
      let stopped = false;
      const place = (child) => {
        const rect = layoutRect(child);
        const base = parent.getBoundingClientRect();
        return { left: rect.left - base.left, top: rect.top - base.top };
      };
      const measure = () => {
        places.clear();
        for (const child of parent.children) places.set(child, place(child));
      };
      const sizes = new ResizeObserver(() => play());
      const play = () => {
        if (stopped) return;
        const mounted = new Set(parent.children);
        for (const child of observed) {
          if (!mounted.has(child)) { sizes.unobserve(child); observed.delete(child); }
        }
        for (const child of mounted) {
          if (!observed.has(child)) { sizes.observe(child); observed.add(child); }
          if (child.bernExiting) continue;
          const before = places.get(child);
          if (!before) continue;
          const now = place(child);
          const dx = before.left - now.left;
          const dy = before.top - now.top;
          if (Math.abs(dx) < 0.5 && Math.abs(dy) < 0.5) continue;
          const layer = layers(child).layer("reflow");
          layer.x.set(layer.x.value + dx);
          layer.y.set(layer.y.value + dy);
          layer.x.to(0, motion);
          layer.y.to(0, motion);
        }
        measure();
      };
      const children = new MutationObserver(play);
      children.observe(parent, { childList: true });
      sizes.observe(parent);
      for (const child of parent.children) { sizes.observe(child); observed.add(child); }
      measure();
      const frame = requestAnimationFrame(() => { if (!stopped) measure(); });
      controller = parent.bernReflow = {
        users: 0,
        stop() {
          stopped = true;
          cancelAnimationFrame(frame);
          children.disconnect();
          sizes.disconnect();
          places.clear();
          observed.clear();
          if (parent.bernReflow === this) delete parent.bernReflow;
        },
      };
    }
    controller.users += 1;
    release = () => { if (--controller.users === 0) controller.stop(); };
  };
  if (anchor) queueMicrotask(() => attach(anchor.parentElement));
  else attach(container);
  onCleanup(() => {
    disposed = true;
    release?.();
    anchor?.remove();
  });
}

// MARK: - Spinning

/// `spin`: while `when()` holds the node turns about its center, one turn
/// every `period` seconds, counterclockwise below zero; it stops where it
/// is, and stays still with reduced motion. The `rotate` property leaves
/// the transforms of the other motion alone.
export function spin(node, when, period) {
  node.style.animation = `bern-spin ${Math.abs(period)}s linear infinite${period < 0 ? " reverse" : ""}`;
  let on = false;
  const update = () => {
    node.style.animationPlayState = on && !reduced ? "running" : "paused";
  };
  effect(() => {
    on = Boolean(when());
    update();
  });
  reduceQuery.addEventListener("change", update);
  onCleanup(() => reduceQuery.removeEventListener("change", update));
}

// MARK: - Glow

/// Elements with `glow` and their lights. One set of listeners on the
/// document lights the ones under the pointer by where they are, not by
/// what is topmost there: a title laid over a cover leaves it lit.
const glows = new Map();
let lastPointer = null;

/// Pictures and other replaced elements cannot hold a light: it goes
/// beside them and takes their box each time it lights.
const REPLACED = new Set(["IMG", "VIDEO", "CANVAS", "IFRAME", "INPUT", "TEXTAREA", "SELECT"]);

/// The mouse lights what it is over; a finger, what it presses.
/// Uses strict read/write batching so multiple glowing nodes never interleave
/// layout reads and style writes.
function lightGlows(event) {
  if (event.type !== "scroll") lastPointer = event;
  if (!glows.size) return;
  const touch = event.pointerType !== undefined && event.pointerType !== "mouse";
  const gone = event.type === "pointerleave" || event.type === "blur" ||
    (touch && (event.type === "pointerup" || event.type === "pointercancel" || !event.buttons));

  // Pass 1 (Read): batch read all bounding rects and computed styles.
  const entries = [];
  for (const [node, info] of glows) {
    const box = node.getBoundingClientRect();
    const lit = !gone && box.width > 0 && box.height > 0 &&
      event.clientX >= box.left && event.clientX < box.left + box.width &&
      event.clientY >= box.top && event.clientY < box.top + box.height;
    let borderRadius = null;
    let needsRelative = false;
    let offsetWidth = 0;
    if (lit) {
      if (info.beside) {
        borderRadius = getComputedStyle(node).borderRadius;
      } else {
        if (info.light.parentNode !== node && getComputedStyle(node).position === "static") {
          needsRelative = true;
        }
        offsetWidth = node.offsetWidth;
      }
    }
    entries.push({ node, ...info, box, lit, borderRadius, needsRelative, offsetWidth });
  }

  // Pass 2 (Write): update unlit nodes, attach & update inline nodes, and
  // stage probe geometry for any `beside` lit nodes in one batch.
  const besideLit = [];
  for (const item of entries) {
    if (!item.lit) {
      item.light.classList.toggle("bern-lit", false);
      continue;
    }
    if (item.beside) {
      if (item.light.parentNode !== item.node.parentNode || item.node.nextSibling !== item.light) {
        item.node.after(item.light);
      }
      Object.assign(item.light.style, {
        left: "0px", top: "0px", width: "100px", height: "100px", borderRadius: item.borderRadius,
      });
      besideLit.push(item);
    } else {
      if (item.light.parentNode !== item.node) {
        if (item.needsRelative) item.node.style.position = "relative";
        item.node.append(item.light);
      }
      const unit = item.offsetWidth ? item.box.width / item.offsetWidth : 1;
      item.light.style.setProperty("--bern-glow-x", `${(event.clientX - item.box.left) / unit}px`);
      item.light.style.setProperty("--bern-glow-y", `${(event.clientY - item.box.top) / unit}px`);
      item.light.style.setProperty("--bern-glow-radius", `${Math.min(item.box.width, item.box.height) / unit * item.radius}px`);
      item.light.classList.toggle("bern-lit", true);
    }
  }

  // Pass 3 (Read) + Pass 4 (Write): only if replaced-element glows are lit.
  if (besideLit.length) {
    const origins = besideLit.map((item) => item.light.getBoundingClientRect());
    for (let i = 0; i < besideLit.length; i++) {
      const item = besideLit[i];
      const origin = origins[i];
      const unit = origin.width / 100 || 1;
      Object.assign(item.light.style, {
        left: `${(item.box.left - origin.left) / unit}px`,
        top: `${(item.box.top - origin.top) / unit}px`,
        width: `${item.box.width / unit}px`,
        height: `${item.box.height / unit}px`,
      });
      item.light.style.setProperty("--bern-glow-x", `${(event.clientX - item.box.left) / unit}px`);
      item.light.style.setProperty("--bern-glow-y", `${(event.clientY - item.box.top) / unit}px`);
      item.light.style.setProperty("--bern-glow-radius", `${Math.min(item.box.width, item.box.height) / unit * item.radius}px`);
      item.light.classList.toggle("bern-lit", true);
    }
  }
}

let glowFrame = 0;
let pendingGlowEvent = null;
function scheduleGlows(event) {
  if (event.type !== "scroll") lastPointer = event;
  if (!glows.size) return;
  pendingGlowEvent = event;
  if (glowFrame) return;
  glowFrame = requestAnimationFrame(() => {
    glowFrame = 0;
    const next = pendingGlowEvent;
    pendingGlowEvent = null;
    if (next) lightGlows(next);
  });
}

function flushGlowsNow(event) {
  if (glowFrame) {
    cancelAnimationFrame(glowFrame);
    glowFrame = 0;
  }
  pendingGlowEvent = null;
  lightGlows(event);
}

let watchingGlows = false;
function watchGlows() {
  if (watchingGlows) return;
  watchingGlows = true;
  const options = { capture: true, passive: true };
  document.addEventListener("pointermove", scheduleGlows, options);
  for (const name of ["pointerdown", "pointerup", "pointercancel"]) document.addEventListener(name, flushGlowsNow, options);
  document.documentElement.addEventListener("pointerleave", flushGlowsNow);
  globalThis.addEventListener?.("blur", flushGlowsNow);
  // What scrolls under a resting pointer lights or darkens as it passes.
  document.addEventListener("scroll", () => {
    if (!lastPointer || !glows.size) return;
    const { clientX, clientY, pointerType, buttons } = lastPointer;
    scheduleGlows({ type: "scroll", clientX, clientY, pointerType, buttons });
  }, options);
}

/// `glow`: a white light follows the pointer over `node`, `radius` times
/// its shorter side, `opacity` at the centre.
export function glow(node, radius, opacity) {
  const beside = REPLACED.has(node.tagName);
  const light = el("span", { class: "bern-glow-light", "aria-hidden": "true" });
  // Out of the flow even where a container places its children itself
  // (a Stack's children are relative, layered in one cell).
  light.style.position = "absolute";
  light.style.setProperty("--bern-glow-opacity", String(opacity));
  // Beside a picture the light is placed by its own left and top, not
  // laid out or aligned by the picture's container.
  if (beside) Object.assign(light.style, { inset: "auto", gridArea: "auto", placeSelf: "start", margin: "0" });
  glows.set(node, { light, radius, beside });
  watchGlows();
  onCleanup(() => {
    glows.delete(node);
    light.remove();
  });
}

// MARK: - Blur

/// Combines the independent CSS filter terms a node may carry: style shadow,
/// `blur`, and image `saturation`.
function writeFilter(node) {
  node.style.filter = [node.bernShadow, node.bernBlur, node.bernSaturation].filter(Boolean).join(" ");
}

/// `blur`: blurs `node` by `radius` points. Pictures and bounded surfaces are
/// clipped to their box and corners so the blur does not bleed past them, while
/// dynamic or unstyled text/layout containers stay unclipped and keep a stable
/// compositor layer for smooth spring animation. A radius bound to state
/// springs with `motion`. A style's shadow adds its filter to this one.
export function blur(node, radius, motion) {
  const dynamic = typeof radius === "function";
  const tag = String(node.tagName ?? "").toUpperCase();
  const isImage = tag === "IMG" || node.classList.contains("bern-image-wrap");
  if (dynamic) {
    // Keep a persistent GPU layer for animated blur so Safari does not tear
    // down and reallocate CAFilter backing stores across blur(0) <-> blur(>0).
    // Never touch `transform`, which belongs to scale/offset spring layers.
    const current = (node.style.willChange || "").trim();
    if (!current || current === "auto") {
      node.style.willChange = "filter";
    } else if (!current.split(",").map((part) => part.trim()).includes("filter")) {
      node.style.willChange = `${current}, filter`;
    }
    if (!node.style.isolation) node.style.isolation = "isolate";
  }
  bindNumber(radius, motion, (value) => {
    // Kept apart from the style's shadow, which the browser's own copy of
    // the filter no longer spells out the same way. Quantize to 0.05px steps
    // so tiny spring-tail changes do not churn filter backing buffers.
    const q = Math.round(value * 20) / 20;
    const next = q > 0.01 ? `blur(${q}px)` : "";
    if (node.bernBlur === next) return;
    node.bernBlur = next;
    writeFilter(node);
  });
  const hasNonZeroRadius = (value) => Boolean(value) && value !== "0px" && value !== "0";
  const hasOwnBox = () => (
    node.classList.contains("bern-styled-look")
    || hasNonZeroRadius(node.style.borderRadius)
    || Boolean(node.style.background || node.style.backgroundColor || node.style.border)
  );
  const isTextOrLayout = (
    node.classList.contains("bern-stack")
    || node.classList.contains("bern-layers")
    || node.classList.contains("bern-text")
    || node.classList.contains("bern-label")
  );
  // Clip blur bleed on images and bounded static surfaces, but do not mix
  // `clip-path: inset(...)` onto unstyled layout/text containers or dynamically
  // blurred non-image elements (which triggers Safari CAFilter edge artifacts).
  const shouldClip = isImage || (!dynamic && (!isTextOrLayout || hasOwnBox()));
  if (shouldClip) {
    let lastClip = null;
    const clip = () => {
      const nextClip = `inset(0 round ${getComputedStyle(node).borderRadius || node.style.borderRadius || "0px"})`;
      if (nextClip === lastClip) return;
      lastClip = nextClip;
      node.style.clipPath = nextClip;
    };
    const observer = new ResizeObserver(clip);
    observer.observe(node);
    onCleanup(() => observer.disconnect());
  }
}

/// `opacity`: a node's opacity in 0…1, springing with `motion` when bound to
/// state and multiplying with the other layers' opacities.
export function opacity(node, value, motion) {
  const layer = layers(node).layer("opacity");
  const clamp = (v) => {
    const n = Number(v);
    return Number.isFinite(n) ? Math.max(0, Math.min(1, n)) : 1;
  };
  if (typeof value !== "function") {
    layer.opacity.set(clamp(value));
    return;
  }
  layer.opacity.set(clamp(value()));
  let first = true;
  effect(() => {
    const next = clamp(value());
    if (first) {
      first = false;
      return;
    }
    untrack(() => layer.opacity.to(next, motion));
  });
}

// MARK: - Nudges

/// A short nudge each time `when()` turns true: a little larger, then back
/// with `motion`; still with reduced motion.
export function nudge(node, when, motion, scale = 1.06, keyed = false) {
  let before = untrack(when);
  const layer = layers(node).layer("nudge");
  effect(() => {
    const now = when();
    if ((keyed ? !eq(now, before) : now && !before) && !reduced) {
      untrack(() => {
        layer.sx.to(scale, [0.12, 1], () => layer.sx.to(1, motion));
        layer.sy.to(scale, [0.12, 1], () => layer.sy.to(1, motion));
      });
    }
    before = now;
  });
}

// MARK: - Scroll effects

/// Scale and opacity by the distance of the element's center from the
/// middle of the scroll view it is in: at the middle `scale` and full
/// opacity; a half viewport plus half its size away, plain size and
/// `opacity`. Computed each frame the view scrolls or resizes.
function scrollEffect(node, scale, opacity, originX = 0.5, originY = 0.5) {
  if (reduced) return;
  const layer = layers(node).layer("scroll");
  let view = null;
  const update = () => {
    if (!view || !node.isConnected) return;
    const horizontal = view.classList.contains("bern-scroll-horizontal");
    const port = view.getBoundingClientRect();
    const rect = layoutRect(node);
    const reach = horizontal ? (port.width + rect.width) / 2 : (port.height + rect.height) / 2;
    const distance = horizontal
      ? rect.left + rect.width / 2 - (port.left + port.width / 2)
      : rect.top + rect.height / 2 - (port.top + port.height / 2);
    const near = reach > 0 ? 1 - Math.min(1, Math.abs(distance) / reach) : 1;
    const factor = 1 + (scale - 1) * near;
    layer.sx.set(factor);
    layer.sy.set(factor);
    // Elements scale about their center: a scale about another point is
    // that, moved by (1 − factor) × (point − center).
    layer.x.set((1 - factor) * (originX - 0.5) * rect.width);
    layer.y.set((1 - factor) * (originY - 0.5) * rect.height);
    layer.opacity.set(opacity + (1 - opacity) * near);
  };
  let pending = false;
  const schedule = () => {
    if (pending) return;
    pending = true;
    requestAnimationFrame(() => {
      pending = false;
      update();
    });
  };
  const observer = new ResizeObserver(schedule);
  // The scroll view is known once the element is on the page.
  queueMicrotask(() => {
    view = node.closest(".bern-scroll");
    if (!view) return;
    view.addEventListener("scroll", schedule, { passive: true });
    observer.observe(view);
    schedule();
  });
  onCleanup(() => {
    view?.removeEventListener("scroll", schedule);
    observer.disconnect();
  });
}

// MARK: - Idle windows

/// `window.idle` turns true after `seconds` without pointer, touch, wheel
/// or key input in the window, and false at the next input. With
/// `idle_area`s on the page, a mouse inside the window counts only while it
/// rests over one, for that area's seconds: over other controls it stays
/// awake, and once the mouse leaves the window it falls back to `seconds`.
B.hooks.idle = (win, seconds, enabled = () => true) => {
  let timer = 0;
  // What the mouse is over, null once it left the window; touch and pens
  // leave it undefined, so areas do not apply to them.
  let mouseOver;
  let mousePoint = null;
  const track = (event) => {
    const mouse = event.pointerType === "mouse";
    mouseOver = mouse ? event.target : undefined;
    mousePoint = mouse ? { x: event.clientX, y: event.clientY } : null;
  };
  // How long the input that came last lets the window rest, or null when
  // it keeps the window awake.
  const quiet = () => {
    if (mouseOver === undefined || mouseOver === null || !win.element.querySelector(".bern-idle-area")) return seconds;
    // Waking the window can mount a toolbar underneath a stationary mouse.
    // Recheck the live hit target, including after its entrance animation;
    // the pointer event's original video target is no longer authoritative.
    const hit = mousePoint ? document.elementFromPoint(mousePoint.x, mousePoint.y) : mouseOver;
    const area = hit?.closest?.(".bern-idle-area");
    return area ? Number(area.dataset.idleAfter) : null;
  };
  const arm = () => {
    clearTimeout(timer);
    const wait = quiet();
    if (enabled() && wait !== null) timer = setTimeout(() => {
      const typing = document.activeElement?.matches("input:not([type=range]),textarea");
      const popup = document.querySelector(".bern-popover:not([hidden]),.bern-menu-popover:not([hidden]),.bern-menubar-panel,[popover]:popover-open");
      if (typing || popup || quiet() === null) rest(); else win.idle.set(true);
    }, wait * 1000);
  };
  const rest = () => {
    clearTimeout(timer);
    if (win.idle.peek()) win.idle.set(false);
    arm();
  };
  const events = ["pointermove", "pointerdown", "wheel", "touchstart"];
  const keydown = (event) => { if (!quietKeyEvents.has(event)) rest(); };
  const idleWatcher = { element: win.element, rest };
  idleWatchers.add(idleWatcher);
  const leave = (event) => {
    if (event.pointerType === "mouse") {
      mouseOver = null;
      mousePoint = null;
      if (!win.idle.peek()) arm();
    }
  };
  // The pointer is known before the input that wakes the window counts.
  for (const name of ["pointermove", "pointerdown"]) win.element.addEventListener(name, track, { capture: true, passive: true });
  for (const name of events) win.element.addEventListener(name, rest, { capture: true, passive: true });
  win.element.addEventListener("keydown", keydown, { capture: true, passive: true });
  win.element.addEventListener("pointerleave", leave);
  effect(() => win.element.classList.toggle("bern-idle", win.idle.get()));
  let previousEnabled;
  effect(() => { const next = enabled(); if (next !== previousEnabled) { previousEnabled = next; rest(); } });
  onCleanup(() => {
    clearTimeout(timer);
    idleWatchers.delete(idleWatcher);
    for (const name of ["pointermove", "pointerdown"]) win.element.removeEventListener(name, track, { capture: true });
    for (const name of events) win.element.removeEventListener(name, rest, { capture: true });
    win.element.removeEventListener("keydown", keydown, { capture: true });
    win.element.removeEventListener("pointerleave", leave);
  });
  rest();
};

// MARK: - Orientation

/// `Window(landscape:)`: while `wanted()` holds the page is locked to
/// landscape, and after it the device's orientation counts again.
/// Browsers lock only on phones and tablets, and most only while the page
/// is fullscreen or an installed app, so the lock is asked for again each
/// time fullscreen begins; where it is refused, the page keeps the
/// device's orientation.
B.hooks.landscape = (wanted) => {
  const orientation = globalThis.screen?.orientation;
  if (!orientation?.lock) return;
  let on = false;
  const apply = () => {
    if (on) orientation.lock("landscape").catch(() => {});
    else try { orientation.unlock(); } catch {}
  };
  effect(() => { const next = wanted(); if (next !== on) { on = next; apply(); } });
  const again = () => { if (on && document.fullscreenElement) apply(); };
  document.addEventListener("fullscreenchange", again);
  onCleanup(() => {
    document.removeEventListener("fullscreenchange", again);
    if (on) { on = false; apply(); }
  });
};

// MARK: - Files

/// Extensions of the file kinds `files:` names, from the build.
const KIND_EXTENSIONS = {};
const KIND_TYPES = { video: "video/", audio: "audio/", picture: "image/", photo: "image/" };

export function fileKinds(table) {
  Object.assign(KIND_EXTENSIONS, table);
}

function words(kinds) {
  return (kinds ?? "any").split(/[\s,]+/).filter(Boolean).map((word) => word.toLowerCase());
}

function extensionOf(name) {
  const path = name.split(/[?#]/)[0];
  const dot = path.lastIndexOf(".");
  return dot > path.lastIndexOf("/") ? path.slice(dot + 1).toLowerCase() : "";
}

/// Whether a file named `name` (or at a URL), of MIME `type` when known,
/// is one of `kinds`.
export function accepts(name, type, kinds) {
  const ext = extensionOf(name ?? "");
  return words(kinds).some((word) => {
    if (word === "any") return true;
    if (word === "folder") return false;
    if (word.startsWith(".")) return ext === word.slice(1);
    if ((KIND_EXTENSIONS[word] ?? []).includes(ext)) return true;
    return Boolean(type && KIND_TYPES[word] && type.startsWith(KIND_TYPES[word]));
  });
}

/// The `accept` attribute of a file input for `kinds`.
function acceptOf(kinds) {
  const parts = [];
  for (const word of words(kinds)) {
    if (word === "any" || word === "folder") return "";
    if (word.startsWith(".")) parts.push(word);
    else {
      if (KIND_TYPES[word]) parts.push(`${KIND_TYPES[word]}*`);
      for (const ext of KIND_EXTENSIONS[word] ?? []) parts.push(`.${ext}`);
    }
  }
  return parts.join(",");
}

/// A page URL for a file the user gave: picked, dropped or opened with the
/// application. The browser keeps it while the page lives, and the engine
/// reads the file's name and bytes through it.
function fileURL(file) {
  const url = URL.createObjectURL(file);
  B.pageFiles.set(url, file);
  return url;
}

/// A page URL for the folder the user picked, from the files the browser
/// gave for it (`webkitRelativePath` says where each is in the folder).
/// The folders inside it get URLs too, and every file its own, so the
/// engine lists the folder and reads its files as it does elsewhere. A
/// folder without files gives nothing: the browser does not name it.
export function folderURL(files) {
  const folders = new Map();
  const folderAt = (path) => {
    let folder = folders.get(path);
    if (folder) return folder;
    const slash = path.lastIndexOf("/");
    folder = { url: URL.createObjectURL(new Blob()), name: path.slice(slash + 1), entries: [] };
    folders.set(path, folder);
    B.pageFolders.set(folder.url, folder);
    if (slash > 0) folderAt(path.slice(0, slash)).entries.push({ url: folder.url, name: folder.name, folder: true, size: 0 });
    return folder;
  };
  let top = null;
  for (const file of files) {
    const path = file.webkitRelativePath || file.name;
    const slash = path.lastIndexOf("/");
    if (slash <= 0) continue;
    top ??= folderAt(path.slice(0, path.indexOf("/")));
    folderAt(path.slice(0, slash)).entries.push({ url: fileURL(file), name: file.name, folder: false, size: file.size, modified: file.lastModified });
  }
  return top?.url ?? null;
}

function giveFile(file, give) {
  const url = fileURL(file);
  B.prepareFile(url).then(() => give(url)).catch(error => {
    B.pageFiles.delete(url);
    URL.revokeObjectURL(url);
    window.alert(String(error?.message ?? error));
  });
}

/// `paste:` of a control: the text on the clipboard goes to `give`, unless
/// there is none or the browser refuses to read it.
export function paste(give) {
  navigator.clipboard?.readText?.().then((text) => {
    if (text) give(text);
  }, () => {});
}

/// The browser's open panel for `kinds`; `give(url)` runs with the chosen
/// file, nothing on cancel.
export function pick(kinds, give) {
  const input = el("input", { type: "file", accept: acceptOf(kinds), hidden: true });
  const folder = words(kinds).includes("folder");
  if (folder) input.webkitdirectory = true;
  input.addEventListener("change", () => {
    const files = [...(input.files ?? [])];
    input.remove();
    if (folder) {
      const url = folderURL(files);
      if (url) give(url);
    } else if (files[0]) giveFile(files[0], give);
  });
  input.addEventListener("cancel", () => input.remove());
  document.body.append(input);
  input.click();
}

/// Multi-file open panel for `kinds`; `give(urls)` runs with all chosen files.
export function pickMany(kinds, give) {
  const input = el("input", { type: "file", accept: acceptOf(kinds), multiple: true, hidden: true });
  const folder = words(kinds).includes("folder");
  if (folder) input.webkitdirectory = true;
  input.addEventListener("change", () => {
    const files = [...(input.files ?? [])];
    input.remove();
    if (!files.length) return;
    const urls = [];
    let pending = files.length;
    for (const file of files) {
      giveFile(file, (url) => {
        urls.push(url);
        pending -= 1;
        if (pending === 0 && urls.length) give(urls);
      });
    }
  });
  input.addEventListener("cancel", () => input.remove());
  document.body.append(input);
  input.click();
}

const SAVE_EXTENSION_MIME = {
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  webp: "image/webp",
  gif: "image/gif",
  svg: "image/svg+xml",
  bmp: "image/bmp",
  ico: "image/x-icon",
  avif: "image/avif",
  json: "application/json",
  txt: "text/plain",
  md: "text/markdown",
  csv: "text/csv",
  xml: "application/xml",
  html: "text/html",
  css: "text/css",
  js: "text/javascript",
  pdf: "application/pdf",
  zip: "application/zip",
  mp4: "video/mp4",
  webm: "video/webm",
  mkv: "video/x-matroska",
  mp3: "audio/mpeg",
  wav: "audio/wav",
  flac: "audio/flac",
  ogg: "audio/ogg",
};

function savePickerTypes(kinds) {
  const tokens = words(kinds);
  if (!tokens.length || tokens.includes("any") || tokens.includes("folder")) return null;
  const exts = new Set();
  for (const word of tokens) {
    if (word.startsWith(".")) {
      if (/^\.[a-z0-9]{1,16}$/.test(word)) exts.add(word);
    } else {
      for (const ext of KIND_EXTENSIONS[word] ?? []) {
        const dot = `.${String(ext).toLowerCase()}`;
        if (/^\.[a-z0-9]{1,16}$/.test(dot)) exts.add(dot);
      }
    }
  }
  if (!exts.size) return null;
  const accept = {};
  for (const ext of exts) {
    const mime = SAVE_EXTENSION_MIME[ext.slice(1)] ?? "application/octet-stream";
    (accept[mime] ??= []).push(ext);
  }
  return [{ accept }];
}

let saveHandleSequence = 0;

/// Save destination picker (uses File System Access API when available,
/// storing the handle for `bern::files::write` and falling back to browser
/// downloads when unavailable or disallowed).
export function saveFile(kinds, suggestedName, give) {
  const rawName = typeof suggestedName === "function" ? suggestedName() : (suggestedName ?? "");
  const chosen = rawName || "Untitled";
  const fallback = () => {
    const url = "download:" + encodeURIComponent(chosen);
    give(url, chosen);
  };
  if (typeof window !== "undefined" && typeof window.showSaveFilePicker === "function") {
    const opts = {};
    if (rawName) opts.suggestedName = rawName;
    const types = savePickerTypes(kinds);
    if (types) opts.types = types;
    let picked;
    try {
      picked = window.showSaveFilePicker(opts);
    } catch (err) {
      if (err?.name === "AbortError") return;
      fallback();
      return;
    }
    Promise.resolve(picked).then(
      (handle) => {
        if (!handle) {
          fallback();
          return;
        }
        const finalName = handle.name || chosen;
        const url = "save:page/" + (++saveHandleSequence) + "/" + encodeURIComponent(finalName);
        B.pageSaveHandles.set(url, { handle, name: finalName });
        give(url, finalName);
      },
      (err) => {
        if (err?.name === "AbortError") return;
        fallback();
      },
    );
    return;
  }
  fallback();
}

/// Files the browser hands the page as an installed app's file handler
/// (`launchQueue`), for drop areas with `opens: true`.
const openers = [];
let launchConsumer = false;

function listenForLaunches() {
  if (launchConsumer || !("launchQueue" in window)) return;
  launchConsumer = true;
  window.launchQueue.setConsumer(async (params) => {
    for (const handle of params.files ?? []) {
      const file = await handle.getFile();
      const opener = [...openers].reverse().find((entry) => accepts(file.name, file.type, entry.kinds));
      if (opener) giveFile(file, opener.give);
    }
  });
}

// MARK: - Buttons with content

/// A button showing its content instead of a label: no frame of its own,
/// the content as it is; a style's corner clips it.
export function ContentButton(p, ctx, { id, label, cursor, enabled, repeat, repeatDelay, repeatInterval, style, shape, height, setFile, fileKinds: kinds, defaultFocus, menu, doubleTap }, action, content) {
  // A capsule is the platform's button around the content, as it is around
  // a label; otherwise the content is all there is.
  const framed = shape === "capsule";
  const cursorClass = cursor === "pointer" || cursor === "default" ? ` bern-cursor-${cursor}` : "";
  const node = el("button", { class: `${framed ? "bern-button bern-button-standard" : "bern-content-button"}${cursorClass}`, type: "button" });
  B.bindAttr(node, "aria-label", label);
  content(node, ctx);
  const isEnabled = enabled ?? (() => true);
  effect(() => {
    node.disabled = !isEnabled();
  });
  B.mark(node, ctx, id);
  const repeatConfig = repeat ? { enabled: repeat, delay: repeatDelay, interval: repeatInterval } : null;
  B.buttonActivation(node, action, doubleTap, isEnabled, repeatConfig);
  B.control(ctx, {
    target: () => B.target(ctx, id), role: "button", label, enabled: isEnabled,
    actions: { activate: () => action?.(), ...(setFile ? { setFile, fileKinds: kinds } : {}) },
  });
  if (style) applyStyle(node, style, {});
  B.contextMenu(node, ctx, label, menu);
  if (shape === "capsule") node.classList.add("bern-control-capsule");
  else bindLength(node, "height", height);
  p.append(node);
  if (defaultFocus) B.startFocus(node);
}

// MARK: - Switches as buttons

/// `Switch(style: button)`, and any switch in a toolbar: a button that
/// stays pressed while on.
export function Switch(p, ctx, spec) {
  if (spec.style !== "button" && !ctx.inToolbar) {
    B.Switch(p, ctx, spec);
    return;
  }
  const { id, label, field, icon: glyph } = spec;
  const iconOnly = Boolean(glyph) && ctx.inToolbar;
  const node = el("button", {
    class: `${iconOnly ? "bern-icon-button" : "bern-button bern-button-standard"} bern-toggle-button`, type: "button",
  }, glyph ? B.icon(glyph, 16) : null);
  if (!iconOnly) {
    const text = el("span");
    B.bindText(text, label);
    node.append(text);
  }
  // A switch shown as a capsule or chip button is the web's pill chip.
  if (spec.shape === "capsule" || spec.shape === "chip") node.classList.add("bern-control-capsule");
  bindLength(node, "height", spec.height);
  B.bindAttr(node, "aria-label", label);
  B.bindAttr(node, "title", label);
  effect(() => node.setAttribute("aria-pressed", field.get() ? "true" : "false"));
  node.addEventListener("click", () => field.set(!field.peek()));
  B.mark(node, ctx, id);
  B.control(ctx, {
    target: () => B.target(ctx, id), role: "switch", label,
    actions: { setBool: (value) => field.set(value), activate: () => field.set(!field.peek()), value: () => (field.peek() ? "true" : "false") },
  });
  p.append(node);
}

// MARK: - Split buttons

/// A toggle linked with a button that shows `content` in a popover, such as
/// the usual settings of what the toggle turns on. External entries turn
/// it on or off with `set_bool` and open the popover with `activate`.
export function ControlGroup(p, ctx, { label, height }, content) {
  const node = el("div", { class: "bern-control-group", role: "group" });
  if (label) B.bindAttr(node, "aria-label", label);
  effect(() => node.style.setProperty("--bern-group-height", `${Math.max(24, Number((typeof height === "function" ? height() : height) ?? 40))}px`));
  content(node, ctx);
  p.append(node);
}

export function SplitButton(p, ctx, { id, label, icon: glyph, field, more, shape, height }, content) {
  const toggle = el("button", { class: "bern-icon-button bern-toggle-button bern-split-main", type: "button" },
    glyph ? B.icon(glyph, 16) : null);
  {
    const text = el("span");
    B.bindText(text, label);
    toggle.append(text);
  }
  B.bindAttr(toggle, "aria-label", label);
  B.bindAttr(toggle, "title", label);
  effect(() => toggle.setAttribute("aria-pressed", field.get() ? "true" : "false"));
  toggle.addEventListener("click", () => field.set(!field.peek()));
  const panelId = `bern-split-${Math.random().toString(36).slice(2)}`;
  const chevron = el("button", {
    class: "bern-icon-button bern-split-more", type: "button", "aria-haspopup": "dialog",
    "aria-expanded": "false", popovertarget: panelId,
  }, B.icon("chevron.down", 14));
  B.bindAttr(chevron, "aria-label", more ?? (() => B.tr("bern.split.more")));
  const panel = el("div", { class: "bern-popover-panel", id: panelId, popover: "auto", role: "dialog" });
  const body = el("div", { class: "bern-popover-body" });
  panel.append(body);
  B.bindAttr(panel, "aria-label", label);
  B.dismissPopoverOnOutsidePress(panel, chevron);
  content(body, { ...ctx, nestedTabs: true });
  panel.addEventListener("beforetoggle", (event) => {
    const open = event.newState === "open";
    chevron.setAttribute("aria-expanded", open ? "true" : "false");
    if (open) {
      syncPopoverHost(panel, chevron);
      B.placePopover(panel, node);
      panel.style.minWidth = `${Math.max(240, node.getBoundingClientRect().width)}px`;
    }
  });
  onCleanup(() => {
    if (panel.matches(":popover-open")) panel.hidePopover();
    panel.remove();
  });
  const node = el("div", { class: "bern-split-button", role: "group" }, toggle, chevron);
  mountPopoverPanel(panel, node);
  // The web's split button is the standard one, at the standard height.
  if (shape === "capsule") {
    node.classList.add("bern-split-capsule");
    effect(() => node.classList.toggle("bern-split-selected", Boolean(field.get())));
  }
  B.mark(toggle, ctx, id);
  B.control(ctx, {
    target: () => B.target(ctx, id), role: "split_button", label,
    actions: {
      setBool: (value) => field.set(value),
      activate: () => panel.showPopover(),
      value: () => (field.peek() ? "true" : "false"),
    },
  });
  p.append(node);
}

// MARK: - Notices

/// A short notice that shows when it appears or `key` changes and hides
/// itself after `duration` seconds, read out politely. Notices of a window
/// share a place at its bottom edge.
export function Toast(p, ctx, { content, icon: glyph, key, duration, motion }) {
  const holder = ctx.win.element;
  let place = holder.querySelector(":scope > .bern-toasts");
  if (!place) {
    place = el("div", { class: "bern-toasts", role: "status", "aria-live": "polite" });
    holder.append(place);
  }
  let shown = null;
  let timer = 0;
  const hide = () => {
    const node = shown;
    shown = null;
    if (!node) return;
    const layer = layers(node).layer("enter");
    if (reduced) {
      node.remove();
      return;
    }
    layer.y.to(16, [0.25, 1]);
    layer.opacity.to(0, [0.25, 1], () => node.remove());
  };
  // The notice shows again only for a new key or text: the getters read
  // state that may change for other reasons too.
  let last = null;
  effect(() => {
    const now = key();
    const text = content();
    if (last && eq(last[0], now) && last[1] === text) return;
    last = [now, text];
    untrack(() => {
      clearTimeout(timer);
      if (shown) shown.remove();
      const label = el("span");
      label.textContent = text;
      const node = el("div", { class: "bern-toast" }, glyph ? B.icon(glyph, 16) : null, label);
      place.append(node);
      shown = node;
      const layer = layers(node).layer("enter");
      layer.y.set(24);
      layer.opacity.set(0);
      layer.y.to(0, motion);
      layer.opacity.to(1, motion);
      timer = setTimeout(hide, (duration ?? 3) * 1000);
    });
  });
  onCleanup(() => {
    clearTimeout(timer);
    shown?.remove();
  });
}

// MARK: - Inspector

/// A side panel at the trailing edge of the detail column that pushes the
/// content aside while `presented`; on narrow windows a sheet from the
/// bottom. It slides in and out with `motion`.
export function Inspector(p, ctx, { presented, width, motion }, children) {
  const panel = el("aside", { class: "bern-inspector" });
  const size = width ?? 280;
  panel.style.setProperty("--bern-inspector-width", `${size}px`);
  children(panel, ctx);
  p.append(panel);
  let column = null;
  const layer = layers(panel).layer("enter");
  const narrow = () => panel.ownerDocument.defaultView.innerWidth < 768;
  let first = true;
  effect(() => {
    const open = presented.get();
    untrack(() => {
      column ??= panel.closest(".bern-detail");
      column?.classList.toggle("bern-inspecting", open);
      column?.style.setProperty("--bern-inspector-width", `${size}px`);
      panel.classList.toggle("bern-inspector-open", open);
      const away = narrow() ? { x: 0, y: 320 } : { x: size, y: 0 };
      if (first) {
        first = false;
        layer.x.set(open ? 0 : away.x);
        layer.y.set(open ? 0 : away.y);
        panel.hidden = !open;
        return;
      }
      if (open) {
        panel.hidden = false;
        layer.x.set(layer.x.value || away.x);
        layer.y.set(layer.y.value || away.y);
        layer.x.to(0, motion);
        layer.y.to(0, motion);
      } else {
        let left = 2;
        const done = () => {
          if (--left === 0 && !presented.peek()) panel.hidden = true;
        };
        layer.x.to(away.x, motion, done);
        layer.y.to(away.y, motion, done);
      }
    });
  });
  // On narrow windows Escape and the back gesture close the sheet.
  panel.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      presented.set(false);
    }
  });
  onCleanup(() => column?.classList.remove("bern-inspecting"));
}

// MARK: - Drop areas

/// Its content accepts a file dragged onto it: while an acceptable file is
/// over it `over` is true; dropping stores the file in `field` and runs the
/// action. Other files are refused. With `opens`, files the browser hands
/// the installed page also arrive here.
export function Drop(p, ctx, { id, label, field, kinds, over, opens }, action, content) {
  const node = el("div", { class: "bern-drop" });
  B.bindAttr(node, "aria-label", label);
  content(node, ctx);
  const give = (url) => {
    field.set({ url });
    action?.();
  };
  const acceptable = (event) => {
    const items = [...(event.dataTransfer?.items ?? [])].filter((item) => item.kind === "file");
    if (!items.length) return false;
    // While dragging, browsers show types but not names.
    return items.some((item) => !item.type || accepts("", item.type, kinds) || words(kinds).includes("any"));
  };
  let depth = 0;
  node.addEventListener("dragenter", (event) => {
    if (!acceptable(event)) return;
    event.preventDefault();
    if (depth++ === 0) over?.set(true);
  });
  node.addEventListener("dragover", (event) => {
    if (!acceptable(event)) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "copy";
  });
  node.addEventListener("dragleave", () => {
    if (depth > 0 && --depth === 0) over?.set(false);
  });
  node.addEventListener("drop", (event) => {
    event.preventDefault();
    depth = 0;
    over?.set(false);
    const file = [...(event.dataTransfer?.files ?? [])].find((one) => accepts(one.name, one.type, kinds));
    if (file) giveFile(file, give);
  });
  if (opens) {
    const entry = { kinds, give };
    openers.push(entry);
    onCleanup(() => openers.splice(openers.indexOf(entry), 1));
    listenForLaunches();
  }
  B.trackLayout(node, "column");
  B.mark(node, ctx, id);
  B.control(ctx, {
    target: () => B.target(ctx, id), role: "drop", label,
    actions: { setFile: give, fileKinds: kinds ?? "any", value: () => field.peek()?.url ?? null },
  });
  p.append(node);
}

// MARK: - Gestures bound to values

function clamp(value, min, max) {
  return Math.min(max, Math.max(min, value));
}

/// Pinching the content — two fingers, or a trackpad pinch, which the
/// browser reports as a wheel with Control — scales `field` within `min`
/// and `max`; `commit` runs when the gesture ends.
export function Pinch(p, ctx, { id, label, field, min, max }, commit, content) {
  const node = el("div", { class: "bern-gesture bern-pinch" });
  content(node, ctx);
  let settle = 0;
  node.addEventListener("wheel", (event) => {
    if (!event.ctrlKey) return;
    event.preventDefault();
    field.set(clamp(field.peek() * Math.exp(-event.deltaY * 0.01), min, max));
    clearTimeout(settle);
    settle = setTimeout(() => commit?.(), 200);
  }, { passive: false });
  const touches = new Map();
  let start = null;
  const spread = () => {
    const [a, b] = [...touches.values()];
    return Math.hypot(a.x - b.x, a.y - b.y);
  };
  node.addEventListener("pointerdown", (event) => {
    if (event.pointerType !== "touch") return;
    touches.set(event.pointerId, { x: event.clientX, y: event.clientY });
    if (touches.size === 2) start = { distance: spread(), value: field.peek() };
  });
  node.addEventListener("pointermove", (event) => {
    if (!touches.has(event.pointerId)) return;
    touches.set(event.pointerId, { x: event.clientX, y: event.clientY });
    if (touches.size === 2 && start?.distance > 0) {
      field.set(clamp(start.value * (spread() / start.distance), min, max));
    }
  });
  const end = (event) => {
    if (!touches.delete(event.pointerId)) return;
    if (start && touches.size < 2) {
      start = null;
      commit?.();
    }
  };
  for (const name of ["pointerup", "pointercancel"]) node.addEventListener(name, end);
  B.trackLayout(node, "column");
  B.mark(node, ctx, id);
  B.control(ctx, {
    target: () => B.target(ctx, id), role: "pinch", label,
    actions: {
      setNumber: (value) => {
        field.set(clamp(value, min, max));
        commit?.();
      },
      value: () => B.num(field.peek()),
    },
  });
  p.append(node);
}

/// Dragging over the content along `axis` moves `field` through its range
/// over `distance` pixels (up and right increase it); `commit` runs when
/// the pointer lifts.
export function Swipe(p, ctx, { id, label, field, min = 0, max = 1, axis, distance = 300, track = false, continuous = false, active, onCommit }, action, content) {
  const vertical = (axis ?? "vertical") === "vertical";
  const node = el("div", { class: `bern-gesture bern-swipe bern-swipe-${vertical ? "vertical" : "horizontal"}` });
  active?.set(false);
  content(node, ctx);
  let drag = null;
  let ending = false;
  const detach = () => {
    document.removeEventListener("pointermove", move, true);
    document.removeEventListener("pointerup", end, true);
    document.removeEventListener("pointercancel", cancel, true);
  };
  const take = () => {
    const old = drag;
    drag = null;
    detach();
    return old;
  };
  const clear = (old) => {
    try { active?.set(false); }
    finally {
      if (old && node.hasPointerCapture?.(old.pointer)) node.releasePointerCapture(old.pointer);
    }
  };
  const reset = () => {
    // An action can synchronously unmount its own view. Its in-flight
    // completion owns cleanup until both actions have read the final value.
    if (!ending) clear(take());
  };
  const finish = (old, change, invokeAction) => {
    ending = true;
    try {
      // Keep a Watch from resetting the draft between the two actions,
      // including external setNumber while active was already false.
      B.batch(() => {
        change();
        if (invokeAction) action?.();
        onCommit?.();
      });
    } finally {
      ending = false;
      clear(old);
    }
  };
  const trackValue = (event) => {
    const rect = node.getBoundingClientRect?.() ?? { left: 0, top: 0, width: 0, height: 0 };
    const span = vertical ? rect.height : rect.width;
    let fraction = 0;
    if (span > 0) {
      if (vertical) {
        fraction = clamp(1 - (event.clientY - rect.top) / span, 0, 1);
      } else {
        const raw = clamp((event.clientX - rect.left) / span, 0, 1);
        const dir = node.dir || globalThis.getComputedStyle?.(node)?.direction || document?.dir || "ltr";
        fraction = dir === "rtl" ? 1 - raw : raw;
      }
    }
    return clamp(min + fraction * (max - min), min, max);
  };
  const update = (event, state = drag, force = false) => {
    const value = track
      ? trackValue(event)
      : clamp(state.from + (vertical ? state.y - event.clientY : event.clientX - state.x) / distance * (max - min), min, max);
    if (force || value !== field.peek()) {
      field.set(value);
      if (continuous) action?.();
    }
  };
  const move = (event) => {
    if (!drag || event.pointerId !== drag.pointer) return;
    if (event.defaultPrevented) { reset(); return; }
    if (!drag.moving) {
      const primary = Math.abs(vertical ? event.clientY - drag.y : event.clientX - drag.x);
      const cross = Math.abs(vertical ? event.clientX - drag.x : event.clientY - drag.y);
      if (Math.max(primary, cross) <= 10) return;
      // Decide once. A cross-axis intent belongs to the surrounding scroll.
      if (primary <= cross) { reset(); return; }
      drag.moving = true;
      node.setPointerCapture(event.pointerId);
      active?.set(true);
    }
    event.preventDefault();
    update(event);
  };
  const end = (event) => {
    if (!drag || event.pointerId !== drag.pointer) return;
    const old = take();
    if (old.moving) finish(old, () => update(event, old), !continuous);
    else clear(old);
  };
  const cancel = (event) => {
    if (event.pointerId === drag?.pointer) reset();
  };
  node.addEventListener("pointerdown", (event) => {
    if (ending || event.button !== 0 || event.defaultPrevented) return;
    if (drag) { reset(); return; }
    if (track) {
      event.preventDefault();
      drag = { x: event.clientX, y: event.clientY, from: field.peek(), moving: true, pointer: event.pointerId };
      node.setPointerCapture?.(event.pointerId);
      document.addEventListener("pointermove", move, true);
      document.addEventListener("pointerup", end, true);
      document.addEventListener("pointercancel", cancel, true);
      active?.set(true);
      update(event, drag, true);
      return;
    }
    drag = { x: event.clientX, y: event.clientY, from: field.peek(), moving: false, pointer: event.pointerId };
    document.addEventListener("pointermove", move, true);
    document.addEventListener("pointerup", end, true);
    document.addEventListener("pointercancel", cancel, true);
  });
  node.addEventListener("lostpointercapture", (event) => {
    // Taking capture from a child emits a bubbling loss for that child;
    // only loss of our own capture cancels the accepted drag.
    if (event.target === node) cancel(event);
  });
  globalThis.addEventListener("blur", reset);
  const hidden = () => { if (document.hidden) reset(); };
  document.addEventListener("visibilitychange", hidden);
  onCleanup(() => {
    reset();
    globalThis.removeEventListener("blur", reset);
    document.removeEventListener("visibilitychange", hidden);
  });
  B.trackLayout(node, "column");
  B.mark(node, ctx, id);
  B.control(ctx, {
    target: () => B.target(ctx, id), role: "swipe", label,
    actions: {
      setNumber: (value) => {
        if (ending) return;
        const next = clamp(value, min, max);
        finish(take(), () => field.set(next), true);
      },
      value: () => B.num(field.peek()),
    },
  });
  p.append(node);
}

/// Standard browsers cannot control physical screen brightness. Do not
/// change the draft or simulate brightness by drawing over the content.
export function ScreenBrightness(p, ctx, { available }) {
  available.set(false);
}

// MARK: - Scrolling to items

/// A scroll view whose scrolling comes to rest with an item at the start
/// or center (`snap`), whose `position` field follows the item there and
/// scrolls to the item it is set to, giving it a nudge on arrival with
/// `arrival: "nudge"`. Items are the rows of the lists inside, each known
/// by its key. With `anchor`, the item of `position` stands that fraction
/// of the way along the view (item and view meet at the same fraction).
/// `browsing` is set while the person scrolls the view, until it rests.
/// `page` steps forward or backward by full viewports of laid-out items,
/// `crossWheel` maps vertical mouse wheel turns to horizontal scroll, and
/// `dragScroll` enables desktop left-button pointer dragging.
export function ScrollView(p, ctx, { axis, snap, position, arrival, nudgeMotion, hideIndicators, mouseIndicators, openAt, openCenter, anchor: share, browsing, page, crossWheel, dragScroll, restoreKey, scrollTo: readScrollTo, scrollKey: readScrollKey, clip }, children) {
  const horizontal = axis === "horizontal";
  const hasScrollTo = typeof readScrollTo === "function" && typeof readScrollKey === "function";
  const node = el("div", {
    class: `bern-scroll bern-scroll-${axis ?? "vertical"} bern-fill-width${horizontal ? "" : " bern-fill-height"}`,
  });
  if (hideIndicators) node.classList.add("bern-scroll-indicators-hidden");
  if (mouseIndicators) B.followPointer(node);
  B.applyScrollClip(node, clip);
  if (snap) node.classList.add("bern-snap", `bern-snap-${snap}`);
  children(node, ctx);
  p.append(node);
  const restored = restoreKey !== undefined ? B.restoreScroll(node, ctx, horizontal, restoreKey) : false;
  if (!restored) {
    if (openAt !== undefined) B.openScroll(node, horizontal, openAt);
    if (openCenter !== undefined) B.centerScroll(node, horizontal, openCenter);
  }
  const hand = browsing ? followHand(node, browsing) : null;
  let pendingTargetOffset = null;
  let pageTimer = 0;
  const clearPendingPage = () => {
    pendingTargetOffset = null;
    clearTimeout(pageTimer);
    pageTimer = 0;
  };
  let scrollToPending = null;
  let scrollToTimer = 0;
  const cancelScrollTo = () => {
    scrollToPending = null;
    clearTimeout(scrollToTimer);
    scrollToTimer = 0;
  };
  if (horizontal && crossWheel) {
    const onWheel = (event) => {
      if (event.ctrlKey || event.metaKey || event.shiftKey) return;
      if (event.deltaX !== 0 || event.deltaY === 0) return;
      const max = (node.scrollWidth ?? 0) - node.clientWidth;
      if (max <= 0) return;
      let delta = event.deltaY;
      if (event.deltaMode === 1) delta *= 40;
      else if (event.deltaMode === 2) delta *= node.clientWidth;
      clearPendingPage();
      cancelScrollTo();
      node.scrollLeft = Math.min(max, Math.max(0, (node.scrollLeft ?? 0) + delta));
      event.preventDefault();
    };
    node.addEventListener("wheel", onWheel, { passive: false });
    onCleanup(() => node.removeEventListener("wheel", onWheel));
  }
  if (dragScroll) {
    const dragEnabled = () => (typeof dragScroll === "function" ? Boolean(dragScroll()) : Boolean(dragScroll));
    let drag = null;
    let savedSnap = "";
    let savedSelect = "";
    let clickTimer = 0;
    let pendingClickGuard = null;
    const clearClickGuard = () => {
      if (pendingClickGuard) {
        document.removeEventListener("click", pendingClickGuard, true);
        pendingClickGuard = null;
      }
      clearTimeout(clickTimer);
      clickTimer = 0;
    };
    const detachDrag = () => {
      document.removeEventListener("pointermove", onMove, true);
      document.removeEventListener("pointerup", onUp, true);
      document.removeEventListener("pointercancel", onCancel, true);
    };
    const finishDrag = (installClickGuard) => {
      const old = drag;
      drag = null;
      detachDrag();
      if (!old?.dragging) return;
      node.style.scrollSnapType = savedSnap;
      node.style.userSelect = savedSelect;
      hand?.end();
      if (installClickGuard) {
        clearClickGuard();
        const suppressClick = (clickEvent) => {
          clickEvent.preventDefault();
          clickEvent.stopPropagation();
          clearClickGuard();
        };
        pendingClickGuard = suppressClick;
        document.addEventListener("click", suppressClick, { capture: true, once: true });
        clickTimer = setTimeout(clearClickGuard, 0);
      }
    };
    const onMove = (event) => {
      if (!drag || event.pointerId !== drag.pointer) return;
      if (event.defaultPrevented) { finishDrag(false); return; }
      const dx = event.clientX - drag.x;
      const dy = event.clientY - drag.y;
      const main = horizontal ? dx : dy;
      const cross = horizontal ? dy : dx;
      if (!drag.dragging) {
        if (Math.max(Math.abs(main), Math.abs(cross)) < 5) return;
        if (Math.abs(main) < Math.abs(cross)) { finishDrag(false); return; }
        drag.dragging = true;
        savedSnap = node.style.scrollSnapType ?? "";
        savedSelect = node.style.userSelect ?? "";
        node.style.scrollSnapType = "none";
        node.style.userSelect = "none";
        clearPendingPage();
        cancelScrollTo();
        hand?.start();
      }
      event.preventDefault();
      const max = horizontal
        ? Math.max(0, (node.scrollWidth ?? 0) - node.clientWidth)
        : Math.max(0, (node.scrollHeight ?? 0) - node.clientHeight);
      const next = Math.min(max, Math.max(0, drag.from - main));
      if (horizontal) node.scrollLeft = next;
      else node.scrollTop = next;
      hand?.move();
    };
    const onUp = (event) => {
      if (!drag || event.pointerId !== drag.pointer) return;
      finishDrag(true);
    };
    const onCancel = (event) => {
      if (event.pointerId === drag?.pointer) finishDrag(false);
    };
    const onBlur = () => finishDrag(false);
    const onHidden = () => { if (document.hidden) finishDrag(false); };
    const onScrollbar = (event) => {
      const rect = node.getBoundingClientRect();
      const x = event.clientX - rect.left;
      const y = event.clientY - rect.top;
      if (node.clientWidth > 0 && x >= (node.clientLeft ?? 0) + node.clientWidth) return true;
      if (node.clientHeight > 0 && y >= (node.clientTop ?? 0) + node.clientHeight) return true;
      return false;
    };
    const onDown = (event) => {
      if (!dragEnabled() || event.defaultPrevented) return;
      if (event.pointerType !== "mouse" || event.button !== 0) return;
      if (isEditableTarget(event.target) || onScrollbar(event)) return;
      const max = horizontal
        ? (node.scrollWidth ?? 0) - node.clientWidth
        : (node.scrollHeight ?? 0) - node.clientHeight;
      if (max <= 0) return;
      if (drag) finishDrag(false);
      drag = {
        x: event.clientX,
        y: event.clientY,
        from: horizontal ? (node.scrollLeft ?? 0) : (node.scrollTop ?? 0),
        dragging: false,
        pointer: event.pointerId,
      };
      document.addEventListener("pointermove", onMove, true);
      document.addEventListener("pointerup", onUp, true);
      document.addEventListener("pointercancel", onCancel, true);
    };
    node.addEventListener("pointerdown", onDown);
    globalThis.addEventListener("blur", onBlur);
    document.addEventListener("visibilitychange", onHidden);
    onCleanup(() => {
      finishDrag(false);
      clearClickGuard();
      node.removeEventListener("pointerdown", onDown);
      globalThis.removeEventListener("blur", onBlur);
      document.removeEventListener("visibilitychange", onHidden);
    });
  }
  if (!snap && !position && !page && !hasScrollTo) return;
  // A position binding follows the leading item unless center snapping
  // was explicitly requested. On-demand `scrollTo` centers by default.
  const anchor = snap ?? "start";
  const fraction = anchor === "center" ? 0.5 : share ?? 0;
  const scrollToFraction = anchor === "center" ? 0.5 : share ?? 0.5;
  /// Rows of this scroll view's lists, not of nested scroll views.
  const items = () => [...node.querySelectorAll("[data-bern-item]")]
    .filter((item) => item.closest(".bern-scroll") === node);
  const along = (rect) => (horizontal ? rect.left : rect.top);
  const extent = (rect) => (horizontal ? rect.width : rect.height);
  const current = () => (horizontal ? (node.scrollLeft ?? 0) : (node.scrollTop ?? 0));
  /// The scroll offset that puts `item` at the anchor.
  const offsetOf = (item, frac = fraction) => {
    const port = node.getBoundingClientRect();
    const rect = layoutRect(item);
    const start = along(rect) - along(port) + current();
    if (frac === 0) return start - (horizontal ? parseFloat(getComputedStyle(node).paddingLeft) : parseFloat(getComputedStyle(node).paddingTop));
    return start - (extent(port) - extent(rect)) * frac;
  };
  const clampOffset = (offset) => {
    const viewport = horizontal ? node.clientWidth : node.clientHeight;
    const scrollExtent = horizontal ? node.scrollWidth : node.scrollHeight;
    if (typeof scrollExtent === "number" && Number.isFinite(scrollExtent) && viewport > 0) {
      return Math.min(Math.max(0, scrollExtent - viewport), Math.max(0, offset));
    }
    return Math.max(0, offset);
  };
  const nearest = () => {
    let best = null;
    let distance = Infinity;
    for (const item of items()) {
      const gap = Math.abs(offsetOf(item) - current());
      if (gap < distance) {
        distance = gap;
        best = item;
      }
    }
    return best;
  };
  // Edge targets need enough content beyond them to reach their anchor.
  const margins = () => {
    if (!snap) return;
    const property = horizontal ? "paddingInline" : "paddingBlock";
    // Measure without the centering space from the last pass. In an
    // intrinsically sized flex child that space increases the viewport's
    // own size; feeding it back into this calculation grows it forever.
    node.style[property] = "0px";
    const viewport = horizontal ? node.clientWidth : node.clientHeight;
    const rows = items();
    const largest = Math.max(0, ...rows.map((item) => extent(layoutRect(item))));
    const last = rows.reduce((last, item) => !last || along(layoutRect(item)) > along(layoutRect(last)) ? item : last, null);
    const room = rows.length ? Math.max(0, (viewport - largest) / 2) : 0;
    const tail = last ? Math.max(0, viewport - extent(layoutRect(last))) : 0;
    node.style[property] = anchor === "center" ? `${room}px` : `0px ${tail}px`;
  };
  const resize = new ResizeObserver(margins);
  resize.observe(node);
  const tagged = new MutationObserver(() => {
    for (const item of items()) resize.observe(item);
    margins();
  });
  tagged.observe(node, { childList: true, subtree: true });
  for (const item of items()) resize.observe(item);
  onCleanup(() => {
    resize.disconnect();
    tagged.disconnect();
  });
  if (!position && !page && !hasScrollTo) return;
  let placed = false;
  let travelling = null;
  let travellingArrival = false;
  let telling = false;
  const scrollTo = (item, smooth) => {
    const offset = offsetOf(item);
    node.scrollTo({ [horizontal ? "left" : "top"]: offset, behavior: smooth && !reduced ? "smooth" : "instant" });
  };
  const tell = () => {
    if (!position) return;
    const item = nearest();
    if (!item || eq(item.bernKey, position.peek())) return;
    telling = true;
    try { position.set(item.bernKey); } finally { telling = false; }
  };
  const computePageTarget = (delta) => {
    if (!delta) return null;
    const viewport = horizontal ? node.clientWidth : node.clientHeight;
    if (viewport <= 0) return null;
    const port = node.getBoundingClientRect();
    const scrollPos = current();
    const entries = items().map((item) => {
      const rect = layoutRect(item);
      const start = along(rect) - along(port) + scrollPos;
      return { item, start, end: start + extent(rect) };
    }).sort((a, b) => a.start - b.start);
    const n = entries.length;
    if (n === 0) return null;
    const scrollExtent = horizontal ? node.scrollWidth : node.scrollHeight;
    const contentEnd = entries.reduce((end, entry) => Math.max(end, entry.end), 0);
    const maxOffset = Math.max(0, (scrollExtent !== undefined ? scrollExtent : contentEnd) - viewport);
    const eps = 2.0;
    let origin = Math.min(maxOffset, Math.max(0, pendingTargetOffset ?? scrollPos));
    let targetEntry = null;
    const steps = Math.abs(delta);
    if (delta > 0) {
      for (let step = 0; step < steps; step++) {
        let idx = -1;
        for (let i = 0; i < n; i++) {
          if (entries[i].end - origin > viewport + eps) { idx = i; break; }
        }
        if (idx === -1) break;
        const chosen = (entries[idx].start - origin <= eps && idx + 1 < n) ? idx + 1 : idx;
        const next = Math.min(maxOffset, Math.max(0, entries[chosen].start));
        targetEntry = entries[chosen];
        if (Math.abs(next - origin) <= 0.001) { origin = next; break; }
        origin = next;
      }
    } else {
      for (let step = 0; step < steps; step++) {
        let cur = n;
        for (let i = 0; i < n; i++) {
          if (entries[i].start - origin >= -eps) { cur = i; break; }
        }
        if (cur === 0) {
          if (origin > eps) {
            origin = 0;
            targetEntry = entries[0];
          }
          break;
        }
        const anchorRight = cur - 1;
        let k = anchorRight;
        for (let i = 0; i <= anchorRight; i++) {
          const leftEdge = i === 0 ? 0 : entries[i].start;
          if (entries[anchorRight].end - leftEdge <= viewport + eps) { k = i; break; }
        }
        const next = k === 0 ? 0 : Math.min(maxOffset, Math.max(0, entries[k].start));
        targetEntry = entries[k];
        if (Math.abs(next - origin) <= 0.001) { origin = next; break; }
        origin = next;
      }
    }
    if (!targetEntry) return null;
    return { offset: origin, item: targetEntry.item };
  };
  // The field follows the item at the anchor: while scrolling where nothing
  // snaps, and once scrolling rests otherwise.
  let resting = 0;
  const rest = () => {
    if (placed && !snap && !travelling && !scrollToPending) tell();
    if (scrollToPending && scrollToTimer) {
      clearTimeout(scrollToTimer);
      scrollToTimer = 0;
    }
    clearTimeout(resting);
    resting = setTimeout(() => {
      if (!placed && position) return;
      if (scrollToPending) {
        const arrived = scrollToPending;
        cancelScrollTo();
        clearPendingPage();
        if (arrival === "nudge") nudgeOnce(arrived, nudgeMotion);
        return;
      }
      const item = nearest();
      if (travelling) {
        // A scroll the field or page asked for has arrived.
        const arrived = travelling;
        const shouldNudge = travellingArrival;
        travelling = null;
        travellingArrival = false;
        clearPendingPage();
        if (shouldNudge && arrival === "nudge" && item === arrived) nudgeOnce(arrived, nudgeMotion);
        return;
      }
      clearPendingPage();
      tell();
    }, 140);
  };
  node.addEventListener("scroll", rest, { passive: true });
  onCleanup(() => {
    clearTimeout(resting);
    clearPendingPage();
    cancelScrollTo();
    node.removeEventListener("scroll", rest);
  });
  if (hasScrollTo) {
    let hasScrollKey = false;
    let lastScrollKey;
    const cancelOnUserScroll = () => cancelScrollTo();
    node.addEventListener("wheel", cancelOnUserScroll, { passive: true });
    node.addEventListener("touchstart", cancelOnUserScroll, { passive: true });
    node.addEventListener("pointerdown", cancelOnUserScroll, { passive: true });
    node.addEventListener("keydown", cancelOnUserScroll, { passive: true });
    onCleanup(() => {
      cancelScrollTo();
      node.removeEventListener("wheel", cancelOnUserScroll);
      node.removeEventListener("touchstart", cancelOnUserScroll);
      node.removeEventListener("pointerdown", cancelOnUserScroll);
      node.removeEventListener("keydown", cancelOnUserScroll);
    });
    effect(() => {
      const key = readScrollKey();
      if (!hasScrollKey) {
        hasScrollKey = true;
        lastScrollKey = key;
        return;
      }
      if (eq(key, lastScrollKey)) return;
      lastScrollKey = key;
      untrack(() => {
        const targetKey = readScrollTo();
        const item = items().find((one) => eq(one.bernKey, targetKey)) ?? B.revealLazy(node, targetKey);
        if (!item) return;
        clearPendingPage();
        cancelScrollTo();
        travelling = null;
        travellingArrival = false;
        const targetOffset = clampOffset(offsetOf(item, scrollToFraction));
        if (Math.abs(targetOffset - current()) < 1) {
          if (arrival === "nudge") nudgeOnce(item, nudgeMotion);
          return;
        }
        if (reduced) {
          node.scrollTo({
            [horizontal ? "left" : "top"]: targetOffset,
            behavior: "instant",
          });
          return;
        }
        scrollToPending = item;
        scrollToTimer = setTimeout(() => {
          scrollToTimer = 0;
          if (scrollToPending !== item) return;
          scrollToPending = null;
          if (arrival === "nudge") nudgeOnce(item, nudgeMotion);
        }, 450);
        node.scrollTo({
          [horizontal ? "left" : "top"]: targetOffset,
          behavior: "smooth",
        });
      });
    });
  }
  if (page) {
    let lastPage = Number(page.peek());
    const cancelPage = () => clearPendingPage();
    node.addEventListener("touchstart", cancelPage, { passive: true });
    node.addEventListener("wheel", cancelPage, { passive: true });
    onCleanup(() => {
      node.removeEventListener("touchstart", cancelPage);
      node.removeEventListener("wheel", cancelPage);
    });
    effect(() => {
      const nextPage = Number(page.get());
      untrack(() => {
        const delta = nextPage - lastPage;
        lastPage = nextPage;
        if (!delta) return;
        const result = computePageTarget(delta);
        if (!result) return;
        cancelScrollTo();
        pendingTargetOffset = result.offset;
        clearTimeout(pageTimer);
        pageTimer = setTimeout(() => { pendingTargetOffset = null; pageTimer = 0; }, 450);
        travelling = result.item;
        travellingArrival = false;
        node.scrollTo({
          [horizontal ? "left" : "top"]: result.offset,
          behavior: !reduced ? "smooth" : "instant",
        });
        if (position && result.item.bernKey !== undefined && !eq(result.item.bernKey, position.peek())) {
          telling = true;
          try { position.set(result.item.bernKey); } finally { telling = false; }
        }
      });
    });
  }
  if (!position) return;
  // Setting the field scrolls to its item.
  effect(() => {
    const key = position.get();
    untrack(() => {
      if (!placed || telling) return;
      // An item of a lazy grid not built yet is built near the view first.
      const item = items().find((one) => eq(one.bernKey, key)) ?? B.revealLazy(node, key);
      if (!item || item === nearest() && Math.abs(offsetOf(item) - current()) < 1) return;
      clearPendingPage();
      cancelScrollTo();
      travelling = item;
      travellingArrival = true;
      scrollTo(item, true);
    });
  });
  // The first display starts at the field's item, without a nudge.
  requestAnimationFrame(() => requestAnimationFrame(() => {
    margins();
    const item = items().find((one) => eq(one.bernKey, position.peek())) ?? B.revealLazy(node, position.peek());
    if (item) scrollTo(item, false);
    placed = true;
  }));
}

function isEditableTarget(target) {
  if (!target || target.nodeType !== 1) return false;
  if (typeof target.closest === "function" && target.closest("input, textarea, select, [contenteditable]:not([contenteditable='false'])")) {
    return true;
  }
  for (let cur = target; cur && cur.nodeType === 1; cur = cur.parentElement) {
    const tag = String(cur.tagName ?? "").toUpperCase();
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return true;
    if (cur.isContentEditable) return true;
    const editable = cur.getAttribute?.("contenteditable");
    if (editable !== null && editable !== undefined && editable !== "false") return true;
  }
  return false;
}

/// `browsing`: true from the person's own scrolling (wheel, touch, a drag
/// of the scroll bar, keys) until the view rests; scrolls the page makes
/// itself, such as setting `position`, leave it false.
function followHand(node, field) {
  let hand = 0;
  let pressed = false;
  let resting = 0;
  let dragged = false;
  const touched = () => { hand = performance.now(); };
  const options = { passive: true };
  node.addEventListener("wheel", touched, options);
  node.addEventListener("keydown", touched, options);
  // A tap that sets `position` is not a drag; a lifted drag flings on.
  node.addEventListener("touchstart", () => { pressed = true; dragged = false; }, options);
  node.addEventListener("touchmove", () => { dragged = true; touched(); }, options);
  node.addEventListener("touchend", () => { pressed = false; if (dragged) touched(); }, options);
  // The scroll bar belongs to the view itself, not to its content.
  node.addEventListener("pointerdown", (event) => { if (event.target === node) pressed = true; }, options);
  const up = () => { pressed = false; };
  globalThis.addEventListener("pointerup", up, options);
  node.addEventListener("scroll", () => {
    // Momentum after a flick keeps scrolling without input of its own.
    const byHand = pressed || performance.now() - hand < 400 || field.peek();
    if (!byHand) return;
    if (!field.peek()) field.set(true);
    hand = performance.now();
    clearTimeout(resting);
    resting = setTimeout(() => field.set(false), 200);
  }, options);
  onCleanup(() => {
    clearTimeout(resting);
    globalThis.removeEventListener("pointerup", up);
  });
  return {
    start() {
      pressed = true;
      touched();
      if (!field.peek()) field.set(true);
      clearTimeout(resting);
    },
    move() {
      touched();
      if (!field.peek()) field.set(true);
    },
    end() {
      pressed = false;
      touched();
      clearTimeout(resting);
      if (field.peek()) field.set(false);
    },
  };
}

function nudgeOnce(node, motion) {
  if (reduced) return;
  const layer = layers(node).layer("nudge");
  layer.sx.to(1.06, [0.12, 1], () => layer.sx.to(1, motion));
  layer.sy.to(1.06, [0.12, 1], () => layer.sy.to(1, motion));
}

// MARK: - Pictures

const loadedPictures = new Set();
const MAX_LOADED_PICTURES = 512;

function rememberLoadedPicture(url) {
  if (!url) return;
  if (loadedPictures.has(url)) loadedPictures.delete(url);
  loadedPictures.add(url);
  if (loadedPictures.size > MAX_LOADED_PICTURES) {
    const oldest = loadedPictures.values().next().value;
    if (oldest !== undefined) loadedPictures.delete(oldest);
  }
}

/// A picture from a declared resource or from a `MediaSource` the engine
/// gives (a file the user chose, or an http(s) URL); with one side given,
/// the other follows the picture. Where it is dark (the system's, the
/// application's or its part's appearance) it shows `darkSource` when
/// given. A picture larger than it shows is drawn down by the browser's
/// own image filter. When `placeholder` is given, it stays shown until the
/// first picture arrives (immediately if cached, otherwise with a 250ms
/// fade-in); subsequent non-empty source updates retain the previous frame
/// until the replacement finishes loading.
export function Image(p, ctx, { source, darkSource, url, label, width, height, fit, animate, corner, rendering, saturation, aspect, adaptive, covers }, placeholder) {
  const template = rendering === "template";
  const hasPlaceholder = typeof placeholder === "function";
  const intrinsicRatio = cell(aspect ?? 1);
  // What tells of a template's picture, which as a mask tells nothing.
  const probe = template ? new globalThis.Image() : null;
  if (probe && !aspect) {
    probe.onload = () => {
      if (probe.naturalHeight) intrinsicRatio.set(probe.naturalWidth / probe.naturalHeight);
    };
    onCleanup(() => { probe.onload = null; });
  }
  const imgAttrs = { class: "bern-image", alt: "", draggable: "false", decoding: "async" };
  if (!covers) imgAttrs.loading = "lazy";
  const node = template ? el("span", { class: "bern-image bern-image-template" })
    : el("img", imgAttrs);
  node.style.objectFit = fit ?? "contain";
  let wrap = null;
  let slot = null;
  if (hasPlaceholder) {
    wrap = el("div", { class: "bern-image-wrap" });
    wrap.style.position = "relative";
    slot = el("div", { class: "bern-image-placeholder", "aria-hidden": "true" });
    slot.style.position = "absolute";
    slot.style.inset = "0";
    slot.style.pointerEvents = "none";
    placeholder(slot, { ...ctx, inGroup: false });
    node.style.width = (width === undefined && height !== undefined && !aspect && !covers) ? "auto" : "100%";
    node.style.height = (height === undefined && !aspect && !covers) ? "auto" : "100%";
  }
  const box = wrap ?? node;
  const mask = (value) => {
    node.style.maskImage = value ? `url(${JSON.stringify(value)})` : "none";
    node.style.webkitMaskImage = node.style.maskImage;
  };
  let activeSource = null;
  let hasShown = false;
  const syncReady = (resolved, target = node) => Boolean(
    resolved && (loadedPictures.has(resolved) || (!hasShown && target.complete && target.naturalWidth > 0))
  );
  const showImmediate = (resolved) => {
    if (resolved) rememberLoadedPicture(resolved);
    hasShown = true;
    node.classList.remove("bern-image-loading");
    node.style.transition = "";
    node.style.opacity = "1";
    node.style.visibility = "";
    if (slot) slot.hidden = true;
  };
  const showPending = () => {
    node.classList.remove("bern-image-loading");
    node.style.transition = "";
    node.style.opacity = "0";
    node.style.visibility = "";
    if (slot) slot.hidden = false;
  };
  const revealLoaded = () => {
    if (activeSource) rememberLoadedPicture(activeSource);
    const wasShown = hasShown;
    hasShown = true;
    node.classList.remove("bern-image-loading");
    node.style.visibility = "";
    const isReduced = reduced || reduceQuery.matches || wasShown;
    node.style.transition = isReduced ? "" : "opacity 250ms ease-out";
    node.style.opacity = "1";
    if (slot) slot.hidden = true;
  };
  if (slot) showPending();
  let stopLoading = null;
  onCleanup(() => stopLoading?.());
  if (!template) {
    node.addEventListener("load", () => {
      if (!activeSource) return;
      rememberLoadedPicture(activeSource);
      if (slot) {
        revealLoaded();
      } else {
        hasShown = true;
        if (url) {
          node.classList.remove("bern-image-loading");
          node.style.visibility = "";
        }
      }
    });
    node.addEventListener("error", () => {
      hasShown = false;
      node.removeAttribute("src");
      if (slot) {
        showPending();
      } else if (url) {
        node.classList.remove("bern-image-loading");
        node.style.visibility = "hidden";
      }
    });
  }
  const setSource = (value) => {
    stopLoading?.();
    stopLoading = null;
    const resolved = value ? servedFile(value) : null;
    activeSource = resolved;
    const keepCurrent = hasShown && Boolean(value);
    if (template) {
      node.style.maskSize = fit === "cover" ? "cover" : fit === "fill" ? "100% 100%" : "contain";
      // A mask that failed stays failed until it is set again.
      if (value) {
        if (!keepCurrent) {
          mask(value);
          if (slot) {
            if (syncReady(resolved, probe)) showImmediate(resolved);
            else showPending();
          }
        } else if (loadedPictures.has(resolved)) {
          mask(resolved);
          showImmediate(resolved);
        }
        stopLoading = loadPicture(probe, value, (shown) => { probe.src = shown; }, {
          hadImage: keepCurrent,
          failed: () => { hasShown = false; mask(null); if (slot) showPending(); },
          loaded: (shown) => {
            mask(shown);
            if (shown) rememberLoadedPicture(shown);
            if (slot) revealLoaded();
            else hasShown = true;
          },
        });
        if (!keepCurrent && slot && syncReady(resolved, probe)) showImmediate(resolved);
      } else {
        hasShown = false;
        mask(null);
        if (slot) showPending();
      }
    } else if (value) {
      if (slot) {
        if (keepCurrent) {
          node.style.transition = "";
          stopLoading = loadPicture(node, value, (shown) => { node.src = shown; }, { hadImage: true });
          if (loadedPictures.has(resolved)) showImmediate(resolved);
        } else if (syncReady(resolved)) {
          stopLoading = loadPicture(node, value, (shown) => { node.src = shown; });
          showImmediate(resolved);
        } else {
          showPending();
          stopLoading = loadPicture(node, value, (shown) => { node.src = shown; });
          if (syncReady(resolved)) showImmediate(resolved);
        }
      } else {
        stopLoading = loadPicture(node, value, (shown) => { node.src = shown; }, { hadImage: keepCurrent });
      }
    } else {
      hasShown = false;
      node.removeAttribute("src");
      if (slot) showPending();
    }
  };
  if (source && darkSource) {
    // Its appearance is known once it is laid out in the page: the
    // picture for it then, and again when the appearance changes.
    const placed = cell(false);
    const observer = new ResizeObserver(() => placed.set(true));
    observer.observe(box);
    onCleanup(() => observer.disconnect());
    effect(() => {
      themeTick.get();
      if (placed.get()) setSource(resource(dark(box) ? darkSource : source));
    });
  } else if (source) setSource(resource(source));
  if (url) {
    // Retain the previously loaded picture while a new non-empty source loads
    // (stale-while-revalidate); only show the loading placeholder before the
    // first picture arrives or after an empty/failed source.
    effect(() => {
      const value = url();
      const resolved = value ? servedFile(value) : null;
      if (resolved && resolved === activeSource) {
        node.hidden = false;
        return;
      }
      const changing = !template && Boolean(resolved) && resolved !== (activeSource ?? node.getAttribute("src"));
      if (slot) {
        if (changing && !hasShown) node.removeAttribute("src");
        setSource(value);
        node.hidden = !value;
        return;
      }
      if (changing && !hasShown) {
        node.removeAttribute("src");
        if (!covers) {
          node.style.visibility = "";
          node.classList.add("bern-image-loading");
        } else {
          node.style.visibility = "hidden";
        }
      } else if (!value) {
        node.classList.remove("bern-image-loading");
        node.style.visibility = "";
      }
      setSource(value);
      if (!template && !hasShown && value && node.complete && node.naturalWidth) {
        hasShown = true;
        node.classList.remove("bern-image-loading");
        node.style.visibility = "";
      }
      node.hidden = !value;
    });
  }
  bindLength(box, "width", width, animate);
  bindLength(box, "height", height, animate);
  if (template && width === undefined && height !== undefined) {
    bindLength(box, "width", () => Number(typeof height === "function" ? height() : height) * intrinsicRatio.get(), animate);
  } else if (template && height === undefined && width !== undefined) {
    bindLength(box, "height", () => Number(typeof width === "function" ? width() : width) / intrinsicRatio.get(), animate);
  }
  bindLength(box, "borderRadius", corner, animate);
  if (saturation !== undefined) {
    bindNumber(saturation, animate, (value) => {
      const clamped = Math.max(0, Math.min(1, Number.isFinite(value) ? value : 1));
      node.bernSaturation = clamped < 0.999 ? `saturate(${clamped})` : "";
      writeFilter(node);
    });
  }
  if (aspect) box.style.aspectRatio = String(aspect);
  if (adaptive || (aspect && width === undefined)) {
    box.classList.add("bern-fill-width");
    box.style.width = "100%";
    if (height === undefined) box.style.height = "auto";
  }
  // Without a size it covers the room its container gives, asking for none.
  if (covers) box.classList.add("bern-image-cover");
  if (template) {
    node.setAttribute("role", "img");
    if (label) B.bindAttr(node, "aria-label", label);
    else node.setAttribute("aria-hidden", "true");
  } else if (label) B.bindAttr(node, "alt", label);
  if (wrap) {
    wrap.append(slot, node);
    p.append(ctx.inGroup ? el("div", { class: "bern-row bern-row-media" }, wrap) : wrap);
  } else {
    p.append(ctx.inGroup ? el("div", { class: "bern-row bern-row-media" }, node) : node);
  }
}

// MARK: - Theme chosen at run time

const PALETTE_ROLE = /^[A-Za-z0-9._-]+$/;
const PALETTE_COLOR = /^#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/;
const PALETTE_ALIASES = [
  ["hover.overlay", "fill.subtle"],
  ["pressed.overlay", "fill.strong"],
  ["accent", "selection.background"],
  ["on_accent", "selection.foreground"],
];

function paletteCss(raw, baseDark, followSystem) {
  if (typeof raw !== "string" || !raw.trim()) return "";
  let parsed;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return "";
  }
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return "";
  const light = new Map();
  const darkColors = new Map();
  for (const [role, pair] of Object.entries(parsed)) {
    if (!PALETTE_ROLE.test(role) || !pair || typeof pair !== "object") continue;
    const l = typeof pair.light === "string" ? pair.light.trim() : "";
    const d = typeof pair.dark === "string" ? pair.dark.trim() : "";
    if (PALETTE_COLOR.test(l)) light.set(role, l);
    if (PALETTE_COLOR.test(d)) darkColors.set(role, d);
  }
  for (const [source, alias] of PALETTE_ALIASES) {
    if (!light.has(alias) && light.has(source)) light.set(alias, light.get(source));
    if (!darkColors.has(alias) && darkColors.has(source)) darkColors.set(alias, darkColors.get(source));
  }
  const declarations = (map) => {
    let body = "";
    for (const [role, color] of map) {
      body += `  --bern-${role.replace(/[._]/g, "-")}: ${color};\n`;
    }
    return body;
  };
  const lightBody = declarations(light);
  const darkBody = declarations(darkColors);
  if (!lightBody && !darkBody) return "";
  const baseBody = baseDark ? darkBody : lightBody;
  let css = "";
  if (baseBody) {
    css += `:root:root:root:root {\n${baseBody}}\n`;
  }
  if (followSystem && darkBody) {
    css += `@media (prefers-color-scheme: dark) {\n:root:root:root:not([data-bern-appearance="light"]) {\n${darkBody}}\n}\n`;
  }
  if (lightBody) {
    css += `:root:root:root[data-bern-appearance="light"] {\n${lightBody}}\n`;
    css += `:root:root:root .bern-appearance-light {\n${lightBody}}\n`;
  }
  if (darkBody) {
    css += `:root:root:root[data-bern-appearance="dark"] {\n${darkBody}}\n`;
    css += `:root:root:root .bern-appearance-dark {\n${darkBody}}\n`;
  }
  return css;
}

const GENERIC_FONT_FAMILIES = new Set([
  "serif", "sans-serif", "monospace", "cursive", "fantasy",
  "system-ui", "ui-serif", "ui-sans-serif", "ui-monospace", "ui-rounded",
]);

function cssFontFamilyValue(value) {
  const trimmed = String(value ?? "").trim().replace(/[\r\n\0]/g, "");
  if (!trimmed) return "";
  const lower = trimmed.toLowerCase();
  const family = GENERIC_FONT_FAMILIES.has(lower)
    ? lower
    : `"${trimmed.replace(/\\/g, "\\\\").replace(/"/g, '\\"')}"`;
  return `${family}, var(--bern-font)`;
}

/// `WindowSet(accent:, appearance:, palette:, font_family:)`: the accent named
/// by `accent()`, the appearance (`light`, `dark`, or the system's), optional
/// runtime role overrides (`palette()` returning a JSON object of
/// `{ role: { light, dark } }`), and optional window-wide `fontFamily()`.
export function theme(accent, appearance, palette = null, fontFamily = null) {
  const root = document.documentElement;
  const darkMedia = palette ? matchMedia("(prefers-color-scheme: dark)") : null;
  const systemDark = palette ? cell(Boolean(darkMedia.matches)) : null;
  if (darkMedia && systemDark) {
    darkMedia.addEventListener("change", () => systemDark.set(Boolean(darkMedia.matches)));
  }
  const styleId = "bern-runtime-palette";
  let styleNode = null;
  let lastCss = "";
  effect(() => {
    const name = accent?.();
    if (name) root.dataset.bernAccent = name.toLowerCase();
    else delete root.dataset.bernAccent;
    const mode = appearance?.()?.toLowerCase();
    if (mode === "light" || mode === "dark") root.dataset.bernAppearance = mode;
    else delete root.dataset.bernAppearance;
    if (palette) {
      const raw = palette();
      const prefersDark = systemDark.get();
      const rootDark = !root.dataset.bernAppearance ? dark(root) : null;
      const baseDark = rootDark === true && !prefersDark;
      const followSystem = !(rootDark === false && prefersDark) && !baseDark;
      const css = paletteCss(raw, baseDark, followSystem);
      if (css !== lastCss) {
        lastCss = css;
        if (!css) {
          if (styleNode) styleNode.textContent = "";
        } else {
          if (!styleNode) {
            styleNode = document.getElementById(styleId);
            if (!styleNode) {
              styleNode = document.createElement("style");
              styleNode.setAttribute("id", styleId);
            }
            (document.head ?? document.documentElement).append(styleNode);
          } else if (!styleNode.isConnected) {
            (document.head ?? document.documentElement).append(styleNode);
          }
          styleNode.textContent = css;
        }
      }
    }
    if (fontFamily) {
      const value = cssFontFamilyValue(fontFamily());
      if (value) root.style.setProperty("--bern-font-family", value);
      else root.style.removeProperty("--bern-font-family");
    }
    untrack(() => themeTick.set(themeTick.peek() + 1));
  });
}

/// The page icons `WindowSet(icon:)` chooses: the links of a variant's
/// `<template id="bern-icon-NAME">` replace the page's icon links; a variant
/// without one (`Default`) brings back the page's own.
export function appIcon(choose, names) {
  const selector = 'link[rel~="icon"], link[rel="apple-touch-icon"]';
  const own = [...document.head.querySelectorAll(selector)].map((link) => link.cloneNode());
  effect(() => {
    const name = names[choose()];
    const chosen = name && document.getElementById(`bern-icon-${name}`);
    const links = chosen ? [...chosen.content.children] : own;
    for (const link of document.head.querySelectorAll(selector)) link.remove();
    document.head.append(...links.map((link) => link.cloneNode()));
  });
}

// MARK: - Shortcuts

/// Keyboard shortcuts of the controls on the page: `cmd` is ⌘ on Apple
/// systems and Control elsewhere. The latest control wins; a key without a
/// modifier does not fire while text is being edited.
const shortcuts = [];
/// Keydown events consumed by a `quiet` shortcut (or a bare modifier held for
/// an enabled modified `quiet` shortcut): `window.idle` treats them as no input.
const quietKeyEvents = new WeakSet();
/// Active `window.idle` watchers, woken directly when a non-quiet shortcut
/// stops keydown propagation at `document` capture before it reaches `win.element`.
const idleWatchers = new Set();
function wakeIdleForKey(event) {
  for (const watcher of idleWatchers) {
    if (watcher.element === event.target || watcher.element.contains?.(event.target)) {
      watcher.rest();
    }
  }
}
const apple = /Mac|iPhone|iPad/.test(navigator.platform);
const KEY_NAMES = {
  " ": "space", Escape: "escape", Enter: "return", Tab: "tab", Backspace: "delete", Delete: "delete",
  ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right", Home: "home", End: "end",
  PageUp: "pageup", PageDown: "pagedown",
};

function pressed(event) {
  const key = KEY_NAMES[event.key] ?? (event.code.startsWith("Key") ? event.code.slice(3).toLowerCase()
    : event.code.startsWith("Digit") ? event.code.slice(5) : event.key.toLowerCase());
  const parts = [];
  if (apple ? event.metaKey : event.ctrlKey) parts.push("cmd");
  if (apple && event.ctrlKey) parts.push("ctrl");
  if (event.altKey) parts.push("alt");
  if (event.shiftKey) parts.push("shift");
  parts.push(key);
  return parts.join("+");
}

function normalized(shortcut) {
  const parts = shortcut.toLowerCase().split("+").map((part) => part.trim());
  const key = parts.pop();
  if (!key) return "";
  const order = ["cmd", "ctrl", "alt", "shift"];
  const mods = order.filter((mod) => parts.includes(mod) || (mod === "cmd" && !apple && parts.includes("ctrl")));
  return [...new Set(mods), key].join("+");
}

/// The keys of a key press as Bern writes a shortcut, `cmd+shift+k`; the
/// key alone for a key `ShortcutInput` takes. Bare modifiers are no key.
export function pressedKeys(event) {
  if (["Shift", "Control", "Alt", "Meta"].includes(event.key)) return null;
  const keys = pressed(event);
  return /(^|\+)(unidentified|dead|process)$/.test(keys) ? null : keys;
}

let listening = false;
/// The `ShortcutInput` waiting for a key: no shortcut takes keys meanwhile.
let recordingInput = null;
/// Currently held `Shortcut(hold:)` entry, waiting for its threshold or
/// held active until keyup / window blur.
let activeHold = null;

function cancelHold() {
  if (!activeHold) return;
  const h = activeHold;
  activeHold = null;
  clearTimeout(h.timer);
  if (h.fired) h.entry.hold.set(false);
}

function keyName(event) {
  return KEY_NAMES[event.key] ?? (event.code?.startsWith?.("Key") ? event.code.slice(3).toLowerCase()
    : event.code?.startsWith?.("Digit") ? event.code.slice(5) : String(event.key ?? "").toLowerCase());
}

/// `spec` runs `run` while it is mounted; `active`, when given, says
/// whether it takes the key now. Of the shortcuts that take a key, the one
/// mounted last runs. A shortcut that follows state is a getter, read at
/// each key press; a text that is empty or no shortcut takes no key. With
/// `quiet`, its key is no input for `window.idle`. With `hold`, holding for
/// `holdAfter` seconds sets `hold` true until release instead of running `run`.
function isTextEditingTarget(target) {
  const el = target?.closest?.("input, textarea, [contenteditable]");
  if (!el) return false;
  if (el.tagName === "TEXTAREA") return true;
  if (el.isContentEditable || (el.hasAttribute("contenteditable") && el.getAttribute("contenteditable") !== "false")) return true;
  if (el.tagName === "INPUT") {
    const type = (el.getAttribute("type") || "text").toLowerCase();
    return !["range", "checkbox", "radio", "button", "submit", "reset", "color", "file", "image", "hidden"].includes(type);
  }
  return false;
}

export function shortcut(spec, run, active, quiet = false, hold = null, holdAfter = 0.3) {
  const fixed = typeof spec === "function" ? null : normalized(spec);
  const keys = fixed === null ? () => normalized(String(untrack(spec) ?? "")) : () => fixed;
  const pageActive = B.currentPageActive?.() ?? null;
  const effectiveActive = pageActive
    ? () => pageActive.peek() && (!active || active())
    : active;
  const entry = { keys, run, active: effectiveActive, quiet: Boolean(quiet), hold, holdAfter: Number(holdAfter ?? 0.3) };
  shortcuts.push(entry);
  if (pageActive) {
    effect(() => {
      if (!pageActive.get() && activeHold?.entry === entry) cancelHold();
    });
  }
  onCleanup(() => {
    if (activeHold?.entry === entry) cancelHold();
    const at = shortcuts.indexOf(entry);
    if (at >= 0) shortcuts.splice(at, 1);
  });
  if (listening) return;
  listening = true;
  document.addEventListener("keydown", (event) => {
    if (event.isComposing || event.keyCode === 229 || recordingInput) return;
    if (["Shift", "Control", "Alt", "Meta"].includes(event.key)) {
      const mod = event.key === "Shift" ? "shift"
        : event.key === "Alt" ? "alt"
        : event.key === "Control" ? (apple ? "ctrl" : "cmd")
        : (apple ? "cmd" : null);
      if (mod && shortcuts.some((one) => {
        if (!one.quiet || (one.active && !one.active())) return false;
        const parts = one.keys().split("+");
        return parts.length > 1 && parts.slice(0, -1).includes(mod);
      })) {
        quietKeyEvents.add(event);
      }
      return;
    }
    // Let the focused menu, menu bar, search suggestions/palette, combobox dropdown,
    // modal/alert dialog, or native popover handle Escape before an app's window-level
    // shortcut can act on it.
    if (
      event.key === "Escape" &&
      (document.querySelector('[popover="auto"]:popover-open') ||
        document.querySelector(".bern-search-results:popover-open, .bern-combobox-list:not([hidden]), .bern-menubar-panel, dialog[open], .bern-window-dialog, .bern-alert"))
    ) return;
    // While a dropdown menu, menu bar panel, or modal/alert dialog is open, let it own keyboard input.
    if (document.querySelector(".bern-menubar-panel, .bern-menu-popover:not([hidden]), dialog.bern-modal[open], .bern-window-dialog, .bern-alert")) return;
    const keys = pressed(event);
    if (activeHold && activeHold.key === keys) {
      if (activeHold.entry.quiet) quietKeyEvents.add(event);
      else wakeIdleForKey(event);
      event.preventDefault();
      event.stopPropagation?.();
      return;
    }
    const found = [...shortcuts].reverse().find((one) => one.keys() === keys && (!one.active || one.active()));
    if (!found) return;
    const editing = isTextEditingTarget(event.target);
    const standardTextEdit = /^(cmd|ctrl)\+[xcva]$/.test(keys);
    if (editing && keys !== "escape" && (!/^(cmd|ctrl|alt)\+/.test(keys) || standardTextEdit)) return;
    if (found.quiet) quietKeyEvents.add(event);
    else wakeIdleForKey(event);
    event.preventDefault();
    event.stopPropagation?.();
    if (found.hold) {
      if (event.repeat) return;
      cancelHold();
      const state = { entry: found, key: keys, baseKey: keys.split("+").pop(), fired: false, timer: 0 };
      state.timer = setTimeout(() => {
        if (activeHold !== state) return;
        state.fired = true;
        found.hold.set(true);
      }, Math.max(0, found.holdAfter) * 1000);
      activeHold = state;
      return;
    }
    found.run?.();
  }, true);
  document.addEventListener("keyup", (event) => {
    if (!activeHold) return;
    const released = keyName(event);
    const modReleased = ["Shift", "Control", "Alt", "Meta"].includes(event.key) && activeHold.key.includes("+");
    if (released !== activeHold.baseKey && !modReleased) return;
    const h = activeHold;
    activeHold = null;
    clearTimeout(h.timer);
    if (h.entry.quiet) quietKeyEvents.add(event);
    if (h.fired) h.entry.hold.set(false);
    else h.entry.run?.();
  }, true);
  globalThis.addEventListener?.("blur", cancelHold);
  document.addEventListener?.("visibilitychange", () => { if (document.hidden) cancelHold(); });
}

B.hooks.shortcut = shortcut;

/// `Shortcut`: `key` runs `action` while it is mounted and enabled, without
/// a control on the page.
export function KeyShortcut(p, ctx, { key, enabled, quiet, hold, holdAfter }, action) {
  if (!action && !hold) return;
  const active = enabled === undefined ? undefined
    : () => Boolean(typeof enabled === "function" ? untrack(enabled) : enabled);
  shortcut(key, action ? () => untrack(action) : null, active, Boolean(quiet), hold ?? null, holdAfter ?? 0.3);
}

/// `ShortcutInput`: a button showing the shortcut as this computer writes
/// it; pressed, it takes the next key with its modifiers. Escape leaves the
/// shortcut as it was, Delete or Backspace alone clears it, and a press
/// elsewhere stops waiting. While it waits, keys reach no other shortcut.
export function ShortcutInput(p, ctx, { id, label, field, prompt, empty, enabled, labelHidden }) {
  const node = el("button", { class: "bern-button bern-button-standard bern-shortcut-input", type: "button" });
  const recording = B.cell(false);
  const isEnabled = enabled ?? (() => true);
  B.bindText(node, () => {
    if (recording.get()) return prompt ? prompt() : B.tr("bern.shortcut.prompt");
    const text = B.shortcutText(field.get() ?? "");
    return text || (empty ? empty() : B.tr("bern.shortcut.none"));
  });
  effect(() => {
    node.disabled = !isEnabled();
    if (node.disabled) recording.set(false);
  });
  effect(() => {
    const now = recording.get();
    node.setAttribute("aria-pressed", now ? "true" : "false");
    if (now) recordingInput = node;
    else if (recordingInput === node) recordingInput = null;
  });
  onCleanup(() => { if (recordingInput === node) recordingInput = null; });
  const take = (event) => {
    if (!recording.peek() || event.isComposing) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (event.key === "Escape") {
      recording.set(false);
      return;
    }
    const keys = pressedKeys(event);
    if (!keys) return;
    recording.set(false);
    field.set(keys === "delete" ? "" : keys);
  };
  const outside = (event) => {
    if (recording.peek() && event.target !== node) recording.set(false);
  };
  document.addEventListener("keydown", take, true);
  document.addEventListener("pointerdown", outside, true);
  onCleanup(() => {
    document.removeEventListener("keydown", take, true);
    document.removeEventListener("pointerdown", outside, true);
  });
  node.addEventListener("click", () => recording.set(!recording.peek()));
  B.mark(node, ctx, id);
  B.control(ctx, {
    target: () => B.target(ctx, id), role: "shortcut_input", label, enabled: isEnabled,
    actions: {
      edit: (text) => {
        const keys = normalized(String(text ?? ""));
        field.set(keys);
      },
      value: () => field.peek() ?? "",
    },
  });
  if (labelHidden) {
    B.bindAttr(node, "aria-label", label);
    p.append(node);
  } else p.append(B.labelled(node, label, false));
}

/// Focus the control at `target`, as `ui.focus` does: search fields only.
export function focusTarget(ctx, id) {
  const entry = B.controlEntries().find((one) => one.target() === B.target(ctx, id));
  entry?.actions.focus?.();
}

// MARK: - Rails

/// A strip along `axis` that places each child at a fraction of its length
/// (`at`) or between two (`from`, `to`). Across a horizontal rail the
/// children share one row, so the rail is as thick as the thickest; a
/// vertical rail takes the height it is given. The rail takes no clicks;
/// its children do.
export function Rail(p, ctx, { axis, anchor, overhang }, children) {
  const vertical = axis === "vertical";
  const node = el("div", { class: `bern-rail bern-rail-${vertical ? "vertical" : "horizontal"} bern-fill-width` });
  if (vertical) node.classList.add("bern-fill-height");
  // The scale runs this far past both ends (the stylesheet's calc).
  bindNumber(overhang, null, (value) => node.style.setProperty("--bern-rail-overhang", `${value}px`));
  children(node, { ...ctx, rail: { vertical, anchor: anchor ?? "center" } });
  p.append(node);
}

const ANCHOR_SHIFT = { start: "0%", center: "-50%", end: "-100%" };

/// Places the element `build` makes on the rail it stands in. Fractions
/// outside 0…1 stop at the ends; with `motion` the element springs to a
/// new place.
export function Place(p, ctx, { at, from, to, motion }, build) {
  const fragment = document.createDocumentFragment();
  build(fragment, ctx);
  const rail = ctx.rail ?? { vertical: false, anchor: "center" };
  const clampFraction = (value) => Math.min(1, Math.max(0, Number(value) || 0));
  for (const node of fragment.children) {
    node.classList.add("bern-rail-item");
    if (at !== undefined) {
      const shift = ANCHOR_SHIFT[rail.anchor] ?? "-50%";
      node.style.translate = rail.vertical ? `0 ${shift}` : `${shift} 0`;
      bindNumber(at, motion, (value) => {
        node.style.setProperty("--bern-rail-at", String(clampFraction(value)));
      });
    } else {
      node.classList.add("bern-rail-span");
      const ends = { from: 0, to: 0 };
      const write = () => {
        const a = clampFraction(ends.from);
        const b = clampFraction(ends.to);
        node.style.setProperty("--bern-rail-at", String(Math.min(a, b)));
        node.style.setProperty("--bern-rail-span", String(Math.abs(b - a)));
      };
      bindNumber(from, motion, (value) => {
        ends.from = value;
        write();
      });
      bindNumber(to, motion, (value) => {
        ends.to = value;
        write();
      });
    }
  }
  p.append(fragment);
}

// MARK: - Popover buttons

/// Syncs opt-in glass, scoped light/dark appearance, and ancestor tint from
/// `trigger`'s subtree onto a top-level popover mounted on `document.body`.
function syncPopoverHost(panel, trigger, { windowTheme = false } = {}) {
  panel.classList.toggle("bern-glass", Boolean(trigger.closest?.(".bern-glass")));
  if (!windowTheme) {
    const scoped = trigger.closest?.(".bern-appearance-dark, .bern-appearance-light");
    panel.classList.toggle("bern-appearance-dark", Boolean(scoped?.classList.contains("bern-appearance-dark")));
    panel.classList.toggle("bern-appearance-light", Boolean(scoped?.classList.contains("bern-appearance-light")));
  }
  const tinted = trigger.closest?.("[data-bern-tint]");
  for (const prop of [
    "--bern-accent",
    "--bern-focus-indicator",
    "--bern-selection-background",
    "--bern-on-accent",
    "--bern-selection-foreground",
  ]) {
    const value = tinted?.style?.getPropertyValue?.(prop) || tinted?.style?.[prop];
    if (value) panel.style.setProperty(prop, value);
    else panel.style.removeProperty?.(prop);
  }
}

/// Mounts a popover panel inside its enclosing `[popover]` ancestor when
/// nested so the HTML Popover API preserves the parent popover, or directly on
/// `document.body` at the top level so clipping and container-query ancestors
/// never disable Safari's `backdrop-filter`.
function mountPopoverPanel(panel, fallbackParent, trigger) {
  const ancestor = trigger?.closest?.("[popover]");
  if (ancestor?.append) ancestor.append(panel);
  else if (document.body?.append) document.body.append(panel);
  else fallbackParent.append(panel);
}

function openPopoverPanel(panel, trigger) {
  try {
    panel.showPopover({ source: trigger });
  } catch {
    panel.showPopover();
  }
}

/// A button that shows its children in a popover, such as a volume slider.
/// The children mount while the popover shows. `presented`, when given,
/// follows the popover and opens or closes it; external entries open it
/// with `activate`.
export function PopoverButton(p, ctx, { id, label, icon: glyph, prominence, fontSize, shape, height, placement, presented, windowTheme = false, style }, content) {
  const panelId = `bern-popover-${Math.random().toString(36).slice(2)}`;
  const iconOnly = Boolean(glyph);
  const iconKind = prominence === "prominent" ? " bern-icon-button-prominent" : prominence === "plain" ? " bern-icon-button-plain" : "";
  const trigger = el("button", {
    class: iconOnly ? `bern-icon-button${iconKind} bern-popover-button` : `bern-button bern-button-${prominence ?? "standard"} bern-popover-button`,
    type: "button", "aria-haspopup": "dialog", "aria-expanded": "false", popovertarget: panelId,
  }, glyph ? B.icon(glyph, fontSize ?? 16) : null);
  if (glyph && fontSize != null) Object.assign(trigger.firstElementChild.style, { width: `${fontSize}px`, height: `${fontSize}px` });
  if (!iconOnly) {
    const text = el("span");
    B.bindText(text, label);
    trigger.append(text);
    if (shape === "capsule") trigger.classList.add("bern-control-capsule");
    else if (height != null) bindLength(trigger, "height", height);
  } else {
    if (height != null) {
      bindNumber(height, null, (v) => {
        const px = `${Math.max(0, v)}px`;
        Object.assign(trigger.style, { width: px, height: px, minWidth: px, padding: "0" });
      });
    }
    if (shape === "capsule") trigger.style.borderRadius = "50%";
  }
  B.bindAttr(trigger, "aria-label", label);
  B.bindAttr(trigger, "title", label);
  const panel = el("div", { class: "bern-popover-panel", id: panelId, popover: "auto", role: "dialog" });
  const body = el("div", { class: "bern-popover-body" });
  panel.append(body);
  B.bindAttr(panel, "aria-label", label);
  if (windowTheme) effect(() => {
    themeTick.get();
    const night = dark(document.documentElement);
    panel.classList.toggle("bern-appearance-dark", night);
    panel.classList.toggle("bern-appearance-light", !night);
  });
  if (style?.base.background) panel.style.background = cssColor(style.base.background);
  if (style?.base.foreground) panel.style.color = cssColor(style.base.foreground);
  B.dismissPopoverOnOutsidePress(panel, trigger);
  let owner = null;
  let open = false;
  let changing = false;
  let disposed = false;
  let pending = null;
  const follow = () => {
    if (changing || disposed || pending || !presented) return;
    const want = presented.peek();
    // beforetoggle runs before the browser updates :popover-open.
    if (want && !open && panel.isConnected) openPopoverPanel(panel, trigger);
    else if (!want && open) panel.hidePopover();
  };
  const clear = () => {
    owner?.dispose();
    owner = null;
    body.replaceChildren();
  };
  panel.addEventListener("beforetoggle", (event) => {
    if (disposed) return;
    const showing = event.newState === "open";
    open = showing;
    changing = true;
    try {
      trigger.setAttribute("aria-expanded", showing ? "true" : "false");
      if (showing) {
        syncPopoverHost(panel, trigger, { windowTheme });
        // Native toggle events can be coalesced across a close and reopen.
        // Mount once and release synchronously, not in the deferred toggle.
        if (!owner) {
          owner = new B.Scope(null);
          untrack(() => B.within(owner, () => content(body, { ...ctx, nestedTabs: true })));
        }
        B.placePopover(panel, trigger, placement);
        panel.style.minWidth = `${Math.max(240, trigger.getBoundingClientRect().width)}px`;
      } else {
        clear();
      }
      // Publish before another player update can reopen the stale binding.
      // While beforetoggle runs, :popover-open still describes the old state.
      untrack(() => {
        if (!presented || (!pending && presented.peek() === showing)) return;
        if (presented.commit) {
          // WebUI commands complete asynchronously. Player frames received
          // before that acknowledgement still contain the old open state.
          // A close must also supersede an outstanding open, and vice versa.
          const request = {};
          pending = request;
          presented.commit(showing, () => {
            if (disposed || pending !== request) return;
            pending = null;
            queueMicrotask(follow);
          });
        } else presented.set(showing);
      });
    } finally {
      changing = false;
    }
  });
  if (presented) {
    effect(() => {
      presented.get();
      untrack(follow);
    });
    // Presented from the start: open once the button is on the page.
    queueMicrotask(follow);
  }
  onCleanup(() => {
    disposed = true;
    if (panel.matches(":popover-open")) panel.hidePopover();
    clear();
    panel.remove();
  });
  const node = el("div", { class: "bern-popover-wrap" }, trigger);
  B.mark(trigger, ctx, id);
  B.control(ctx, {
    target: () => B.target(ctx, id), role: "popover_button", label,
    actions: {
      activate: () => openPopoverPanel(panel, trigger),
      value: () => (panel.matches(":popover-open") ? "open" : "closed"),
    },
  });
  p.append(node);
  mountPopoverPanel(panel, node, trigger);
}

/// Runs the `activate` of the control at `id`, as `ui.activate` does.
export function activateTarget(ctx, id) {
  const entry = B.controlEntries().find((one) => one.target() === B.target(ctx, id));
  entry?.actions.activate?.();
}

export function bindPosition(node, property, value, motion) {
  bindNumber(value, motion, (v) => { node.style[property] = `${v}px`; });
}

/// A `Positioned` layer: its place and size in the scene, each on the
/// layer's motion. With `bleed`, each side that reaches the edge of the
/// scene continues past it, to the edge of the room the `ScaleBox` has
/// around the scene, so the layer meets the window's edges whatever the
/// window's shape. The sides follow the place the layer is going to, on
/// the same motion; a change of the window's shape moves them at once.
export function bindLayer(node, _ctx, { x, y, width, height, bleed }, motion) {
  node.classList.add("bern-sized-width", "bern-sized-height");
  const at = { x: 0, y: 0, width: 0, height: 0 };
  const out = { left: 0, right: 0, top: 0, bottom: 0 };
  const write = () => {
    node.style.left = `${at.x - out.left}px`;
    node.style.top = `${at.y - out.top}px`;
    node.style.width = `${Math.max(0, at.width + out.left + out.right)}px`;
    node.style.height = `${Math.max(0, at.height + out.top + out.bottom)}px`;
  };
  for (const [key, value] of [["x", x], ["y", y], ["width", width], ["height", height]]) {
    bindNumber(value, motion, (v) => { at[key] = v; write(); });
  }
  const room = node.bernScene;
  if (bleed === undefined || bleed === null || bleed === false || !room) return;
  const springs = Object.fromEntries(Object.keys(out).map((side) =>
    [side, new Spring(0, (v) => { out[side] = Math.max(0, v); write(); })]));
  const read = (value) => Number(typeof value === "function" ? value() : value) || 0;
  let last = null;
  effect(() => {
    const scene = room.get();
    const on = !!(typeof bleed === "function" ? bleed() : bleed);
    const left = read(x), top = read(y), w = read(width), h = read(height);
    // Half a point of slack: a layer laid out to the edge reaches it.
    const target = {
      left: on && left <= 0.5 ? scene.x : 0,
      right: on && left + w >= scene.width - 0.5 ? scene.x : 0,
      top: on && top <= 0.5 ? scene.y : 0,
      bottom: on && top + h >= scene.height - 0.5 ? scene.y : 0,
    };
    const jump = last === null || last.x !== scene.x || last.y !== scene.y;
    last = scene;
    untrack(() => {
      for (const side of Object.keys(target)) {
        if (jump) springs[side].set(target[side]);
        else springs[side].to(target[side], motion);
      }
    });
  });
}
