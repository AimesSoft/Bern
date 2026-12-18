// Added only when the application declares `Svg` or `WebPage`.
// `Svg` renders precompiled `BSVG` scenes through the pure-Rust `bern-svg`
// player in `app.wasm` onto a `<canvas>` — no `<iframe>` or DOM subdocument.
export function Svg(p, ctx, { source, label, width, height, fit = "contain", playing, speed, restart, interactive = true }) {
  const canvas = el("canvas", { class: "bern-svg" });
  canvas.style.display = "block";
  canvas.style.flexShrink = "0";
  if (label) {
    canvas.setAttribute("role", "img");
    B.bindAttr(canvas, "aria-label", label);
  } else {
    canvas.setAttribute("aria-hidden", "true");
  }
  bindLength(canvas, "width", width);
  bindLength(canvas, "height", height);
  const ctx2d = canvas.getContext("2d");

  let player = 0, visible = true, disposed = false, raf = 0, active = true, suspended = false;
  let cssW = 0, cssH = 0, cachedImage = null, cachedW = 0, cachedH = 0;
  const pageActive = B.currentPageActive?.() ?? null;
  const fitCode = fit === "cover" ? 1 : (fit === "fill" ? 2 : 0);
  const read = (value, fallback) => typeof value === "function" ? value() : value ?? fallback;
  let cfgPlaying = true, cfgSpeed = 1, cfgRestart = 0;

  function isActivePage() {
    return !suspended && (!pageActive || pageActive.peek());
  }

  function stopLoop() {
    if (raf) {
      cancelAnimationFrame(raf);
      raf = 0;
    }
  }

  function measureSize(rect) {
    if (rect && rect.width > 0 && rect.height > 0) {
      cssW = rect.width;
      cssH = rect.height;
      return;
    }
    const measured = canvas.getBoundingClientRect();
    cssW = Math.max(1, measured.width || parseFloat(canvas.style.width) || 1);
    cssH = Math.max(1, measured.height || parseFloat(canvas.style.height) || 1);
  }

  function configureNow(runNow) {
    if (disposed || !player) return;
    const isDark = dark(canvas);
    const textRgba = isDark ? 0xFFFFFFFF : 0x000000FF;
    B.svgConfigure(player, runNow, cfgSpeed, cfgRestart, fitCode, interactive, isDark, reduceMotion(), textRgba);
  }

  function renderFrame(nowMs) {
    if (disposed || !player || !ctx2d || !isActivePage()) return;
    if (cssW <= 0 || cssH <= 0) measureSize(null);
    const dpr = Math.max(1, window.devicePixelRatio || 1);
    const wPx = Math.max(1, Math.round(cssW * dpr));
    const hPx = Math.max(1, Math.round(cssH * dpr));
    if (canvas.width !== wPx || canvas.height !== hPx) {
      canvas.width = wPx;
      canvas.height = hPx;
    }
    configureNow(cfgPlaying && visible && !document.hidden && isActivePage());
    const { status, pixels } = B.svgRender(player, nowMs * 0.001, wPx, hPx);
    if ((status & 1) !== 0 && pixels) {
      if (!cachedImage || cachedW !== wPx || cachedH !== hPx) {
        cachedImage = new ImageData(new Uint8ClampedArray(wPx * hPx * 4), wPx, hPx);
        cachedW = wPx;
        cachedH = hPx;
      }
      cachedImage.data.set(pixels);
      ctx2d.putImageData(cachedImage, 0, 0);
    }
    active = (status & 2) !== 0;
    syncLoop();
  }

  function tick(nowMs) {
    raf = 0;
    renderFrame(nowMs);
  }

  function syncLoop() {
    const want = !disposed && player && active && cfgPlaying && visible && !document.hidden && isActivePage();
    if (want && !raf) raf = requestAnimationFrame(tick);
    else if (!want && raf) stopLoop();
  }

  canvas.setAttribute?.("data-bern-suspend", "1");
  canvas._bernSetSuspended = (nextSuspended) => {
    suspended = Boolean(nextSuspended);
    if (suspended) {
      configureNow(false);
      stopLoop();
      cachedImage = null;
      cachedW = 0;
      cachedH = 0;
    } else if (visible && !document.hidden) {
      renderFrame(performance.now());
    }
  };

  const io = new IntersectionObserver(entries => {
    visible = entries[0]?.isIntersecting ?? true;
    if (visible && isActivePage()) renderFrame(performance.now());
    else { configureNow(false); syncLoop(); }
  });
  io.observe(canvas);

  const ro = new ResizeObserver((entries) => {
    const box = entries?.[0]?.contentRect;
    measureSize(box && box.width > 0 && box.height > 0 ? box : null);
    renderFrame(performance.now());
  });
  ro.observe(canvas);

  const onVis = () => {
    if (!document.hidden && isActivePage()) renderFrame(performance.now());
    else { configureNow(false); syncLoop(); }
  };
  document.addEventListener("visibilitychange", onVis);

  const untrim = B.registerMemoryTrim?.(() => {
    if (!visible || document.hidden || !isActivePage()) {
      cachedImage = null;
      cachedW = 0;
      cachedH = 0;
    }
  });

  if (interactive) {
    const norm = (ev) => {
      const r = canvas.getBoundingClientRect();
      return [
        r.width > 0 ? (ev.clientX - r.left) / r.width : 0.5,
        r.height > 0 ? (ev.clientY - r.top) / r.height : 0.5,
      ];
    };
    const sendPtr = (kind, ev) => {
      if (!player) return;
      const [nx, ny] = ev ? norm(ev) : [0, 0];
      const st = B.svgPointer(player, kind, nx, ny);
      if ((st & 2) !== 0) active = true;
      if ((st & 1) !== 0 || (st & 2) !== 0) renderFrame(performance.now());
    };
    canvas.addEventListener("click", ev => sendPtr(0, ev));
    canvas.addEventListener("dblclick", ev => { ev.preventDefault(); sendPtr(1, ev); });
    canvas.addEventListener("pointermove", ev => sendPtr(2, ev));
    canvas.addEventListener("pointerleave", () => sendPtr(3, null));
    canvas.addEventListener("pointerdown", ev => sendPtr(4, ev));
    canvas.addEventListener("pointerup", ev => sendPtr(5, ev));
  }

  effect(() => {
    themeTick.get();
    const pageShown = !pageActive || pageActive.get();
    cfgPlaying = Boolean(read(playing, true));
    const sp = Number(read(speed, 1));
    cfgSpeed = Number.isFinite(sp) && sp > 0 ? sp : 1;
    const rs = Number(read(restart, 0));
    cfgRestart = Number.isFinite(rs) ? rs : 0;
    if (player) {
      if (pageShown && !suspended) renderFrame(performance.now());
      else { configureNow(false); stopLoop(); }
    }
  });

  const abort = new AbortController();
  if (B.svgCached(source)) {
    player = B.svgOpen(source, null);
    renderFrame(performance.now());
  } else {
    fetch(resource(source), { signal: abort.signal })
      .then(response => {
        if (!response.ok) throw new Error(`SVG ${source}: ${response.status}`);
        return response.arrayBuffer();
      })
      .then(buf => {
        if (disposed) return;
        player = B.svgOpen(source, new Uint8Array(buf));
        renderFrame(performance.now());
      })
      .catch(error => { if (error.name !== "AbortError") console.error(error); });
  }

  onCleanup(() => {
    disposed = true;
    stopLoop();
    abort.abort();
    io.disconnect();
    ro.disconnect();
    untrim?.();
    delete canvas._bernSetSuspended;
    cachedImage = null;
    cachedW = 0;
    cachedH = 0;
    document.removeEventListener("visibilitychange", onVis);
    if (player) {
      B.svgFree(player);
      player = 0;
    }
  });

  p.append(canvas);
}

// `WebPage`: another site's page in a frame. Its cookies are that site's own:
// a page cannot set them for it.
export function WebPage(p, ctx, { url, label }) {
  const frame = el("iframe", { referrerpolicy: "no-referrer" });
  frame.style.border = "0";
  frame.style.width = "100%";
  frame.style.height = "100%";
  frame.style.flex = "1";
  if (url) B.bindAttr(frame, "src", url);
  if (label) B.bindAttr(frame, "title", label);
  p.append(frame);
}
