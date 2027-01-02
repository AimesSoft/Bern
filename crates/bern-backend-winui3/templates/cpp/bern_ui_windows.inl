// Bern runtime for Windows, XAML part 7 of 7: native windows, their drafts,
// the close protocol, presentation facts, session commands of external
// entries, development snapshots and the application's lifetime. Window
// facts and commands go through Win32 in both front ends; WinUI 3 windows
// are xaml::Window with Mica and a XAML title bar, system XAML windows are
// Win32 windows hosting an island. Generated build input; do not edit.

using B::AutoLength;
using B::Column;
using B::Header;
using B::Star;

/// A failure raised inside the runtime, with a session catalog error code.
struct Fault {
    std::string code;
    std::string message;
};

/// Outcome of a close request or decision, as the session catalog's
/// `CloseResult` describes it.
struct CloseResult {
    static constexpr uint32_t Closed = 0, Rejected = 1, ConfirmationRequired = 2;
    uint32_t outcome = Closed;
    std::string window;
    std::optional<std::string> confirmation;
    uint64_t draftRevision = 0;
    std::vector<uint32_t> decisions;
    std::optional<std::string> message;
    std::optional<std::string> reason;

    Value ToValue() const {
        auto text = [](std::optional<std::string> const& value) { return value ? Value::Some(Value::Text(*value)) : Value::None(); };
        Values choices;
        for (auto decision : decisions) choices.push_back(Value::Enum(decision));
        return Value::Record({Value::Enum(outcome), Value::Text(window), text(confirmation), Value::Int(static_cast<int64_t>(draftRevision)),
            Value::List(std::move(choices)), text(message), text(reason)});
    }
};

inline Cell<Value>& Win::CellOf(Field field) {
    auto found = cells.find(field.session);
    if (found != cells.end() && field.field < static_cast<int>(found->second.size())) return found->second[field.field];
    if (attachedHost) return attachedHost->CellOf(field);
    static Cell<Value> none;
    return none;
}

/// Write a draft field: the session runtime first, then the cell.
inline bool Win::Write(Field field, Value const& written) {
    auto const& session = app->catalog.sessions[field.session];
    auto const& type = session.fields[field.field].second;
    // Literals of actions such as `draft.size.set(12)` may be integers.
    Value value = written;
    if (type.kind == BType::Kind::Float && value.kind == Value::Kind::Int) value = Value::Float(static_cast<double>(value.i));
    else if (type.kind == BType::Kind::Int && value.kind == Value::Kind::Float) value = Value::Int(static_cast<int64_t>(std::llround(value.f)));
    auto bytes = Codec::ToBytes(value, type, app->catalog.types);
    auto reply = Host::Take(bern_session_set(Host::handle, static_cast<uint32_t>(kind), generation, static_cast<uint32_t>(field.session),
        static_cast<uint32_t>(field.field), bytes.data(), bytes.size()));
    Reader reader(reply);
    if (auto failure = Host::Status(reply, reader)) {
        bern::Report(failure->code + ": " + failure->message);
        return false;
    }
    // Invalidate the decision, but keep an in-flight save attached until
    // its callback, even if this edit makes the draft look clean again.
    if (!(CellOf(field).Peek() == value)) ++closeRevision;
    Reactive::Batch([&] { CellOf(field).Set(value); });
    Snapshot::Schedule();
    return true;
}

/// Show a failed command to the user.
inline void Win::Fail(Failure const& failure) {
    if (!failures) return;
#if BERN_WINUI
    auto info = failures.as<controls::InfoBar>();
    info.Title(bern::Text::Tr("bern.alert.failed"));
    info.Message(Wide(failure.message));
    info.IsOpen(true);
#else
    failureText.Text(bern::Text::Tr("bern.alert.failed") + L": " + Wide(failure.message));
    failures.Visibility(xaml::Visibility::Visible);
#endif
    auto shown = ++failuresShown;
    auto bar = failures;
    auto counter = &failuresShown;
    auto alive = std::weak_ptr<bool>(life);
    Host::After(std::chrono::seconds(6), [shown, bar, counter, alive] {
        if (alive.expired() || shown != *counter) return;
#if BERN_WINUI
        bar.as<controls::InfoBar>().IsOpen(false);
#else
        bar.Visibility(xaml::Visibility::Collapsed);
#endif
    });
}

inline double Win::Scale() const {
    auto dpi = hwnd ? GetDpiForWindow(hwnd) : 0;
    return (dpi == 0 ? 96 : dpi) / 96.0;
}

inline Facts Win::CurrentFacts() {
    if (owner) {
        // A dialog window over its owner: where its dialog shows, and only
        // activate and close.
        Facts facts;
        facts.actions = (1u << 0) | (1u << 1);
        // A retained draft is addressable, but has no visible surface
        // until its own ContentDialog reports Opened (including retries).
        facts.visibility = !sheetOpened || retrySheet || !windowShown.Peek() ? 2 : 0;
        facts.focused = facts.visibility == 0 && owner->focused;
        RECT rect{};
        GetWindowRect(owner->hwnd, &rect);
        auto scale = Scale();
        facts.x = rect.left / scale;
        facts.y = rect.top / scale;
        if (root) {
            facts.width = root.ActualWidth();
            facts.height = root.ActualHeight();
            try {
                if (owner->root) {
                    auto at = root.TransformToVisual(owner->root).TransformPoint({0, 0});
                    facts.x += at.X;
                    facts.y += at.Y;
                }
            } catch (winrt::hresult_error const&) {
            }
        }
        return facts;
    }
    LONG_PTR style = GetWindowLongPtrW(hwnd, GWL_STYLE);
    uint8_t visibility = !IsWindowVisible(hwnd) ? 2 : IsIconic(hwnd) ? 1 : 0;
    // The FFI reserves size 2 and Restore for fullscreen. A borderless
    // presenter need not be zoomed and has no ordinary sizing commands.
    uint8_t size = fullscreen.Peek() ? 2 : IsZoomed(hwnd) ? 1 : 0;
    if (!size && visibility == 1 && maximizeOnFullscreenRestore) size = 1;
    auto scale = Scale();
    RECT rect{};
    GetWindowRect(hwnd, &rect);
    uint32_t actions = (1u << 0) | (1u << 1); // activate, close
    bool resizable = (style & WS_THICKFRAME) != 0;
    if (visibility == 0 && (style & WS_MINIMIZEBOX)) actions |= 1u << 2;
    if (visibility == 1 || size != 0) actions |= 1u << 3;
    if (resizable && size == 0 && visibility == 0 && (style & WS_MAXIMIZEBOX)) actions |= 1u << 4;
    if (size == 0 && visibility == 0) actions |= 1u << 5;
    if (resizable && size == 0 && visibility == 0) actions |= 1u << 6;
    std::array<double, 4> frame{rect.left / scale, rect.top / scale, (rect.right - rect.left) / scale, (rect.bottom - rect.top) / scale};
    // A minimized window is parked off screen; its frame is the one it comes
    // back to.
    if (visibility == 1 && lastFrame) frame = *lastFrame;
    else if (visibility == 0) lastFrame = frame;
    return Facts{visibility, size, frame[0], frame[1], frame[2], frame[3], focused, actions};
}

namespace WindowManager {
#if BERN_WINUI
inline void RestoreTitleBar(Win& win);
#endif
inline std::shared_ptr<Win> Find(Win const* win);

// Both presenter changes and deferred placement may dispatch synchronous
// WM_SIZE or WM_ACTIVATE callbacks. Only report the final presentation.
struct FullscreenChange {
    Win& target;
    bool previous;
    explicit FullscreenChange(Win& win) : target(win), previous(win.changingFullscreen) {
        target.changingFullscreen = true;
    }
    ~FullscreenChange() { target.changingFullscreen = previous; }
};

// Neither SW_SHOWNOACTIVATE nor SW_SHOWMINNOACTIVE can request a maximized
// restore. Do it only when the host is active. A failed placement keeps the
// saved bounds for the next report, including across a second toggle.
inline void RestoreFullscreenPlacement(std::shared_ptr<Win> const& win) {
    HWND hwnd = win->hwnd;
    if (!win->maximizeOnFullscreenRestore || !hwnd || !IsWindowVisible(hwnd)
        || IsIconic(hwnd) || GetForegroundWindow() != hwnd) return;
    auto const generation = win->generation;
    FullscreenChange guard(*win);
    auto current = [&] {
        return !win->closed && !win->hiddenReusable && win->generation == generation && win->hwnd == hwnd;
    };
    if (!IsZoomed(hwnd)) ShowWindow(hwnd, SW_MAXIMIZE);
    if (!current() || !IsZoomed(hwnd) || !IsWindowVisible(hwnd) || IsIconic(hwnd) || GetForegroundWindow() != hwnd) return;
#if BERN_WINUI
    if (win->hasFullscreenNormalRect) {
        WINDOWPLACEMENT wp{sizeof(wp)};
        if (!GetWindowPlacement(hwnd, &wp)) return;
        wp.rcNormalPosition = win->fullscreenNormalRect;
        wp.showCmd = SW_SHOWMAXIMIZED;
        if (GetForegroundWindow() != hwnd || !SetWindowPlacement(hwnd, &wp) || !current()) return;
        win->hasFullscreenNormalRect = false;
    }
#endif
    win->maximizeOnFullscreenRestore = false;
}
}

namespace StatusArea {
inline bool IsStatusPanelKind(std::string_view kind);
inline void NotePanelDeactivateDismissed();
}

/// Report the current facts to the session runtime, then finish the
/// presentation commands they satisfy.
inline void Win::Report() {
    if (closed || hiddenReusable || !Host::handle || !hwnd || attachedHost || changingFullscreen) return;
#if BERN_WINUI
    if (presenterDirty) {
        presenterDirty = false;
        bool full = !owner && window
            && window.AppWindow().Presenter().Kind() == winrt::Microsoft::UI::Windowing::AppWindowPresenterKind::FullScreen;
        fullscreen.Set(full);
        if (closed || hiddenReusable) return;
        // A hidden window still attaching its title bar has not left fullscreen.
        if (!initialChromePending && !full && !owner && !attachedHost && window && !window.ExtendsContentIntoTitleBar()) {
            WindowManager::RestoreTitleBar(*this);
        }
    }
#endif
    if (maximizeOnFullscreenRestore && !fullscreen.Peek()) {
        auto live = WindowManager::Find(this);
        if (!live) return;
        auto const before = generation;
        WindowManager::RestoreFullscreenPlacement(live);
        if (closed || hiddenReusable || before != generation || !hwnd) return;
    }
    bool zoomed = IsZoomed(hwnd) != 0;
    if (maximized.Peek() != zoomed) maximized.Set(zoomed);
    auto facts = CurrentFacts();
    bern_window_facts(Host::handle, static_cast<uint32_t>(kind), generation, command ? 0 : 1, facts.visibility, facts.size, facts.x, facts.y,
        facts.width, facts.height, facts.focused ? 1 : 0, facts.actions);
    // Moving or deactivating the owner need not resize its dialog. Refresh
    // that instance's frame and focus even when no SizeChanged event fires.
    if (auto child = modalHost->presentedSheet.lock(); child && child->owner == this
        && !child->closed && child->sheet && child->sheetOpened && child->windowShown.Peek()) {
        child->ScheduleReport();
    }
    decltype(waits) done;
    std::erase_if(waits, [&](auto& wait) {
        if (!wait.satisfied(facts)) return false;
        done.push_back(std::move(wait));
        return true;
    });
    if (waits.empty()) command = false;
    for (auto& wait : done) wait.complete(std::nullopt);
}

inline void Win::ScheduleReport() {
    if (reportQueued) return;
    reportQueued = true;
    auto alive = std::weak_ptr<bool>(life);
    Host::Post([this, alive] {
        if (alive.expired()) return;
        reportQueued = false;
        Report();
    });
}

/// Perform a presentation change and finish once the facts show it, or with
/// `ui_timeout` after five seconds.
inline void Win::Perform(std::function<void()> change, std::function<bool(Facts const&)> satisfied, std::function<void(std::optional<Failure> const&)> complete) {
    auto alive = std::weak_ptr<bool>(life);
    auto const instance = generation;
    auto const id = ++nextPresentation;
    command = true;
    waits.push_back({std::move(satisfied), std::move(complete), id});
    change();
    if (alive.expired() || closed || hiddenReusable || generation != instance) return;
    ScheduleReport();
    // An earlier timer cannot expire a later command. The same Win may
    // also have been parked and opened for an entirely new session.
    Host::After(std::chrono::seconds(5), [this, alive, instance, id] {
        if (alive.expired() || closed || hiddenReusable || generation != instance) return;
        auto matches = [id](auto const& wait) { return wait.id == id; };
        if (std::none_of(waits.begin(), waits.end(), matches)) return;
        Report();
        if (alive.expired() || closed || hiddenReusable || generation != instance) return;
        auto it = std::find_if(waits.begin(), waits.end(), matches);
        if (it == waits.end()) return;
        auto timeout = std::move(it->complete);
        waits.erase(it);
        command = !waits.empty();
        timeout(Failure{"ui_timeout", "the window system did not report the change in time; the outcome is unknown"});
    });
}

namespace WindowManager {

inline std::vector<std::shared_ptr<Win>> all;
/// Reusable non-primary auxiliary windows hidden on close so reopening is
/// instant (`< 2 ms`) without WinUI 3 HWND/XAML teardown leaks. Destroyed
/// completely when the primary window closes or the application exits.
inline std::vector<std::shared_ptr<Win>> hiddenReusable;
inline bool quitting = false;

inline std::shared_ptr<Win> Find(Win const* win) {
    for (auto const& candidate : all)
        if (candidate.get() == win) return candidate;
    return nullptr;
}

inline std::shared_ptr<Win> Named(std::string const& id) {
    for (auto const& win : all)
        if (win->id == id) return win;
    throw Fault{"target_not_found", "no open window `" + id + "`"};
}

inline int FindKind(std::string const& kindId) {
    auto const& windows = app->windows;
    for (size_t i = 0; i < windows.size(); ++i)
        if (windows[i].id == kindId) return static_cast<int>(i);
    return -1;
}

inline std::shared_ptr<Win> FindKeyed(int kind, std::string const& key) {
    for (auto const& existing : all)
        if (existing->kind == kind && existing->key == key) return existing;
    return nullptr;
}

inline std::shared_ptr<Win> NamedOrKeyed(std::string const& target, std::string const& key) {
    if (int kind = FindKind(target); kind >= 0) {
        auto const& def = app->windows[kind];
        std::string const effectiveKey = def.multi ? key : std::string();
        if (auto found = FindKeyed(kind, effectiveKey)) return found;
    }
    for (auto const& win : all)
        if (win->id == target) return win;
    throw Fault{"target_not_found", "no open window `" + target + "`" + (key.empty() ? std::string() : " (key `" + key + "`)")};
}

inline HWND PrimaryHwnd(Win const* exclude = nullptr) {
    for (auto const& candidate : all) {
        if (candidate && candidate.get() != exclude && !candidate->closed && !candidate->owner
            && candidate->hwnd && candidate->Def().id == app->catalog.primary) {
            return candidate->hwnd;
        }
    }
    return nullptr;
}

inline void SyncUtilityOwner(Win& win) {
    if (win.closed || win.owner || win.attachedHost || !win.hwnd) return;
    auto const& def = win.Def();
    if (!def.utility || !def.overlay.empty()) return;
    if (win.alwaysOnTopActive) {
        if (GetWindowLongPtrW(win.hwnd, GWLP_HWNDPARENT) != 0) {
            SetWindowLongPtrW(win.hwnd, GWLP_HWNDPARENT, 0);
        }
    } else if (HWND primaryHwnd = PrimaryHwnd(&win)) {
        SetWindowLongPtrW(win.hwnd, GWLP_HWNDPARENT, reinterpret_cast<LONG_PTR>(primaryHwnd));
    }
}

inline std::shared_ptr<Win> Default() {
    HWND fg = GetForegroundWindow();
    for (auto const& win : all)
        if (win->hwnd && win->hwnd == fg) return win;
    for (auto const& win : all)
        if (win->hwnd && !win->owner) return win;
    for (auto const& win : all)
        if (win->hwnd) return win;
    throw Fault{"target_not_found", "no open window"};
}

inline std::string Base64Encode(uint8_t const* data, size_t len) {
    static char const kTable[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    std::string out;
    out.reserve(((len + 2) / 3) * 4);
    for (size_t i = 0; i < len; i += 3) {
        uint32_t v = static_cast<uint32_t>(data[i]) << 16;
        if (i + 1 < len) v |= static_cast<uint32_t>(data[i + 1]) << 8;
        if (i + 2 < len) v |= static_cast<uint32_t>(data[i + 2]);
        out.push_back(kTable[(v >> 18) & 0x3F]);
        out.push_back(kTable[(v >> 12) & 0x3F]);
        out.push_back(i + 1 < len ? kTable[(v >> 6) & 0x3F] : '=');
        out.push_back(i + 2 < len ? kTable[v & 0x3F] : '=');
    }
    return out;
}

inline void ScreenshotAsync(Win const& win, std::function<void(Value const&)> ok, std::function<void(std::string const&, std::string const&)> fail) {
    HWND hwnd = win.hwnd;
    if (!hwnd) {
        fail("capture_failed", "`" + win.id + "` has no native window handle");
        return;
    }
    RECT rect{};
    if (!GetWindowRect(hwnd, &rect)) {
        fail("capture_failed", "GetWindowRect failed for `" + win.id + "`");
        return;
    }
    int w = rect.right - rect.left;
    int h = rect.bottom - rect.top;
    if (w <= 0 || h <= 0) {
        fail("capture_failed", "`" + win.id + "` has empty bounds");
        return;
    }

    HDC memDC = CreateCompatibleDC(nullptr);
    if (!memDC) {
        fail("capture_failed", "CreateCompatibleDC failed");
        return;
    }
    BITMAPINFO bmi{};
    bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    void* bits = nullptr;
    HBITMAP bmp = CreateDIBSection(memDC, &bmi, DIB_RGB_COLORS, &bits, nullptr, 0);
    if (!bmp || !bits) {
        if (bmp) DeleteObject(bmp);
        DeleteDC(memDC);
        fail("capture_failed", "CreateDIBSection failed");
        return;
    }
    HGDIOBJ old = SelectObject(memDC, bmp);
    BOOL okPrint = PrintWindow(hwnd, memDC, 2 /* PW_RENDERFULLCONTENT */);
    SelectObject(memDC, old);
    DeleteDC(memDC);
    if (!okPrint) {
        DeleteObject(bmp);
        fail("capture_failed", "PrintWindow failed for `" + win.id + "`");
        return;
    }
    size_t byteCount = static_cast<size_t>(w) * static_cast<size_t>(h) * 4;
    auto pixels = std::make_shared<std::vector<uint8_t>>(byteCount);
    std::memcpy(pixels->data(), bits, byteCount);
    DeleteObject(bmp);

    std::string winId = win.id;
    double scale = win.Scale();
    // Encode PNG & Base64 off the UI thread so window screenshots never stall UI rendering.
    std::thread([pixels = std::move(pixels), w, h, winId = std::move(winId), scale, ok = std::move(ok), fail = std::move(fail)]() mutable {
        HRESULT initHr = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
        bool uninit = SUCCEEDED(initHr);
        std::string errMsg;
        std::string b64;
        {
            winrt::com_ptr<IWICImagingFactory> factory;
            HRESULT hr = CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(factory.put()));
            winrt::com_ptr<IStream> stream;
            if (SUCCEEDED(hr)) hr = CreateStreamOnHGlobal(nullptr, TRUE, stream.put());
            winrt::com_ptr<IWICBitmapEncoder> encoder;
            if (SUCCEEDED(hr)) hr = factory->CreateEncoder(GUID_ContainerFormatPng, nullptr, encoder.put());
            if (SUCCEEDED(hr)) hr = encoder->Initialize(stream.get(), WICBitmapEncoderNoCache);
            winrt::com_ptr<IWICBitmapFrameEncode> frame;
            if (SUCCEEDED(hr)) hr = encoder->CreateNewFrame(frame.put(), nullptr);
            if (SUCCEEDED(hr)) hr = frame->Initialize(nullptr);
            if (SUCCEEDED(hr)) hr = frame->SetSize(static_cast<UINT>(w), static_cast<UINT>(h));
            WICPixelFormatGUID fmt = GUID_WICPixelFormat32bppBGRA;
            if (SUCCEEDED(hr)) hr = frame->SetPixelFormat(&fmt);
            if (SUCCEEDED(hr)) {
                UINT stride = static_cast<UINT>(w) * 4;
                hr = frame->WritePixels(static_cast<UINT>(h), stride, stride * static_cast<UINT>(h), pixels->data());
            }
            if (SUCCEEDED(hr)) hr = frame->Commit();
            if (SUCCEEDED(hr)) hr = encoder->Commit();
            if (FAILED(hr)) {
                errMsg = "WIC PNG encoding failed";
            } else {
                HGLOBAL hMem = nullptr;
                if (FAILED(GetHGlobalFromStream(stream.get(), &hMem)) || !hMem) {
                    errMsg = "cannot read encoded PNG stream";
                } else {
                    STATSTG stat{};
                    size_t pngLen = SUCCEEDED(stream->Stat(&stat, STATFLAG_NONAME)) ? static_cast<size_t>(stat.cbSize.QuadPart) : GlobalSize(hMem);
                    void* locked = GlobalLock(hMem);
                    if (!locked || pngLen == 0) {
                        if (locked) GlobalUnlock(hMem);
                        errMsg = "encoded PNG buffer was empty";
                    } else {
                        b64 = Base64Encode(static_cast<uint8_t const*>(locked), pngLen);
                        GlobalUnlock(hMem);
                    }
                }
            }
        }
        if (uninit) CoUninitialize();
        if (!errMsg.empty()) {
            Host::Post([fail = std::move(fail), errMsg = std::move(errMsg)] { fail("capture_failed", errMsg); });
        } else {
            Value rec = Value::Record({
                Value::Text(std::move(winId)),
                Value::Int(static_cast<int64_t>(w)),
                Value::Int(static_cast<int64_t>(h)),
                Value::Float(scale),
                Value::Text("image/png"),
                Value::None(),
                Value::Some(Value::Text(std::move(b64))),
            });
            Host::Post([ok = std::move(ok), rec = std::move(rec)] { ok(rec); });
        }
    }).detach();
}

inline std::shared_ptr<Win> OfHwnd(HWND hwnd) {
    for (auto const& win : all) {
        if (win->hwnd == hwnd) return win;
        for (auto const& child : win->attachedChildren)
            if (child && child->hwnd == hwnd) return child;
    }
    for (auto const& win : hiddenReusable) {
        if (win->hwnd == hwnd) return win;
    }
    return nullptr;
}

inline constexpr UINT_PTR kHoverLeaveTimerId = 0x4248;
inline constexpr UINT_PTR kHoverPollTimerId = 0x4249;

inline bool IsBorderless(Win const& win) {
    return win.Def().borderless || win.attachedHost != nullptr;
}

inline bool IsWindowDark(Win const& win) {
    if (win.appearanceMode == "dark") return true;
    if (win.appearanceMode == "light") return false;
    if (win.root && win.root.IsLoaded()) return B::IsDark(win.root);
    if (win.attachedHost && win.attachedHost->root) return IsWindowDark(*win.attachedHost);
    return win.root && B::IsDark(win.root);
}

inline void ApplyBorderlessCorners(HWND hwnd) {
    if (!hwnd) return;
    // DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUNDSMALL = 3 (Windows 11; ignored on Windows 10).
    DWORD pref = 3;
    DwmSetWindowAttribute(hwnd, 33, &pref, sizeof(pref));
}

inline void SyncDarkWindowIcons(Win& win);

inline void UpdateFrameTheme(Win& win) {
    if (!win.hwnd || !win.root) return;
    bool darkBool = IsWindowDark(win);
    if (!win.lastFrameThemeDark || *win.lastFrameThemeDark != darkBool) {
        win.lastFrameThemeDark = darkBool;
        BOOL dark = darkBool ? TRUE : FALSE;
        // DWMWA_USE_IMMERSIVE_DARK_MODE: 20 from Windows 10 20H1, 19 before.
        if (FAILED(DwmSetWindowAttribute(win.hwnd, 20, &dark, sizeof dark))) DwmSetWindowAttribute(win.hwnd, 19, &dark, sizeof dark);
    }
    SyncDarkWindowIcons(win);
}

#if !BERN_WINUI
/// Windows 10 Acrylic/BlurBehind via `user32!SetWindowCompositionAttribute`,
/// plus XAML Islands background transparency (`IXamlSourceTransparency`) and
/// a hidden anchor window that keeps the thread's shared `CoreWindow` alive
/// across closing the primary window (e.g. switching to a floating window).
namespace Win10Backdrop {
enum AccentState : DWORD {
    ACCENT_DISABLED = 0,
    ACCENT_ENABLE_GRADIENT = 1,
    ACCENT_ENABLE_TRANSPARENTGRADIENT = 2,
    ACCENT_ENABLE_BLURBEHIND = 3,
    ACCENT_ENABLE_ACRYLICBLURBEHIND = 4,
};
struct AccentPolicy {
    AccentState accentState;
    DWORD accentFlags;
    DWORD gradientColor; // ABGR: 0xAABBGGRR
    DWORD animationId;
};
struct WindowCompositionAttribData {
    DWORD attrib;
    PVOID pvData;
    SIZE_T cbData;
};
inline constexpr DWORD kWcaAccentPolicy = 19;
inline constexpr DWORD kDarkTint = 0x8C18181Au;
inline constexpr DWORD kLightTint = 0x9CE8E8E8u;
using SetWindowCompositionAttributeFn = BOOL(WINAPI*)(HWND, WindowCompositionAttribData*);

struct __declspec(uuid("06636c29-5a17-458d-8ea2-2422d997a922")) IXamlSourceTransparency : ::IInspectable {
    virtual HRESULT STDMETHODCALLTYPE get_IsBackgroundTransparent(boolean* value) = 0;
    virtual HRESULT STDMETHODCALLTYPE put_IsBackgroundTransparent(boolean value) = 0;
};

inline HWND anchorHwnd = nullptr;
inline xaml::Hosting::DesktopWindowXamlSource anchorSource{nullptr};

inline void EnableXamlTransparency() {
    auto current = xaml::Window::Current();
    if (!current) return;
    winrt::com_ptr<IXamlSourceTransparency> transparency;
    auto unknown = current.as<::IUnknown>();
    if (SUCCEEDED(unknown->QueryInterface(__uuidof(IXamlSourceTransparency), transparency.put_void())) && transparency) {
        transparency->put_IsBackgroundTransparent(TRUE);
    }
}

inline void EnsureIslandAnchor() {
    if (anchorHwnd && anchorSource) return;
    static bool registered = false;
    auto instance = GetModuleHandleW(nullptr);
    if (!registered) {
        registered = true;
        WNDCLASSEXW cls{sizeof(cls)};
        cls.lpfnWndProc = DefWindowProcW;
        cls.hInstance = instance;
        cls.lpszClassName = L"BernIslandAnchor";
        RegisterClassExW(&cls);
    }
    if (!anchorHwnd) {
        anchorHwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, L"BernIslandAnchor", L"", WS_POPUP,
            0, 0, 0, 0, nullptr, nullptr, instance, nullptr);
    }
    if (anchorHwnd && !anchorSource) {
        try {
            xaml::Hosting::DesktopWindowXamlSource source;
            auto native = source.as<IDesktopWindowXamlSourceNative>();
            winrt::check_hresult(native->AttachToWindow(anchorHwnd));
            anchorSource = source;
        } catch (winrt::hresult_error const&) {
        }
    }
    EnableXamlTransparency();
}

inline void RescueCoreWindow(HWND closingHwnd) {
    if (!closingHwnd || !anchorHwnd || closingHwnd == anchorHwnd) return;
    while (HWND core = FindWindowExW(closingHwnd, nullptr, L"Windows.UI.Core.CoreWindow", nullptr)) {
        SetParent(core, anchorHwnd);
    }
}

inline void ReleaseIslandAnchor() {
    if (anchorSource) {
        try {
            anchorSource.Content(nullptr);
            anchorSource.Close();
        } catch (winrt::hresult_error const&) {
        }
        anchorSource = nullptr;
    }
    if (anchorHwnd && IsWindow(anchorHwnd)) {
        DestroyWindow(anchorHwnd);
    }
    anchorHwnd = nullptr;
}

inline SetWindowCompositionAttributeFn Resolve() {
    static SetWindowCompositionAttributeFn fn = []() -> SetWindowCompositionAttributeFn {
        HMODULE user32 = GetModuleHandleW(L"user32.dll");
        if (!user32) user32 = LoadLibraryExW(L"user32.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
        return user32 ? reinterpret_cast<SetWindowCompositionAttributeFn>(GetProcAddress(user32, "SetWindowCompositionAttribute")) : nullptr;
    }();
    return fn;
}

inline void SetAccent(HWND hwnd, AccentState state, DWORD abgr) {
    if (!hwnd) return;
    auto fn = Resolve();
    if (!fn) return;
    AccentPolicy policy{};
    policy.accentState = state;
    policy.accentFlags = (state == ACCENT_ENABLE_ACRYLICBLURBEHIND || state == ACCENT_ENABLE_BLURBEHIND) ? 2u : 0u;
    policy.gradientColor = abgr;
    policy.animationId = 0;
    WindowCompositionAttribData data{kWcaAccentPolicy, &policy, sizeof(policy)};
    fn(hwnd, &data);
}
} // namespace Win10Backdrop
#endif

void Show(Win& win);
void RequestCloseSafely(std::shared_ptr<Win> const& win);
inline void SyncKeepScreenOn(Win& win, std::optional<bool> visibleOverride = std::nullopt) {
    bool visible = visibleOverride.value_or(win.hwnd ? (IsWindowVisible(win.hwnd) != FALSE) : false);
    bool want = !win.closed && !win.hiddenReusable && win.keepScreenOnRequested &&
        win.hwnd && win.focused && visible && !IsIconic(win.hwnd);
    if (want) {
        if (!win.displayPowerRequest) {
            REASON_CONTEXT ctx{};
            ctx.Version = POWER_REQUEST_CONTEXT_VERSION;
            ctx.Flags = POWER_REQUEST_CONTEXT_SIMPLE_STRING;
            wchar_t reason[] = L"Keeping screen awake";
            ctx.Reason.SimpleReasonString = reason;
            HANDLE req = PowerCreateRequest(&ctx);
            if (req != INVALID_HANDLE_VALUE) {
                win.displayPowerRequest = req;
            }
        }
        if (win.displayPowerRequest && !win.displayPowerActive) {
            if (PowerSetRequest(win.displayPowerRequest, PowerRequestDisplayRequired)) {
                win.displayPowerActive = true;
            }
        }
    } else {
        if (win.displayPowerRequest && win.displayPowerActive) {
            PowerClearRequest(win.displayPowerRequest, PowerRequestDisplayRequired);
            win.displayPowerActive = false;
        }
        if (win.closed && win.displayPowerRequest) {
            CloseHandle(win.displayPowerRequest);
            win.displayPowerRequest = nullptr;
        }
    }
}

void Ended(std::shared_ptr<Win> const& win);
inline void PlaceHeader(Win& win);
inline HWND OverlayHwnd(std::string const& overlay);
inline void KeepBelowOverlay(Win const& win);
inline void RepositionAttached(Win& host, bool forceZOrder);
inline void SyncPinnedForegroundHook();
inline void SnapFloatingWindowPos(Win const& win, int& x, int& y, int w, int h);
inline void OpenAttachedWindows(std::shared_ptr<Win> const& host);
inline void CloseAttachedWindows(Win& host);
inline bool IsWindowActiveNow(Win const& win);
#if BERN_WINUI
inline void SyncIdleCursor(Win& win);
inline void AttachTitleBarActiveGuard(Win& win);
inline void DetachTitleBarActiveGuard(Win& win);
inline void SyncTitleBarActive(Win& win, bool active);
inline void SyncBorderlessResizeRegions(Win& win);
#else
inline void UpdateUnifiedActive(Win& win, bool active);
inline void PlaceDragBar(Win& win);
inline void QueueDragBarSync(Win* win);
inline void SyncModalPopupBounds(Win& win);
inline void QueueModalPopupBoundsSync(Win* win);
inline void SyncUnifiedChrome(Win& win);
inline void HideOrphanIslandsWindows();
inline void PlaceBorderlessEdgeBars(Win& win);
#endif

inline void ApplyBackdrop(Win& win) {
    if (win.closed || win.owner) return;
    bool dark = IsWindowDark(win);
#if BERN_WINUI
    if (!win.window) return;
    if (win.backdropMode == "acrylic" || win.backdropMode == "material") {
        // Attach the themed DesktopAcrylicController once per window; only
        // update its theme/tint on dark/light switches and never detach via
        // `SystemBackdrop(nullptr)` (WindowsAppSDK 2.x crashes in
        // Microsoft.ui.xaml.dll when detaching on borderless/unactivated windows).
        bool canAttach = !win.attachedHost || win.attachedShownOnce;
        if (!win.backdropHandle && canAttach && B::DesktopAcrylicAvailable()) {
            try {
                auto themed = winrt::make_self<B::ThemedAcrylicBackdrop>(dark);
                win.backdropHandle = themed.as<media::SystemBackdrop>();
                win.setBackdropDark = [themed](bool isDark) { themed->SetDark(isDark); };
                win.window.SystemBackdrop(win.backdropHandle);
                win.backdropDetached = false;
            } catch (winrt::hresult_error const&) {
            }
        } else if (win.setBackdropDark) {
            win.setBackdropDark(dark);
        }
        if (win.root) win.root.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
    } else if (win.backdropMode == "solid") {
        if (win.setBackdropDark) win.setBackdropDark(dark);
        if (win.root) {
            auto color = B::ColorOf(&win, dark, B::Paint(win.attachedHost ? "surface.panel" : "surface.canvas"), 1.0);
            win.root.Background(media::SolidColorBrush(color));
        }
    } else if (win.Def().backdrop || win.backdropDetached) {
        if (win.attachedHost) {
            if (win.root) win.root.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
            win.backdropDetached = false;
        } else {
            if (!win.backdropHandle) {
                if (win.Def().utility || StatusArea::IsStatusPanelKind(win.Def().id)) {
                    win.backdropHandle = media::DesktopAcrylicBackdrop();
                } else if (!win.Def().borderless) {
                    win.backdropHandle = media::MicaBackdrop();
                }
                if (win.backdropHandle) win.window.SystemBackdrop(win.backdropHandle);
            }
            if (win.backdropHandle || win.Def().borderless) win.backdropDetached = false;
            if (win.root && win.Def().backdrop) win.root.Background(nullptr);
        }
    }
#else
    if (!win.hwnd) return;
    if (win.attachedHost) {
        // Attached floating windows keep a fully transparent HWND on Windows 10
        // (where DWM cannot clip WCA Acrylic to rounded corners or fade/slide it
        // with XAML Opacity) and paint their theme-aware rounded surface inside
        // XAML via `win.attachedBackdrop` so dark/light mode, rounded corners,
        // and synchronized fade/slide animations all work together.
        win.acrylicActive = false;
        Win10Backdrop::EnableXamlTransparency();
        MARGINS margins{-1, -1, -1, -1};
        DwmExtendFrameIntoClientArea(win.hwnd, &margins);
        Win10Backdrop::SetAccent(win.hwnd, Win10Backdrop::ACCENT_DISABLED, 0);
        if (win.root) {
            win.root.Style(nullptr);
            win.root.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
        }
        if (win.attachedBackdrop) {
            if (win.backdropMode == "acrylic" || win.backdropMode == "material") {
                winrt::Windows::UI::Color tint = dark
                    ? winrt::Windows::UI::Color{0xD6, 0x1E, 0x1E, 0x22}
                    : winrt::Windows::UI::Color{0xE6, 0xF5, 0xF5, 0xF7};
                win.attachedBackdrop.Background(media::SolidColorBrush(tint));
            } else if (win.backdropMode == "solid") {
                auto color = B::ColorOf(&win, dark, B::Paint("surface.panel"), 1.0);
                win.attachedBackdrop.Background(media::SolidColorBrush(color));
            } else {
                win.attachedBackdrop.Background(nullptr);
            }
        }
        return;
    }
    if (win.backdropMode == "acrylic" || win.backdropMode == "material") {
        win.acrylicActive = true;
        Win10Backdrop::EnableXamlTransparency();
        MARGINS margins{-1, -1, -1, -1};
        DwmExtendFrameIntoClientArea(win.hwnd, &margins);
        DWORD tint = dark ? Win10Backdrop::kDarkTint : Win10Backdrop::kLightTint;
        Win10Backdrop::SetAccent(win.hwnd,
            win.movingOrSizing ? Win10Backdrop::ACCENT_ENABLE_BLURBEHIND : Win10Backdrop::ACCENT_ENABLE_ACRYLICBLURBEHIND, tint);
        if (win.root) {
            win.root.Style(nullptr);
            win.root.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
        }
    } else if (win.backdropMode == "solid") {
        win.acrylicActive = false;
        Win10Backdrop::SetAccent(win.hwnd, Win10Backdrop::ACCENT_DISABLED, 0);
        MARGINS margins{0, 0, 0, 0};
        DwmExtendFrameIntoClientArea(win.hwnd, &margins);
        if (win.root) {
            win.root.Style(nullptr);
            win.root.Background(media::SolidColorBrush(B::ColorOf(&win, dark, B::Paint("surface.canvas"), 1.0)));
        }
    } else {
        if (win.acrylicActive) {
            win.acrylicActive = false;
            Win10Backdrop::SetAccent(win.hwnd, Win10Backdrop::ACCENT_DISABLED, 0);
            MARGINS margins{0, 0, 0, 0};
            DwmExtendFrameIntoClientArea(win.hwnd, &margins);
        }
        if (win.Def().backdrop && win.root) {
            win.root.Background(nullptr);
            if (auto style = Styles::Themed(L"Grid", {{L"Background", Keys::PageBackground}})) win.root.Style(style);
        }
    }
#endif
}

inline void ApplyAlwaysOnTop(Win& win, bool on) {
    win.alwaysOnTopActive = on;
    if (!win.hwnd || win.owner) return;
    SyncUtilityOwner(win);
#if BERN_WINUI
    if (win.window) {
        try {
            if (auto presenter = win.window.AppWindow().Presenter().try_as<winrt::Microsoft::UI::Windowing::OverlappedPresenter>()) {
                presenter.IsAlwaysOnTop(on);
            }
        } catch (winrt::hresult_error const&) {
        }
    }
#endif
    SetWindowPos(win.hwnd, on ? HWND_TOPMOST : HWND_NOTOPMOST, 0, 0, 0, 0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    if (on) KeepBelowOverlay(win);
    RepositionAttached(win, true);
    SyncPinnedForegroundHook();
}

inline double MonitorScaleForSnap(HMONITOR mon, double fallbackScale) {
    using GetDpiForMonitorFn = HRESULT(WINAPI*)(HMONITOR, int, UINT*, UINT*);
    static GetDpiForMonitorFn const fn = []() -> GetDpiForMonitorFn {
        if (auto mod = LoadLibraryExW(L"shcore.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32)) {
            return reinterpret_cast<GetDpiForMonitorFn>(GetProcAddress(mod, "GetDpiForMonitor"));
        }
        return nullptr;
    }();
    if (mon && fn) {
        UINT dx = 0, dy = 0;
        if (SUCCEEDED(fn(mon, 0 /* MDT_EFFECTIVE_DPI */, &dx, &dy)) && dx > 0) {
            return static_cast<double>(dx) / 96.0;
        }
    }
    return fallbackScale > 0.0 ? fallbackScale : 1.0;
}

inline void SnapFloatingWindowPos(Win const& win, int& x, int& y, int w, int h) {
    if (!win.snapToEdgesActive || !IsBorderless(win) || win.attachedHost || win.owner || w <= 0 || h <= 0) return;
    if (win.fullscreen.Peek() || (win.hwnd && IsZoomed(win.hwnd))) return;
    if ((GetAsyncKeyState(VK_MENU) & 0x8000) != 0) return;
    RECT probe{x, y, x + w, y + h};
    HMONITOR mon = MonitorFromRect(&probe, MONITOR_DEFAULTTONEAREST);
    if (!mon) return;
    MONITORINFO mi{sizeof(mi)};
    if (!GetMonitorInfoW(mon, &mi)) return;
    double scale = MonitorScaleForSnap(mon, win.Scale());
    int thresh = (std::max)(8, static_cast<int>(std::lround(14.0 * scale)));

    auto snapAxis = [thresh](int value, int const* targets, size_t count) {
        int best = value;
        int bestDist = thresh + 1;
        for (size_t i = 0; i < count; ++i) {
            int dist = std::abs(value - targets[i]);
            if (dist < bestDist) {
                bestDist = dist;
                best = targets[i];
            }
        }
        return best;
    };

    int const xs[4] = {
        mi.rcWork.left,
        mi.rcMonitor.left,
        mi.rcWork.right - w,
        mi.rcMonitor.right - w,
    };
    int const ys[4] = {
        mi.rcWork.top,
        mi.rcMonitor.top,
        mi.rcWork.bottom - h,
        mi.rcMonitor.bottom - h,
    };
    x = snapAxis(x, xs, 4);
    y = snapAxis(y, ys, 4);
}

inline HWINEVENTHOOK pinnedForegroundHook = nullptr;

inline bool IsShellTaskbarOrDesktop(HWND hwnd) {
    if (!hwnd || !IsWindow(hwnd)) return false;
    wchar_t cls[128]{};
    if (GetClassNameW(hwnd, cls, 128) <= 0) return false;
    return wcscmp(cls, L"Shell_TrayWnd") == 0
        || wcscmp(cls, L"Shell_SecondaryTrayWnd") == 0
        || wcscmp(cls, L"Progman") == 0
        || wcscmp(cls, L"WorkerW") == 0;
}

inline bool IsSystemShellFlyout(HWND hwnd) {
    if (!hwnd || !IsWindow(hwnd)) return false;
    wchar_t cls[128]{};
    if (GetClassNameW(hwnd, cls, 128) <= 0) return false;
    return wcscmp(cls, L"Windows.UI.Core.CoreWindow") == 0
        || wcscmp(cls, L"XamlExplorerHostIslandWindow") == 0
        || wcscmp(cls, L"NotifyIconOverflowWindow") == 0
        || wcscmp(cls, L"TopLevelWindowForOverflowXamlIsland") == 0
        || wcscmp(cls, L"Shell_InputSwitchTopLevelWindow") == 0
        || wcscmp(cls, L"TaskListThumbnailWnd") == 0
        || wcscmp(cls, L"ForegroundStaging") == 0;
}

inline bool HasFullscreenExternalWindowOnMonitor(HMONITOR targetMon) {
    if (!targetMon) return false;
    MONITORINFO mi{sizeof(mi)};
    if (!GetMonitorInfoW(targetMon, &mi)) return false;
    struct Probe {
        HMONITOR mon;
        RECT bounds;
        DWORD selfPid;
        bool found = false;
    } probe{targetMon, mi.rcMonitor, GetCurrentProcessId(), false};
    EnumWindows([](HWND hwnd, LPARAM lp) -> BOOL {
        auto* p = reinterpret_cast<Probe*>(lp);
        if (!IsWindowVisible(hwnd) || IsIconic(hwnd)) return TRUE;
        DWORD pid = 0;
        GetWindowThreadProcessId(hwnd, &pid);
        if (pid == 0 || pid == p->selfPid) return TRUE;
        if (IsShellTaskbarOrDesktop(hwnd)) return TRUE;
        LONG_PTR ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if ((ex & WS_EX_TOOLWINDOW) != 0) return TRUE;
        DWORD cloaked = 0;
        if (SUCCEEDED(DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &cloaked, sizeof(cloaked))) && cloaked != 0) {
            return TRUE;
        }
        if (MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) != p->mon) return TRUE;
        RECT wr{};
        if (!GetWindowRect(hwnd, &wr)) return TRUE;
        if (wr.left <= p->bounds.left && wr.top <= p->bounds.top
            && wr.right >= p->bounds.right && wr.bottom >= p->bounds.bottom) {
            p->found = true;
            return FALSE;
        }
        return TRUE;
    }, reinterpret_cast<LPARAM>(&probe));
    return probe.found;
}

inline HWND LowestActiveOverlayHwnd(HWND exclude) {
    std::vector<HWND> overlays;
    if (app) {
        for (auto const& def : app->windows) {
            if (def.overlay.empty()) continue;
            HWND oh = OverlayHwnd(def.overlay);
            if (!oh || oh == exclude) continue;
            if (std::find(overlays.begin(), overlays.end(), oh) == overlays.end()) {
                overlays.push_back(oh);
            }
        }
    }
    if (overlays.empty()) return nullptr;
    if (overlays.size() == 1) return overlays.front();
    HWND lowest = overlays.front();
    for (HWND cur = GetTopWindow(nullptr); cur; cur = GetWindow(cur, GW_HWNDNEXT)) {
        if (std::find(overlays.begin(), overlays.end(), cur) != overlays.end()) {
            lowest = cur;
        }
    }
    return lowest;
}

inline void ReassertPinnedFloatingWindows() {
    if (quitting) return;
    HWND curFg = GetForegroundWindow();
    if (curFg && IsSystemShellFlyout(curFg)) return;
    auto snapshot = all;
    for (auto const& w : snapshot) {
        if (!w || w->closed || w->hiddenReusable || !w->hwnd || w->owner || w->attachedHost) continue;
        if (!w->alwaysOnTopActive || !IsBorderless(*w)) continue;
        if (!IsWindowVisible(w->hwnd) || IsIconic(w->hwnd)) continue;
        HMONITOR mon = MonitorFromWindow(w->hwnd, MONITOR_DEFAULTTONEAREST);
        if (HasFullscreenExternalWindowOnMonitor(mon)) continue;
        HWND insertAfter = LowestActiveOverlayHwnd(w->hwnd);
        if (!w->Def().overlay.empty()) {
            if (HWND anchored = OverlayHwnd(w->Def().overlay); anchored && anchored != w->hwnd) {
                insertAfter = anchored;
            }
        }
        SetWindowPos(w->hwnd, insertAfter ? insertAfter : HWND_TOPMOST, 0, 0, 0, 0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        KeepBelowOverlay(*w);
        RepositionAttached(*w, true);
    }
}

inline void CALLBACK PinnedForegroundHookProc(
    HWINEVENTHOOK, DWORD, HWND fg, LONG, LONG, DWORD, DWORD) {
    if (quitting || !fg || !IsWindow(fg)) return;
    DWORD pid = 0;
    GetWindowThreadProcessId(fg, &pid);
    if (pid == GetCurrentProcessId()) return;
    if (!IsShellTaskbarOrDesktop(fg)) return;
    ReassertPinnedFloatingWindows();
    Host::After(std::chrono::milliseconds(30), [] { ReassertPinnedFloatingWindows(); });
}

inline void SyncPinnedForegroundHook() {
    bool needHook = !quitting && std::any_of(all.begin(), all.end(), [](std::shared_ptr<Win> const& w) {
        return w && !w->closed && !w->hiddenReusable && !w->owner && !w->attachedHost
            && w->alwaysOnTopActive && IsBorderless(*w);
    });
    if (needHook) {
        if (!pinnedForegroundHook) {
            pinnedForegroundHook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, nullptr,
                PinnedForegroundHookProc, 0, 0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
    } else if (pinnedForegroundHook) {
        UnhookWinEvent(pinnedForegroundHook);
        pinnedForegroundHook = nullptr;
    }
}

inline std::wstring FrameRegPath(std::string const& windowId, std::string const& key = {}) {
    std::string suffix = key.empty() ? windowId : (windowId + "@" + key);
    return L"Software\\" + std::wstring(Wide(app->catalog.bundleId)) + L"\\WindowFrames\\" + std::wstring(Wide(suffix));
}

inline bool AllowsPersistedHeight(WindowDef const& def) {
    return !def.dynamicHeight && def.resizable != 1 /* Horizontal */ && def.resizable != 3 /* None */;
}

inline bool AllowsPersistedMaximize(WindowDef const& def) {
    return !def.borderless && !def.utility && !def.settings && !def.dialog
        && !def.dynamicHeight && def.resizable == 0 /* Both */;
}

inline double ScaleForMonitorRect(RECT const& rect, Win const& fallbackWin) {
    HMONITOR mon = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
    return MonitorScaleForSnap(mon, fallbackWin.Scale());
}

inline void RecordNormalOuterRect(Win& win) {
    if (!win.framePlacementReady || !win.hwnd || win.owner || win.attachedHost) return;
    if (IsIconic(win.hwnd) || IsZoomed(win.hwnd)
        || win.changingFullscreen || win.fullscreen.Peek() || win.maximizeOnFullscreenRestore) {
        return;
    }
    RECT wr{};
    if (GetWindowRect(win.hwnd, &wr) && wr.right > wr.left && wr.bottom > wr.top) {
        win.lastNormalOuterRect = wr;
    }
}

inline void SavePersistedFrame(Win& win) {
#if BERN_WINUI && BERN_FIRST_FRAME
    if (win.initialOpenFailed) return;
#endif
    auto const& def = win.Def();
    if (!def.persistFrame || !win.framePlacementReady || !win.hwnd || win.owner || win.attachedHost) return;
    if (win.changingFullscreen || win.fullscreen.Peek() || win.maximizeOnFullscreenRestore) return;

    bool const iconic = IsIconic(win.hwnd) != 0;
    bool zoomed = !iconic && IsZoomed(win.hwnd) != 0;
    if (iconic) {
        WINDOWPLACEMENT wp{sizeof(WINDOWPLACEMENT)};
        if (GetWindowPlacement(win.hwnd, &wp)) {
            zoomed = (wp.flags & WPF_RESTORETOMAXIMIZED) != 0;
        }
    } else if (!zoomed) {
        RecordNormalOuterRect(win);
    }

    if (!win.lastNormalOuterRect) return;
    RECT const wr = *win.lastNormalOuterRect;
    if (wr.right <= wr.left || wr.bottom <= wr.top) return;

    double const scale = ScaleForMonitorRect(wr, win);
    int32_t const x = static_cast<int32_t>(wr.left);
    int32_t const y = static_cast<int32_t>(wr.top);
    int32_t const w = (std::max)(int32_t{1}, static_cast<int32_t>(std::lround((wr.right - wr.left) / scale)));
    bool const saveH = AllowsPersistedHeight(def);
    int32_t const h = saveH
        ? (std::max)(int32_t{1}, static_cast<int32_t>(std::lround((wr.bottom - wr.top) / scale)))
        : 0;
    bool const saveMax = AllowsPersistedMaximize(def) && zoomed;

    Win::PersistedFrameSnapshot snap{x, y, w, h, saveH, saveMax};
    if (win.lastSavedFrame && *win.lastSavedFrame == snap) return;

    HKEY key = nullptr;
    std::wstring subkey = FrameRegPath(def.id, win.key);
    if (RegCreateKeyExW(HKEY_CURRENT_USER, subkey.c_str(), 0, nullptr, 0, KEY_SET_VALUE, nullptr, &key, nullptr) == ERROR_SUCCESS) {
        DWORD dx = static_cast<DWORD>(x), dy = static_cast<DWORD>(y), dw = static_cast<DWORD>(w);
        RegSetValueExW(key, L"X", 0, REG_DWORD, reinterpret_cast<BYTE const*>(&dx), sizeof(dx));
        RegSetValueExW(key, L"Y", 0, REG_DWORD, reinterpret_cast<BYTE const*>(&dy), sizeof(dy));
        RegSetValueExW(key, L"Width", 0, REG_DWORD, reinterpret_cast<BYTE const*>(&dw), sizeof(dw));
        if (saveH) {
            DWORD dh = static_cast<DWORD>(h);
            RegSetValueExW(key, L"Height", 0, REG_DWORD, reinterpret_cast<BYTE const*>(&dh), sizeof(dh));
        }
        if (AllowsPersistedMaximize(def)) {
            DWORD dm = saveMax ? 1u : 0u;
            RegSetValueExW(key, L"Maximized", 0, REG_DWORD, reinterpret_cast<BYTE const*>(&dm), sizeof(dm));
        }
        RegCloseKey(key);
        win.lastSavedFrame = snap;
    }
}

inline bool RestorePersistedFrame(Win& win, double& widthDip, double& heightDip) {
    auto const& def = win.Def();
    if (!def.persistFrame || !win.hwnd || win.owner || win.attachedHost) return false;
    std::wstring subkey = FrameRegPath(def.id, win.key);
    DWORD dx = 0, dy = 0, dw = 0;
    DWORD sz = sizeof(DWORD);
    if (RegGetValueW(HKEY_CURRENT_USER, subkey.c_str(), L"X", RRF_RT_REG_DWORD, nullptr, &dx, &sz) != ERROR_SUCCESS) return false;
    sz = sizeof(DWORD);
    if (RegGetValueW(HKEY_CURRENT_USER, subkey.c_str(), L"Y", RRF_RT_REG_DWORD, nullptr, &dy, &sz) != ERROR_SUCCESS) return false;
    sz = sizeof(DWORD);
    if (RegGetValueW(HKEY_CURRENT_USER, subkey.c_str(), L"Width", RRF_RT_REG_DWORD, nullptr, &dw, &sz) != ERROR_SUCCESS) return false;

    double savedW = static_cast<double>(static_cast<int32_t>(dw));
    if (savedW <= 0.0) return false;
    if (def.minWidth) savedW = (std::max)(savedW, *def.minWidth);
    if (def.maxWidth) savedW = (std::min)(savedW, *def.maxWidth);
    widthDip = savedW;

    bool const allowH = AllowsPersistedHeight(def);
    bool hasSavedH = false;
    if (allowH) {
        DWORD dh = 0;
        sz = sizeof(DWORD);
        if (RegGetValueW(HKEY_CURRENT_USER, subkey.c_str(), L"Height", RRF_RT_REG_DWORD, nullptr, &dh, &sz) == ERROR_SUCCESS) {
            double savedH = static_cast<double>(static_cast<int32_t>(dh));
            if (savedH > 0.0) {
                if (def.minHeight) savedH = (std::max)(savedH, *def.minHeight);
                if (def.maxHeight) savedH = (std::min)(savedH, *def.maxHeight);
                heightDip = savedH;
                win.targetHeightDip = savedH;
                hasSavedH = true;
            }
        }
    }

    bool wantMax = false;
    if (AllowsPersistedMaximize(def)) {
        DWORD dm = 0;
        sz = sizeof(DWORD);
        if (RegGetValueW(HKEY_CURRENT_USER, subkey.c_str(), L"Maximized", RRF_RT_REG_DWORD, nullptr, &dm, &sz) == ERROR_SUCCESS) {
            wantMax = dm != 0;
        }
    }

    int pxX = static_cast<int>(static_cast<int32_t>(dx));
    int pxY = static_cast<int>(static_cast<int32_t>(dy));
    POINT probePt{pxX + 40, pxY + 20};
    HMONITOR mon = MonitorFromPoint(probePt, MONITOR_DEFAULTTONEAREST);
    double scale = MonitorScaleForSnap(mon, win.Scale());

    int pxW = (std::max)(1, static_cast<int>(std::lround(widthDip * scale)));
    int pxH = (std::max)(1, static_cast<int>(std::lround(heightDip * scale)));
    RECT candidate{pxX, pxY, pxX + pxW, pxY + pxH};
    mon = MonitorFromRect(&candidate, MONITOR_DEFAULTTONEAREST);
    MONITORINFO mi{sizeof(MONITORINFO)};
    if (mon && GetMonitorInfoW(mon, &mi)) {
        RECT const& work = mi.rcWork;
        int workW = work.right - work.left;
        int workH = work.bottom - work.top;
        if (pxW > workW) pxW = workW;
        if (pxH > workH) pxH = workH;
        pxX = (std::clamp)(pxX, static_cast<int>(work.left), (std::max)(static_cast<int>(work.left), static_cast<int>(work.right) - pxW));
        pxY = (std::clamp)(pxY, static_cast<int>(work.top), (std::max)(static_cast<int>(work.top), static_cast<int>(work.bottom) - pxH));
    }
    SetWindowPos(win.hwnd, nullptr, pxX, pxY, pxW, pxH, SWP_NOZORDER | SWP_NOACTIVATE);
    win.lastNormalOuterRect = RECT{pxX, pxY, pxX + pxW, pxY + pxH};
    win.restoreMaximized = wantMax;
    win.lastSavedFrame = Win::PersistedFrameSnapshot{
        static_cast<int32_t>(pxX),
        static_cast<int32_t>(pxY),
        static_cast<int32_t>(std::lround(pxW / scale)),
        allowH ? static_cast<int32_t>(std::lround(pxH / scale)) : 0,
        hasSavedH,
        wantMax,
    };
    return true;
}

inline bool CursorInsideWindow(Win const& win) {
    if (!win.hwnd || !IsWindowVisible(win.hwnd)) return false;
    POINT pt{};
    if (!GetCursorPos(&pt)) return false;
    RECT wr{};
    if (GetWindowRect(win.hwnd, &wr) && PtInRect(&wr, pt)) return true;
    for (auto const& child : win.attachedChildren) {
        if (child && child->hwnd && !child->Def().passThrough && IsWindowVisible(child->hwnd)) {
            RECT cr{};
            if (GetWindowRect(child->hwnd, &cr) && PtInRect(&cr, pt)) return true;
        }
    }
    return false;
}

inline void MarkHovered(Win& win) {
    if (win.closed) return;
    if (win.attachedHost) {
        MarkHovered(*win.attachedHost);
        return;
    }
    ++win.hoverLeaveGen;
    if (win.hoverTimerId && win.hwnd) {
        KillTimer(win.hwnd, win.hoverTimerId);
        win.hoverTimerId = 0;
    }
    if (!win.hovered.Peek()) {
        win.hovered.Set(true);
        Snapshot::Schedule();
    }
    if (win.hwnd && !win.hoverPollTimerId && (IsBorderless(win) || win.Def().hoverLeaveDelay.has_value() || !win.attachedChildren.empty())) {
        win.hoverPollTimerId = kHoverPollTimerId;
        SetTimer(win.hwnd, kHoverPollTimerId, 120, nullptr);
    }
}

inline void ScheduleHoverLeave(Win& win) {
    if (win.closed) return;
    if (win.attachedHost) {
        ScheduleHoverLeave(*win.attachedHost);
        return;
    }
    if (!win.hovered.Peek()) return;
    if (win.hoverTimerId) return;
    double delaySec = win.Def().hoverLeaveDelay.value_or(0.0);
    UINT delayMs = delaySec > 0.0 ? static_cast<UINT>(std::lround(delaySec * 1000.0)) : 0u;
    if (delayMs == 0) {
        if (!CursorInsideWindow(win)) {
            if (win.hoverPollTimerId && win.hwnd) {
                KillTimer(win.hwnd, win.hoverPollTimerId);
                win.hoverPollTimerId = 0;
            }
            win.hovered.Set(false);
            Snapshot::Schedule();
        }
        return;
    }
    if (win.hwnd) {
        win.hoverTimerId = kHoverLeaveTimerId;
        SetTimer(win.hwnd, kHoverLeaveTimerId, delayMs, nullptr);
    }
}

inline LRESULT BorderlessHitTest(Win const& win, LPARAM lparam, LRESULT fallback) {
    auto const& def = win.Def();
    if (def.passThrough) return HTTRANSPARENT;
    if (def.resizable == 3 /* None */) {
        switch (fallback) {
        case HTLEFT:
        case HTRIGHT:
        case HTTOP:
        case HTBOTTOM:
        case HTTOPLEFT:
        case HTTOPRIGHT:
        case HTBOTTOMLEFT:
        case HTBOTTOMRIGHT:
        case HTBORDER:
            return HTCLIENT;
        default:
            return fallback;
        }
    }
    RECT wr{};
    if (!win.hwnd || IsZoomed(win.hwnd) || !GetWindowRect(win.hwnd, &wr)) return fallback;
    POINT pt{static_cast<short>(LOWORD(lparam)), static_cast<short>(HIWORD(lparam))};
    int grip = (std::max)(5, static_cast<int>(std::lround(5.0 * win.Scale())));
    bool onLeft = pt.x >= wr.left && pt.x < wr.left + grip;
    bool onRight = pt.x <= wr.right && pt.x > wr.right - grip;
    bool onTop = pt.y >= wr.top && pt.y < wr.top + grip;
    bool onBottom = pt.y <= wr.bottom && pt.y > wr.bottom - grip;
    if (def.resizable == 1 /* Horizontal */) {
        if (onLeft) return HTLEFT;
        if (onRight) return HTRIGHT;
        switch (fallback) {
        case HTTOP:
        case HTBOTTOM:
        case HTTOPLEFT:
        case HTTOPRIGHT:
        case HTBOTTOMLEFT:
        case HTBOTTOMRIGHT:
        case HTBORDER:
            return HTCLIENT;
        default:
            return fallback;
        }
    }
    if (def.resizable == 2 /* Vertical */) {
        if (onTop) return HTTOP;
        if (onBottom) return HTBOTTOM;
        switch (fallback) {
        case HTLEFT:
        case HTRIGHT:
        case HTTOPLEFT:
        case HTTOPRIGHT:
        case HTBOTTOMLEFT:
        case HTBOTTOMRIGHT:
        case HTBORDER:
            return HTCLIENT;
        default:
            return fallback;
        }
    }
    // Both axes resizable on a borderless window.
    if (IsBorderless(win) && fallback == HTCLIENT) {
        if (onTop && onLeft) return HTTOPLEFT;
        if (onTop && onRight) return HTTOPRIGHT;
        if (onBottom && onLeft) return HTBOTTOMLEFT;
        if (onBottom && onRight) return HTBOTTOMRIGHT;
        if (onLeft) return HTLEFT;
        if (onRight) return HTRIGHT;
        if (onTop) return HTTOP;
        if (onBottom) return HTBOTTOM;
    }
    return fallback;
}

/// The window messages both front ends handle the same way. True when the
/// message is handled and `result` holds its result.
#if !BERN_WINUI
inline void SyncWin10DragBackdrop(Win& win, bool dragging) {
    auto applyOne = [dragging](Win& target) {
        if (target.closed || !target.acrylicActive || !target.hwnd) return;
        bool dark = IsWindowDark(target);
        Win10Backdrop::SetAccent(target.hwnd,
            dragging ? Win10Backdrop::ACCENT_ENABLE_BLURBEHIND : Win10Backdrop::ACCENT_ENABLE_ACRYLICBLURBEHIND,
            dark ? Win10Backdrop::kDarkTint : Win10Backdrop::kLightTint);
    };
    applyOne(win);
    for (auto const& child : win.attachedChildren) {
        if (!child || child->closed) continue;
        child->movingOrSizing = dragging;
        applyOne(*child);
    }
}
#endif

inline bool Handle(HWND hwnd, UINT message, WPARAM wparam, LPARAM lparam, LRESULT& result) {
    auto win = OfHwnd(hwnd);
    if (!win) return false;
    switch (message) {
    case WM_DEVICECHANGE:
    case WM_SETTINGCHANGE: {
        B::InvalidateReducedMotion();
        // Refresh all hosts, including dialogs which share their parent's HWND.
        bool touch = winrt::Windows::Devices::Input::TouchCapabilities().TouchPresent() != 0;
        auto windows = all;
        for (auto const& window : windows) window->touch.Set(touch);
        return false;
    }
    case WM_MOUSEACTIVATE:
        if (win->Def().noActivate || win->Def().passThrough) {
            result = MA_NOACTIVATE;
            return true;
        }
        return false;
    case WM_MOUSEMOVE: {
        if (!win->hoverTracking) {
            TRACKMOUSEEVENT tme{sizeof(tme), TME_LEAVE, hwnd, 0};
            if (TrackMouseEvent(&tme)) win->hoverTracking = true;
        }
        MarkHovered(*win);
        return false;
    }
    case WM_MOUSELEAVE:
        win->hoverTracking = false;
        ScheduleHoverLeave(*win);
        return false;
    case WM_TIMER:
        if (wparam == kHoverLeaveTimerId) {
            KillTimer(hwnd, kHoverLeaveTimerId);
            win->hoverTimerId = 0;
            if (!CursorInsideWindow(*win)) {
                bool hasPopup = false;
                if (win->root && win->root.XamlRoot()) {
                    try {
                        hasPopup = media::VisualTreeHelper::GetOpenPopupsForXamlRoot(win->root.XamlRoot()).Size() > 0;
                    } catch (winrt::hresult_error const&) {
                    }
                }
                if (!hasPopup && win->hovered.Peek()) {
                    if (win->hoverPollTimerId) {
                        KillTimer(hwnd, kHoverPollTimerId);
                        win->hoverPollTimerId = 0;
                    }
                    win->hovered.Set(false);
                    Snapshot::Schedule();
                }
            }
            result = 0;
            return true;
        }
        if (wparam == kHoverPollTimerId) {
            if (!win->hovered.Peek()) {
                KillTimer(hwnd, kHoverPollTimerId);
                win->hoverPollTimerId = 0;
            } else if (!win->movingOrSizing && !win->bgDragActive && !CursorInsideWindow(*win)) {
                ScheduleHoverLeave(*win);
            }
            result = 0;
            return true;
        }
        return false;
    case WM_CLOSE:
        if (win->hiddenReusable) {
            Ended(win);
            return false;
        }
        if (win->allowClose || win->attachedHost) return false;
        RequestCloseSafely(win);
        result = 0;
        return true;
    case WM_GETMINMAXINFO: {
        auto const& def = win->Def();
        auto info = reinterpret_cast<MINMAXINFO*>(lparam);
        auto scale = win->Scale();
        if (def.minWidth) info->ptMinTrackSize.x = (std::max)(info->ptMinTrackSize.x, static_cast<LONG>(std::lround(*def.minWidth * scale)));
        if (def.minHeight) info->ptMinTrackSize.y = (std::max)(info->ptMinTrackSize.y, static_cast<LONG>(std::lround(*def.minHeight * scale)));
        if (def.maxWidth) info->ptMaxTrackSize.x = (std::min)(info->ptMaxTrackSize.x, static_cast<LONG>(std::lround(*def.maxWidth * scale)));
        if (def.maxHeight) info->ptMaxTrackSize.y = (std::min)(info->ptMaxTrackSize.y, static_cast<LONG>(std::lround(*def.maxHeight * scale)));
        if (def.resizable == 1 /* Horizontal */) {
            RECT wr{};
            LONG curH = 0;
            if (win->targetHeightDip > 0.5) curH = static_cast<LONG>(std::lround(win->targetHeightDip * scale));
            else if (GetWindowRect(hwnd, &wr) && wr.bottom > wr.top) curH = wr.bottom - wr.top;
            if (curH > 0) {
                info->ptMinTrackSize.y = curH;
                info->ptMaxTrackSize.y = curH;
            }
        } else if (def.resizable == 2 /* Vertical */) {
            RECT wr{};
            if (GetWindowRect(hwnd, &wr) && wr.right > wr.left) {
                LONG curW = wr.right - wr.left;
                info->ptMinTrackSize.x = curW;
                info->ptMaxTrackSize.x = curW;
            }
        } else if (def.resizable == 3 /* None */) {
            RECT wr{};
            if (GetWindowRect(hwnd, &wr) && wr.right > wr.left && wr.bottom > wr.top) {
                info->ptMinTrackSize.x = info->ptMaxTrackSize.x = wr.right - wr.left;
                info->ptMinTrackSize.y = info->ptMaxTrackSize.y = wr.bottom - wr.top;
            }
        }
        return false;
    }
    case WM_ACTIVATE: {
        bool active = LOWORD(wparam) != WA_INACTIVE;
#if BERN_WINUI
        if (!active && win->imePopupHwnd && reinterpret_cast<HWND>(lparam) == win->imePopupHwnd) active = true;
#endif
        win->focused = active;
        if (!active && !win->onDeactivate.empty()) {
            auto callbacks = win->onDeactivate;
            for (auto const& cb : callbacks)
                if (cb && *cb) (*cb)();
        }
#if BERN_WINUI
        SyncIdleCursor(*win);
        SyncTitleBarActive(*win, active);
#else
        UpdateUnifiedActive(*win, active);
#endif
        win->ScheduleReport();
        SyncKeepScreenOn(*win);
        if (win->focused) {
            Snapshot::Schedule();
            bern::pictures::TryAgain();
        }
        return false;
    }
    case WM_ACTIVATEAPP: {
        bool appActive = wparam != FALSE;
        auto windows = all;
        if (!appActive) {
            for (auto const& candidate : windows) {
                if (!candidate || candidate->closed || candidate->owner || !candidate->hwnd) continue;
                if (!candidate->hideOnDeactivateActive || candidate->hiddenByDeactivate) continue;
                if (!IsWindowVisible(candidate->hwnd)) continue;
                if (StatusArea::IsStatusPanelKind(candidate->Def().id)) {
                    ShowWindow(candidate->hwnd, SW_HIDE);
                    StatusArea::NotePanelDeactivateDismissed();
                    Host::Post([weak = std::weak_ptr<Win>(candidate)] {
                        auto live = weak.lock();
                        if (!live || live->closed || live->hiddenReusable || !live->hwnd) return;
                        if (!IsWindowVisible(live->hwnd)) RequestCloseSafely(live);
                    });
                    continue;
                }
                candidate->hiddenByDeactivate = true;
                ShowWindow(candidate->hwnd, SW_HIDE);
            }
        } else {
            for (auto const& candidate : windows) {
                if (!candidate || candidate->closed || candidate->owner || !candidate->hwnd) continue;
                if (!candidate->hiddenByDeactivate) continue;
                candidate->hiddenByDeactivate = false;
                ShowWindow(candidate->hwnd, SW_SHOWNOACTIVATE);
                KeepBelowOverlay(*candidate);
                RepositionAttached(*candidate, true);
            }
        }
        return false;
    }
    case WM_ENTERSIZEMOVE:
        if (!win->movingOrSizing) {
            win->movingOrSizing = true;
#if BERN_WINUI
            SyncIdleCursor(*win);
#else
            // Degrade Win10 Acrylic to BlurBehind while dragging/resizing to prevent DWM stutter.
            SyncWin10DragBackdrop(*win, true);
#endif
            win->dragMonitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            win->dragDpi = GetDpiForWindow(hwnd);
            bern::CompositorClock::Acquire();
        }
        return false;
    case WM_EXITSIZEMOVE:
        if (win->movingOrSizing) {
            win->movingOrSizing = false;
            bern::CompositorClock::Release();
#if BERN_WINUI
            SyncIdleCursor(*win);
#else
            SyncWin10DragBackdrop(*win, false);
#endif
        }
        SavePersistedFrame(*win);
        if (!win->attachedChildren.empty()) RepositionAttached(*win);
        win->presenterDirty = true;
        win->ScheduleReport();
        return false;
    case WM_SIZE:
#if BERN_WINUI
        if (win->cursorShield && IsWindowVisible(win->cursorShield)) SyncIdleCursor(*win);
        if (IsBorderless(*win)) SyncBorderlessResizeRegions(*win);
#endif
        win->presenterDirty = true;
        SyncKeepScreenOn(*win);
        if (!win->movingOrSizing || !win->waits.empty()) win->ScheduleReport();
        return false;
    case WM_SHOWWINDOW:
        if (!win->attachedChildren.empty()) {
            bool visible = wparam != FALSE;
            for (auto const& child : win->attachedChildren) {
                if (!child || !child->hwnd) continue;
                if (!visible) ShowWindow(child->hwnd, SW_HIDE);
                else if (child->attachedShown) ShowWindow(child->hwnd, SW_SHOWNOACTIVATE);
            }
            if (visible) RepositionAttached(*win, true);
        }
        win->presenterDirty = true;
        SyncKeepScreenOn(*win, wparam != FALSE);
        if (!win->movingOrSizing || !win->waits.empty()) win->ScheduleReport();
        return false;
    case WM_STYLECHANGED:
    case WM_DISPLAYCHANGE:
        bern::CompositorClock::InvalidateRefreshPeriod();
        win->presenterDirty = true;
        if (!win->movingOrSizing || !win->waits.empty()) win->ScheduleReport();
        return false;
    case WM_DPICHANGED:
        bern::CompositorClock::InvalidateRefreshPeriod();
        return false;
    case WM_MOVE:
        SyncKeepScreenOn(*win);
        if (!win->movingOrSizing || !win->waits.empty()) win->ScheduleReport();
        return false;
    case WM_WINDOWPOSCHANGED:
        if (win->framePlacementReady) {
            RecordNormalOuterRect(*win);
            if (win->shownOnce && win->Def().persistFrame && !win->movingOrSizing && !win->bgDragActive
                && !win->changingFullscreen && !win->fullscreen.Peek() && !IsIconic(hwnd)) {
                auto const* pos = reinterpret_cast<WINDOWPOS const*>(lparam);
                if (!pos || (pos->flags & (SWP_NOMOVE | SWP_NOSIZE)) != (SWP_NOMOVE | SWP_NOSIZE)) {
                    SavePersistedFrame(*win);
                }
            }
        }
        if (!win->attachedChildren.empty()) RepositionAttached(*win);
        SyncKeepScreenOn(*win);
        if (!win->movingOrSizing || !win->waits.empty()) win->ScheduleReport();
        return false;
    case WM_DESTROY:
        Ended(win);
        return false;
    }
    return false;
}

/// Active topmost native HWND for `overlay`, or null when absent, hidden, or
/// not in the topmost band.
inline HWND OverlayHwnd(std::string const& overlay) {
    if (overlay.empty()) return nullptr;
    auto raw = bern_overlay_window(reinterpret_cast<uint8_t const*>(overlay.data()), overlay.size());
    if (!raw) return nullptr;
    HWND hwnd = reinterpret_cast<HWND>(raw);
    if (!IsWindow(hwnd) || !IsWindowVisible(hwnd)) return nullptr;
    if ((GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST) == 0) return nullptr;
    return hwnd;
}

/// Keep a topmost utility window anchored to an overlay immediately below that
/// overlay in Win32's single topmost band (mirroring macOS where the overlay
/// uses `NSStatusWindowLevel` above `.floating` utility windows).
inline void ClampBelowOverlay(Win const& win, WINDOWPOS* pos) {
    if (!pos || (pos->flags & SWP_NOZORDER) != 0) return;
    auto const& def = win.Def();
    if (!def.utility || def.overlay.empty()) return;
    HWND overlayHwnd = OverlayHwnd(def.overlay);
    if (!overlayHwnd || overlayHwnd == win.hwnd) return;
    if ((GetWindowLongPtrW(win.hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST) == 0) return;
    if (pos->hwndInsertAfter == HWND_TOP || pos->hwndInsertAfter == HWND_TOPMOST || pos->hwndInsertAfter == nullptr) {
        pos->hwndInsertAfter = overlayHwnd;
    }
}

/// Place an already-topmost utility window directly below its anchored overlay
/// without stealing focus.
inline void KeepBelowOverlay(Win const& win) {
    auto const& def = win.Def();
    if (!def.utility || def.overlay.empty() || !win.hwnd) return;
    HWND overlayHwnd = OverlayHwnd(def.overlay);
    if (!overlayHwnd || overlayHwnd == win.hwnd) return;
    if ((GetWindowLongPtrW(win.hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST) == 0) return;
    SetWindowPos(win.hwnd, overlayHwnd, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
}

#if BERN_WINUI
/// The procedures of WinUI windows before Bern subclassed them.
inline std::unordered_map<HWND, WNDPROC> originals;

inline int BorderlessResizeEdgeAt(Win const& win, POINT pt) {
    auto const& def = win.Def();
    if (!IsBorderless(win) || def.passThrough || def.resizable == 3 || !win.hwnd || IsZoomed(win.hwnd)) return 0;
    RECT wr{};
    if (!GetWindowRect(win.hwnd, &wr)) return 0;
    int grip = (std::max)(6, static_cast<int>(std::lround(6.0 * win.Scale())));
    bool allowH = def.resizable == 0 || def.resizable == 1;
    bool allowV = def.resizable == 0 || def.resizable == 2;
    if (allowH) {
        if (pt.x >= wr.left && pt.x < wr.left + grip) return HTLEFT;
        if (pt.x <= wr.right && pt.x > wr.right - grip) return HTRIGHT;
    }
    if (allowV) {
        if (pt.y >= wr.top && pt.y < wr.top + grip) return HTTOP;
        if (pt.y <= wr.bottom && pt.y > wr.bottom - grip) return HTBOTTOM;
    }
    return 0;
}

inline void ApplyBorderlessResize(Win& win, POINT now) {
    if (!win.hwnd || win.bgResizeEdge == 0) return;
    auto const& def = win.Def();
    double scale = win.Scale();
    if (scale <= 0.0) scale = 1.0;
    int minW = (std::max)(1, static_cast<int>(std::lround(def.minWidth.value_or(120.0) * scale)));
    int maxW = def.maxWidth ? (std::max)(minW, static_cast<int>(std::lround(*def.maxWidth * scale))) : 16384;
    int minH = (std::max)(1, static_cast<int>(std::lround(def.minHeight.value_or(32.0) * scale)));
    int maxH = def.maxHeight ? (std::max)(minH, static_cast<int>(std::lround(*def.maxHeight * scale))) : 16384;
    RECT const& r0 = win.bgResizeStartRect;
    int startW = static_cast<int>(r0.right - r0.left);
    int startH = static_cast<int>(r0.bottom - r0.top);
    int nx = static_cast<int>(r0.left), ny = static_cast<int>(r0.top), nw = startW, nh = startH;
    int dx = static_cast<int>(now.x - win.bgDragOrigin.x);
    int dy = static_cast<int>(now.y - win.bgDragOrigin.y);
    if (win.bgResizeEdge == HTRIGHT) {
        nw = (std::clamp)(startW + dx, minW, maxW);
    } else if (win.bgResizeEdge == HTLEFT) {
        nw = (std::clamp)(startW - dx, minW, maxW);
        nx = static_cast<int>(r0.right) - nw;
    } else if (win.bgResizeEdge == HTBOTTOM) {
        nh = (std::clamp)(startH + dy, minH, maxH);
    } else if (win.bgResizeEdge == HTTOP) {
        nh = (std::clamp)(startH - dy, minH, maxH);
        ny = static_cast<int>(r0.bottom) - nh;
    }
    SetWindowPos(win.hwnd, nullptr, nx, ny, nw, nh, SWP_NOZORDER | SWP_NOACTIVATE);
    if (!win.attachedChildren.empty()) RepositionAttached(win);
}

inline void SyncBorderlessResizeRegions(Win& win) {
    if (win.closed || !win.window || win.owner || win.attachedHost || !IsBorderless(win)) return;
    try {
        using namespace winrt::Microsoft::UI::Input;
        auto source = InputNonClientPointerSource::GetForWindowId(win.window.AppWindow().Id());
        // Borderless windows disable `OverlappedPresenter::IsResizable` so
        // `SetBorderAndTitleBar(false, false)` removes every pixel of Win32
        // frame; horizontal/vertical edge resize is driven directly by
        // `Subclass` (`WM_NCLBUTTONDOWN`) and `WireBackgroundDrag`.
        source.ClearRegionRects(NonClientRegionKind::LeftBorder);
        source.ClearRegionRects(NonClientRegionKind::RightBorder);
        source.ClearRegionRects(NonClientRegionKind::TopBorder);
        source.ClearRegionRects(NonClientRegionKind::BottomBorder);
    } catch (winrt::hresult_error const&) {
    }
}

inline void FlushWindowPosToWinUI(HWND hwnd) {
    if (!hwnd) return;
    auto found = originals.find(hwnd);
    WNDPROC original = found != originals.end() ? found->second : reinterpret_cast<WNDPROC>(GetClassLongPtrW(hwnd, GCLP_WNDPROC));
    RECT rect{};
    if (GetWindowRect(hwnd, &rect)) {
        WINDOWPOS pos{hwnd, nullptr, rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER};
        CallWindowProcW(original, hwnd, WM_WINDOWPOSCHANGED, 0, reinterpret_cast<LPARAM>(&pos));
    }
}

inline LRESULT CALLBACK Subclass(HWND hwnd, UINT message, WPARAM wparam, LPARAM lparam) {
    auto found = originals.find(hwnd);
    WNDPROC original = found != originals.end() ? found->second : reinterpret_cast<WNDPROC>(GetClassLongPtrW(hwnd, GCLP_WNDPROC));
    LRESULT result = 0;
    if (message == WM_GETMINMAXINFO) {
        // The window's own limits first, then the declared minimum size.
        result = CallWindowProcW(original, hwnd, message, wparam, lparam);
        Handle(hwnd, message, wparam, lparam, result);
        return result;
    }
    if (message == WM_NCHITTEST) {
        if (auto win = OfHwnd(hwnd)) {
            if (win->Def().passThrough) return HTTRANSPARENT;
            if (IsBorderless(*win) || win->Def().resizable != 0) {
                LRESULT defHit = CallWindowProcW(original, hwnd, message, wparam, lparam);
                return BorderlessHitTest(*win, lparam, defHit);
            }
        }
    }
    if (message == WM_SETCURSOR) {
        if (auto win = OfHwnd(hwnd); win && IsBorderless(*win)) {
            WORD ht = LOWORD(lparam);
            if (ht == HTLEFT || ht == HTRIGHT) {
                SetCursor(LoadCursorW(nullptr, IDC_SIZEWE));
                return TRUE;
            }
            if (ht == HTTOP || ht == HTBOTTOM) {
                SetCursor(LoadCursorW(nullptr, IDC_SIZENS));
                return TRUE;
            }
        }
    }
    if (message == WM_NCLBUTTONDOWN && (wparam == HTLEFT || wparam == HTRIGHT || wparam == HTTOP || wparam == HTBOTTOM)) {
        if (auto win = OfHwnd(hwnd); win && IsBorderless(*win) && !win->Def().passThrough && win->Def().resizable != 3) {
            RECT wr{};
            if (GetWindowRect(hwnd, &wr)) {
                win->bgResizeEdge = static_cast<int>(wparam);
                win->bgResizeStartRect = wr;
                win->bgDragOrigin = {static_cast<short>(LOWORD(lparam)), static_cast<short>(HIWORD(lparam))};
                win->bgDragActive = true;
                SetCapture(hwnd);
                return 0;
            }
        }
    }
    if (message == WM_MOUSEMOVE) {
        if (auto win = OfHwnd(hwnd); win && win->bgResizeEdge != 0 && GetCapture() == hwnd) {
            POINT now{};
            if (GetCursorPos(&now)) ApplyBorderlessResize(*win, now);
            return 0;
        }
    }
    if (message == WM_LBUTTONUP || message == WM_CAPTURECHANGED) {
        if (auto win = OfHwnd(hwnd); win && win->bgResizeEdge != 0) {
            win->bgResizeEdge = 0;
            win->bgDragActive = false;
            if (message == WM_LBUTTONUP && GetCapture() == hwnd) ReleaseCapture();
            SavePersistedFrame(*win);
            if (!win->attachedChildren.empty()) RepositionAttached(*win);
            win->ScheduleReport();
            if (message == WM_LBUTTONUP) return 0;
        }
    }
    if (message == WM_SYSCOMMAND && ((wparam & 0xFFF0) == SC_MOVE || (wparam & 0xFFF0) == SC_SIZE)) {
        // `InputNonClientPointerSource` sends `SC_MOVE` and `SC_SIZE`
        // synchronously from WinUI's dedicated input thread; replying before
        // `DefWindowProcW` enters the modal tracking loop keeps the input
        // thread unblocked for high-polling-rate mice and detaches its
        // per-message move/size hooks.
        ReplyMessage(0);
    }
    if (message == WM_NCDESTROY) originals.erase(hwnd);
    if (message == WM_MOVING && lparam) {
        if (auto win = OfHwnd(hwnd)) {
            auto* r = reinterpret_cast<RECT*>(lparam);
            int w = r->right - r->left;
            int h = r->bottom - r->top;
            int x = r->left;
            int y = r->top;
            SnapFloatingWindowPos(*win, x, y, w, h);
            r->left = x;
            r->top = y;
            r->right = x + w;
            r->bottom = y + h;
        }
    }
    if (message == WM_WINDOWPOSCHANGING && lparam) {
        if (auto win = OfHwnd(hwnd)) {
            auto* pos = reinterpret_cast<WINDOWPOS*>(lparam);
            ClampBelowOverlay(*win, pos);
            if (win->fullscreenTransition != Win::FullscreenTransition::None && (pos->flags & SWP_NOSIZE) == 0) {
                if (win->fullscreenTransition == Win::FullscreenTransition::EnteringFromMaximized) {
                    int monW = win->fullscreenMonitorRect.right - win->fullscreenMonitorRect.left;
                    int monH = win->fullscreenMonitorRect.bottom - win->fullscreenMonitorRect.top;
                    if (monW > 0 && monH > 0 && (pos->cx < monW || pos->cy < monH)) {
                        pos->flags |= SWP_NOSIZE | SWP_NOMOVE;
                    }
                } else if (win->fullscreenTransition == Win::FullscreenTransition::LeavingToMaximized) {
                    int workW = win->fullscreenWorkRect.right - win->fullscreenWorkRect.left;
                    int workH = win->fullscreenWorkRect.bottom - win->fullscreenWorkRect.top;
                    if (!IsZoomed(hwnd) && workW > 0 && workH > 0 && (pos->cx < workW || pos->cy < workH)) {
                        pos->flags |= SWP_NOSIZE | SWP_NOMOVE;
                    }
                }
            }
        }
    }
    if (message == WM_NCACTIVATE) {
        if (wparam == FALSE) {
            if (auto win = OfHwnd(hwnd); win && win->imePopupHwnd && IsWindowVisible(win->imePopupHwnd)
                && (GetActiveWindow() == win->imePopupHwnd || GetForegroundWindow() == win->imePopupHwnd)) {
                return CallWindowProcW(original, hwnd, message, TRUE, lparam);
            }
            if (auto win = OfHwnd(hwnd); win && !win->closed && win->focused
                && GetForegroundWindow() != hwnd && GetActiveWindow() != hwnd) {
                win->focused = false;
                SyncTitleBarActive(*win, false);
            }
        } else {
            if (auto win = OfHwnd(hwnd); win && !win->closed) {
                win->focused = true;
            }
            LRESULT ncResult = CallWindowProcW(original, hwnd, message, wparam, lparam);
            if (auto win = OfHwnd(hwnd); win && !win->closed && win->focused) {
                SyncTitleBarActive(*win, true);
            }
            return ncResult;
        }
    }
    if (auto win = OfHwnd(hwnd); win && win->movingOrSizing) {
        if (message == WM_WINDOWPOSCHANGED && lparam) {
            if (!win->attachedChildren.empty()) RepositionAttached(*win);
            auto const* pos = reinterpret_cast<WINDOWPOS const*>(lparam);
            constexpr UINT kStateChange = SWP_SHOWWINDOW | SWP_HIDEWINDOW | SWP_FRAMECHANGED;
            HMONITOR monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            UINT dpi = GetDpiForWindow(hwnd);
            if ((pos->flags & SWP_NOSIZE) != 0 && (pos->flags & kStateChange) == 0
                && monitor == win->dragMonitor && dpi == win->dragDpi && !IsIconic(hwnd) && !IsZoomed(hwnd)) {
                // WinUI's `WM_WINDOWPOSCHANGED` handler synchronously stalls
                // ~5–8 ms per move step even when size, monitor and scale are
                // unchanged; DWM moves child targets with `hwnd`, and
                // `WM_EXITSIZEMOVE` flushes the final screen position once.
                if (win->waits.empty()) return DefWindowProcW(hwnd, message, wparam, lparam);
            } else {
                win->dragMonitor = monitor;
                win->dragDpi = dpi;
            }
        } else if (message == WM_MOVE && win->waits.empty()) {
            if (!win->attachedChildren.empty()) RepositionAttached(*win);
            return DefWindowProcW(hwnd, message, wparam, lparam);
        }
    }
    if (message == WM_EXITSIZEMOVE) {
        // Flush the final screen position to WinUI's coordinate converter
        // before finishing the modal move/size loop.
        FlushWindowPosToWinUI(hwnd);
    }
    if (Handle(hwnd, message, wparam, lparam, result)) return result;
    return CallWindowProcW(original, hwnd, message, wparam, lparam);
}
#else
inline wchar_t const* const kWindowClass = L"BernWindow";

inline bool UsesUnifiedBar(Win const& win) {
    return !win.owner && !IsBorderless(win) && win.Def().unified && !win.Def().dialog && !win.Def().utility;
}

inline bool UsesCustomFrame(Win const& win) {
    return !win.owner && !IsBorderless(win) && !win.fullscreen.Peek() && (win.bare || UsesUnifiedBar(win));
}

/// The system's caption buttons stand only on its title bar: these are as
/// large, in logical units, and show the same glyphs.
inline constexpr double kCaptionButtonWidth = 46, kCaptionButtonHeight = 32;
inline wchar_t const* const kDragBarClass = L"BernDragBar";
inline wchar_t const* const kResizeEdgeClass = L"BernResizeEdge";
/// Asks a window for the menu of its title bar, at a point on the screen.
inline constexpr UINT kSystemMenuMessage = 0x0313;

inline LRESULT CALLBACK ResizeEdgeProc(HWND strip, UINT message, WPARAM wparam, LPARAM lparam) {
    HWND window = GetParent(strip);
    auto win = window ? OfHwnd(window) : nullptr;
    switch (message) {
    case WM_SETCURSOR:
        SetCursor(LoadCursorW(nullptr, IDC_SIZEWE));
        return TRUE;
    case WM_MOUSEMOVE:
        if (win) {
            TRACKMOUSEEVENT tme{sizeof(tme), TME_LEAVE, strip, 0};
            TrackMouseEvent(&tme);
            MarkHovered(*win);
        }
        return 0;
    case WM_MOUSELEAVE:
        if (win) ScheduleHoverLeave(*win);
        return 0;
    case WM_LBUTTONDOWN:
        if (win && window) {
            POINT pt{static_cast<short>(LOWORD(lparam)), static_cast<short>(HIWORD(lparam))};
            ClientToScreen(strip, &pt);
            WPARAM hit = (strip == win->leftResizeBar) ? HTLEFT : HTRIGHT;
            ReleaseCapture();
            SendMessageW(window, WM_NCLBUTTONDOWN, hit, MAKELPARAM(pt.x, pt.y));
        }
        return 0;
    }
    return DefWindowProcW(strip, message, wparam, lparam);
}

inline void PlaceBorderlessEdgeBars(Win& win) {
    if (win.closed || !win.hwnd || win.owner || win.attachedHost || !IsBorderless(win)) return;
    auto const& def = win.Def();
    bool allowH = (def.resizable == 0 || def.resizable == 1) && !IsZoomed(win.hwnd);
    if (!allowH) {
        if (win.leftResizeBar) ShowWindow(win.leftResizeBar, SW_HIDE);
        if (win.rightResizeBar) ShowWindow(win.rightResizeBar, SW_HIDE);
        return;
    }
    auto instance = GetModuleHandleW(nullptr);
    if (!win.leftResizeBar) {
        win.leftResizeBar = CreateWindowExW(WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP, kResizeEdgeClass, L"", WS_CHILD,
            0, 0, 0, 0, win.hwnd, nullptr, instance, nullptr);
        if (win.leftResizeBar) SetLayeredWindowAttributes(win.leftResizeBar, 0, 255, LWA_ALPHA);
    }
    if (!win.rightResizeBar) {
        win.rightResizeBar = CreateWindowExW(WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP, kResizeEdgeClass, L"", WS_CHILD,
            0, 0, 0, 0, win.hwnd, nullptr, instance, nullptr);
        if (win.rightResizeBar) SetLayeredWindowAttributes(win.rightResizeBar, 0, 255, LWA_ALPHA);
    }
    RECT client{};
    if (!GetClientRect(win.hwnd, &client)) return;
    int w = static_cast<int>(client.right - client.left);
    int h = static_cast<int>(client.bottom - client.top);
    int grip = (std::max)(5, static_cast<int>(std::lround(5.0 * win.Scale())));
    if (win.leftResizeBar) {
        SetWindowPos(win.leftResizeBar, HWND_TOP, 0, 0, (std::min)(grip, w), h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    if (win.rightResizeBar) {
        SetWindowPos(win.rightResizeBar, HWND_TOP, (std::max)(0, w - grip), 0, (std::min)(grip, w), h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

inline double CaptionStripWidth(Win const& win) {
    int buttons = win.captionButtons ? static_cast<int>(win.captionButtons.Children().Size()) : 0;
    return buttons * kCaptionButtonWidth;
}

inline void UpdateUnifiedActive(Win& win, bool active) {
    double opacity = active ? 1.0 : 0.6;
    if (win.unifiedLeading) win.unifiedLeading.Opacity(opacity);
    if (win.unifiedTrailing) win.unifiedTrailing.Opacity(opacity);
    if (win.captionButtons) win.captionButtons.Opacity(opacity);
}

/// What the title bar does, for the bar taking its place: the window moves
/// by it, its top edge and corners size the window, a double click zooms it
/// and a right click shows the window's menu. A window of its own, because
/// the island below takes every message of the client area.
inline LRESULT CALLBACK DragBarProc(HWND bar, UINT message, WPARAM wparam, LPARAM lparam) {
    HWND window = GetParent(bar);
    auto hitTest = [&](POINT screenPt) -> WPARAM {
        bool resizable = (GetWindowLongPtrW(window, GWL_STYLE) & WS_THICKFRAME) != 0;
        RECT wr{};
        if (resizable && !IsZoomed(window) && GetWindowRect(window, &wr)) {
            UINT dpi = GetDpiForWindow(window);
            int borderX = GetSystemMetricsForDpi(SM_CXFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
            int cornerX = borderX + MulDiv(8, dpi, 96);
            int borderY = (std::max)(MulDiv(5, dpi, 96), GetSystemMetricsForDpi(SM_CYFRAME, dpi));
            if (screenPt.y - wr.top < borderY) {
                if (screenPt.x - wr.left < cornerX) return HTTOPLEFT;
                if (wr.right - screenPt.x < cornerX) return HTTOPRIGHT;
                return HTTOP;
            }
        }
        return HTCAPTION;
    };
    auto screenPoint = [&] {
        POINT at{static_cast<short>(LOWORD(lparam)), static_cast<short>(HIWORD(lparam))};
        ClientToScreen(bar, &at);
        return at;
    };
    switch (message) {
    case WM_SETCURSOR: {
        POINT at{};
        GetCursorPos(&at);
        WPARAM part = hitTest(at);
        wchar_t const* cursor = part == HTTOPLEFT ? IDC_SIZENWSE
            : part == HTTOPRIGHT ? IDC_SIZENESW
            : part == HTTOP ? IDC_SIZENS
            : IDC_ARROW;
        SetCursor(LoadCursorW(nullptr, cursor));
        return TRUE;
    }
    case WM_LBUTTONDOWN: {
        POINT at = screenPoint();
        WPARAM part = hitTest(at);
        ReleaseCapture();
        SendMessageW(window, WM_NCLBUTTONDOWN, part, MAKELPARAM(at.x, at.y));
        return 0;
    }
    case WM_LBUTTONDBLCLK:
        if (GetWindowLongPtrW(window, GWL_STYLE) & WS_MAXIMIZEBOX) PostMessageW(window, WM_SYSCOMMAND, IsZoomed(window) ? SC_RESTORE : SC_MAXIMIZE, 0);
        return 0;
    case WM_RBUTTONUP: {
        POINT at = screenPoint();
        SendMessageW(window, kSystemMenuMessage, 0, MAKELPARAM(at.x, at.y));
        return 0;
    }
    }
    return DefWindowProcW(bar, message, wparam, lparam);
}

inline void EnsureDragBars(Win& win) {
    if (!win.hwnd) return;
    auto instance = GetModuleHandleW(nullptr);
    if (!win.dragBar) {
        // Draws nothing: what is below shows through it.
        win.dragBar = CreateWindowExW(WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP, kDragBarClass, L"", WS_CHILD, 0, 0, 0, 0, win.hwnd, nullptr,
            instance, nullptr);
        if (win.dragBar) SetLayeredWindowAttributes(win.dragBar, 0, 255, LWA_ALPHA);
    }
    if (!win.topResizeBar) {
        win.topResizeBar = CreateWindowExW(WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP, kDragBarClass, L"", WS_CHILD, 0, 0, 0, 0, win.hwnd, nullptr,
            instance, nullptr);
        if (win.topResizeBar) SetLayeredWindowAttributes(win.topResizeBar, 0, 255, LWA_ALPHA);
    }
}

/// What the system's menu calls `command`, without its access key and
/// shortcut, for the button that does the same.
inline winrt::hstring SystemName(HWND hwnd, UINT command) {
    wchar_t text[96]{};
    GetMenuStringW(GetSystemMenu(hwnd, FALSE), command, text, 96, MF_BYCOMMAND);
    std::wstring name(text);
    name = name.substr(0, name.find(L'\t'));
    if (auto open = name.find(L"(&"); open != std::wstring::npos) name = name.substr(0, open);
    std::erase(name, L'&');
    return winrt::hstring(name);
}

/// The middle caption button as the window stands: maximize, or restore.
inline void ShowZoom(Win const& win) {
    if (!win.zoomButton) return;
    bool zoomed = IsZoomed(win.hwnd);
    win.zoomButton.Content().as<controls::FontIcon>().Glyph(zoomed ? L"\uE923" : L"\uE922");
    auto name = SystemName(win.hwnd, zoomed ? SC_RESTORE : SC_MAXIMIZE);
    B::SetToolTip(win.zoomButton, winrt::box_value(name));
    xaml::Automation::AutomationProperties::SetName(win.zoomButton, name);
}

inline LRESULT CALLBACK WindowProc(HWND hwnd, UINT message, WPARAM wparam, LPARAM lparam) {
    LRESULT result = 0;
    auto win = OfHwnd(hwnd);
    if (win) {
        switch (message) {
        case WM_MOVING:
            if (lparam) {
                auto* r = reinterpret_cast<RECT*>(lparam);
                int w = r->right - r->left;
                int h = r->bottom - r->top;
                int x = r->left;
                int y = r->top;
                SnapFloatingWindowPos(*win, x, y, w, h);
                r->left = x;
                r->top = y;
                r->right = x + w;
                r->bottom = y + h;
            }
            break;
        case WM_WINDOWPOSCHANGING:
            if (lparam) ClampBelowOverlay(*win, reinterpret_cast<WINDOWPOS*>(lparam));
            break;
        case WM_ERASEBKGND:
            if (win->attachedHost || IsBorderless(*win) || win->acrylicActive) return 1;
            break;
        case WM_SIZE:
            if (win->island) SetWindowPos(win->island, nullptr, 0, 0, LOWORD(lparam), HIWORD(lparam), SWP_SHOWWINDOW | SWP_NOZORDER | SWP_NOACTIVATE);
            if (IsBorderless(*win)) PlaceBorderlessEdgeBars(*win);
            else PlaceDragBar(*win);
            ShowZoom(*win);
            break;
        case WM_DPICHANGED:
            bern::CompositorClock::InvalidateRefreshPeriod();
            if (lparam) {
                auto const* suggested = reinterpret_cast<RECT const*>(lparam);
                SetWindowPos(hwnd, nullptr, suggested->left, suggested->top,
                    suggested->right - suggested->left, suggested->bottom - suggested->top,
                    SWP_NOZORDER | SWP_NOACTIVATE);
            }
            if (IsBorderless(*win)) PlaceBorderlessEdgeBars(*win);
            else PlaceDragBar(*win);
            return 0;
        case WM_NCCALCSIZE:
            // The client area keeps the frame's other sides and takes the
            // title bar's place; a maximized window's top edge lies past
            // the screen's by the frame.
            if (wparam && UsesCustomFrame(*win)) {
                auto* sizes = reinterpret_cast<NCCALCSIZE_PARAMS*>(lparam);
                LONG top = sizes->rgrc[0].top;
                result = DefWindowProcW(hwnd, message, wparam, lparam);
                if (IsZoomed(hwnd)) {
                    UINT dpi = GetDpiForWindow(hwnd);
                    top += GetSystemMetricsForDpi(SM_CYFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                }
                sizes->rgrc[0].top = top;
                return result;
            }
            break;
        case WM_NCHITTEST:
            if (win->Def().passThrough) return HTTRANSPARENT;
            if (IsBorderless(*win) || win->Def().resizable != 0) {
                result = DefWindowProcW(hwnd, message, wparam, lparam);
                return BorderlessHitTest(*win, lparam, result);
            }
            if (UsesCustomFrame(*win)) {
                result = DefWindowProcW(hwnd, message, wparam, lparam);
                if (result == HTCLIENT) {
                    POINT pt{static_cast<short>(LOWORD(lparam)), static_cast<short>(HIWORD(lparam))};
                    RECT wr{};
                    if (GetWindowRect(hwnd, &wr)) {
                        UINT dpi = GetDpiForWindow(hwnd);
                        bool resizable = (GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_THICKFRAME) != 0;
                        int borderX = GetSystemMetricsForDpi(SM_CXFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                        int cornerX = borderX + MulDiv(8, dpi, 96);
                        int borderY = (std::max)(MulDiv(5, dpi, 96), GetSystemMetricsForDpi(SM_CYFRAME, dpi));
                        if (resizable && !IsZoomed(hwnd) && pt.y - wr.top < borderY) {
                            if (pt.x - wr.left < cornerX) return HTTOPLEFT;
                            if (wr.right - pt.x < cornerX) return HTTOPRIGHT;
                            return HTTOP;
                        }
                    }
                }
                return result;
            }
            break;
        case WM_SETFOCUS:
            if (win->Def().noActivate || win->Def().passThrough || IsBorderless(*win)) return 0;
            if (win->island && IsWindow(win->island)) SetFocus(win->island);
            return 0;
        case WM_SETTINGCHANGE:
        case WM_THEMECHANGED:
            UpdateFrameTheme(*win);
            ApplyBackdrop(*win);
            break;
        }
    }
    if (Handle(hwnd, message, wparam, lparam, result)) return result;
    return DefWindowProcW(hwnd, message, wparam, lparam);
}

inline void RegisterClassOnce() {
    static bool registered = false;
    if (registered) return;
    registered = true;
    WNDCLASSEXW type{sizeof(type)};
    type.lpfnWndProc = WindowProc;
    type.hInstance = GetModuleHandleW(nullptr);
    type.lpszClassName = kWindowClass;
    type.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    type.hIcon = LoadIconW(type.hInstance, MAKEINTRESOURCEW(1));
    type.hIconSm = type.hIcon;
    RegisterClassExW(&type);
    WNDCLASSEXW bar{sizeof(bar)};
    bar.style = CS_DBLCLKS;
    bar.lpfnWndProc = DragBarProc;
    bar.hInstance = type.hInstance;
    bar.lpszClassName = kDragBarClass;
    RegisterClassExW(&bar);
    WNDCLASSEXW edge{sizeof(edge)};
    edge.lpfnWndProc = ResizeEdgeProc;
    edge.hInstance = type.hInstance;
    edge.lpszClassName = kResizeEdgeClass;
    RegisterClassExW(&edge);
}
#endif

struct Instance {
    uint64_t generation = 0;
    std::string id;
    std::unordered_map<int, std::vector<Cell<Value>>> cells;
};

inline Instance DecodeInstance(Bytes const& bytes) {
    Reader reader(bytes);
    if (auto failure = Host::Status(bytes, reader)) throw Fault{failure->code, failure->message};
    Instance instance;
    instance.generation = reader.U64();
    instance.id = reader.Text();
    auto slots = reader.U32();
    for (uint32_t i = 0; i < slots; ++i) {
        auto session = static_cast<int>(reader.U32());
        auto const& def = app->catalog.sessions[session];
        std::vector<Cell<Value>> fields;
        for (auto const& field : def.fields) fields.emplace_back(Codec::Decode(field.second, app->catalog.types, reader));
        instance.cells[session] = std::move(fields);
    }
    return instance;
}

/// Set the outer size of a window, in device-independent pixels.
inline void SetOuterSize(Win& win, double width, double height) {
    auto scale = win.Scale();
    int w = static_cast<int>(std::lround(width * scale)), h = static_cast<int>(std::lround(height * scale));
#if BERN_WINUI
    // The window's own frame logic knows its extended title bar.
    win.window.AppWindow().Resize(winrt::Windows::Graphics::SizeInt32{w, h});
#else
    SetWindowPos(win.hwnd, nullptr, 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
#endif
}

/// Move a window, in device-independent pixels.
inline void SetPosition(Win& win, double x, double y) {
    auto scale = win.Scale();
    int px = static_cast<int>(std::lround(x * scale)), py = static_cast<int>(std::lround(y * scale));
#if BERN_WINUI
    win.window.AppWindow().Move(winrt::Windows::Graphics::PointInt32{px, py});
#else
    SetWindowPos(win.hwnd, nullptr, px, py, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
#endif
}

inline std::wstring ExeSiblingPath(std::wstring const& file) {
    if (file.empty()) return {};
    wchar_t exe[MAX_PATH];
    DWORD len = GetModuleFileNameW(nullptr, exe, MAX_PATH);
    std::wstring own(exe, len);
    return own.substr(0, own.find_last_of(L"\\/") + 1) + file;
}

inline std::string UnifiedLook(Win const& win);

inline bool HasDarkAppIcon() {
    static bool const has = FindResourceW(GetModuleHandleW(nullptr), MAKEINTRESOURCEW(4), RT_GROUP_ICON) != nullptr;
    return has;
}

inline int DefaultIconResource(bool dark) {
    return (dark && HasDarkAppIcon()) ? 4 : 1;
}

inline bool HasLightTitleBarIcon() {
    static bool const has = FindResourceW(GetModuleHandleW(nullptr), MAKEINTRESOURCEW(5), RT_GROUP_ICON) != nullptr;
    return has;
}

inline bool HasDarkTitleBarIcon() {
    static bool const has = FindResourceW(GetModuleHandleW(nullptr), MAKEINTRESOURCEW(6), RT_GROUP_ICON) != nullptr;
    return has;
}

inline int TitleBarIconResource(bool dark) {
    if (dark) {
        if (HasDarkTitleBarIcon()) return 6;
        if (HasLightTitleBarIcon()) return 5;
        return DefaultIconResource(true);
    }
    if (HasLightTitleBarIcon()) return 5;
    return DefaultIconResource(false);
}

inline bool TitleBarIsDark(Win const& win) {
    std::string mode = win.appearanceMode;
    if (win.covering.Peek() > 0) {
        if (!win.coverings.empty() && !win.coverings.back().appearance.empty()) mode = win.coverings.back().appearance;
    } else if (std::string under = UnifiedLook(win); !under.empty()) {
        mode = under;
    }
    return mode == "dark" ? true : mode == "light" ? false : (win.root && B::IsDark(win.root));
}

/// Extract the closest-size icon entry from an `.ico` file on disk (or
/// PE resource 1 / 4, or 5 / 6 for dedicated title-bar icons, when `file` is
/// empty) and apply it to the XAML title bar.
inline std::vector<uint8_t> ReadIconImageBytes(std::wstring const& file, int side, bool dark = false, bool titleBar = false) {
    std::vector<uint8_t> bytes;
    if (!file.empty()) {
        std::wstring path = ExeSiblingPath(file);
        std::vector<uint8_t> raw = B::FileBytes(path);
        if (raw.size() >= 6) {
            uint16_t count = static_cast<uint16_t>(raw[4] | (raw[5] << 8));
            size_t bestOff = 0, bestLen = 0;
            int bestDelta = (std::numeric_limits<int>::max)();
            size_t bestEntry = 0;
            for (uint16_t i = 0; i < count; ++i) {
                size_t pos = 6 + static_cast<size_t>(i) * 16;
                if (pos + 16 > raw.size()) break;
                int w = raw[pos] == 0 ? 256 : raw[pos];
                uint32_t len = raw[pos + 8] | (raw[pos + 9] << 8) | (raw[pos + 10] << 16) | (raw[pos + 11] << 24);
                uint32_t off = raw[pos + 12] | (raw[pos + 13] << 8) | (raw[pos + 14] << 16) | (raw[pos + 15] << 24);
                if (off + len > raw.size() || len == 0) continue;
                int delta = std::abs(w - side) + (w < side ? 1000 : 0);
                if (delta < bestDelta) {
                    bestDelta = delta;
                    bestOff = off;
                    bestLen = len;
                    bestEntry = pos;
                }
            }
            if (bestLen > 0) {
                static uint8_t const png[] = {0x89, 'P', 'N', 'G'};
                uint8_t const* data = raw.data() + bestOff;
                if (bestLen >= 4 && std::equal(png, png + 4, data)) {
                    bytes.assign(data, data + bestLen);
                } else {
                    auto put = [&bytes](uint32_t value, int length) {
                        for (int k = 0; k < length; ++k) bytes.push_back(static_cast<uint8_t>(value >> (8 * k)));
                    };
                    put(0, 2);
                    put(1, 2);
                    put(1, 2);
                    bytes.insert(bytes.end(), raw.data() + bestEntry, raw.data() + bestEntry + 8);
                    put(static_cast<uint32_t>(bestLen), 4);
                    put(22, 4);
                    bytes.insert(bytes.end(), data, data + bestLen);
                }
                return bytes;
            }
        }
    }
    auto instance = GetModuleHandleW(nullptr);
    int resId = titleBar ? TitleBarIconResource(dark) : DefaultIconResource(dark);
    HRSRC group = FindResourceW(instance, MAKEINTRESOURCEW(resId), RT_GROUP_ICON);
    if (!group) return {};
    auto directory = static_cast<PBYTE>(LockResource(LoadResource(instance, group)));
    int id = directory ? LookupIconIdFromDirectoryEx(directory, TRUE, side, side, LR_DEFAULTCOLOR) : 0;
    HRSRC entry = id ? FindResourceW(instance, MAKEINTRESOURCEW(id), RT_ICON) : nullptr;
    if (!entry) return {};
    auto data = static_cast<uint8_t const*>(LockResource(LoadResource(instance, entry)));
    auto size = SizeofResource(instance, entry);
    if (!data || size == 0) return {};
    static uint8_t const png[] = {0x89, 'P', 'N', 'G'};
    if (size >= 4 && std::equal(png, png + 4, data)) {
        bytes.assign(data, data + size);
    } else {
        int count = directory[4] | (directory[5] << 8);
        PBYTE found = nullptr;
        for (int i = 0; i < count && !found; ++i) {
            PBYTE one = directory + 6 + 14 * i;
            if ((one[12] | (one[13] << 8)) == id) found = one;
        }
        if (!found) return {};
        auto put = [&bytes](uint32_t value, int length) {
            for (int k = 0; k < length; ++k) bytes.push_back(static_cast<uint8_t>(value >> (8 * k)));
        };
        put(0, 2);    // reserved
        put(1, 2);    // icon
        put(1, 2);    // one image
        bytes.insert(bytes.end(), found, found + 8);
        put(size, 4);
        put(22, 4);   // the image follows the 6-byte header and the entry
        bytes.insert(bytes.end(), data, data + size);
    }
    return bytes;
}

inline bool IsWindowActiveNow(Win const& win) {
    if (win.closed) return false;
    if (win.focused) return true;
    if (!win.hwnd) return false;
    HWND fg = GetForegroundWindow();
    HWND active = GetActiveWindow();
    if (fg == win.hwnd || active == win.hwnd) return true;
#if BERN_WINUI
    if (win.imePopupHwnd && IsWindowVisible(win.imePopupHwnd)
        && (fg == win.imePopupHwnd || active == win.imePopupHwnd)) {
        return true;
    }
#endif
    return false;
}

#if BERN_WINUI
inline void DetachTitleBarActiveGuard(Win& win) {
    for (auto const& [weakGroup, token] : win.titleBarGuardTokens) {
        if (auto group = weakGroup.get()) {
            try {
                group.CurrentStateChanged(token);
            } catch (winrt::hresult_error const&) {
            }
        }
    }
    win.titleBarGuardTokens.clear();
    win.titleBarGuardRoot = nullptr;
}

/// Guard `TitleBar`'s template visual state groups against WinUI 3's internal
/// `InputActivationListener` reverting an active window's chrome back to
/// `*Deactivated` (microsoft-ui-xaml#12359) on startup, async activation
/// callbacks, or property/theme updates. Genuine deactivation still runs
/// untouched because `raw->focused` is cleared before WinUI processes
/// `WM_ACTIVATE(WA_INACTIVE)` and `Window::Activated(Deactivated)`.
inline void AttachTitleBarActiveGuard(Win& win) {
    if (win.closed || !win.titleBar) return;
    try {
        if (media::VisualTreeHelper::GetChildrenCount(win.titleBar) == 0) return;
        auto layoutRoot = media::VisualTreeHelper::GetChild(win.titleBar, 0).try_as<xaml::FrameworkElement>();
        if (!layoutRoot) return;
        if (auto existing = win.titleBarGuardRoot.get(); existing && existing == layoutRoot) return;
        DetachTitleBarActiveGuard(win);
        auto groups = xaml::VisualStateManager::GetVisualStateGroups(layoutRoot);
        if (!groups) return;
        Win* raw = &win;
        std::weak_ptr<bool> alive = win.life;
        for (auto const& group : groups) {
            if (!group) continue;
            bool hasDeactivated = false;
            if (auto states = group.States()) {
                for (auto const& state : states) {
                    if (!state) continue;
                    auto name = state.Name();
                    if (std::wstring_view(name).ends_with(L"Deactivated")) {
                        hasDeactivated = true;
                        break;
                    }
                }
            }
            if (!hasDeactivated) continue;
            auto token = group.CurrentStateChanged([raw, alive](auto&&, xaml::VisualStateChangedEventArgs const& args) {
                if (alive.expired() || raw->closed || !raw->titleBar || raw->syncingTitleBarActive) return;
                if (!raw->focused) return;
                try {
                    auto next = args.NewState();
                    if (!next) return;
                    auto name = next.Name();
                    if (std::wstring_view(name).ends_with(L"Deactivated")) {
                        SyncTitleBarActive(*raw, true);
                        if (!raw->titleBarActiveSyncQueued) {
                            raw->titleBarActiveSyncQueued = true;
                            Host::Post([raw, alive] {
                                if (alive.expired() || raw->closed) return;
                                raw->titleBarActiveSyncQueued = false;
                                if (raw->focused) SyncTitleBarActive(*raw, true);
                            });
                        }
                    }
                } catch (winrt::hresult_error const&) {
                }
            });
            win.titleBarGuardTokens.emplace_back(winrt::make_weak(group), token);
        }
        win.titleBarGuardRoot = winrt::make_weak(layoutRoot);
    } catch (winrt::hresult_error const&) {
    }
}

inline void SyncTitleBarActive(Win& win, bool active) {
    if (win.closed || !win.titleBar || win.syncingTitleBarActive) return;
    struct SyncGuard {
        bool& flag;
        explicit SyncGuard(bool& f) : flag(f) { flag = true; }
        ~SyncGuard() { flag = false; }
    } guard(win.syncingTitleBarActive);
    AttachTitleBarActiveGuard(win);
    try {
        auto bar = win.titleBar;
        if (bar.IconSource()) {
            xaml::VisualStateManager::GoToState(bar, active ? L"IconVisible" : L"IconDeactivated", false);
        }
        if (bar.LeftHeader()) {
            xaml::VisualStateManager::GoToState(bar, active ? L"LeftHeaderVisible" : L"LeftHeaderDeactivated", false);
        }
        if (bar.Content()) {
            xaml::VisualStateManager::GoToState(bar, active ? L"ContentVisible" : L"ContentDeactivated", false);
        }
        if (bar.RightHeader()) {
            xaml::VisualStateManager::GoToState(bar, active ? L"RightHeaderVisible" : L"RightHeaderDeactivated", false);
        }
        if (bar.IsPaneToggleButtonVisible()) {
            xaml::VisualStateManager::GoToState(bar, active ? L"PaneToggleButtonVisible" : L"PaneToggleButtonDeactivated", false);
        }
        if (bar.IsBackButtonVisible()) {
            xaml::VisualStateManager::GoToState(bar, active ? L"BackButtonVisible" : L"BackButtonDeactivated", false);
        }
        if (!bar.Title().empty()) {
            xaml::VisualStateManager::GoToState(bar, active ? L"TitleTextVisible" : L"TitleTextDeactivated", false);
        }
        if (!bar.Subtitle().empty()) {
            xaml::VisualStateManager::GoToState(bar, active ? L"SubtitleTextVisible" : L"SubtitleTextDeactivated", false);
        }
    } catch (winrt::hresult_error const&) {
    }
}

inline void FitTitleIcon(controls::TitleBar const& titleBar) {
    if (!titleBar) return;
    if (auto ts = titleBar.TemplateSettings()) {
        if (auto el = ts.IconElement()) {
            el.Width(16.0);
            el.Height(16.0);
        }
    }
}

inline winrt::fire_and_forget ShowTitleIcon(controls::TitleBar titleBar, int side, std::wstring file = {}, std::weak_ptr<Win> weakWin = {}, uint64_t generation = 0, bool dark = false) {
    auto bytes = ReadIconImageBytes(file, side, dark, true);
    if (bytes.empty()) co_return;
    try {
        winrt::Windows::Storage::Streams::InMemoryRandomAccessStream stream;
        winrt::Windows::Storage::Streams::DataWriter writer(stream);
        writer.WriteBytes(bytes);
        co_await writer.StoreAsync();
        if (auto win = weakWin.lock(); !win || win->closed || (generation != 0 && win->iconGeneration != generation)) co_return;
        writer.DetachStream();
        stream.Seek(0);
        media::Imaging::BitmapImage bitmap;
        bitmap.DecodePixelWidth(side);
        co_await bitmap.SetSourceAsync(stream);
        auto win = weakWin.lock();
        if (!win || win->closed || (generation != 0 && win->iconGeneration != generation)) co_return;
        controls::ImageIconSource icon;
        icon.ImageSource(bitmap);
        win->titleIcon = icon;
        if (!win->headerNames.Peek()) {
            titleBar.IconSource(icon);
            FitTitleIcon(titleBar);
            SyncTitleBarActive(*win, IsWindowActiveNow(*win));
        }
        Snapshot::Schedule();
    } catch (winrt::hresult_error const& error) {
        Report("title bar icon: " + Utf8(error.message()));
    }
}
#else
inline winrt::fire_and_forget ShowUnifiedTitleIcon(controls::Image iconImage, int side, std::wstring file = {}, std::weak_ptr<Win> weakWin = {}, uint64_t generation = 0, bool dark = false) {
    auto bytes = ReadIconImageBytes(file, side, dark, true);
    if (bytes.empty()) co_return;
    try {
        winrt::Windows::Storage::Streams::InMemoryRandomAccessStream stream;
        winrt::Windows::Storage::Streams::DataWriter writer(stream);
        writer.WriteBytes(bytes);
        co_await writer.StoreAsync();
        if (auto win = weakWin.lock(); !win || win->closed || (generation != 0 && win->iconGeneration != generation)) co_return;
        writer.DetachStream();
        stream.Seek(0);
        media::Imaging::BitmapImage bitmap;
        bitmap.DecodePixelWidth(side);
        co_await bitmap.SetSourceAsync(stream);
        auto win = weakWin.lock();
        if (!win || win->closed || (generation != 0 && win->iconGeneration != generation)) co_return;
        iconImage.Source(bitmap);
        iconImage.Visibility(win->headerNames.Peek() ? xaml::Visibility::Collapsed : xaml::Visibility::Visible);
        QueueDragBarSync(win.get());
        Snapshot::Schedule();
    } catch (winrt::hresult_error const& error) {
        Report("title bar icon: " + Utf8(error.message()));
    }
}
#endif

/// The application icon (resource 1, or resource 4 when dark and declared),
/// or the `.ico` `file` beside the executable, for the title bar, the taskbar
/// and Alt+Tab, at the sizes of the window's display.
inline void SetWindowIcons(Win& win, std::wstring const& file = {}) {
    if (!win.hwnd) return;
    win.iconFile = file;
    bool winDark = IsWindowDark(win);
    bool barDark = TitleBarIsDark(win);
    int resId = DefaultIconResource(winDark);
#if BERN_WINUI
    bool classicTitleBar = !win.titleBar && !IsBorderless(win);
#else
    bool classicTitleBar = !win.unifiedTitleIcon && !IsBorderless(win);
#endif
    int smallResId = classicTitleBar ? TitleBarIconResource(barDark) : resId;
    win.frameIconDark = file.empty() ? (winDark ? 1 : 0) : -1;
    win.titleIconDark = file.empty() ? (barDark ? 1 : 0) : -1;
    auto instance = GetModuleHandleW(nullptr);
    auto dpi = GetDpiForWindow(win.hwnd);
    std::wstring path = ExeSiblingPath(file);
    auto load = [&](int metric, int resourceId, bool& owned) {
        int side = GetSystemMetricsForDpi(metric, dpi ? dpi : 96);
        if (!path.empty()) {
            if (auto chosen = static_cast<HICON>(LoadImageW(nullptr, path.c_str(), IMAGE_ICON, side, side, LR_LOADFROMFILE))) {
                owned = true;
                return chosen;
            }
        }
        owned = false;
        return static_cast<HICON>(LoadImageW(instance, MAKEINTRESOURCEW(resourceId), IMAGE_ICON, side, side, LR_SHARED));
    };
    bool ownedBig = false, ownedSmall = false;
    HICON large = load(SM_CXICON, resId, ownedBig);
    HICON compact = load(SM_CXSMICON, smallResId, ownedSmall);
    HICON oldBig = win.bigIcon, oldSmall = win.smallIcon;
    win.bigIcon = ownedBig ? large : nullptr;
    win.smallIcon = ownedSmall ? compact : nullptr;
    if (large) SendMessageW(win.hwnd, WM_SETICON, ICON_BIG, reinterpret_cast<LPARAM>(large));
    if (compact) SendMessageW(win.hwnd, WM_SETICON, ICON_SMALL, reinterpret_cast<LPARAM>(compact));
#if BERN_WINUI
    if (win.window) {
        try {
            if (!path.empty() && ownedBig) {
                win.window.AppWindow().SetIcon(path);
            } else if (large) {
                win.window.AppWindow().SetIcon(winrt::Microsoft::UI::IconId{reinterpret_cast<uint64_t>(large)});
            }
        } catch (winrt::hresult_error const&) {
        }
    }
    if (win.titleBar) {
        std::weak_ptr<Win> weak;
        for (auto const& candidate : all) {
            if (candidate.get() == &win) { weak = candidate; break; }
        }
        ShowTitleIcon(win.titleBar, static_cast<int>(std::lround(16 * win.Scale())), file, weak, ++win.iconGeneration, barDark);
    }
#else
    if (win.unifiedTitleIcon) {
        std::weak_ptr<Win> weak;
        for (auto const& candidate : all) {
            if (candidate.get() == &win) { weak = candidate; break; }
        }
        ShowUnifiedTitleIcon(win.unifiedTitleIcon, static_cast<int>(std::lround(16 * win.Scale())), file, weak, ++win.iconGeneration, barDark);
    }
#endif
    if (oldBig && oldBig != large) DestroyIcon(oldBig);
    if (oldSmall && oldSmall != compact) DestroyIcon(oldSmall);
    if (win.Def().id == app->catalog.primary) StatusArea::SetAppIcon(file);
}

inline void SyncDarkWindowIcons(Win& win) {
    if (!win.hwnd || win.closed || win.initialChromePending || !win.iconFile.empty()) return;
    bool hasDarkApp = HasDarkAppIcon();
    bool hasDarkTitle = HasDarkTitleBarIcon();
    if (!hasDarkApp && !hasDarkTitle) return;
    bool winDark = IsWindowDark(win);
    bool barDark = TitleBarIsDark(win);
    int wantWin = winDark ? 1 : 0;
    int wantBar = barDark ? 1 : 0;
#if BERN_WINUI
    bool classicTitleBar = !win.titleBar && !IsBorderless(win);
#else
    bool classicTitleBar = !win.unifiedTitleIcon && !IsBorderless(win);
#endif
    if ((hasDarkApp && win.frameIconDark != wantWin) || (classicTitleBar && hasDarkTitle && win.titleIconDark != wantBar)) {
        SetWindowIcons(win, win.iconFile);
        return;
    }
    if (win.titleIconDark == wantBar) return;
    win.titleIconDark = wantBar;
#if BERN_WINUI
    if (win.titleBar) {
        std::weak_ptr<Win> weak;
        for (auto const& candidate : all) {
            if (candidate.get() == &win) { weak = candidate; break; }
        }
        ShowTitleIcon(win.titleBar, static_cast<int>(std::lround(16 * win.Scale())), win.iconFile, weak, ++win.iconGeneration, barDark);
    }
#else
    if (win.unifiedTitleIcon) {
        std::weak_ptr<Win> weak;
        for (auto const& candidate : all) {
            if (candidate.get() == &win) { weak = candidate; break; }
        }
        ShowUnifiedTitleIcon(win.unifiedTitleIcon, static_cast<int>(std::lround(16 * win.Scale())), win.iconFile, weak, ++win.iconGeneration, barDark);
    }
#endif
}

#if BERN_WINUI
/// The title bar keeps the room of the system menu and the caption buttons
/// in the first and last columns of its template. WinUI sizes them with the
/// insets in pixels as if they were units, which at other scales than 100 %
/// moves what stands in the title bar away from the caption buttons; they
/// are set again in units after each layout that changes them. `fitted` is
/// what they were set to, and at which scale: every layout of the window
/// comes here, a resizing column every frame, and only when the title bar
/// has set its own widths or the scale has changed are the insets asked
/// for again.
inline void FitTitleBarInsets(Win& win) {
    auto const& titleBar = win.titleBar;
    auto const& window = win.window;
    auto& fitted = win.titleBarInsets;
    if (!titleBar || !window || !titleBar.XamlRoot() || media::VisualTreeHelper::GetChildrenCount(titleBar) == 0) return;
    if (titleBar.Visibility() != xaml::Visibility::Visible) return;
    auto grid = media::VisualTreeHelper::GetChild(titleBar, 0).try_as<controls::Grid>();
    if (!grid) return;
    auto columns = grid.ColumnDefinitions();
    uint32_t count = columns.Size();
    if (count < 2) return;
    double scale = titleBar.XamlRoot().RasterizationScale();
    if (scale <= 0) return;
    auto first = columns.GetAt(0), last = columns.GetAt(count - 1);
    if (first.Width().Value == fitted[0] && last.Width().Value == fitted[1] && scale == fitted[2]) return;
    auto bar = window.AppWindow().TitleBar();
    double left = bar.LeftInset() / scale;
    double right = bar.RightInset() / scale;
    // Without caption buttons, as the window leaves the full screen or an
    // immersive page, there are no insets yet: keep the current widths and
    // ask again once the buttons are back.
    if (left + right <= 0) {
        fitted = {-1, -1, 0};
        return;
    }
    auto fit = [](controls::ColumnDefinition const& column, double width) {
        auto current = column.Width();
        if (current.GridUnitType == xaml::GridUnitType::Pixel && std::abs(current.Value - width) > 0.5)
            column.Width(xaml::GridLength{width, xaml::GridUnitType::Pixel});
    };
    fit(first, left);
    fit(last, right);
    fitted = {first.Width().Value, last.Width().Value, scale};
    win.cachedRightInsetDip = right;
    win.cachedRightInsetScale = scale;
    win.cachedRightInsetWidth = win.width;
    if (std::abs(win.rightInset.Peek() - right) > 0.5) win.rightInset.Set(right);
    double height = titleBar.ActualHeight();
    if (height > 0 && std::abs(win.captionHeight.Peek() - height) > 0.5) win.captionHeight.Set(height);
    QueueTitleBarPassthrough(&win);
}
#endif

/// The failure bar at the bottom of a window.
inline xaml::FrameworkElement MakeFailures(Win& win) {
#if BERN_WINUI
    controls::InfoBar bar;
    bar.Severity(controls::InfoBarSeverity::Error);
    bar.IsOpen(false);
    bar.Margin(xaml::Thickness{12, 0, 12, 12});
    bar.VerticalAlignment(xaml::VerticalAlignment::Bottom);
    return bar;
#else
    controls::Border bar;
    bar.Margin(xaml::Thickness{12, 0, 12, 12});
    bar.Padding(xaml::Thickness{12, 10, 12, 10});
    bar.VerticalAlignment(xaml::VerticalAlignment::Bottom);
    bar.Visibility(xaml::Visibility::Collapsed);
    if (auto style = Styles::Themed(L"Border", {{L"Background", L"SystemControlBackgroundChromeMediumLowBrush"}, {L"BorderBrush", Keys::Critical}}))
        bar.Style(style);
    bar.BorderThickness(xaml::Thickness{1, 1, 1, 1});
    controls::Grid line;
    line.ColumnSpacing(10);
    line.ColumnDefinitions().Append(Column(AutoLength()));
    line.ColumnDefinitions().Append(Column(Star()));
    line.ColumnDefinitions().Append(Column(AutoLength()));
    auto icon = Icons::Icon("exclamationmark.triangle");
    if (auto style = Styles::Themed(L"FontIcon", {{L"Foreground", Keys::Critical}})) icon.Style(style);
    icon.VerticalAlignment(xaml::VerticalAlignment::Center);
    line.Children().Append(icon);
    controls::TextBlock text;
    text.TextWrapping(xaml::TextWrapping::Wrap);
    text.VerticalAlignment(xaml::VerticalAlignment::Center);
    controls::Grid::SetColumn(text, 1);
    line.Children().Append(text);
    controls::Button dismiss;
    dismiss.Content(Icons::Icon("xmark", 12));
    Styles::MakeSubtle(dismiss);
    dismiss.Click([bar](auto&&, auto&&) { bar.Visibility(xaml::Visibility::Collapsed); });
    controls::Grid::SetColumn(dismiss, 2);
    line.Children().Append(dismiss);
    bar.Child(line);
    win.failureText = text;
    return bar;
#endif
}

/// The layout size of a width by the breakpoints of `[layouts]`.
inline std::string SizeOf(double width) {
    auto const& catalog = app->catalog;
    if (width < catalog.compactBelow.value_or(0)) return "compact";
    if (catalog.mediumBelow && width < *catalog.mediumBelow) return "medium";
    if (!catalog.expandedBelow || width < *catalog.expandedBelow) return "expanded";
    return "large";
}

/// Until a window is laid out, `window.compact` and its siblings follow
/// the size it opens at, so its first content is already built for that
/// size.
inline void SizeBeforeLayout(Win& win, double width, double height) {
    win.width = width;
    win.size.Set(SizeOf(width));
    win.isShort.Set(height < app->catalog.compactBelow.value_or(0));
}

#if BERN_WINUI
inline constexpr double kImmersiveDragHeight = 32;
inline wchar_t const* const kCursorShieldClass = L"BernCursorShield";

inline void HideCursorShield(Win& win, bool refreshAtPointer) {
    if (!win.cursorShield || !IsWindowVisible(win.cursorShield)) return;
    ShowWindow(win.cursorShield, SW_HIDE);
    if (refreshAtPointer && win.hwnd) {
        POINT pt{};
        RECT wr{};
        if (GetCursorPos(&pt) && GetWindowRect(win.hwnd, &wr) && PtInRect(&wr, pt)) {
            SetCursor(LoadCursorW(nullptr, IDC_ARROW));
            SetCursorPos(pt.x, pt.y);
        }
    }
}

/// Invisible Win32 child surface (`WS_EX_NOREDIRECTIONBITMAP`) shown only
/// while an immersive window is idle. Windows App SDK 2.x resets XAML
/// `ProtectedCursor` / `InputPointerSource::Cursor` back to `IDC_ARROW` on
/// layout/visual commits (`microsoft-ui-xaml#11543`, `#11204`); handling
/// `WM_SETCURSOR -> SetCursor(nullptr)` on a native child HWND keeps the OS
/// cursor genuinely hidden without flicker while forwarding clicks, wheel
/// turns and motion straight back to WinUI.
inline LRESULT CALLBACK CursorShieldProc(HWND shield, UINT message, WPARAM wparam, LPARAM lparam) {
    HWND parent = GetParent(shield);
    auto win = parent ? OfHwnd(parent) : nullptr;
    switch (message) {
    case WM_MOUSEACTIVATE:
        return MA_NOACTIVATE;
    case WM_SETCURSOR:
        SetCursor(nullptr);
        return TRUE;
    case WM_MOUSEMOVE: {
        TRACKMOUSEEVENT tme{sizeof(tme), TME_LEAVE, shield, 0};
        TrackMouseEvent(&tme);
        POINT now{};
        if (win && GetCursorPos(&now) && (now.x != win->cursorShieldOrigin.x || now.y != win->cursorShieldOrigin.y)) {
            HideCursorShield(*win, false);
            SetCursor(LoadCursorW(nullptr, IDC_ARROW));
            POINT client = now;
            if (win->hwnd && ScreenToClient(win->hwnd, &client)) {
                double scale = win->Scale();
                if (scale > 0) {
                    win->mouse = Win::Mouse::At;
                    win->mousePoint = {static_cast<float>(client.x / scale), static_cast<float>(client.y / scale)};
                }
            }
            if (win->idleRest) win->idleRest();
        }
        return 0;
    }
    case WM_MOUSELEAVE: {
        POINT now{};
        RECT sr{};
        if (win && GetCursorPos(&now) && GetWindowRect(shield, &sr) && !PtInRect(&sr, now)) {
            HideCursorShield(*win, false);
            RECT wr{};
            if (!win->hwnd || !GetWindowRect(win->hwnd, &wr) || !PtInRect(&wr, now)) {
                win->mouse = Win::Mouse::Outside;
            }
            if (win->idleRest) win->idleRest();
        }
        return 0;
    }
    case WM_LBUTTONDOWN:
    case WM_RBUTTONDOWN:
    case WM_MBUTTONDOWN:
    case WM_XBUTTONDOWN: {
        if (win) HideCursorShield(*win, false);
        else ShowWindow(shield, SW_HIDE);
        SetCursor(LoadCursorW(nullptr, IDC_ARROW));
        DWORD vk = VK_LBUTTON, downFlag = MOUSEEVENTF_LEFTDOWN, upFlag = MOUSEEVENTF_LEFTUP, data = 0;
        if (message == WM_RBUTTONDOWN) {
            vk = VK_RBUTTON;
            downFlag = MOUSEEVENTF_RIGHTDOWN;
            upFlag = MOUSEEVENTF_RIGHTUP;
        } else if (message == WM_MBUTTONDOWN) {
            vk = VK_MBUTTON;
            downFlag = MOUSEEVENTF_MIDDLEDOWN;
            upFlag = MOUSEEVENTF_MIDDLEUP;
        } else if (message == WM_XBUTTONDOWN) {
            WORD xbtn = GET_XBUTTON_WPARAM(wparam);
            vk = (xbtn == XBUTTON2) ? VK_XBUTTON2 : VK_XBUTTON1;
            downFlag = MOUSEEVENTF_XDOWN;
            upFlag = MOUSEEVENTF_XUP;
            data = xbtn;
        }
        INPUT seq[2]{};
        seq[0].type = INPUT_MOUSE;
        seq[1].type = INPUT_MOUSE;
        seq[0].mi.mouseData = data;
        seq[1].mi.mouseData = data;
        if (GetAsyncKeyState(vk) & 0x8000) {
            // Physical button is still held: release the hidden shield's press
            // and press through to the WinUI surface underneath until release.
            seq[0].mi.dwFlags = upFlag;
            seq[1].mi.dwFlags = downFlag;
        } else {
            seq[0].mi.dwFlags = downFlag;
            seq[1].mi.dwFlags = upFlag;
        }
        SendInput(2, seq, sizeof(INPUT));
        return 0;
    }
    case WM_MOUSEWHEEL:
    case WM_MOUSEHWHEEL: {
        if (win) HideCursorShield(*win, false);
        else ShowWindow(shield, SW_HIDE);
        SetCursor(LoadCursorW(nullptr, IDC_ARROW));
        HWND target = GetFocus();
        if (!target || (parent && GetAncestor(target, GA_ROOT) != parent)) target = parent;
        if (target) PostMessageW(target, message, wparam, lparam);
        if (win && win->idleRest) win->idleRest();
        return 0;
    }
    }
    return DefWindowProcW(shield, message, wparam, lparam);
}

inline void RegisterCursorShieldOnce() {
    static bool registered = false;
    if (registered) return;
    registered = true;
    WNDCLASSEXW cls{sizeof(cls)};
    cls.lpfnWndProc = CursorShieldProc;
    cls.hInstance = GetModuleHandleW(nullptr);
    cls.lpszClassName = kCursorShieldClass;
    RegisterClassExW(&cls);
}

inline void SyncIdleCursor(Win& win) {
    bool hide = !win.closed && !win.owner && win.focused && !win.movingOrSizing && win.immersive.Peek() && win.idle.Peek()
        && win.mouse != Win::Mouse::Outside && win.hwnd && win.root && win.root.XamlRoot()
        && !(GetAsyncKeyState(VK_LBUTTON) & 0x8000) && !(GetAsyncKeyState(VK_RBUTTON) & 0x8000)
        && !(GetAsyncKeyState(VK_MBUTTON) & 0x8000) && !(GetAsyncKeyState(VK_XBUTTON1) & 0x8000)
        && !(GetAsyncKeyState(VK_XBUTTON2) & 0x8000);
    if (hide) {
        try {
            if (media::VisualTreeHelper::GetOpenPopupsForXamlRoot(win.root.XamlRoot()).Size() > 0) hide = false;
        } catch (winrt::hresult_error const&) {
        }
    }
    if (!hide) {
        HideCursorShield(win, true);
        return;
    }
    RECT client{};
    if (!GetClientRect(win.hwnd, &client)) return;
    int topInset = (!win.fullscreen.Peek() && win.chromeHidden) ? static_cast<int>(std::lround(kImmersiveDragHeight * win.Scale())) : 0;
    int width = (std::max)(0, static_cast<int>(client.right - client.left));
    int height = (std::max)(0, static_cast<int>(client.bottom - client.top - topInset));
    if (width <= 0 || height <= 0) {
        HideCursorShield(win, true);
        return;
    }
    if (!win.cursorShield) {
        RegisterCursorShieldOnce();
        win.cursorShield = CreateWindowExW(WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE, kCursorShieldClass, L"",
            WS_CHILD, 0, topInset, width, height, win.hwnd, nullptr, GetModuleHandleW(nullptr), nullptr);
        if (!win.cursorShield) return;
        SetLayeredWindowAttributes(win.cursorShield, 0, 255, LWA_ALPHA);
    }
    bool wasVisible = IsWindowVisible(win.cursorShield) != 0;
    if (!wasVisible) GetCursorPos(&win.cursorShieldOrigin);
    SetWindowPos(win.cursorShield, HWND_TOP, 0, topInset, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    if (!wasVisible) {
        POINT pt = win.cursorShieldOrigin;
        RECT sr{};
        if (GetForegroundWindow() == win.hwnd && GetWindowRect(win.cursorShield, &sr) && PtInRect(&sr, pt)) {
            SetCursorPos(pt.x, pt.y);
        }
    }
}
#else
/// Whether the system XAML front end has hidden the Win32 cursor.
inline bool cursorHidden = false;

inline void HideCursor(bool hide) {
    if (hide == cursorHidden) return;
    cursorHidden = hide;
    if (hide) {
        while (ShowCursor(FALSE) >= 0) {
        }
    } else {
        while (ShowCursor(TRUE) < 0) {
        }
    }
}
#endif

/// Whether `element` is on screen in `win`: loaded, and visible with every
/// element around it up to the window's content.
inline bool OnScreen(Win const& win, xaml::UIElement const& element) {
    auto framework = element.try_as<xaml::FrameworkElement>();
    if (framework && !framework.IsLoaded()) return false;
    for (xaml::DependencyObject node = element; node; node = media::VisualTreeHelper::GetParent(node)) {
        if (auto shown = node.try_as<xaml::UIElement>(); shown && shown.Visibility() != xaml::Visibility::Visible) return false;
        if (node == win.root) return true;
    }
    return false;
}

#if BERN_WINUI
/// Fallback trailing caption-button strip width in DIPs when WinUI has not
/// reported `RightInset()` yet: settings and utility windows carry only the
/// close button (1 button); regular windows carry minimize/maximize/close (3).
inline double FallbackCaptionRightInsetDip(Win const& win) {
    auto const& def = win.Def();
    return (def.settings || def.utility) ? kTitleBarButtonWidth : (kTitleBarButtonWidth * 3.0);
}

/// Whether `pt` (in `win.root` DIP coordinates) lies inside the native
/// trailing caption-button strip (minimize / maximize / close) while window
/// chrome is visible.
inline bool IsPointInCaptionButtons(Win const& win, winrt::Windows::Foundation::Point const& pt) {
    if (win.closed || win.owner || IsBorderless(win) || win.fullscreen.Peek() || win.chromeHidden || !win.root) return false;
    double rootW = win.root.ActualWidth();
    if (rootW <= 0) return false;
    double rightInset = win.rightInset.Peek();
    if (rightInset <= 0) rightInset = FallbackCaptionRightInsetDip(win);
    double captionH = win.captionHeight.Peek();
    if (captionH <= 0) captionH = kTitleBarButtonHeight;
    return pt.Y >= 0.0 && pt.Y < captionH && pt.X >= rootW - rightInset && pt.X <= rootW;
}
#endif

/// How long the window waits before it rests: `seconds`; with `idle_area`s
/// on screen and a mouse, the seconds of the area under the mouse, none
/// while it is over another part of the window, and `seconds` again once it
/// has left the window: a mouse elsewhere on the screen keeps no controls
/// up.
inline std::optional<double> IdleWait(Win const& win, double seconds) {
    std::vector<std::pair<xaml::UIElement, double>> areas;
    for (auto const& [weak, wait] : win.idleAreas)
        if (auto area = weak.get(); area && OnScreen(win, area)) areas.emplace_back(area, wait);
    if (areas.empty()) return seconds;
#if BERN_WINUI
    // Keep window chrome awake while the pointer rests on the native caption
    // buttons (their non-client host is invisible to XAML hit testing, so
    // `FindElementsInHostCoordinates` would fall through to an underlying
    // full-window `idle_area`).
    if (win.mouse == Win::Mouse::At && IsPointInCaptionButtons(win, win.mousePoint)) return std::nullopt;
    if (win.hwnd) {
        POINT cursor{};
        if (GetCursorPos(&cursor)) {
            HWND hit = WindowFromPoint(cursor);
            if (hit && (hit == win.hwnd || GetAncestor(hit, GA_ROOT) == win.hwnd) && ScreenToClient(win.hwnd, &cursor)) {
                double scale = (win.root && win.root.XamlRoot() && win.root.XamlRoot().RasterizationScale() > 0)
                    ? win.root.XamlRoot().RasterizationScale()
                    : win.Scale();
                if (scale > 0) {
                    winrt::Windows::Foundation::Point pt{
                        static_cast<float>(cursor.x / scale),
                        static_cast<float>(cursor.y / scale),
                    };
                    if (IsPointInCaptionButtons(win, pt)) return std::nullopt;
                }
            }
        }
    }
#endif
    if (win.mouse == Win::Mouse::Unknown || win.mouse == Win::Mouse::Outside) return seconds;
    // What takes the mouse there, topmost first: a control standing over
    // an area takes it off the area.
    try {
        auto hits = media::VisualTreeHelper::FindElementsInHostCoordinates(win.mousePoint, win.root).First();
        if (!hits.HasCurrent()) return std::nullopt;
        for (xaml::DependencyObject node = hits.Current(); node; node = media::VisualTreeHelper::GetParent(node))
            for (auto const& [area, wait] : areas)
                if (node == area) return wait;
    } catch (winrt::hresult_error const&) {
    }
    return std::nullopt;
}

/// `window.idle`: true after `seconds` without pointer, wheel or key input
/// in the window, and false at the next input; the keys of shortcuts with
/// `quiet` are no input. With `idle_area`s on screen
/// a mouse counts only while it rests over one, for that area's seconds:
/// elsewhere in the window the window stays awake; outside it, it rests
/// after `seconds`.
inline void TrackIdle(std::shared_ptr<Win> const& win, double seconds, std::function<bool()> enabled = nullptr) {
    auto generation = std::make_shared<int64_t>(0);
    auto on = std::make_shared<bool>(true);
    std::weak_ptr<Win> weak = win;
    auto rest = [weak, generation, seconds, on] {
        auto win = weak.lock();
        if (!win) return;
        if (win->idle.Peek()) {
            win->idle.Set(false);
            Snapshot::Schedule();
        }
        auto mine = ++*generation;
        // Switched off (`idle_enabled`), the window stays awake.
        if (!*on) return;
        auto wait = IdleWait(*win, seconds);
        if (!wait) return;
        Host::After(std::chrono::milliseconds(static_cast<int64_t>(*wait * 1000)), [weak, generation, mine, seconds] {
            // Waking the window can show controls under a still mouse: it
            // rests only if the mouse is over an area still, with no popup
            // or text editor open.
            if (auto win = weak.lock(); win && *generation == mine && IdleWait(*win, seconds)) {
                bool blocked = false;
                if (win->root && win->root.XamlRoot()) {
                    auto xamlRoot = win->root.XamlRoot();
                    if (media::VisualTreeHelper::GetOpenPopupsForXamlRoot(xamlRoot).Size() > 0) {
                        blocked = true;
                    } else {
                        auto focused = xaml::Input::FocusManager::GetFocusedElement(xamlRoot);
                        if (focused && (focused.try_as<controls::TextBox>() || focused.try_as<controls::PasswordBox>())) {
                            blocked = true;
                        }
                    }
                }
                if (blocked) {
                    if (win->idleRest) win->idleRest();
                    return;
                }
                win->idle.Set(true);
                Snapshot::Schedule();
            }
        });
    };
    auto root = win->root;
    using PointerHandler = xaml::Input::PointerEventHandler;
    // A mouse's place is known before the input that wakes the window
    // counts; `idle_area`s go by it.
    auto place = [weak](xaml::Input::PointerRoutedEventArgs const& args) {
        auto win = weak.lock();
        if (!win) return;
        if (args.Pointer().PointerDeviceType() != PointerKind::Mouse) {
            win->mouse = Win::Mouse::Unknown;
            return;
        }
        win->mouse = Win::Mouse::At;
        win->mousePoint = args.GetCurrentPoint(nullptr).Position();
    };
    // Only a pointer that really moved counts: a window whose frame changes,
    // as an immersive one's does, gets moves where the pointer stayed.
    auto last = std::make_shared<POINT>();
    GetCursorPos(last.get());
    root.AddHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(PointerHandler([rest, last, place, weak](auto&&, auto&& args) {
        place(args);
        POINT now{};
        GetCursorPos(&now);
        if (now.x == last->x && now.y == last->y) {
#if BERN_WINUI
            // The layout can replace the hovered element without moving the mouse.
            if (auto win = weak.lock()) SyncIdleCursor(*win);
#endif
            return;
        }
        *last = now;
        rest();
    })), true);
#if BERN_WINUI
    root.AddHandler(xaml::UIElement::PointerEnteredEvent(), winrt::box_value(PointerHandler([place, weak](auto&&, auto&& args) {
        if (args.Pointer().PointerDeviceType() != PointerKind::Mouse) return;
        place(args);
        if (auto win = weak.lock()) SyncIdleCursor(*win);
    })), true);
    // A drag can outlast the idle delay. Start a fresh count on release.
    root.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(PointerHandler([rest, place](auto&&, auto&& args) {
        place(args);
        rest();
    })), true);
#endif
    root.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(PointerHandler([rest, place](auto&&, auto&& args) {
        place(args);
        rest();
    })), true);
    root.AddHandler(xaml::UIElement::PointerWheelChangedEvent(), winrt::box_value(PointerHandler([rest](auto&&, auto&&) { rest(); })), true);
    // A mouse leaving the window rests nowhere. The content also hears the
    // exits of its parts, so only a mouse outside it counts.
    root.AddHandler(xaml::UIElement::PointerExitedEvent(), winrt::box_value(PointerHandler([weak, rest](auto&& sender, auto&& args) {
        auto win = weak.lock();
        auto content = sender.try_as<xaml::FrameworkElement>();
        if (!win || !content || args.Pointer().PointerDeviceType() != PointerKind::Mouse) return;
        auto at = args.GetCurrentPoint(content).Position();
        if (at.X >= 0 && at.Y >= 0 && at.X < content.ActualWidth() && at.Y < content.ActualHeight()) return;
        win->mouse = Win::Mouse::Outside;
#if BERN_WINUI
        SyncIdleCursor(*win);
#endif
        rest();
    })), true);
    root.AddHandler(xaml::UIElement::KeyDownEvent(), winrt::box_value(xaml::Input::KeyEventHandler([rest, weak](auto&&, xaml::Input::KeyRoutedEventArgs const& args) {
        // The key of a `quiet` shortcut that just ran — and a bare modifier
        // pressed for an enabled modified `quiet` shortcut — is no input.
        if (auto win = weak.lock()) {
            bool consumed = win->quietKeyConsumed && *win->quietKeyConsumed == args.Key();
            win->quietKeyConsumed.reset();
            if (consumed) return;
            using winrt::Windows::System::VirtualKey;
            using winrt::Windows::System::VirtualKeyModifiers;
            auto modifier = VirtualKeyModifiers::None;
            switch (args.Key()) {
            case VirtualKey::Control:
            case VirtualKey::LeftControl:
            case VirtualKey::RightControl: modifier = VirtualKeyModifiers::Control; break;
            case VirtualKey::Menu:
            case VirtualKey::LeftMenu:
            case VirtualKey::RightMenu: modifier = VirtualKeyModifiers::Menu; break;
            case VirtualKey::Shift:
            case VirtualKey::LeftShift:
            case VirtualKey::RightShift: modifier = VirtualKeyModifiers::Shift; break;
            default: break;
            }
            if (modifier != VirtualKeyModifiers::None && !B::shortcutRecording && GetKeyState(VK_LWIN) >= 0 && GetKeyState(VK_RWIN) >= 0) {
                for (auto const& quiet : win->quietKeys)
                    if ((quiet->modifiers & modifier) != VirtualKeyModifiers::None && quiet->enabled()) return;
            }
            // Direct `KeyDown` hold shortcuts run after `TrackIdle`: match them here.
            if (!B::shortcutRecording && GetKeyState(VK_LWIN) >= 0 && GetKeyState(VK_RWIN) >= 0) {
                auto held = B::HeldModifiers();
                for (auto const& quiet : win->quietKeys)
                    if (quiet->direct && quiet->key == args.Key() && quiet->modifiers == held && quiet->enabled()) return;
            }
        }
        rest();
    })), true);
    win->idleRest = rest;
    if (enabled) {
        // Switched on again, the count starts over; unrelated updates on the
        // same reactive cell must not wake the window while the value holds.
        auto initialized = std::make_shared<bool>(false);
        Reactive::Run([enabled, on, initialized, rest] {
            bool now = enabled();
            Reactive::Untrack([&] {
                if (*initialized && *on == now) return 0;
                *initialized = true;
                *on = now;
                rest();
                return 0;
            });
        });
    } else {
        rest();
    }
}

/// The topmost visible covering layer's root element, if any.
inline xaml::UIElement TopCoveringRoot(Win const& win) {
    for (auto it = win.coverings.rbegin(); it != win.coverings.rend(); ++it) {
        auto elem = it->root.get();
        if (!elem) continue;
        auto fe = elem.try_as<xaml::FrameworkElement>();
        if (fe && (!fe.IsLoaded() || fe.Visibility() != xaml::Visibility::Visible || fe.Opacity() <= 0.01 || !fe.IsHitTestVisible())) continue;
        if (auto control = elem.try_as<controls::Control>(); control && !control.IsEnabled()) continue;
        return elem;
    }
    return nullptr;
}

#if BERN_WINUI
/// Over a layer under the bars that is a page over the window, only the
/// caption buttons stay, as macOS keeps only its window buttons: the title
/// bar's icon, title and pane button fade out, and the bar still moves the
/// window while interactive top-bar controls pass through via
/// `InputNonClientPointerSource`.
inline void ShowTitleBarContent(controls::TitleBar const& bar, bool shown) {
    double opacity = shown ? 1.0 : 0.0;
    if (bar.Opacity() != opacity) bar.Opacity(opacity);
    if (bar.IsHitTestVisible() != shown) bar.IsHitTestVisible(shown);
    bool wantPane = shown && bar.Resources().HasKey(winrt::box_value(L"bern.paneToggle"));
    if (bar.IsPaneToggleButtonVisible() != wantPane) bar.IsPaneToggleButtonVisible(wantPane);
}

inline void QueueTitleBarCaptionRestore(Win& win);

/// Keep interactive controls overlapping the top title-bar strip clickable
/// while a covering `under_bars` page is shown, leaving empty space around
/// them draggable as the window's title bar.
inline void SyncTitleBarPassthrough(Win& win) {
    if (win.closed || !win.window || win.owner) return;
    try {
        auto source = winrt::Microsoft::UI::Input::InputNonClientPointerSource::GetForWindowId(win.window.AppWindow().Id());
        bool active = win.covering.Peek() > 0 && !win.chromeHidden && !win.fullscreen.Peek() && win.titleBar && win.host && win.root && win.root.XamlRoot();
        if (!active) {
            bool cleared = false;
            if (!win.passthroughRects.empty()) {
                win.passthroughRects.clear();
                if (!win.chromeHidden) {
                    source.ClearRegionRects(winrt::Microsoft::UI::Input::NonClientRegionKind::Passthrough);
                }
                cleared = true;
            }
            if (win.coveringCaptionSet) {
                win.coveringCaptionSet = false;
                win.coveringCaptionRect = {};
                if (!win.chromeHidden) {
                    source.ClearRegionRects(winrt::Microsoft::UI::Input::NonClientRegionKind::Caption);
                }
                cleared = true;
            }
            if (cleared && !win.chromeHidden && !win.fullscreen.Peek()) {
                QueueTitleBarCaptionRestore(win);
            }
            return;
        }
        double scale = win.root.XamlRoot().RasterizationScale();
        double rootW = win.root.ActualWidth();
        if (scale <= 0 || rootW <= 0) return;
        double barH = win.titleBar.ActualHeight();
        if (barH <= 0) barH = 48.0;
        // Never allow passthrough rects to overlap the native caption buttons
        // or extend below the title-bar strip.
        auto appBar = win.window.AppWindow().TitleBar();
        int32_t leftInsetPx = (std::max)(0, appBar.LeftInset());
        int32_t rightInsetPx = appBar.RightInset();
        if (rightInsetPx <= 0) {
            double fallbackRight = win.rightInset.Peek();
            if (fallbackRight <= 0) fallbackRight = FallbackCaptionRightInsetDip(win);
            rightInsetPx = static_cast<int32_t>(std::ceil(fallbackRight * scale));
        }
        int32_t clientWidthPx = static_cast<int32_t>(std::floor(rootW * scale));
        int32_t maxXPx = (std::max)(leftInsetPx, clientWidthPx - rightInsetPx);
        int32_t maxYPx = static_cast<int32_t>(std::ceil(barH * scale));
        // Maintain an explicit non-client Caption region across the covering
        // title-bar strip (strictly excluding the trailing native caption
        // buttons) so waking from immersive hide or disabling
        // `AutoRefreshDragRegions` keeps the strip draggable without letting
        // clicks fall through to a full-window button underneath.
        winrt::Windows::Graphics::RectInt32 captionRect{
            leftInsetPx,
            0,
            (std::max)(0, maxXPx - leftInsetPx),
            (std::max)(0, maxYPx),
        };
        bool captionChanged = !win.coveringCaptionSet
            || win.coveringCaptionRect.X != captionRect.X
            || win.coveringCaptionRect.Y != captionRect.Y
            || win.coveringCaptionRect.Width != captionRect.Width
            || win.coveringCaptionRect.Height != captionRect.Height;
        if (captionChanged) {
            win.coveringCaptionSet = true;
            win.coveringCaptionRect = captionRect;
            if (captionRect.Width > 0 && captionRect.Height > 0) {
                source.SetRegionRects(
                    winrt::Microsoft::UI::Input::NonClientRegionKind::Caption,
                    winrt::array_view<winrt::Windows::Graphics::RectInt32 const>(&captionRect, 1));
            } else {
                source.ClearRegionRects(winrt::Microsoft::UI::Input::NonClientRegionKind::Caption);
            }
        }
        std::vector<winrt::Windows::Graphics::RectInt32> rects;
        std::function<void(xaml::DependencyObject const&)> walk = [&](xaml::DependencyObject const& node) {
            if (!node) return;
            if (auto control = node.try_as<controls::Control>(); control && !control.IsEnabled()) return;
            auto fe = node.try_as<xaml::FrameworkElement>();
            if (fe && (fe.Visibility() != xaml::Visibility::Visible || fe.Opacity() <= 0.01 || !fe.IsHitTestVisible())) return;
            if (fe) {
                double w = fe.ActualWidth(), h = fe.ActualHeight();
                if (w > 0 && h > 0) {
                    bool interactive = fe.try_as<controls::Primitives::ButtonBase>() || fe.try_as<controls::AutoSuggestBox>()
                        || fe.try_as<controls::TextBox>() || fe.try_as<controls::PasswordBox>() || fe.try_as<controls::ComboBox>()
                        || fe.try_as<controls::Primitives::RangeBase>() || fe.try_as<controls::ToggleSwitch>()
                        || fe.try_as<controls::SelectorBar>() || fe.try_as<controls::SelectorBarItem>()
                        || fe.try_as<controls::MenuBarItem>();
                    if (interactive) {
                        // Skip full-window canvas buttons (such as a video tap
                        // surface) so empty top-bar space remains draggable,
                        // while still descending into any overlay buttons inside.
                        if (h <= barH * 2.5) {
                            try {
                                auto box = fe.TransformToVisual(win.root)
                                               .TransformBounds({0, 0, static_cast<float>(w), static_cast<float>(h)});
                                if (box.Y < barH && box.Y + box.Height > 0 && box.Width > 0 && box.Height > 0) {
                                    int32_t x0 = (std::max)(leftInsetPx, static_cast<int32_t>(std::floor(box.X * scale)));
                                    int32_t x1 = (std::min)(maxXPx, static_cast<int32_t>(std::ceil((box.X + box.Width) * scale)));
                                    int32_t y0 = (std::max)(static_cast<int32_t>(0), static_cast<int32_t>(std::floor(box.Y * scale)));
                                    int32_t y1 = (std::min)(maxYPx, static_cast<int32_t>(std::ceil((box.Y + box.Height) * scale)));
                                    if (x1 > x0 && y1 > y0) {
                                        rects.push_back(winrt::Windows::Graphics::RectInt32{x0, y0, x1 - x0, y1 - y0});
                                    }
                                    return;
                                }
                            } catch (winrt::hresult_error const&) {
                            }
                        }
                    }
                }
            }
            int32_t count = media::VisualTreeHelper::GetChildrenCount(node);
            for (int32_t i = 0; i < count; ++i) walk(media::VisualTreeHelper::GetChild(node, i));
        };
        // Only inspect the topmost covering layer so controls belonging to
        // occluded pages shifted under the title bar cannot steal caption hits.
        if (auto top = TopCoveringRoot(win)) walk(top);
        if (rects != win.passthroughRects) {
            win.passthroughRects = rects;
            if (rects.empty()) source.ClearRegionRects(winrt::Microsoft::UI::Input::NonClientRegionKind::Passthrough);
            else source.SetRegionRects(winrt::Microsoft::UI::Input::NonClientRegionKind::Passthrough, rects);
        }
    } catch (winrt::hresult_error const&) {
    }
}

inline void QueueTitleBarPassthrough(Win* win) {
    if (!win || win->closed || win->owner || win->passthroughQueued) return;
    win->passthroughQueued = true;
    std::weak_ptr<bool> alive = win->life;
    Host::Post([win, alive] {
        if (alive.expired() || win->closed) return;
        win->passthroughQueued = false;
        SyncTitleBarPassthrough(*win);
    });
}
#else
/// Position the transparent top-edge resize strip and empty caption drag bar
/// above the XAML island so interactive controls (MenuBar, page header,
/// covering overlay buttons, caption buttons) are never intercepted.
inline void PlaceDragBar(Win& win) {
    if (win.closed || !win.hwnd || win.owner) return;
    bool custom = UsesCustomFrame(win);
    bool showChrome = custom && !win.chromeHidden;
    if (!showChrome && !win.dragBar && !win.topResizeBar) return;
    if (showChrome) EnsureDragBars(win);

    RECT client{};
    GetClientRect(win.hwnd, &client);
    double scale = win.Scale();
    UINT dpi = GetDpiForWindow(win.hwnd);
    bool zoomed = IsZoomed(win.hwnd) != 0;
    bool resizable = (GetWindowLongPtrW(win.hwnd, GWL_STYLE) & WS_THICKFRAME) != 0;

    double capH = win.captionHeight.Peek() > 0 ? win.captionHeight.Peek() : kCaptionButtonHeight;
    int barHeightPx = static_cast<int>(std::lround(capH * scale));
    if (win.unifiedTitleBar && win.covering.Peek() == 0 && win.unifiedTitleBar.ActualHeight() > 0) {
        barHeightPx = static_cast<int>(std::lround(win.unifiedTitleBar.ActualHeight() * scale));
    }
    barHeightPx = (std::max)(1, (std::min)(barHeightPx, static_cast<int>(client.bottom)));

    bool showTop = showChrome && resizable && !zoomed && client.right > 0;
    int topH = showTop ? (std::min)(MulDiv(4, dpi, 96), barHeightPx) : 0;
    RECT topRect{0, 0, showTop ? client.right : 0, topH};
    if (win.topResizeBar) {
        bool changed = showTop != win.lastTopVisible || !EqualRect(&topRect, &win.lastTopRect);
        if (changed) {
            win.lastTopVisible = showTop;
            win.lastTopRect = topRect;
            SetWindowPos(win.topResizeBar, HWND_TOP, topRect.left, topRect.top,
                (std::max)(0L, topRect.right - topRect.left), (std::max)(0L, topRect.bottom - topRect.top),
                SWP_NOACTIVATE | (showTop ? SWP_SHOWWINDOW : SWP_HIDEWINDOW));
        }
    }

    int captionPx = static_cast<int>(std::lround(CaptionStripWidth(win) * scale));
    int maxX = (std::max)(0, static_cast<int>(client.right) - captionPx);
    int dragLeft = 0;
    int dragRight = maxX;
    bool showDrag = showChrome && maxX > 0 && barHeightPx > topH;

    if (showDrag && win.covering.Peek() > 0 && win.root && win.root.XamlRoot()) {
        double barH = barHeightPx / scale;
        std::vector<std::pair<int, int>> blocked;
        std::function<void(xaml::DependencyObject const&)> walk = [&](xaml::DependencyObject const& node) {
            if (!node) return;
            if (auto control = node.try_as<controls::Control>(); control && !control.IsEnabled()) return;
            auto fe = node.try_as<xaml::FrameworkElement>();
            if (fe && (fe.Visibility() != xaml::Visibility::Visible || fe.Opacity() <= 0.01 || !fe.IsHitTestVisible())) return;
            if (fe) {
                double w = fe.ActualWidth(), h = fe.ActualHeight();
                if (w > 0 && h > 0) {
                    bool interactive = fe.try_as<controls::Primitives::ButtonBase>() || fe.try_as<controls::AutoSuggestBox>()
                        || fe.try_as<controls::TextBox>() || fe.try_as<controls::PasswordBox>() || fe.try_as<controls::ComboBox>()
                        || fe.try_as<controls::Primitives::RangeBase>() || fe.try_as<controls::ToggleSwitch>()
                        || fe.try_as<controls::MenuBarItem>();
                    if (interactive && h <= barH * 2.5) {
                        try {
                            auto box = fe.TransformToVisual(win.root)
                                           .TransformBounds({0, 0, static_cast<float>(w), static_cast<float>(h)});
                            if (box.Y < barH && box.Y + box.Height > 0 && box.Width > 0 && box.Height > 0) {
                                int x0 = (std::max)(0, static_cast<int>(std::floor(box.X * scale)));
                                int x1 = (std::min)(maxX, static_cast<int>(std::ceil((box.X + box.Width) * scale)));
                                if (x1 > x0) blocked.emplace_back(x0, x1);
                                return;
                            }
                        } catch (winrt::hresult_error const&) {
                        }
                    }
                }
            }
            int32_t count = media::VisualTreeHelper::GetChildrenCount(node);
            for (int32_t i = 0; i < count; ++i) walk(media::VisualTreeHelper::GetChild(node, i));
        };
        if (auto top = TopCoveringRoot(win)) walk(top);
        if (!blocked.empty()) {
            std::sort(blocked.begin(), blocked.end());
            int cursor = 0, bestL = 0, bestR = 0;
            for (auto [x0, x1] : blocked) {
                if (x0 > cursor && (x0 - cursor) > (bestR - bestL)) {
                    bestL = cursor;
                    bestR = x0;
                }
                cursor = (std::max)(cursor, x1);
            }
            if (maxX > cursor && (maxX - cursor) > (bestR - bestL)) {
                bestL = cursor;
                bestR = maxX;
            }
            dragLeft = bestL;
            dragRight = bestR;
            if (dragRight - dragLeft < MulDiv(16, dpi, 96)) showDrag = false;
        }
    } else if (showDrag && win.unifiedTitleBar && win.unifiedDragSpacer && win.root && win.root.XamlRoot()) {
        bool hasLeftInteractive = win.unifiedMenuBar || win.unifiedHasHeader.Peek();
        double spacerW = win.unifiedDragSpacer.ActualWidth();
        double spacerH = win.unifiedDragSpacer.ActualHeight();
        if (spacerW > 0 && spacerH > 0) {
            try {
                auto box = win.unifiedDragSpacer.TransformToVisual(win.root)
                               .TransformBounds({0, 0, static_cast<float>(spacerW), static_cast<float>(spacerH)});
                int spacerL = (std::max)(0, static_cast<int>(std::ceil(box.X * scale)));
                int spacerR = (std::min)(maxX, static_cast<int>(std::floor((box.X + box.Width) * scale)));
                dragLeft = hasLeftInteractive ? spacerL : 0;
                dragRight = spacerR;
                if (dragRight <= dragLeft) showDrag = false;
            } catch (winrt::hresult_error const&) {
                if (hasLeftInteractive) showDrag = false;
            }
        } else if (hasLeftInteractive) {
            showDrag = false;
        }
    }

    RECT dragRect{dragLeft, topH, showDrag ? dragRight : dragLeft, showDrag ? barHeightPx : topH};
    if (win.dragBar) {
        bool changed = showDrag != win.lastDragVisible || !EqualRect(&dragRect, &win.lastDragRect);
        if (changed) {
            win.lastDragVisible = showDrag;
            win.lastDragRect = dragRect;
            SetWindowPos(win.dragBar, HWND_TOP, dragRect.left, dragRect.top,
                (std::max)(0L, dragRect.right - dragRect.left), (std::max)(0L, dragRect.bottom - dragRect.top),
                SWP_NOACTIVATE | (showDrag ? SWP_SHOWWINDOW : SWP_HIDEWINDOW));
        }
    }
}

inline void QueueDragBarSync(Win* win) {
    if (!win || win->closed || win->owner || win->dragBarQueued) return;
    win->dragBarQueued = true;
    std::weak_ptr<bool> alive = win->life;
    Host::Post([win, alive] {
        if (alive.expired() || win->closed) return;
        win->dragBarQueued = false;
        PlaceDragBar(*win);
    });
}

/// Resize open `ContentDialog` and SmokeLayer (`Shapes::Rectangle`) popups to
/// match the host window's current `ActualWidth` / `ActualHeight` after a
/// Win32 resize or maximize on XAML Islands (where UWP's `ContentDialog` does
/// not receive `CoreWindow::SizeChanged`). Uses a 0.5 DIP convergence threshold
/// and only invalidates measure on actual writes (never calls `UpdateLayout`).
inline void SyncModalPopupBounds(Win& win) {
    if (win.closed || win.owner || !win.root) return;
    auto xamlRoot = win.root.XamlRoot();
    if (!xamlRoot) return;
    double roomW = win.root.ActualWidth();
    double roomH = win.root.ActualHeight();
    if (roomW <= 0.5 || roomH <= 0.5) return;
    auto fit = [&](xaml::FrameworkElement const& el) {
        if (!el) return;
        bool changed = false;
        double curW = el.Width();
        double curH = el.Height();
        if (std::isnan(curW) || std::abs(curW - roomW) > 0.5) {
            el.Width(roomW);
            changed = true;
        }
        if (std::isnan(curH) || std::abs(curH - roomH) > 0.5) {
            el.Height(roomH);
            changed = true;
        }
        if (changed) el.InvalidateMeasure();
    };
    try {
        for (auto const& popup : media::VisualTreeHelper::GetOpenPopupsForXamlRoot(xamlRoot)) {
            auto child = popup.Child();
            if (!child) continue;
            if (auto rect = child.try_as<xaml::Shapes::Rectangle>()) {
                fit(rect);
            } else if (auto dialog = child.try_as<controls::ContentDialog>()) {
                fit(dialog);
                if (media::VisualTreeHelper::GetChildrenCount(dialog) > 0) {
                    if (auto layoutRoot = media::VisualTreeHelper::GetChild(dialog, 0).try_as<xaml::FrameworkElement>()) {
                        fit(layoutRoot);
                    }
                }
            }
        }
    } catch (winrt::hresult_error const&) {
    }
}

inline void QueueModalPopupBoundsSync(Win* win) {
    if (!win || win->closed || win->owner || win->modalPopupSyncQueued) return;
    win->modalPopupSyncQueued = true;
    std::weak_ptr<bool> alive = win->life;
    Host::Post([win, alive] {
        if (alive.expired() || win->closed) return;
        win->modalPopupSyncQueued = false;
        SyncModalPopupBounds(*win);
    });
}
#endif

#if BERN_WINUI
/// The appearance of the title bar that holds the page header: that of the
/// layer under the bars it stands on, "" without a header in the bar,
/// without one of its own, or while a page covers the window.
inline std::string UnifiedLook(Win const& win) {
    if (!win.titleBar || win.owner || !win.Def().unified || !win.unifiedHasHeader.Peek() || win.barAppearances.empty() || win.covering.Peek() > 0) return "";
    return win.barAppearances.back().second;
}

inline void FitCaptionHeight(Win& win);
inline void SyncMenuBarVisibility(Win& win);
inline void SyncTitleBarSurfaceTheme(Win& win, bool dark, bool covered);
inline void SyncUnifiedCoverVisibility(Win& win);
inline void ShowCaptionTheme(Win& win, bool synchronous = false);

/// Coalesce non-layout-critical title-bar tweaks (`AutoRefreshDragRegions`,
/// `FitCaptionHeight`, `FitTitleIcon`, `SyncTitleBarActive`, `SyncDarkWindowIcons`,
/// `SyncTitleBarSurfaceTheme`, `ShowTitleBarContent`, `SyncMenuBarVisibility`,
/// `SyncUnifiedCoverVisibility`)
/// onto the next compositor frame so covering mount/unmount and header churn
/// never execute redundant WinRT/COM calls or theme walks synchronously mid-batch.
inline void QueueTitleBarTweaks(Win& win, bool darkIcons, bool titleIconFit, bool titleBarActive,
    std::optional<bool> dragRefresh, bool captionHeightFit,
    bool surfaceTheme = false, bool titleBarContent = false, bool menuBarVisibility = false, bool placeHeader = false,
    bool unifiedCoverSync = false, bool captionRestore = false) {
    if (win.closed || !win.window || win.owner) return;
    if (darkIcons) win.pendingDarkIconsSync = true;
    if (titleIconFit) win.pendingTitleIconFit = true;
    if (titleBarActive) win.pendingTitleBarActive = true;
    if (dragRefresh) win.pendingDragRefresh = *dragRefresh;
    if (captionHeightFit) win.pendingCaptionHeightFit = true;
    if (surfaceTheme) win.pendingTitleBarSurfaceTheme = true;
    if (titleBarContent) win.pendingTitleBarContent = true;
    if (menuBarVisibility) win.pendingMenuBarVisibility = true;
    if (placeHeader) win.pendingPlaceHeader = true;
    if (unifiedCoverSync) win.pendingUnifiedCoverSync = true;
    if (captionRestore) win.pendingCaptionRestore = true;
    if (win.dragRefreshQueued) return;
    win.dragRefreshQueued = true;
    Win* raw = &win;
    std::weak_ptr<bool> alive = win.life;
    FrameQueue::Schedule([raw, alive] {
        if (alive.expired() || raw->closed) return;
        raw->dragRefreshQueued = false;
        bool doIcons = raw->pendingDarkIconsSync;
        raw->pendingDarkIconsSync = false;
        bool doFitIcon = raw->pendingTitleIconFit;
        raw->pendingTitleIconFit = false;
        bool doActive = raw->pendingTitleBarActive;
        raw->pendingTitleBarActive = false;
        auto drag = raw->pendingDragRefresh;
        raw->pendingDragRefresh.reset();
        bool doHeight = raw->pendingCaptionHeightFit;
        raw->pendingCaptionHeightFit = false;
        bool doSurfaceTheme = raw->pendingTitleBarSurfaceTheme;
        raw->pendingTitleBarSurfaceTheme = false;
        bool doTitleBarContent = raw->pendingTitleBarContent;
        raw->pendingTitleBarContent = false;
        bool doMenuBarVis = raw->pendingMenuBarVisibility;
        raw->pendingMenuBarVisibility = false;
        bool doPlaceHeader = raw->pendingPlaceHeader;
        raw->pendingPlaceHeader = false;
        bool doUnifiedCoverSync = raw->pendingUnifiedCoverSync;
        raw->pendingUnifiedCoverSync = false;
        bool doCaptionRestore = raw->pendingCaptionRestore;
        raw->pendingCaptionRestore = false;
        bool liveCovered = raw->covering.Peek() > 0;
        if (doUnifiedCoverSync) {
            SyncUnifiedCoverVisibility(*raw);
        }
        if (doTitleBarContent && raw->titleBar && !raw->owner) {
            ShowTitleBarContent(raw->titleBar, !liveCovered);
        }
        if (doMenuBarVis) {
            SyncMenuBarVisibility(*raw);
            doPlaceHeader = true;
        }
        if (doPlaceHeader) {
            PlaceHeader(*raw);
        }
        if (doSurfaceTheme) {
            SyncTitleBarSurfaceTheme(*raw, TitleBarIsDark(*raw), liveCovered);
        }
        if (drag && raw->titleBar) {
            try {
                raw->titleBar.AutoRefreshDragRegions(*drag);
            } catch (winrt::hresult_error const&) {
            }
        }
        if (doCaptionRestore && !liveCovered && !raw->chromeHidden && !raw->fullscreen.Peek() && raw->titleBar) {
            try {
                raw->window.SetTitleBar(nullptr);
                raw->window.SetTitleBar(raw->titleBar);
            } catch (winrt::hresult_error const&) {
            }
            raw->captionInitDone = false;
            raw->appliedCaptionDark.reset();
            raw->captionTargetDark.reset();
            raw->titleBarInsets = {-1, -1, 0};
            FitCaptionHeight(*raw);
            FitTitleBarInsets(*raw);
            ShowCaptionTheme(*raw);
            SyncTitleBarActive(*raw, IsWindowActiveNow(*raw));
            raw->titleBar.InvalidateArrange();
            doHeight = false;
            doActive = false;
        }
        if (doHeight) FitCaptionHeight(*raw);
        if (doFitIcon && raw->titleBar && !raw->headerNames.Peek()) FitTitleIcon(raw->titleBar);
        if (doActive && raw->titleBar) {
            SyncTitleBarActive(*raw, IsWindowActiveNow(*raw));
        }
        if (doIcons && (raw->covering.Peek() == 0 || !raw->titleBar)) {
            SyncDarkWindowIcons(*raw);
        }
        if ((doTitleBarContent || drag.has_value() || doUnifiedCoverSync)
            && liveCovered && !raw->chromeHidden && !raw->fullscreen.Peek()) {
            raw->coveringCaptionSet = false;
            raw->coveringCaptionRect = {};
            QueueTitleBarPassthrough(raw);
        }
    });
}

inline void QueueTitleBarCaptionRestore(Win& win) {
    QueueTitleBarTweaks(win, false, false, false, std::nullopt, false,
        /*surfaceTheme=*/false, /*titleBarContent=*/false, /*menuBarVisibility=*/false,
        /*placeHeader=*/false, /*unifiedCoverSync=*/false, /*captionRestore=*/true);
}

inline void SyncTitleBarSurfaceTheme(Win& win, bool dark, bool covered) {
    bool hasPanel = B::customPalette.find("surface.panel") != B::customPalette.end();
    bool hasCanvas = B::customPalette.find("surface.canvas") != B::customPalette.end();
    bool themedBar = B::hasRuntimePalette && (hasPanel || hasCanvas)
        && !covered && win.underBars.Peek() == 0;
    uint64_t tick = B::themeTick.Peek();
    auto wantedTheme = dark ? xaml::ElementTheme::Dark : xaml::ElementTheme::Light;
    bool darkChanged = !win.lastCaptionDark || *win.lastCaptionDark != dark;
    bool barStyleChanged = !win.lastCaptionThemedBar || *win.lastCaptionThemedBar != themedBar
        || (themedBar && (darkChanged || win.lastCaptionThemeTick != tick));
    win.lastCaptionDark = dark;
    win.lastCaptionThemedBar = themedBar;
    win.lastCaptionThemeTick = tick;
    win.captionBarAppearanceDirty = false;
    if (win.titleBar) {
        bool titleThemeChanged = false;
        if (!covered && win.titleBar.RequestedTheme() != wantedTheme) {
            win.titleBar.RequestedTheme(wantedTheme);
            titleThemeChanged = true;
        }
        if (barStyleChanged) {
            if (themedBar) {
                win.titleBar.Background(media::Brush(B::RoleBrush(hasPanel ? "surface.panel" : "surface.canvas", dark)));
            } else {
                if (!win.transparentTitleBarBrush) {
                    win.transparentTitleBarBrush = media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent());
                }
                win.titleBar.Background(media::Brush(win.transparentTitleBarBrush));
            }
        }
        if (titleThemeChanged || barStyleChanged) {
            SyncTitleBarActive(win, IsWindowActiveNow(win));
        }
    }
}

/// Apply strictly one cross-process `AppWindow().TitleBar()` property write
/// per compositor frame (`step 0..6`, plus `step 7..8` on initial transparent
/// button setup) so caption theme transitions stay `<= 2.8 ms/frame`.
inline void RunCaptionBarThemeStep(Win& win, bool dark, int step, uint64_t gen) {
    if (win.closed || !win.window || win.owner || win.captionStepGen != gen) return;
    uint64_t traceStart = bern::Trace::Enabled() ? bern::Trace::Now() : 0;
    bool finished = false;
    try {
        using winrt::Microsoft::UI::Windowing::TitleBarTheme;
        auto bar = win.window.AppWindow().TitleBar();
        switch (step) {
        case 0:
            if (win.appliedCaptionDark && *win.appliedCaptionDark != dark) {
                win.appliedCaptionDark.reset();
            }
            bar.PreferredTheme(dark ? TitleBarTheme::Dark : TitleBarTheme::Light);
            break;
        case 1:
            bar.ButtonForegroundColor(dark
                ? winrt::Windows::UI::Color{255, 255, 255, 255}
                : winrt::Windows::UI::Color{255, 0, 0, 0});
            break;
        case 2:
            bar.ButtonInactiveForegroundColor(dark
                ? winrt::Windows::UI::Color{160, 255, 255, 255}
                : winrt::Windows::UI::Color{115, 0, 0, 0});
            break;
        case 3:
            bar.ButtonHoverForegroundColor(dark
                ? winrt::Windows::UI::Color{255, 255, 255, 255}
                : winrt::Windows::UI::Color{255, 0, 0, 0});
            break;
        case 4:
            bar.ButtonPressedForegroundColor(dark
                ? winrt::Windows::UI::Color{200, 255, 255, 255}
                : winrt::Windows::UI::Color{160, 0, 0, 0});
            break;
        case 5:
            bar.ButtonHoverBackgroundColor(dark
                ? winrt::Windows::UI::Color{20, 255, 255, 255}
                : winrt::Windows::UI::Color{15, 0, 0, 0});
            break;
        case 6:
            bar.ButtonPressedBackgroundColor(dark
                ? winrt::Windows::UI::Color{14, 255, 255, 255}
                : winrt::Windows::UI::Color{10, 0, 0, 0});
            if (win.captionInitDone) {
                win.appliedCaptionDark = dark;
                win.captionSyncQueued = false;
                finished = true;
            }
            break;
        case 7: {
            auto transparent = winrt::Windows::UI::Colors::Transparent();
            bar.ButtonBackgroundColor(transparent);
            break;
        }
        case 8: {
            auto transparent = winrt::Windows::UI::Colors::Transparent();
            bar.ButtonInactiveBackgroundColor(transparent);
            win.captionInitDone = true;
            win.appliedCaptionDark = dark;
            win.captionSyncQueued = false;
            finished = true;
            break;
        }
        default:
            win.captionSyncQueued = false;
            finished = true;
            break;
        }
    } catch (...) {
        win.captionSyncQueued = false;
        return;
    }
    if (traceStart != 0) {
        uint64_t traceEnd = bern::Trace::Now();
        if (traceEnd > traceStart + 200) {
            bern::Trace::UiSpan("ui.caption_theme", traceStart, traceEnd, (static_cast<uint64_t>(step) << 1) | (dark ? 1u : 0u));
        }
    }
    if (!finished && !win.closed && win.captionStepGen == gen) {
        Win* raw = &win;
        std::weak_ptr<bool> alive = win.life;
        FrameQueue::Schedule([raw, alive, dark, nextStep = step + 1, gen] {
            if (alive.expired() || raw->closed || raw->captionStepGen != gen) return;
            RunCaptionBarThemeStep(*raw, dark, nextStep, gen);
        });
    } else if (finished && !win.closed && win.captionStepGen == gen
        && (win.captionBarAppearanceDirty || TitleBarIsDark(win) != dark)) {
        Win* raw = &win;
        std::weak_ptr<bool> alive = win.life;
        FrameQueue::Schedule([raw, alive] {
            if (alive.expired() || raw->closed) return;
            ShowCaptionTheme(*raw, false);
        });
    }
}

/// Schedule the cross-process `AppWindow().TitleBar()` caption button colors
/// as a generation-guarded single-RPC-per-frame state machine (`<= 2.8 ms/frame`).
inline void ApplyCaptionBarTheme(Win& win, bool dark) {
    if (win.closed || !win.window || win.owner) return;
    if (!win.captionSyncQueued && win.captionInitDone && win.appliedCaptionDark && *win.appliedCaptionDark == dark) return;
    if (win.captionSyncQueued && win.captionTargetDark && *win.captionTargetDark == dark) return;
    uint64_t gen = ++win.captionStepGen;
    win.captionTargetDark = dark;
    win.captionSyncQueued = true;
    Win* raw = &win;
    std::weak_ptr<bool> alive = win.life;
    FrameQueue::Schedule([raw, alive, gen] {
        if (alive.expired() || raw->closed || raw->captionStepGen != gen) return;
        bool liveDark = TitleBarIsDark(*raw);
        if (raw->captionBarAppearanceDirty) {
            SyncTitleBarSurfaceTheme(*raw, liveDark, raw->covering.Peek() > 0);
        }
        if (raw->captionInitDone && raw->appliedCaptionDark && *raw->appliedCaptionDark == liveDark) {
            raw->captionSyncQueued = false;
            return;
        }
        raw->captionTargetDark = liveDark;
        RunCaptionBarThemeStep(*raw, liveDark, 0, gen);
    });
}

/// The caption buttons in the window's appearance, or, while a page covers
/// the window, in the page's: they stand on it. XAML title bar styling updates
/// defer to the next compositor frame via `QueueTitleBarTweaks` unless
/// `synchronous` is requested, while runtime `AppWindow().TitleBar()` COM
/// IPCs step across compositor frames via `ApplyCaptionBarTheme` so covering
/// mounts, unmounts, and auxiliary window opens never stall a UI frame.
inline void ShowCaptionTheme(Win& win, bool synchronous) {
    if (!win.window || win.owner) return;
    bool dark = TitleBarIsDark(win);
    bool covered = win.covering.Peek() > 0;
    // When a caption sync is already queued this frame, defer surface appearance
    // updates to the queued frame and immediately supersede any in-flight step
    // sequence if the target polarity flipped.
    if (win.captionSyncQueued) {
        win.captionBarAppearanceDirty = true;
        QueueTitleBarTweaks(win, !covered || !win.titleBar, false, false, std::nullopt, false, /*surfaceTheme=*/true);
        if (!win.captionTargetDark || *win.captionTargetDark != dark) {
            ApplyCaptionBarTheme(win, dark);
        }
        return;
    }
    bool hasPanel = B::customPalette.find("surface.panel") != B::customPalette.end();
    bool hasCanvas = B::customPalette.find("surface.canvas") != B::customPalette.end();
    bool themedBar = B::hasRuntimePalette && (hasPanel || hasCanvas)
        && !covered && win.underBars.Peek() == 0;
    uint64_t tick = B::themeTick.Peek();
    auto wantedTheme = dark ? xaml::ElementTheme::Dark : xaml::ElementTheme::Light;
    bool themeSynced = !win.titleBar || covered || win.titleBar.RequestedTheme() == wantedTheme;
    bool captionSynced = !win.captionSyncQueued && win.captionInitDone && win.appliedCaptionDark && *win.appliedCaptionDark == dark;
    if (themeSynced && captionSynced && win.lastCaptionDark && *win.lastCaptionDark == dark
        && win.lastCaptionThemedBar && *win.lastCaptionThemedBar == themedBar
        && win.lastCaptionThemeTick == tick) {
        return;
    }
    if (synchronous) {
        SyncTitleBarSurfaceTheme(win, dark, covered);
        if (!covered || !win.titleBar) QueueTitleBarTweaks(win, true, false, false, std::nullopt, false);
    } else {
        win.captionBarAppearanceDirty = true;
        QueueTitleBarTweaks(win, !covered || !win.titleBar, false, false, std::nullopt, false, /*surfaceTheme=*/true);
    }
    ApplyCaptionBarTheme(win, dark);
}
#else
inline std::string UnifiedLook(Win const& win) {
    if (!win.unifiedTitleBar || win.owner || !UsesUnifiedBar(win) || win.barAppearances.empty() || win.covering.Peek() > 0) return "";
    return win.barAppearances.back().second;
}

inline void ShowCaptionTheme(Win& win) {
    if (win.owner) return;
    bool dark = TitleBarIsDark(win);
    auto theme = dark ? xaml::ElementTheme::Dark : xaml::ElementTheme::Light;
    if (win.captionButtons) {
        win.captionButtons.RequestedTheme(theme);
    }
    if (win.unifiedTitleBar) {
        win.unifiedTitleBar.RequestedTheme(theme);
        bool hasPanel = B::customPalette.find("surface.panel") != B::customPalette.end();
        bool hasCanvas = B::customPalette.find("surface.canvas") != B::customPalette.end();
        bool themedBar = B::hasRuntimePalette && (hasPanel || hasCanvas)
            && win.covering.Peek() == 0 && win.underBars.Peek() == 0;
        win.unifiedTitleBar.Background(themedBar
            ? media::Brush(B::RoleBrush(hasPanel ? "surface.panel" : "surface.canvas", dark))
            : media::Brush(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent())));
    }
    SyncDarkWindowIcons(win);
}
#endif

#if BERN_WINUI
/// Clear the custom caption and passthrough regions registered while the
/// title bar was hidden.
inline void ClearImmersiveDrag(Win& win) {
    if (win.immersiveDrag.empty()) return;
    win.immersiveDrag.clear();
    if (!win.window || win.owner) return;
    try {
        using namespace winrt::Microsoft::UI::Input;
        auto source = InputNonClientPointerSource::GetForWindowId(win.window.AppWindow().Id());
        source.ClearRegionRects(NonClientRegionKind::Passthrough);
        source.ClearRegionRects(NonClientRegionKind::Caption);
    } catch (winrt::hresult_error const&) {
    }
}

/// While the bar is hidden and the window is not full screen, the strip at
/// the top of the window moves it, as its title bar did; interactive controls
/// standing in it (and visible to the pointer) let the pointer through.
inline void FitImmersiveDrag(Win& win) {
    if (win.closed || !win.window || win.owner || !win.root || !win.root.XamlRoot()) return;
    using namespace winrt::Microsoft::UI::Input;
    try {
        auto source = InputNonClientPointerSource::GetForWindowId(win.window.AppWindow().Id());
        if (!win.chromeHidden || win.fullscreen.Peek()) {
            ClearImmersiveDrag(win);
            return;
        }
        double scale = win.root.XamlRoot().RasterizationScale();
        double width = win.root.ActualWidth();
        if (scale <= 0 || width <= 0) return;
        auto toPixels = [scale](winrt::Windows::Foundation::Rect const& r) {
            return winrt::Windows::Graphics::RectInt32{static_cast<int32_t>(std::floor(r.X * scale)),
                static_cast<int32_t>(std::floor(r.Y * scale)),
                static_cast<int32_t>(std::ceil(r.Width * scale)),
                static_cast<int32_t>(std::ceil(r.Height * scale))};
        };
        winrt::Windows::Foundation::Rect strip{0, 0, static_cast<float>(width), static_cast<float>(kImmersiveDragHeight)};
        std::vector<winrt::Windows::Graphics::RectInt32> through;
        xaml::UIElement searchRoot = win.covering.Peek() > 0 ? TopCoveringRoot(win) : xaml::UIElement(win.root);
        if (searchRoot)
        for (auto const& hit : media::VisualTreeHelper::FindElementsInHostCoordinates(strip, searchRoot)) {
            auto control = hit.try_as<controls::Control>();
            if (!control || !control.IsEnabled()) continue;
            bool interactive = control.try_as<controls::Primitives::ButtonBase>() || control.try_as<controls::AutoSuggestBox>()
                || control.try_as<controls::TextBox>() || control.try_as<controls::PasswordBox>() || control.try_as<controls::ComboBox>()
                || control.try_as<controls::Primitives::RangeBase>() || control.try_as<controls::ToggleSwitch>()
                || control.try_as<controls::SelectorBar>() || control.try_as<controls::SelectorBarItem>()
                || control.try_as<controls::MenuBarItem>();
            if (!interactive) continue;
            // Elements leaving, disabled via an ancestor, or under one that takes no pointer do not count.
            bool reachable = true;
            for (xaml::DependencyObject node = control; node && node != win.root; node = media::VisualTreeHelper::GetParent(node)) {
                if (auto parentControl = node.try_as<controls::Control>(); parentControl && !parentControl.IsEnabled()) {
                    reachable = false;
                    break;
                }
                if (auto element = node.try_as<xaml::UIElement>(); element && (!element.IsHitTestVisible() || element.Visibility() != xaml::Visibility::Visible || element.Opacity() <= 0.01)) {
                    reachable = false;
                    break;
                }
            }
            if (!reachable) continue;
            auto bounds = control.TransformToVisual(win.root).TransformBounds(
                winrt::Windows::Foundation::Rect{0, 0, static_cast<float>(control.ActualWidth()), static_cast<float>(control.ActualHeight())});
            // What covers the whole strip, such as a surface over the content,
            // is no control standing in it.
            if (bounds.X <= 0 && bounds.Y <= 0 && bounds.X + bounds.Width >= strip.Width && bounds.Y + bounds.Height >= strip.Height) continue;
            // Clip to the strip bounds so coordinates stay valid.
            float left = (std::max)(bounds.X, 0.0f);
            float right = (std::min)(bounds.X + bounds.Width, strip.Width);
            float top = (std::max)(bounds.Y, 0.0f);
            float bottom = (std::min)(bounds.Y + bounds.Height, strip.Height);
            if (right <= left || bottom <= top) continue;
            through.push_back(toPixels(winrt::Windows::Foundation::Rect{left, top, right - left, bottom - top}));
        }
        auto caption = toPixels(strip);
        // The same regions as last time: nothing to tell the system.
        auto next = through;
        next.push_back(caption);
        auto same = [](auto const& a, auto const& b) { return a.X == b.X && a.Y == b.Y && a.Width == b.Width && a.Height == b.Height; };
        if (next.size() == win.immersiveDrag.size() && std::equal(next.begin(), next.end(), win.immersiveDrag.begin(), same)) return;
        win.immersiveDrag = next;
        source.SetRegionRects(NonClientRegionKind::Caption, winrt::array_view<winrt::Windows::Graphics::RectInt32 const>(&caption, 1));
        if (through.empty()) source.ClearRegionRects(NonClientRegionKind::Passthrough);
        else source.SetRegionRects(NonClientRegionKind::Passthrough, winrt::array_view<winrt::Windows::Graphics::RectInt32 const>(through));
    } catch (winrt::hresult_error const&) {
    }
}

/// Coalesce layout-driven immersive drag-strip updates onto one posted pass.
inline void QueueImmersiveDrag(Win* win) {
    if (!win || win->closed || win->owner || win->immersiveDragQueued) return;
    win->immersiveDragQueued = true;
    std::weak_ptr<bool> alive(win->life);
    Host::Post([win, alive] {
        if (alive.expired() || win->closed) return;
        win->immersiveDragQueued = false;
        FitImmersiveDrag(*win);
    });
}
#endif

/// Keep the window's `MenuBar` hidden while chrome is hidden, fullscreen, or
/// (when standalone outside a unified title bar) occluded by a covering page.
inline void SyncMenuBarVisibility(Win& win) {
    if (!win.menuBar) return;
    bool hidden = win.chromeHidden || win.fullscreen.Peek() || (!win.unifiedMenuBar && win.covering.Peek() > 0);
    auto wanted = hidden ? xaml::Visibility::Collapsed : xaml::Visibility::Visible;
    if (win.menuBar.Visibility() != wanted) {
        win.menuBar.Visibility(wanted);
        win.barLayoutTick.Set(win.barLayoutTick.Peek() + 1);
    }
}

/// Show or hide the window's title bar for `immersive` idle chrome hiding.
inline void ShowChrome(Win& win, bool hide) {
    if (IsBorderless(win)) return;
    win.chromeHidden = hide;
    SyncMenuBarVisibility(win);
#if BERN_WINUI
    if (win.fullscreen.Peek()) {
        if (win.titleBar) win.titleBar.Visibility(xaml::Visibility::Collapsed);
        ClearImmersiveDrag(win);
        QueueTitleBarPassthrough(&win);
        return;
    }
    if (win.titleBar) win.titleBar.Visibility(hide ? xaml::Visibility::Collapsed : xaml::Visibility::Visible);
    try {
        if (auto presenter = win.window.AppWindow().Presenter().try_as<winrt::Microsoft::UI::Windowing::OverlappedPresenter>())
            presenter.SetBorderAndTitleBar(true, !hide);
    } catch (winrt::hresult_error const&) {
    }
    // The caption buttons go or come back, and their insets with them.
    win.titleBarInsets = {-1, -1, 0};
    if (!hide) {
        // The strip's caption & passthrough regions go; the bar registers its own again.
        ClearImmersiveDrag(win);
        RestoreTitleBar(win);
    } else {
        // While hidden the bar is gone, but the window still moves by the
        // strip where it stood: what can be clicked there lets the pointer through.
        win.passthroughRects.clear();
        win.coveringCaptionSet = false;
        win.coveringCaptionRect = {};
        win.immersiveDrag.clear();
        FitImmersiveDrag(win);
        // The bar's last layout may register its own region once more.
        std::weak_ptr<bool> alive(win.life);
        Win* raw = &win;
        Host::Post([alive, raw] {
            if (alive.expired() || !raw->chromeHidden) return;
            raw->immersiveDrag.clear();
            FitImmersiveDrag(*raw);
        });
    }
    if (win.titleBar) win.titleBar.InvalidateMeasure();
    win.barLayoutTick.Set(win.barLayoutTick.Peek() + 1);
#else
    if (UsesUnifiedBar(win)) {
        SyncUnifiedChrome(win);
    } else {
        LONG_PTR style = GetWindowLongPtrW(win.hwnd, GWL_STYLE);
        LONG_PTR next = hide ? (style & ~WS_CAPTION) | WS_THICKFRAME : style | WS_CAPTION;
        if (next != style) {
            SetWindowLongPtrW(win.hwnd, GWL_STYLE, next);
            SetWindowPos(win.hwnd, nullptr, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        win.barLayoutTick.Set(win.barLayoutTick.Peek() + 1);
        PlaceHeader(win);
    }
#endif
}

/// The accent last shown, to change the brushes only when it changes.
inline int shownAccent = -1;

/// `WindowSet(accent:, appearance:)` for one window: its appearance, and the
/// application's accent.
inline void FollowTheme(std::shared_ptr<Win> const& win, Ctx const& ctx) {
    auto const& def = win->Def();
    // The interface language, for the system's choice of fonts (Chinese in
    // its UI face, not a fallback such as SimSun) and its typography.
    {
        std::weak_ptr<Win> weak = win;
        Reactive::Run([weak] {
            auto tag = Wide(bern::Text::Language());
            Reactive::Untrack([&] {
                if (auto win = weak.lock(); win && win->root) {
                    win->root.Language(tag);
                    if (auto sheet = win->sheet ? win->sheet : win->retrySheet) sheet.Language(tag);
                    Host::Post([weak, tag] {
                        auto win = weak.lock();
                        if (!win || win->closed || !win->root) return;
                        B::ApplyLanguageToTree(win->root, tag);
                        if (auto sheet = win->sheet ? win->sheet : win->retrySheet) B::ApplyLanguageToTree(sheet, tag);
                        if (auto xamlRoot = win->root.XamlRoot()) {
                            for (auto const& popup : media::VisualTreeHelper::GetOpenPopupsForXamlRoot(xamlRoot)) {
                                if (auto child = popup.Child()) B::ApplyLanguageToTree(child, tag);
                            }
                        }
                    });
                }
                return 0;
            });
        });
    }
    if (def.appearance || def.windowAppearance) {
        auto setAppearance = def.appearance;
        auto winAppearance = def.windowAppearance;
        std::weak_ptr<Win> weak = win;
        Reactive::Run([weak, setAppearance, winAppearance, ctx] {
            std::string mode;
            if (winAppearance) {
                mode = R::AsText(winAppearance(ctx));
                if (mode == "system") mode.clear();
            }
            if (mode.empty() && setAppearance) {
                if (char const* fallback = setAppearance(ctx)) mode = fallback;
            }
            Reactive::Untrack([&] {
                auto win = weak.lock();
                if (!win || !win->root) return 0;
                auto theme = B::ThemeNamed(mode);
                win->root.RequestedTheme(theme);
                if (auto sheet = win->sheet ? win->sheet : win->retrySheet) {
                    sheet.RequestedTheme(theme);
#if !BERN_WINUI
                    auto fixedKey = winrt::box_value(L"bern.fixed_theme");
                    if (theme != xaml::ElementTheme::Default) {
                        sheet.Resources().Insert(fixedKey, winrt::box_value(true));
                    } else if (sheet.Resources().HasKey(fixedKey)) {
                        sheet.Resources().Remove(fixedKey);
                    }
                    bool sheetDark = theme == xaml::ElementTheme::Dark
                        || (theme == xaml::ElementTheme::Default && B::IsDark(win->root));
                    B::ApplySystemDialogChrome(sheet, sheetDark);
#endif
                }
#if !BERN_WINUI
                if (win->dialog) {
                    win->dialog.RequestedTheme(theme);
                    bool dlgDark = theme == xaml::ElementTheme::Dark
                        || (theme == xaml::ElementTheme::Default && B::IsDark(win->root));
                    B::ApplySystemDialogChrome(win->dialog, dlgDark);
                }
                if (!win->retrySheet) B::SyncModalSmokeTheme((win->owner && win->owner->root) ? win->owner->root : win->root, theme);
#endif
                win->appearanceMode = mode;
                UpdateFrameTheme(*win);
                ApplyBackdrop(*win);
                // The title bar and caption buttons follow the window's appearance.
                ShowCaptionTheme(*win);
                for (auto const& child : win->attachedChildren) {
                    if (!child || child->closed || child->Def().windowAppearance) continue;
                    if (child->root) child->root.RequestedTheme(theme);
                    child->appearanceMode = mode;
                    UpdateFrameTheme(*child);
                    ApplyBackdrop(*child);
                }
                B::themeTick.Set(B::themeTick.Peek() + 1);
                Snapshot::Schedule();
                return 0;
            });
        });
    }
    if (def.backdrop) {
        auto getBackdrop = def.backdrop;
        std::weak_ptr<Win> weak = win;
        Reactive::Run([weak, getBackdrop, ctx] {
            std::string mode = R::AsText(getBackdrop(ctx));
            Reactive::Untrack([&] {
                if (auto w = weak.lock(); w && !w->closed) {
                    w->backdropMode = mode;
                    ApplyBackdrop(*w);
                    Snapshot::Schedule();
                }
                return 0;
            });
        });
    }
    if (def.alwaysOnTop) {
        auto getTop = def.alwaysOnTop;
        std::weak_ptr<Win> weak = win;
        Reactive::Run([weak, getTop, ctx] {
            bool on = R::Truthy(getTop(ctx));
            Reactive::Untrack([&] {
                if (auto w = weak.lock(); w && !w->closed) ApplyAlwaysOnTop(*w, on);
                return 0;
            });
        });
    }
    if (def.hideOnDeactivate) {
        auto getHide = def.hideOnDeactivate;
        std::weak_ptr<Win> weak = win;
        Reactive::Run([weak, getHide, ctx] {
            bool on = getHide(ctx);
            Reactive::Untrack([&] {
                auto w = weak.lock();
                if (!w || w->closed || w->hiddenReusable) return 0;
                w->hideOnDeactivateActive = on;
                if (!on && w->hiddenByDeactivate && w->hwnd && !w->owner) {
                    w->hiddenByDeactivate = false;
                    ShowWindow(w->hwnd, SW_SHOWNOACTIVATE);
                    KeepBelowOverlay(*w);
                    RepositionAttached(*w, true);
                }
                return 0;
            });
        });
    }
    if (def.snapToEdges) {
        auto getSnap = def.snapToEdges;
        std::weak_ptr<Win> weak = win;
        Reactive::Run([weak, getSnap, ctx] {
            bool on = getSnap(ctx);
            Reactive::Untrack([&] {
                if (auto w = weak.lock(); w && !w->closed) w->snapToEdgesActive = on;
                return 0;
            });
        });
    }
    if (def.dynamicHeight) {
        auto getHeight = def.dynamicHeight;
        std::weak_ptr<Win> weak = win;
        Reactive::Run([weak, getHeight, ctx] {
            double h = R::AsDouble(getHeight(ctx));
            Reactive::Untrack([&] {
                auto w = weak.lock();
                if (!w || w->closed || !w->hwnd || !std::isfinite(h) || h <= 0.0) return 0;
                auto const& d = w->Def();
                if (d.minHeight) h = (std::max)(h, *d.minHeight);
                if (d.maxHeight) h = (std::min)(h, *d.maxHeight);
                w->targetHeightDip = h;
                if (w->attachedHost) {
                    RepositionAttached(*w->attachedHost);
                    return 0;
                }
                RECT wr{};
                if (GetWindowRect(w->hwnd, &wr)) {
                    int curW = wr.right - wr.left;
                    int newH = (std::max)(1, static_cast<int>(std::lround(h * w->Scale())));
                    if (std::abs((wr.bottom - wr.top) - newH) > 0) {
                        // Anchor top edge (`y` strictly unchanged).
                        SetWindowPos(w->hwnd, nullptr, 0, 0, curW, newH, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                }
                RepositionAttached(*w);
                return 0;
            });
        });
    }
    // `WindowSet(icon:)`: the window's title bar, taskbar button and Alt+Tab
    // show the chosen icon. The executable and its shortcuts keep their own.
    if (def.icon) {
        auto icon = def.icon;
        std::weak_ptr<Win> weak = win;
        Reactive::Run([weak, icon, ctx] {
            std::wstring file = icon(ctx);
            Reactive::Untrack([&] {
                if (auto win = weak.lock(); win && win->hwnd) SetWindowIcons(*win, file);
                return 0;
            });
        });
    }
    if (def.palette) {
        auto palette = def.palette;
        Reactive::Run([palette, ctx] {
            auto value = palette(ctx);
            Reactive::Untrack([&] {
                B::ApplyPalette(value);
                for (auto const& w : all) {
                    if (w && !w->closed) ShowCaptionTheme(*w);
                }
                Snapshot::Schedule();
                return 0;
            });
        });
    }
    if (def.fontFamily) {
        auto fontFamily = def.fontFamily;
        Reactive::Run([fontFamily, ctx] {
            auto value = fontFamily(ctx);
            Reactive::Untrack([&] {
                if (B::globalFontFamily.Peek() != value) {
                    B::globalFontFamily.Set(value);
                    Snapshot::Schedule();
                }
                return 0;
            });
        });
    }
    if (def.accent) {
        auto accent = def.accent;
        Reactive::Run([accent, ctx] {
            int index = accent(ctx);
            Reactive::Untrack([&] {
                if (index < 0 || index >= static_cast<int>(app->accents.size()) || index == shownAccent) return 0;
                shownAccent = index;
                auto [light, dark] = app->accents[index];
                B::ApplyAccent(light, dark);
                Snapshot::Schedule();
                return 0;
            });
        });
    }
}

#if BERN_WINUI
/// Whether the window's page header stands in its title bar.
inline bool UnifiedHeader(Win const& win) { return win.titleBar && !win.owner && win.Def().unified; }

/// The caption buttons as tall as the title bar, which is taller while it
/// holds page header content or trailing tools, and standard (32 DIP) when
/// it holds only the window title or a merged menu bar.
inline void FitCaptionHeight(Win& win) {
    // The native height property requires an extended title bar.
    if (win.initialChromePending || !win.window || !UnifiedHeader(win)) return;
    using winrt::Microsoft::UI::Windowing::TitleBarHeightOption;
    try {
        auto bar = win.window.AppWindow().TitleBar();
        auto wanted = win.unifiedTall.Peek() ? TitleBarHeightOption::Tall : TitleBarHeightOption::Standard;
        if (bar.PreferredHeightOption() != wanted) bar.PreferredHeightOption(wanted);
    } catch (winrt::hresult_error const&) {
    }
}

inline void SyncUnifiedCoverVisibility(Win& win) {
    if (!win.titleBar || win.owner || !win.Def().unified) return;
    bool covered = win.covering.Peek() > 0;
    bool hasHeader = win.unifiedHasHeader.Peek();
    double barHeight = win.unifiedTall.Peek() ? 48.0 : kTitleBarButtonHeight;
    auto childVis = covered ? xaml::Visibility::Collapsed : xaml::Visibility::Visible;
    if (auto content = win.titleBar.Content()) {
        if (content.Visibility() != childVis) content.Visibility(childVis);
        if (content.IsHitTestVisible() != !covered) content.IsHitTestVisible(!covered);
    }
    if (auto trailing = win.titleBar.RightHeader()) {
        if (trailing.Visibility() != childVis) trailing.Visibility(childVis);
        if (trailing.IsHitTestVisible() != !covered) trailing.IsHitTestVisible(!covered);
    }
    double minHeight = covered && hasHeader ? barHeight : 0.0;
    if (win.titleBar.MinHeight() != minHeight) win.titleBar.MinHeight(minHeight);
}

/// `chrome: unified`: the page header in the title bar, its leading part and
/// title after the window's own title and its tools before the caption
/// buttons; what lies between them still moves the window. While there is no
/// header, or a page covers the window, the title bar holds nothing (while a
/// covering page keeps the bar's height steady so caption buttons and layers
/// below do not jump). A header that opens with a text (and no back button)
/// names the window itself, in place of the title bar's icon and title.
inline void PlaceUnifiedHeader(Win& win, controls::Grid const& header, std::shared_ptr<Page> const& page) {
    auto bar = win.titleBar;
    // The template centers the content in the room left for it.
    bar.Resources().Insert(winrt::box_value(L"TitleBarContentHorizontalAlignment"), winrt::box_value(xaml::HorizontalAlignment::Left));
    header.Margin(win.unifiedMenuBar ? xaml::Thickness{0, 0, 0, 0} : xaml::Thickness{16, 0, 0, 0});
    auto tools = page->tools;
    uint32_t at = 0;
    if (header.Children().IndexOf(tools, at)) header.Children().RemoveAt(at);
    tools.Margin(xaml::Thickness{8, 0, 8, 0});
    // Preserve the leading TextBlock's other margins and restore them when
    // it no longer names the window.
    struct NamedText {
        winrt::weak_ref<controls::TextBlock> block;
        xaml::Thickness original{};
        int64_t version = -1;
        bool hasContent = false;
        bool hadContentElem = false;
        bool hadBack = false;
    };
    struct UnifiedCoverState {
        bool initialized = false;
        bool hasHeader = false;
        bool hasContent = false;
        bool hasTrailing = false;
    };
    auto namedText = std::make_shared<NamedText>();
    auto coverState = std::make_shared<UnifiedCoverState>();
    auto refreshing = std::make_shared<bool>(false);
    auto lastBarHeight = std::make_shared<double>(-1.0);
    auto lastLayoutHeight = std::make_shared<double>(-1.0);
    auto expandedHeightKey = winrt::box_value(L"TitleBarExpandedHeight");
    Win* raw = &win;
    std::weak_ptr<Page> weak = page;
    Reactive::Run([raw, bar, header, tools, weak, namedText, coverState, refreshing, lastBarHeight, lastLayoutHeight, expandedHeightKey] {
        auto page = weak.lock();
        if (!page) return;
        page->version.Track();
        bool covered = raw->covering.Get() > 0;
        bool hidden = page->HeaderHidden();
        // Evaluate `Title()` while tracking so dynamic titles update the bar.
        bool hasContent = !hidden && page->HasHeaderContent();
        bool hasTrailing = !hidden && page->HasTools();
        Reactive::Untrack([&] {
            bool hasHeader = hasContent || hasTrailing || raw->unifiedMenuBar;
            bool tall = hasContent || hasTrailing;
            bool shown = !covered && hasHeader;
            double barHeight = tall ? 48.0 : kTitleBarButtonHeight;
            if (*lastBarHeight != barHeight) {
                *lastBarHeight = barHeight;
                bar.Resources().Insert(expandedHeightKey, winrt::box_value(barHeight));
            }
            double wantedHeight = hasHeader ? barHeight : kTitleBarButtonHeight;
            if (*lastLayoutHeight != wantedHeight && media::VisualTreeHelper::GetChildrenCount(bar) > 0) {
                if (auto layoutRoot = media::VisualTreeHelper::GetChild(bar, 0).try_as<controls::Grid>()) {
                    *lastLayoutHeight = wantedHeight;
                    if (layoutRoot.Height() != wantedHeight) layoutRoot.Height(wantedHeight);
                }
            }
            // Keep `header` and `tools` attached to `bar` while a covering page
            // temporarily hides them so covering mount/unmount never pays for
            // synchronous `TitleBar` subtree detach/reattach or `window.Title()`
            // IPC churn; collapsing them disables both rendering and Tab focus.
            xaml::UIElement content = nullptr;
            if (hasHeader) {
                if (raw->unifiedMenuBar && raw->menuBar) {
                    if (!raw->unifiedBarBox) {
                        controls::StackPanel box;
                        box.Orientation(controls::Orientation::Horizontal);
                        box.HorizontalAlignment(xaml::HorizontalAlignment::Left);
                        box.VerticalAlignment(xaml::VerticalAlignment::Center);
                        box.Spacing(8);
                        box.Children().Append(raw->menuBar);
                        raw->unifiedBarBox = box;
                    }
                    auto children = raw->unifiedBarBox.Children();
                    uint32_t headerIndex = 0;
                    bool hasHeaderChild = children.IndexOf(header, headerIndex);
                    if (hasContent && !hasHeaderChild) children.Append(header);
                    else if (!hasContent && hasHeaderChild) children.RemoveAt(headerIndex);
                    content = raw->unifiedBarBox;
                } else if (hasContent) {
                    content = header;
                }
            }
            xaml::UIElement trailing = hasTrailing ? xaml::UIElement(tools) : nullptr;
            bool contentChanged = bar.Content() != content;
            if (contentChanged) bar.Content(content);
            bool rightHeaderChanged = bar.RightHeader() != trailing;
            if (rightHeaderChanged) bar.RightHeader(trailing);
            if (contentChanged || rightHeaderChanged) {
                SyncTitleBarActive(*raw, IsWindowActiveNow(*raw));
            }
            if (raw->unifiedHasHeader.Peek() != hasHeader) raw->unifiedHasHeader.Set(hasHeader);
            bool tallChanged = raw->unifiedTall.Peek() != tall;
            if (tallChanged) raw->unifiedTall.Set(tall);
            bool onlyCoveredChanged = raw->captionInitDone
                && coverState->initialized
                && !contentChanged
                && !rightHeaderChanged
                && coverState->hasHeader == hasHeader
                && coverState->hasContent == hasContent
                && coverState->hasTrailing == hasTrailing;
            coverState->initialized = true;
            coverState->hasHeader = hasHeader;
            coverState->hasContent = hasContent;
            coverState->hasTrailing = hasTrailing;
            if (!onlyCoveredChanged) {
                raw->pendingUnifiedCoverSync = false;
                SyncUnifiedCoverVisibility(*raw);
            }
            bool dragChanged = *refreshing != shown;
            if (dragChanged) *refreshing = shown;
            if (!raw->captionInitDone) {
                if (dragChanged) {
                    try {
                        bar.AutoRefreshDragRegions(shown);
                    } catch (winrt::hresult_error const&) {
                    }
                }
                FitCaptionHeight(*raw);
            } else if (dragChanged || tallChanged || onlyCoveredChanged) {
                QueueTitleBarTweaks(*raw, false, false, false,
                    dragChanged ? std::optional<bool>(shown) : std::nullopt, tallChanged,
                    /*surfaceTheme=*/false, /*titleBarContent=*/false, /*menuBarVisibility=*/false,
                    /*placeHeader=*/false, /*unifiedCoverSync=*/onlyCoveredChanged);
            }
            // A text the header opens with (with no back button before it)
            // names the window. Skip walking `leadingTools` when only `covered`
            // flipped without changing page header contents.
            int64_t ver = page->version.Peek();
            bool hasBack = static_cast<bool>(page->Back());
            bool hasContentElem = static_cast<bool>(content);
            if (namedText->version != ver || namedText->hasContent != hasContent
                || namedText->hadContentElem != hasContentElem || namedText->hadBack != hasBack) {
                namedText->version = ver;
                namedText->hasContent = hasContent;
                namedText->hadContentElem = hasContentElem;
                namedText->hadBack = hasBack;
                controls::TextBlock nameBlock{nullptr};
                if (content && !page->Back()) {
                    if (hasContent)
                    for (auto const& child : page->leadingTools.Children()) {
                        if (child.Visibility() != xaml::Visibility::Visible) continue;
                        if (auto holder = child.try_as<controls::Panel>(); holder && holder.Children().Size() > 0) {
                            nameBlock = Unwrapped(holder.Children().GetAt(0)).try_as<controls::TextBlock>();
                            break;
                        }
                    }
                }
                auto prev = namedText->block.get();
                if (prev && prev != nameBlock) {
                    prev.Margin(namedText->original);
                    namedText->block = nullptr;
                }
                if (nameBlock && nameBlock != prev) {
                    namedText->original = nameBlock.Margin();
                    namedText->block = winrt::make_weak(nameBlock);
                    auto margin = namedText->original;
                    margin.Right = (std::max)(margin.Right, 20.0);
                    nameBlock.Margin(margin);
                }
                bool names = static_cast<bool>(nameBlock);
                if (names != raw->headerNames.Peek()) {
                    raw->headerNames.Set(names);
                    bar.IconSource(names ? nullptr : raw->titleIcon);
                    if (!names) {
                        QueueTitleBarTweaks(*raw, false, true, true, std::nullopt, false);
                    }
                }
            }
            return 0;
        });
    });
}
#endif

#if BERN_WINUI
/// Cached `AppWindow().TitleBar().RightInset()` in DIPs, refreshed only when
/// DPI scale or window width changes so covering layer transitions never make
/// synchronous cross-process COM calls.
inline double CachedRightInsetDip(Win& win, double scale) {
    if (scale <= 0.0) return 0.0;
    if (win.cachedRightInsetDip > 0.0
        && std::abs(win.cachedRightInsetScale - scale) < 1e-4
        && std::abs(win.cachedRightInsetWidth - win.width) < 0.5) {
        return win.cachedRightInsetDip;
    }
    double right = win.rightInset.Peek();
    if (win.window) {
        try {
            double queried = win.window.AppWindow().TitleBar().RightInset() / scale;
            if (queried > 0.0) right = queried;
        } catch (winrt::hresult_error const&) {
        }
    }
    if (right > 0.0) {
        win.cachedRightInsetDip = right;
        win.cachedRightInsetScale = scale;
        win.cachedRightInsetWidth = win.width;
    }
    return right;
}
#endif

/// The page header's margins. While content is under the bars, the header
/// stays below the title bar and any standalone menu bar, and its trailing end
/// keeps clear of the caption buttons' column and 12 more, as a Fluent toolbar
/// does over content that reaches the window's top.
inline void PlaceHeader(Win& win) {
    if (!win.header) return;
    double top = (kWinUI || win.owner || IsBorderless(win)) ? 0.0 : 12.0, trailing = 16;
#if BERN_WINUI
    if (win.underBars.Peek() > 0 && !win.owner) {
        top = B::TitleBarHeight(win);
        if (win.titleBar && win.window && win.titleBar.XamlRoot()) {
            double scale = win.titleBar.XamlRoot().RasterizationScale();
            if (scale > 0 && (!win.menuBar || win.unifiedMenuBar)) trailing = CachedRightInsetDip(win, scale) + 12;
        }
    }
#else
    top += B::TitleBarHeight(win);
#endif
    auto margin = win.header.Margin();
    if (margin.Top != top || margin.Right != trailing) win.header.Margin(xaml::Thickness{16, top, trailing, 8});
}

#if BERN_WINUI
// A replacement OverlappedPresenter has default chrome. A parked HWND
// must return to its declared frame before it can be reused.
inline void ApplyBorderlessFrame(Win& win) {
    try {
        if (auto presenter = win.window.AppWindow().Presenter().try_as<winrt::Microsoft::UI::Windowing::OverlappedPresenter>()) {
            presenter.IsMaximizable(false);
            presenter.IsMinimizable(false);
            presenter.IsResizable(false);
            presenter.SetBorderAndTitleBar(false, false);
            if (win.Def().utility) presenter.IsAlwaysOnTop(win.alwaysOnTopActive);
        }
    } catch (winrt::hresult_error const&) {
    }
    {
        LONG_PTR bStyle = GetWindowLongPtrW(win.hwnd, GWL_STYLE);
        SetWindowLongPtrW(win.hwnd, GWL_STYLE,
            (bStyle & ~(WS_CAPTION | WS_BORDER | WS_DLGFRAME | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU)) | WS_POPUP);
        LONG_PTR bEx = GetWindowLongPtrW(win.hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(win.hwnd, GWL_EXSTYLE, bEx & ~(WS_EX_DLGMODALFRAME | WS_EX_WINDOWEDGE));
        SetWindowPos(win.hwnd, nullptr, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
    ApplyBorderlessCorners(win.hwnd);
}

/// Restore custom title-bar extension and its chrome after leaving `FullScreen`.
/// Entering `FullScreen` turns `ExtendsContentIntoTitleBar` off to work around
/// WinUI 3's 1px top gap (`microsoft-ui-xaml#12138`) and caption-button
/// teardown UAF (`WindowsAppSDK#6981`). Re-enabling it does not re-apply
/// WinUI's first-time transparent caption-button background, cached drag
/// region/insets, or non-default `OverlappedPresenter` flags.
inline void RestoreTitleBar(Win& win) {
    if (!win.window || win.owner || win.attachedHost || win.closed || win.hiddenReusable || !win.hwnd) return;
    auto const& def = win.Def();
    if (def.borderless) {
        if (!win.window.ExtendsContentIntoTitleBar()) win.window.ExtendsContentIntoTitleBar(true);
        ApplyBorderlessFrame(win);
        SyncBorderlessResizeRegions(win);
        return;
    }
    if (def.settings || def.utility || def.resizable == 3) {
        try {
            if (auto presenter = win.window.AppWindow().Presenter().try_as<winrt::Microsoft::UI::Windowing::OverlappedPresenter>()) {
                if (def.settings || def.utility) {
                    presenter.IsMaximizable(false);
                    presenter.IsMinimizable(false);
                }
                if (def.resizable == 3) presenter.IsResizable(false);
                if (def.utility) {
                    presenter.IsAlwaysOnTop(win.alwaysOnTopActive);
                    presenter.IsResizable(def.minWidth.has_value() || def.minHeight.has_value());
                    KeepBelowOverlay(win);
                }
            }
        } catch (winrt::hresult_error const&) {
        }
    }
    // `Window::SetTitleBar` registers a drag region (`NonClientRegionKind::Caption`)
    // only while the title bar element is `Visible` and laid out; if `immersive`
    // collapsed it before leaving `FullScreen`, briefly reveal and lay it out so
    // WinUI re-attaches its caption drag region before `ShowChrome(win, true)`
    // hides it again.
    if (win.titleBar && win.titleBar.Visibility() != xaml::Visibility::Visible) {
        win.titleBar.Visibility(xaml::Visibility::Visible);
        win.titleBar.UpdateLayout();
    }
    if (!win.window.ExtendsContentIntoTitleBar()) {
        win.window.ExtendsContentIntoTitleBar(true);
    }
    if (win.titleBar) {
        win.window.SetTitleBar(nullptr);
        win.window.SetTitleBar(win.titleBar);
    }
    win.captionInitDone = false;
    win.appliedCaptionDark.reset();
    win.captionTargetDark.reset();
    ++win.captionStepGen;
    win.captionSyncQueued = false;
    win.captionBarAppearanceDirty = false;
    win.cachedRightInsetScale = 0.0;
    win.cachedRightInsetWidth = 0.0;
    ShowCaptionTheme(win);
    win.passthroughRects.clear();
    win.coveringCaptionSet = false;
    win.coveringCaptionRect = {};
    win.titleBarInsets = {-1, -1, 0};
    FitCaptionHeight(win);
    if (win.titleBar) {
        FitTitleBarInsets(win);
    }
    PlaceHeader(win);
    if (win.immersive.Peek() && win.idle.Peek()) {
        ShowChrome(win, true);
    } else {
        win.chromeHidden = false;
        if (win.titleBar) ShowTitleBarContent(win.titleBar, win.covering.Peek() == 0);
        QueueTitleBarPassthrough(&win);
    }
    SyncTitleBarActive(win, IsWindowActiveNow(win));
}
#endif

#if !BERN_WINUI
inline void SyncCaptionButtonHeight(Win& win, double height) {
    if (!win.captionButtons || height <= 0) return;
    for (auto const& child : win.captionButtons.Children()) {
        if (auto button = child.try_as<controls::Button>()) {
            if (std::abs(button.Height() - height) > 0.5) button.Height(height);
        }
    }
}

/// The caption buttons for a unified title bar or over a covering page: the
/// system's own stand only on the Win32 title bar, and the system XAML has none.
inline void MakeCaptionButtons(Win& win) {
    if (win.captionButtons) return;
    controls::StackPanel panel;
    panel.Orientation(controls::Orientation::Horizontal);
    panel.HorizontalAlignment(xaml::HorizontalAlignment::Right);
    panel.VerticalAlignment(xaml::VerticalAlignment::Top);
    panel.Visibility(xaml::Visibility::Collapsed);
    controls::Canvas::SetZIndex(panel, 10);
    if (win.root && win.root.RowDefinitions().Size() > 1) {
        controls::Grid::SetRowSpan(panel, static_cast<int32_t>(win.root.RowDefinitions().Size()));
    }
    HWND hwnd = win.hwnd;
    double buttonHeight = win.captionHeight.Peek() > 0 ? win.captionHeight.Peek() : kCaptionButtonHeight;
    // Theme-isolated concrete brushes for XAML Islands caption buttons, aligned
    // with WinUI 3 `AppWindowTitleBar` colors so dark-mode hover states and
    // glyphs stay crisp regardless of OS theme.
    auto captionXaml = [](bool isClose) {
        std::wstring themes;
        for (auto [theme, dark] : {std::pair{L"Default", true}, std::pair{L"Dark", true}, std::pair{L"Light", false}}) {
            wchar_t const* bgOver = isClose ? L"#FFE81123" : (dark ? L"#14FFFFFF" : L"#0F000000");
            wchar_t const* bgPressed = isClose ? L"#FFF1707A" : (dark ? L"#0EFFFFFF" : L"#0A000000");
            wchar_t const* fgRest = dark ? L"#FFFFFFFF" : L"#FF000000";
            wchar_t const* fgOver = isClose ? L"#FFFFFFFF" : (dark ? L"#FFFFFFFF" : L"#FF000000");
            wchar_t const* fgPressed = isClose ? L"#FFFFFFFF" : (dark ? L"#C8FFFFFF" : L"#A0000000");
            wchar_t const* fgDisabled = dark ? L"#A0FFFFFF" : L"#73000000";
            themes += std::wstring(L"<ResourceDictionary x:Key=\"") + theme + L"\">"
                L"<SolidColorBrush x:Key=\"ButtonBackground\" Color=\"#00000000\" />"
                L"<SolidColorBrush x:Key=\"ButtonBackgroundPointerOver\" Color=\"" + bgOver + L"\" />"
                L"<SolidColorBrush x:Key=\"ButtonBackgroundPressed\" Color=\"" + bgPressed + L"\" />"
                L"<SolidColorBrush x:Key=\"ButtonBackgroundDisabled\" Color=\"#00000000\" />"
                L"<SolidColorBrush x:Key=\"ButtonBorderBrush\" Color=\"#00000000\" />"
                L"<SolidColorBrush x:Key=\"ButtonBorderBrushPointerOver\" Color=\"#00000000\" />"
                L"<SolidColorBrush x:Key=\"ButtonBorderBrushPressed\" Color=\"#00000000\" />"
                L"<SolidColorBrush x:Key=\"ButtonBorderBrushDisabled\" Color=\"#00000000\" />"
                L"<SolidColorBrush x:Key=\"ButtonForeground\" Color=\"" + fgRest + L"\" />"
                L"<SolidColorBrush x:Key=\"ButtonForegroundPointerOver\" Color=\"" + fgOver + L"\" />"
                L"<SolidColorBrush x:Key=\"ButtonForegroundPressed\" Color=\"" + fgPressed + L"\" />"
                L"<SolidColorBrush x:Key=\"ButtonForegroundDisabled\" Color=\"" + fgDisabled + L"\" />"
                L"</ResourceDictionary>";
        }
        return LR"(<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"><ResourceDictionary.ThemeDictionaries>)" +
            themes + L"</ResourceDictionary.ThemeDictionaries></ResourceDictionary>";
    };
    auto normalCaptionXaml = captionXaml(false);
    auto closeCaptionXaml = captionXaml(true);
    auto add = [&](wchar_t const* glyph, std::function<UINT()> command, bool isClose = false) {
        controls::FontIcon icon;
        icon.FontFamily(media::FontFamily(L"Segoe MDL2 Assets"));
        icon.Glyph(glyph);
        icon.FontSize(10);
        controls::Button button;
        button.Content(icon);
        Styles::Restyle(button, isClose ? closeCaptionXaml : normalCaptionXaml);
        button.Width(kCaptionButtonWidth);
        button.Height(buttonHeight);
        button.MinWidth(0);
        button.MinHeight(0);
        button.Padding(xaml::Thickness{0, 0, 0, 0});
        button.BorderThickness(xaml::Thickness{0, 0, 0, 0});
        button.CornerRadius(xaml::CornerRadius{0, 0, 0, 0});
        button.IsTabStop(false);
        button.Click([hwnd, command](auto&&, auto&&) { PostMessageW(hwnd, WM_SYSCOMMAND, command(), 0); });
        panel.Children().Append(button);
        return button;
    };
    auto named = [&](controls::Button const& button, UINT command) {
        auto name = SystemName(hwnd, command);
        B::SetToolTip(button, winrt::box_value(name));
        xaml::Automation::AutomationProperties::SetName(button, name);
    };
    if (GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_MINIMIZEBOX) named(add(L"\uE921", [] { return SC_MINIMIZE; }), SC_MINIMIZE);
    if (GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_MAXIMIZEBOX)
        win.zoomButton = add(L"\uE922", [hwnd] { return IsZoomed(hwnd) ? SC_RESTORE : SC_MAXIMIZE; });
    auto close = add(L"\uE8BB", [] { return SC_CLOSE; }, true);
    named(close, SC_CLOSE);
    win.root.Children().Append(panel);
    win.captionButtons = panel;
    double stripW = CaptionStripWidth(win);
    if (std::abs(win.rightInset.Peek() - stripW) > 0.5) win.rightInset.Set(stripW);
    if (win.unifiedCaptionCol) win.unifiedCaptionCol.Width(xaml::GridLength{stripW, xaml::GridUnitType::Pixel});
    ShowZoom(win);
    ShowCaptionTheme(win);
}

/// Build the unified title bar row for a `chrome: unified` XAML Islands window:
/// app icon, optional window title or merged `MenuBar`, empty drag spacer,
/// optional trailing tools, and reserved room for the caption buttons.
inline void BuildUnifiedTitleBar(Win& win, controls::Grid const& host, bool hasMenuBar) {
    controls::RowDefinition titleRow;
    titleRow.Height(AutoLength());
    controls::RowDefinition hostRow;
    hostRow.Height(Star());
    win.root.RowDefinitions().Append(titleRow);
    win.root.RowDefinitions().Append(hostRow);

    controls::Grid bar;
    bar.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    bar.VerticalAlignment(xaml::VerticalAlignment::Top);
    bar.Height(kCaptionButtonHeight);
    bar.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
    bar.ColumnDefinitions().Append(Column(AutoLength()));
    bar.ColumnDefinitions().Append(Column(Star()));
    bar.ColumnDefinitions().Append(Column(AutoLength()));
    auto captionCol = Column(xaml::GridLength{0, xaml::GridUnitType::Pixel});
    bar.ColumnDefinitions().Append(captionCol);

    controls::StackPanel leading;
    leading.Orientation(controls::Orientation::Horizontal);
    leading.HorizontalAlignment(xaml::HorizontalAlignment::Left);
    leading.VerticalAlignment(xaml::VerticalAlignment::Center);
    leading.Margin(xaml::Thickness{10, 0, 0, 0});
    leading.Spacing(6);

    controls::Image icon;
    icon.Width(16.0);
    icon.Height(16.0);
    icon.Stretch(media::Stretch::Uniform);
    icon.VerticalAlignment(xaml::VerticalAlignment::Center);
    icon.IsHitTestVisible(false);
    leading.Children().Append(icon);

    controls::TextBlock title;
    title.FontSize(12.0);
    title.VerticalAlignment(xaml::VerticalAlignment::Center);
    title.TextTrimming(xaml::TextTrimming::CharacterEllipsis);
    title.Margin(xaml::Thickness{2, 0, 8, 0});
    title.IsHitTestVisible(false);
    if (hasMenuBar) title.Visibility(xaml::Visibility::Collapsed);
    leading.Children().Append(title);

    if (hasMenuBar) {
        controls::MenuBar menuBar;
        menuBar.HorizontalAlignment(xaml::HorizontalAlignment::Left);
        menuBar.VerticalAlignment(xaml::VerticalAlignment::Center);
        menuBar.MinHeight(kTitleBarButtonHeight);
        menuBar.Height(kTitleBarButtonHeight);
        menuBar.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
        leading.Children().Append(menuBar);
        win.menuBar = menuBar;
        win.unifiedMenuBar = true;
    }

    controls::Grid::SetColumn(leading, 0);
    bar.Children().Append(leading);

    controls::Border spacer;
    spacer.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
    spacer.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    spacer.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    controls::Grid::SetColumn(spacer, 1);
    bar.Children().Append(spacer);

    controls::ContentPresenter trailing;
    trailing.VerticalAlignment(xaml::VerticalAlignment::Center);
    controls::Grid::SetColumn(trailing, 2);
    bar.Children().Append(trailing);

    controls::Grid::SetRow(bar, 0);
    win.root.Children().Append(bar);
    win.hostRow = 1;
    controls::Grid::SetRow(host, 1);
    win.root.Children().Append(host);

    win.unifiedTitleBar = bar;
    win.unifiedLeading = leading;
    win.unifiedTitleIcon = icon;
    win.unifiedTitleText = title;
    win.unifiedDragSpacer = spacer;
    win.unifiedTrailing = trailing;
    win.unifiedCaptionCol = captionCol;

    MakeCaptionButtons(win);

    Win* raw = &win;
    std::weak_ptr<bool> alive = win.life;
    spacer.SizeChanged([raw, alive](auto&&, auto&&) {
        if (alive.expired() || raw->closed) return;
        QueueDragBarSync(raw);
    });
    bar.SizeChanged([raw, alive](auto&&, auto&&) {
        if (alive.expired() || raw->closed) return;
        if (raw->unifiedTitleBar && !raw->fullscreen.Peek() && !raw->owner) {
            double h = raw->unifiedTitleBar.ActualHeight();
            if (h > 0 && std::abs(raw->captionHeight.Peek() - h) > 0.5) raw->captionHeight.Set(h);
        }
        raw->barLayoutTick.Set(raw->barLayoutTick.Peek() + 1);
        PlaceHeader(*raw);
        QueueDragBarSync(raw);
    });
}

/// Take the title bar away while a page covers a non-unified window, or bring
/// it back: the page reaches the window's top edge and only the caption
/// buttons stay, in the page's appearance.
inline void ShowBare(Win& win, bool bare) {
    if (win.bare == bare) return;
    win.bare = bare;
    if (bare) {
        EnsureDragBars(win);
        MakeCaptionButtons(win);
    }
    if (win.captionButtons) win.captionButtons.Visibility(bare ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
    SetWindowPos(win.hwnd, nullptr, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    win.barLayoutTick.Set(win.barLayoutTick.Peek() + 1);
    PlaceDragBar(win);
    PlaceHeader(win);
}

/// Synchronize XAML Islands title bar, caption buttons, menu bar and drag bar
/// across normal, unified, covering-overlay, immersive and fullscreen states.
inline void SyncUnifiedChrome(Win& win) {
    if (win.closed || win.owner || !win.hwnd) return;
    bool unified = UsesUnifiedBar(win);
    bool full = win.fullscreen.Peek();
    bool hidden = win.chromeHidden || full;
    bool covered = win.covering.Peek() > 0;
    if (!unified) {
        bool wantBare = covered && !full && !win.immersive.Peek();
        ShowBare(win, wantBare);
        SyncMenuBarVisibility(win);
        ShowCaptionTheme(win);
        PlaceDragBar(win);
        return;
    }
    if (!win.captionButtons) MakeCaptionButtons(win);
    if (win.unifiedTitleBar) {
        win.unifiedTitleBar.Visibility(hidden ? xaml::Visibility::Collapsed : xaml::Visibility::Visible);
        win.unifiedTitleBar.Opacity(covered ? 0.0 : 1.0);
        win.unifiedTitleBar.IsHitTestVisible(!covered);
    }
    if (win.captionButtons) {
        win.captionButtons.Visibility(hidden ? xaml::Visibility::Collapsed : xaml::Visibility::Visible);
    }
    SyncMenuBarVisibility(win);
    UpdateUnifiedActive(win, win.focused);
    ShowCaptionTheme(win);
    win.barLayoutTick.Set(win.barLayoutTick.Peek() + 1);
    PlaceHeader(win);
    PlaceDragBar(win);
}

/// `chrome: unified` on XAML Islands: place the page header in the unified
/// title bar row beside any merged `MenuBar`, and its trailing tools before
/// the caption buttons.
inline void PlaceUnifiedHeader(Win& win, controls::Grid const& header, std::shared_ptr<Page> const& page) {
    header.Margin(win.unifiedMenuBar ? xaml::Thickness{4, 0, 0, 0} : xaml::Thickness{10, 0, 0, 0});
    auto tools = page->tools;
    uint32_t at = 0;
    if (header.Children().IndexOf(tools, at)) header.Children().RemoveAt(at);
    tools.Margin(xaml::Thickness{8, 0, 8, 0});
    struct NamedText {
        winrt::weak_ref<controls::TextBlock> block;
        xaml::Thickness original{};
    };
    auto namedText = std::make_shared<NamedText>();
    Win* raw = &win;
    std::weak_ptr<Page> weak = page;
    Reactive::Run([raw, header, tools, weak, namedText] {
        auto page = weak.lock();
        if (!page || !raw->unifiedTitleBar) return;
        page->version.Track();
        bool covered = raw->covering.Get() > 0;
        bool hidden = page->HeaderHidden();
        bool hasContent = !hidden && page->HasHeaderContent();
        bool hasTrailing = !hidden && page->HasTools();
        Reactive::Untrack([&] {
            bool hasHeader = hasContent || hasTrailing || raw->unifiedMenuBar;
            bool tall = hasContent || hasTrailing;
            bool shown = !covered && hasHeader;
            double barHeight = tall ? 48.0 : kCaptionButtonHeight;
            if (std::abs(raw->unifiedTitleBar.Height() - barHeight) > 0.5) raw->unifiedTitleBar.Height(barHeight);
            if (std::abs(raw->captionHeight.Peek() - barHeight) > 0.5) raw->captionHeight.Set(barHeight);
            SyncCaptionButtonHeight(*raw, barHeight);
            if (raw->unifiedLeading) {
                auto children = raw->unifiedLeading.Children();
                uint32_t headerIndex = 0;
                bool hasHeaderChild = children.IndexOf(header, headerIndex);
                if (shown && hasContent && !hasHeaderChild) children.Append(header);
                else if ((!shown || !hasContent) && hasHeaderChild) children.RemoveAt(headerIndex);
            }
            if (raw->unifiedTrailing) {
                xaml::UIElement trailing = shown && hasTrailing ? xaml::UIElement(tools) : nullptr;
                if (raw->unifiedTrailing.Content() != trailing) raw->unifiedTrailing.Content(trailing);
            }
            if (raw->unifiedHasHeader.Peek() != (hasContent || hasTrailing)) raw->unifiedHasHeader.Set(hasContent || hasTrailing);
            if (raw->unifiedTall.Peek() != tall) raw->unifiedTall.Set(tall);
            controls::TextBlock nameBlock{nullptr};
            if (shown && hasContent && !page->Back()) {
                for (auto const& child : page->leadingTools.Children()) {
                    if (child.Visibility() != xaml::Visibility::Visible) continue;
                    if (auto holder = child.try_as<controls::Panel>(); holder && holder.Children().Size() > 0) {
                        nameBlock = Unwrapped(holder.Children().GetAt(0)).try_as<controls::TextBlock>();
                        break;
                    }
                }
            }
            auto prev = namedText->block.get();
            if (prev && prev != nameBlock) {
                prev.Margin(namedText->original);
                namedText->block = nullptr;
            }
            if (nameBlock && nameBlock != prev) {
                namedText->original = nameBlock.Margin();
                namedText->block = winrt::make_weak(nameBlock);
                auto margin = namedText->original;
                margin.Right = (std::max)(margin.Right, 20.0);
                nameBlock.Margin(margin);
            }
            bool names = static_cast<bool>(nameBlock);
            if (names != raw->headerNames.Peek()) {
                raw->headerNames.Set(names);
                if (raw->unifiedTitleIcon) {
                    raw->unifiedTitleIcon.Visibility(names ? xaml::Visibility::Collapsed : xaml::Visibility::Visible);
                }
                if (raw->unifiedTitleText) {
                    raw->unifiedTitleText.Visibility((names || raw->unifiedMenuBar) ? xaml::Visibility::Collapsed : xaml::Visibility::Visible);
                }
            }
            raw->barLayoutTick.Set(raw->barLayoutTick.Peek() + 1);
            QueueDragBarSync(raw);
            return 0;
        });
    });
}
#endif

inline bool IsInteractiveOrigin(IInspectable const& origin, xaml::UIElement const& stopAt) {
    for (auto node = origin.try_as<xaml::DependencyObject>(); node && node != stopAt; node = media::VisualTreeHelper::GetParent(node)) {
        if (node.try_as<controls::Primitives::ButtonBase>() || node.try_as<controls::Primitives::RangeBase>()
            || node.try_as<controls::Primitives::Thumb>() || node.try_as<controls::Primitives::ScrollBar>()
            || node.try_as<controls::ToggleSwitch>() || node.try_as<controls::TextBox>()
            || node.try_as<controls::PasswordBox>() || node.try_as<controls::AutoSuggestBox>()
            || node.try_as<controls::ComboBox>() || node.try_as<controls::ListViewBase>()
            || node.try_as<controls::MenuBarItem>()) {
            return true;
        }
#if BERN_WINUI
        if (node.try_as<controls::SelectorBar>() || node.try_as<controls::SelectorBarItem>()) return true;
#endif
        if (auto tb = node.try_as<controls::TextBlock>(); tb && tb.IsTextSelectionEnabled()) return true;
    }
    return false;
}

inline bool IsPointerDragStillPressed(xaml::Input::PointerRoutedEventArgs const& args) {
    if (args.Pointer().PointerDeviceType() == PointerKind::Mouse) {
        int vk = GetSystemMetrics(SM_SWAPBUTTON) ? VK_RBUTTON : VK_LBUTTON;
        return (GetAsyncKeyState(vk) & 0x8000) != 0;
    }
    return args.Pointer().IsInContact();
}

inline void BeginPointerWindowDrag(Win& w) {
    if (!w.movingOrSizing) {
        w.movingOrSizing = true;
#if BERN_WINUI
        SyncIdleCursor(w);
#else
        SyncWin10DragBackdrop(w, true);
#endif
        w.dragMonitor = MonitorFromWindow(w.hwnd, MONITOR_DEFAULTTONEAREST);
        w.dragDpi = GetDpiForWindow(w.hwnd);
        bern::CompositorClock::Acquire();
    }
}

inline void EndPointerWindowDrag(Win& w, xaml::UIElement const& surface) {
    if (surface) {
        try {
            surface.ReleasePointerCaptures();
        } catch (winrt::hresult_error const&) {
        }
    }
    if (w.movingOrSizing) {
        w.movingOrSizing = false;
        bern::CompositorClock::Release();
#if BERN_WINUI
        SyncIdleCursor(w);
        FlushWindowPosToWinUI(w.hwnd);
#else
        SyncWin10DragBackdrop(w, false);
#endif
    }
    SavePersistedFrame(w);
    if (!w.attachedChildren.empty()) RepositionAttached(w);
    w.ScheduleReport();
}

inline void FinishDragSurface(Win& w, xaml::UIElement const& surface) {
    bool wasArmed = w.bgDragArmed;
    bool wasActive = w.bgDragActive || w.bgResizeEdge != 0;
    w.bgDragArmed = false;
    w.bgDragActive = false;
    w.bgResizeEdge = 0;
    if (wasActive) {
        EndPointerWindowDrag(w, surface);
    } else if (wasArmed && surface) {
        try {
            surface.ReleasePointerCaptures();
        } catch (winrt::hresult_error const&) {
        }
    }
}

inline void WireBackgroundDrag(std::shared_ptr<Win> const& win) {
    if (!win || !win->root) return;
    std::weak_ptr<Win> weak = win;
    auto finishBgDrag = [](Win& w) { FinishDragSurface(w, w.root); };
    using PointerHandler = xaml::Input::PointerEventHandler;
    win->root.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(PointerHandler([weak](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        auto w = weak.lock();
        if (!w || w->closed || !w->hwnd || w->Def().passThrough) return;
        auto props = args.GetCurrentPoint(nullptr).Properties();
        if (!props.IsLeftButtonPressed() && !args.Pointer().IsInContact()) return;
        POINT cursor{};
        GetCursorPos(&cursor);
#if BERN_WINUI
        if (int edge = BorderlessResizeEdgeAt(*w, cursor)) {
            RECT wr{};
            if (GetWindowRect(w->hwnd, &wr)) {
                w->bgResizeEdge = edge;
                w->bgResizeStartRect = wr;
                w->bgDragOrigin = cursor;
                w->bgDragActive = true;
                w->bgDragArmed = false;
                try {
                    w->root.CapturePointer(args.Pointer());
                } catch (winrt::hresult_error const&) {
                }
                return;
            }
        }
#endif
        if (IsInteractiveOrigin(args.OriginalSource(), w->root)) return;
        w->bgDragArmed = true;
        w->bgDragActive = false;
        w->bgResizeEdge = 0;
        w->bgDragOrigin = cursor;
        RECT wr{};
        if (GetWindowRect(w->hwnd, &wr)) {
            w->bgDragWinOrigin = {wr.left, wr.top};
        }
        try {
            w->root.CapturePointer(args.Pointer());
        } catch (winrt::hresult_error const&) {
        }
    })), false);
    win->root.AddHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(PointerHandler([weak, finishBgDrag](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        auto w = weak.lock();
        if (!w || w->closed || !w->hwnd || (!w->bgDragArmed && !w->bgDragActive && w->bgResizeEdge == 0)) return;
        if (!IsPointerDragStillPressed(args)) {
            finishBgDrag(*w);
            return;
        }
        POINT now{};
        if (!GetCursorPos(&now)) return;
#if BERN_WINUI
        if (w->bgResizeEdge != 0) {
            ApplyBorderlessResize(*w, now);
            return;
        }
#endif
        if (!w->bgDragActive) {
            if (std::abs(now.x - w->bgDragOrigin.x) < 4 && std::abs(now.y - w->bgDragOrigin.y) < 4) return;
            w->bgDragArmed = false;
            w->bgDragActive = true;
            BeginPointerWindowDrag(*w);
        }
        args.Handled(true);
        int nx = w->bgDragWinOrigin.x + (now.x - w->bgDragOrigin.x);
        int ny = w->bgDragWinOrigin.y + (now.y - w->bgDragOrigin.y);
        RECT cur{};
        bool hasCur = GetWindowRect(w->hwnd, &cur) != FALSE;
        if (hasCur) {
            SnapFloatingWindowPos(*w, nx, ny, cur.right - cur.left, cur.bottom - cur.top);
        }
        if (!hasCur || cur.left != nx || cur.top != ny) {
            SetWindowPos(w->hwnd, nullptr, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    })), true);
    win->root.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(PointerHandler([weak, finishBgDrag](auto&&, auto&&) {
        if (auto w = weak.lock()) finishBgDrag(*w);
    })), true);
    win->root.AddHandler(xaml::UIElement::PointerCaptureLostEvent(), winrt::box_value(PointerHandler([weak, finishBgDrag](auto&&, auto&&) {
        if (auto w = weak.lock()) finishBgDrag(*w);
    })), true);
    win->root.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(PointerHandler([weak, finishBgDrag](auto&&, auto&&) {
        if (auto w = weak.lock()) finishBgDrag(*w);
    })), true);
}

/// Edge resize only for borderless windows that declare explicit
/// `WindowDragArea`s: content-area drags never move the window, while edge
/// drags still resize it.
inline void WireBorderlessEdgeResize(std::shared_ptr<Win> const& win) {
#if BERN_WINUI
    if (!win || !win->root) return;
    std::weak_ptr<Win> weak = win;
    using PointerHandler = xaml::Input::PointerEventHandler;
    win->root.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(PointerHandler([weak](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        auto w = weak.lock();
        if (!w || w->closed || !w->hwnd || w->Def().passThrough) return;
        auto props = args.GetCurrentPoint(nullptr).Properties();
        if (!props.IsLeftButtonPressed() && !args.Pointer().IsInContact()) return;
        POINT cursor{};
        if (!GetCursorPos(&cursor)) return;
        if (int edge = BorderlessResizeEdgeAt(*w, cursor)) {
            RECT wr{};
            if (GetWindowRect(w->hwnd, &wr)) {
                w->bgResizeEdge = edge;
                w->bgResizeStartRect = wr;
                w->bgDragOrigin = cursor;
                w->bgDragActive = true;
                w->bgDragArmed = false;
                try {
                    w->root.CapturePointer(args.Pointer());
                } catch (winrt::hresult_error const&) {
                }
            }
        }
    })), false);
    win->root.AddHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(PointerHandler([weak](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        auto w = weak.lock();
        if (!w || w->closed || !w->hwnd || w->bgResizeEdge == 0) return;
        if (!IsPointerDragStillPressed(args)) {
            FinishDragSurface(*w, w->root);
            return;
        }
        POINT now{};
        if (GetCursorPos(&now)) ApplyBorderlessResize(*w, now);
    })), true);
    win->root.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(PointerHandler([weak](auto&&, auto&&) {
        if (auto w = weak.lock(); w && w->bgResizeEdge != 0) FinishDragSurface(*w, w->root);
    })), true);
    win->root.AddHandler(xaml::UIElement::PointerCaptureLostEvent(), winrt::box_value(PointerHandler([weak](auto&&, auto&&) {
        if (auto w = weak.lock(); w && w->bgResizeEdge != 0) FinishDragSurface(*w, w->root);
    })), true);
#else
    (void)win;
#endif
}

/// Wire a `WindowDragArea` element so primary-button presses outside
/// interactive controls drag the host window.
inline void WireDragArea(Win* rawWin, xaml::UIElement const& surface) {
    if (!rawWin || !surface) return;
    std::weak_ptr<bool> alive = rawWin->life;
    auto weakSurface = winrt::make_weak(surface);
    using PointerHandler = xaml::Input::PointerEventHandler;
    surface.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(PointerHandler([rawWin, alive, weakSurface](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        if (alive.expired() || rawWin->closed || !rawWin->hwnd || rawWin->owner || rawWin->Def().passThrough) return;
        auto props = args.GetCurrentPoint(nullptr).Properties();
        if (!props.IsLeftButtonPressed() && !args.Pointer().IsInContact()) return;
        auto surf = weakSurface.get();
        if (!surf) return;
        POINT cursor{};
        if (!GetCursorPos(&cursor)) return;
#if BERN_WINUI
        if (IsBorderless(*rawWin) && BorderlessResizeEdgeAt(*rawWin, cursor) != 0) return;
#endif
        if (IsInteractiveOrigin(args.OriginalSource(), surf)) return;
        rawWin->bgDragArmed = true;
        rawWin->bgDragActive = false;
        rawWin->bgResizeEdge = 0;
        rawWin->bgDragOrigin = cursor;
        RECT wr{};
        if (GetWindowRect(rawWin->hwnd, &wr)) {
            rawWin->bgDragWinOrigin = {wr.left, wr.top};
        }
        args.Handled(true);
        try {
            surf.CapturePointer(args.Pointer());
        } catch (winrt::hresult_error const&) {
        }
    })), false);
    surface.AddHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(PointerHandler([rawWin, alive, weakSurface](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        if (alive.expired() || rawWin->closed || !rawWin->hwnd || (!rawWin->bgDragArmed && !rawWin->bgDragActive)) return;
        auto surf = weakSurface.get();
        if (!surf) return;
        if (!IsPointerDragStillPressed(args)) {
            FinishDragSurface(*rawWin, surf);
            return;
        }
        POINT now{};
        if (!GetCursorPos(&now)) return;
        if (!rawWin->bgDragActive) {
            if (std::abs(now.x - rawWin->bgDragOrigin.x) < 4 && std::abs(now.y - rawWin->bgDragOrigin.y) < 4) return;
            rawWin->bgDragArmed = false;
            rawWin->bgDragActive = true;
            BeginPointerWindowDrag(*rawWin);
        }
        args.Handled(true);
        int nx = rawWin->bgDragWinOrigin.x + (now.x - rawWin->bgDragOrigin.x);
        int ny = rawWin->bgDragWinOrigin.y + (now.y - rawWin->bgDragOrigin.y);
        RECT cur{};
        bool hasCur = GetWindowRect(rawWin->hwnd, &cur) != FALSE;
        if (hasCur) {
            SnapFloatingWindowPos(*rawWin, nx, ny, cur.right - cur.left, cur.bottom - cur.top);
        }
        if (!hasCur || cur.left != nx || cur.top != ny) {
            SetWindowPos(rawWin->hwnd, nullptr, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    })), true);
    surface.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(PointerHandler([rawWin, alive, weakSurface](auto&&, auto&&) {
        if (alive.expired() || rawWin->closed) return;
        if (auto surf = weakSurface.get()) FinishDragSurface(*rawWin, surf);
    })), true);
    surface.AddHandler(xaml::UIElement::PointerCaptureLostEvent(), winrt::box_value(PointerHandler([rawWin, alive, weakSurface](auto&&, auto&&) {
        if (alive.expired() || rawWin->closed) return;
        if (auto surf = weakSurface.get()) FinishDragSurface(*rawWin, surf);
    })), true);
    surface.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(PointerHandler([rawWin, alive, weakSurface](auto&&, auto&&) {
        if (alive.expired() || rawWin->closed) return;
        if (auto surf = weakSurface.get()) FinishDragSurface(*rawWin, surf);
    })), true);
}

inline controls::Control FindTextInputOrigin(IInspectable const& origin, xaml::UIElement const& stopAt) {
    for (auto node = origin.try_as<xaml::DependencyObject>(); node && node != stopAt; node = media::VisualTreeHelper::GetParent(node)) {
        if (auto tb = node.try_as<controls::TextBox>()) return tb;
        if (auto pb = node.try_as<controls::PasswordBox>()) return pb;
        if (auto asb = node.try_as<controls::AutoSuggestBox>()) return asb;
#if BERN_WINUI
        if (auto nb = node.try_as<controls::NumberBox>()) return nb;
#endif
    }
    return nullptr;
}

/// Allow explicit clicks on text-entry controls inside a `noActivate` window
/// to acquire keyboard focus while keeping buttons/sliders non-activating.
inline void WireNoActivateTextFocus(std::shared_ptr<Win> const& win) {
    if (!win || !win->root) return;
    std::weak_ptr<Win> weak = win;
    using PointerHandler = xaml::Input::PointerEventHandler;
    win->root.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(PointerHandler([weak](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        auto w = weak.lock();
        if (!w || w->closed || !w->hwnd || w->owner || w->Def().passThrough) return;
        auto input = FindTextInputOrigin(args.OriginalSource(), w->root);
        if (!input) return;
        if (GetForegroundWindow() != w->hwnd) {
            SetForegroundWindow(w->hwnd);
#if !BERN_WINUI
            if (w->island && IsWindow(w->island)) SetFocus(w->island);
#endif
            input.Focus(xaml::FocusState::Pointer);
        }
    })), true);
}

/// The window's content, title, failure bar and window-level behavior, in
/// `root`; for every kind of window.
inline void Mount(std::shared_ptr<Win> const& win, controls::Grid const& host, std::shared_ptr<Page> const& page) {
    auto const& def = win->Def();
    if (def.palette) B::hasRuntimePalette = true;
    if (def.fontFamily) B::hasGlobalFontFamily = true;
    auto initialLang = Wide(bern::Text::PeekLanguage());
    if (win->root) {
        win->root.Language(initialLang);
        win->root.ActualThemeChanged([](auto&&, auto&&) { B::themeTick.Set(B::themeTick.Peek() + 1); });
        // Track `window.hovered` across the XAML visual tree (works on both WinUI 3 and XAML Islands).
        std::weak_ptr<Win> weakHover = win;
        using PointerHandler = xaml::Input::PointerEventHandler;
        win->root.AddHandler(xaml::UIElement::PointerEnteredEvent(), winrt::box_value(PointerHandler([weakHover](auto&&, auto&&) {
            if (auto w = weakHover.lock()) MarkHovered(*w);
        })), true);
        win->root.AddHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(PointerHandler([weakHover](auto&&, auto&&) {
            if (auto w = weakHover.lock()) MarkHovered(*w);
        })), true);
        win->root.AddHandler(xaml::UIElement::PointerExitedEvent(), winrt::box_value(PointerHandler([weakHover](auto&&, auto&&) {
            if (auto w = weakHover.lock()) ScheduleHoverLeave(*w);
        })), true);
        if (IsBorderless(*win) && !def.passThrough) {
            if (!def.hasDragArea) WireBackgroundDrag(win);
            else WireBorderlessEdgeResize(win);
        }
        if (def.noActivate && !def.passThrough) WireNoActivateTextFocus(win);
    }
    if (win->sheet) win->sheet.Language(initialLang);
    auto content = MakeFlex();
    controls::Grid body;
    controls::RowDefinition headerRow;
    headerRow.Height(AutoLength());
    controls::RowDefinition contentRow;
    contentRow.Height(Star());
    body.RowDefinitions().Append(headerRow);
    body.RowDefinitions().Append(contentRow);
    auto failures = MakeFailures(*win);
    win->failures = failures;
    host.Children().Append(body);
    host.Children().Append(failures);
    // Above the content: copies of shared elements while they move.
    controls::Canvas overlay;
    overlay.IsHitTestVisible(false);
    if (win->root.RowDefinitions().Size() > 1) controls::Grid::SetRowSpan(overlay, static_cast<int32_t>(win->root.RowDefinitions().Size()));
    win->root.Children().Append(overlay);
    win->overlay = overlay;
    Win* raw = win.get();
    win->root.SizeChanged([raw](auto&&, xaml::SizeChangedEventArgs const& args) {
        PlaceHeader(*raw);
#if !BERN_WINUI
        if (!raw->owner) QueueModalPopupBoundsSync(raw);
#endif
        if (args.NewSize().Width > 0) {
            raw->width = args.NewSize().Width;
            raw->size.Set(SizeOf(raw->width));
        }
        // `window.short`: shorter than the compact breakpoint.
        if (args.NewSize().Height > 0) raw->isShort.Set(args.NewSize().Height < app->catalog.compactBelow.value_or(0));
    });
    win->scope->Run([&] {
        auto header = Header(page, nullptr, false);
        bool unified = false;
#if BERN_WINUI
        unified = UnifiedHeader(*win);
#else
        unified = UsesUnifiedBar(*win);
#endif
        if (unified) PlaceUnifiedHeader(*win, header, page);
        if (!unified) {
            header.Margin(IsBorderless(*win) ? xaml::Thickness{0, 0, 0, 0} : xaml::Thickness{16, (kWinUI || win->owner) ? 0.0 : 12.0, 16, 8});
            body.Children().Append(header);
        }
        controls::Grid holder;
        controls::Grid::SetRow(holder, 1);
        body.Children().Append(holder);
        holder.Children().Append(content);
        raw->host = host;
        // In the title bar the header has no row of its own to place.
        if (!unified) raw->header = header;
        raw->holder = holder;
        // `under_bars`: while such a layer is shown the content spans the
        // header's row and, under the title bar, the window's; the bars
        // stay above it.
        auto lastUnder = std::make_shared<std::optional<bool>>();
        Reactive::Run([raw, lastUnder] {
            bool under = raw->underBars.Get() > 0;
            Reactive::Untrack([&] {
                bool firstRun = !lastUnder->has_value();
                bool changed = firstRun || **lastUnder != under;
                *lastUnder = under;
                if (changed) {
                    int32_t holderRow = under ? 0 : 1;
                    int32_t holderSpan = under ? 2 : 1;
                    if (controls::Grid::GetRow(raw->holder) != holderRow) controls::Grid::SetRow(raw->holder, holderRow);
                    if (controls::Grid::GetRowSpan(raw->holder) != holderSpan) controls::Grid::SetRowSpan(raw->holder, holderSpan);
                    if (raw->header) controls::Canvas::SetZIndex(raw->header, under ? 1 : 0);
                    if (raw->root && raw->root.RowDefinitions().Size() > 1 && !raw->owner) {
                        int32_t totalRows = static_cast<int32_t>(raw->root.RowDefinitions().Size());
                        int32_t hostRow = under ? 0 : raw->hostRow;
                        int32_t hostSpan = under ? totalRows : 1;
                        if (controls::Grid::GetRow(raw->host) != hostRow) controls::Grid::SetRow(raw->host, hostRow);
                        if (controls::Grid::GetRowSpan(raw->host) != hostSpan) controls::Grid::SetRowSpan(raw->host, hostSpan);
                        int32_t barZ = under ? 1 : 0;
#if BERN_WINUI
                        if (raw->titleBar && controls::Canvas::GetZIndex(raw->titleBar) != barZ)
                            controls::Canvas::SetZIndex(raw->titleBar, barZ);
#else
                        if (raw->unifiedTitleBar && controls::Canvas::GetZIndex(raw->unifiedTitleBar) != barZ)
                            controls::Canvas::SetZIndex(raw->unifiedTitleBar, barZ);
#endif
                        if (raw->menuBar && !raw->unifiedMenuBar) controls::Canvas::SetZIndex(raw->menuBar, under ? 1 : 0);
                    }
                }
#if BERN_WINUI
                if (firstRun || (changed && (raw->covering.Peek() == 0 || !raw->titleBar))) {
                    PlaceHeader(*raw);
                } else if (changed) {
                    QueueTitleBarTweaks(*raw, false, false, false, std::nullopt, false,
                        /*surfaceTheme=*/false, /*titleBarContent=*/false, /*menuBarVisibility=*/false, /*placeHeader=*/true);
                }
#else
                PlaceHeader(*raw);
                ShowCaptionTheme(*raw);
#endif
                return 0;
            });
        });
#if BERN_WINUI
        auto lastCoveringSync = std::make_shared<std::optional<std::pair<bool, bool>>>();
        Reactive::Run([raw, lastCoveringSync] {
            bool covered = raw->covering.Get() > 0;
            bool full = raw->fullscreen.Get();
            Reactive::Untrack([&] {
                bool firstRun = !lastCoveringSync->has_value();
                bool changed = firstRun || (*lastCoveringSync)->first != covered || (*lastCoveringSync)->second != full;
                *lastCoveringSync = std::make_pair(covered, full);
                if (firstRun) {
                    if (raw->titleBar && !raw->owner) ShowTitleBarContent(raw->titleBar, !covered);
                    SyncMenuBarVisibility(*raw);
                    PlaceHeader(*raw);
                } else if (changed) {
                    QueueTitleBarTweaks(*raw, false, false, false, std::nullopt, false,
                        /*surfaceTheme=*/false, /*titleBarContent=*/true, /*menuBarVisibility=*/true, /*placeHeader=*/true);
                }
                QueueTitleBarPassthrough(raw);
                return 0;
            });
        });
        // Single window-level observer for caption & title-bar theme updates so
        // `underBars` + `covering` batches invoke `ShowCaptionTheme` strictly once.
        Reactive::Run([raw] {
            raw->barLook.Get();
            raw->underBars.Get();
            raw->covering.Get();
            raw->fullscreen.Get();
            raw->unifiedHasHeader.Get();
            Reactive::Untrack([&] {
                ShowCaptionTheme(*raw);
                return 0;
            });
        });
        auto hostLayoutToken = host.LayoutUpdated([weakWin = std::weak_ptr<Win>(win)](auto&&, auto&&) {
            if (auto current = weakWin.lock(); current && !current->closed && current->covering.Peek() > 0) QueueTitleBarPassthrough(current.get());
        });
        Reactive::OnCleanup([weakHost = winrt::make_weak(host), hostLayoutToken] {
            if (auto h = weakHost.get()) h.LayoutUpdated(hostLayoutToken);
        });
#else
        Reactive::Run([raw] {
            (void)raw->covering.Get();
            (void)raw->fullscreen.Get();
            (void)raw->immersive.Get();
            (void)raw->barLook.Get();
            Reactive::Untrack([&] {
                if (raw->owner) return 0;
                SyncUnifiedChrome(*raw);
                return 0;
            });
        });
        auto hostLayoutToken = host.LayoutUpdated([weakWin = std::weak_ptr<Win>(win)](auto&&, auto&&) {
            if (auto current = weakWin.lock(); current && !current->closed && current->covering.Peek() > 0) QueueDragBarSync(current.get());
        });
        Reactive::OnCleanup([weakHost = winrt::make_weak(host), hostLayoutToken] {
            if (auto h = weakHost.get()) h.LayoutUpdated(hostLayoutToken);
        });
#endif
        Ctx ctx;
        ctx.win = raw;
        // Controls written in the window itself are named after it.
        ctx.comp = def.id;
        ctx.page = page;
        ctx = ctx.WithShown(win->windowShown).WithPageSurfaces(win->windowSurfaces);
        // Apply window theme, runtime palette, accent, and font before building
        // controls so initial `{ThemeResource}` lookups see the right dictionaries.
        FollowTheme(win, ctx);
        def.render(Parent::Window(content), ctx);
        Reactive::Run([holder, raw] { holder.IsHitTestVisible(!raw->pending.Get().has_value()); });
        if (def.idleAfter) TrackIdle(win, *def.idleAfter, def.idleEnabled ? std::function<bool()>([enabled = def.idleEnabled, ctx] { return enabled(ctx); }) : nullptr);
        if (def.immersive) {
            auto immersive = def.immersive;
            Reactive::Run([raw, immersive, ctx] {
                bool on = immersive(ctx);
                bool idle = raw->idle.Get();
                Reactive::Untrack([&] {
                    if (raw->immersive.Peek() != on) raw->immersive.Set(on);
                    // Keep the window's caption buttons visible while controls
                    // are shown (`!idle`), hiding them only once the window
                    // goes idle, matching macOS.
                    bool hideChrome = on && idle;
                    if (!raw->owner && raw->chromeHidden != hideChrome) ShowChrome(*raw, hideChrome);
#if BERN_WINUI
                    SyncIdleCursor(*raw);
#else
                    HideCursor(on && idle);
#endif
                    return 0;
                });
            });
#if !BERN_WINUI
            Reactive::OnCleanup([] { HideCursor(false); });
#endif
        }
        if (def.keepScreenOn) {
            auto keepScreenOn = def.keepScreenOn;
            Reactive::Run([raw, keepScreenOn, ctx] {
                bool on = keepScreenOn(ctx);
                Reactive::Untrack([&] {
                    raw->keepScreenOnRequested = on;
                    SyncKeepScreenOn(*raw);
                    return 0;
                });
            });
            Reactive::OnCleanup([raw] {
                raw->keepScreenOnRequested = false;
                SyncKeepScreenOn(*raw, false);
            });
        }
    });
}

// A sheet already owns its XamlRoot's native dialog slot. Keep its
// content mounted and use the same dialog for a close decision.
inline void QueueSheetDecision(std::shared_ptr<Win> const& win, PendingClose const& pending, controls::ContentDialogResult result);

// Block the entire editor (including its header and keyboard traversal),
// leaving only the native dialog's decision buttons interactive.
inline void BindSheetEditor(std::shared_ptr<Win> const& win, controls::ContentDialog const& dialog) {
    controls::ContentControl editor;
    editor.IsTabStop(false);
    editor.HorizontalContentAlignment(xaml::HorizontalAlignment::Stretch);
    editor.VerticalContentAlignment(xaml::VerticalAlignment::Stretch);
    editor.Content(win->root);
    dialog.Content(editor);
    auto inside = [editor](controls::Control const& control) {
        if (!control) return false;
        for (auto node = control.as<xaml::DependencyObject>(); node; node = media::VisualTreeHelper::GetParent(node)) {
            if (node == editor) return true;
        }
        return false;
    };
    auto previous = std::make_shared<winrt::weak_ref<controls::Control>>();
    Reactive::Run([weak = std::weak_ptr<Win>(win), editor, inside, previous] {
        auto target = weak.lock();
        if (!target || target->closed) return;
        auto pending = target->pending.Get();
        if (!pending && editor.IsEnabled()) return;
        if (pending && editor.IsEnabled()) {
            *previous = winrt::weak_ref<controls::Control>{};
            try {
                if (auto root = editor.XamlRoot()) {
                    if (auto focused = xaml::Input::FocusManager::GetFocusedElement(root)) {
                        if (auto control = focused.try_as<controls::Control>(); inside(control)) *previous = winrt::make_weak(control);
                    }
                }
            } catch (winrt::hresult_error const&) {
                // Losing the old focus must not prevent disabling the editor.
            }
        }
        editor.IsEnabled(!pending);
        // The template creates or removes the buttons after the text changes.
        Host::Post([weak, instance = target->generation, pending, inside, saved = *previous] {
            auto live = weak.lock();
            if (!live || live->closed || live->allowClose || live->generation != instance || !live->sheet) return;
            auto current = live->pending.Peek();
            if (pending ? !current || current->id != pending->id : current.has_value()) return;
            try {
                auto dialog = live->sheet;
                if (!dialog.IsLoaded()) return;
                if (pending) {
                    // Never choose Discard as the initial keyboard target.
                    if (auto last = xaml::Input::FocusManager::FindLastFocusableElement(dialog)) {
                        auto cancel = last.try_as<controls::Button>();
                        if (cancel && winrt::unbox_value_or<winrt::hstring>(cancel.Content(), L"") == dialog.CloseButtonText()
                            && cancel.Focus(xaml::FocusState::Programmatic)) return;
                    }
                    dialog.Focus(xaml::FocusState::Programmatic);
                } else {
                    if (auto control = saved.get(); inside(control) && control.Focus(xaml::FocusState::Programmatic)) return;
                    B::EnsureModalFocus(dialog, live->root);
                }
            } catch (winrt::hresult_error const&) {
                // The focused subtree can disappear during a native transition.
            }
        });
    });
}

inline void SheetConfirmation(controls::ContentDialog const& dialog, controls::TextBlock const& title, std::optional<PendingClose> const& pending) {
    using Button = controls::ContentDialogButton;
    if (!pending) {
        dialog.DefaultButton(Button::None);
        dialog.PrimaryButtonText(L"");
        dialog.SecondaryButtonText(L"");
        dialog.CloseButtonText(L"");
        return;
    }
    auto detail = bern::Text::Tr(pending->canSave ? "bern.close.save_detail" : "bern.close.discard_detail");
    title.Text(pending->message + L"\n" + detail);
    title.TextWrapping(xaml::TextWrapping::Wrap);
    dialog.CloseButtonText(bern::Text::Tr("bern.close.cancel"));
    dialog.PrimaryButtonText(bern::Text::Tr(pending->canSave ? "bern.close.save" : "bern.close.discard"));
    dialog.SecondaryButtonText(pending->canSave ? bern::Text::Tr("bern.close.dont_save") : winrt::hstring{});
    dialog.DefaultButton(pending->canSave ? Button::Primary : Button::Close);
}

inline void SheetUnavailable(std::shared_ptr<Win> const& win, uint64_t instance, controls::ContentDialog const& dialog, bool opened);

inline void SheetReleased(std::shared_ptr<Win> const& owner, std::shared_ptr<Win> const& sheet);

/// Show a dialog window's content dialog; it stays until the window closes.
inline winrt::fire_and_forget ShowSheet(std::shared_ptr<Win> win) {
    auto dialog = win->sheet;
    if (!dialog) co_return;
    auto const instance = win->generation;
    std::weak_ptr<Win> owner = Find(win->owner);
    try {
        if (auto host = owner.lock(); host && host->root && dialog.XamlRoot() != host->root.XamlRoot()) {
            dialog.XamlRoot(host->root.XamlRoot());
        }
        co_await dialog.ShowAsync();
    } catch (winrt::hresult_error const& error) {
        Report("dialog window " + win->id + ": " + Utf8(error.message()));
        SheetUnavailable(win, instance, dialog, win->sheetOpened);
    }
    // Hide can complete synchronously inside a close callback. Wait until
    // that stack has unwound before using the same XamlRoot again.
    Host::Post([owner, win] { SheetReleased(owner.lock(), win); });
}

inline bool SheetRootBusy(Win const& owner) {
    auto const& host = owner.modalHost;
    return owner.dialog || owner.pending.Peek().has_value() || !host->presentedSheet.expired()
        || host->showing || !host->stack.empty();
}

// The existing session and its mounted controls survive a failed ShowAsync.
// Opening or activating the same keyed window retries that exact content.
inline void RetrySheet(std::shared_ptr<Win> const& win, std::shared_ptr<Win> const& owner) {
    if (win->closed || win->allowClose || owner->closed || owner->hiddenReusable || owner->allowClose
        || win->pending.Peek() || win->dialog || SheetRootBusy(*owner)) {
        throw Fault{"target_unavailable", "the dialog cannot be shown yet"};
    }
    win->sheet = std::exchange(win->retrySheet, nullptr);
    owner->modalHost->presentedSheet = win;
    ShowSheet(win);
    if (win->closed || !win->sheet) throw Fault{"target_unavailable", "the dialog could not reopen"};
}

// Never call Hide inside a cancelled Closing event, even for a clean draft.
inline void QueueSheetClose(std::shared_ptr<Win> const& win) {
    Host::Post([weak = std::weak_ptr<Win>(win), instance = win->generation,
                revision = win->closeRevision, dialog = win->sheet] {
        auto target = weak.lock();
        if (!target || target->closed || target->hiddenReusable || target->allowClose
            || target->generation != instance || target->sheet != dialog || target->closeRevision != revision
            || target->pending.Peek() || target->closeAfterSave) return;
        RequestCloseSafely(target);
    });
}

/// A dialog window: a content dialog over the window it belongs to, the
/// primary window when it is open.
inline std::string OpenDialog(std::shared_ptr<Win> const& win) {
    auto const& def = win->Def();
    std::shared_ptr<Win> owner;
    for (auto const& candidate : all)
        if (!candidate->owner && candidate.get() != win.get() && (!owner || candidate->Def().id == app->catalog.primary)) owner = candidate;
    if (!owner || owner->closed || owner->hiddenReusable || owner->allowClose || !owner->root || !owner->root.XamlRoot()) {
        std::erase(all, win);
        throw Fault{"target_unavailable", "`" + def.id + "` shows over a window, and none is open"};
    }
    // A second content dialog would fail ShowAsync on this root. Reject
    // the new instance before mounting it or touching the existing sheet.
    bool occupied = SheetRootBusy(*owner)
        || std::any_of(all.begin(), all.end(), [&](auto const& other) {
            return other && !other->closed && other->owner == owner.get();
        });
    if (occupied) {
        std::erase(all, win);
        throw Fault{"target_unavailable", "the window already has a dialog"};
    }
    win->owner = owner.get();
    win->hwnd = owner->hwnd;
    controls::Grid root;
    win->root = root;
    controls::Grid host;
    root.Children().Append(host);
    auto page = std::make_shared<Page>();
    page->win = win.get();
    controls::ContentDialog dialog;
    if (auto style = Styles::Named(L"DefaultContentDialogStyle")) dialog.Style(style);
    // The declared size, within what a dialog allows.
    auto resources = dialog.Resources();
    if (def.width) {
        resources.Insert(winrt::box_value(L"ContentDialogMinWidth"), winrt::box_value(*def.width));
        resources.Insert(winrt::box_value(L"ContentDialogMaxWidth"), winrt::box_value((std::max)(*def.width, 320.0)));
    }
    if (def.height) resources.Insert(winrt::box_value(L"ContentDialogMinHeight"), winrt::box_value(*def.height));
    resources.Insert(winrt::box_value(L"ContentDialogPadding"), winrt::box_value(xaml::Thickness{0, 0, 0, 0}));
    dialog.XamlRoot(owner->root.XamlRoot());
    dialog.RequestedTheme(owner->root.ActualTheme());
#if !BERN_WINUI
    B::ApplySystemDialogChrome(dialog, B::IsDark(owner->root));
#endif
    win->sheet = dialog;
    auto titleKey = def.title;
    win->scope->Run([&] {
        if (def.close) BindSheetEditor(win, dialog);
        else dialog.Content(root);
        Reactive::Run([dialog, titleKey, weak = std::weak_ptr<Win>(win)] {
            controls::TextBlock title;
            title.Text(bern::Text::Tr(titleKey));
            if (auto sheet = weak.lock(); sheet && sheet->Def().close) {
                SheetConfirmation(dialog, title, sheet->pending.Get());
            }
            if (auto style = Styles::TextStyle("title2")) title.Style(style);
            title.Margin(xaml::Thickness{24, 20, 24, 0});
            dialog.Title(title);
        });
    });
    // A content dialog is as wide as declared, else at most 548, within
    // the window it shows over.
    SizeBeforeLayout(*win, (std::min)(def.width ? (std::max)(*def.width, 320.0) : 548.0, owner->width),
        def.height.value_or(INFINITY));
    Mount(win, host, page);
    // A mount watch can close the sheet or its owner before ShowAsync.
    if (win->closed || owner->closed || owner->hiddenReusable) {
        throw Fault{"target_unavailable", "the dialog closed while mounting"};
    }
    std::weak_ptr<Win> weak = win;
    // Its frame is known once laid out.
    root.SizeChanged([weak](auto&&, auto&&) {
        if (auto win = weak.lock()) win->ScheduleReport();
    });
    dialog.Opened([weak](controls::ContentDialog const& sender, auto&&) {
        auto target = weak.lock();
        if (!target || target->closed || target->sheet != sender) return;
        target->sheetOpened = true;
        target->windowShown.Set(true);
        target->ScheduleReport();
    });
    // Escape and the system's close go through the close protocol.
    dialog.Closing([weak](controls::ContentDialog const&, controls::ContentDialogClosingEventArgs const& args) {
        auto win = weak.lock();
        if (!win || win->allowClose) return;
        args.Cancel(true);
        if (auto pending = win->pending.Peek()) {
            QueueSheetDecision(win, *pending, args.Result());
        } else {
            QueueSheetClose(win);
        }
    });
#if !BERN_WINUI
    std::weak_ptr<Win> weakOwner = owner;
    dialog.Opened([weak, weakOwner](auto&&, auto&&) {
        auto w = weak.lock();
        auto ow = weakOwner.lock();
        if (!w || !ow || ow->closed || !ow->root) return;
        auto theme = w->sheet ? w->sheet.RequestedTheme() : ow->root.ActualTheme();
        if (theme == xaml::ElementTheme::Default) theme = ow->root.ActualTheme();
        if (w->sheet) B::ApplySystemDialogChrome(w->sheet, theme == xaml::ElementTheme::Dark);
        B::SyncModalSmokeTheme(ow->root, theme);
        QueueModalPopupBoundsSync(ow.get());
    });
#endif
    if (!def.appearance && !def.windowAppearance) {
        auto ownerRoot = owner->root;
        auto ownerThemeToken = ownerRoot.ActualThemeChanged([weak, ownerRoot](auto&&, auto&&) {
            auto w = weak.lock();
            if (!w || w->closed) return;
            auto sheet = w->sheet ? w->sheet : w->retrySheet;
            if (!sheet) return;
            auto theme = ownerRoot.ActualTheme();
            sheet.RequestedTheme(theme);
#if !BERN_WINUI
            B::ApplySystemDialogChrome(sheet, theme == xaml::ElementTheme::Dark);
            if (w->sheet) B::SyncModalSmokeTheme(ownerRoot, theme);
#endif
        });
        win->scope->Run([ownerRoot, ownerThemeToken] {
            Reactive::OnCleanup([ownerRoot, ownerThemeToken] { ownerRoot.ActualThemeChanged(ownerThemeToken); });
        });
    }
    owner->modalHost->presentedSheet = win;
    ShowSheet(win);
    if (win->closed || !win->sheet) throw Fault{"target_unavailable", "the dialog could not open"};
    win->ScheduleReport();
    Snapshot::Schedule();
    return win->id;
}

/// Open a window of `kind`, or show the one already open. Returns the
/// instance id.
/// Whether `overlay` currently has an unlocked free overlay rect.
inline bool OverlayActive(std::string const& overlay) {
    if (overlay.empty()) return true;
    double ox = 0, oy = 0, ow = 0, oh = 0;
    return bern_overlay_rect(reinterpret_cast<uint8_t const*>(overlay.data()), overlay.size(), &ox, &oy, &ow, &oh) != 0;
}

/// Position a window anchored to an overlay beside that overlay on the same
/// monitor's work area when first opened. Returns false if the overlay is
/// absent, locked, or taskbar-anchored.
inline bool PlaceBesideOverlay(Win& win) {
    auto const& def = win.Def();
    if (def.overlay.empty()) return true;
    double ox = 0, oy = 0, ow = 0, oh = 0;
    if (!bern_overlay_rect(reinterpret_cast<uint8_t const*>(def.overlay.data()), def.overlay.size(), &ox, &oy, &ow, &oh)) {
        return false;
    }
    RECT owner{
        static_cast<LONG>(std::lround(ox)),
        static_cast<LONG>(std::lround(oy)),
        static_cast<LONG>(std::lround(ox + ow)),
        static_cast<LONG>(std::lround(oy + oh)),
    };
    RECT self{};
    if (!GetWindowRect(win.hwnd, &self)) return true;
    LONG width = self.right - self.left;
    LONG height = self.bottom - self.top;
    MONITORINFO monitor{sizeof(MONITORINFO)};
    GetMonitorInfoW(MonitorFromRect(&owner, MONITOR_DEFAULTTONEAREST), &monitor);
    RECT work = monitor.rcWork;
    LONG gap = static_cast<LONG>(std::lround(8.0 * win.Scale()));
    LONG maxX = (std::max)(work.left, work.right - width);
    LONG maxY = (std::max)(work.top, work.bottom - height);
    auto clampX = [&](LONG v) { return (std::clamp)(v, work.left, maxX); };
    auto clampY = [&](LONG v) { return (std::clamp)(v, work.top, maxY); };
    LONG centerX = clampX((owner.left + owner.right - width) / 2);
    LONG centerY = clampY((owner.top + owner.bottom - height) / 2);
    LONG x = 0, y = 0;
    if (owner.right + gap + width <= work.right) {
        x = owner.right + gap;
        y = centerY;
    } else if (owner.left - gap - width >= work.left) {
        x = owner.left - gap - width;
        y = centerY;
    } else if (owner.top - gap - height >= work.top) {
        x = centerX;
        y = owner.top - gap - height;
    } else if (owner.bottom + gap + height <= work.bottom) {
        x = centerX;
        y = owner.bottom + gap;
    } else {
        std::pair<LONG, LONG> const candidates[4] = {
            {clampX(owner.right + gap), centerY},
            {clampX(owner.left - gap - width), centerY},
            {centerX, clampY(owner.top - gap - height)},
            {centerX, clampY(owner.bottom + gap)},
        };
        auto overlap = [&](LONG cx, LONG cy) -> long long {
            LONG ix = (std::min)(cx + width, owner.right) - (std::max)(cx, owner.left);
            LONG iy = (std::min)(cy + height, owner.bottom) - (std::max)(cy, owner.top);
            return (ix > 0 && iy > 0) ? static_cast<long long>(ix) * static_cast<long long>(iy) : 0LL;
        };
        long long best = overlap(candidates[0].first, candidates[0].second);
        x = candidates[0].first;
        y = candidates[0].second;
        for (int i = 1; i < 4; ++i) {
            long long score = overlap(candidates[i].first, candidates[i].second);
            if (score < best) {
                best = score;
                x = candidates[i].first;
                y = candidates[i].second;
            }
        }
    }
    HWND insertAfter = OverlayHwnd(def.overlay);
    if (!insertAfter || insertAfter == win.hwnd) insertAfter = HWND_TOPMOST;
    SetWindowPos(win.hwnd, insertAfter, static_cast<int>(x), static_cast<int>(y), 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
    return true;
}

inline void RepositionAttached(Win& host, bool forceZOrder) {
    if (host.closed || !host.hwnd || host.attachedChildren.empty()) return;
    RECT hr{};
    if (!GetWindowRect(host.hwnd, &hr)) return;
    double scale = host.Scale();
    if (scale <= 0.0) scale = 1.0;
    int hostW = hr.right - hr.left;
    HWND insertAfter = HWND_NOTOPMOST;
    if (host.alwaysOnTopActive) {
        HWND overlayAfter = LowestActiveOverlayHwnd(host.hwnd);
        if (!host.Def().overlay.empty()) {
            if (HWND anchored = OverlayHwnd(host.Def().overlay); anchored && anchored != host.hwnd) {
                overlayAfter = anchored;
            }
        }
        insertAfter = overlayAfter ? overlayAfter : HWND_TOPMOST;
    }

    struct Pending {
        Win* child;
        int x;
        int y;
        int w;
        int h;
        bool sizeChanged;
        bool zChanged;
        UINT flags;
    };
    std::vector<Pending> batch;
    batch.reserve(host.attachedChildren.size());

    for (auto const& child : host.attachedChildren) {
        if (!child || child->closed || !child->hwnd) continue;
        auto const& cdef = child->Def();
        int insetPx = static_cast<int>(std::lround(cdef.attachInset * scale));
        int gapPx = static_cast<int>(std::lround(cdef.attachGap * scale));
        int stripW = (std::max)(1, hostW - 2 * insetPx);
        double hDip = child->targetHeightDip > 0.5 ? child->targetHeightDip : cdef.height.value_or(0.0);
        if (hDip <= 0.5 && child->root) {
            double desired = child->root.DesiredSize().Height;
            if (desired > 0.5) hDip = desired;
        }
        if (hDip <= 0.5) hDip = cdef.minHeight.value_or(36.0);
        if (cdef.minHeight) hDip = (std::max)(hDip, *cdef.minHeight);
        if (cdef.maxHeight) hDip = (std::min)(hDip, *cdef.maxHeight);
        int stripH = (std::max)(1, static_cast<int>(std::lround(hDip * scale)));
        int x = hr.left + insetPx;
        int y = (cdef.attachEdge == 1 /* Top */) ? (hr.top - gapPx - stripH) : (hr.bottom + gapPx);
#if !BERN_WINUI
        y += static_cast<int>(std::lround(child->attachedAnimOffsetDip * scale));
#endif

        auto& cached = child->attachedPlacement;
        bool posChanged = !cached.valid || cached.x != x || cached.y != y;
        bool sizeChanged = !cached.valid || cached.w != stripW || cached.h != stripH;
        bool zChanged = forceZOrder || !cached.valid || cached.insertAfter != insertAfter;
        if (!posChanged && !sizeChanged && !zChanged) continue;

        UINT flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        if (!posChanged) flags |= SWP_NOMOVE;
        if (!sizeChanged) flags |= SWP_NOSIZE;
        if (!zChanged) flags |= SWP_NOZORDER;
        batch.push_back(Pending{child.get(), x, y, stripW, stripH, sizeChanged, zChanged, flags});
    }

    if (batch.empty()) return;

    HDWP hdwp = BeginDeferWindowPos(static_cast<int>(batch.size()));
    bool committed = false;
    if (hdwp) {
        for (auto const& item : batch) {
            hdwp = DeferWindowPos(hdwp, item.child->hwnd, item.zChanged ? insertAfter : nullptr,
                item.x, item.y, item.w, item.h, item.flags);
            if (!hdwp) break;
        }
        if (hdwp) committed = EndDeferWindowPos(hdwp) != FALSE;
    }
    if (!committed) {
        for (auto const& item : batch) {
            SetWindowPos(item.child->hwnd, item.zChanged ? insertAfter : nullptr,
                item.x, item.y, item.w, item.h, item.flags);
        }
    }

    for (auto const& item : batch) {
        auto& cached = item.child->attachedPlacement;
        cached.x = item.x;
        cached.y = item.y;
        cached.w = item.w;
        cached.h = item.h;
        cached.insertAfter = insertAfter;
        cached.valid = true;
#if !BERN_WINUI
        if (item.sizeChanged && item.child->island && IsWindow(item.child->island)) {
            SetWindowPos(item.child->island, nullptr, 0, 0, item.w, item.h,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
#endif
    }
}

inline void CloseAttachedWindows(Win& host) {
    auto children = std::move(host.attachedChildren);
    host.attachedChildren.clear();
    for (auto& child : children) {
        if (!child || child->closed) continue;
        child->closed = true;
        child->allowClose = true;
        if (child->hoverTimerId && child->hwnd) {
            KillTimer(child->hwnd, child->hoverTimerId);
            child->hoverTimerId = 0;
        }
        child->scope->Dispose();
        DeferredDispose::FlushAll();
        B::AllProbes().erase(child.get());
        child->attachedPlacement = {};
#if BERN_WINUI
        if (child->hwnd) originals.erase(child->hwnd);
        child->setBackdropDark = nullptr;
        child->backdropHandle = nullptr;
        if (child->window) {
            try {
                child->window.Close();
            } catch (winrt::hresult_error const&) {
            }
            child->window = nullptr;
        }
#else
        child->attachedBackdrop = nullptr;
        child->attachedAnimOffsetDip = 0.0;
        if (child->source) {
            child->source.Content(nullptr);
            child->source.Close();
            child->source = nullptr;
        }
        child->island = nullptr;
        if (child->hwnd && IsWindow(child->hwnd)) {
            Win10Backdrop::RescueCoreWindow(child->hwnd);
            ShowWindow(child->hwnd, SW_HIDE);
            DestroyWindow(child->hwnd);
        }
#endif
        child->hwnd = nullptr;
        child->attachedHost = nullptr;
        child->life.reset();
    }
}

inline void OpenAttachedWindows(std::shared_ptr<Win> const& host) {
    if (!host || host->closed || !host->hwnd || host->owner || host->attachedHost) return;
    auto const& windows = app->windows;
    std::string const& hostKindId = host->Def().id;
    for (size_t i = 0; i < windows.size(); ++i) {
        auto const& cdef = windows[i];
        if (cdef.attachTo != hostKindId) continue;
        auto child = std::make_shared<Win>();
        child->kind = static_cast<int>(i);
        child->id = host->id + ":" + cdef.id;
        child->attachedHost = host.get();

        controls::Grid childRoot;
        childRoot.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
        childRoot.Opacity(0.0);
        child->root = childRoot;
#if !BERN_WINUI
        controls::Border attachedBackdrop;
        attachedBackdrop.CornerRadius(xaml::CornerRadius{6, 6, 6, 6});
        attachedBackdrop.IsHitTestVisible(false);
        childRoot.Children().Append(attachedBackdrop);
        child->attachedBackdrop = attachedBackdrop;
#endif
        controls::Grid childHostGrid;
        childRoot.Children().Append(childHostGrid);

#if BERN_WINUI
        xaml::Window childWin;
        child->window = childWin;
        {
            HWND childHwnd = nullptr;
            winrt::check_hresult(childWin.as<IWindowNative>()->get_WindowHandle(&childHwnd));
            child->hwnd = childHwnd;
        }
        childWin.Title(bern::Text::Tr(cdef.title));
        childWin.ExtendsContentIntoTitleBar(true);
        childWin.Content(childRoot);
        try {
            if (auto presenter = childWin.AppWindow().Presenter().try_as<winrt::Microsoft::UI::Windowing::OverlappedPresenter>()) {
                presenter.IsMaximizable(false);
                presenter.IsMinimizable(false);
                presenter.IsResizable(false);
                presenter.SetBorderAndTitleBar(false, false);
            }
            childWin.AppWindow().IsShownInSwitchers(false);
        } catch (winrt::hresult_error const&) {
        }
        SetWindowLongPtrW(child->hwnd, GWLP_HWNDPARENT, reinterpret_cast<LONG_PTR>(host->hwnd));
        LONG_PTR cStyle = GetWindowLongPtrW(child->hwnd, GWL_STYLE);
        SetWindowLongPtrW(child->hwnd, GWL_STYLE,
            (cStyle & ~(WS_CAPTION | WS_BORDER | WS_DLGFRAME | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU)) | WS_POPUP);
        LONG_PTR ex = GetWindowLongPtrW(child->hwnd, GWL_EXSTYLE);
        ex = (ex | WS_EX_TOOLWINDOW) & ~(WS_EX_APPWINDOW | WS_EX_DLGMODALFRAME | WS_EX_WINDOWEDGE);
        if (cdef.noActivate || cdef.passThrough) ex |= WS_EX_NOACTIVATE;
        if (cdef.passThrough) ex |= WS_EX_TRANSPARENT;
        SetWindowLongPtrW(child->hwnd, GWL_EXSTYLE, ex);
        ApplyBorderlessCorners(child->hwnd);
        SetWindowPos(child->hwnd, nullptr, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        originals[child->hwnd] = reinterpret_cast<WNDPROC>(SetWindowLongPtrW(child->hwnd, GWLP_WNDPROC, reinterpret_cast<LONG_PTR>(Subclass)));
#else
        RegisterClassOnce();
        DWORD exStyle = WS_EX_TOOLWINDOW;
        if (cdef.noActivate || cdef.passThrough) exStyle |= WS_EX_NOACTIVATE;
        if (cdef.passThrough) exStyle |= WS_EX_TRANSPARENT;
        if (host->alwaysOnTopActive) exStyle |= WS_EX_TOPMOST;
        child->hwnd = CreateWindowExW(exStyle, kWindowClass, L"", WS_POPUP | WS_CLIPCHILDREN, 0, 0, 1, 1,
            host->hwnd, nullptr, GetModuleHandleW(nullptr), nullptr);
        if (!child->hwnd) continue;
        xaml::Hosting::DesktopWindowXamlSource source;
        child->source = source;
        auto native = source.as<IDesktopWindowXamlSourceNative>();
        winrt::check_hresult(native->AttachToWindow(child->hwnd));
        winrt::check_hresult(native->get_WindowHandle(&child->island));
        source.Content(childRoot);
        Win10Backdrop::EnableXamlTransparency();
        {
            MARGINS margins{-1, -1, -1, -1};
            DwmExtendFrameIntoClientArea(child->hwnd, &margins);
        }
        Win10Backdrop::SetAccent(child->hwnd, Win10Backdrop::ACCENT_DISABLED, 0);
#endif
        if (!cdef.windowAppearance) {
            child->appearanceMode = host->appearanceMode;
            if (!host->appearanceMode.empty()) childRoot.RequestedTheme(B::ThemeNamed(host->appearanceMode));
        }
        double initH = cdef.height.value_or(cdef.minHeight.value_or(36.0));
        child->targetHeightDip = initH;
        SizeBeforeLayout(*child, (std::max)(1.0, host->width - 2.0 * cdef.attachInset), initH);
        auto childPage = std::make_shared<Page>();
        childPage->win = child.get();
        Mount(child, childHostGrid, childPage);
        UpdateFrameTheme(*child);
        ApplyBackdrop(*child);
        host->attachedChildren.push_back(child);
        RepositionAttached(*host, true);

        std::weak_ptr<Win> weakChild = child;
        std::weak_ptr<Win> weakHost = host;
#if !BERN_WINUI
        childRoot.ActualThemeChanged([weakChild](auto&&, auto&&) {
            if (auto c = weakChild.lock(); c && !c->closed) {
                UpdateFrameTheme(*c);
                ApplyBackdrop(*c);
            }
        });
#endif
        if (!cdef.height && !cdef.dynamicHeight) {
            childRoot.SizeChanged([weakHost](auto&&, auto&&) {
                if (auto h = weakHost.lock(); h && !h->closed) RepositionAttached(*h);
            });
        }
        auto animateShown = [weakChild](bool show) {
            auto c = weakChild.lock();
            if (!c || c->closed || !c->hwnd || !c->attachedHost) return;
            if (c->attachedShown == show && (show ? (IsWindowVisible(c->hwnd) != 0) : (IsWindowVisible(c->hwnd) == 0))) return;
            c->attachedShown = show;
            uint64_t gen = ++c->attachedAnimGen;
            double hiddenY = c->Def().attachEdge == 1 /* Top */ ? 6.0 : -6.0;
#if BERN_WINUI
            RepositionAttached(*c->attachedHost, show);
            media::TranslateTransform tr;
            if (auto existing = c->root.RenderTransform().try_as<media::TranslateTransform>()) tr = existing;
            else c->root.RenderTransform(tr);
            if (show && !IsWindowVisible(c->hwnd)) {
                c->root.Opacity(0.0);
                tr.Y(hiddenY);
                if (!c->attachedShownOnce && c->window) {
                    c->attachedShownOnce = true;
                    try {
                        c->window.AppWindow().Show(false);
                    } catch (winrt::hresult_error const&) {
                        ShowWindow(c->hwnd, SW_SHOWNOACTIVATE);
                    }
                    ApplyBackdrop(*c);
                    RepositionAttached(*c->attachedHost, true);
                } else {
                    ShowWindow(c->hwnd, SW_SHOWNOACTIVATE);
                }
            }
            double fromOpacity = c->root.Opacity();
            double toOpacity = show ? 1.0 : 0.0;
            double fromY = tr.Y();
            double toY = show ? 0.0 : hiddenY;
            constexpr int kSteps = 10; // ~160ms smooth fade + slide
            for (int step = 1; step <= kSteps; ++step) {
                Host::After(std::chrono::milliseconds(step * 16), [weakChild, gen, step, kSteps, fromOpacity, toOpacity, fromY, toY, show] {
                    auto c = weakChild.lock();
                    if (!c || c->closed || !c->hwnd || c->attachedAnimGen != gen) return;
                    double t = static_cast<double>(step) / static_cast<double>(kSteps);
                    double ease = 1.0 - (1.0 - t) * (1.0 - t);
                    c->root.Opacity(fromOpacity + (toOpacity - fromOpacity) * ease);
                    if (auto tr = c->root.RenderTransform().try_as<media::TranslateTransform>()) {
                        tr.Y(fromY + (toY - fromY) * ease);
                    }
                    if (step == kSteps && !show) {
                        ShowWindow(c->hwnd, SW_HIDE);
                    }
                });
            }
#else
            if (show && !IsWindowVisible(c->hwnd)) {
                c->root.Opacity(0.0);
                c->attachedAnimOffsetDip = hiddenY;
                RepositionAttached(*c->attachedHost, true);
                ShowWindow(c->hwnd, SW_SHOWNOACTIVATE);
            } else {
                RepositionAttached(*c->attachedHost, show);
            }
            double fromOpacity = c->root.Opacity();
            double toOpacity = show ? 1.0 : 0.0;
            double fromY = c->attachedAnimOffsetDip;
            double toY = show ? 0.0 : hiddenY;
            constexpr int kSteps = 10; // ~160ms smooth fade + slide
            for (int step = 1; step <= kSteps; ++step) {
                Host::After(std::chrono::milliseconds(step * 16), [weakChild, gen, step, kSteps, fromOpacity, toOpacity, fromY, toY, show] {
                    auto c = weakChild.lock();
                    if (!c || c->closed || !c->hwnd || c->attachedAnimGen != gen) return;
                    double t = static_cast<double>(step) / static_cast<double>(kSteps);
                    double ease = 1.0 - (1.0 - t) * (1.0 - t);
                    if (step == kSteps) {
                        if (show) {
                            c->root.Opacity(1.0);
                            c->attachedAnimOffsetDip = 0.0;
                            if (c->attachedHost) RepositionAttached(*c->attachedHost);
                        } else {
                            ShowWindow(c->hwnd, SW_HIDE);
                            c->root.Opacity(0.0);
                            c->attachedAnimOffsetDip = 0.0;
                        }
                    } else {
                        c->root.Opacity(fromOpacity + (toOpacity - fromOpacity) * ease);
                        c->attachedAnimOffsetDip = fromY + (toY - fromY) * ease;
                        if (c->attachedHost) RepositionAttached(*c->attachedHost);
                    }
                });
            }
#endif
        };
        if (cdef.shown) {
            auto getShown = cdef.shown;
            Ctx childCtx;
            childCtx.win = child.get();
            childCtx.comp = cdef.id;
            childCtx.page = childPage;
            child->scope->Run([getShown, childCtx, animateShown] {
                Reactive::Run([getShown, childCtx, animateShown] {
                    bool on = R::Truthy(getShown(childCtx));
                    Reactive::Untrack([&] {
                        animateShown(on);
                        return 0;
                    });
                });
            });
        } else {
            animateShown(true);
        }
    }
}

/// Limit the opt-in order to a single, ordinary unified primary window.
/// File activation, attached windows, custom icons and reopens retain their
/// existing ordering and synchronous focus/ownership semantics.
inline bool CanStagePrimary(WindowDef const& def) {
#if BERN_WINUI && BERN_FIRST_FRAME
    if (app->statusItem || Host::atLogin || !Host::openedFiles.empty()
        || def.id != app->catalog.primary || !def.initialOpen || !def.unified || def.icon
        || def.dialog || def.utility || def.settings || def.multi || def.borderless || def.noActivate
        || def.skipTaskbar || def.passThrough || def.hideOnDeactivate || !def.overlay.empty()) return false;
    for (auto const& other : app->windows) {
        // A synchronous Watch can open a declared dialog while mounting.
        // The dialog requires an attached XamlRoot even if initially closed.
        if (other.dialog || other.attachTo == def.id || (other.initialOpen && other.id != def.id)) return false;
    }
    return true;
#else
    return false;
#endif
}

inline bool CanStagePrimary(Win const& win) {
    return all.size() == 1 && CanStagePrimary(win.Def());
}

#if BERN_WINUI && BERN_PARALLEL_ENGINE
// Created by Launch on the UI thread once styles are ready. It is never
// activated separately, and is transferred only to the initial primary.
inline xaml::Window preparedPrimary{nullptr};
inline bool CanReceiveStartup() {
    // An initial Watch may open a second window and close the primary.
    return !quitting && std::any_of(all.begin(), all.end(), [](auto const& win) {
        return win && !win->closed && !win->hiddenReusable && win->hwnd;
    });
}
inline void ReleasePreparedPrimary() {
    if (!preparedPrimary) return;
    auto unused = std::exchange(preparedPrimary, nullptr);
    try { unused.Close(); } catch (winrt::hresult_error const&) {}
}
#endif

#if BERN_WINUI && BERN_FIRST_FRAME
/// A failed initial mount must not leave a hidden HWND or a registered
/// engine session. Ended disposes the scope even before content is set.
inline void AbortInitialWindow(std::shared_ptr<Win> const& win) noexcept {
    if (!win || win->closed || win->initialOpenFailed) return;
    win->initialOpenFailed = true;
    win->allowClose = true;
    try { Ended(win); }
    catch (...) {
        ReportCurrent("initial window cleanup");
        win->closed = true;
        std::erase(all, win);
        win->scope->Dispose();
        win->life.reset();
    }
    try { if (win->window) win->window.Close(); }
    catch (...) { ReportCurrent("initial window close"); }
}

struct InitialMount {
    std::shared_ptr<Win> win;
    int exceptions = std::uncaught_exceptions();
    uint64_t generation = win ? win->generation : 0;
    ~InitialMount() {
        if (win && win->generation == generation && std::uncaught_exceptions() > exceptions)
            AbortInitialWindow(win);
    }
};
#endif

/// Synchronous window actions (including a Watch during mount) require
/// normal chrome and the complete tree. Mark the request consumed before
/// calling into XAML so a fullscreen transition cannot be overwritten.
inline void FinishInitialChrome(Win* win, bool stagePanes = false) {
#if BERN_WINUI && BERN_FIRST_FRAME
    if (!win || win->closed) return;
    InitialMount rollback{win->initialChromePending || win->attachInitialPanes ? Find(win) : nullptr};
    if (!stagePanes || win->initialFocusRequested) win->AttachInitialPanes();
    if (win->closed || !std::exchange(win->initialChromePending, false)) return;
    if (!std::exchange(win->initialContentSet, true)) win->window.Content(win->root);
    win->window.ExtendsContentIntoTitleBar(true);
    win->window.SetTitleBar(win->titleBar);
    FitCaptionHeight(*win);
    SetWindowIcons(*win);
#endif
}

inline bool BeginInitialChrome(std::shared_ptr<Win> const& win) {
#if BERN_WINUI && BERN_FIRST_FRAME
    if (!win->initialChromePending || win->closed) return false;
    // DefaultFocus has a zero-delay timer and must activate synchronously.
    if (win->initialFocusRequested) {
        FinishInitialChrome(win.get());
        return false;
    }
    auto weak = std::weak_ptr<Win>(win);
    auto token = std::make_shared<winrt::event_token>();
    *token = win->root.Loading([weak, token, generation = win->generation](auto&&, auto&&) {
        auto current = weak.lock();
        if (!current || current->closed || current->hiddenReusable || current->generation != generation) return;
        try {
            current->root.Loading(*token);
            FinishInitialChrome(current.get(), true);
            // Insert both panels in the first layout, once the native
            // title bar has the menu. Extending the bar can reenter us.
            if (!current->closed && !current->hiddenReusable && current->generation == generation)
                current->AttachInitialPanes();
        } catch (...) {
            ReportCurrent("initial window chrome");
            if (current->generation == generation) AbortInitialWindow(current);
        }
    });
    win->initialContentSet = true;
    win->window.Content(win->root);
    return true;
#else
    return false;
#endif
}

/// WM_SETREDRAW(TRUE) can itself make an HWND visible. Only restore
/// drawing when the window is about to be shown and always activate it.
inline void ResumeInitialRedraw(Win& win) {
#if BERN_WINUI && BERN_FIRST_FRAME
    if (!std::exchange(win.initialRedrawSuspended, false) || !win.hwnd || win.closed) return;
    SendMessageW(win.hwnd, WM_SETREDRAW, TRUE, 0);
    SetWindowPos(win.hwnd, nullptr, 0, 0, 0, 0, SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOZORDER
        | SWP_NOSIZE | SWP_NOMOVE | SWP_NOCOPYBITS | SWP_NOREDRAW);
    RedrawWindow(win.hwnd, nullptr, nullptr, RDW_FRAME | RDW_ALLCHILDREN | RDW_INVALIDATE);
#endif
}

inline void RevealMountedWindow(std::shared_ptr<Win> const& win) {
    auto const& def = win->Def();
#if BERN_WINUI
    if (def.noActivate) {
        if (!win->shownOnce && win->window) {
            win->shownOnce = true;
            try {
                win->window.AppWindow().Show(false);
            } catch (...) {
                ShowWindow(win->hwnd, SW_SHOWNOACTIVATE);
            }
            ApplyBackdrop(*win);
        } else {
            ShowWindow(win->hwnd, SW_SHOWNOACTIVATE);
        }
    } else {
        win->shownOnce = true;
        ResumeInitialRedraw(*win);
        win->window.Activate();
        if (std::exchange(win->restoreMaximized, false) && !win->fullscreen.Peek() && !win->changingFullscreen) {
            ShowWindow(win->hwnd, SW_MAXIMIZE);
        }
        if (IsWindowActiveNow(*win)) win->focused = true;
        SyncTitleBarActive(*win, win->focused);
    }
    if (def.borderless) SyncBorderlessResizeRegions(*win);
#else
    bool const maximizeNow = std::exchange(win->restoreMaximized, false)
        && !def.noActivate && !win->fullscreen.Peek() && !win->changingFullscreen;
    ShowWindow(win->hwnd, def.noActivate ? SW_SHOWNOACTIVATE : (maximizeNow ? SW_SHOWMAXIMIZED : SW_SHOWNORMAL));
    win->shownOnce = true;
    UpdateWindow(win->hwnd);
    if (!def.noActivate) {
        BringWindowToTop(win->hwnd);
        SetForegroundWindow(win->hwnd);
        if (!def.borderless && win->island && IsWindow(win->island)) SetFocus(win->island);
        if (IsWindowActiveNow(*win)) win->focused = true;
        UpdateUnifiedActive(*win, win->focused);
    }
    if (def.borderless) PlaceBorderlessEdgeBars(*win);
    else PlaceDragBar(*win);
    {
        Win* raw = win.get();
        std::weak_ptr<bool> alive = win->life;
        Host::Post([raw, alive] {
            if (alive.expired() || raw->closed || !raw->hwnd) return;
            if (IsBorderless(*raw)) PlaceBorderlessEdgeBars(*raw);
            else PlaceDragBar(*raw);
            if (!raw->Def().noActivate && !raw->Def().borderless && GetForegroundWindow() == raw->hwnd && raw->island && IsWindow(raw->island)) {
                HWND focused = GetFocus();
                if (!focused || GetAncestor(focused, GA_ROOT) != raw->hwnd) SetFocus(raw->island);
            }
        });
    }
#endif
    KeepBelowOverlay(*win);
    OpenAttachedWindows(win);
    win->ScheduleReport();
    Snapshot::Schedule();
}

#if BERN_WINUI && BERN_FIRST_FRAME
// Rendering runs after layout, while Rendered completes a composition.
// Each subscription races a low-priority dispatcher turn so a paused
// compositor cannot strand a window. Neither callback owns the window.
enum class InitialPass { Composed, Arranged };
inline void AfterInitialFrame(std::shared_ptr<Win> const& win, InitialPass pass,
    void (*work)(std::shared_ptr<Win> const&)) {
    struct Pending {
        winrt::event_token token{};
        bool active = true;
    };
    auto state = std::make_shared<Pending>();
    auto detach = [state, pass] {
        if (!std::exchange(state->active, false)) return false;
        if (state->token.value) {
            if (pass == InitialPass::Arranged) media::CompositionTarget::Rendering(state->token);
            else media::CompositionTarget::Rendered(state->token);
        }
        return true;
    };
    auto run = [weak = std::weak_ptr<Win>(win), generation = win->generation, work, detach] {
        if (!detach()) return;
        auto current = weak.lock();
        if (!current || current->closed || current->hiddenReusable || current->generation != generation
            || !current->hwnd || current->shownOnce) return;
        try { work(current); }
        catch (...) {
            ReportCurrent("initial window frame");
            if (current->generation == generation) AbortInitialWindow(current);
        }
    };
    win->scope->OnDispose([detach] { detach(); });
    if (!state->active) return;
    try {
        if (pass == InitialPass::Arranged)
            state->token = media::CompositionTarget::Rendering([run](auto&&, auto&&) { run(); });
        else
            state->token = media::CompositionTarget::Rendered([run](auto&&, auto&&) { run(); });
        if (win->window.DispatcherQueue().TryEnqueue(dispatching::DispatcherQueuePriority::Low, run)) return;
    } catch (winrt::hresult_error const&) {
        // Fall through to synchronous display on older runtimes.
    }
    run();
}
#endif

inline void RevealOnFirstFrame(std::shared_ptr<Win> const& win) {
#if BERN_WINUI && BERN_FIRST_FRAME
    AfterInitialFrame(win, InitialPass::Composed, [](std::shared_ptr<Win> const& current) {
        // The dispatcher can run before Loading. Complete the tree even
        // when the compositor is suspended or Loading did not fire.
        auto const generation = current->generation;
        FinishInitialChrome(current.get());
        if (current->closed || current->hiddenReusable || current->generation != generation
            || !current->hwnd || current->shownOnce) return;
        // Extending the title bar can change the client height. The
        // split surface must arrange at that new size before activation.
        if (current->initialSplitClaimed)
            AfterInitialFrame(current, InitialPass::Arranged, RevealMountedWindow);
        else
            RevealMountedWindow(current);
    });
#endif
}

// A synchronous action during mount can enter fullscreen before Open
// normally positions the window. Apply the normal bounds exactly once
// so the native presenter can remember them for a later restore.
inline void ApplyInitialPlacement(std::shared_ptr<Win> const& win) {
    if (win->closed || win->hiddenReusable || !win->initialPlacement) return;
    auto [width, height] = *win->initialPlacement;
    win->initialPlacement.reset();
    auto const& def = win->Def();
    if (win->targetHeightDip > 0.5) height = win->targetHeightDip;
    if (!RestorePersistedFrame(*win, width, height)) {
        SetOuterSize(*win, width, height);
        if (def.borderless && def.overlay.empty() && win->hwnd) {
            RECT wr{};
            if (GetWindowRect(win->hwnd, &wr)) {
                int pxW = wr.right - wr.left;
                int pxH = wr.bottom - wr.top;
                POINT origin{0, 0};
                HMONITOR mon = MonitorFromPoint(origin, MONITOR_DEFAULTTOPRIMARY);
                MONITORINFO mi{sizeof(MONITORINFO)};
                if (mon && GetMonitorInfoW(mon, &mi)) {
                    RECT const& work = mi.rcWork;
                    int workW = work.right - work.left;
                    int workH = work.bottom - work.top;
                    int pxX = work.left + (std::max)(0, (workW - pxW) / 2);
                    int pxY = work.top + (std::max)(64, (workH - pxH) / 3);
                    SetWindowPos(win->hwnd, nullptr, pxX, pxY, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
        }
    } else {
        SizeBeforeLayout(*win, width, height);
    }
    if (!def.overlay.empty()) PlaceBesideOverlay(*win);
    win->framePlacementReady = true;
    if (!win->lastNormalOuterRect) RecordNormalOuterRect(*win);
}

inline std::string Open(std::string const& kindId, std::string const& key = {}, bool initial = false) {
    auto const& windows = app->windows;
    int kind = FindKind(kindId);
    if (kind < 0) throw Fault{"target_not_found", "no window kind `" + kindId + "`"};
    auto const& def = windows[kind];
    std::string const effectiveKey = def.multi ? key : std::string();
    if (!def.attachTo.empty()) {
        for (auto const& existing : all) {
            for (auto const& child : existing->attachedChildren)
                if (child && child->kind == kind) return child->id;
        }
        throw Fault{"target_unavailable", "`" + kindId + "` is attached to `" + def.attachTo + "` and opens with its host"};
    }
    if (auto existing = FindKeyed(kind, effectiveKey)) {
        Show(*existing);
        return existing->id;
    }
    if (!def.multi && !def.dialog && def.attachTo.empty() && def.overlay.empty()) {
        auto parked = std::find_if(hiddenReusable.begin(), hiddenReusable.end(),
            [kind](std::shared_ptr<Win> const& candidate) {
                return candidate && !candidate->closed && candidate->kind == kind && candidate->hwnd && IsWindow(candidate->hwnd);
            });
        if (parked != hiddenReusable.end()) {
            auto win = std::move(*parked);
            hiddenReusable.erase(parked);
            auto opened = Host::Take(bern_window_opened(Host::handle, static_cast<uint32_t>(kind)));
            auto instance = DecodeInstance(opened);
            win->generation = instance.generation;
            win->id = instance.id;
            win->hiddenReusable = false;
            win->allowClose = false;
            win->hiddenByDeactivate = false;
            uint64_t trimGen = ++win->reusableTrimGen;
            Reactive::Batch([&] {
                for (auto& [sessionIdx, fresh] : instance.cells) {
                    auto existing = win->cells.find(sessionIdx);
                    if (existing != win->cells.end() && existing->second.size() == fresh.size()) {
                        for (size_t i = 0; i < fresh.size(); ++i) existing->second[i].Set(fresh[i].Peek());
                    } else {
                        win->cells[sessionIdx] = std::move(fresh);
                    }
                }
                win->windowShown.Set(true);
            });
            std::erase_if(win->surfaceGroups, [](Win::SurfaceGroup const& group) { return group.owner.expired(); });
            auto groupsSnapshot = win->surfaceGroups;
            for (auto const& group : groupsSnapshot) {
                if (!group.owner.expired() && group.restore) group.restore();
            }
            if (win->windowSurfaces && win->windowSurfaces->BeginRestore()) {
                std::weak_ptr<Win> weakWin = win;
                auto pump = std::make_shared<std::function<void()>>();
                *pump = [weakWin, trimGen, pump] {
                    auto live = weakWin.lock();
                    if (!live || live->closed || live->hiddenReusable || live->reusableTrimGen != trimGen || !live->windowSurfaces) return;
                    if (!live->windowSurfaces->RestoreSlice(1.0)) {
                        FrameQueue::Schedule([pump] { (*pump)(); });
                    }
                };
                FrameQueue::Schedule([pump] { (*pump)(); });
            }
            all.push_back(win);
            SyncUtilityOwner(*win);
            UpdateFrameTheme(*win);
#if BERN_WINUI
            bool const reattachAfterShow = win->backdropDetached;
            if (!reattachAfterShow) ApplyBackdrop(*win);
#else
            ApplyBackdrop(*win);
#endif
            ShowCaptionTheme(*win);
            Show(*win);
            SyncPinnedForegroundHook();
#if BERN_WINUI
            if (reattachAfterShow) ApplyBackdrop(*win);
#endif
            win->ScheduleReport();
            Snapshot::Schedule();
            return win->id;
        }
    }
    auto opened = effectiveKey.empty()
        ? Host::Take(bern_window_opened(Host::handle, static_cast<uint32_t>(kind)))
        : Host::Take(bern_window_opened_keyed(Host::handle, static_cast<uint32_t>(kind),
            reinterpret_cast<uint8_t const*>(effectiveKey.data()), effectiveKey.size()));
    auto instance = DecodeInstance(opened);
    auto win = std::make_shared<Win>();
    win->kind = kind;
    win->generation = instance.generation;
    win->id = instance.id;
    win->key = effectiveKey;
    win->cells = std::move(instance.cells);
    all.push_back(win);
    if (def.dialog) {
        try {
            return OpenDialog(win);
        } catch (Fault const&) {
            if (!win->closed && !win->retrySheet && Host::handle) {
                bern_window_closed(Host::handle, static_cast<uint32_t>(win->kind), win->generation);
            }
            throw;
        }
    }

    bool const firstFrame = initial && CanStagePrimary(*win);
#if BERN_WINUI && BERN_FIRST_FRAME
    InitialMount rollback{firstFrame ? win : nullptr};
#endif
    win->initialChromePending = firstFrame;
    controls::Grid root;
    win->root = root;
    auto host = controls::Grid();
    bool hasMenuBar = app->menuBar.has_value() && def.id == app->catalog.primary && !def.dialog && !def.utility && !def.settings;
    if (def.borderless) hasMenuBar = false;
#if BERN_WINUI
#if BERN_PARALLEL_ENGINE
    auto window = firstFrame && preparedPrimary
        ? std::exchange(preparedPrimary, nullptr) : xaml::Window();
#else
    xaml::Window window;
#endif
    win->window = window;
    {
        HWND hwnd = nullptr;
        winrt::check_hresult(window.as<IWindowNative>()->get_WindowHandle(&hwnd));
        win->hwnd = hwnd;
#if BERN_FIRST_FRAME
        if (firstFrame && hwnd && !IsWindowVisible(hwnd)) {
            win->initialRedrawSuspended = true;
            SendMessageW(hwnd, WM_SETREDRAW, FALSE, 0);
        }
#endif
    }
    auto activatedToken = window.Activated([weakWin = std::weak_ptr<Win>(win)](auto&&, xaml::WindowActivatedEventArgs const& args) {
        auto current = weakWin.lock();
        if (!current || current->closed) return;
        bool active = args.WindowActivationState() != xaml::WindowActivationState::Deactivated;
        if (!active && current->imePopupHwnd && IsWindowVisible(current->imePopupHwnd)
            && (GetActiveWindow() == current->imePopupHwnd || GetForegroundWindow() == current->imePopupHwnd)) {
            active = true;
        }
        bool changed = current->focused != active;
        current->focused = active;
        if (changed) {
            if (!active && !current->onDeactivate.empty()) {
                auto callbacks = current->onDeactivate;
                for (auto const& cb : callbacks)
                    if (cb && *cb) (*cb)();
            }
            SyncIdleCursor(*current);
            current->ScheduleReport();
            if (active) {
                Snapshot::Schedule();
                bern::pictures::TryAgain();
            }
        }
        SyncTitleBarActive(*current, active);
    });
    win->scope->OnDispose([weakWin = std::weak_ptr<Win>(win), weakWindow = winrt::make_weak(window), activatedToken] {
        if (auto w = weakWindow.get()) {
            try {
                w.Activated(activatedToken);
            } catch (winrt::hresult_error const&) {
            }
        }
        if (auto current = weakWin.lock()) DetachTitleBarActiveGuard(*current);
    });
    if (def.utility || StatusArea::IsStatusPanelKind(def.id)) {
        window.SystemBackdrop(media::DesktopAcrylicBackdrop());
    } else if (!def.borderless) {
        window.SystemBackdrop(media::MicaBackdrop());
    }
    if (def.borderless) {
        win->hostRow = 0;
        root.Children().Append(host);
        window.ExtendsContentIntoTitleBar(true);
        window.Content(root);
        root.ActualThemeChanged([weakWin = std::weak_ptr<Win>(win)](auto&&, auto&&) {
            if (auto current = weakWin.lock()) {
                UpdateFrameTheme(*current);
                ApplyBackdrop(*current);
            }
        });
        originals[win->hwnd] = reinterpret_cast<WNDPROC>(SetWindowLongPtrW(win->hwnd, GWLP_WNDPROC, reinterpret_cast<LONG_PTR>(Subclass)));
        if (def.utility && !def.overlay.empty()) win->alwaysOnTopActive = true;
        ApplyBorderlessFrame(*win);
    } else {
        if (!firstFrame) window.ExtendsContentIntoTitleBar(true);
        controls::TitleBar titleBar;
        win->titleBar = titleBar;
        xaml::ScalarTransition fade;
        fade.Duration(std::chrono::milliseconds(200));
        titleBar.OpacityTransition(fade);
        controls::RowDefinition titleRow;
        titleRow.Height(AutoLength());
        root.RowDefinitions().Append(titleRow);
        root.Children().Append(titleBar);
        bool unifiedMenuBar = def.unified && hasMenuBar;
        if (unifiedMenuBar) {
            controls::MenuBar menuBar;
            menuBar.HorizontalAlignment(xaml::HorizontalAlignment::Left);
            menuBar.VerticalAlignment(xaml::VerticalAlignment::Center);
            menuBar.MinHeight(kTitleBarButtonHeight);
            menuBar.Height(kTitleBarButtonHeight);
            menuBar.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
            titleBar.Resources().Insert(winrt::box_value(L"TitleBarExpandedHeight"), winrt::box_value(kTitleBarButtonHeight));
            titleBar.Resources().Insert(winrt::box_value(L"TitleBarLeftHeaderPaddingWidth"), winrt::box_value(10.0));
            titleBar.Resources().Insert(winrt::box_value(L"TitleBarIconMaxWidth"), winrt::box_value(16.0));
            titleBar.Resources().Insert(winrt::box_value(L"TitleBarIconMaxHeight"), winrt::box_value(16.0));
            titleBar.Resources().Insert(winrt::box_value(L"TitleBarIconMargin"), winrt::box_value(xaml::Thickness{0, 0, 6, 0}));
            win->menuBar = menuBar;
            win->unifiedMenuBar = true;
        } else if (hasMenuBar) {
            controls::RowDefinition menuRow;
            menuRow.Height(AutoLength());
            root.RowDefinitions().Append(menuRow);
            controls::MenuBar menuBar;
            menuBar.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
            controls::Grid::SetRow(menuBar, 1);
            root.Children().Append(menuBar);
            win->menuBar = menuBar;
        }
        controls::RowDefinition hostRow;
        hostRow.Height(Star());
        root.RowDefinitions().Append(hostRow);
        win->hostRow = (hasMenuBar && !unifiedMenuBar) ? 2 : 1;
        controls::Grid::SetRow(host, win->hostRow);
        root.Children().Append(host);
        if (!firstFrame) {
            window.Content(root);
            window.SetTitleBar(titleBar);
        }
        // A window without its bar keeps the drag strip fitted to the controls
        // standing in it, coalesced per layout pass.
        auto rootLayoutToken = root.LayoutUpdated([weakWin = std::weak_ptr<Win>(win)](auto&&, auto&&) {
            if (auto current = weakWin.lock(); current && !current->closed && current->chromeHidden) QueueImmersiveDrag(current.get());
        });
        titleBar.Loaded([weakWin = std::weak_ptr<Win>(win)](auto&&, auto&&) {
            if (auto current = weakWin.lock(); current && !current->closed && current->titleBar) {
                AttachTitleBarActiveGuard(*current);
                bool active = IsWindowActiveNow(*current);
                if (active) current->focused = true;
                SyncTitleBarActive(*current, active);
            }
        });
        auto titleBarLayoutToken = titleBar.LayoutUpdated([weakWin = std::weak_ptr<Win>(win)](auto&&, auto&&) {
            if (auto current = weakWin.lock(); current && !current->closed && current->titleBar && current->window
                && current->titleBar.Visibility() == xaml::Visibility::Visible) {
                auto before = current->titleBarInsets;
                FitTitleBarInsets(*current);
                if (current->titleBarInsets != before) PlaceHeader(*current);
            }
        });
        win->scope->OnDispose([weakRoot = winrt::make_weak(root), weakTitleBar = winrt::make_weak(titleBar), rootLayoutToken, titleBarLayoutToken] {
            if (auto r = weakRoot.get()) r.LayoutUpdated(rootLayoutToken);
            if (auto tb = weakTitleBar.get()) tb.LayoutUpdated(titleBarLayoutToken);
        });
        titleBar.SizeChanged([weakWin = std::weak_ptr<Win>(win)](auto&&, auto&&) {
            auto raw = weakWin.lock();
            if (!raw || raw->closed) return;
            if (raw->titleBar && !raw->fullscreen.Peek() && !raw->owner) {
                double h = raw->titleBar.ActualHeight();
                if (h > 0 && std::abs(raw->captionHeight.Peek() - h) > 0.5) raw->captionHeight.Set(h);
            }
            raw->barLayoutTick.Set(raw->barLayoutTick.Peek() + 1);
            PlaceHeader(*raw);
        });
        root.ActualThemeChanged([weakWin = std::weak_ptr<Win>(win)](auto&&, auto&&) {
            if (auto current = weakWin.lock()) {
                UpdateFrameTheme(*current);
                ApplyBackdrop(*current);
                ShowCaptionTheme(*current);
            }
        });
        originals[win->hwnd] = reinterpret_cast<WNDPROC>(SetWindowLongPtrW(win->hwnd, GWLP_WNDPROC, reinterpret_cast<LONG_PTR>(Subclass)));
        if (def.settings || def.utility || def.resizable == 3) {
            auto presenter = window.AppWindow().Presenter().as<winrt::Microsoft::UI::Windowing::OverlappedPresenter>();
            if (def.settings || def.utility) {
                presenter.IsMaximizable(false);
                presenter.IsMinimizable(false);
            }
            if (def.resizable == 3) presenter.IsResizable(false);
            if (def.utility) {
                if (!def.overlay.empty()) {
                    win->alwaysOnTopActive = true;
                    presenter.IsAlwaysOnTop(true);
                }
                presenter.IsResizable(def.minWidth.has_value() || def.minHeight.has_value());
            }
        }
    }
    if (def.skipTaskbar || def.utility || def.noActivate || def.passThrough) {
        if (def.skipTaskbar || def.utility) {
            try {
                window.AppWindow().IsShownInSwitchers(false);
            } catch (winrt::hresult_error const&) {
            }
        }
        LONG_PTR ex = GetWindowLongPtrW(win->hwnd, GWL_EXSTYLE);
        if (def.skipTaskbar || def.utility) ex = (ex | WS_EX_TOOLWINDOW) & ~WS_EX_APPWINDOW;
        if (def.noActivate) ex |= WS_EX_NOACTIVATE;
        if (def.passThrough) ex |= WS_EX_TRANSPARENT;
        SetWindowLongPtrW(win->hwnd, GWL_EXSTYLE, ex);
        SetWindowPos(win->hwnd, nullptr, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
#else
    RegisterClassOnce();
    DWORD style = def.borderless
        ? (WS_POPUP | WS_CLIPCHILDREN)
        : def.utility
            ? (WS_POPUP | WS_CAPTION | WS_SYSMENU | ((def.minWidth.has_value() || def.minHeight.has_value()) ? WS_THICKFRAME : 0))
            : WS_OVERLAPPEDWINDOW;
    if (def.settings && !def.borderless) style &= ~(WS_MAXIMIZEBOX | WS_MINIMIZEBOX);
    if (def.resizable == 3 && !def.borderless) style &= ~(WS_THICKFRAME | WS_MAXIMIZEBOX);
    DWORD exStyle = 0;
    if (def.utility || def.skipTaskbar) exStyle |= WS_EX_TOOLWINDOW;
    if (def.utility && !def.overlay.empty()) {
        win->alwaysOnTopActive = true;
        exStyle |= WS_EX_TOPMOST;
    }
    if (def.noActivate) exStyle |= WS_EX_NOACTIVATE;
    if (def.passThrough) exStyle |= WS_EX_TRANSPARENT;
    win->hwnd = CreateWindowExW(exStyle, kWindowClass, L"", style, CW_USEDEFAULT, CW_USEDEFAULT, CW_USEDEFAULT, CW_USEDEFAULT, nullptr, nullptr,
        GetModuleHandleW(nullptr), nullptr);
    if (!win->hwnd) {
        all.pop_back();
        throw Fault{"platform_error", "cannot create a window"};
    }
    if (def.borderless) ApplyBorderlessCorners(win->hwnd);
    xaml::Hosting::DesktopWindowXamlSource source;
    win->source = source;
    auto native = source.as<IDesktopWindowXamlSourceNative>();
    winrt::check_hresult(native->AttachToWindow(win->hwnd));
    winrt::check_hresult(native->get_WindowHandle(&win->island));
    if (auto style = Styles::Themed(L"Grid", {{L"Background", Keys::PageBackground}})) root.Style(style);
    bool unifiedBar = UsesUnifiedBar(*win);
    if (unifiedBar) {
        BuildUnifiedTitleBar(*win, host, hasMenuBar);
    } else if (hasMenuBar) {
        controls::RowDefinition menuRow;
        menuRow.Height(AutoLength());
        controls::RowDefinition hostRow;
        hostRow.Height(Star());
        root.RowDefinitions().Append(menuRow);
        root.RowDefinitions().Append(hostRow);
        controls::MenuBar menuBar;
        menuBar.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        controls::Grid::SetRow(menuBar, 0);
        root.Children().Append(menuBar);
        win->menuBar = menuBar;
        win->hostRow = 1;
        controls::Grid::SetRow(host, 1);
        root.Children().Append(host);
    } else {
        win->hostRow = 0;
        root.Children().Append(host);
    }
    source.Content(root);
    std::weak_ptr<Win> weakTheme = win;
    root.ActualThemeChanged([weakTheme](auto&&, auto&&) {
        if (auto win = weakTheme.lock()) {
            UpdateFrameTheme(*win);
            ApplyBackdrop(*win);
            ShowCaptionTheme(*win);
            B::SyncModalSmokeTheme(win->root, win->root.ActualTheme());
        }
    });
#endif
    if (!firstFrame) SetWindowIcons(*win);
    auto appearance = Dev::Appearance();
    if (appearance == "dark") root.RequestedTheme(xaml::ElementTheme::Dark);
    else if (appearance == "light") root.RequestedTheme(xaml::ElementTheme::Light);
    UpdateFrameTheme(*win);
#if !BERN_WINUI
    ShowCaptionTheme(*win);
#endif

    auto page = std::make_shared<Page>();
    page->win = win.get();
    auto titleKey = def.title;
    win->scope->Run([&] {
#if BERN_WINUI
        // The title bar names the window beside its icon, as Fluent
        // windows do, unified or not.
        auto titleBar = win->titleBar;
        auto lastWinTitle = std::make_shared<std::optional<winrt::hstring>>();
        auto lastBarTitle = std::make_shared<std::optional<winrt::hstring>>();
        Reactive::Run([raw = win.get(), window, titleBar, titleKey, lastWinTitle, lastBarTitle] {
            auto title = bern::Text::Tr(titleKey);
            if (!*lastWinTitle || **lastWinTitle != title) {
                *lastWinTitle = title;
                window.Title(title);
            }
            if (titleBar) {
                winrt::hstring wantedBar = (raw->headerNames.Get() || raw->unifiedMenuBar) ? winrt::hstring{} : title;
                if (!*lastBarTitle || **lastBarTitle != wantedBar) {
                    *lastBarTitle = wantedBar;
                    titleBar.Title(wantedBar);
                    SyncTitleBarActive(*raw, IsWindowActiveNow(*raw));
                }
            }
        });
#else
        HWND hwnd = win->hwnd;
        Reactive::Run([raw = win.get(), hwnd, titleKey] {
            auto title = bern::Text::Tr(titleKey);
            SetWindowTextW(hwnd, title.c_str());
            if (raw->unifiedTitleText) {
                raw->unifiedTitleText.Text(title);
                bool hideTitle = raw->headerNames.Get() || raw->unifiedMenuBar;
                raw->unifiedTitleText.Visibility(hideTitle ? xaml::Visibility::Collapsed : xaml::Visibility::Visible);
                QueueDragBarSync(raw);
            }
        });
#endif
    });
    double width = def.width.value_or(def.utility ? 300 : (def.settings ? 640 : 960));
    double height = def.height.value_or(def.minHeight.value_or(def.utility ? 360 : (def.settings ? 560 : 680)));
    win->targetHeightDip = height;
    SizeBeforeLayout(*win, width, height);
    win->initialPlacement.emplace(width, height);
    Mount(win, host, page);
    if (firstFrame && win->closed) return win->id;
    SyncUtilityOwner(*win);
    if (def.id == app->catalog.primary) {
        for (auto const& other : all) {
            if (other && other.get() != win.get()) SyncUtilityOwner(*other);
        }
    }
    if (win->menuBar) {
        Win* raw = win.get();
        std::weak_ptr<bool> alive = win->life;
        win->menuBar.SizeChanged([raw, alive](auto&&, auto&&) {
            if (alive.expired() || raw->closed) return;
            raw->barLayoutTick.Set(raw->barLayoutTick.Peek() + 1);
            PlaceHeader(*raw);
#if !BERN_WINUI
            QueueDragBarSync(raw);
#endif
        });
        win->scope->Run([&] { MenuBarArea::Mount(*win, win->menuBar); });
    }
    // A window action during mount may have attached the root already.
    bool const composeFirst = BeginInitialChrome(win);
    if (firstFrame && win->closed) return win->id;
    ApplyInitialPlacement(win);

    std::weak_ptr<Win> weak = win;
    auto closeNow = [weak](auto&&, xaml::Input::KeyboardAcceleratorInvokedEventArgs const& args) {
        args.Handled(true);
        if (auto win = weak.lock()) RequestCloseSafely(win);
    };
    if (def.settings || def.utility) {
        xaml::Input::KeyboardAccelerator escape;
        escape.Key(winrt::Windows::System::VirtualKey::Escape);
        escape.Invoked(closeNow);
        root.KeyboardAccelerators().Append(escape);
    }
    xaml::Input::KeyboardAccelerator closeKey;
    closeKey.Key(winrt::Windows::System::VirtualKey::W);
    closeKey.Modifiers(winrt::Windows::System::VirtualKeyModifiers::Control);
    closeKey.Invoked(closeNow);
    root.KeyboardAccelerators().Append(closeKey);
    root.KeyboardAcceleratorPlacementMode(xaml::Input::KeyboardAcceleratorPlacementMode::Hidden);

#if !BERN_WINUI
    if (UsesUnifiedBar(*win)) {
        SetWindowPos(win->hwnd, nullptr, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        SyncUnifiedChrome(*win);
    }
    if (win->island && IsWindow(win->island)) {
        RECT client{};
        if (GetClientRect(win->hwnd, &client)) {
            SetWindowPos(win->island, nullptr, 0, 0, client.right, client.bottom, SWP_SHOWWINDOW | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
#endif
#if BERN_WINUI && BERN_FIRST_FRAME
    if (firstFrame && (win->closed || win->hiddenReusable || win->shownOnce)) return win->id;
#endif
    if (composeFirst) RevealOnFirstFrame(win);
    else RevealMountedWindow(win);
    return win->id;
}

inline void Show(Win& win) {
#if BERN_WINUI && BERN_FIRST_FRAME
    InitialMount rollback{win.initialChromePending || win.attachInitialPanes || win.initialRedrawSuspended
        ? Find(&win) : nullptr};
#endif
    FinishInitialChrome(&win);
    if (win.closed) return;
    ResumeInitialRedraw(win);
    if (win.owner) {
        auto live = Find(&win);
        auto owner = Find(win.owner);
        if (!live || !owner) throw Fault{"target_unavailable", "the dialog owner closed"};
        Show(*owner);
        if (live->retrySheet) RetrySheet(live, owner);
        return;
    }
    win.hiddenByDeactivate = false;
    if (win.Def().noActivate) {
#if BERN_WINUI
        if (!win.shownOnce && win.window) {
            win.shownOnce = true;
            try {
                win.window.AppWindow().Show(false);
            } catch (...) {
                ShowWindow(win.hwnd, SW_SHOWNOACTIVATE);
            }
            ApplyBackdrop(win);
        } else {
            ShowWindow(win.hwnd, SW_SHOWNOACTIVATE);
        }
#else
        ShowWindow(win.hwnd, SW_SHOWNOACTIVATE);
#endif
    } else {
#if BERN_WINUI
        if (win.hwnd && !IsWindowVisible(win.hwnd)) ShowWindow(win.hwnd, SW_SHOW);
        if (IsIconic(win.hwnd)) ShowWindow(win.hwnd, SW_RESTORE);
        win.shownOnce = true;
        win.window.Activate();
#else
        if (IsIconic(win.hwnd)) ShowWindow(win.hwnd, SW_RESTORE);
        ShowWindow(win.hwnd, SW_SHOW);
        win.shownOnce = true;
        BringWindowToTop(win.hwnd);
#endif
        SetForegroundWindow(win.hwnd);
        if (IsWindowActiveNow(win)) win.focused = true;
#if BERN_WINUI
        SyncTitleBarActive(win, IsWindowActiveNow(win));
#else
        UpdateUnifiedActive(win, win.focused);
#endif
    }
#if !BERN_WINUI
    if (win.island && IsWindow(win.island)) {
        RECT client{};
        if (GetClientRect(win.hwnd, &client)) {
            SetWindowPos(win.island, nullptr, 0, 0, client.right, client.bottom, SWP_SHOWWINDOW | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        if (!win.Def().noActivate && !IsBorderless(win)) SetFocus(win.island);
    }
    if (IsBorderless(win)) PlaceBorderlessEdgeBars(win);
    else PlaceDragBar(win);
#else
    if (IsBorderless(win)) SyncBorderlessResizeRegions(win);
#endif
    KeepBelowOverlay(win);
    RepositionAttached(win, true);
}

void Ended(std::shared_ptr<Win> const& win);
void DestroyHiddenReusable();

/// Terminate after the last close or a completed quit request.
inline void Quit() {
    if (quitting) return;
    quitting = true;
    SyncPinnedForegroundHook();
    DestroyHiddenReusable();
    DeferredDispose::FlushAll();
    B::ClearTintBrushCache();
    B::DecodedCache::Clear();
#if BERN_WINUI
    xaml::Application::Current().Exit();
#else
    PostQuitMessage(0);
#endif
}

/// The status item stands in the notification area now.
inline bool statusShown = false;

#if !BERN_WINUI
/// Remove any lingering `WindowsXamlManager` top-level `CoreWindow` /
/// `DesktopWindowXamlSource` ghost window from the Windows 10 taskbar and
/// Alt+Tab when all application windows have closed while staying resident
/// in the notification area.
inline void HideOrphanIslandsWindows() {
    struct Scan {
        winrt::com_ptr<ITaskbarList> taskbar;
        HWND hostHwnd = nullptr;
        HWND statusHwnd = nullptr;

        static BOOL CALLBACK Visit(HWND candidate, LPARAM param) {
            if (!candidate || !IsWindow(candidate)) return TRUE;
            auto* ctx = reinterpret_cast<Scan*>(param);
            if (candidate == ctx->hostHwnd || candidate == ctx->statusHwnd) return TRUE;
            if (candidate == Win10Backdrop::anchorHwnd) return TRUE;
            for (auto const& open : all) {
                if (open && open->hwnd == candidate) return TRUE;
                if (open) {
                    for (auto const& child : open->attachedChildren)
                        if (child && child->hwnd == candidate) return TRUE;
                }
            }
            wchar_t cls[128]{};
            GetClassNameW(candidate, cls, 128);
            if (wcscmp(cls, kWindowClass) == 0 || wcscmp(cls, kDragBarClass) == 0
                || wcscmp(cls, kResizeEdgeClass) == 0
                || wcscmp(cls, L"BernStatusArea") == 0 || wcscmp(cls, L"BernOverlay") == 0
                || wcscmp(cls, L"BernOverlayWake") == 0 || wcsncmp(cls, L"BernHost.", 9) == 0) {
                return TRUE;
            }
            wchar_t title[256]{};
            GetWindowTextW(candidate, title, 256);
            bool isIslandsOrphan = wcscmp(cls, L"Windows.UI.Core.CoreWindow") == 0
                || wcscmp(cls, L"ApplicationFrameWindow") == 0
                || wcsstr(title, L"DesktopWindowXamlSource") != nullptr
                || wcsstr(cls, L"DesktopWindowXamlSource") != nullptr
                || wcscmp(cls, L"Xaml_WindowedPopupClass") == 0;
            if (!isIslandsOrphan) return TRUE;
            if (ctx->taskbar) ctx->taskbar->DeleteTab(candidate);
            LONG_PTR ex = GetWindowLongPtrW(candidate, GWL_EXSTYLE);
            LONG_PTR nextEx = (ex | WS_EX_TOOLWINDOW) & ~WS_EX_APPWINDOW;
            if (nextEx != ex) {
                SetWindowLongPtrW(candidate, GWL_EXSTYLE, nextEx);
            }
            if (IsWindowVisible(candidate)) ShowWindow(candidate, SW_HIDE);
            return TRUE;
        }
    };
    Scan scan;
    scan.hostHwnd = Host::Window();
    scan.statusHwnd = StatusArea::hwnd;
    if (SUCCEEDED(CoCreateInstance(CLSID_TaskbarList, nullptr, CLSCTX_INPROC_SERVER, IID_ITaskbarList, scan.taskbar.put_void())) && scan.taskbar) {
        if (FAILED(scan.taskbar->HrInit())) scan.taskbar = nullptr;
    }
    EnumThreadWindows(GetCurrentThreadId(), &Scan::Visit, reinterpret_cast<LPARAM>(&scan));
}
#endif

/// The application ends with its last window, as Windows applications do,
/// unless its status item keeps it in the notification area.
inline void ExitIfDone() {
    if (!all.empty()) return;
    if (statusShown) {
#if !BERN_WINUI
        HideOrphanIslandsWindows();
        Host::After(std::chrono::milliseconds(150), [] {
            if (all.empty() && statusShown) HideOrphanIslandsWindows();
        });
#endif
        return;
    }
    Quit();
}

inline bool IsReusableAuxWindow(Win const& win) {
    if (!app) return false;
    auto const& def = win.Def();
    return !win.owner
        && !win.attachedHost
        && !win.hasWindowScopedResource
        && win.attachedChildren.empty()
        && def.id != app->catalog.primary
        && !def.multi
        && !def.dialog
        && def.attachTo.empty()
        && def.overlay.empty();
}

inline bool CanHideReusable(Win const& win) {
    if (quitting || win.closed || win.hiddenReusable) return false;
    if (!IsReusableAuxWindow(win)) return false;
    // Never park the last live window when no status item keeps the app open.
    if (!statusShown && all.size() <= 1) return false;
    return true;
}

inline void DestroyHiddenReusable() {
    auto parked = std::move(hiddenReusable);
    hiddenReusable.clear();
    for (auto const& win : parked) {
        if (!win || win->closed) continue;
        win->allowClose = true;
        Ended(win);
#if BERN_WINUI
        if (win->window) {
            try {
                win->window.Close();
            } catch (...) {
            }
        }
#else
        if (win->hwnd && IsWindow(win->hwnd)) {
            Win10Backdrop::RescueCoreWindow(win->hwnd);
            DestroyWindow(win->hwnd);
        }
#endif
    }
}

/// Park a reusable auxiliary window hidden instead of tearing down its HWND
/// and XAML tree, notifying the Rust session runtime of the close so state
/// remains identical to a full close.
inline void HideReusable(std::shared_ptr<Win> const& win) {
    SavePersistedFrame(*win);
    if (win->hoverTimerId && win->hwnd) {
        KillTimer(win->hwnd, win->hoverTimerId);
        win->hoverTimerId = 0;
    }
    if (win->hoverPollTimerId && win->hwnd) {
        KillTimer(win->hwnd, win->hoverPollTimerId);
        win->hoverPollTimerId = 0;
    }
    if (win->movingOrSizing) {
        win->movingOrSizing = false;
        bern::CompositorClock::Release();
    }
    std::vector<std::shared_ptr<Win>> sheets;
    for (auto const& other : all)
        if (other->owner == win.get()) sheets.push_back(other);
    for (auto const& sheet : sheets) {
        sheet->allowClose = true;
        if (sheet->sheet) sheet->sheet.Hide();
        Ended(sheet);
    }
    auto waits = std::move(win->waits);
    win->waits.clear();
    win->command = false;
    for (auto& wait : waits) wait.complete(Failure{"stale_window", "`" + win->id + "` closed while the command ran"});
    std::erase(all, win);
    win->hiddenReusable = true;
    win->closeAfterSave.reset();
    win->pending.Set(std::nullopt);
    win->hiddenByDeactivate = false;
    win->focused = false;
    win->allowClose = false;
    win->windowShown.Set(false);
    SyncKeepScreenOn(*win, false);
    if (win->root) {
        if (auto xamlRoot = win->root.XamlRoot()) {
            for (auto const& popup : media::VisualTreeHelper::GetOpenPopupsForXamlRoot(xamlRoot)) {
                popup.IsOpen(false);
            }
        }
    }
    if (win->failures) {
        ++win->failuresShown;
#if BERN_WINUI
        win->failures.as<controls::InfoBar>().IsOpen(false);
#else
        win->failures.Visibility(xaml::Visibility::Collapsed);
#endif
    }
    hiddenReusable.push_back(win);
    SyncPinnedForegroundHook();
    if (win->hwnd && IsWindow(win->hwnd)) {
        ShowWindow(win->hwnd, SW_HIDE);
    }
    uint64_t trimGen = ++win->reusableTrimGen;
    Host::After(std::chrono::milliseconds(300), [weakWin = std::weak_ptr<Win>(win), trimGen] {
        auto live = weakWin.lock();
        if (!live || live->closed || !live->hiddenReusable || live->reusableTrimGen != trimGen) return;
#if BERN_WINUI
        if (live->window && !live->Def().borderless && !live->Def().noActivate && live->shownOnce && !live->backdropDetached
            && live->backdropMode != "solid" && live->backdropMode != "acrylic" && live->backdropMode != "material"
            && live->window.SystemBackdrop()) {
            try {
                live->window.SystemBackdrop(nullptr);
                live->backdropHandle = nullptr;
                live->setBackdropDark = nullptr;
                live->backdropDetached = true;
            } catch (winrt::hresult_error const&) {
            }
        }
#endif
        if (live->windowSurfaces) live->windowSurfaces->Trim();
        std::erase_if(live->surfaceGroups, [](Win::SurfaceGroup const& group) { return group.owner.expired(); });
        auto groupsSnapshot = live->surfaceGroups;
        for (auto const& group : groupsSnapshot) {
            if (!group.owner.expired() && group.trim) group.trim();
        }
        B::DecodedCache::Trim(512u << 10);
        bern::pictures::TrimMemoryCache();
        DeferredDispose::RequestIdleTrim();
    });
    if (Host::handle) bern_window_closed(Host::handle, static_cast<uint32_t>(win->kind), win->generation);
    Snapshot::Schedule();
    Host::Post(ExitIfDone);
}

/// The window instance ended: release its drafts, controls and
/// subscriptions; application players stay.
inline void Ended(std::shared_ptr<Win> const& win) {
    if (win->closed) return;
    bool const wasHidden = win->hiddenReusable;
    win->hiddenReusable = false;
    SavePersistedFrame(*win);
    if (win->hoverTimerId && win->hwnd) {
        KillTimer(win->hwnd, win->hoverTimerId);
        win->hoverTimerId = 0;
    }
    if (win->hoverPollTimerId && win->hwnd) {
        KillTimer(win->hwnd, win->hoverPollTimerId);
        win->hoverPollTimerId = 0;
    }
    win->closed = true;
    SyncKeepScreenOn(*win);
    ++win->reusableTrimGen;
    if (win->windowSurfaces) win->windowSurfaces->Clear();
    win->surfaceGroups.clear();
    win->windowShown.Set(false);
    CloseAttachedWindows(*win);
#if BERN_WINUI
    win->setBackdropDark = nullptr;
    win->backdropHandle = nullptr;
    win->backdropDetached = false;
    SyncIdleCursor(*win);
    if (win->cursorShield) {
        DestroyWindow(win->cursorShield);
        win->cursorShield = nullptr;
    }
#else
    if (win->dragBar) {
        DestroyWindow(win->dragBar);
        win->dragBar = nullptr;
    }
    if (win->topResizeBar) {
        DestroyWindow(win->topResizeBar);
        win->topResizeBar = nullptr;
    }
    if (win->leftResizeBar) {
        DestroyWindow(win->leftResizeBar);
        win->leftResizeBar = nullptr;
    }
    if (win->rightResizeBar) {
        DestroyWindow(win->rightResizeBar);
        win->rightResizeBar = nullptr;
    }
#endif
    if (win->movingOrSizing) {
        win->movingOrSizing = false;
        bern::CompositorClock::Release();
    }
    if (win->attachedHost) {
        win->scope->Dispose();
        DeferredDispose::FlushAll();
        B::AllProbes().erase(win.get());
        win->attachedPlacement = {};
#if !BERN_WINUI
        win->attachedBackdrop = nullptr;
        win->attachedAnimOffsetDip = 0.0;
        if (win->source) {
            win->source.Content(nullptr);
            win->source.Close();
            win->source = nullptr;
        }
        win->island = nullptr;
#endif
        win->life.reset();
        return;
    }
    std::erase(all, win);
    std::erase(hiddenReusable, win);
    // Dialog windows over this one end with it.
    std::vector<std::shared_ptr<Win>> sheets;
    for (auto const& other : all)
        if (other->owner == win.get()) sheets.push_back(other);
    for (auto const& sheet : sheets) {
        sheet->allowClose = true;
        if (sheet->sheet) sheet->sheet.Hide();
        Ended(sheet);
    }
    win->scope->Dispose();
    DeferredDispose::FlushAll();
    B::AllProbes().erase(win.get());
    auto waits = std::move(win->waits);
    win->waits.clear();
    win->command = false;
    for (auto& wait : waits) wait.complete(Failure{"stale_window", "`" + win->id + "` closed while the command ran"});
    if (!wasHidden && Host::handle) bern_window_closed(Host::handle, static_cast<uint32_t>(win->kind), win->generation);
    SyncPinnedForegroundHook();
#if !BERN_WINUI
    if (win->source) {
        win->source.Content(nullptr);
        win->source.Close();
        win->source = nullptr;
    }
    win->island = nullptr;
#endif
    if (win->bigIcon) { DestroyIcon(win->bigIcon); win->bigIcon = nullptr; }
    if (win->smallIcon) { DestroyIcon(win->smallIcon); win->smallIcon = nullptr; }
    win->life.reset();
    if (app && win->Def().id == app->catalog.primary) {
        DestroyHiddenReusable();
    }
    if (all.empty() && !statusShown) {
        DestroyHiddenReusable();
        DeferredDispose::FlushAll();
        B::ClearTintBrushCache();
        B::DecodedCache::Clear();
    }
    Host::Post(ExitIfDone);
}

inline std::optional<CloseCheck> Evaluate(Win& win) {
    auto const& check = win.Def().close;
    if (!check) return std::nullopt;
    Ctx ctx;
    ctx.win = &win;
    return Reactive::Untrack([&] { return check(ctx); });
}

void DismissDialog(Win& win);
winrt::fire_and_forget ShowDialog(std::shared_ptr<Win> win, PendingClose pending);

inline void ChangeFullscreen(std::shared_ptr<Win> const& win, bool leaveOnly);

// A direct owner close must not bypass an owned dialog's close protocol.
// Include dialogs retained after a native presentation failure.
inline bool SheetBlocksClose(std::shared_ptr<Win> const& win, CloseResult& result, bool needsDialog = false) {
    if (win->owner) return false;
    for (auto const& sheet : all) {
        if (!sheet || sheet->closed || sheet->owner != win.get()) continue;
        bool busy = sheet->pending.Peek().has_value() || sheet->closeAfterSave || sheet->allowClose;
        if (!busy) {
            auto check = Evaluate(*sheet);
            busy = check && check->needsConfirmation;
        }
        if (busy || (needsDialog && sheet->sheet)) {
            result.outcome = CloseResult::Rejected;
            result.reason = busy ? "dialog_close_required" : "dialog_open";
            return true;
        }
    }
    if (needsDialog && (!win->modalHost->presentedSheet.expired() || win->modalHost->showing
        || !win->modalHost->stack.empty())) {
        result.outcome = CloseResult::Rejected;
        result.reason = "dialog_open";
        return true;
    }
    return false;
}

inline void FinishClose(std::shared_ptr<Win> const& win, CloseResult& result) {
    // Only after confirmation. Never release a fullscreen input site or
    // cache a fullscreen window. Keep close checks enabled on failure.
    if (win->closed || win->hiddenReusable || SheetBlocksClose(win, result)) return;
    if (win->fullscreen.Peek() || win->changingFullscreen) {
        // Presenter changes can synchronously run a watch that edits the
        // draft or asks to close it again. Neither belongs to this decision.
        auto const generation = win->generation;
        auto const revision = win->closeRevision;
        try {
            if (!win->changingFullscreen) ChangeFullscreen(win, true);
        } catch (...) {
            ReportCurrent("restore presenter before close");
            result.outcome = CloseResult::Rejected;
            result.reason = "window_restore_failed";
            return;
        }
        if (win->closed || win->hiddenReusable) return;
        if (win->generation != generation || win->changingFullscreen || win->fullscreen.Peek()) {
            result.outcome = CloseResult::Rejected;
            result.reason = "window_restore_failed";
            return;
        }
        if (win->closeRevision != revision || win->pending.Peek().has_value()) {
            result.outcome = CloseResult::Rejected;
            result.reason = "stale_confirmation";
            return;
        }
        // Restoring the presenter may itself have opened or edited a sheet.
        if (SheetBlocksClose(win, result)) return;
    }
    win->allowClose = true;
    DismissDialog(*win);
    if (win->owner) {
        auto sheet = win->sheet;
        Ended(win);
        if (sheet) sheet.Hide();
        return;
    }
    if (CanHideReusable(*win)) {
        HideReusable(win);
        return;
    }
    if (win->hwnd) {
        for (auto const& other : all) {
            if (other && other.get() != win.get() && !other->closed && other->hwnd
                && GetWindowLongPtrW(other->hwnd, GWLP_HWNDPARENT) == reinterpret_cast<LONG_PTR>(win->hwnd)) {
                SetWindowLongPtrW(other->hwnd, GWLP_HWNDPARENT, 0);
            }
        }
    }
    Ended(win);
#if BERN_WINUI
    win->window.Close();
#else
    HWND hwnd = win->hwnd;
    if (all.empty() && statusShown) HideOrphanIslandsWindows();
    if (hwnd && IsWindow(hwnd)) {
        Win10Backdrop::RescueCoreWindow(hwnd);
        ShowWindow(hwnd, SW_HIDE);
        DestroyWindow(hwnd);
    }
    if (all.empty() && statusShown) HideOrphanIslandsWindows();
#endif
}

// Associate a quit with one generation and, if necessary, one save.
// A callback from an earlier draft must never advance a later request.
struct QuitStep {
    std::weak_ptr<Win> window;
    uint64_t generation = 0;
    std::shared_ptr<bool> save;
    std::weak_ptr<Win> releasingSheet;
    std::optional<std::string> confirmation;
    bool selected = false;

    bool Matches(std::shared_ptr<Win> const& win) const {
        return win && window.lock() == win && generation == win->generation;
    }
};
inline std::shared_ptr<QuitStep> quitPending;
inline void ContinueQuit();

inline void SheetReleased(std::shared_ptr<Win> const& owner, std::shared_ptr<Win> const& sheet) {
    bool current = owner && owner->modalHost->presentedSheet.lock() == sheet;
    if (current) {
        owner->modalHost->presentedSheet.reset();
        if (!owner->closed && !owner->hiddenReusable && !owner->modalHost->stack.empty()) {
            B::ScheduleModalSync(owner->modalHost);
        }
    }
    auto step = quitPending;
    if (!step || step->releasingSheet.lock() != sheet) return;
    quitPending.reset();
    if (current && step->Matches(owner) && !owner->closed && !owner->hiddenReusable && !quitting) ContinueQuit();
}

inline void NextQuitStep(std::shared_ptr<QuitStep> const& step, CloseResult const& result) {
    if (!step || step != quitPending) return;
    quitPending.reset();
    if (!quitting && result.outcome == CloseResult::Closed) ContinueQuit();
}

/// Run the window's close check and ask the session runtime whether to close
/// now or wait for a decision. A pending confirmation is returned again
/// rather than asked twice.
inline CloseResult RequestClose(std::shared_ptr<Win> const& win, bool close, std::shared_ptr<QuitStep> const& quit = {}) {
    CloseResult result;
    result.window = win->id;
    if (win->closeAfterSave && *win->closeAfterSave) {
        result.outcome = CloseResult::Rejected;
        result.reason = "save_in_progress";
        return result;
    }
    auto check = Evaluate(*win);
    bool needs = check && check->needsConfirmation;
    if (SheetBlocksClose(win, result, needs)) return result;
    bool canSave = check && static_cast<bool>(check->save);
    auto reply = Host::Take(bern_window_request_close(Host::handle, static_cast<uint32_t>(win->kind), win->generation, needs ? 1 : 0, canSave ? 1 : 0));
    Reader reader(reply);
    if (auto failure = Host::Status(reply, reader)) throw Fault{failure->code, failure->message};
    ++win->closeRevision;
    win->closeAfterSave.reset();
    if (reader.U8() == 0) {
        if (quitPending && quitPending != quit && quitPending->Matches(win)) quitPending.reset();
        // The runtime may have invalidated a prompt after the draft
        // became clean. Remove its input block even if restoration fails.
        if (win->pending.Peek().has_value()) {
            win->pending.Set(std::nullopt);
            DismissDialog(*win);
            Snapshot::Schedule();
        }
        if (close) FinishClose(win, result);
        return result;
    }
    PendingClose pending;
    pending.id = reader.Text();
    pending.message = check ? check->message : winrt::hstring();
    pending.canSave = canSave;
    pending.draftRevision = reader.U64();
    // Repeating an unchanged request returns the same ID. After an edit
    // a new single-window confirmation must not resume the old app quit.
    if (quit && quit == quitPending && quit->Matches(win)) {
        quit->confirmation = pending.id;
    } else if (quitPending && quitPending->Matches(win) && quitPending->confirmation != pending.id) {
        quitPending.reset();
    }
    win->pending.Set(pending);
    ShowDialog(win, pending);
    Snapshot::Schedule();
    // ShowAsync can fail synchronously if another native dialog owns the root.
    auto presented = win->pending.Peek();
    if (!presented || presented->id != pending.id) {
        result.outcome = CloseResult::Rejected;
        result.reason = "confirmation_unavailable";
        return result;
    }
    result.outcome = CloseResult::ConfirmationRequired;
    result.confirmation = pending.id;
    result.draftRevision = pending.draftRevision;
    result.decisions = canSave ? std::vector<uint32_t>{0, 1, 2} : std::vector<uint32_t>{1, 2};
    result.message = Utf8(pending.message);
    return result;
}

inline void RequestCloseSafely(std::shared_ptr<Win> const& win) {
    try {
        RequestClose(win, true);
    } catch (Fault const& fault) {
        win->Fail(Failure{fault.code, fault.message});
    }
}

inline void DismissDialog(Win& win) {
    auto dialog = win.dialog;
    win.dialog = nullptr;
    win.dialogConfirmation.clear();
    if (dialog) dialog.Hide();
}

using CloseOutcome = std::function<void(std::optional<CloseResult> const&, std::optional<Failure> const&)>;

/// Apply a decision from the dialog or from an external entry. A save that
/// fails keeps the window open.
inline void ConfirmClose(std::shared_ptr<Win> const& win, std::string const& confirmation, uint32_t decision, CloseOutcome completion) {
    Writer writer;
    writer.Text(confirmation);
    writer.U32(decision);
    auto reply = Host::Take(bern_window_confirm_close(Host::handle, static_cast<uint32_t>(win->kind), win->generation, writer.bytes.data(), writer.bytes.size()));
    auto current = win->pending.Peek();
    uint64_t revision = current ? current->draftRevision : 0;
    auto quit = quitPending && quitPending->Matches(win) && !quitPending->save
        && quitPending->confirmation == confirmation && current && current->id == confirmation
        ? quitPending : nullptr;
    Reader reader(reply);
    if (auto failure = Host::Status(reply, reader)) {
        // A stale confirmation no longer describes the window.
        if (failure->code == "stale_confirmation" && current && current->id == confirmation) {
            win->pending.Set(std::nullopt);
            DismissDialog(*win);
        }
        if (quit == quitPending) quitPending.reset();
        completion(std::nullopt, failure);
        return;
    }
    auto step = reader.U8();
    win->pending.Set(std::nullopt);
    DismissDialog(*win);
    Snapshot::Schedule();
    CloseResult result;
    result.window = win->id;
    result.draftRevision = revision;
    switch (step) {
    case 0:
        FinishClose(win, result);
        completion(result, std::nullopt);
        NextQuitStep(quit, result);
        break;
    case 1: {
        auto check = Evaluate(*win);
        if (!check || !check->save) {
            if (quit == quitPending) quitPending.reset();
            completion(std::nullopt, Failure{"invalid_params", "no save command"});
            return;
        }
        Ctx ctx;
        ctx.win = win.get();
        // An auxiliary window can be parked and reopened using the same
        // Win object. Only the latest save of this exact draft may close it.
        auto ticket = std::make_shared<bool>(true);
        win->closeAfterSave = ticket;
        if (quit) quit->save = ticket;
        check->save(ctx, [win, result, completion, ticket, generation = win->generation, revision = win->closeRevision](std::optional<Failure> const& failure) mutable {
            auto waiting = quitPending && quitPending->save == ticket ? quitPending : nullptr;
            if (win->closed || win->hiddenReusable || win->generation != generation) {
                if (waiting) quitPending.reset();
                completion(std::nullopt, Failure{"stale_window", "the window closed while saving"});
                return;
            }
            if (win->closeAfterSave != ticket || win->closeRevision != revision) {
                if (win->closeAfterSave == ticket) win->closeAfterSave.reset();
                if (waiting) quitPending.reset();
                completion(std::nullopt, Failure{"stale_confirmation", "the close request changed while saving"});
                return;
            }
            if (!failure) {
                // The save is complete. Keep its identity until restoration
                // finishes, but allow a reentrant request to supersede it.
                *ticket = false;
                FinishClose(win, result);
                // A synchronous restore callback can start a quit while the
                // matching save is finishing. Do not advance an unrelated one.
                if (quitPending && quitPending->save == ticket) waiting = quitPending;
                if (win->closeAfterSave == ticket) win->closeAfterSave.reset();
                completion(result, std::nullopt);
                NextQuitStep(waiting, result);
            } else {
                if (waiting) quitPending.reset();
                win->closeAfterSave.reset();
                result.outcome = CloseResult::Rejected;
                result.reason = "save_failed: " + failure->code + ": " + failure->message;
                completion(result, std::nullopt);
            }
        });
        break;
    }
    default:
        result.outcome = CloseResult::Rejected;
        if (quit == quitPending) quitPending.reset();
        result.reason = "cancelled";
        completion(result, std::nullopt);
        break;
    }
}

inline void RevealQuitTarget(std::shared_ptr<Win> const& target) {
    HWND hwnd = target->hwnd;
    if (!hwnd || !IsWindow(hwnd)) return;
    if (!IsWindowVisible(hwnd)) ShowWindow(hwnd, SW_SHOW);
    if (IsIconic(hwnd)) ShowWindow(hwnd, SW_RESTORE);
    SetForegroundWindow(hwnd);
}

/// Walk open windows requiring close confirmation before terminating the app.
inline void ContinueQuit() {
    while (!quitting && !quitPending) {
        auto step = std::make_shared<QuitStep>();
        quitPending = step;
        std::shared_ptr<Win> target;
        // A sheet closes with its owner. Settle child drafts first.
        auto windows = all;
        for (auto it = windows.rbegin(); it != windows.rend(); ++it) {
            auto const& candidate = *it;
            if (!candidate || candidate->closed || candidate->hiddenReusable || candidate->allowClose || candidate->attachedHost) {
                continue;
            }
            auto sheet = candidate->modalHost->presentedSheet.lock();
            if (sheet && (sheet->closed || sheet->allowClose || !sheet->sheet)) {
                // Ended removes a sheet before Hide releases the native slot.
                // Only this exact sheet may resume this owner's quit step.
                step->window = candidate;
                step->generation = candidate->generation;
                step->releasingSheet = sheet;
                return;
            }
            if (candidate->closeAfterSave || candidate->pending.Peek().has_value()) {
                target = candidate;
                break;
            }
            auto check = Evaluate(*candidate);
            if (check && check->needsConfirmation) {
                // Even a clean sheet must vacate a dirty owner's XamlRoot.
                target = sheet ? sheet : candidate;
                break;
            }
        }
        if (!target) {
            // Shutdown releases input sites too. Leave full screen only after
            // all confirmations, then recheck after synchronous callbacks.
            for (auto const& win : windows) {
                if (!win || win->closed || win->hiddenReusable || win->attachedHost) continue;
                if (win->changingFullscreen) {
                    quitPending.reset();
                    return;
                }
                if (!win->fullscreen.Peek()) continue;
                try {
                    ChangeFullscreen(win, true);
                } catch (...) {
                    quitPending.reset();
                    ReportCurrent("restore presenter before quit");
                    return;
                }
                quitPending.reset();
                if (win->fullscreen.Peek()) return;
                break;
            }
            if (!quitPending) continue;
            quitPending.reset();
            Quit();
            return;
        }
        step->window = target;
        step->generation = target->generation;
        step->selected = true;
        step->save = target->closeAfterSave;
        if (step->save) return;
        if (auto pending = target->pending.Peek()) step->confirmation = pending->id;
        RevealQuitTarget(target);
        if (quitPending != step) return;
        if (!step->Matches(target) || target->closed || target->hiddenReusable) {
            quitPending.reset();
            return;
        }
        if (step->save || target->pending.Peek().has_value()) return;
        try {
            auto result = RequestClose(target, true, step);
            if (quitPending != step || result.outcome == CloseResult::ConfirmationRequired) return;
            quitPending.reset();
            if (result.outcome != CloseResult::Closed) return;
        } catch (Fault const& fault) {
            if (quitPending == step) quitPending.reset();
            target->Fail(Failure{fault.code, fault.message});
            return;
        }
    }
}

/// Honor the window close checks for an application quit request.
inline void RequestQuit() {
    if (quitPending) {
        if (!quitPending->selected) return;
        auto target = quitPending->window.lock();
        if (quitPending->Matches(target) && !target->closed && !target->hiddenReusable) {
            if (target->pending.Peek().has_value()) {
                RevealQuitTarget(target);
                return;
            }
            if (!quitPending->save || target->closeAfterSave == quitPending->save) return;
        }
        quitPending.reset();
    }
    ContinueQuit();
}

inline winrt::fire_and_forget ShowDialog(std::shared_ptr<Win> win, PendingClose pending) {
    // A sheet renders the pending decision in its own native buttons.
    // No invisible prompt while the native presentation is still starting.
    if (win->sheet) {
        if (!win->root || !win->root.IsLoaded()) {
            ConfirmClose(win, pending.id, 2u, [](auto const&, auto const&) {});
        }
        co_return;
    }
    // The same confirmation is already on screen.
    if (win->dialog && win->dialogConfirmation == pending.id) co_return;
    DismissDialog(*win);
    controls::ContentDialog dialog;
    if (auto style = Styles::Named(L"DefaultContentDialogStyle")) dialog.Style(style);
    dialog.Title(winrt::box_value(pending.message));
    dialog.Content(winrt::box_value(bern::Text::Tr(pending.canSave ? "bern.close.save_detail" : "bern.close.discard_detail")));
    dialog.CloseButtonText(bern::Text::Tr("bern.close.cancel"));
    auto root = win->owner ? win->owner->root : win->root;
    dialog.XamlRoot(root.XamlRoot());
    dialog.RequestedTheme(root.ActualTheme());
#if !BERN_WINUI
    B::ApplySystemDialogChrome(dialog, B::IsDark(win->root));
    std::weak_ptr<Win> weakWin = win;
    dialog.Opened([weakDialog = winrt::make_weak(dialog), weakWin](auto&&, auto&&) {
        auto w = weakWin.lock();
        if (!w || w->closed || !w->root) return;
        auto theme = w->root.ActualTheme();
        if (auto d = weakDialog.get()) {
            d.RequestedTheme(theme);
            B::ApplySystemDialogChrome(d, theme == xaml::ElementTheme::Dark);
        }
        B::SyncModalSmokeTheme(w->root, theme);
        QueueModalPopupBoundsSync(w.get());
    });
#endif
    if (pending.canSave) {
        dialog.PrimaryButtonText(bern::Text::Tr("bern.close.save"));
        dialog.SecondaryButtonText(bern::Text::Tr("bern.close.dont_save"));
        dialog.DefaultButton(controls::ContentDialogButton::Primary);
    } else {
        dialog.PrimaryButtonText(bern::Text::Tr("bern.close.discard"));
        dialog.DefaultButton(controls::ContentDialogButton::Close);
    }
    win->dialog = dialog;
    win->dialogConfirmation = pending.id;
    controls::ContentDialogResult result = controls::ContentDialogResult::None;
    try {
        result = co_await dialog.ShowAsync();
    } catch (...) {
        // Cancel the exact request through the session protocol. Clearing
        // only the local block would leave the session reporting Closing.
        if (win->dialog == dialog && win->dialogConfirmation == pending.id) {
            win->dialog = nullptr;
            win->dialogConfirmation.clear();
            auto current = win->pending.Peek();
            if (!win->closed && !win->hiddenReusable && current && current->id == pending.id) {
                ConfirmClose(win, pending.id, 2u, [](auto const&, auto const&) {});
            }
            Snapshot::Schedule();
        }
        co_return;
    }
    // Answered elsewhere, for example by an external entry.
    if (win->dialog != dialog) co_return;
    win->dialog = nullptr;
    win->dialogConfirmation.clear();
    uint32_t decision = result == controls::ContentDialogResult::Primary ? (pending.canSave ? 0u : 1u)
        : result == controls::ContentDialogResult::Secondary              ? 1u
                                                                           : 2u;
    ConfirmClose(win, pending.id, decision, [](auto const&, auto const&) {});
}

inline void SheetUnavailable(std::shared_ptr<Win> const& win, uint64_t instance, controls::ContentDialog const& dialog, bool opened) {
    if (win->closed || win->generation != instance || win->sheet != dialog) return;
    win->retrySheet = std::exchange(win->sheet, nullptr);
    // A mount or an external command can write before the first Opened.
    // Roll back only a fresh registration. Keep existing drafts and saves
    // reachable through the session and use the owner's root on a retry.
    auto check = Evaluate(*win);
    if (!opened && !win->closeRevision && !win->closeAfterSave && !win->pending.Peek()
        && !(check && check->needsConfirmation)) {
        Ended(win);
    } else if (auto pending = win->pending.Peek()) {
        ConfirmClose(win, pending->id, 2u, [](auto const&, auto const&) {});
    }
    if (!win->closed) {
        win->windowShown.Set(false);
        win->ScheduleReport();
    }
    Snapshot::Schedule();
}

inline void QueueSheetDecision(std::shared_ptr<Win> const& win, PendingClose const& pending, controls::ContentDialogResult result) {
    using Result = controls::ContentDialogResult;
    auto decision = result == Result::Primary ? (pending.canSave ? 0u : 1u)
        : (result == Result::Secondary && pending.canSave) ? 1u : 2u;
    // Let Closing unwind before a save or discard can call sheet.Hide().
    // An external answer or a newer prompt can win the race.
    Host::Post([weak = std::weak_ptr<Win>(win), instance = win->generation, id = pending.id, decision] {
        auto target = weak.lock();
        if (!target || target->generation != instance || target->closed || target->hiddenReusable || !target->sheet) return;
        auto current = target->pending.Peek();
        if (!current || current->id != id) return;
        ConfirmClose(target, id, decision, [](auto const&, auto const&) {});
    });
}

using Complete = std::function<void(std::optional<Failure> const&)>;

inline void Minimize(Win& win, Complete done) {
    HWND hwnd = win.hwnd;
    win.Perform([hwnd] { ShowWindow(hwnd, SW_MINIMIZE); }, [](Facts const& facts) { return facts.visibility == 1; }, std::move(done));
}

inline void Restore(Win& win, Complete done) {
    auto facts = win.CurrentFacts();
    if (facts.size == 2 && facts.visibility != 1) {
        // Restore can return to either a normal or a maximized presenter.
        // A minimized window first restores to its prior size, as usual.
        auto live = Find(&win);
        if (!live || win.changingFullscreen) {
            done(Failure{"window_unavailable", "cannot restore this presentation"});
            return;
        }
        auto const instance = win.generation;
        try {
            ChangeFullscreen(live, true);
        } catch (...) {
            ReportCurrent("restore fullscreen");
            done(Failure{"window_restore_failed", "cannot leave fullscreen"});
            return;
        }
        if (win.closed || win.hiddenReusable || win.generation != instance || win.fullscreen.Peek()) {
            done(Failure{"window_restore_failed", "cannot leave fullscreen"});
            return;
        }
        win.Perform([live] {
            if (!IsWindowVisible(live->hwnd)) ShowWindow(live->hwnd, SW_SHOWNOACTIVATE);
        }, [](Facts const& f) { return f.visibility == 0 && f.size != 2; }, std::move(done));
        return;
    }
    HWND hwnd = win.hwnd;
    win.Perform(
        [hwnd] {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        },
        [facts](Facts const& f) { return f.visibility == 0 && (facts.visibility == 1 ? f.size == facts.size : f.size == 0); }, std::move(done));
}

inline void Maximize(Win& win, Complete done) {
    HWND hwnd = win.hwnd;
    win.Perform([hwnd] { ShowWindow(hwnd, SW_MAXIMIZE); }, [](Facts const& facts) { return facts.size == 1; }, std::move(done));
}

inline void Move(Win& win, double x, double y, Complete done) {
    Win* target = &win;
    win.Perform(
        [target, x, y] { SetPosition(*target, x, y); },
        [x, y](Facts const& facts) { return std::abs(facts.x - x) <= 1.5 && std::abs(facts.y - y) <= 1.5; }, std::move(done));
}

inline void Resize(Win& win, double width, double height, Complete done) {
    double minimumWidth = win.Def().minWidth.value_or(1);
    double minimumHeight = win.Def().minHeight.value_or(1);
    if (width < minimumWidth || height < minimumHeight) {
        done(Failure{"out_of_range", "`" + win.id + "` needs at least " + R::Number(minimumWidth) + " × " + R::Number(minimumHeight)});
        return;
    }
    Win* target = &win;
    win.Perform(
        [target, width, height] { SetOuterSize(*target, width, height); },
        [width, height](Facts const& facts) { return std::abs(facts.width - width) <= 1.5 && std::abs(facts.height - height) <= 1.5; },
        std::move(done));
}

/// Open the windows declared `initial: open`.
inline void OpenInitial() {
    // Started at logon: only the status item shows.
    if (Host::atLogin && app->statusItem) return;
    for (auto const& def : app->windows) {
        if (!def.initialOpen || !def.attachTo.empty()) continue;
        try {
            Open(def.id, {}, true);
        } catch (Fault const& fault) {
            Report("cannot open `" + def.id + "`: " + fault.message);
        } catch (winrt::hresult_error const& error) {
            Report("cannot open `" + def.id + "`: " + Utf8(error.message()));
        }
    }
    ExitIfDone();
}

inline void ReopenPrimary() {
    try {
        Open(app->catalog.primary);
    } catch (Fault const& fault) {
        Report("cannot open `" + app->catalog.primary + "`: " + fault.message);
    }
}

inline void Close(std::string const& kindId, std::string const& key = {}) {
    int kind = FindKind(kindId);
    if (kind < 0) return;
    auto const& def = app->windows[kind];
    std::string const effectiveKey = def.multi ? key : std::string();
    if (auto win = FindKeyed(kind, effectiveKey)) RequestClose(win, true);
}

inline void Activate(std::string const& kindId, std::string const& key = {}) {
    int kind = FindKind(kindId);
    if (kind < 0) throw Fault{"target_not_found", "no window kind `" + kindId + "`"};
    auto const& def = app->windows[kind];
    std::string const effectiveKey = def.multi ? key : std::string();
    if (auto win = FindKeyed(kind, effectiveKey)) {
        Show(*win);
        return;
    }
    Open(kindId, effectiveKey);
}

inline void ToggleFullscreen(std::string const& kindId, std::string const& key = {}) {
    int kind = FindKind(kindId);
    if (kind < 0) return;
    auto const& def = app->windows[kind];
    std::string const effectiveKey = def.multi ? key : std::string();
    auto win = FindKeyed(kind, effectiveKey);
    if (!win || win->owner || win->changingFullscreen) return;
    // A command can address a different window which is still mounting.
    FinishInitialChrome(win.get());
    ApplyInitialPlacement(win);
    ChangeFullscreen(win, false);
}

inline void ChangeFullscreen(std::shared_ptr<Win> const& win, bool leaveOnly) {
    if (!win || win->closed || win->hiddenReusable || win->owner || !win->hwnd || win->changingFullscreen) return;
    FullscreenChange transition(*win);
#if BERN_WINUI
    if (!win->window) return;
    auto app = win->window.AppWindow();
    using winrt::Microsoft::UI::Windowing::AppWindowPresenterKind;
    HWND hwnd = win->hwnd;
    // Suppress DWM window transition animations while switching a maximized
    // window to or from FullScreen so WinAppSDK's internal restore/maximize
    // steps do not flash a small window or play a shrink-then-expand zoom.
    struct FullscreenTransitionGuard {
        Win& win;
        HWND hwnd;
        bool disabledTransitions = false;
        FullscreenTransitionGuard(Win& w, HWND h, Win::FullscreenTransition mode) : win(w), hwnd(h) {
            if (mode != Win::FullscreenTransition::None && hwnd) {
                win.fullscreenTransition = mode;
                BOOL disable = TRUE;
                if (SUCCEEDED(DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, &disable, sizeof(disable)))) {
                    disabledTransitions = true;
                }
            }
        }
        ~FullscreenTransitionGuard() {
            win.fullscreenTransition = Win::FullscreenTransition::None;
            if (disabledTransitions && hwnd) {
                DwmFlush();
                BOOL disable = FALSE;
                DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, &disable, sizeof(disable));
            }
        }
    };
    if (app.Presenter().Kind() != AppWindowPresenterKind::FullScreen) {
        if (leaveOnly) {
            win->fullscreen.Set(false);
            if (!win->closed && !win->hiddenReusable && !win->window.ExtendsContentIntoTitleBar())
                WindowManager::RestoreTitleBar(*win);
            win->presenterDirty = true;
            win->ScheduleReport();
            return;
        }
        bool const pending = win->maximizeOnFullscreenRestore;
        bool const wasMaximized = pending || IsZoomed(hwnd) != 0;
        win->fullscreenWasMaximized = wasMaximized;
        if (!pending) win->hasFullscreenNormalRect = false;
        if (wasMaximized) {
            WINDOWPLACEMENT wp{sizeof(wp)};
            if (!pending && GetWindowPlacement(hwnd, &wp)) {
                win->fullscreenNormalRect = wp.rcNormalPosition;
                win->hasFullscreenNormalRect = true;
            }
            MONITORINFO mi{sizeof(mi)};
            if (GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mi)) {
                win->fullscreenMonitorRect = mi.rcMonitor;
                win->fullscreenWorkRect = mi.rcWork;
            }
        }
        FullscreenTransitionGuard guard(*win, hwnd,
            wasMaximized && !IsIconic(hwnd) ? Win::FullscreenTransition::EnteringFromMaximized : Win::FullscreenTransition::None);
        // Work around WinUI 3 reserving a 1px top border row above the
        // XAML bridge in FullScreen while ExtendsContentIntoTitleBar is
        // enabled (`microsoft-ui-xaml#12138`, also `WindowsAppSDK#6981`).
        try {
            if (win->window.ExtendsContentIntoTitleBar()) {
                // Unregister the custom drag element before disabling its
                // non-client input site. RestoreTitleBar reattaches it.
                if (win->titleBar) {
                    win->window.SetTitleBar(nullptr);
                    win->titleBar.Visibility(xaml::Visibility::Collapsed);
                }
                win->window.ExtendsContentIntoTitleBar(false);
            }
            app.SetPresenter(AppWindowPresenterKind::FullScreen);
        } catch (...) {
            win->fullscreenWasMaximized = false;
            if (!pending) win->hasFullscreenNormalRect = false;
            WindowManager::RestoreTitleBar(*win);
            throw;
        }
        if (app.Presenter().Kind() != AppWindowPresenterKind::FullScreen) {
            win->fullscreenWasMaximized = false;
            if (!pending) win->hasFullscreenNormalRect = false;
            WindowManager::RestoreTitleBar(*win);
        } else {
            win->maximizeOnFullscreenRestore = false;
        }
    } else {
        bool const minimized = IsIconic(hwnd) != 0;
        bool const returnMaximized = win->fullscreenWasMaximized && IsWindowVisible(hwnd) && !minimized
            && GetForegroundWindow() == hwnd;
        if (returnMaximized) {
            MONITORINFO mi{sizeof(mi)};
            if (GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mi)) {
                win->fullscreenMonitorRect = mi.rcMonitor;
                win->fullscreenWorkRect = mi.rcWork;
            }
        }
        FullscreenTransitionGuard guard(*win, hwnd,
            returnMaximized ? Win::FullscreenTransition::LeavingToMaximized : Win::FullscreenTransition::None);
        app.SetPresenter(AppWindowPresenterKind::Overlapped);
        if (win->closed || win->hiddenReusable || app.Presenter().Kind() == AppWindowPresenterKind::FullScreen) return;
        win->maximizeOnFullscreenRestore = std::exchange(win->fullscreenWasMaximized, false);
        if (minimized && IsWindowVisible(hwnd) && !IsIconic(hwnd)) {
            // SetPresenter may restore an iconic window. ShowWindow returns
            // the previous visibility, so check the actual state afterwards.
            ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
            if (win->closed || win->hiddenReusable || win->hwnd != hwnd) return;
            if (IsWindowVisible(hwnd) && !IsIconic(hwnd)) {
                WINDOWPLACEMENT wp{sizeof(wp)};
                if (GetWindowPlacement(hwnd, &wp)) {
                    wp.flags &= ~WPF_RESTORETOMAXIMIZED;
                    wp.showCmd = SW_SHOWMINNOACTIVE;
                    SetWindowPlacement(hwnd, &wp);
                }
            }
        }
        if (win->closed || win->hiddenReusable || !win->hwnd) return;
        if (returnMaximized) RestoreFullscreenPlacement(win);
        if (win->closed || win->hiddenReusable || !win->hwnd) return;
        // ShowChrome consults this flag when restoring the immersive drag strip.
        win->fullscreen.Set(false);
        if (win->closed || win->hiddenReusable) return;
        WindowManager::RestoreTitleBar(*win);
    }
    win->fullscreen.Set(app.Presenter().Kind() == AppWindowPresenterKind::FullScreen);
    WindowManager::SyncIdleCursor(*win);
#else
    // The system XAML has no presenters: a window without a frame over
    // its monitor, then back where it was.
    HWND hwnd = win->hwnd;
    if (!win->fullscreen.Get()) {
        if (leaveOnly) return;
        win->restoreStyle = GetWindowLongPtrW(hwnd, GWL_STYLE);
        MONITORINFO info{sizeof(MONITORINFO)};
        if (!GetWindowPlacement(hwnd, &win->restorePlacement)
            || !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &info)) return;
        win->fullscreen.Set(true);
        SetWindowLongPtrW(hwnd, GWL_STYLE, win->restoreStyle & ~WS_OVERLAPPEDWINDOW);
        auto const& r = info.rcMonitor;
        const auto flags = SWP_NOOWNERZORDER | SWP_FRAMECHANGED
            | (GetForegroundWindow() == hwnd ? 0 : SWP_NOACTIVATE | SWP_NOZORDER);
        SetWindowPos(hwnd, HWND_TOP, r.left, r.top, r.right - r.left, r.bottom - r.top, flags);
        WindowManager::SyncUnifiedChrome(*win);
    } else {
        // Restore only the frame bits removed on entry. Preserve any
        // changes in WS_VISIBLE, WS_MINIMIZE and WS_DISABLED made since.
        auto placement = win->restorePlacement;
        bool const maximized = win->maximizeOnFullscreenRestore || placement.showCmd == SW_SHOWMAXIMIZED
            || (placement.flags & WPF_RESTORETOMAXIMIZED);
        bool const background = GetForegroundWindow() != hwnd;
        bool const maximizeOnRestore = maximized && (!IsWindowVisible(hwnd) || IsIconic(hwnd) || background);
        placement.flags &= ~WPF_RESTORETOMAXIMIZED;
        if (!IsWindowVisible(hwnd)) placement.showCmd = SW_HIDE;
        else if (IsIconic(hwnd)) placement.showCmd = SW_SHOWMINNOACTIVE;
        else if (background) placement.showCmd = SW_SHOWNOACTIVATE;
        else placement.showCmd = maximized ? SW_SHOWMAXIMIZED : SW_SHOWNORMAL;
        LONG_PTR style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        LONG_PTR frame = (style & ~WS_OVERLAPPEDWINDOW) | (win->restoreStyle & WS_OVERLAPPEDWINDOW);
        SetLastError(ERROR_SUCCESS);
        if (!SetWindowLongPtrW(hwnd, GWL_STYLE, frame) && GetLastError() != ERROR_SUCCESS) return;
        if (!SetWindowPlacement(hwnd, &placement)) {
            SetWindowLongPtrW(hwnd, GWL_STYLE, style);
            return;
        }
        win->maximizeOnFullscreenRestore = maximizeOnRestore;
        win->fullscreen.Set(false);
        if (win->closed || win->hiddenReusable || !win->hwnd) return;
        SetWindowPos(hwnd, nullptr, 0, 0, 0, 0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        WindowManager::SyncUnifiedChrome(*win);
        WindowManager::ShowZoom(*win);
    }
#endif
    if (!win->closed) win->ScheduleReport();
}

}

namespace WindowOps {
inline void ToggleFullscreen(Ctx const& ctx, std::string const& kind, std::string const& key) {
    WindowManager::FinishInitialChrome(ctx.win);
    WindowManager::ToggleFullscreen(kind, key);
}

/// `windows.<kind>.open()` in declarations.
inline void Open(Ctx const& ctx, std::string const& kind, std::string const& key) {
    try {
        WindowManager::FinishInitialChrome(ctx.win);
        WindowManager::Open(kind, key);
    } catch (Fault const& fault) {
        if (ctx.win) ctx.win->Fail(Failure{fault.code, fault.message});
    }
}

/// `windows.<kind>.activate()` in declarations.
inline void Activate(Ctx const& ctx, std::string const& kind, std::string const& key) {
    try {
        WindowManager::FinishInitialChrome(ctx.win);
        WindowManager::Activate(kind, key);
    } catch (Fault const& fault) {
        if (ctx.win) ctx.win->Fail(Failure{fault.code, fault.message});
    }
}

/// `windows.<kind>.close()` in declarations: the close protocol, as from the
/// title bar.
inline void Close(Ctx const& ctx, std::string const& kind, std::string const& key) {
    try {
        WindowManager::FinishInitialChrome(ctx.win);
        WindowManager::Close(kind, key);
    } catch (Fault const& fault) {
        if (ctx.win) ctx.win->Fail(Failure{fault.code, fault.message});
    }
}

}

// ---------------------------------------------------------------------------
// Session commands of external entries, run through the same closures the
// user's input runs, in the order of the framework session catalog.

namespace Session {

inline void Send(uint64_t request, Bytes const& bytes) {
    bern_session_complete(Host::handle, request, bytes.data(), bytes.size());
    Snapshot::Schedule();
}

inline void Complete(uint64_t request, uint32_t index, Value const& result) {
    Writer writer;
    writer.U8(0);
    writer.U32(index);
    auto const& results = app->catalog.sessionResults;
    if (index < results.size()) Codec::Encode(result, results[index], app->catalog.types, writer);
    Send(request, writer.bytes);
}

inline void Fail(uint64_t request, std::string const& code, std::string const& message) {
    Writer writer;
    writer.U8(1);
    writer.Text(code);
    writer.Text(message);
    Send(request, writer.bytes);
}

/// The control mounted at `target`, copied: running its action may unmount it.
inline ControlEntry Find(std::string const& target) {
    ControlEntry const* found = nullptr;
    int matches = 0;
    for (auto const& [token, entry] : Controls::entries)
        if (entry.target == target && entry.IsShown()) {
            found = &entry;
            ++matches;
        }
    if (matches == 0) throw Fault{"target_not_found", "no mounted control `" + target + "`; see ui.inspect"};
    if (matches > 1) throw Fault{"target_ambiguous", "`" + target + "` is mounted in several places"};
    if (found->window && found->window->IsBlocked())
        throw Fault{"target_blocked", "`" + target + "` is blocked by the close confirmation of `" + found->window->id + "`; decide it with window.confirm_close"};
    if (found->enabled && !Reactive::Untrack([&] { return found->enabled(); })) throw Fault{"target_unavailable", "`" + target + "` is disabled"};
    return *found;
}

template <class F> F Need(ControlEntry const& entry, F const& action, char const* name) {
    if (!action) throw Fault{"target_unavailable", "`" + entry.target + "` (" + entry.role + ") does not support " + name};
    return action;
}

inline Value Inspect() {
    auto optional = [](std::optional<std::string> const& text) { return text ? Value::Some(Value::Text(*text)) : Value::None(); };
    Values rows;
    for (auto const& [token, entry] : Controls::entries) {
        if (!entry.IsShown()) continue;
        bool enabled = !entry.enabled || Reactive::Untrack([&] { return entry.enabled(); });
        auto label = entry.label ? Utf8(Reactive::Untrack([&] { return entry.label(); })) : std::string();
        auto value = entry.actions.value ? Reactive::Untrack([&] { return entry.actions.value(); }) : std::nullopt;
        std::optional<std::string> reason;
        if (entry.window && entry.window->IsBlocked()) reason = "blocked_by_modal";
        else if (!enabled) reason = "disabled";
        rows.push_back(Value::Record({Value::Text(entry.target), Value::Text(entry.window ? entry.window->id : std::string()), Value::Text(entry.role),
            Value::Text(label), Value::Bool(enabled), optional(value), optional(reason)}));
    }
    return Value::List(std::move(rows));
}

inline void Run(uint64_t request, uint32_t index, Reader& reader) {
    auto ok = [&](Value const& result) { Complete(request, index, result); };
    auto presentation = [request, index](std::shared_ptr<Win> const& win, auto perform) {
        // A dialog window shows over its owner: it only activates and closes.
        if (win->owner) throw Fault{"target_unavailable", "`" + win->id + "` is a dialog over another window; it can activate and close"};
        perform(*win, [request, index](std::optional<Failure> const& failure) {
            if (!failure) Complete(request, index, Value::Unit());
            else Fail(request, failure->code, failure->message);
        });
    };
    switch (index) {
    case 0: ok(Inspect()); break;
    case 1: {
        auto entry = Find(reader.Text());
        Need(entry, entry.actions.activate, "activate")();
        ok(Value::Unit());
        break;
    }
    case 2: {
        auto entry = Find(reader.Text());
        auto text = reader.Text();
        Need(entry, entry.actions.edit, "edit")(text);
        ok(Value::Unit());
        break;
    }
    case 3: {
        auto entry = Find(reader.Text());
        Need(entry, entry.actions.submit, "submit")();
        ok(Value::Unit());
        break;
    }
    case 4: {
        auto entry = Find(reader.Text());
        bool on = reader.U8() != 0;
        Need(entry, entry.actions.setBool, "set_bool")(on);
        ok(Value::Unit());
        break;
    }
    case 5: {
        auto entry = Find(reader.Text());
        auto number = reader.F64();
        Need(entry, entry.actions.setNumber, "set_number")(number);
        ok(Value::Unit());
        break;
    }
    case 6: {
        auto entry = Find(reader.Text());
        auto option = reader.Text();
        if (!Need(entry, entry.actions.select, "select")(option)) throw Fault{"invalid_params", "`" + entry.target + "` has no option `" + option + "`"};
        ok(Value::Unit());
        break;
    }
    case 7: {
        auto entry = Find(reader.Text());
        if (!Need(entry, entry.actions.back, "back")()) throw Fault{"target_unavailable", "nothing to go back to"};
        ok(Value::Unit());
        break;
    }
    case 8: {
        auto kindId = reader.Text();
        std::string key;
        if (!reader.AtEnd() && reader.U8() != 0) key = reader.Text();
        ok(Value::Text(WindowManager::Open(kindId, key)));
        break;
    }
    case 9: {
        auto target = reader.Text();
        std::string key;
        bool hasKey = !reader.AtEnd() && reader.U8() != 0;
        if (hasKey) key = reader.Text();
        auto win = hasKey ? WindowManager::NamedOrKeyed(target, key) : WindowManager::Named(target);
        ok(WindowManager::RequestClose(win, true).ToValue());
        break;
    }
    case 10: {
        auto target = reader.Text();
        std::string key;
        bool hasKey = !reader.AtEnd() && reader.U8() != 0;
        if (hasKey) key = reader.Text();
        auto win = hasKey ? WindowManager::NamedOrKeyed(target, key) : WindowManager::Named(target);
        WindowManager::Show(*win);
        ok(Value::Unit());
        break;
    }
    case 11: {
        auto win = WindowManager::Named(reader.Text());
        auto confirmation = reader.Text();
        auto decision = reader.U32();
        if (decision > 2) throw Fault{"invalid_params", "unknown close decision"};
        WindowManager::ConfirmClose(win, confirmation, decision, [request, index](std::optional<CloseResult> const& result, std::optional<Failure> const& failure) {
            if (failure) Fail(request, failure->code, failure->message);
            else Complete(request, index, result->ToValue());
        });
        break;
    }
    case 12: throw Fault{"unknown_command", "window.list is answered by the runtime"};
    case 13: presentation(WindowManager::Named(reader.Text()), WindowManager::Minimize); break;
    case 14: presentation(WindowManager::Named(reader.Text()), WindowManager::Restore); break;
    case 15: presentation(WindowManager::Named(reader.Text()), WindowManager::Maximize); break;
    case 16: {
        auto win = WindowManager::Named(reader.Text());
        auto x = reader.F64();
        auto y = reader.F64();
        presentation(win, [x, y](Win& w, WindowManager::Complete done) { WindowManager::Move(w, x, y, std::move(done)); });
        break;
    }
    case 17: {
        auto win = WindowManager::Named(reader.Text());
        auto width = reader.F64();
        auto height = reader.F64();
        presentation(win, [width, height](Win& w, WindowManager::Complete done) { WindowManager::Resize(w, width, height, std::move(done)); });
        break;
    }
    case 18: ok(Value::Text(bern::Text::PeekLanguage())); break;
    case 19: {
        auto language = reader.Text();
        if (!bern::Text::SetLanguage(language)) {
            std::string supported;
            for (auto const& tag : bern::Text::Supported()) supported += (supported.empty() ? "" : ", ") + tag;
            throw Fault{"unsupported_language", "`" + language + "` is not supported; supported: " + supported};
        }
        ok(Value::Unit());
        break;
    }
    case 20: {
        auto entry = Find(reader.Text());
        Need(entry, entry.actions.focus, "focus")();
        ok(Value::Unit());
        break;
    }
    case 21: {
        auto entry = Find(reader.Text());
        auto url = reader.Text();
        auto give = Need(entry, entry.actions.setFile, "set_file");
        auto scheme = url.find(':');
        bool valid = scheme != std::string::npos && scheme > 0 && url.find_first_of(" \t\r\n") == std::string::npos;
        std::string lower = url.substr(0, scheme == std::string::npos ? 0 : scheme);
        for (auto& c : lower) c = static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
        if (!valid || (lower != "file" && lower != "http" && lower != "https")) throw Fault{"invalid_url", "`" + url + "` is not a file or http(s) URL"};
        if (!B::Accepts(url, entry.actions.files)) {
            throw Fault{"unsupported_file", "`" + entry.target + "` takes " + std::string(entry.actions.files ? entry.actions.files : "any") + ", not `" + url + "`"};
        }
        give(url);
        ok(Value::Unit());
        break;
    }
    case 25: {
        auto overlayId = reader.Text();
        if (!WindowManager::OverlayActive(overlayId)) {
            std::vector<std::shared_ptr<Win>> matched;
            for (auto const& win : WindowManager::all) {
                if (win->Def().overlay == overlayId) matched.push_back(win);
            }
            for (auto const& win : matched) {
                WindowManager::RequestClose(win, true);
            }
        }
        ok(Value::Unit());
        break;
    }
    case 26: {
        std::optional<std::string> targetId;
        if (reader.U8() != 0) targetId = reader.Text();
        if (reader.U8() != 0) (void)reader.Text();
        auto win = targetId ? WindowManager::Named(*targetId) : WindowManager::Default();
        WindowManager::ScreenshotAsync(
            *win,
            [request, index](Value const& result) { Complete(request, index, result); },
            [request](std::string const& code, std::string const& msg) { Fail(request, code, msg); });
        break;
    }
    default: throw Fault{"unknown_command", "unknown session command " + std::to_string(index)};
    }
}

/// Handle one session request from the session runtime.
inline void Handle(uint64_t request, Bytes const& bytes) {
    Reader reader(bytes);
    uint32_t index;
    try {
        index = reader.U32();
    } catch (DecodeError const& error) {
        Fail(request, "invalid_request", error.what());
        return;
    }
    try {
#if BERN_WINUI && BERN_FIRST_FRAME
        // A posted session request (including presentation or focus) can
        // overtake the low-priority dispatcher. The staged primary is the
        // first window. Keep it alive across any reentrant tree changes.
        if (!WindowManager::all.empty()) {
            auto primary = WindowManager::all.front();
            if (!primary->closed && !primary->hiddenReusable &&
                (primary->initialChromePending || primary->attachInitialPanes || primary->initialRedrawSuspended)) {
                WindowManager::InitialMount rollback{primary};
                WindowManager::FinishInitialChrome(primary.get());
                if (!primary->closed && !primary->shownOnce && primary->initialRedrawSuspended)
                    WindowManager::RevealMountedWindow(primary);
            }
        }
#endif
        Run(request, index, reader);
    } catch (Fault const& fault) {
        Fail(request, fault.code, fault.message);
    } catch (DecodeError const& error) {
        Fail(request, "invalid_request", error.what());
    } catch (winrt::hresult_error const& error) {
        Fail(request, "platform_error", Utf8(error.message()));
    }
}

}

// ---------------------------------------------------------------------------
// Development aids, off by default: `BERN_APPEARANCE=light|dark` overrides
// the system appearance, and `BERN_SNAPSHOT_DIR` makes the application render
// each window's content to `<dir>/<window>.png` after it opens and after
// every change, for checks without screen access.

namespace Snapshot {

inline bool queued = false;

inline winrt::fire_and_forget Save(xaml::UIElement element, std::wstring path, double dpi) {
    media::Imaging::RenderTargetBitmap bitmap;
    co_await bitmap.RenderAsync(element);
    if (bitmap.PixelWidth() == 0 || bitmap.PixelHeight() == 0) co_return;
    auto buffer = co_await bitmap.GetPixelsAsync();
    Bytes pixels(buffer.data(), buffer.data() + buffer.Length());
    bool dark = false;
    if (auto framework = element.try_as<xaml::FrameworkElement>()) dark = framework.ActualTheme() == xaml::ElementTheme::Dark;
    Dev::SavePng(std::move(pixels), bitmap.PixelWidth(), bitmap.PixelHeight(), dpi, std::move(path), dark);
}

/// The window as the screen shows it, frame and backdrop included.
inline void CaptureWindow(HWND hwnd, std::wstring path, double dpi) {
    RECT rect{};
    if (!GetWindowRect(hwnd, &rect)) return;
    int width = rect.right - rect.left, height = rect.bottom - rect.top;
    if (width <= 0 || height <= 0) return;
    HDC screen = GetDC(nullptr);
    HDC dc = CreateCompatibleDC(screen);
    BITMAPINFO info{};
    info.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    info.bmiHeader.biWidth = width;
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB;
    void* bits = nullptr;
    HBITMAP bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &bits, nullptr, 0);
    if (bitmap && bits) {
        auto previous = SelectObject(dc, bitmap);
        // PW_RENDERFULLCONTENT: composed content, XAML included.
        if (PrintWindow(hwnd, dc, 2)) {
            Bytes pixels(static_cast<uint8_t*>(bits), static_cast<uint8_t*>(bits) + static_cast<size_t>(width) * height * 4);
            Dev::SavePng(std::move(pixels), width, height, dpi, std::move(path), false, true);
        }
        SelectObject(dc, previous);
        DeleteObject(bitmap);
    }
    DeleteDC(dc);
    ReleaseDC(nullptr, screen);
}

/// `BERN_DUMP_TREE`: the element tree with each element's place in the
/// window and size, on standard error.
inline void DumpTree(xaml::DependencyObject const& node, int depth, xaml::UIElement const& root = nullptr) {
    if (depth > 80 || !node) return;
    std::string line(static_cast<size_t>(depth) * 2, ' ');
    line += Utf8(winrt::get_class_name(node));
    if (auto element = node.try_as<xaml::FrameworkElement>()) {
        winrt::Windows::Foundation::Point at{};
        try {
            if (root) at = element.TransformToVisual(root).TransformPoint({0, 0});
        } catch (winrt::hresult_error const&) {
        }
        char size[160];
        std::snprintf(size, sizeof size, " @%.0f,%.0f %.0fx%.0f%s", at.X, at.Y, element.ActualWidth(), element.ActualHeight(),
            element.Visibility() == xaml::Visibility::Visible ? "" : " hidden");
        line += size;
        if (auto tag = element.Tag()) line += " " + Utf8(winrt::unbox_value_or<winrt::hstring>(tag, L""));
        if (!std::isnan(element.Height())) line += " h=" + std::to_string(static_cast<int>(element.Height()));
        // Its own clip, and the slot layout gave it when that is smaller
        // than it asked for, which clips it too.
        if (auto clip = element.Clip()) {
            auto r = clip.Rect();
            char text[96];
            std::snprintf(text, sizeof text, " clip=%.1f,%.1f %.1fx%.1f", r.X, r.Y, r.Width, r.Height);
            line += text;
        }
        auto slot = controls::Primitives::LayoutInformation::GetLayoutSlot(element);
        auto wanted = element.DesiredSize();
        if (wanted.Width > slot.Width + 0.5f || wanted.Height > slot.Height + 0.5f) {
            char text[96];
            std::snprintf(text, sizeof text, " slot=%.1fx%.1f<%.1fx%.1f", slot.Width, slot.Height, wanted.Width, wanted.Height);
            line += text;
        }
        if (auto text = element.try_as<controls::TextBlock>()) {
            char font[64];
            std::snprintf(font, sizeof font, " %.1f/%d", text.FontSize(), static_cast<int>(text.FontWeight().Weight));
            line += " \"" + Utf8(text.Text()).substr(0, 24) + "\" " + Utf8(text.FontFamily().Source()) + font;
        }
    }
    bern::Report(line);
    auto count = media::VisualTreeHelper::GetChildrenCount(node);
    for (int32_t i = 0; i < count; ++i) DumpTree(media::VisualTreeHelper::GetChild(node, i), depth + 1, root ? root : node.try_as<xaml::UIElement>());
}

inline void CaptureAll() {
    auto directory = Dev::SnapshotDirectory();
    if (!directory) return;
    if (GetEnvironmentVariableW(L"BERN_DUMP_TREE", nullptr, 0) != 0)
        for (auto const& win : WindowManager::all)
            if (win->root) DumpTree(win->root, 0);
    CreateDirectoryW(directory->c_str(), nullptr);
    for (auto const& win : WindowManager::all) {
        if (!win->root) continue;
        std::wstring name(Wide(win->id));
        std::replace(name.begin(), name.end(), L'#', L'-');
        double dpi = win->Scale() * 96;
        try {
            CaptureWindow(win->hwnd, *directory + L"\\" + name + L"-window.png", dpi);
            Save(win->root, *directory + L"\\" + name + L".png", dpi);
            // Dialogs and menus live in popups above the content.
            int index = 0;
            if (auto root = win->root.XamlRoot())
                for (auto popup : media::VisualTreeHelper::GetOpenPopupsForXamlRoot(root))
                    if (auto child = popup.Child()) Save(child, *directory + L"\\" + name + L"-popup" + std::to_wstring(++index) + L".png", dpi);
        } catch (winrt::hresult_error const& error) {
            Report("snapshot of " + win->id + ": " + Utf8(error.message()));
        }
    }
}

/// `BERN_SNAPSHOT_BURST`: after a change, also the window as the screen
/// shows it every 40 ms for 800 ms, as `<window>-burst<n>.png`, to see
/// motion in development.
inline bool burst = false;
inline int burstRun = 0;

inline void Burst() {
    auto directory = Dev::SnapshotDirectory();
    if (!directory || GetEnvironmentVariableW(L"BERN_SNAPSHOT_BURST", nullptr, 0) == 0 || burst) return;
    burst = true;
    int run = ++burstRun;
    for (int frame = 0; frame < 20; ++frame) {
        Host::After(std::chrono::milliseconds(20 + frame * 40), [frame, run, directory] {
            if (frame == 19) burst = false;
            for (auto const& win : WindowManager::all) {
                if (!win->hwnd || win->owner) continue;
                std::wstring name(Wide(win->id));
                std::replace(name.begin(), name.end(), L'#', L'-');
                CaptureWindow(win->hwnd, *directory + L"\\" + name + L"-burst" + std::to_wstring(run) + L"-" + std::to_wstring(frame) + L".png", win->Scale() * 96);
            }
        });
    }
}

/// The last change, and the first one since the last snapshot.
inline std::chrono::steady_clock::time_point changed{}, waiting{};

/// Capture once the windows have stood still for 700 ms, and every 5 s
/// while they keep changing (a playing video's time): each capture renders
/// a whole window on the UI thread.
inline void Settle() {
    auto now = std::chrono::steady_clock::now();
    auto still = std::chrono::duration_cast<std::chrono::milliseconds>(now - changed);
    if (still < std::chrono::milliseconds(700) && now - waiting < std::chrono::seconds(5)) {
        Host::After(std::chrono::milliseconds(700) - still, Settle);
        return;
    }
    queued = false;
    CaptureAll();
}

inline void Schedule() {
    if (!Dev::SnapshotDirectory()) return;
    Burst();
    changed = std::chrono::steady_clock::now();
    if (queued) return;
    queued = true;
    waiting = changed;
    Host::After(std::chrono::milliseconds(700), Settle);
}

}

// ---------------------------------------------------------------------------
// The application

/// The declared brand color as the accent color resources, with the lighter
/// and darker steps the controls use in each theme.
inline void ApplyBrand(xaml::ResourceDictionary const& resources, std::array<uint8_t, 3> brand) {
    auto mix = [](uint8_t from, uint8_t to, double amount) { return static_cast<uint8_t>(std::lround(from + (to - from) * amount)); };
    auto toward = [&](uint8_t target, double amount) {
        return winrt::Windows::UI::Color{255, mix(brand[0], target, amount), mix(brand[1], target, amount), mix(brand[2], target, amount)};
    };
    resources.Insert(winrt::box_value(L"SystemAccentColor"), winrt::box_value(winrt::Windows::UI::Color{255, brand[0], brand[1], brand[2]}));
    for (int step = 1; step <= 3; ++step) {
        resources.Insert(winrt::box_value(L"SystemAccentColorLight" + std::to_wstring(step)), winrt::box_value(toward(255, 0.2 * step)));
        resources.Insert(winrt::box_value(L"SystemAccentColorDark" + std::to_wstring(step)), winrt::box_value(toward(0, 0.2 * step)));
    }
    uint32_t rgb = (uint32_t(brand[0]) << 16) | (uint32_t(brand[1]) << 8) | brand[2];
    auto highlight = B::SelectedTextHighlight(rgb);
    if (highlight.R != brand[0] || highlight.G != brand[1] || highlight.B != brand[2]) {
        auto applyHighlight = [&](wchar_t const* key) {
            for (wchar_t const* theme : {L"Light", L"Dark", L"Default"}) {
                std::vector<media::SolidColorBrush> brushes;
                B::FindThemeBrushes(resources, theme, key, brushes);
                if (!brushes.empty()) {
                    for (auto& brush : brushes) {
                        try {
                            brush.Color(highlight);
                            brush.Opacity(1.0);
                        } catch (winrt::hresult_error const&) {
                        }
                    }
                } else {
                    try {
                        auto themes = resources.ThemeDictionaries();
                        auto boxedTheme = winrt::box_value(theme);
                        xaml::ResourceDictionary inner{nullptr};
                        if (themes.HasKey(boxedTheme)) inner = themes.Lookup(boxedTheme).try_as<xaml::ResourceDictionary>();
                        if (!inner) {
                            inner = xaml::ResourceDictionary();
                            themes.Insert(boxedTheme, inner);
                        }
                        inner.Insert(winrt::box_value(key), media::SolidColorBrush(highlight));
                    } catch (winrt::hresult_error const&) {
                    }
                }
            }
        };
        applyHighlight(L"AccentFillColorSelectedTextBackgroundBrush");
        applyHighlight(L"TextControlSelectionHighlightColor");
        if (!kWinUI) applyHighlight(L"TextSelectionHighlightColorThemeBrush");
    }
}

/// The directory of the executable, for `resources`.
inline std::wstring ExecutableDirectory() {
    std::wstring path(MAX_PATH, L'\0');
    for (;;) {
        auto length = GetModuleFileNameW(nullptr, path.data(), static_cast<DWORD>(path.size()));
        if (length < path.size()) {
            path.resize(length);
            break;
        }
        path.resize(path.size() * 2);
    }
    return path.substr(0, path.find_last_of(L'\\'));
}

/// The `MenuBar`: native `controls::MenuBar` mounted above the window's
/// primary content, with `MenuBarItem`s, `MenuFlyoutItem`s,
/// `ToggleMenuFlyoutItem`s, `MenuFlyoutSubItem`s, separators, and
/// `KeyboardAccelerator` bindings.
namespace MenuBarArea {

inline std::pair<std::string, winrt::hstring> RoleBucket(char const* role) {
    std::string_view r = role ? role : "";
    if (r == "file") return {"file", bern::Text::Tr("bern.menu.file")};
    if (r == "edit") return {"edit", bern::Text::Tr("bern.menu.edit")};
    if (r == "view") return {"view", bern::Text::Tr("bern.menu.view")};
    if (r == "window") return {"window", bern::Text::Tr("bern.window.switcher")};
    if (r == "help" || r == "about") return {"help", bern::Text::Tr("bern.menu.help")};
    if (r == "app") return {"app", bern::Text::Tr(app->catalog.name)};
    return {std::string(r), Wide(std::string(r))};
}

struct Menu {
    winrt::Windows::Foundation::Collections::IVector<controls::MenuFlyoutItemBase> items{nullptr};
    Win* win = nullptr;
    bool divider = false;

    void Divider() { divider = true; }

    void Item(Ctx const& c, B::MenuItemDef const& def) {
        Separate();
        winrt::hstring label = def.label ? def.label(c) : winrt::hstring();
        bool enabled = def.enabled ? R::Truthy(def.enabled(c)) : true;
        std::optional<bool> checked;
        if (def.checked) checked = R::Truthy(def.checked(c));
        std::string shortcut;
        if (def.shortcut) shortcut = def.shortcut;
        else if (def.boundShortcut) shortcut = Utf8(def.boundShortcut(c));
        auto run = B::RunOf(c, def.pick, def.files, def.action, def.paste, def.save, def.suggestedName);
        auto wire = [&](auto const& entry) {
            entry.Language(Wide(bern::Text::PeekLanguage()));
            if (def.icon) entry.Icon(Icons::Icon(def.icon));
            entry.Text(label);
            entry.IsEnabled(enabled);
            if (!shortcut.empty()) entry.KeyboardAcceleratorTextOverride(B::ShortcutText(shortcut.c_str()));
        };
        if (checked.has_value()) {
            controls::ToggleMenuFlyoutItem entry;
            wire(entry);
            entry.IsChecked(*checked);
            if (run.activate) {
                entry.Click([activate = run.activate](auto&&, auto&&) { activate(); });
            }
            items.Append(entry);
        } else {
            controls::MenuFlyoutItem entry;
            wire(entry);
            if (run.activate) {
                entry.Click([activate = run.activate](auto&&, auto&&) { activate(); });
            }
            items.Append(entry);
        }
        if (!shortcut.empty() && win && enabled && run.activate) {
            if (auto chord = B::ChordOf(shortcut.c_str())) {
                B::EnsureShortcutPreview(win);
                win->menuBarShortcuts.push_back(std::make_shared<Win::WindowShortcut>(Win::WindowShortcut{
                    ++win->nextShortcutToken,
                    chord->first,
                    chord->second,
                    [activate = run.activate] {
                        activate();
                        return true;
                    },
                    false,
                }));
            }
        }
    }

    void Sub(winrt::hstring const& label, std::function<void(Menu&)> const& fill) {
        controls::MenuFlyoutSubItem sub;
        sub.Language(Wide(bern::Text::PeekLanguage()));
        sub.Text(label);
        Menu child{sub.Items(), win, false};
        fill(child);
        if (sub.Items().Size() == 0) return;
        Separate();
        items.Append(sub);
    }

private:
    void Separate() {
        if (divider && items.Size() > 0) items.Append(controls::MenuFlyoutSeparator());
        divider = false;
    }
};

struct Builder {
    controls::MenuBar bar{nullptr};
    Win* win = nullptr;
    std::map<std::string, controls::MenuBarItem> byRole;

    void CompactItem(controls::MenuBarItem const& item) const {
        if (win && win->unifiedMenuBar) {
            item.Height(kTitleBarButtonHeight - 2.0);
            item.Margin(xaml::Thickness{1, 1, 1, 1});
            item.VerticalAlignment(xaml::VerticalAlignment::Center);
        }
    }

    void Menu(char const* role, winrt::hstring const& label, std::function<void(MenuBarArea::Menu&)> const& fill) {
        auto lang = Wide(bern::Text::PeekLanguage());
        if (role) {
            auto [bucket, title] = RoleBucket(role);
            auto existing = byRole.find(bucket);
            if (existing != byRole.end()) {
                MenuBarArea::Menu menu{existing->second.Items(), win, true};
                fill(menu);
                return;
            }
            controls::MenuBarItem item;
            item.Language(lang);
            item.Title(title);
            CompactItem(item);
            MenuBarArea::Menu menu{item.Items(), win, false};
            fill(menu);
            if (item.Items().Size() == 0) return;
            bar.Items().Append(item);
            byRole.emplace(std::move(bucket), item);
            return;
        }
        controls::MenuBarItem item;
        item.Language(lang);
        item.Title(label);
        CompactItem(item);
        MenuBarArea::Menu menu{item.Items(), win, false};
        fill(menu);
        if (item.Items().Size() == 0) return;
        bar.Items().Append(item);
    }
};

inline void Mount(Win& win, controls::MenuBar const& bar) {
    if (!app->menuBar || !app->menuBar->build) return;
    bar.Language(Wide(bern::Text::PeekLanguage()));
    Win* raw = &win;
    Reactive::Run([raw, bar] {
        // Track language changes so role titles and menu labels update immediately.
        bar.Language(Wide(bern::Text::Language()));
        (void)bern::Text::Tr(app->catalog.name);
        raw->menuBarShortcuts.clear();
        bar.Items().Clear();
        Ctx c;
        c.comp = "menu_bar";
        c.win = raw;
        for (auto const& open : WindowManager::all) {
            if (open->Def().id == app->catalog.primary) {
                c.win = open.get();
                break;
            }
        }
        Builder builder{bar, raw};
        app->menuBar->build(c, builder);
#if BERN_WINUI
        if (raw->unifiedMenuBar && raw->titleBar) raw->titleBar.InvalidateArrange();
#else
        if (raw->unifiedMenuBar && raw->unifiedTitleBar) {
            raw->unifiedTitleBar.InvalidateArrange();
            WindowManager::QueueDragBarSync(raw);
        }
#endif
    });
}

} // namespace MenuBarArea

/// The `StatusItem` in the notification area of the taskbar: the
/// application icon with the label as its tooltip. A click opens the
/// primary window; the context menu is the system's menu with an item that
/// opens the primary window, the application's items, “Open at Login” with
/// `login_item`, and Quit. A hidden window takes the icon's messages.
namespace StatusArea {

constexpr UINT kCallback = WM_APP + 0x51;
constexpr UINT kIcon = 1;

/// An item chosen in the menu runs after the menu closed, in the context it
/// was added in (a `ForEach` row's, say).
struct Entry {
    Act act;
    Ctx ctx;
};

/// The menu while it is built. Dividers come between items only: never
/// first, last or twice in a row.
struct Menu {
    HMENU handle = nullptr;
    std::vector<Entry>* entries = nullptr;
    bool divider = false;

    void Item(Ctx const& c, winrt::hstring const& label, bool enabled, bool checked, Act act) {
        Separate();
        entries->push_back(Entry{std::move(act), c});
        UINT flags = MF_STRING | (enabled ? MF_ENABLED : MF_GRAYED) | (checked ? MF_CHECKED : MF_UNCHECKED);
        AppendMenuW(handle, flags, entries->size(), label.c_str());
    }
    void Divider() { divider = true; }
    void Sub(winrt::hstring const& label, std::function<void(Menu&)> const& fill) {
        Menu sub{CreatePopupMenu(), entries};
        fill(sub);
        if (GetMenuItemCount(sub.handle) == 0) {
            DestroyMenu(sub.handle);
            return;
        }
        Separate();
        AppendMenuW(handle, MF_POPUP, reinterpret_cast<UINT_PTR>(sub.handle), label.c_str());
    }

private:
    void Separate() {
        if (divider && GetMenuItemCount(handle) > 0) AppendMenuW(handle, MF_SEPARATOR, 0, nullptr);
        divider = false;
    }
};

inline UINT taskbarCreated = 0;
inline winrt::hstring tooltip;
inline ULONGLONG lastPanelDeactivateDismissMs = 0;

inline bool IsStatusPanelKind(std::string_view kind) {
    return app && app->statusItem && !app->statusItem->panel.empty() && app->statusItem->panel == kind;
}

inline void NotePanelDeactivateDismissed() {
    lastPanelDeactivateDismissMs = GetTickCount64();
}

/// What the menu reads: engine state, with the primary window for showing
/// failures while it is open.
inline Ctx Context() {
    Ctx c;
    c.comp = "status_item";
    for (auto const& win : WindowManager::all)
        if (win->Def().id == app->catalog.primary) c.win = win.get();
    return c;
}

inline NOTIFYICONDATAW Data(UINT flags) {
    NOTIFYICONDATAW data{};
    data.cbSize = sizeof data;
    data.hWnd = hwnd;
    data.uID = kIcon;
    data.uFlags = flags;
    return data;
}

inline std::wstring appIconFile;
inline HICON appIconHandle = nullptr;
inline HICON sourceIconHandle = nullptr;
inline bool cachedSourceInit = false;
inline std::optional<std::string> cachedSourceUrl;
inline bool cachedSourceTemplate = false;
inline bool cachedSourceDark = false;
inline int cachedSourceW = 0;
inline int cachedSourceH = 0;
inline Cell<int64_t> iconTick{0};

inline bool TaskbarIsDark() {
    DWORD light = 0, size = sizeof light;
    if (RegGetValueW(HKEY_CURRENT_USER, L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", L"SystemUsesLightTheme",
            RRF_RT_REG_DWORD, nullptr, &light, &size) != ERROR_SUCCESS) {
        return true;
    }
    return light == 0;
}

inline std::vector<uint8_t> ReadSourceBytes(std::string const& url) {
    if (auto path = Host::FilePath(url)) return B::FileBytes(*path);
    if (Host::Serves(url)) return Host::ServedBytes(url);
    return {};
}

/// Decode encoded picture bytes via WIC, scale to fit `(cx, cy)`, optionally
/// tint monochrome for the taskbar theme (preserving alpha), and build an
/// owned 32bpp `HICON`. Returns `nullptr` on failure.
inline HICON CreateSourceIcon(std::vector<uint8_t> const& bytes, int cx, int cy, bool isTemplate, bool isDark) {
    if (bytes.empty() || bytes.size() > (std::numeric_limits<UINT>::max)() || cx <= 0 || cy <= 0) return nullptr;
    auto wic = B::Draw::Imaging();
    if (!wic) return nullptr;
    winrt::com_ptr<IStream> stream;
    stream.attach(SHCreateMemStream(bytes.data(), static_cast<UINT>(bytes.size())));
    if (!stream) return nullptr;
    winrt::com_ptr<IWICBitmapDecoder> decoder;
    if (FAILED(wic->CreateDecoderFromStream(stream.get(), nullptr, WICDecodeMetadataCacheOnDemand, decoder.put()))) return nullptr;
    winrt::com_ptr<IWICBitmapFrameDecode> frame;
    if (FAILED(decoder->GetFrame(0, frame.put()))) return nullptr;
    UINT srcW = 0, srcH = 0;
    if (FAILED(frame->GetSize(&srcW, &srcH)) || srcW == 0 || srcH == 0) return nullptr;

    double fit = (std::min)(static_cast<double>(cx) / static_cast<double>(srcW), static_cast<double>(cy) / static_cast<double>(srcH));
    UINT dstW = (std::clamp)(static_cast<UINT>((std::max)(1L, std::lround(srcW * fit))), 1u, static_cast<UINT>(cx));
    UINT dstH = (std::clamp)(static_cast<UINT>((std::max)(1L, std::lround(srcH * fit))), 1u, static_cast<UINT>(cy));

    winrt::com_ptr<IWICBitmapScaler> scaler;
    if (FAILED(wic->CreateBitmapScaler(scaler.put()))
        || FAILED(scaler->Initialize(frame.get(), dstW, dstH, WICBitmapInterpolationModeFant))) {
        return nullptr;
    }
    winrt::com_ptr<IWICFormatConverter> converter;
    if (FAILED(wic->CreateFormatConverter(converter.put()))
        || FAILED(converter->Initialize(scaler.get(), GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, nullptr, 0, WICBitmapPaletteTypeCustom))) {
        return nullptr;
    }
    UINT srcStride = dstW * 4;
    std::vector<uint8_t> decoded(static_cast<size_t>(srcStride) * dstH);
    if (FAILED(converter->CopyPixels(nullptr, srcStride, static_cast<UINT>(decoded.size()), decoded.data()))) return nullptr;

    BITMAPV5HEADER header{};
    header.bV5Size = sizeof(BITMAPV5HEADER);
    header.bV5Width = cx;
    header.bV5Height = -cy; // top-down DIB
    header.bV5Planes = 1;
    header.bV5BitCount = 32;
    header.bV5Compression = BI_BITFIELDS;
    header.bV5RedMask = 0x00FF0000;
    header.bV5GreenMask = 0x0000FF00;
    header.bV5BlueMask = 0x000000FF;
    header.bV5AlphaMask = 0xFF000000;

    void* dibBits = nullptr;
    HDC screenDc = GetDC(nullptr);
    HBITMAP colorBmp = CreateDIBSection(screenDc, reinterpret_cast<BITMAPINFO*>(&header), DIB_RGB_COLORS, &dibBits, nullptr, 0);
    if (screenDc) ReleaseDC(nullptr, screenDc);
    if (!colorBmp || !dibBits) {
        if (colorBmp) DeleteObject(colorBmp);
        return nullptr;
    }

    size_t dstStride = static_cast<size_t>(cx) * 4;
    auto* dstPixels = static_cast<uint8_t*>(dibBits);
    std::memset(dstPixels, 0, dstStride * static_cast<size_t>(cy));

    int offX = (cx - static_cast<int>(dstW)) / 2;
    int offY = (cy - static_cast<int>(dstH)) / 2;
    uint8_t const tint = isDark ? 255 : 0;
    for (UINT y = 0; y < dstH; ++y) {
        uint8_t const* srcRow = decoded.data() + static_cast<size_t>(y) * srcStride;
        uint8_t* dstRow = dstPixels + static_cast<size_t>(offY + static_cast<int>(y)) * dstStride + static_cast<size_t>(offX) * 4;
        if (isTemplate) {
            for (UINT x = 0; x < dstW; ++x) {
                uint8_t alpha = srcRow[x * 4 + 3];
                if (alpha > 0) {
                    dstRow[x * 4 + 0] = tint;
                    dstRow[x * 4 + 1] = tint;
                    dstRow[x * 4 + 2] = tint;
                    dstRow[x * 4 + 3] = alpha;
                } else {
                    dstRow[x * 4 + 0] = 0;
                    dstRow[x * 4 + 1] = 0;
                    dstRow[x * 4 + 2] = 0;
                    dstRow[x * 4 + 3] = 0;
                }
            }
        } else {
            std::memcpy(dstRow, srcRow, srcStride);
        }
    }

    // 1bpp AND mask (WORD-aligned rows): 1 = transparent, 0 = opaque/alpha-blended.
    int maskStride = ((cx + 15) / 16) * 2;
    std::vector<uint8_t> maskBits(static_cast<size_t>(maskStride) * static_cast<size_t>(cy), 0xFF);
    for (int y = 0; y < cy; ++y) {
        uint8_t const* row = dstPixels + static_cast<size_t>(y) * dstStride;
        uint8_t* mRow = maskBits.data() + static_cast<size_t>(y) * static_cast<size_t>(maskStride);
        for (int x = 0; x < cx; ++x) {
            if (row[static_cast<size_t>(x) * 4 + 3] > 0) {
                mRow[x >> 3] &= static_cast<uint8_t>(~(0x80u >> (x & 7)));
            }
        }
    }
    HBITMAP maskBmp = CreateBitmap(cx, cy, 1, 1, maskBits.data());
    if (!maskBmp) {
        DeleteObject(colorBmp);
        return nullptr;
    }

    ICONINFO info{};
    info.fIcon = TRUE;
    info.hbmMask = maskBmp;
    info.hbmColor = colorBmp;
    HICON icon = CreateIconIndirect(&info);
    DeleteObject(maskBmp);
    DeleteObject(colorBmp);
    return icon;
}

/// The static fallback icon at the small icon size of the system's scale: the
/// application icon (following `WindowSet(icon:)`), or with `StatusItem(image:)`
/// its picture, black on a light taskbar (resource 2) and white on a dark one (3).
inline HICON StaticIcon() {
    UINT dpi = hwnd ? GetDpiForWindow(hwnd) : GetDpiForSystem();
    if (dpi == 0) dpi = 96;
    int side = GetSystemMetricsForDpi(SM_CXSMICON, dpi);
    if (app->statusItem->image) {
        int resource = TaskbarIsDark() ? 3 : 2;
        return static_cast<HICON>(LoadImageW(GetModuleHandleW(nullptr), MAKEINTRESOURCEW(resource), IMAGE_ICON, side, side, LR_SHARED));
    }
    if (!appIconFile.empty()) {
        std::wstring path = WindowManager::ExeSiblingPath(appIconFile);
        if (auto loaded = static_cast<HICON>(LoadImageW(nullptr, path.c_str(), IMAGE_ICON, side, side, LR_LOADFROMFILE))) {
            if (appIconHandle && appIconHandle != loaded) DestroyIcon(appIconHandle);
            appIconHandle = loaded;
            return loaded;
        }
    }
    if (appIconHandle) { DestroyIcon(appIconHandle); appIconHandle = nullptr; }
    int resource = 1;
    if (WindowManager::HasDarkAppIcon()) {
        resource = TaskbarIsDark() ? 4 : 1;
    }
    return static_cast<HICON>(LoadImageW(GetModuleHandleW(nullptr), MAKEINTRESOURCEW(resource), IMAGE_ICON, side, side, LR_SHARED));
}

/// The active icon for the notification area: dynamic `source` when loaded,
/// otherwise the static fallback (`image:` / `WindowSet(icon:)` / app icon).
inline HICON Icon() {
    if (sourceIconHandle) return sourceIconHandle;
    return StaticIcon();
}

/// Synchronize the dynamic `source` icon when `(url, template, taskbarTheme, size)`
/// changes; swaps the icon via `NIM_MODIFY` before destroying the previous dynamic handle.
inline void SyncSource(bool notify) {
    if (!app || !app->statusItem || !app->statusItem->source) return;
    auto const& def = *app->statusItem;
    auto c = Context();
    auto nextUrl = def.source(c);
    if (nextUrl && nextUrl->empty()) nextUrl.reset();
    bool nextTemplate = def.templated ? def.templated(c) : false;
    Reactive::Untrack([&] {
        bool nextDark = TaskbarIsDark();
        UINT dpi = hwnd ? GetDpiForWindow(hwnd) : GetDpiForSystem();
        if (dpi == 0) dpi = 96;
        int cx = GetSystemMetricsForDpi(SM_CXSMICON, dpi);
        int cy = GetSystemMetricsForDpi(SM_CYSMICON, dpi);
        if (cx <= 0) cx = 16;
        if (cy <= 0) cy = 16;

        bool themeAffectsIcon = nextUrl.has_value() && nextTemplate;
        if (cachedSourceInit
            && cachedSourceUrl == nextUrl
            && cachedSourceTemplate == nextTemplate
            && cachedSourceW == cx
            && cachedSourceH == cy
            && (!themeAffectsIcon || cachedSourceDark == nextDark)) {
            return 0;
        }
        cachedSourceInit = true;
        cachedSourceUrl = nextUrl;
        cachedSourceTemplate = nextTemplate;
        cachedSourceDark = nextDark;
        cachedSourceW = cx;
        cachedSourceH = cy;

        HICON nextIcon = nullptr;
        if (nextUrl) {
            auto bytes = ReadSourceBytes(*nextUrl);
            if (!bytes.empty()) {
                nextIcon = CreateSourceIcon(bytes, cx, cy, nextTemplate, nextDark);
            }
        }
        HICON previous = sourceIconHandle;
        sourceIconHandle = nextIcon;
        if (notify && hwnd && WindowManager::statusShown) {
            auto data = Data(NIF_ICON);
            data.hIcon = Icon();
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
        if (previous && previous != sourceIconHandle) {
            DestroyIcon(previous);
        }
        return 0;
    });
}

inline void SetAppIcon(std::wstring const& file) {
    if (appIconFile == file) return;
    appIconFile = file;
    if (!hwnd || !app || !app->statusItem || app->statusItem->image || sourceIconHandle || !WindowManager::statusShown) return;
    auto data = Data(NIF_ICON);
    data.hIcon = Icon();
    Shell_NotifyIconW(NIM_MODIFY, &data);
}

/// Add the icon; again after Explorer restarted.
inline void Add() {
    if (!WindowManager::statusShown) return;
    auto data = Data(NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP);
    data.uCallbackMessage = kCallback;
    data.hIcon = Icon();
    wcsncpy_s(data.szTip, tooltip.c_str(), _TRUNCATE);
    if (!Shell_NotifyIconW(NIM_ADD, &data)) return;
    data.uVersion = NOTIFYICON_VERSION_4;
    Shell_NotifyIconW(NIM_SETVERSION, &data);
}

/// “Open at Login”: the application's value under the user's `Run` key,
/// which Windows starts at logon. Task Manager's list of startup apps turns
/// it off under `StartupApproved` (an odd first byte) without removing it;
/// a value of another copy of the application counts as off.
namespace Login {

constexpr wchar_t kRun[] = L"Software\\Microsoft\\Windows\\CurrentVersion\\Run";
constexpr wchar_t kApproved[] = L"Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

inline std::wstring Name() { return std::wstring(Wide(app->catalog.bundleId)); }

inline std::wstring Command() {
    std::wstring path(MAX_PATH, L'\0');
    for (;;) {
        auto length = GetModuleFileNameW(nullptr, path.data(), static_cast<DWORD>(path.size()));
        if (length < path.size()) {
            path.resize(length);
            break;
        }
        path.resize(path.size() * 2);
    }
    return L"\"" + path + L"\" --at-login";
}

inline bool Enabled() {
    auto name = Name();
    DWORD size = 0;
    if (RegGetValueW(HKEY_CURRENT_USER, kRun, name.c_str(), RRF_RT_REG_SZ, nullptr, nullptr, &size) != ERROR_SUCCESS) return false;
    std::wstring value(size / sizeof(wchar_t), L'\0');
    if (RegGetValueW(HKEY_CURRENT_USER, kRun, name.c_str(), RRF_RT_REG_SZ, nullptr, value.data(), &size) != ERROR_SUCCESS) return false;
    value.resize(wcslen(value.c_str()));
    if (_wcsicmp(value.c_str(), Command().c_str()) != 0) return false;
    BYTE approved[64];
    size = sizeof approved;
    bool off = RegGetValueW(HKEY_CURRENT_USER, kApproved, name.c_str(), RRF_RT_REG_BINARY, nullptr, approved, &size) == ERROR_SUCCESS
        && size > 0 && (approved[0] & 1);
    return !off;
}

inline void Set(bool on) {
    auto name = Name();
    if (on) {
        auto command = Command();
        auto bytes = static_cast<DWORD>((command.size() + 1) * sizeof(wchar_t));
        if (RegSetKeyValueW(HKEY_CURRENT_USER, kRun, name.c_str(), REG_SZ, command.c_str(), bytes) != ERROR_SUCCESS)
            bern::Report("cannot add the application to the startup apps");
    } else {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, kRun, name.c_str());
    }
    RegDeleteKeyValueW(HKEY_CURRENT_USER, kApproved, name.c_str());
}

}

/// Bumped when “Open at Login” changes here, so a switch showing it reads
/// the `Run` key again.
inline Cell<int64_t> loginTick{0};

inline void SetLogin(bool on) {
    Login::Set(on);
    loginTick.Set(loginTick.Peek() + 1);
}

/// `Switch(login_item: true)`: the same setting as the status item's
/// “Open at Login”, as a switch's state and change.
inline Get LoginCurrent() {
    return [](Ctx const&) {
        loginTick.Get();
        return Value::Bool(Login::Enabled());
    };
}

inline std::function<void(Ctx const&, Value const&)> LoginChange() {
    return [](Ctx const&, Value const& on) { SetLogin(R::Truthy(on)); };
}

inline void Popup(int x, int y) {
    auto const& def = *app->statusItem;
    std::vector<Entry> entries;
    Menu menu{CreatePopupMenu(), &entries};
    auto c = Context();
    winrt::hstring title;
    for (auto const& window : app->windows)
        if (window.id == app->catalog.primary) title = bern::Text::Tr(window.title);
    Reactive::Untrack([&] {
        menu.Item(c, bern::Text::Fmt("bern.window.reopen", {{"title", bern::Text::Arg(title)}}), true, false,
            [](Ctx const&) { WindowManager::ReopenPrimary(); });
        menu.Divider();
        if (def.menu) def.menu(c, menu);
        menu.Divider();
        if (def.loginItem) {
            bool on = Login::Enabled();
            menu.Item(c, bern::Text::Tr("bern.app.open_at_login"), true, on, [on](Ctx const&) { SetLogin(!on); });
        }
        menu.Item(c, bern::Text::Tr("bern.app.quit"), true, false, [](Ctx const&) { WindowManager::RequestQuit(); });
        return 0;
    });
    // The menu closes when the pointer goes elsewhere only while its owner
    // is the foreground window.
    SetForegroundWindow(hwnd);
    UINT align = GetSystemMetrics(SM_MENUDROPALIGNMENT) ? TPM_RIGHTALIGN : TPM_LEFTALIGN;
    int chosen = TrackPopupMenuEx(menu.handle, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | align, x, y, hwnd, nullptr);
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu.handle);
    if (chosen > 0 && static_cast<size_t>(chosen) <= entries.size()) {
        auto const& entry = entries[chosen - 1];
        entry.act(entry.ctx);
    }
}

inline UINT MonitorDpi(HMONITOR mon, UINT fallback) {
    using GetDpiForMonitorFn = HRESULT(WINAPI*)(HMONITOR, int, UINT*, UINT*);
    static GetDpiForMonitorFn const fn = []() -> GetDpiForMonitorFn {
        if (auto mod = LoadLibraryExW(L"shcore.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32)) {
            return reinterpret_cast<GetDpiForMonitorFn>(GetProcAddress(mod, "GetDpiForMonitor"));
        }
        return nullptr;
    }();
    if (mon && fn) {
        UINT dx = 0, dy = 0;
        if (SUCCEEDED(fn(mon, 0 /* MDT_EFFECTIVE_DPI */, &dx, &dy)) && dx > 0) return dx;
    }
    return fallback > 0 ? fallback : 96;
}

/// Compute physical screen coordinates for a status-item panel anchored next
/// to `iconRect` along the taskbar edge, clamped inside `work` with an 8 DIP
/// margin.
inline POINT ComputePanelPosition(RECT const& iconRect, RECT const& work, RECT const& full, LONG winW, LONG winH, double scale) {
    LONG margin = (std::max)(1L, static_cast<LONG>(std::lround(8.0 * scale)));
    LONG minX = (work.right - work.left >= winW + 2 * margin) ? (work.left + margin) : work.left;
    LONG maxX = (work.right - work.left >= winW + 2 * margin)
        ? (work.right - margin - winW)
        : (std::max)(work.left, work.right - winW);
    LONG minY = (work.bottom - work.top >= winH + 2 * margin) ? (work.top + margin) : work.top;
    LONG maxY = (work.bottom - work.top >= winH + 2 * margin)
        ? (work.bottom - margin - winH)
        : (std::max)(work.top, work.bottom - winH);

    LONG iconCx = (iconRect.left + iconRect.right) / 2;
    LONG iconCy = (iconRect.top + iconRect.bottom) / 2;

    enum class Edge { Bottom, Top, Left, Right };
    Edge edge = Edge::Bottom;
    if (iconCy >= work.bottom) {
        edge = Edge::Bottom;
    } else if (iconCy <= work.top) {
        edge = Edge::Top;
    } else if (iconCx <= work.left) {
        edge = Edge::Left;
    } else if (iconCx >= work.right) {
        edge = Edge::Right;
    } else if (full.bottom - work.bottom > 0) {
        edge = Edge::Bottom;
    } else if (work.top - full.top > 0) {
        edge = Edge::Top;
    } else if (work.left - full.left > 0) {
        edge = Edge::Left;
    } else if (full.right - work.right > 0) {
        edge = Edge::Right;
    } else {
        LONG dBottom = (std::abs)(work.bottom - iconCy);
        LONG dTop = (std::abs)(iconCy - work.top);
        LONG dLeft = (std::abs)(iconCx - work.left);
        LONG dRight = (std::abs)(work.right - iconCx);
        LONG best = dBottom;
        edge = Edge::Bottom;
        if (dTop < best) { best = dTop; edge = Edge::Top; }
        if (dLeft < best) { best = dLeft; edge = Edge::Left; }
        if (dRight < best) { edge = Edge::Right; }
    }

    LONG x = 0, y = 0;
    switch (edge) {
    case Edge::Bottom:
        x = (std::clamp)(iconCx - winW / 2, minX, maxX);
        y = maxY;
        break;
    case Edge::Top:
        x = (std::clamp)(iconCx - winW / 2, minX, maxX);
        y = minY;
        break;
    case Edge::Left:
        x = minX;
        y = (std::clamp)(iconCy - winH / 2, minY, maxY);
        break;
    case Edge::Right:
        x = maxX;
        y = (std::clamp)(iconCy - winH / 2, minY, maxY);
        break;
    }
    return POINT{x, y};
}

/// Close the `StatusItem(panel:)` window if it is currently visible (for
/// example before opening the status item's context menu).
inline void DismissPanelIfVisible() {
    lastPanelDeactivateDismissMs = 0;
    if (!app || !app->statusItem || app->statusItem->panel.empty()) return;
    int kind = WindowManager::FindKind(app->statusItem->panel);
    if (kind < 0) return;
    if (auto existing = WindowManager::FindKeyed(kind, {});
        existing && !existing->closed && existing->hwnd && IsWindow(existing->hwnd)
        && IsWindowVisible(existing->hwnd) && !IsIconic(existing->hwnd)) {
        WindowManager::RequestCloseSafely(existing);
    }
}

/// Toggle the `StatusItem(panel:)` window: close/hide when visible, or open
/// and anchor it beside the notification icon on its monitor's work area.
inline void TogglePanel(std::string const& panelId) {
    int kind = WindowManager::FindKind(panelId);
    if (kind < 0) return;
    if (auto existing = WindowManager::FindKeyed(kind, {});
        existing && !existing->closed && existing->hwnd && IsWindow(existing->hwnd)
        && IsWindowVisible(existing->hwnd) && !IsIconic(existing->hwnd)) {
        lastPanelDeactivateDismissMs = 0;
        WindowManager::RequestCloseSafely(existing);
        return;
    }
    if (lastPanelDeactivateDismissMs != 0
        && (GetTickCount64() - lastPanelDeactivateDismissMs) < 350) {
        lastPanelDeactivateDismissMs = 0;
        return;
    }
    lastPanelDeactivateDismissMs = 0;

    RECT iconRect{};
    NOTIFYICONIDENTIFIER niid{};
    niid.cbSize = sizeof niid;
    niid.hWnd = hwnd;
    niid.uID = kIcon;
    if (FAILED(Shell_NotifyIconGetRect(&niid, &iconRect))
        || iconRect.right <= iconRect.left
        || iconRect.bottom <= iconRect.top) {
        POINT pt{};
        GetCursorPos(&pt);
        iconRect = RECT{pt.x, pt.y, pt.x + 1, pt.y + 1};
    }

    HMONITOR mon = MonitorFromRect(&iconRect, MONITOR_DEFAULTTONEAREST);
    MONITORINFO mi{sizeof(MONITORINFO)};
    RECT work{0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)};
    RECT full = work;
    if (mon && GetMonitorInfoW(mon, &mi)) {
        work = mi.rcWork;
        full = mi.rcMonitor;
    }

    SetForegroundWindow(hwnd);
    try {
        WindowManager::Open(panelId);
    } catch (Fault const& fault) {
        Report("cannot open `" + panelId + "`: " + fault.message);
        return;
    } catch (winrt::hresult_error const& error) {
        Report("cannot open `" + panelId + "`: " + Utf8(error.message()));
        return;
    }

    auto win = WindowManager::FindKeyed(kind, {});
    if (!win || win->closed || !win->hwnd || !IsWindow(win->hwnd)) return;

    UINT winDpi = GetDpiForWindow(win->hwnd);
    if (winDpi == 0) winDpi = GetDpiForSystem();
    if (winDpi == 0) winDpi = 96;
    UINT monDpi = MonitorDpi(mon, winDpi);
    double monScale = static_cast<double>(monDpi) / 96.0;

    auto const& def = win->Def();
    double dipW = def.width.value_or(def.utility ? 300 : (def.settings ? 640 : 960));
    double dipH = win->targetHeightDip > 0.5
        ? win->targetHeightDip
        : def.height.value_or(def.minHeight.value_or(def.utility ? 360 : (def.settings ? 560 : 680)));
    LONG winW = (std::max)(1L, static_cast<LONG>(std::lround(dipW * monScale)));
    LONG winH = (std::max)(1L, static_cast<LONG>(std::lround(dipH * monScale)));
    RECT wr{};
    if (GetWindowRect(win->hwnd, &wr) && wr.right > wr.left && wr.bottom > wr.top) {
        double ratio = static_cast<double>(monDpi) / static_cast<double>(winDpi);
        winW = (std::max)(1L, static_cast<LONG>(std::lround((wr.right - wr.left) * ratio)));
        winH = (std::max)(1L, static_cast<LONG>(std::lround((wr.bottom - wr.top) * ratio)));
    }

    POINT pos = ComputePanelPosition(iconRect, work, full, winW, winH, monScale);
    HWND zAfter = win->alwaysOnTopActive ? HWND_TOPMOST : HWND_TOP;
    UINT swpFlags = SWP_NOSIZE | SWP_SHOWWINDOW | (def.noActivate ? SWP_NOACTIVATE : 0u);
    SetWindowPos(win->hwnd, zAfter, pos.x, pos.y, 0, 0, swpFlags);

    RECT after{};
    if (GetWindowRect(win->hwnd, &after) && after.right > after.left && after.bottom > after.top) {
        LONG actualW = after.right - after.left;
        LONG actualH = after.bottom - after.top;
        if (actualW != winW || actualH != winH) {
            UINT actualDpi = GetDpiForWindow(win->hwnd);
            double actualScale = static_cast<double>(actualDpi > 0 ? actualDpi : monDpi) / 96.0;
            POINT adjusted = ComputePanelPosition(iconRect, work, full, actualW, actualH, actualScale);
            SetWindowPos(win->hwnd, zAfter, adjusted.x, adjusted.y, 0, 0, swpFlags);
        }
    }

    if (!def.noActivate) {
        SetForegroundWindow(win->hwnd);
#if BERN_WINUI
        if (win->window) win->window.Activate();
#else
        BringWindowToTop(win->hwnd);
        if (!WindowManager::IsBorderless(*win) && win->island && IsWindow(win->island)) SetFocus(win->island);
#endif
    }
#if !BERN_WINUI
    if (WindowManager::IsBorderless(*win)) WindowManager::PlaceBorderlessEdgeBars(*win);
    else WindowManager::PlaceDragBar(*win);
#else
    if (WindowManager::IsBorderless(*win)) WindowManager::SyncBorderlessResizeRegions(*win);
#endif
    WindowManager::RepositionAttached(*win, true);
}

inline LRESULT CALLBACK Proc(HWND window, UINT message, WPARAM wparam, LPARAM lparam) {
    if (message == kCallback) {
        switch (LOWORD(lparam)) {
        case NIN_SELECT:
        case NIN_KEYSELECT:
            if (app && app->statusItem && !app->statusItem->panel.empty()) {
                TogglePanel(app->statusItem->panel);
            } else {
                SetForegroundWindow(window);
                WindowManager::ReopenPrimary();
            }
            break;
        case WM_CONTEXTMENU:
            DismissPanelIfVisible();
            Popup(static_cast<short>(LOWORD(wparam)), static_cast<short>(HIWORD(wparam)));
            break;
        }
        return 0;
    }
    if (taskbarCreated && message == taskbarCreated) {
        Add();
        return 0;
    }
    // The taskbar turned light or dark: re-tint dynamic template `source` or
    // reload the static icon for the other taskbar theme.
    if (message == WM_SETTINGCHANGE
        && app && app->statusItem
        && lparam
        && wcscmp(reinterpret_cast<wchar_t const*>(lparam), L"ImmersiveColorSet") == 0) {
        if (app->statusItem->source) {
            iconTick.Set(iconTick.Peek() + 1);
        }
        if (!sourceIconHandle && WindowManager::statusShown
            && (app->statusItem->image || (appIconFile.empty() && WindowManager::HasDarkAppIcon()))) {
            auto data = Data(NIF_ICON);
            data.hIcon = StaticIcon();
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }
    if (message == WM_DPICHANGED && app && app->statusItem) {
        if (app->statusItem->source) {
            iconTick.Set(iconTick.Peek() + 1);
        }
        if (!sourceIconHandle && WindowManager::statusShown) {
            auto data = Data(NIF_ICON);
            data.hIcon = StaticIcon();
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }
    return DefWindowProcW(window, message, wparam, lparam);
}

/// Menus in the system's dark mode while apps are dark: Windows offers it
/// to its own programs through two unnamed functions of uxtheme.dll, which
/// other programs call as well; without them the menu stays light.
inline void FollowDarkMode() {
    auto theme = LoadLibraryExW(L"uxtheme.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!theme) return;
    using SetPreferredAppMode = int(WINAPI*)(int);
    using FlushMenuThemes = void(WINAPI*)();
    if (auto set = reinterpret_cast<SetPreferredAppMode>(GetProcAddress(theme, MAKEINTRESOURCEA(135)))) set(1);
    if (auto flush = reinterpret_cast<FlushMenuThemes>(GetProcAddress(theme, MAKEINTRESOURCEA(136)))) flush();
}

inline void Show() {
    if (!app->statusItem || hwnd) return;
    auto instance = GetModuleHandleW(nullptr);
    WNDCLASSW type{};
    type.lpfnWndProc = Proc;
    type.hInstance = instance;
    type.lpszClassName = L"BernStatusArea";
    RegisterClassW(&type);
    hwnd = CreateWindowExW(0, type.lpszClassName, L"", WS_POPUP, 0, 0, 0, 0, nullptr, nullptr, instance, nullptr);
    if (!hwnd) {
        bern::Report("cannot create the window of the status item");
        return;
    }
    taskbarCreated = RegisterWindowMessageW(L"TaskbarCreated");
    FollowDarkMode();
    auto label = app->statusItem->label;
    auto title = app->statusItem->title;
    // The tooltip follows the label (and optional `title`): state it reads, the language.
    Reactive::Run([label, title] {
        auto c = Context();
        auto base = label ? label(c) : winrt::hstring();
        if (title) {
            auto extra = title(c);
            if (!extra.empty()) {
                if (base.empty()) base = extra;
                else base = winrt::hstring(std::wstring(base) + L" \u00B7 " + std::wstring(extra));
            }
        }
        tooltip = base;
        if (!hwnd || !WindowManager::statusShown) return;
        auto data = Data(NIF_TIP | NIF_SHOWTIP);
        wcsncpy_s(data.szTip, tooltip.c_str(), _TRUNCATE);
        if (!Shell_NotifyIconW(NIM_MODIFY, &data)) Add();
    });
    // The dynamic `source` icon follows its URL, `template` flag, and taskbar theme.
    if (app->statusItem->source) {
        Reactive::Run([] {
            iconTick.Get();
            SyncSource(WindowManager::statusShown);
        });
    }
    // The icon follows `shown`.
    Reactive::Run([] {
        auto shown = app->statusItem->shown;
        bool now = !shown || shown(Context());
        if (now == WindowManager::statusShown) return;
        WindowManager::statusShown = now;
        if (now) {
            Add();
        } else {
            auto data = Data(0);
            Shell_NotifyIconW(NIM_DELETE, &data);
        }
    });
}

inline void Remove() {
    if (hwnd) {
        auto data = Data(0);
        Shell_NotifyIconW(NIM_DELETE, &data);
        DestroyWindow(hwnd);
        hwnd = nullptr;
    }
    if (sourceIconHandle) {
        DestroyIcon(sourceIconHandle);
        sourceIconHandle = nullptr;
    }
    if (appIconHandle) {
        DestroyIcon(appIconHandle);
        appIconHandle = nullptr;
    }
    cachedSourceInit = false;
    cachedSourceUrl.reset();
    cachedSourceTemplate = false;
    cachedSourceDark = false;
    cachedSourceW = 0;
    cachedSourceH = 0;
    lastPanelDeactivateDismissMs = 0;
}

}

inline std::string ResourcesDirectory() {
    auto directory = ExecutableDirectory() + L"\\resources";
    auto attributes = GetFileAttributesW(directory.c_str());
    bool exists = attributes != INVALID_FILE_ATTRIBUTES && (attributes & FILE_ATTRIBUTE_DIRECTORY);
    return exists ? Utf8(winrt::hstring(directory)) : std::string();
}

/// Install resources, start the engine and open the initial windows. False
/// when the engine could not start; the user has been told why.
inline bool Launch(xaml::ResourceDictionary const& resources) {
#if BERN_WINUI
    // WinUI ends the application with its last window on its own; with a
    // status item it ends when the item's menu says so.
    if (app->statusItem) xaml::Application::Current().DispatcherShutdownMode(xaml::DispatcherShutdownMode::OnExplicitShutdown);
#endif
    if (app->catalog.brandSeed) ApplyBrand(resources, *app->catalog.brandSeed);
    Styles::Install(resources);
#if BERN_WINUI && BERN_PARALLEL_ENGINE
    if (!Host::InitialEngine::Pending())
#endif
    {
        bern::Text::Install(app->catalog);
    }
    Host::onSessionRequest = [](uint64_t request, Bytes bytes) { Session::Handle(request, bytes); };
    Host::onChange = [] { Snapshot::Schedule(); };
    Host::onActivate = [] { WindowManager::ReopenPrimary(); };
#if BERN_WINUI && BERN_PARALLEL_ENGINE
    if (Host::InitialEngine::Pending()) {
        try { WindowManager::preparedPrimary = xaml::Window(); }
        catch (winrt::hresult_error const&) {} // Open retains its normal creation path.
    }
#endif
    if (auto problem = Host::Start(app->catalog, ResourcesDirectory())) {
        auto title = bern::Text::Tr("bern.startup.failed");
        MessageBoxW(nullptr, Wide(*problem).c_str(), title.c_str(), MB_OK | MB_ICONERROR);
        return false;
    }
    Media::AttachExecutor();
    if (!app->catalog.opens.empty()) B::OpenFilesInEngine();
    // `BERN_FRAME_RATE`: XAML's frame rate counters over every window.
    if (GetEnvironmentVariableW(L"BERN_FRAME_RATE", nullptr, 0) != 0) xaml::Application::Current().DebugSettings().EnableFrameRateCounter(true);
    WindowManager::OpenInitial();
    StatusArea::Show();
#if !BERN_WINUI
    if (WindowManager::all.empty() && WindowManager::statusShown) {
        WindowManager::HideOrphanIslandsWindows();
    }
#endif
    return true;
}

inline void Finish() {
    StatusArea::Remove();
    Media::DetachExecutor();
    Host::Stop();
}

#if BERN_WINUI

/// The runtime's resource index, when WinUI has to be told where it is.
inline std::wstring resourceIndex;

struct BernApplication : xaml::ApplicationT<BernApplication, xaml::Markup::IXamlMetadataProvider> {
    xaml::XamlTypeInfo::XamlControlsXamlMetaDataProvider provider;

    BernApplication() {
        // The copy of the runtime Windows ships with does not lead WinUI to
        // its own resources (the control styles among them); point at them.
        if (!resourceIndex.empty()) {
            ResourceManagerRequested([](auto&&, xaml::ResourceManagerRequestedEventArgs const& args) {
                args.CustomResourceManager(winrt::Microsoft::Windows::ApplicationModel::Resources::ResourceManager(resourceIndex));
            });
        }
        auto appearance = Dev::Appearance();
        if (appearance == "dark") RequestedTheme(xaml::ApplicationTheme::Dark);
        else if (appearance == "light") RequestedTheme(xaml::ApplicationTheme::Light);
        // WinUI ends the process on an unhandled error; say what it was.
        UnhandledException([](auto&&, xaml::UnhandledExceptionEventArgs const& args) {
            char code[16];
            std::snprintf(code, sizeof code, "0x%08lx", static_cast<unsigned long>(args.Exception().value));
            bern::Report("unhandled WinUI error " + std::string(code) + ": " + winrt::to_string(args.Message()));
        });
    }

    void OnLaunched(xaml::LaunchActivatedEventArgs const&) {
        try {
            Resources().MergedDictionaries().Append(controls::XamlControlsResources());
        } catch (winrt::hresult_error const& error) {
            bern::Report("cannot load the WinUI control styles: " + winrt::to_string(error.message()));
            throw;
        }
#if BERN_PARALLEL_ENGINE
        struct ReleaseOnExit {
            ~ReleaseOnExit() { WindowManager::ReleasePreparedPrimary(); }
        } release;
#endif
        bool launched = Launch(Resources());
#if BERN_PARALLEL_ENGINE
        WindowManager::ReleasePreparedPrimary();
        if (launched && Host::InitialEngine::Pending() && WindowManager::CanReceiveStartup())
            Host::InitialEngine::Ready();
#endif
        if (!launched) Exit();
    }

    xaml::Markup::IXamlType GetXamlType(winrt::Windows::UI::Xaml::Interop::TypeName const& type) { return provider.GetXamlType(type); }
    xaml::Markup::IXamlType GetXamlType(winrt::hstring const& fullName) { return provider.GetXamlType(fullName); }
    winrt::com_array<xaml::Markup::XmlnsDefinition> GetXmlnsDefinitions() { return provider.GetXmlnsDefinitions(); }
};

/// Run the application on WinUI 3. Returns when the last window closed.
/// `resources`: the runtime's resource index, when WinUI has to be told.
inline int Run(AppDef const& definition, std::wstring const& resources) {
    app = &definition;
    resourceIndex = resources;
#if BERN_PARALLEL_ENGINE
    std::optional<Host::InitialEngine> boot;
    if (WindowManager::all.empty() && std::any_of(app->windows.begin(), app->windows.end(),
            [](WindowDef const& def) { return WindowManager::CanStagePrimary(def); })) {
        // ui_language() is read during construction, including on the MTA.
        bern::Text::Install(app->catalog);
        boot.emplace(app->catalog, ResourcesDirectory());
    }
#endif
    xaml::Application::Start([](auto&&) { winrt::make<BernApplication>(); });
    Finish();
    return 0;
}

#else

/// Run the application on the system XAML. Returns when the last window
/// closed.
inline int Run(AppDef const& definition) {
    app = &definition;
    auto manager = xaml::Hosting::WindowsXamlManager::InitializeForCurrentThread();
    WindowManager::Win10Backdrop::EnsureIslandAnchor();
    if (Launch(xaml::Application::Current().Resources())) {
        MSG message{};
        while (GetMessageW(&message, nullptr, 0, 0)) {
            BOOL handled = FALSE;
            // Keyboard navigation and accelerators of the island the message
            // is for.
            if (auto win = WindowManager::OfHwnd(GetAncestor(message.hwnd, GA_ROOT)); win && win->source)
                if (auto native = win->source.try_as<IDesktopWindowXamlSourceNative2>()) native->PreTranslateMessage(&message, &handled);
            if (!handled) {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    Finish();
    WindowManager::Win10Backdrop::ReleaseIslandAnchor();
    manager.Close();
    return 0;
}

#endif
