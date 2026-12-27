// Bern runtime for Windows, XAML part 2 of 7: motion, theme colors and
// style overrides. Springs step once per frame on the UI thread, as on the
// other targets, so a new target continues from the current value and
// velocity; an element's transform is the sum of the moves and the product
// of the scales and opacities of independent layers (a style's state, an
// appearing transition, a shared element, reflow, a nudge), written to the
// element's Translation, Scale and Opacity. Effects that follow scrolling
// run as Composition expression animations. Generated build input; do not
// edit.

#if BERN_WINUI
namespace composition = winrt::Microsoft::UI::Composition;
namespace dispatching = winrt::Microsoft::UI::Dispatching;
using PointerKind = winrt::Microsoft::UI::Input::PointerDeviceType;
#else
namespace composition = winrt::Windows::UI::Composition;
namespace dispatching = winrt::Windows::System;
using PointerKind = winrt::Windows::Devices::Input::PointerDeviceType;
#endif
using float3 = winrt::Windows::Foundation::Numerics::float3;
using float2 = winrt::Windows::Foundation::Numerics::float2;

namespace B {

// ---------------------------------------------------------------------------
// Springs

/// Elements holding `reduce_motion: true` while shown, by token: the whole
/// application then runs with reduced motion.
inline std::map<int64_t, bool> reduceHolders;
inline int64_t nextReduceHolder = 1;

inline std::atomic<uint64_t> reducedMotionGen{1};

inline void InvalidateReducedMotion() {
    reducedMotionGen.fetch_add(1, std::memory_order_release);
}

/// Whether motion is reduced: the system asks for less motion, or the
/// application does (`reduce_motion`). Springs then settle at once and
/// transitions become a short fade. System animations state is cached and
/// invalidated on `WM_SETTINGCHANGE` (with a 5-second fallback refresh).
inline bool Reduced() {
    if (!reduceHolders.empty()) {
        for (auto const& [token, on] : reduceHolders)
            if (on) return true;
    }
    static uint64_t cachedGen = 0;
    static std::chrono::steady_clock::time_point lastChecked{};
    static bool cachedReduced = false;
    uint64_t gen = reducedMotionGen.load(std::memory_order_acquire);
    auto now = std::chrono::steady_clock::now();
    if (cachedGen == gen && (now - lastChecked) < std::chrono::seconds(5)) return cachedReduced;
    static winrt::Windows::UI::ViewManagement::UISettings settings;
    try {
        cachedReduced = !settings.AnimationsEnabled();
    } catch (...) {
        cachedReduced = false;
    }
    cachedGen = gen;
    lastChecked = now;
    return cachedReduced;
}

struct Spring;

/// Springs being driven, stepped together once per rendered frame.
namespace Frames {
inline std::vector<std::shared_ptr<Spring>> running;
inline std::optional<std::chrono::steady_clock::time_point> last;
inline bool subscribed = false;
inline winrt::event_token token;
inline void Start(std::shared_ptr<Spring> const& spring);
inline void Stop(Spring const* spring);
/// True while the frame's springs step: what they move is written once
/// after all have stepped, not once per spring.
inline bool stepping = false;
inline std::vector<std::function<void()>> pending;
/// Run `write` after this frame's springs have stepped, or now outside a
/// frame.
inline void AfterStep(std::function<void()> write) {
    if (stepping) pending.push_back(std::move(write));
    else write();
}

/// `BERN_FRAME_LOG`: how each run of springs went, on stderr — how long
/// the first frame took to come, the frames' spacing, the slow ones and
/// the time the springs themselves took.
inline bool Logging() {
    static bool const on = [] {
        char* value = nullptr;
        size_t size = 0;
        bool set = _dupenv_s(&value, &size, "BERN_FRAME_LOG") == 0 && value && *value;
        std::free(value);
        return set;
    }();
    return on;
}
struct Run {
    std::chrono::steady_clock::time_point started, previous;
    int64_t frames = 0;
    int slow = 0;
    double first = 0, total = 0, worst = 0, stepping = 0;
    size_t most = 0;
    /// The UI thread's own CPU cycles in the run, and in its busiest
    /// frame, in millions: what the window did, whatever else ran.
    double cycles = 0, busiest = 0;
};
inline Run run;
inline double Since(std::chrono::steady_clock::time_point at) {
    return std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - at).count();
}
inline std::chrono::steady_clock::time_point const origin = std::chrono::steady_clock::now();
/// The UI thread's CPU cycles so far, in millions.
inline double Cycles() {
    ULONG64 cycles = 0;
    QueryThreadCycleTime(GetCurrentThread(), &cycles);
    return static_cast<double>(cycles) / 1e6;
}
/// While logging, every frame is watched: a frame that comes more than 50
/// ms after the one before says how long the window stood still, such as
/// while a page was built.
inline void Watch() {
    static bool watching = false;
    if (watching || !Logging()) return;
    watching = true;
    static auto previous = std::chrono::steady_clock::now();
    static double spent = Cycles();
    media::CompositionTarget::Rendering([](auto&&, auto&&) {
        double gap = Since(previous);
        previous = std::chrono::steady_clock::now();
        double now = Cycles(), used = now - spent;
        spent = now;
        if (subscribed) {
            run.cycles += used;
            run.busiest = (std::max)(run.busiest, used);
        }
        static int64_t parsed = 0;
        static double parsing = 0, working = 0;
        double worked = Host::working - working;
        working = Host::working;
        if (gap <= 50) {
            parsed = Styles::parsed;
            parsing = Styles::parsing;
            return;
        }
        // What is not posted work is the framework's: layout, text and the
        // frame itself.
        char line[288];
        std::snprintf(line, sizeof line, "stall: %.0f ms, until %.2f s, UI thread %.0f Mcycles; %.0f ms posted work, %lld dictionaries parsed in %.0f ms meanwhile", gap,
            Since(origin) / 1000, used, worked, static_cast<long long>(Styles::parsed - parsed), Styles::parsing - parsing);
        parsed = Styles::parsed;
        parsing = Styles::parsing;
        Report(line);
    });
}
}

/// A value that moves to its target as a spring of period `T` and damping
/// ratio `ζ` (mass 1): stiffness (2π / T)², damping 4πζ / T.
struct Spring : std::enable_shared_from_this<Spring> {
    double value = 0, target = 0, velocity = 0;
    double stiffness = 0, damping = 0, epsilon = 1e-4;
    /// Seconds of frames to wait before moving, for staggered starts.
    double wait = 0;
    std::function<void(double)> apply;
    std::function<void()> done;

    static std::shared_ptr<Spring> Make(double initial, std::function<void(double)> apply) {
        auto spring = std::make_shared<Spring>();
        spring->value = spring->target = initial;
        spring->apply = std::move(apply);
        return spring;
    }

    /// Jump to `next`, ending any motion.
    void Set(double next) {
        Frames::Stop(this);
        value = target = next;
        velocity = 0;
        wait = 0;
        if (apply) apply(value);
        auto finished = std::move(done);
        done = nullptr;
        if (finished) finished();
    }

    void To(double next, Motion const* motion, std::function<void()> finished = nullptr, double delay = 0) {
        auto previous = std::move(done);
        done = nullptr;
        if (previous) previous();
        wait = delay;
        if (!motion || Reduced()) {
            target = next;
            Set(next);
            if (finished) finished();
            return;
        }
        double period = (std::max)(0.01, motion->period);
        stiffness = std::pow(2 * 3.14159265358979 / period, 2);
        damping = 4 * 3.14159265358979 * motion->damping / period;
        target = next;
        done = std::move(finished);
        epsilon = (std::max)(1e-4, std::abs(next - value) * 1e-4);
        if (std::abs(next - value) < epsilon && std::abs(velocity) < epsilon && wait <= 0) {
            Set(next);
            return;
        }
        Frames::Start(shared_from_this());
    }

    /// Give the spring a push, as a nudge does.
    void Kick(double push, Motion const* motion) {
        velocity += push;
        auto finished = std::move(done);
        done = nullptr;
        To(target, motion, std::move(finished));
    }

    /// Advance by `elapsed` seconds; false once it has settled.
    bool Step(double elapsed) {
        if (wait > 0) {
            wait -= elapsed;
            return true;
        }
        double left = elapsed;
        while (left > 0) {
            double h = (std::min)(left, 1.0 / 480);
            double force = -stiffness * (value - target) - damping * velocity;
            velocity += force * h;
            value += velocity * h;
            left -= h;
        }
        if (std::abs(value - target) < epsilon && std::abs(velocity) < epsilon * 10) return false;
        if (apply) apply(value);
        return true;
    }
};

inline void Frames::Stop(Spring const* spring) {
    std::erase_if(running, [spring](auto const& one) { return one.get() == spring; });
}

inline void Frames::Start(std::shared_ptr<Spring> const& spring) {
    for (auto const& one : running)
        if (one == spring) return;
    running.push_back(spring);
    if (subscribed) return;
    subscribed = true;
    bern::CompositorClock::Acquire();
    last.reset();
    if (Logging()) {
        Watch();
        run = Run{std::chrono::steady_clock::now(), std::chrono::steady_clock::now()};
    }
    token = media::CompositionTarget::Rendering([](auto&&, IInspectable const&) {
        auto began = std::chrono::steady_clock::now();
        double fallback = bern::CompositorClock::RefreshPeriod();
        double elapsed = last ? (std::min)(0.064, std::chrono::duration<double>(began - *last).count()) : fallback;
        if (elapsed <= 0) elapsed = fallback;
        last = began;
        bool logging = Logging();
        if (logging) {
            double gap = Since(run.previous);
            if (run.frames == 0) run.first = gap;
            else {
                run.total += gap;
                run.worst = (std::max)(run.worst, gap);
                if (gap > 25) ++run.slow;
            }
            run.previous = began;
            ++run.frames;
            run.most = (std::max)(run.most, running.size());
        }
        auto current = running;
        stepping = true;
        for (auto const& spring : current) {
            // Settled springs land on their target and say they are done.
            if (!spring->Step(elapsed)) spring->Set(spring->target);
        }
        stepping = false;
        // Then each thing they move is written once.
        auto writes = std::move(pending);
        pending.clear();
        for (auto const& write : writes) write();
        if (logging) run.stepping += Since(began);
        if (running.empty() && subscribed) {
            subscribed = false;
            media::CompositionTarget::Rendering(token);
            bern::CompositorClock::Release();
            if (logging) {
                char line[384];
                std::snprintf(line, sizeof line,
                    "frames: %lld in %.0f ms until %.2f s, first after %.0f ms, spacing %.1f ms on average, worst %.0f ms, %d over 25 ms; %zu springs at most, %.1f ms stepping them; UI thread %.0f Mcycles, %.1f in the busiest frame",
                    static_cast<long long>(run.frames), Since(run.started), Since(origin) / 1000, run.first, run.frames > 1 ? run.total / (run.frames - 1) : 0.0,
                    run.worst, run.slow, run.most, run.stepping, run.cycles, run.busiest);
                Report(line);
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Layers of an element's transform

/// One layer: a move, a scale and an opacity, each its own spring. With a
/// `pivot` (fractions of the element's size) its scale holds that point
/// still, as a transition growing from an edge does.
struct Layer {
    std::shared_ptr<Spring> x, y, sx, sy, opacity;
    std::optional<float2> pivot;
};

/// The layers of one element, combined into its Translation, Scale (about
/// its center) and Opacity.
struct LayerStack : winrt::implements<LayerStack, IInspectable> {
    winrt::weak_ref<xaml::UIElement> node;
    std::vector<std::pair<std::string, std::shared_ptr<Layer>>> layers;
    double baseOpacity = 1;
    /// Whether the element's own Composition visual moves, for controls
    /// that already use it themselves and so refuse Translation and Scale.
    bool handoff = false;
    /// Whether this layer stack has written a non-identity transform yet; pure
    /// opacity animations leave CenterPoint/Translation/Scale untouched so
    /// Composition visual users on the same element do not hit E_ACCESSDENIED.
    bool transformed = false;
    /// For a navigation view item: its scale holds the line of its
    /// selection pill still, so the pill keeps to the track it slides along
    /// from item to item while a row grows or shrinks.
    bool alongPill = false;
    winrt::weak_ref<xaml::UIElement> pillTrack;
    /// While true the element shows no move or scale, whatever its layers
    /// say: see `Rest`.
    bool resting = false;

    /// Whether a write waits for the end of the frame's stepping.
    bool queued = false;
    /// What was written last, so an unchanged value is not set again. Code
    /// that sets the element's (or its visual's) transform or opacity
    /// itself, outside `Write`, resets it, or the next write may be skipped.
    std::optional<std::array<float, 8>> written;

    /// Write once the frame's springs have all stepped: a layer's five
    /// springs, and every layer, move the element in one write.
    void Touch() {
        if (queued) return;
        queued = true;
        Frames::AfterStep([weak = get_weak()] {
            if (auto self = weak.get()) {
                self->queued = false;
                self->Write();
            }
        });
    }

    std::shared_ptr<Layer> Get(std::string const& name) {
        for (auto const& [existing, layer] : layers)
            if (existing == name) return layer;
        auto layer = std::make_shared<Layer>();
        auto write = [weak = get_weak()] {
            if (auto self = weak.get()) self->Touch();
        };
        layer->x = Spring::Make(0, [write](double) { write(); });
        layer->y = Spring::Make(0, [write](double) { write(); });
        layer->sx = Spring::Make(1, [write](double) { write(); });
        layer->sy = Spring::Make(1, [write](double) { write(); });
        layer->opacity = Spring::Make(1, [write](double) { write(); });
        layers.emplace_back(name, layer);
        return layer;
    }

    void Write() {
        auto element = node.get();
        if (!element) return;
        double x = 0, y = 0, sx = 1, sy = 1, opacity = baseOpacity;
        // Scale about the middle of what the element shows: a text stretched
        // across a column shows only as wide as its lines.
        float3 center{0, 0, 0};
        float w = 0, h = 0;
        if (auto framework = element.try_as<xaml::FrameworkElement>()) {
            auto shown = Unwrapped(element).DesiredSize();
            w = static_cast<float>(framework.ActualWidth());
            h = static_cast<float>(framework.ActualHeight());
            if (shown.Width > 0) w = (std::min)(w, shown.Width);
            if (shown.Height > 0) h = (std::min)(h, shown.Height);
            center = float3{w / 2, h / 2, 0};
            if (alongPill)
                if (auto line = PillLine(element)) center.x = *line;
        }
        for (auto const& [name, layer] : layers) {
            x += layer->x->value;
            y += layer->y->value;
            sx *= layer->sx->value;
            sy *= layer->sy->value;
            opacity *= layer->opacity->value;
            // A pivoted scale is the scale about the center moved so the
            // pivot stays where it is.
            if (layer->pivot) {
                x += (layer->pivot->x * w - center.x) * (1 - layer->sx->value);
                y += (layer->pivot->y * h - center.y) * (1 - layer->sy->value);
            }
        }
        if (resting) x = y = 0, sx = sy = 1;
        float3 move{static_cast<float>(x), static_cast<float>(y), 0};
        float3 scale{static_cast<float>(sx), static_cast<float>(sy), 1};
        std::array<float, 8> now{move.x, move.y, scale.x, scale.y, center.x, center.y, static_cast<float>((std::clamp)(opacity, 0.0, 1.0)), handoff ? 1.0f : 0.0f};
        if (written == now) return;
        written = now;
        element.Opacity((std::clamp)(opacity, 0.0, 1.0));
        bool identity = move.x == 0 && move.y == 0 && scale.x == 1 && scale.y == 1;
        if (!transformed && identity) return;
        transformed = true;
        if (!handoff) {
            try {
                element.Translation(move);
                element.Scale(scale);
                element.CenterPoint(center);
                return;
            } catch (winrt::hresult_error const&) {
                handoff = true;
                try {
                    xaml::Hosting::ElementCompositionPreview::SetIsTranslationEnabled(element, true);
                } catch (winrt::hresult_error const&) {
                }
            }
        }
        try {
            auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(element);
            visual.CenterPoint(center);
            visual.Scale(scale);
            visual.Properties().InsertVector3(L"Translation", move);
        } catch (winrt::hresult_error const&) {
        }
    }

    /// Show the element without its move and scale until `Rest(false)`,
    /// for a control that measures where its parts are, within one update
    /// so the screen never shows it.
    void Rest(bool rest) {
        if (resting == rest) return;
        resting = rest;
        Write();
    }

    /// How far in from the item's leading edge its selection pill runs.
    std::optional<float> PillLine(xaml::UIElement const& element) {
        auto track = pillTrack.get();
        if (!track) {
            // The pill's own visual is the view's to animate: its line is
            // that of the cell holding it.
            auto pill = TemplatePart(element, L"SelectionIndicator");
            if (!pill) return std::nullopt;
            track = media::VisualTreeHelper::GetParent(pill).try_as<xaml::UIElement>();
            if (!track) return std::nullopt;
            pillTrack = winrt::make_weak(track);
        }
        try {
            return track.TransformToVisual(element).TransformPoint({0, 0}).X;
        } catch (winrt::hresult_error const&) {
            pillTrack = nullptr;
            return std::nullopt;
        }
    }

    /// The move and scale all layers but `except` apply now.
    std::array<double, 4> Current(std::string const& except) const {
        double x = 0, y = 0, sx = 1, sy = 1;
        for (auto const& [name, layer] : layers) {
            if (name == except) continue;
            x += layer->x->value;
            y += layer->y->value;
            sx *= layer->sx->value;
            sy *= layer->sy->value;
        }
        return {x, y, sx, sy};
    }
};

/// The layers of `element`, if anything has moved it.
inline winrt::com_ptr<LayerStack> ExistingLayers(xaml::UIElement const& element) {
    auto framework = element.try_as<xaml::FrameworkElement>();
    if (!framework) return nullptr;
    auto key = winrt::box_value(L"bern.layers");
    auto resources = framework.Resources();
    if (!resources.HasKey(key)) return nullptr;
    return winrt::get_self<LayerStack>(resources.Lookup(key))->get_strong();
}

/// The layers of `element`, made on first use and kept with it.
inline winrt::com_ptr<LayerStack> LayersOf(xaml::UIElement const& element) {
    if (auto existing = ExistingLayers(element)) return existing;
    auto framework = element.as<xaml::FrameworkElement>();
    auto made = winrt::make_self<LayerStack>();
    made->node = winrt::make_weak(element);
    made->baseOpacity = element.Opacity();
    // Navigation view items move their own visual, which then cannot take
    // Translation and Scale: move that visual instead, from the start.
    if (element.try_as<controls::NavigationViewItem>()) {
        made->handoff = true;
        made->alongPill = true;
        xaml::Hosting::ElementCompositionPreview::SetIsTranslationEnabled(element, true);
    }
    framework.Resources().Insert(winrt::box_value(L"bern.layers"), made.as<IInspectable>());
    // The center moves with the size.
    framework.SizeChanged([weak = made->get_weak()](auto&&, auto&&) {
        if (auto self = weak.get()) self->Write();
    });
    return made;
}

/// Move `layer` of `element` to a move, scale and opacity with `motion`.
inline void LayerTo(xaml::UIElement const& element, std::string const& name, double x, double y, double sx, double sy, double opacity,
    Motion const* motion, std::function<void()> done = nullptr, double delay = 0) {
    auto layer = LayersOf(element)->Get(name);
    auto left = std::make_shared<int>(5);
    auto finish = [left, done] {
        if (--*left == 0 && done) done();
    };
    auto to = [&](std::shared_ptr<Spring> const& spring, double value) {
        if (spring->target == value && !spring->done && delay <= 0) {
            finish();
            return;
        }
        spring->To(value, motion, finish, delay);
    };
    to(layer->x, x);
    to(layer->y, y);
    to(layer->sx, sx);
    to(layer->sy, sy);
    to(layer->opacity, opacity);
}

inline void LayerSet(xaml::UIElement const& element, std::string const& name, double x, double y, double sx, double sy, double opacity) {
    auto layer = LayersOf(element)->Get(name);
    layer->x->Set(x);
    layer->y->Set(y);
    layer->sx->Set(sx);
    layer->sy->Set(sy);
    layer->opacity->Set(opacity);
}

/// The spring with which a short fade plays when motion is reduced.
inline Motion const kQuickFade{0.15, 1};
inline Motion const kNudgeUp{0.12, 1};
/// Default page entrance for kept-alive top-level pages that do not declare a
/// root `appear:` transition (critically damped 220 ms rise + fade).
inline Motion const kPageEnter{0.22, 1.0};
inline Transition const kKeepAlivePageEnter{Transition::Slide, 0.8, "bottom", 12.0, &kPageEnter};

// ---------------------------------------------------------------------------
// Structural motion: which mounting elements play `appear`

/// True while `When` or `Each` change after their first display, for the
/// elements they mount themselves; `updating` stays true at any depth, for
/// containers that stagger their children.
namespace Structure {
inline bool entering = false;
inline bool updating = false;

struct PageAppearTarget {
    winrt::weak_ref<xaml::UIElement> element;
    Transition transition;
};

/// Active only during the direct root build of a `KeepAlivePages` entry so the
/// page's own root `appear:` element(s) can replay on subsequent hot switches
/// without re-running child stagger springs.
inline std::vector<PageAppearTarget>* pageAppearCapture = nullptr;

struct Scope {
    bool savedEntering, savedUpdating;
    explicit Scope(bool animated) : savedEntering(entering), savedUpdating(updating) {
        entering = animated;
        updating = updating || animated;
    }
    ~Scope() {
        entering = savedEntering;
        updating = savedUpdating;
    }
};

struct PageAppearScope {
    std::vector<PageAppearTarget>* saved;
    explicit PageAppearScope(std::vector<PageAppearTarget>* target) : saved(pageAppearCapture) {
        pageAppearCapture = target;
    }
    ~PageAppearScope() { pageAppearCapture = saved; }
};
}

/// The stagger of a container: its direct children that appear take turns,
/// `step` seconds apart; the count starts over with each update.
struct StaggerClock {
    double step = 0;
    int next = 0;
    bool play = false;
    bool resetting = false;
};

/// The context for a container's children with `stagger`.
inline Ctx Staggered(Ctx const& ctx, double step) {
    auto child = ctx;
    child.clock = std::make_shared<StaggerClock>();
    child.clock->step = step;
    child.clock->play = Structure::updating;
    return child;
}

/// The delay of the next child to appear on `clock`.
inline double Turn(std::shared_ptr<StaggerClock> const& clock) {
    double delay = clock->next * clock->step;
    clock->next += 1;
    if (!clock->resetting) {
        clock->resetting = true;
        Host::Post([clock] {
            clock->next = 0;
            clock->resetting = false;
        });
    }
    return delay;
}

/// Where a transition starts (or ends): a move, a scale and no opacity; a
/// growing one has no size along its axis and stays opaque; a moving one
/// stands its whole size (the window's, before its first layout) beyond
/// its edge, opaque.
inline std::array<double, 5> TransitionFrom(Transition const& transition, xaml::UIElement const& element) {
    std::array<double, 5> from{0, 0, 1, 1, 0};
    if (transition.kind == Transition::Move) {
        std::string_view edge = transition.edge ? transition.edge : "bottom";
        auto size = element.ActualSize();
        if ((size.x <= 0 || size.y <= 0) && element.XamlRoot()) {
            auto window = element.XamlRoot().Size();
            size = {window.Width, window.Height};
        }
        if (edge == "top") from[1] = -size.y;
        else if (edge == "bottom") from[1] = size.y;
        else if (edge == "leading") from[0] = -size.x;
        else if (edge == "trailing") from[0] = size.x;
        from[4] = 1;
        return from;
    }
    if (transition.kind == Transition::Grow) {
        std::string_view edge = transition.edge ? transition.edge : "leading";
        if (edge == "leading" || edge == "trailing") from[2] = 0;
        else from[3] = 0;
        from[4] = 1;
        return from;
    }
    if (transition.kind == Transition::Pop) {
        from[2] = from[3] = transition.from;
    } else if (transition.kind == Transition::Slide) {
        std::string_view edge = transition.edge ? transition.edge : "bottom";
        double distance = transition.distance;
        if (edge == "top") from[1] = -distance;
        else if (edge == "bottom") from[1] = distance;
        else if (edge == "leading") from[0] = -distance;
        else if (edge == "trailing") from[0] = distance;
    }
    return from;
}

/// Play `transition` on `element`: in from its start, or out to it.
inline void PlayTransition(xaml::UIElement const& element, Transition const& transition, bool entering, std::function<void()> done = nullptr,
    double delay = 0) {
    bool reduced = Reduced();
    auto from = reduced ? std::array<double, 5>{0, 0, 1, 1, 0} : TransitionFrom(transition, element);
    std::array<double, 5> rest{0, 0, 1, 1, 1};
    auto start = entering ? from : rest;
    auto end = entering ? rest : from;
    std::string name = entering ? "enter" : "exit";
    // Growing holds its edge still.
    auto layer = LayersOf(element)->Get(name);
    if (transition.kind == Transition::Grow && !reduced) {
        std::string_view edge = transition.edge ? transition.edge : "leading";
        layer->pivot = edge == "leading" ? float2{0, 0.5f} : edge == "trailing" ? float2{1, 0.5f} : edge == "top" ? float2{0.5f, 0} : float2{0.5f, 1};
    } else {
        layer->pivot.reset();
    }
    LayerSet(element, name, start[0], start[1], start[2], start[3], start[4]);
    Motion const* motion = reduced ? &kQuickFade : transition.motion;
    // A staggered element waits at its start, hidden, for its turn, counted
    // in rendered frames.
    LayerTo(element, name, end[0], end[1], end[2], end[3], end[4], motion, done, reduced ? 0 : delay);
}

/// A short nudge: to `scale` of its size, then back with `motion`.
inline void NudgeOnce(xaml::UIElement const& element, Motion const* motion, double scale = 1.06) {
    if (Reduced()) return;
    LayerTo(element, "nudge", 0, 0, scale, scale, 1, &kNudgeUp, [element, motion] { LayerTo(element, "nudge", 0, 0, 1, 1, 1, motion); });
}

inline void Reflow(xaml::UIElement const& child, float dx, float dy, Motion const* motion) {
    if (Reduced()) return;
    auto layer = LayersOf(child)->Get("reflow");
    layer->x->Set(layer->x->value + dx);
    layer->y->Set(layer->y->value + dy);
    layer->x->To(0, motion);
    layer->y->To(0, motion);
}

// ---------------------------------------------------------------------------
// Bound lengths

/// A number that follows `len`, springing to each new value with `motion`
/// (at once without one), written by `write`.
inline void BindLen(Ctx const& ctx, Len const& len, Motion const* motion, std::function<void(double)> write) {
    if (!len.Given()) return;
    if (len.fixed) {
        write(*len.fixed);
        return;
    }
    auto bound = len.bound;
    double initial = Reactive::Untrack([&] { return R::AsDouble(bound(ctx)); });
    auto spring = Spring::Make(initial, write);
    write(initial);
    auto first = std::make_shared<bool>(true);
    Reactive::Run([ctx, bound, spring, motion, first] {
        double next = R::AsDouble(bound(ctx));
        if (*first) {
            *first = false;
            return;
        }
        Reactive::Untrack([&] {
            spring->To(next, motion);
            return 0;
        });
    });
    Reactive::OnImmediateCleanup([spring] { Frames::Stop(spring.get()); });
}

// ---------------------------------------------------------------------------
// Theme colors. Roles map to each front end's theme resources; drawings
// read concrete colors from probes that follow the theme of the part they
// are in and the accent chosen at run time.

/// Bumped when the colors behind roles change: an accent chosen at run
/// time. Theme changes reach drawings through the element's theme.
inline Cell<int64_t> themeTick{0};

/// The theme resource of a role in this front end, or nothing.
inline wchar_t const* RoleKey(std::string_view role) {
    struct Entry {
        std::string_view role;
        wchar_t const* winui;
        wchar_t const* system;
    };
    static Entry const table[] = {
        {"surface.canvas", L"SolidBackgroundFillColorBaseBrush", L"ApplicationPageBackgroundThemeBrush"},
        {"surface.panel", L"CardBackgroundFillColorDefaultBrush", L"SystemControlBackgroundListLowBrush"},
        {"surface.raised", L"SolidBackgroundFillColorTertiaryBrush", L"SystemControlBackgroundChromeMediumLowBrush"},
        {"text.primary", L"TextFillColorPrimaryBrush", L"SystemControlForegroundBaseHighBrush"},
        {"text.secondary", L"TextFillColorSecondaryBrush", L"SystemControlForegroundBaseMediumBrush"},
        {"text.placeholder", L"TextFillColorTertiaryBrush", L"SystemControlPageTextBaseMediumBrush"},
        {"icon.primary", L"TextFillColorPrimaryBrush", L"SystemControlForegroundBaseHighBrush"},
        {"icon.secondary", L"TextFillColorSecondaryBrush", L"SystemControlForegroundBaseMediumBrush"},
        {"accent", L"AccentFillColorDefaultBrush", L"SystemControlBackgroundAccentBrush"},
        {"on_accent", L"TextOnAccentFillColorPrimaryBrush", L"SystemControlForegroundChromeWhiteBrush"},
        {"on_error", L"TextOnAccentFillColorPrimaryBrush", L"SystemControlForegroundChromeWhiteBrush"},
        {"status.success", L"SystemFillColorSuccessBrush", nullptr},
        {"status.warning", L"SystemFillColorCautionBrush", nullptr},
        {"status.error", L"SystemFillColorCriticalBrush", L"SystemControlErrorTextForegroundBrush"},
        // The hairline of controls and cards (the design's Fluent stroke),
        // not the strong outline of an unchecked box.
        {"control.border", L"ControlStrokeColorDefaultBrush", L"SystemControlForegroundBaseLowBrush"},
        {"control.track", L"ControlStrongFillColorDefaultBrush", L"SystemControlForegroundBaseMediumLowBrush"},
        {"control.thumb", L"ControlSolidFillColorDefaultBrush", L"SystemControlBackgroundChromeWhiteBrush"},
        {"focus.indicator", L"FocusStrokeColorOuterBrush", L"SystemControlFocusVisualPrimaryBrush"},
        {"selection.background", L"SubtleFillColorTertiaryBrush", L"SystemControlHighlightListLowBrush"},
        {"selection.foreground", L"TextFillColorPrimaryBrush", L"SystemControlForegroundBaseHighBrush"},
        {"disabled.foreground", L"TextFillColorDisabledBrush", L"SystemControlDisabledBaseMediumLowBrush"},
        {"disabled.surface", L"ControlFillColorDisabledBrush", L"SystemControlDisabledBaseLowBrush"},
        {"fill.subtle", L"SubtleFillColorSecondaryBrush", L"SystemControlBackgroundListLowBrush"},
        // A step above `fill.subtle` in both appearances, as light as the
        // other targets' (about 10 %); the control's strong fill is the
        // dark one of slider tracks.
        {"fill.strong", L"ControlAltFillColorQuarternaryBrush", L"SystemControlBackgroundListMediumBrush"},
    };
    for (auto const& entry : table)
        if (entry.role == role) return kWinUI ? entry.winui : entry.system;
    return nullptr;
}

/// Colors of roles the system XAML has no resource for: light and dark.
inline std::optional<std::pair<uint32_t, uint32_t>> RoleFallback(std::string_view role) {
    if (role == "status.success") return std::pair<uint32_t, uint32_t>{0x0F7B0F, 0x6CCB5F};
    if (role == "status.warning") return std::pair<uint32_t, uint32_t>{0x9D5D00, 0xFCE100};
    // Selection container roles keep their own light/dark colors instead of
    // sharing Fluent system brush resources, so runtime palette overrides of
    // these roles never recolor existing controls or selection backgrounds.
    if (role == "selection.container") return std::pair<uint32_t, uint32_t>{0xE8E9EF, 0x34353D};
    if (role == "selection.on_container") return std::pair<uint32_t, uint32_t>{0x1A1A1F, 0xF2F2F7};
    if (role == "selection.container.hover") return std::pair<uint32_t, uint32_t>{0xDDDEE7, 0x3D3E48};
    return std::nullopt;
}

inline winrt::Windows::UI::Color Rgb(uint32_t rgb, uint8_t alpha = 255) {
    return winrt::Windows::UI::Color{alpha, static_cast<uint8_t>(rgb >> 16), static_cast<uint8_t>(rgb >> 8), static_cast<uint8_t>(rgb)};
}

/// `#AARRGGBB`, for XAML markup.
inline std::wstring Hex(winrt::Windows::UI::Color color) {
    wchar_t text[10];
    swprintf(text, 10, L"#%02X%02X%02X%02X", color.A, color.R, color.G, color.B);
    return text;
}

/// Hidden elements in a window whose theme brushes say what color a role
/// has in the light and the dark appearance.
struct Probes {
    controls::Grid holder{nullptr};
    controls::Grid themes[2]{nullptr, nullptr};
    std::map<std::pair<int, std::string>, controls::Border> borders;
};

inline std::map<Win*, std::shared_ptr<Probes>>& AllProbes() {
    static std::map<Win*, std::shared_ptr<Probes>> probes;
    return probes;
}

/// The probes of a window, made in its root on first use.
inline std::shared_ptr<Probes> ProbesOf(Win* win) {
    auto& all = AllProbes();
    if (auto found = all.find(win); found != all.end()) return found->second;
    auto made = std::make_shared<Probes>();
    if (win && win->root) {
        made->holder = controls::Grid();
        made->holder.Width(0);
        made->holder.Height(0);
        made->holder.Opacity(0);
        made->holder.IsHitTestVisible(false);
        xaml::Automation::AutomationProperties::SetAccessibilityView(made->holder, xaml::Automation::Peers::AccessibilityView::Raw);
        for (int dark = 0; dark < 2; ++dark) {
            controls::Grid theme;
            theme.RequestedTheme(dark ? xaml::ElementTheme::Dark : xaml::ElementTheme::Light);
            made->themes[dark] = theme;
            made->holder.Children().Append(theme);
        }
        win->root.Children().Append(made->holder);
    }
    all[win] = made;
    return made;
}

inline std::map<std::string, std::pair<uint32_t, uint32_t>> customPalette;
inline bool hasRuntimePalette = false;
/// Live per-(role, dark) solid brushes so mounted `Stack`, `Button`, `Sidebar`,
/// and `Colored` controls repaint immediately when `ApplyPalette` updates them.
inline std::map<std::pair<std::string, int>, media::SolidColorBrush> roleBrushes;
/// Original system brush colors saved before `ApplyPalette` mutates them,
/// keyed by `(resourceKey, dark)` so removed or cleared palette roles restore cleanly.
inline std::map<std::pair<std::wstring, int>, std::pair<winrt::Windows::UI::Color, double>> savedSystemBrushes;
/// Live per-(resourceKey, dark) solid brushes installed in
/// `Application.Current.Resources.ThemeDictionaries` so light (`"Light"`) and
/// dark (`"Dark"` / `"Default"`) control resources stay strictly isolated even
/// when WinUI 3's `generic.xaml` maps them through `<StaticResource>` aliases.
inline std::map<std::pair<std::wstring, int>, media::SolidColorBrush> appThemeBrushes;

inline std::optional<winrt::Windows::UI::Color> LookupSystemBrushColor(wchar_t const* key, bool dark) {
    if (!key) return std::nullopt;
    if (auto saved = savedSystemBrushes.find({std::wstring(key), dark ? 1 : 0}); saved != savedSystemBrushes.end()) {
        auto color = saved->second.first;
        color.A = static_cast<uint8_t>(std::lround(color.A * saved->second.second));
        return color;
    }
    try {
        auto resources = xaml::Application::Current().Resources();
        auto boxedKey = winrt::box_value(key);
        std::vector<std::wstring> names = dark ? std::vector<std::wstring>{L"Dark", L"Default"} : std::vector<std::wstring>{L"Light"};
        auto findIn = [&](auto&& self, xaml::ResourceDictionary const& dict, std::wstring const& theme, int depth) -> std::optional<winrt::Windows::UI::Color> {
            if (!dict || depth > 8) return std::nullopt;
            try {
                auto themes = dict.ThemeDictionaries();
                auto boxedTheme = winrt::box_value(theme);
                if (themes.HasKey(boxedTheme)) {
                    if (auto inner = themes.Lookup(boxedTheme).try_as<xaml::ResourceDictionary>()) {
                        if (inner.HasKey(boxedKey))
                            if (auto brush = inner.Lookup(boxedKey).try_as<media::SolidColorBrush>()) {
                                auto color = brush.Color();
                                color.A = static_cast<uint8_t>(std::lround(color.A * brush.Opacity()));
                                return color;
                            }
                        if (auto hit = self(self, inner, theme, depth + 1)) return hit;
                    }
                }
                for (auto merged : dict.MergedDictionaries())
                    if (auto hit = self(self, merged, theme, depth + 1)) return hit;
            } catch (winrt::hresult_error const&) {
            }
            return std::nullopt;
        };
        for (auto const& name : names)
            for (auto merged : resources.MergedDictionaries())
                if (auto hit = findIn(findIn, merged, name, 1)) return hit;
    } catch (winrt::hresult_error const&) {
    }
    return std::nullopt;
}

inline std::optional<winrt::Windows::UI::Color> SystemRoleColor(std::string_view role, bool dark);

inline winrt::Windows::UI::Color ResolvedRoleColor(std::string const& role, bool dark) {
    if (auto it = customPalette.find(role); it != customPalette.end()) return Rgb(dark ? it->second.second : it->second.first);
    if (auto key = RoleKey(role))
        if (auto hit = LookupSystemBrushColor(key, dark)) return *hit;
    if (!kWinUI)
        if (auto color = SystemRoleColor(role, dark)) return *color;
    if (auto fallback = RoleFallback(role)) return Rgb(dark ? fallback->second : fallback->first);
    return Rgb(dark ? 0xFFFFFF : 0x000000);
}

struct LiveRoleBrushSlot {
    std::string role;
    bool dark = false;
    bool transparent = false;
    winrt::weak_ref<media::SolidColorBrush> brush;
};

inline std::vector<LiveRoleBrushSlot> liveRoleBrushSlots;

inline winrt::Windows::UI::Color RoleBrushColor(std::string const& role, bool dark, bool transparent) {
    auto color = ResolvedRoleColor(role, dark);
    if (transparent) color.A = 0;
    return color;
}

/// Allocate a dedicated live `SolidColorBrush` for one `ResourceDictionary`
/// slot so adjacent controls never share a single `SolidColorBrush` instance
/// across `ThemeDictionaries` or concurrent `BrushTransition` animations,
/// while still repainting in place when `SyncRoleBrushes` runs.
inline media::SolidColorBrush MakeRoleBrush(std::string const& role, bool dark, bool transparent = false) {
    media::SolidColorBrush brush(RoleBrushColor(role, dark, transparent));
    if (liveRoleBrushSlots.size() >= 256 && (liveRoleBrushSlots.size() & 63) == 0) {
        liveRoleBrushSlots.erase(
            std::remove_if(liveRoleBrushSlots.begin(), liveRoleBrushSlots.end(),
                [](LiveRoleBrushSlot const& slot) { return !slot.brush.get(); }),
            liveRoleBrushSlots.end());
    }
    liveRoleBrushSlots.push_back(LiveRoleBrushSlot{role, dark, transparent, winrt::make_weak(brush)});
    return brush;
}

inline media::SolidColorBrush RoleBrush(std::string const& role, bool dark) {
    auto id = std::pair<std::string, int>{role, dark ? 1 : 0};
    if (auto it = roleBrushes.find(id); it != roleBrushes.end()) return it->second;
    media::SolidColorBrush brush(ResolvedRoleColor(role, dark));
    roleBrushes.emplace(std::move(id), brush);
    return brush;
}

inline void SyncRoleBrushes() {
    for (auto& [id, brush] : roleBrushes) {
        try {
            brush.Color(ResolvedRoleColor(id.first, id.second != 0));
            brush.Opacity(1.0);
        } catch (winrt::hresult_error const&) {
        }
    }
    auto write = liveRoleBrushSlots.begin();
    for (auto it = liveRoleBrushSlots.begin(); it != liveRoleBrushSlots.end(); ++it) {
        if (auto brush = it->brush.get()) {
            try {
                brush.Color(RoleBrushColor(it->role, it->dark, it->transparent));
                brush.Opacity(1.0);
            } catch (winrt::hresult_error const&) {
            }
            if (write != it) *write = std::move(*it);
            ++write;
        }
    }
    liveRoleBrushSlots.erase(write, liveRoleBrushSlots.end());
}

/// The color of `paint` in the light or dark appearance, as `win` shows it.
inline winrt::Windows::UI::Color ColorOf(Win* win, bool dark, Paint const& paint, double alpha = 1, bool* resolved = nullptr) {
    auto finish = [resolved](winrt::Windows::UI::Color c, bool ok) {
        if (resolved) *resolved = ok;
        return c;
    };
    auto scaled = [alpha](winrt::Windows::UI::Color color) {
        color.A = static_cast<uint8_t>(std::lround(color.A * (std::clamp)(alpha, 0.0, 1.0)));
        return color;
    };
    if (paint.fixed) return finish(scaled(Rgb(dark ? paint.dark : paint.light)), true);
    if (!paint.role) return finish(winrt::Windows::UI::Color{0, 0, 0, 0}, true);
    std::string role = paint.role;
    if (auto it = customPalette.find(role); it != customPalette.end()) return finish(scaled(Rgb(dark ? it->second.second : it->second.first)), true);
    if (auto fallback = RoleFallback(role); fallback && !RoleKey(role)) return finish(scaled(Rgb(dark ? fallback->second : fallback->first)), true);
    auto key = RoleKey(role);
    if (!key) return finish(scaled(Rgb(dark ? 0xFFFFFF : 0x000000)), false);
    auto probes = ProbesOf(win);
    if (!probes->holder) return finish(scaled(Rgb(dark ? 0xFFFFFF : 0x000000)), false);
    auto id = std::pair<int, std::string>{dark ? 1 : 0, role};
    auto found = probes->borders.find(id);
    if (found == probes->borders.end()) {
        controls::Border border;
        if (auto style = Styles::Themed(L"Border", {{L"Background", key}})) border.Style(style);
        probes->themes[dark ? 1 : 0].Children().Append(border);
        found = probes->borders.emplace(id, border).first;
    }
    if (auto solid = found->second.Background().try_as<media::SolidColorBrush>()) {
        auto color = solid.Color();
        // A brush's own opacity is part of its color.
        color.A = static_cast<uint8_t>(std::lround(color.A * solid.Opacity()));
        return finish(scaled(color), true);
    }
    // Before the probe border enters layout, read the theme dictionary directly.
    if (auto hit = LookupSystemBrushColor(key, dark)) return finish(scaled(*hit), true);
    if (!kWinUI)
        if (auto color = SystemRoleColor(role, dark)) return finish(scaled(*color), true);
    if (auto fallback = RoleFallback(role)) return finish(scaled(Rgb(dark ? fallback->second : fallback->first)), false);
    return finish(scaled(Rgb(dark ? 0xFFFFFF : 0x000000)), false);
}

/// Whether `element` shows the dark appearance.
inline bool IsDark(xaml::FrameworkElement const& element) { return element.ActualTheme() == xaml::ElementTheme::Dark; }

/// Set `property` of `element` (a `target` such as `Border`) to `paint`,
/// following the theme where it is used: theme resources through a style,
/// live role brushes when a runtime palette is bound or another style is
/// already set on `element`, or a fixed pair by the element's theme.
template <class T> void PaintWith(T const& element, wchar_t const* target, wchar_t const* property, B::Paint const& paint, void (*set)(T const&, media::Brush const&)) {
    if (paint.role) {
        if (!hasRuntimePalette && !element.Style()) {
            if (auto key = RoleKey(paint.role)) {
                if (auto style = Styles::Themed(target, {{property, key}})) {
                    element.Style(style);
                    return;
                }
            }
        }
        std::string role = paint.role;
        auto apply = [weak = winrt::make_weak(element), role, set] {
            if (auto el = weak.get()) set(el, RoleBrush(role, IsDark(el)));
        };
        apply();
        element.ActualThemeChanged([apply](auto&&, auto&&) { apply(); });
        return;
    }
    auto apply = [weak = winrt::make_weak(element), paint, set] {
        auto el = weak.get();
        if (!el) return;
        bool dark = IsDark(el);
        uint32_t rgb = paint.fixed ? (dark ? paint.dark : paint.light) : 0;
        set(el, media::SolidColorBrush(Rgb(rgb)));
    };
    apply();
    element.ActualThemeChanged([apply](auto&&, auto&&) { apply(); });
}

inline void Background(controls::Border const& border, B::Paint const& paint) {
    PaintWith<controls::Border>(border, L"Border", L"Background", paint, [](controls::Border const& e, media::Brush const& b) { e.Background(b); });
}

inline void FillShape(xaml::Shapes::Rectangle const& shape, B::Paint const& paint) {
    PaintWith<xaml::Shapes::Rectangle>(shape, L"Rectangle", L"Fill", paint, [](xaml::Shapes::Rectangle const& e, media::Brush const& b) { e.Fill(b); });
}

// ---------------------------------------------------------------------------
// The accent chosen at run time. Control templates use the accent brushes
// of the theme dictionaries, through aliases as well; the runtime finds
// those brushes and changes their colors, so every control shows the new
// accent at once.

/// The accent brushes and which shade of the accent each shows, in the
/// light (0) and dark (1) appearance: 0 the accent, -1…-3 darker, 1…3
/// lighter, with an opacity. `on` brushes are the text on an accent fill:
/// white or black, whichever reads on the accent. `selectedText` brushes are
/// text-control selection highlight backgrounds where the platform fixes the
/// selected text foreground to white, so light accents must be darkened for
/// contrast.
struct AccentBrush {
    wchar_t const* key;
    int light;
    int dark;
    double opacity = 1;
    bool on = false;
    bool selectedText = false;
};

inline std::vector<AccentBrush> const& AccentBrushes() {
    static std::vector<AccentBrush> const winui{
        // Fills show the accent itself in both appearances, as the design
        // does, with the text that reads on it.
        {L"AccentFillColorDefaultBrush", 0, 0},
        {L"AccentFillColorSecondaryBrush", 0, 0, 0.9},
        {L"AccentFillColorTertiaryBrush", 0, 0, 0.8},
        {L"TextOnAccentFillColorPrimaryBrush", 0, 0, 1, true},
        {L"TextOnAccentFillColorSecondaryBrush", 0, 0, 0.7, true},
        {L"AccentFillColorSelectedTextBackgroundBrush", 0, 0, 1, false, true},
        {L"TextControlSelectionHighlightColor", 0, 0, 1, false, true},
        {L"AccentTextFillColorPrimaryBrush", -2, 3},
        {L"AccentTextFillColorSecondaryBrush", -3, 3},
        {L"AccentTextFillColorTertiaryBrush", -1, 2},
        {L"SystemControlHighlightAccentBrush", 0, 0},
        {L"SystemControlBackgroundAccentBrush", 0, 0},
        {L"SystemControlForegroundAccentBrush", 0, 0},
        {L"SystemControlHighlightAltAccentBrush", 0, 0},
        {L"SystemControlHighlightListAccentLowBrush", 0, 0, 0.6},
        {L"SystemControlHighlightListAccentMediumBrush", 0, 0, 0.8},
        {L"SystemControlHighlightListAccentHighBrush", 0, 0, 0.9},
    };
    static std::vector<AccentBrush> const system{
        {L"SystemControlHighlightAccentBrush", 0, 0},
        {L"SystemControlBackgroundAccentBrush", 0, 0},
        {L"SystemControlForegroundAccentBrush", 0, 0},
        {L"SystemControlHighlightAltAccentBrush", 0, 0},
        {L"SystemControlHyperlinkTextBrush", 0, 0},
        {L"SystemControlHighlightListAccentLowBrush", 0, 0, 0.6},
        {L"SystemControlHighlightListAccentMediumBrush", 0, 0, 0.8},
        {L"SystemControlHighlightListAccentHighBrush", 0, 0, 0.9},
        {L"SystemControlBackgroundAccentRevealBorderBrush", 0, 0},
        {L"TextControlSelectionHighlightColor", 0, 0, 1, false, true},
        {L"TextSelectionHighlightColorThemeBrush", 0, 0, 1, false, true},
    };
    return kWinUI ? winui : system;
}

/// Control-level accent resource keys that WinUI 3's default templates bind
/// through StaticResource aliases to the global AccentFillColor* brushes.
/// Overriding them alongside `AccentBrushes()` on a subtree's `Resources`
/// lets `tint:` recolor native Button, ToggleSwitch, ProgressBar, Slider,
/// CheckBox, RadioButton, ToggleButton, SplitButton, Hyperlink and selection
/// indicators inside that subtree without custom painting.
inline std::vector<AccentBrush> const& TintBrushes() {
    static std::vector<AccentBrush> const winui{
        // Base accent brushes.
        {L"AccentFillColorDefaultBrush", 0, 0},
        {L"AccentFillColorSecondaryBrush", 0, 0, 0.9},
        {L"AccentFillColorTertiaryBrush", 0, 0, 0.8},
        {L"TextOnAccentFillColorPrimaryBrush", 0, 0, 1, true},
        {L"TextOnAccentFillColorSecondaryBrush", 0, 0, 0.7, true},
        {L"AccentFillColorSelectedTextBackgroundBrush", 0, 0, 1, false, true},
        {L"AccentTextFillColorPrimaryBrush", -2, 3},
        {L"AccentTextFillColorSecondaryBrush", -3, 3},
        {L"AccentTextFillColorTertiaryBrush", -1, 2},
        {L"SystemControlHighlightAccentBrush", 0, 0},
        {L"SystemControlBackgroundAccentBrush", 0, 0},
        {L"SystemControlForegroundAccentBrush", 0, 0},
        {L"SystemControlHighlightAltAccentBrush", 0, 0},
        {L"SystemControlHighlightListAccentLowBrush", 0, 0, 0.6},
        {L"SystemControlHighlightListAccentMediumBrush", 0, 0, 0.8},
        {L"SystemControlHighlightListAccentHighBrush", 0, 0, 0.9},
        // AccentButtonStyle (Button prominence: prominent).
        {L"AccentButtonBackground", 0, 0},
        {L"AccentButtonBackgroundPointerOver", 0, 0, 0.9},
        {L"AccentButtonBackgroundPressed", 0, 0, 0.8},
        {L"AccentButtonBorderBrush", 0, 0},
        {L"AccentButtonForeground", 0, 0, 1, true},
        {L"AccentButtonForegroundPointerOver", 0, 0, 1, true},
        {L"AccentButtonForegroundPressed", 0, 0, 0.7, true},
        // ToggleSwitch (Switch).
        {L"ToggleSwitchFillOn", 0, 0},
        {L"ToggleSwitchFillOnPointerOver", 0, 0, 0.9},
        {L"ToggleSwitchFillOnPressed", 0, 0, 0.8},
        {L"ToggleSwitchStrokeOn", 0, 0},
        {L"ToggleSwitchStrokeOnPointerOver", 0, 0, 0.9},
        {L"ToggleSwitchStrokeOnPressed", 0, 0, 0.8},
        {L"ToggleSwitchKnobFillOn", 0, 0, 1, true},
        {L"ToggleSwitchKnobFillOnPointerOver", 0, 0, 1, true},
        {L"ToggleSwitchKnobFillOnPressed", 0, 0, 1, true},
        // ProgressBar and ProgressRing (Progress).
        {L"ProgressBarForeground", 0, 0},
        {L"ProgressRingForegroundThemeBrush", 0, 0},
        // Slider.
        {L"SliderTrackValueFill", 0, 0},
        {L"SliderTrackValueFillPointerOver", 0, 0, 0.9},
        {L"SliderTrackValueFillPressed", 0, 0, 0.8},
        {L"SliderThumbBackground", 0, 0},
        {L"SliderThumbBackgroundPointerOver", 0, 0, 0.9},
        {L"SliderThumbBackgroundPressed", 0, 0, 0.8},
        // CheckBox (Switch style: checkbox).
        {L"CheckBoxCheckBackgroundFillChecked", 0, 0},
        {L"CheckBoxCheckBackgroundFillCheckedPointerOver", 0, 0, 0.9},
        {L"CheckBoxCheckBackgroundFillCheckedPressed", 0, 0, 0.8},
        {L"CheckBoxCheckBackgroundStrokeChecked", 0, 0},
        {L"CheckBoxCheckBackgroundStrokeCheckedPointerOver", 0, 0, 0.9},
        {L"CheckBoxCheckBackgroundStrokeCheckedPressed", 0, 0, 0.8},
        {L"CheckBoxCheckGlyphForegroundChecked", 0, 0, 1, true},
        {L"CheckBoxCheckGlyphForegroundCheckedPointerOver", 0, 0, 1, true},
        {L"CheckBoxCheckGlyphForegroundCheckedPressed", 0, 0, 0.7, true},
        {L"CheckBoxCheckGlyphForegroundIndeterminate", 0, 0, 1, true},
        {L"CheckBoxCheckGlyphForegroundIndeterminatePointerOver", 0, 0, 1, true},
        {L"CheckBoxCheckGlyphForegroundIndeterminatePressed", 0, 0, 0.7, true},
        // RadioButton.
        {L"RadioButtonOuterEllipseCheckedFill", 0, 0},
        {L"RadioButtonOuterEllipseCheckedFillPointerOver", 0, 0, 0.9},
        {L"RadioButtonOuterEllipseCheckedFillPressed", 0, 0, 0.8},
        {L"RadioButtonOuterEllipseCheckedStroke", 0, 0},
        {L"RadioButtonOuterEllipseCheckedStrokePointerOver", 0, 0, 0.9},
        {L"RadioButtonOuterEllipseCheckedStrokePressed", 0, 0, 0.8},
        {L"RadioButtonCheckGlyphFill", 0, 0, 1, true},
        {L"RadioButtonCheckGlyphFillPointerOver", 0, 0, 1, true},
        {L"RadioButtonCheckGlyphFillPressed", 0, 0, 1, true},
        // ToggleButton and SplitButton.
        {L"ToggleButtonBackgroundChecked", 0, 0},
        {L"ToggleButtonBackgroundCheckedPointerOver", 0, 0, 0.9},
        {L"ToggleButtonBackgroundCheckedPressed", 0, 0, 0.8},
        {L"ToggleButtonForegroundChecked", 0, 0, 1, true},
        {L"ToggleButtonForegroundCheckedPointerOver", 0, 0, 1, true},
        {L"ToggleButtonForegroundCheckedPressed", 0, 0, 0.7, true},
        {L"SplitButtonBackgroundChecked", 0, 0},
        {L"SplitButtonBackgroundCheckedPointerOver", 0, 0, 0.9},
        {L"SplitButtonBackgroundCheckedPressed", 0, 0, 0.8},
        {L"SplitButtonForegroundChecked", 0, 0, 1, true},
        {L"SplitButtonForegroundCheckedPointerOver", 0, 0, 1, true},
        {L"SplitButtonForegroundCheckedPressed", 0, 0, 0.7, true},
        // Hyperlink, text focus/selection, indicators and badges.
        {L"HyperlinkButtonForeground", -2, 3},
        {L"HyperlinkButtonForegroundPointerOver", -3, 3},
        {L"HyperlinkButtonForegroundPressed", -1, 2},
        {L"HyperlinkForeground", -2, 3},
        {L"HyperlinkForegroundPointerOver", -3, 3},
        {L"HyperlinkForegroundPressed", -1, 2},
        {L"TextControlBorderBrushFocused", 0, 0},
        {L"TextControlSelectionHighlightColor", 0, 0, 1, false, true},
        {L"NavigationViewSelectionIndicatorForeground", 0, 0},
        {L"SelectorBarItemPillFill", 0, 0},
        {L"ComboBoxItemPillFillBrush", 0, 0},
        {L"ListViewItemSelectionIndicatorBrush", 0, 0},
        {L"ListViewItemSelectionIndicatorPointerOverBrush", 0, 0},
        {L"ListViewItemSelectionIndicatorPressedBrush", 0, 0},
        {L"TreeViewItemSelectionIndicatorForeground", 0, 0},
        {L"TreeViewItemSelectionIndicatorForegroundPointerOver", 0, 0},
        {L"TreeViewItemSelectionIndicatorForegroundPressed", 0, 0},
        {L"InfoBadgeBackground", 0, 0},
        {L"InfoBadgeForeground", 0, 0, 1, true},
        {L"RatingControlSelectedForeground", 0, 0},
        {L"RatingControlPointerOverSelectedForeground", 0, 0},
    };
    static std::vector<AccentBrush> const systemTint{
        // System XAML base accent brushes (never override global
        // `SystemControlHighlightAltChromeWhiteBrush`, which unrelated
        // dark-surface controls share).
        {L"SystemControlHighlightAccentBrush", 0, 0},
        {L"SystemControlBackgroundAccentBrush", 0, 0},
        {L"SystemControlForegroundAccentBrush", 0, 0},
        {L"SystemControlHighlightAltAccentBrush", 0, 0},
        {L"SystemControlHyperlinkTextBrush", 0, 0},
        {L"SystemControlHighlightListAccentLowBrush", 0, 0, 0.6},
        {L"SystemControlHighlightListAccentMediumBrush", 0, 0, 0.8},
        {L"SystemControlHighlightListAccentHighBrush", 0, 0, 0.9},
        {L"SystemControlBackgroundAccentRevealBorderBrush", 0, 0},
        {L"TextControlSelectionHighlightColor", 0, 0, 1, false, true},
        {L"TextSelectionHighlightColorThemeBrush", 0, 0, 1, false, true},
        // ToggleButton (Picker segmented and ToggleButton).
        {L"ToggleButtonBackgroundChecked", 0, 0},
        {L"ToggleButtonBackgroundCheckedPointerOver", 0, 0, 0.9},
        {L"ToggleButtonBackgroundCheckedPressed", 0, 0, 0.8},
        {L"ToggleButtonForegroundChecked", 0, 0, 1, true},
        {L"ToggleButtonForegroundCheckedPointerOver", 0, 0, 1, true},
        {L"ToggleButtonForegroundCheckedPressed", 0, 0, 0.7, true},
        // ToggleSwitch (Switch).
        {L"ToggleSwitchFillOn", 0, 0},
        {L"ToggleSwitchFillOnPointerOver", 0, 0, 0.9},
        {L"ToggleSwitchFillOnPressed", 0, 0, 0.8},
        {L"ToggleSwitchStrokeOn", 0, 0},
        {L"ToggleSwitchStrokeOnPointerOver", 0, 0, 0.9},
        {L"ToggleSwitchStrokeOnPressed", 0, 0, 0.8},
        {L"ToggleSwitchKnobFillOn", 0, 0, 1, true},
        {L"ToggleSwitchKnobFillOnPointerOver", 0, 0, 1, true},
        {L"ToggleSwitchKnobFillOnPressed", 0, 0, 1, true},
        // CheckBox (Switch style: checkbox).
        {L"CheckBoxCheckBackgroundFillChecked", 0, 0},
        {L"CheckBoxCheckBackgroundFillCheckedPointerOver", 0, 0, 0.9},
        {L"CheckBoxCheckBackgroundFillCheckedPressed", 0, 0, 0.8},
        {L"CheckBoxCheckBackgroundStrokeChecked", 0, 0},
        {L"CheckBoxCheckBackgroundStrokeCheckedPointerOver", 0, 0, 0.9},
        {L"CheckBoxCheckBackgroundStrokeCheckedPressed", 0, 0, 0.8},
        {L"CheckBoxCheckGlyphForegroundChecked", 0, 0, 1, true},
        {L"CheckBoxCheckGlyphForegroundCheckedPointerOver", 0, 0, 1, true},
        {L"CheckBoxCheckGlyphForegroundCheckedPressed", 0, 0, 0.7, true},
        {L"CheckBoxCheckGlyphForegroundIndeterminate", 0, 0, 1, true},
        {L"CheckBoxCheckGlyphForegroundIndeterminatePointerOver", 0, 0, 1, true},
        {L"CheckBoxCheckGlyphForegroundIndeterminatePressed", 0, 0, 0.7, true},
        // RadioButton: UWP uses an accent outer ring with a base-high inner dot
        // (do not override OuterEllipseCheckedFill or CheckGlyphFill).
        {L"RadioButtonOuterEllipseCheckedStroke", 0, 0},
        {L"RadioButtonOuterEllipseCheckedStrokePointerOver", 0, 0, 0.9},
        {L"RadioButtonOuterEllipseCheckedStrokePressed", 0, 0, 0.8},
        // Slider.
        {L"SliderTrackValueFill", 0, 0},
        {L"SliderTrackValueFillPointerOver", 0, 0, 0.9},
        {L"SliderTrackValueFillPressed", 0, 0, 0.8},
        {L"SliderThumbBackground", 0, 0},
        {L"SliderThumbBackgroundPointerOver", 0, 0, 0.9},
        {L"SliderThumbBackgroundPressed", 0, 0, 0.8},
        // ProgressBar and ProgressRing.
        {L"ProgressBarForeground", 0, 0},
        {L"ProgressRingForegroundThemeBrush", 0, 0},
        // HyperlinkButton and focused text border.
        {L"HyperlinkButtonForeground", -2, 3},
        {L"HyperlinkButtonForegroundPointerOver", -3, 3},
        {L"HyperlinkButtonForegroundPressed", -1, 2},
        {L"TextControlBorderBrushFocused", 0, 0},
    };
    return kWinUI ? winui : systemTint;
}

/// A shade of `rgb`: toward white for steps above 0, toward black below.
inline winrt::Windows::UI::Color Shade(uint32_t rgb, int step) {
    auto mix = [](uint8_t from, uint8_t to, double amount) { return static_cast<uint8_t>(std::lround(from + (to - from) * amount)); };
    uint8_t r = static_cast<uint8_t>(rgb >> 16), g = static_cast<uint8_t>(rgb >> 8), b = static_cast<uint8_t>(rgb);
    if (step == 0) return winrt::Windows::UI::Color{255, r, g, b};
    uint8_t to = step > 0 ? 255 : 0;
    double amount = 0.2 * std::abs(step);
    return winrt::Windows::UI::Color{255, mix(r, to, amount), mix(g, to, amount), mix(b, to, amount)};
}

/// Relative luminance of an sRGB color (0..1, WCAG 2.x).
inline double RelativeLuminance(uint32_t rgb) {
    auto linear = [](uint8_t c) {
        double v = c / 255.0;
        return v <= 0.04045 ? v / 12.92 : std::pow((v + 0.055) / 1.055, 2.4);
    };
    return 0.2126 * linear(uint8_t(rgb >> 16)) + 0.7152 * linear(uint8_t(rgb >> 8)) + 0.0722 * linear(uint8_t(rgb));
}

/// Text selection highlight background safe under WinUI's fixed white
/// selected-text foreground (`#FFFFFF`): colors with relative luminance
/// `<= 0.18` (contrast >= 4.5:1 against `#FFFFFF`) pass through unchanged;
/// lighter colors are darkened proportionally in linear RGB (preserving hue)
/// to relative luminance ~0.14 (contrast >= 5.5:1 against `#FFFFFF`).
inline winrt::Windows::UI::Color SelectedTextHighlight(uint32_t rgb) {
    double l = RelativeLuminance(rgb);
    if (l <= 0.18) return Rgb(rgb);
    auto toLinear = [](uint8_t c) {
        double v = c / 255.0;
        return v <= 0.04045 ? v / 12.92 : std::pow((v + 0.055) / 1.055, 2.4);
    };
    auto toSrgb = [](double c) -> uint8_t {
        double clamped = (std::clamp)(c, 0.0, 1.0);
        double s = clamped <= 0.0031308 ? 12.92 * clamped : 1.055 * std::pow(clamped, 1.0 / 2.4) - 0.055;
        return static_cast<uint8_t>(std::floor((std::clamp)(s, 0.0, 1.0) * 255.0));
    };
    double scale = 0.14 / l;
    return winrt::Windows::UI::Color{
        255,
        toSrgb(toLinear(uint8_t(rgb >> 16)) * scale),
        toSrgb(toLinear(uint8_t(rgb >> 8)) * scale),
        toSrgb(toLinear(uint8_t(rgb)) * scale),
    };
}

/// The text on an accent fill: white, or near black on a light accent
/// (relative luminance above 0.4, `bern_theme::DARK_ON_ACCENT_ABOVE`, as
/// on the other native targets; the compiler moves an accent until the
/// one chosen here reads on it).
inline winrt::Windows::UI::Color OnAccent(uint32_t rgb) {
    return RelativeLuminance(rgb) > 0.4 ? winrt::Windows::UI::Color{255, 11, 11, 13} : winrt::Windows::UI::Color{255, 255, 255, 255};
}

/// Every solid brush stored under `key` for `theme` in `dictionary`, its
/// theme dictionaries and merged dictionaries.
inline void FindThemeBrushes(xaml::ResourceDictionary const& dictionary, std::wstring const& theme, wchar_t const* key,
    std::vector<media::SolidColorBrush>& found, int depth = 0) {
    if (!dictionary || depth > 8) return;
    auto boxedKey = winrt::box_value(key);
    try {
        auto themes = dictionary.ThemeDictionaries();
        auto boxedTheme = winrt::box_value(theme);
        if (themes.HasKey(boxedTheme)) {
            if (auto inner = themes.Lookup(boxedTheme).try_as<xaml::ResourceDictionary>()) {
                if (inner.HasKey(boxedKey))
                    if (auto brush = inner.Lookup(boxedKey).try_as<media::SolidColorBrush>()) found.push_back(brush);
                FindThemeBrushes(inner, theme, key, found, depth + 1);
            }
        }
        for (auto merged : dictionary.MergedDictionaries()) FindThemeBrushes(merged, theme, key, found, depth + 1);
    } catch (winrt::hresult_error const&) {
    }
}

/// Every solid brush stored under `key` for `theme` in `resources`'s merged
/// dictionaries (excluding `resources.ThemeDictionaries()`, which holds the
/// runtime's own per-theme brush overrides).
inline void FindMergedThemeBrushes(xaml::ResourceDictionary const& resources, std::wstring const& theme, wchar_t const* key,
    std::vector<media::SolidColorBrush>& found) {
    if (!resources) return;
    try {
        for (auto merged : resources.MergedDictionaries()) FindThemeBrushes(merged, theme, key, found, 1);
    } catch (winrt::hresult_error const&) {
    }
}

/// Split system theme brushes for `key` into strictly isolated light and dark
/// sets. WinUI 3 control-level aliases (such as `AccentButtonForeground`,
/// `ToggleSwitchKnobFillOn`, `CheckBoxCheckGlyphForegroundChecked`,
/// `RadioButtonCheckGlyphFill`, and `TextControlSelectionHighlightColor`) are
/// declared as `<StaticResource>` entries inside `generic.xaml` theme
/// dictionaries; evaluating them from both `"Light"` and `"Default"` resolves
/// against the active application theme and can return the exact same
/// `SolidColorBrush` object for both themes. Filtering out shared brush
/// instances prevents dark-theme writes from clobbering light-theme brushes
/// (or vice versa).
inline void FindIsolatedSystemThemeBrushes(xaml::ResourceDictionary const& resources, wchar_t const* key,
    std::vector<media::SolidColorBrush>& lightOut, std::vector<media::SolidColorBrush>& darkOut) {
    std::vector<media::SolidColorBrush> lightRaw, darkRaw;
    FindMergedThemeBrushes(resources, L"Light", key, lightRaw);
    FindMergedThemeBrushes(resources, L"Dark", key, darkRaw);
    FindMergedThemeBrushes(resources, L"Default", key, darkRaw);
    auto contains = [](std::vector<media::SolidColorBrush> const& list, media::SolidColorBrush const& target) {
        for (auto const& item : list)
            if (item == target) return true;
        return false;
    };
    for (auto const& brush : lightRaw)
        if (!contains(darkRaw, brush) && !contains(lightOut, brush)) lightOut.push_back(brush);
    for (auto const& brush : darkRaw)
        if (!contains(lightRaw, brush) && !contains(darkOut, brush)) darkOut.push_back(brush);
}

inline void SaveSystemBrushOriginals(wchar_t const* key, std::vector<media::SolidColorBrush> const& lightBrushes,
    std::vector<media::SolidColorBrush> const& darkBrushes) {
    if (!key) return;
    auto save = [&](int dark, std::vector<media::SolidColorBrush> const& brushes) {
        if (brushes.empty()) return;
        auto saveKey = std::pair<std::wstring, int>{std::wstring(key), dark};
        if (savedSystemBrushes.find(saveKey) != savedSystemBrushes.end()) return;
        try {
            savedSystemBrushes.emplace(saveKey, std::pair{brushes.front().Color(), brushes.front().Opacity()});
        } catch (winrt::hresult_error const&) {
        }
    };
    save(0, lightBrushes);
    save(1, darkBrushes);
}

inline media::SolidColorBrush EnsureAppThemeBrush(xaml::ResourceDictionary const& resources, wchar_t const* key, int dark,
    winrt::Windows::UI::Color color, double opacity = 1.0, bool includeDefault = true) {
    auto id = std::pair<std::wstring, int>{std::wstring(key), dark ? 1 : 0};
    media::SolidColorBrush brush{nullptr};
    if (auto it = appThemeBrushes.find(id); it != appThemeBrushes.end()) {
        brush = it->second;
        try {
            brush.Color(color);
            brush.Opacity(opacity);
        } catch (winrt::hresult_error const&) {
        }
    } else {
        brush = media::SolidColorBrush(color);
        brush.Opacity(opacity);
        appThemeBrushes.emplace(id, brush);
    }
    try {
        auto boxedKey = winrt::box_value(key);
        // Never leave a top-level brush with the same key on Application.Resources
        // in system XAML (`!kWinUI`), where it can shadow per-theme lookups.
        if (!kWinUI && resources.HasKey(boxedKey)) {
            resources.Remove(boxedKey);
        }
        auto themes = resources.ThemeDictionaries();
        auto insertIn = [&](wchar_t const* themeName) {
            auto boxedTheme = winrt::box_value(themeName);
            xaml::ResourceDictionary inner{nullptr};
            if (themes.HasKey(boxedTheme)) inner = themes.Lookup(boxedTheme).try_as<xaml::ResourceDictionary>();
            if (!inner) {
                inner = xaml::ResourceDictionary();
                themes.Insert(boxedTheme, inner);
            }
            if (!inner.HasKey(boxedKey) || inner.Lookup(boxedKey).try_as<media::SolidColorBrush>() != brush) {
                inner.Insert(boxedKey, brush);
            }
        };
        if (dark) {
            insertIn(L"Dark");
            if (includeDefault) insertIn(L"Default");
        } else {
            insertIn(L"Light");
        }
    } catch (winrt::hresult_error const&) {
    }
    return brush;
}

inline void RemoveAppThemeBrush(xaml::ResourceDictionary const& resources, std::wstring const& key, int dark) {
    try {
        auto themes = resources.ThemeDictionaries();
        auto boxedKey = winrt::box_value(key);
        auto removeIn = [&](wchar_t const* themeName) {
            auto boxedTheme = winrt::box_value(themeName);
            if (!themes.HasKey(boxedTheme)) return;
            if (auto inner = themes.Lookup(boxedTheme).try_as<xaml::ResourceDictionary>()) {
                if (inner.HasKey(boxedKey)) inner.Remove(boxedKey);
            }
        };
        if (dark) {
            removeIn(L"Dark");
            removeIn(L"Default");
        } else {
            removeIn(L"Light");
        }
    } catch (winrt::hresult_error const&) {
    }
}

inline void ApplyThemeBrushSide(xaml::ResourceDictionary const& resources, wchar_t const* key, int dark,
    winrt::Windows::UI::Color color, double opacity = 1.0,
    std::set<std::pair<std::wstring, int>>* touched = nullptr) {
    if (!key) return;
    int side = dark ? 1 : 0;
    if (touched) touched->emplace(std::wstring(key), side);
    std::vector<media::SolidColorBrush> lightBrushes, darkBrushes;
    FindIsolatedSystemThemeBrushes(resources, key, lightBrushes, darkBrushes);
    SaveSystemBrushOriginals(key, lightBrushes, darkBrushes);
    auto& target = side ? darkBrushes : lightBrushes;
    for (auto& brush : target) {
        try {
            brush.Color(color);
            brush.Opacity(opacity);
        } catch (winrt::hresult_error const&) {
        }
    }
    // On system XAML (`!kWinUI`), UWP's built-in `themeresources.xaml` is not
    // in `MergedDictionaries()`, and `resources.Lookup(key)` resolves against
    // the OS `Application.RequestedTheme` and can return shared global brushes
    // behind control aliases. Always route per-theme writes strictly through
    // `Application.Current.Resources.ThemeDictionaries` (`"Light"` / `"Dark"`)
    // via `EnsureAppThemeBrush`; for a single-sided dark write on `!kWinUI`,
    // avoid polluting `"Default"` unless `"Light"` already defines `key`.
    bool includeDefault = kWinUI;
    if (!kWinUI && side != 0) {
        try {
            auto themes = resources.ThemeDictionaries();
            auto boxedLight = winrt::box_value(L"Light");
            if (themes.HasKey(boxedLight)) {
                if (auto lightDict = themes.Lookup(boxedLight).try_as<xaml::ResourceDictionary>()) {
                    includeDefault = lightDict.HasKey(winrt::box_value(key));
                }
            }
        } catch (winrt::hresult_error const&) {
        }
    }
    EnsureAppThemeBrush(resources, key, side, color, opacity, includeDefault);
}

inline void ApplyThemeBrushPair(xaml::ResourceDictionary const& resources, wchar_t const* key,
    winrt::Windows::UI::Color lightColor, winrt::Windows::UI::Color darkColor, double opacity = 1.0,
    std::set<std::pair<std::wstring, int>>* touched = nullptr) {
    if (!key) return;
    if (touched) {
        touched->emplace(std::wstring(key), 0);
        touched->emplace(std::wstring(key), 1);
    }
    std::vector<media::SolidColorBrush> lightBrushes, darkBrushes;
    FindIsolatedSystemThemeBrushes(resources, key, lightBrushes, darkBrushes);
    SaveSystemBrushOriginals(key, lightBrushes, darkBrushes);
    auto applyList = [&](std::vector<media::SolidColorBrush>& list, winrt::Windows::UI::Color color) {
        for (auto& brush : list) {
            try {
                brush.Color(color);
                brush.Opacity(opacity);
            } catch (winrt::hresult_error const&) {
            }
        }
    };
    applyList(lightBrushes, lightColor);
    applyList(darkBrushes, darkColor);
    // Write strictly isolated Light and Dark/Default brushes into
    // `Application.Current.Resources.ThemeDictionaries` so OS Light + App Dark
    // and OS Dark + App Light both resolve their own theme without mutating
    // UWP's shared OS-theme system brushes.
    EnsureAppThemeBrush(resources, key, 0, lightColor, opacity);
    EnsureAppThemeBrush(resources, key, 1, darkColor, opacity);
}

inline void ApplyAccentBrushes(xaml::ResourceDictionary const& resources, uint32_t light, uint32_t dark,
    std::set<std::pair<std::wstring, int>>* touched) {
    for (auto const& entry : TintBrushes()) {
        auto lightColor = entry.on ? OnAccent(light)
            : entry.selectedText ? SelectedTextHighlight(light)
            : Shade(light, entry.light);
        auto darkColor = entry.on ? OnAccent(dark)
            : entry.selectedText ? SelectedTextHighlight(dark)
            : Shade(dark, entry.dark);
        ApplyThemeBrushPair(resources, entry.key, lightColor, darkColor, entry.opacity, touched);
    }
    // The accent colors themselves, for what resolves them later.
    auto rgb = [](uint32_t value) { return winrt::box_value(Rgb(value)); };
    try {
        resources.Insert(winrt::box_value(L"SystemAccentColor"), rgb(light));
        for (int step = 1; step <= 3; ++step) {
            resources.Insert(winrt::box_value(L"SystemAccentColorLight" + std::to_wstring(step)), winrt::box_value(Shade(dark, step)));
            resources.Insert(winrt::box_value(L"SystemAccentColorDark" + std::to_wstring(step)), winrt::box_value(Shade(light, -step)));
        }
    } catch (winrt::hresult_error const&) {
    }
}

/// Show the accent `light` / `dark` (sRGB) in every control.
inline void ApplyAccent(uint32_t light, uint32_t dark) {
    auto resources = xaml::Application::Current().Resources();
    ApplyAccentBrushes(resources, light, dark, nullptr);
    SyncRoleBrushes();
    themeTick.Set(themeTick.Peek() + 1);
}

inline void ApplyPalette(std::string const& text) {
    using namespace winrt::Windows::Data::Json;
    std::map<std::string, std::pair<uint32_t, uint32_t>> colors;
    JsonObject object;
    if (!text.empty() && JsonObject::TryParse(winrt::to_hstring(text), object)) {
        auto hex = [](winrt::hstring const& value) -> std::optional<uint32_t> {
            auto s = winrt::to_string(value);
            if (s.size() != 7 || s[0] != '#') return std::nullopt;
            uint32_t n = 0;
            for (size_t i = 1; i < s.size(); ++i) {
                char c = s[i];
                int d = c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : c >= 'A' && c <= 'F' ? c - 'A' + 10 : -1;
                if (d < 0) return std::nullopt;
                n = (n << 4) | d;
            }
            return n;
        };
        for (auto const& item : object) {
            try {
                auto pair = item.Value().GetObject();
                auto light = hex(pair.GetNamedString(L"light")), dark = hex(pair.GetNamedString(L"dark"));
                if (light && dark) colors[winrt::to_string(item.Key())] = {*light, *dark};
            } catch (winrt::hresult_error const&) {
            }
        }
    } else if (customPalette.empty() && savedSystemBrushes.empty() && appThemeBrushes.empty()) {
        return;
    }
    auto resources = xaml::Application::Current().Resources();
    customPalette = colors;
    std::set<std::pair<std::wstring, int>> touchedKeys;
    if (auto accent = colors.find("accent"); accent != colors.end()) {
        ApplyAccentBrushes(resources, accent->second.first, accent->second.second, &touchedKeys);
    }
    auto applyKey = [&](wchar_t const* key, std::pair<uint32_t, uint32_t> const& pair, double opacity = 1.0) {
        if (!key) return;
        ApplyThemeBrushPair(resources, key, Rgb(pair.first), Rgb(pair.second), opacity, &touchedKeys);
    };
    for (auto const& [role, pair] : colors) {
        // On system XAML (`!kWinUI`), `RoleKey("control.thumb")` maps to global
        // `SystemControlBackgroundChromeWhiteBrush`, which UWP's TextBox uses
        // for `TextControlBackgroundFocused` alongside fixed black focused text.
        // Skip overwriting that global key; live `RoleBrush("control.thumb")`
        // still serves runtime-palette controls directly.
        if (kWinUI || role != "control.thumb") applyKey(RoleKey(role), pair);
        if (role == "surface.canvas") applyKey(Keys::PageBackground, pair);
        if (role == "on_accent") {
            for (auto const& entry : TintBrushes()) {
                if (entry.on) applyKey(entry.key, pair, entry.opacity);
            }
        }
        if (role == "selection.background") {
            // Prefer explicit `selection.background` for text selection when it
            // gives >= 4.5:1 contrast under WinUI's fixed white selected text;
            // otherwise keep the contrast-checked accent highlight.
            for (int dark = 0; dark < 2; ++dark) {
                uint32_t selRgb = dark ? pair.second : pair.first;
                if (RelativeLuminance(selRgb) <= 0.18) {
                    auto color = Rgb(selRgb);
                    ApplyThemeBrushSide(resources, L"AccentFillColorSelectedTextBackgroundBrush", dark, color, 1.0, &touchedKeys);
                    ApplyThemeBrushSide(resources, L"TextControlSelectionHighlightColor", dark, color, 1.0, &touchedKeys);
                    if (!kWinUI) ApplyThemeBrushSide(resources, L"TextSelectionHighlightColorThemeBrush", dark, color, 1.0, &touchedKeys);
                }
            }
        }
    }
    if (!kWinUI) {
        auto textIt = colors.find("text.primary");
        auto bgIt = colors.find("surface.raised");
        if (bgIt == colors.end()) bgIt = colors.find("surface.canvas");
        if (textIt != colors.end() && bgIt != colors.end()) {
            auto const& fg = textIt->second;
            auto const& bg = bgIt->second;
            auto placeholderIt = colors.find("text.placeholder");
            auto secondaryIt = colors.find("text.secondary");
            applyKey(L"TextControlBackgroundFocused", bg);
            applyKey(L"TextControlForegroundFocused", fg);
            if (placeholderIt != colors.end()) {
                applyKey(L"TextControlPlaceholderForegroundFocused", placeholderIt->second);
            } else if (secondaryIt != colors.end()) {
                applyKey(L"TextControlPlaceholderForegroundFocused", secondaryIt->second);
            } else {
                applyKey(L"TextControlPlaceholderForegroundFocused", fg, 0.6);
            }
            if (secondaryIt != colors.end()) {
                applyKey(L"TextControlButtonForeground", secondaryIt->second);
            } else {
                applyKey(L"TextControlButtonForeground", fg, 0.7);
            }
            applyKey(L"TextControlButtonForegroundPointerOver", fg);
            applyKey(L"TextControlButtonForegroundPressed", fg, 0.7);
        }
    }
    // Restore any previously mutated system brushes and remove app-level theme
    // overrides that are no longer part of the active palette, so removed roles
    // or a cleared palette revert to platform defaults cleanly.
    for (auto const& [id, orig] : savedSystemBrushes) {
        if (touchedKeys.find(id) != touchedKeys.end()) continue;
        std::vector<media::SolidColorBrush> lightBrushes, darkBrushes;
        FindIsolatedSystemThemeBrushes(resources, id.first.c_str(), lightBrushes, darkBrushes);
        for (auto& brush : (id.second ? darkBrushes : lightBrushes)) {
            try {
                brush.Color(orig.first);
                brush.Opacity(orig.second);
            } catch (winrt::hresult_error const&) {
            }
        }
    }
    for (auto it = appThemeBrushes.begin(); it != appThemeBrushes.end();) {
        if (touchedKeys.find(it->first) != touchedKeys.end()) {
            ++it;
            continue;
        }
        if (auto saved = savedSystemBrushes.find(it->first); saved != savedSystemBrushes.end()) {
            try {
                it->second.Color(saved->second.first);
                it->second.Opacity(saved->second.second);
            } catch (winrt::hresult_error const&) {
            }
        }
        RemoveAppThemeBrush(resources, it->first.first, it->first.second);
        it = appThemeBrushes.erase(it);
    }
    SyncRoleBrushes();
    themeTick.Set(themeTick.Peek() + 1);
}

// ---------------------------------------------------------------------------
// Style overrides of `style!`

/// The foreground that pairs with a fill.
inline std::optional<Paint> PairOf(std::optional<Paint> const& fill) {
    if (!fill || !fill->role) return std::nullopt;
    std::string_view role = fill->role;
    if (role == "accent") return Paint{"on_accent"};
    if (role == "status.error") return Paint{"on_error"};
    if (role == "selection.container" || role == "selection.container.hover") {
        return Paint{"selection.on_container"};
    }
    return std::nullopt;
}

/// The looks of a style merged for a set of states, later ones winning:
/// selected, hover, pressed, focus, disabled.
inline Look Merged(StyleDef const& style, bool selected, bool hover, bool pressed, bool focus, bool disabled, bool& quiet, bool& system) {
    Look look = style.base;
    quiet = style.base.quiet;
    system = style.base.system;
    auto merge = [&](std::optional<Look> const& state, bool on) {
        if (!state || !on) return;
        if (state->background) look.background = state->background;
        if (state->foreground) look.foreground = state->foreground;
        if (state->border) look.border = state->border;
        if (state->borderWidth) look.borderWidth = state->borderWidth;
        if (state->fill) look.fill = state->fill;
        if (state->shadow) look.shadow = state->shadow;
        if (state->scaleX) look.scaleX = state->scaleX;
        if (state->scaleY) look.scaleY = state->scaleY;
        if (state->offsetX) look.offsetX = state->offsetX;
        if (state->offsetY) look.offsetY = state->offsetY;
        if (state->opacity) look.opacity = state->opacity;
        if (state->motion) look.motion = state->motion;
        quiet = quiet || state->quiet;
        system = system || state->system;
    };
    merge(style.selected, selected);
    merge(style.hover, hover);
    merge(style.pressed, pressed);
    merge(style.focus, focus);
    merge(style.disabled, disabled);
    return look;
}

/// Concrete light/dark fallback colors for Windows 10 system XAML lightweight
/// styling dictionaries. In system XAML (`!kWinUI`), `<StaticResource>` inside
/// a standalone `XamlReader::Load` theme dictionary resolves immediately
/// against the application's global theme instead of the element's
/// `RequestedTheme`, which turns dark-window button icons black when the OS is
/// light. Emitting per-theme `SolidColorBrush` colors keeps `Dark` and `Light`
/// dictionaries strictly isolated.
inline std::optional<winrt::Windows::UI::Color> SystemRoleColor(std::string_view role, bool dark) {
    if (role == "text.primary" || role == "icon.primary" || role == "selection.foreground")
        return dark ? winrt::Windows::UI::Color{0xFF, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0xFF, 0x00, 0x00, 0x00};
    if (role == "text.secondary" || role == "icon.secondary")
        return dark ? winrt::Windows::UI::Color{0xB8, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0x99, 0x00, 0x00, 0x00};
    if (role == "text.placeholder")
        return dark ? winrt::Windows::UI::Color{0x8C, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0x8C, 0x00, 0x00, 0x00};
    if (role == "on_accent" || role == "on_error")
        return winrt::Windows::UI::Color{0xFF, 0xFF, 0xFF, 0xFF};
    if (role == "control.border")
        return dark ? winrt::Windows::UI::Color{0x44, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0x33, 0x00, 0x00, 0x00};
    if (role == "control.track")
        return dark ? winrt::Windows::UI::Color{0x66, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0x66, 0x00, 0x00, 0x00};
    if (role == "control.thumb")
        return winrt::Windows::UI::Color{0xFF, 0xFF, 0xFF, 0xFF};
    if (role == "fill.subtle" || role == "surface.panel")
        return dark ? winrt::Windows::UI::Color{0x1E, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0x14, 0x00, 0x00, 0x00};
    if (role == "fill.strong")
        return dark ? winrt::Windows::UI::Color{0x33, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0x28, 0x00, 0x00, 0x00};
    if (role == "surface.canvas")
        return dark ? winrt::Windows::UI::Color{0xFF, 0x1F, 0x1F, 0x1F} : winrt::Windows::UI::Color{0xFF, 0xFF, 0xFF, 0xFF};
    if (role == "surface.raised")
        return dark ? winrt::Windows::UI::Color{0xFF, 0x2B, 0x2B, 0x2B} : winrt::Windows::UI::Color{0xFF, 0xF2, 0xF2, 0xF2};
    if (role == "disabled.foreground")
        return dark ? winrt::Windows::UI::Color{0x5C, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0x5C, 0x00, 0x00, 0x00};
    if (role == "disabled.surface")
        return dark ? winrt::Windows::UI::Color{0x14, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0x14, 0x00, 0x00, 0x00};
    if (role == "status.error")
        return dark ? winrt::Windows::UI::Color{0xFF, 0xFF, 0x99, 0xA4} : winrt::Windows::UI::Color{0xFF, 0xC4, 0x2B, 0x1C};
    if (role == "selection.container")
        return dark ? winrt::Windows::UI::Color{0xFF, 0x34, 0x35, 0x3D} : winrt::Windows::UI::Color{0xFF, 0xE8, 0xE9, 0xEF};
    if (role == "selection.on_container")
        return dark ? winrt::Windows::UI::Color{0xFF, 0xF2, 0xF2, 0xF7} : winrt::Windows::UI::Color{0xFF, 0x1A, 0x1A, 0x1F};
    if (role == "selection.container.hover")
        return dark ? winrt::Windows::UI::Color{0xFF, 0x3D, 0x3E, 0x48} : winrt::Windows::UI::Color{0xFF, 0xDD, 0xDE, 0xE7};
    return std::nullopt;
}

/// A theme dictionary entry for a lightweight styling resource.
inline std::wstring BrushEntry(wchar_t const* key, Paint const& paint, bool dark) {
    if (paint.role && std::string_view(paint.role) == "transparent")
        return std::wstring(L"<SolidColorBrush x:Key=\"") + key + L"\" Color=\"#00000000\" />";
    if (paint.role) {
        if (auto color = SystemRoleColor(paint.role, dark))
            return std::wstring(L"<SolidColorBrush x:Key=\"") + key + L"\" Color=\"" + Hex(*color) + L"\" />";
        if (auto resource = RoleKey(paint.role))
            return std::wstring(L"<StaticResource x:Key=\"") + key + L"\" ResourceKey=\"" + resource + L"\" />";
    }
    uint32_t rgb = paint.fixed ? (dark ? paint.dark : paint.light) : 0;
    if (!paint.fixed)
        if (auto fallback = paint.role ? RoleFallback(paint.role) : std::nullopt) rgb = dark ? fallback->second : fallback->first;
    return std::wstring(L"<SolidColorBrush x:Key=\"") + key + L"\" Color=\"" + Hex(Rgb(rgb)) + L"\" />";
}

/// Lightweight styling resources, `key → paint` in each theme.
inline std::wstring ThemedXaml(std::vector<std::pair<std::wstring, Paint>> const& entries) {
    std::wstring themes;
    for (auto [theme, dark] : {std::pair{L"Default", true}, std::pair{L"Dark", true}, std::pair{L"Light", false}}) {
        themes += std::wstring(L"<ResourceDictionary x:Key=\"") + theme + L"\">";
        for (auto const& [key, paint] : entries) themes += BrushEntry(key.c_str(), paint, dark);
        themes += L"</ResourceDictionary>";
    }
    return LR"(<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"><ResourceDictionary.ThemeDictionaries>)" +
        themes + L"</ResourceDictionary.ThemeDictionaries></ResourceDictionary>";
}

/// Cached color lookup for system theme brush keys so per-button lightweight
/// styling never repeats WinRT `Application::Current().Resources()` dictionary
/// lookups while still creating a fresh `SolidColorBrush` per dictionary slot
/// (WinUI 3 rejects sharing the same `SolidColorBrush` instance across multiple
/// `ResourceDictionary` owners).
inline winrt::Windows::UI::Color CachedSystemBrushColor(wchar_t const* systemKey, bool dark, winrt::Windows::UI::Color fallback) {
    if (!systemKey) return fallback;
    static auto* cache = new std::unordered_map<std::wstring, winrt::Windows::UI::Color>();
    static uint64_t cachedTick = UINT64_MAX;
    uint64_t tick = themeTick.Peek();
    if (cachedTick != tick) {
        cache->clear();
        cachedTick = tick;
    }
    std::wstring cacheKey(dark ? L"D:" : L"L:");
    cacheKey.append(systemKey);
    if (auto it = cache->find(cacheKey); it != cache->end()) return it->second;
    auto color = fallback;
    if (auto hit = LookupSystemBrushColor(systemKey, dark)) color = *hit;
    if (cache->size() < 256) cache->emplace(std::move(cacheKey), color);
    return color;
}

struct ThemeBrushPair {
    std::wstring key;
    winrt::Windows::UI::Color darkColor{0, 0, 0, 0};
    winrt::Windows::UI::Color lightColor{0, 0, 0, 0};
    std::string liveRole;
    bool liveTransparent = false;

    static ThemeBrushPair Fixed(std::wstring k, winrt::Windows::UI::Color dark, winrt::Windows::UI::Color light) {
        return {std::move(k), dark, light, {}, false};
    }

    static ThemeBrushPair LiveRole(std::wstring k, std::string role, bool transparent = false) {
        return {std::move(k), {}, {}, std::move(role), transparent};
    }

    bool IsTransparent() const {
        if (!liveRole.empty()) return liveTransparent;
        return darkColor.A == 0 && lightColor.A == 0;
    }

    bool Invariant() const {
        if (!liveRole.empty()) return false;
        return darkColor.A == lightColor.A && darkColor.R == lightColor.R
            && darkColor.G == lightColor.G && darkColor.B == lightColor.B;
    }

    media::SolidColorBrush Brush(bool dark) const {
        if (!liveRole.empty()) return MakeRoleBrush(liveRole, dark, liveTransparent);
        return media::SolidColorBrush(dark ? darkColor : lightColor);
    }
};

/// Base property name (e.g. `ButtonBackground`, `ToggleButtonBackground`,
/// `ButtonBorderBrush`) when `key` is a state brush that participates in WinUI
/// `BrushTransition` color interpolation.
inline std::optional<std::wstring_view> TransitionBrushBaseKey(std::wstring_view key) {
    static constexpr std::wstring_view kSuffixes[] = {
        L"CheckedPointerOver",
        L"CheckedPressed",
        L"CheckedDisabled",
        L"SelectedPointerOver",
        L"SelectedPressed",
        L"PointerOver",
        L"Pressed",
        L"Disabled",
        L"Selected",
        L"Checked",
    };
    std::wstring_view base = key;
    for (auto suffix : kSuffixes) {
        if (base.size() > suffix.size() && base.substr(base.size() - suffix.size()) == suffix) {
            base = base.substr(0, base.size() - suffix.size());
            break;
        }
    }
    auto endsWith = [](std::wstring_view text, std::wstring_view tail) {
        return text.size() >= tail.size() && text.substr(text.size() - tail.size()) == tail;
    };
    if (endsWith(base, L"Background") || endsWith(base, L"BorderBrush")) return base;
    return std::nullopt;
}

/// Match transparent (`A == 0`) resting/disabled brushes to the RGB of their
/// sibling hover/pressed brush so WinUI 3's `ContentPresenter.BackgroundTransition`
/// (`BrushTransition`) interpolates alpha cleanly instead of darkening through
/// straight-RGBA transparent black (`#00000000`).
inline void ResolveTransparentTransitionColors(std::vector<ThemeBrushPair>& pairs) {
    static constexpr std::wstring_view kPreferredSuffixes[] = {
        L"PointerOver",
        L"Pressed",
        L"",
        L"SelectedPointerOver",
        L"Selected",
        L"CheckedPointerOver",
        L"Checked",
    };
    auto findOpaque = [&](std::wstring const& candidate) -> ThemeBrushPair const* {
        for (auto const& item : pairs) {
            if (item.key == candidate && !item.IsTransparent()) return &item;
        }
        return nullptr;
    };
    for (auto& pair : pairs) {
        if (!pair.IsTransparent() || !pair.liveRole.empty()) continue;
        auto base = TransitionBrushBaseKey(pair.key);
        if (!base) continue;
        ThemeBrushPair const* target = nullptr;
        for (auto suffix : kPreferredSuffixes) {
            std::wstring candidate(*base);
            candidate.append(suffix);
            if (candidate == pair.key) continue;
            if (auto hit = findOpaque(candidate)) {
                target = hit;
                break;
            }
        }
        if (!target) continue;
        if (!target->liveRole.empty()) {
            pair.liveRole = target->liveRole;
            pair.liveTransparent = true;
        } else {
            pair.darkColor = winrt::Windows::UI::Color{0, target->darkColor.R, target->darkColor.G, target->darkColor.B};
            pair.lightColor = winrt::Windows::UI::Color{0, target->lightColor.R, target->lightColor.G, target->lightColor.B};
        }
    }
}

/// Apply lightweight brush overrides directly onto `element.Resources()`,
/// putting theme-invariant brushes (such as transparent fills/borders) directly
/// on `element.Resources()` and reusing `Default`/`Dark`/`Light`
/// `ThemeDictionaries` in place. Avoids creating wrapper `MergedDictionaries`
/// per button while allocating distinct `SolidColorBrush` instances per slot.
inline void ApplyThemeBrushMap(xaml::FrameworkElement const& element, std::vector<ThemeBrushPair> const& pairs) {
    if (!element || pairs.empty()) return;
    std::vector<ThemeBrushPair> resolved = pairs;
    ResolveTransparentTransitionColors(resolved);
    try {
        auto resources = element.Resources();
        auto themes = resources.ThemeDictionaries();
        bool hasThemed = false;
        for (auto const& pair : resolved) {
            if (!pair.Invariant()) {
                hasThemed = true;
                break;
            }
        }
        std::array<xaml::ResourceDictionary, 3> themeDicts{nullptr, nullptr, nullptr};
        std::array<std::pair<wchar_t const*, bool>, 3> const themeSpecs{
            std::pair{L"Default", true}, std::pair{L"Dark", true}, std::pair{L"Light", false}};
        size_t idx = 0;
        for (auto [themeName, dark] : {std::pair{L"Default", true}, std::pair{L"Dark", true}, std::pair{L"Light", false}}) {
            (void)dark;
            auto themeKey = winrt::box_value(themeName);
            if (themes.HasKey(themeKey)) {
                themeDicts[idx] = themes.Lookup(themeKey).try_as<xaml::ResourceDictionary>();
            }
            if (hasThemed && !themeDicts[idx]) {
                themeDicts[idx] = xaml::ResourceDictionary();
                themes.Insert(themeKey, themeDicts[idx]);
            }
            ++idx;
        }
        for (auto const& pair : resolved) {
            auto boxedKey = winrt::box_value(pair.key);
            if (pair.Invariant()) {
                for (auto& dict : themeDicts)
                    if (dict && dict.HasKey(boxedKey)) dict.Remove(boxedKey);
                resources.Insert(boxedKey, pair.Brush(true));
            } else {
                if (resources.HasKey(boxedKey)) resources.Remove(boxedKey);
                for (size_t i = 0; i < themeSpecs.size(); ++i) {
                    themeDicts[i].Insert(boxedKey, pair.Brush(themeSpecs[i].second));
                }
            }
        }
    } catch (winrt::hresult_error const& error) {
        char codeBuf[24];
        std::snprintf(codeBuf, sizeof(codeBuf), "0x%08X ", static_cast<unsigned int>(error.code().value));
        Report(std::string("styles: ") + codeBuf + Utf8(error.message()));
    }
}

/// Apply lightweight styling paints to `element`. When a runtime palette is
/// bound, each semantic role allocates a dedicated live per-slot brush via
/// `MakeRoleBrush` so mounted `Button`, `SidebarItem`, and `NavigationView`
/// controls repaint immediately across normal, hover, pressed, and disabled
/// states without sharing a `SolidColorBrush` across `ResourceDictionary`
/// owners or clobbering shared system brushes.
inline void ApplyThemedPaints(xaml::FrameworkElement const& element, std::vector<std::pair<std::wstring, Paint>> const& entries) {
    if (entries.empty()) return;
    std::vector<ThemeBrushPair> direct;
    direct.reserve(entries.size());
    std::vector<std::pair<std::wstring, Paint>> dynamicSystem;
    winrt::Windows::UI::Color const clear{0, 0, 0, 0};
    auto isTransparentPaint = [](Paint const& paint) {
        return !paint.fixed && paint.role && std::string_view(paint.role) == "transparent";
    };
    auto transparentPairFor = [&](std::wstring const& key) -> ThemeBrushPair {
        if (auto base = TransitionBrushBaseKey(key)) {
            static constexpr std::wstring_view kPreferredSuffixes[] = {
                L"PointerOver",
                L"Pressed",
                L"",
                L"SelectedPointerOver",
                L"Selected",
                L"CheckedPointerOver",
                L"Checked",
            };
            for (auto suffix : kPreferredSuffixes) {
                std::wstring candidate(*base);
                candidate.append(suffix);
                if (candidate == key) continue;
                for (auto const& [otherKey, otherPaint] : entries) {
                    if (otherKey != candidate || isTransparentPaint(otherPaint)) continue;
                    if (hasRuntimePalette && otherPaint.role) {
                        return ThemeBrushPair::LiveRole(key, otherPaint.role, true);
                    }
                    if (otherPaint.fixed) {
                        return ThemeBrushPair::Fixed(key, Rgb(otherPaint.dark, 0), Rgb(otherPaint.light, 0));
                    }
                    if (otherPaint.role) {
                        auto darkColor = SystemRoleColor(otherPaint.role, true);
                        auto lightColor = SystemRoleColor(otherPaint.role, false);
                        if (darkColor && lightColor) {
                            darkColor->A = 0;
                            lightColor->A = 0;
                            return ThemeBrushPair::Fixed(key, *darkColor, *lightColor);
                        }
                        if (auto roleKey = RoleKey(otherPaint.role)) {
                            auto fallback = RoleFallback(otherPaint.role);
                            auto dc = CachedSystemBrushColor(roleKey, true, Rgb(fallback ? fallback->second : 0xFFFFFF));
                            auto lc = CachedSystemBrushColor(roleKey, false, Rgb(fallback ? fallback->first : 0x000000));
                            dc.A = 0;
                            lc.A = 0;
                            return ThemeBrushPair::Fixed(key, dc, lc);
                        }
                        if (auto fallback = RoleFallback(otherPaint.role)) {
                            return ThemeBrushPair::Fixed(key, Rgb(fallback->second, 0), Rgb(fallback->first, 0));
                        }
                    }
                }
            }
        }
        return ThemeBrushPair::Fixed(key, clear, clear);
    };
    for (auto const& [key, paint] : entries) {
        if (isTransparentPaint(paint)) {
            direct.push_back(transparentPairFor(key));
            continue;
        }
        if (hasRuntimePalette && paint.role) {
            direct.push_back(ThemeBrushPair::LiveRole(key, paint.role));
            continue;
        }
        if (paint.fixed) {
            direct.push_back(ThemeBrushPair::Fixed(key, Rgb(paint.dark), Rgb(paint.light)));
            continue;
        }
        if (paint.role) {
            auto darkColor = SystemRoleColor(paint.role, true);
            auto lightColor = SystemRoleColor(paint.role, false);
            if (darkColor && lightColor) {
                direct.push_back(ThemeBrushPair::Fixed(key, *darkColor, *lightColor));
                continue;
            }
            if (RoleKey(paint.role)) {
                dynamicSystem.emplace_back(key, paint);
                continue;
            }
            if (auto fallback = RoleFallback(paint.role)) {
                direct.push_back(ThemeBrushPair::Fixed(key, Rgb(fallback->second), Rgb(fallback->first)));
                continue;
            }
        }
        auto zero = Rgb(0);
        direct.push_back(ThemeBrushPair::Fixed(key, zero, zero));
    }
    if (!direct.empty()) ApplyThemeBrushMap(element, direct);
    if (!dynamicSystem.empty()) {
        // Clear any earlier direct/ThemeDictionaries entries (such as from
        // `MakeSubtle`) for these keys so they cannot shadow the merged
        // `{ThemeResource}` dictionary appended by `Styles::Restyle`.
        try {
            auto resources = element.Resources();
            auto themes = resources.ThemeDictionaries();
            std::array<xaml::ResourceDictionary, 3> themeDicts{nullptr, nullptr, nullptr};
            size_t idx = 0;
            for (wchar_t const* themeName : {L"Default", L"Dark", L"Light"}) {
                auto themeKey = winrt::box_value(themeName);
                if (themes.HasKey(themeKey)) {
                    themeDicts[idx] = themes.Lookup(themeKey).try_as<xaml::ResourceDictionary>();
                }
                ++idx;
            }
            for (auto const& [key, paint] : dynamicSystem) {
                (void)paint;
                auto boxedKey = winrt::box_value(key);
                if (resources.HasKey(boxedKey)) resources.Remove(boxedKey);
                for (auto& dict : themeDicts)
                    if (dict && dict.HasKey(boxedKey)) dict.Remove(boxedKey);
            }
        } catch (winrt::hresult_error const&) {
        }
        Styles::Restyle(element, ThemedXaml(dynamicSystem));
    }
}

/// The pointer and focus state a styled control shows, and what it does
/// when that changes.
struct StyleState {
    bool hover = false, pressed = false, focus = false, disabled = false, selected = false;
    Motion const* lastMotion = nullptr;
};

inline constexpr uint8_t kTrackHover = 1u << 0;
inline constexpr uint8_t kTrackPressed = 1u << 1;
inline constexpr uint8_t kTrackFocus = 1u << 2;
inline constexpr uint8_t kTrackDisabled = 1u << 3;
inline constexpr uint8_t kTrackAll = kTrackHover | kTrackPressed | kTrackFocus | kTrackDisabled;

/// Scale, offset and opacity of the merged look, on the `state` layer of
/// `moving`, with the motion of the topmost state that moves, or `settle`.
inline void MoveTo(xaml::UIElement const& moving, StyleDef const& style, StyleState& state) {
    bool quiet = false, system = false;
    auto look = Merged(style, state.selected, state.hover, state.pressed, state.focus, state.disabled, quiet, system);
    double ox = look.offsetX.value_or(0), oy = look.offsetY.value_or(0);
    double sx = look.scaleX.value_or(1), sy = look.scaleY.value_or(1);
    double op = look.opacity.value_or(1);
    if (!ExistingLayers(moving) && ox == 0 && oy == 0 && sx == 1 && sy == 1 && op == 1) return;
    Motion const* motion = nullptr;
    std::vector<std::optional<Look> const*> order{&style.disabled, &style.focus, &style.pressed, &style.hover, &style.selected};
    std::vector<bool> active{state.disabled, state.focus, state.pressed, state.hover, state.selected};
    for (size_t i = 0; i < order.size(); ++i)
        if (active[i] && *order[i] && (*order[i])->motion) {
            motion = (*order[i])->motion;
            break;
        }
    if (motion) state.lastMotion = motion;
    else motion = style.settle ? style.settle : state.lastMotion;
    LayerTo(moving, "state", ox, oy, sx, sy, op, motion);
}

/// Follow only the pointer, key, focus, and enabled events indicated by `mask`
/// on `control`, calling `changed`.
inline void TrackState(xaml::UIElement const& control, std::shared_ptr<StyleState> state, std::function<void()> changed, uint8_t mask = kTrackAll) {
    if (mask == 0) return;
    auto set = [state, changed](bool StyleState::* member, bool value) {
        if (state.get()->*member == value) return;
        state.get()->*member = value;
        changed();
    };
    using PointerHandler = xaml::Input::PointerEventHandler;
    if (mask & (kTrackHover | kTrackPressed)) {
        if (mask & kTrackHover) {
            control.AddHandler(xaml::UIElement::PointerEnteredEvent(), winrt::box_value(PointerHandler([set](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
                if (args.Pointer().PointerDeviceType() == PointerKind::Mouse) set(&StyleState::hover, true);
            })), true);
        }
        control.AddHandler(xaml::UIElement::PointerExitedEvent(), winrt::box_value(PointerHandler([set, mask](auto&&, auto&&) {
            if (mask & kTrackHover) set(&StyleState::hover, false);
            if (mask & kTrackPressed) set(&StyleState::pressed, false);
        })), true);
        control.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(PointerHandler([set, mask](auto&&, auto&&) {
            if (mask & kTrackHover) set(&StyleState::hover, false);
            if (mask & kTrackPressed) set(&StyleState::pressed, false);
        })), true);
        if (auto fe = control.try_as<xaml::FrameworkElement>()) {
            fe.Unloaded([set, mask](auto&&, auto&&) {
                if (mask & kTrackHover) set(&StyleState::hover, false);
                if (mask & kTrackPressed) set(&StyleState::pressed, false);
            });
        }
    }
    if (mask & kTrackPressed) {
        control.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(PointerHandler([set](auto&&, auto&&) { set(&StyleState::pressed, true); })), true);
        control.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(PointerHandler([set](auto&&, auto&&) { set(&StyleState::pressed, false); })), true);
        control.AddHandler(xaml::UIElement::PointerCaptureLostEvent(), winrt::box_value(PointerHandler([set](auto&&, auto&&) { set(&StyleState::pressed, false); })), true);
        using KeyHandler = xaml::Input::KeyEventHandler;
        control.AddHandler(xaml::UIElement::KeyDownEvent(), winrt::box_value(KeyHandler([set](auto&&, xaml::Input::KeyRoutedEventArgs const& args) {
            auto key = args.Key();
            if (key == winrt::Windows::System::VirtualKey::Space || key == winrt::Windows::System::VirtualKey::Enter) set(&StyleState::pressed, true);
        })), true);
        control.AddHandler(xaml::UIElement::KeyUpEvent(), winrt::box_value(KeyHandler([set](auto&&, auto&&) { set(&StyleState::pressed, false); })), true);
    }
    if (mask & kTrackFocus) {
        control.GotFocus([set, weak = winrt::make_weak(control)](auto&&, auto&&) {
            auto element = weak.get();
            auto focusable = element ? element.try_as<controls::Control>() : nullptr;
            set(&StyleState::focus, focusable && focusable.FocusState() == xaml::FocusState::Keyboard);
        });
        control.LostFocus([set](auto&&, auto&&) { set(&StyleState::focus, false); });
    }
    if (mask & (kTrackDisabled | kTrackHover | kTrackPressed)) {
        if (auto control2 = control.try_as<controls::Control>())
            control2.IsEnabledChanged([set, mask, weak = winrt::make_weak(control2)](auto&&, auto&&) {
                if (auto element = weak.get()) {
                    bool enabled = element.IsEnabled();
                    if (!enabled) {
                        if (mask & kTrackHover) set(&StyleState::hover, false);
                        if (mask & kTrackPressed) set(&StyleState::pressed, false);
                    }
                    if (mask & kTrackDisabled) set(&StyleState::disabled, !enabled);
                }
            });
    }
}

/// The lightweight resources of a styled button for `prefix` (`Button`):
/// background, foreground and border in each state that differs from the
/// platform's.
inline std::vector<std::pair<std::wstring, Paint>> ButtonResources(StyleDef const& style, std::wstring const& prefix) {
    std::vector<std::pair<std::wstring, Paint>> entries;
    struct State {
        wchar_t const* suffix;
        bool hover, pressed, disabled;
    };
    for (auto const& state : {State{L"", false, false, false}, State{L"PointerOver", true, false, false}, State{L"Pressed", true, true, false},
             State{L"Disabled", false, false, true}}) {
        bool quiet = false, system = false;
        auto look = Merged(style, false, state.hover, state.pressed, false, state.disabled, quiet, system);
        // `system` keeps the platform look of this state; `none` shows the
        // resting look.
        if (system && state.suffix[0] != 0) continue;
        if (quiet) look = Merged(style, false, false, false, false, false, quiet, system);
        auto background = look.fill ? look.fill : look.background;
        auto foreground = look.foreground ? look.foreground : PairOf(background);
        if (background) entries.emplace_back(prefix + L"Background" + state.suffix, *background);
        if (foreground) entries.emplace_back(prefix + L"Foreground" + state.suffix, *foreground);
        if (look.border) entries.emplace_back(prefix + L"BorderBrush" + state.suffix, *look.border);
        else if (background) entries.emplace_back(prefix + L"BorderBrush" + state.suffix, Paint{"transparent"});
    }
    return entries;
}

}

namespace Styles {

/// Apply strictly per-theme (`Default`/`Dark` vs `Light`) lightweight styling
/// brushes to `element` without detached `<StaticResource>` evaluation. When a
/// runtime palette is bound, each semantic role allocates a dedicated live
/// per-slot brush via `B::MakeRoleBrush` so palette updates repaint immediately
/// with zero cross-theme bleed or shared-brush `BrushTransition` contention;
/// otherwise each theme resolves its own system brush color via
/// `B::LookupSystemBrushColor` with exact per-platform fallbacks.
inline void ApplyIsolatedThemeBrushes(xaml::FrameworkElement const& element, std::initializer_list<ThemedBrushSpec> specs) {
    if (!element || specs.size() == 0) return;
    std::vector<B::ThemeBrushPair> pairs;
    pairs.reserve(specs.size());
    winrt::Windows::UI::Color const clear{0, 0, 0, 0};
    for (auto const& spec : specs) {
        if (spec.role && std::string_view(spec.role) == "transparent") {
            pairs.push_back(B::ThemeBrushPair::Fixed(spec.key, clear, clear));
        } else if (B::hasRuntimePalette && spec.role) {
            pairs.push_back(B::ThemeBrushPair::LiveRole(spec.key, spec.role));
        } else {
            pairs.push_back(B::ThemeBrushPair::Fixed(
                spec.key,
                B::CachedSystemBrushColor(spec.systemKey, true, spec.darkFallback),
                B::CachedSystemBrushColor(spec.systemKey, false, spec.lightFallback)));
        }
    }
    B::ApplyThemeBrushMap(element, pairs);
}

/// A borderless button (or container supplying subtle button resources):
/// transparent at rest and when disabled, with strictly theme-isolated hover
/// and press fills in every theme.
inline void MakeSubtle(xaml::FrameworkElement const& element) {
    winrt::Windows::UI::Color const none{0, 0, 0, 0};
    winrt::Windows::UI::Color const overDark = kWinUI ? winrt::Windows::UI::Color{0x0F, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0x1E, 0xFF, 0xFF, 0xFF};
    winrt::Windows::UI::Color const overLight = kWinUI ? winrt::Windows::UI::Color{0x09, 0x00, 0x00, 0x00} : winrt::Windows::UI::Color{0x14, 0x00, 0x00, 0x00};
    winrt::Windows::UI::Color const pressedDark = kWinUI ? winrt::Windows::UI::Color{0x0A, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0x33, 0xFF, 0xFF, 0xFF};
    winrt::Windows::UI::Color const pressedLight = kWinUI ? winrt::Windows::UI::Color{0x06, 0x00, 0x00, 0x00} : winrt::Windows::UI::Color{0x28, 0x00, 0x00, 0x00};
    wchar_t const* overKey = kWinUI ? L"SubtleFillColorSecondaryBrush" : nullptr;
    wchar_t const* pressedKey = kWinUI ? L"SubtleFillColorTertiaryBrush" : nullptr;
    ApplyIsolatedThemeBrushes(element, {
        {L"ButtonBackground", "transparent", nullptr, none, none},
        {L"ButtonBackgroundPointerOver", "fill.subtle", overKey, overDark, overLight},
        {L"ButtonBackgroundPressed", "fill.strong", pressedKey, pressedDark, pressedLight},
        {L"ButtonBackgroundDisabled", "transparent", nullptr, none, none},
        {L"ButtonBorderBrush", "transparent", nullptr, none, none},
        {L"ButtonBorderBrushPointerOver", "transparent", nullptr, none, none},
        {L"ButtonBorderBrushPressed", "transparent", nullptr, none, none},
        {L"ButtonBorderBrushDisabled", "transparent", nullptr, none, none},
    });
}

/// A button whose text and icon use the critical color of the theme.
inline void MakeCritical(controls::Button const& button) {
    winrt::Windows::UI::Color const criticalDark{0xFF, 0xFF, 0x99, 0xA4};
    winrt::Windows::UI::Color const criticalLight{0xFF, 0xC4, 0x2B, 0x1C};
    ApplyIsolatedThemeBrushes(button, {
        {L"ButtonForeground", "status.error", Keys::Critical, criticalDark, criticalLight},
        {L"ButtonForegroundPointerOver", "status.error", Keys::Critical, criticalDark, criticalLight},
        {L"ButtonForegroundPressed", "status.error", Keys::Critical, criticalDark, criticalLight},
    });
}

}

// ---------------------------------------------------------------------------
// Shared elements, scroll effects and element decoration

namespace B {

/// Elements with a `hero` key: the last place of those that just left,
/// for the next one with the same key to grow from.
namespace Hero {
struct Departure {
    Win* win = nullptr;
    Rect rect{};
    xaml::UIElement element{nullptr};
    /// The leaving element, moved above the content while it fades.
    xaml::UIElement ghost{nullptr};
};
inline std::map<std::string, Departure> departed;

/// Where `element` lies in its window's content, without Bern's moves.
inline std::optional<Rect> PlaceIn(Win* win, xaml::UIElement const& element) {
    auto framework = element.try_as<xaml::FrameworkElement>();
    if (!win || !win->root || !framework || framework.ActualWidth() <= 0 || framework.ActualHeight() <= 0) return std::nullopt;
    try {
        auto origin = element.TransformToVisual(win->root).TransformPoint({0, 0});
        float3 translation{0, 0, 0};
        try {
            translation = element.Translation();
        } catch (winrt::hresult_error const&) {
        }
        // What it shows: a text stretched across a column is as wide as its
        // lines.
        auto shown = Unwrapped(element).DesiredSize();
        float w = static_cast<float>(framework.ActualWidth()), h = static_cast<float>(framework.ActualHeight());
        if (shown.Width > 0) w = (std::min)(w, shown.Width);
        if (shown.Height > 0) h = (std::min)(h, shown.Height);
        return Rect{origin.X - translation.x, origin.Y - translation.y, w, h};
    } catch (winrt::hresult_error const&) {
        return std::nullopt;
    }
}

inline void DropGhost(Departure& departure) {
    if (!departure.ghost || !departure.win || !departure.win->overlay) return;
    uint32_t index;
    if (departure.win->overlay.Children().IndexOf(departure.ghost, index)) departure.win->overlay.Children().RemoveAt(index);
    departure.ghost = nullptr;
}

/// `element` leaves: remember where it was. When it goes off its list, it
/// moves above the content at that place, to fade as the next one grows.
inline void Leave(std::string const& key, xaml::UIElement const& element, Win* win) {
    auto rect = PlaceIn(win, element);
    if (!rect) return;
    departed[key] = Departure{win, *rect, element, nullptr};
    if (!LeaveHookOf(element)) {
        auto hook = winrt::make_self<LeaveHook>();
        hook->leave = [key, element, win](std::function<void()> done) {
            done();
            auto found = departed.find(key);
            if (found == departed.end() || found->second.element != element || !win->overlay) return;
            auto framework = element.as<xaml::FrameworkElement>();
            framework.Width(found->second.rect.Width);
            framework.Height(found->second.rect.Height);
            controls::Canvas::SetLeft(element, found->second.rect.X);
            controls::Canvas::SetTop(element, found->second.rect.Y);
            element.IsHitTestVisible(false);
            win->overlay.Children().Append(element);
            found->second.ghost = element;
        };
        element.as<xaml::FrameworkElement>().Resources().Insert(winrt::box_value(L"bern.leave"), hook.as<IInspectable>());
    }
    // Nothing took its place: the copy goes.
    Host::After(std::chrono::milliseconds(400), [key, element] {
        auto found = departed.find(key);
        if (found == departed.end() || found->second.element != element) return;
        DropGhost(found->second);
        departed.erase(found);
    });
}

/// The new element grows from the old one's place and size while the old
/// one's copy moves along and fades out: one spring drives both.
inline void Grow(xaml::UIElement const& element, Departure from, Motion const* motion) {
    auto to = PlaceIn(from.win, element);
    if (!to || Reduced()) {
        DropGhost(from);
        return;
    }
    auto a = from.rect;
    double dx = a.X + a.Width / 2 - (to->X + to->Width / 2);
    double dy = a.Y + a.Height / 2 - (to->Y + to->Height / 2);
    double sx = a.Width / to->Width, sy = a.Height / to->Height;
    auto layer = LayersOf(element)->Get("hero");
    auto ghost = from.ghost;
    auto progress = Spring::Make(0, [layer, ghost, dx, dy, sx, sy](double t) {
        double u = 1 - t;
        layer->x->Set(dx * u);
        layer->y->Set(dy * u);
        layer->sx->Set(1 + (sx - 1) * u);
        layer->sy->Set(1 + (sy - 1) * u);
        if (ghost) {
            layer->opacity->Set((std::clamp)(t, 0.0, 1.0));
            auto framework = ghost.as<xaml::FrameworkElement>();
            ghost.CenterPoint(float3{static_cast<float>(framework.Width() / 2), static_cast<float>(framework.Height() / 2), 0});
            ghost.Translation(float3{static_cast<float>(-dx * t), static_cast<float>(-dy * t), 0});
            ghost.Scale(float3{static_cast<float>(1 + (1 / sx - 1) * t), static_cast<float>(1 + (1 / sy - 1) * t), 1});
            ghost.Opacity((std::clamp)(1 - t, 0.0, 1.0));
        }
    });
    progress->apply(0);
    auto win = from.win;
    progress->To(1, motion, [progress, ghost, win] {
        Departure gone{win, {}, nullptr, ghost};
        DropGhost(gone);
    });
}

/// `element` with `key` mounted: once laid out, grow from a departure.
inline void Enter(std::string const& key, xaml::UIElement const& element, Win* win, Motion const* motion) {
    auto framework = element.as<xaml::FrameworkElement>();
    auto token = std::make_shared<winrt::event_token>();
    *token = framework.SizeChanged([key, weak = winrt::make_weak(element), win, motion, token](auto&&, auto&&) {
        auto element = weak.get();
        if (!element) return;
        element.as<xaml::FrameworkElement>().SizeChanged(*token);
        auto found = departed.find(key);
        if (found == departed.end() || found->second.win != win || found->second.element == element) return;
        auto departure = found->second;
        departed.erase(found);
        Grow(element, departure, motion);
    });
}
}

/// The scroll view content is in: its viewer, axis, and the Composition
/// property set of its scrolling.
struct ScrollInfo {
    // Descendant event handlers keep this context; XAML owns the viewer.
    winrt::weak_ref<controls::ScrollViewer> viewer;
    bool horizontal = false;
    composition::CompositionPropertySet scrolling{nullptr};
    /// Rows of the lists inside, by key, for snapping and `position`.
    bool tracksItems = false;
    uint64_t nextItem = 0;
    std::map<uint64_t, std::pair<std::string, winrt::weak_ref<xaml::UIElement>>> items;
    /// Grids inside that build only the rows near the view: each builds
    /// the row of a key there and gives its element, or none.
    std::map<uint64_t, std::function<xaml::UIElement(std::string const&)>> reveal;
    uint64_t nextReveal = 0;
    /// Set while a scroll the view itself asked for is under way, so it is
    /// not taken for the person's.
    bool byCode = false;
    /// Set while pointer drag-scrolling owns the view, so `ViewChanged` keeps
    /// `browsing` active and does not snap mid-drag.
    bool dragging = false;
    /// Set when the scroll view declares `open_at` / `open_center`, requiring
    /// real first-frame item sizes before the one-shot initial jump runs.
    bool wantsInitialPosition = false;
};

inline void TrackScrollItem(std::shared_ptr<ScrollInfo> const& scroll, Scope& owner, std::string const& key, xaml::UIElement const& element) {
    if (!scroll->tracksItems) return;
    auto token = scroll->nextItem++;
    scroll->items.emplace(token, std::make_pair(key, winrt::make_weak(element)));
    owner.OnDispose([weak = std::weak_ptr<ScrollInfo>(scroll), token] {
        if (auto scroll = weak.lock()) scroll->items.erase(token);
    });
}

/// Scale and opacity by the distance of the element's center from the
/// middle of its scroll view: at the middle `scale` and full opacity; half
/// a viewport plus half its size away, plain size and `opacity`. A
/// Composition expression follows the scrolling.
inline void ScrollEffect(controls::Grid const& wrapper, std::shared_ptr<ScrollInfo> const& scroll, double scale, double opacity, double originX = 0.5, double originY = 0.5) {
    if (!scroll || Reduced()) return;
    auto viewer = scroll->viewer.get();
    if (!viewer) return;
    auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(wrapper);
    auto compositor = visual.Compositor();
    if (!scroll->scrolling) scroll->scrolling = xaml::Hosting::ElementCompositionPreview::GetScrollViewerManipulationPropertySet(viewer);
    auto props = compositor.CreatePropertySet();
    props.InsertScalar(L"center", 0);
    props.InsertScalar(L"port", 0);
    props.InsertScalar(L"reach", 1);
    std::wstring axis = scroll->horizontal ? L"X" : L"Y";
    std::wstring closeness = L"(1 - Min(1, Abs(props.center + scroll.Translation." + axis + L" - props.port / 2) / Max(1, props.reach)))";
    auto scaling = compositor.CreateExpressionAnimation(L"Vector3(1 + (" + std::to_wstring(scale) + L" - 1) * " + closeness + L", 1 + (" +
        std::to_wstring(scale) + L" - 1) * " + closeness + L", 1)");
    scaling.SetReferenceParameter(L"props", props);
    scaling.SetReferenceParameter(L"scroll", scroll->scrolling);
    auto fading = compositor.CreateExpressionAnimation(std::to_wstring(opacity) + L" + (1 - " + std::to_wstring(opacity) + L") * " + closeness);
    fading.SetReferenceParameter(L"props", props);
    fading.SetReferenceParameter(L"scroll", scroll->scrolling);
    visual.StartAnimation(L"Scale", scaling);
    visual.StartAnimation(L"Opacity", fading);
    bool horizontal = scroll->horizontal;
    auto weakWrapper = winrt::make_weak(wrapper);
    auto lastMetrics = std::make_shared<std::array<float, 5>>(std::array<float, 5>{-1.0f, -1.0f, -1.0f, -1.0f, -1.0f});
    auto update = [weak = weakWrapper, viewer = winrt::make_weak(viewer), props, visual, horizontal, originX, originY, lastMetrics] {
        auto element = weak.get();
        auto scroller = viewer.get();
        if (!element || !scroller || !element.IsLoaded() || element.Visibility() != xaml::Visibility::Visible || !scroller.Content()) return;
        try {
            auto content = scroller.Content().as<xaml::UIElement>();
            float w = static_cast<float>(element.ActualWidth()), h = static_cast<float>(element.ActualHeight());
            if (w <= 0 || h <= 0) return;
            auto at = element.TransformToVisual(content).TransformPoint({w / 2, h / 2});
            float port = static_cast<float>(horizontal ? scroller.ViewportWidth() : scroller.ViewportHeight());
            float center = horizontal ? at.X : at.Y;
            float reach = (port + (horizontal ? w : h)) / 2;
            if (std::abs((*lastMetrics)[0] - center) < 0.5f && std::abs((*lastMetrics)[1] - port) < 0.5f
                && std::abs((*lastMetrics)[2] - reach) < 0.5f && std::abs((*lastMetrics)[3] - w) < 0.5f
                && std::abs((*lastMetrics)[4] - h) < 0.5f)
                return;
            *lastMetrics = {center, port, reach, w, h};
            props.InsertScalar(L"center", center);
            props.InsertScalar(L"port", port);
            props.InsertScalar(L"reach", reach);
            visual.CenterPoint(float3{w * static_cast<float>(originX), h * static_cast<float>(originY), 0});
        } catch (winrt::hresult_error const&) {
        }
    };
    auto layoutToken = wrapper.LayoutUpdated([update](auto&&, auto&&) { update(); });
    Reactive::OnCleanup([weakWrapper, layoutToken] {
        if (auto element = weakWrapper.get()) element.LayoutUpdated(layoutToken);
    });
}

/// Direct2D's Gaussian blur as a Composition effect, without Win2D:
/// Composition takes any effect that describes itself to Direct2D. Its one
/// source is the parameter `backdrop`.
struct GaussianBlurEffect : winrt::implements<GaussianBlurEffect, winrt::Windows::Graphics::Effects::IGraphicsEffect,
        winrt::Windows::Graphics::Effects::IGraphicsEffectSource, ABI::Windows::Graphics::Effects::IGraphicsEffectD2D1Interop> {
    explicit GaussianBlurEffect(float deviation) : deviation(deviation) {}

    winrt::hstring Name() const { return name; }
    void Name(winrt::hstring const& value) { name = value; }

    IFACEMETHODIMP GetEffectId(GUID* id) override {
        *id = CLSID_D2D1GaussianBlur;
        return S_OK;
    }
    /// `Deviation` can change after the brush is made: a blur that follows
    /// state.
    IFACEMETHODIMP GetNamedPropertyMapping(LPCWSTR property, UINT* index, ABI::Windows::Graphics::Effects::GRAPHICS_EFFECT_PROPERTY_MAPPING* mapping) override {
        if (std::wstring_view(property) != L"Deviation") return E_INVALIDARG;
        *index = D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION;
        *mapping = ABI::Windows::Graphics::Effects::GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
        return S_OK;
    }
    IFACEMETHODIMP GetPropertyCount(UINT* count) override {
        *count = 3;
        return S_OK;
    }
    IFACEMETHODIMP GetProperty(UINT index, ABI::Windows::Foundation::IPropertyValue** value) override {
        winrt::Windows::Foundation::IInspectable boxed;
        switch (index) {
        case D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION: boxed = winrt::box_value(deviation); break;
        case D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION: boxed = winrt::box_value(uint32_t(D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED)); break;
        case D2D1_GAUSSIANBLUR_PROP_BORDER_MODE: boxed = winrt::box_value(uint32_t(D2D1_BORDER_MODE_SOFT)); break;
        default: return E_INVALIDARG;
        }
        *value = boxed.as<ABI::Windows::Foundation::IPropertyValue>().detach();
        return S_OK;
    }
    IFACEMETHODIMP GetSource(UINT index, ABI::Windows::Graphics::Effects::IGraphicsEffectSource** source) override {
        if (index != 0) return E_INVALIDARG;
        *source = backdrop.as<ABI::Windows::Graphics::Effects::IGraphicsEffectSource>().detach();
        return S_OK;
    }
    IFACEMETHODIMP GetSourceCount(UINT* count) override {
        *count = 1;
        return S_OK;
    }

private:
    float deviation;
    winrt::hstring name{L"Blur"};
    composition::CompositionEffectSourceParameter backdrop{L"backdrop"};
};

/// Shared `CompositionEffectFactory` per `Compositor`, so blur elements reuse
/// one compiled D2D Gaussian blur graph instead of compiling one per control.
inline composition::CompositionEffectFactory SharedBlurEffectFactory(composition::Compositor const& compositor) {
    struct Entry {
        composition::Compositor compositor{nullptr};
        composition::CompositionEffectFactory factory{nullptr};
    };
    static auto* cache = new std::vector<Entry>();
    for (auto const& entry : *cache) {
        if (entry.compositor == compositor) return entry.factory;
    }
    auto factory = compositor.CreateEffectFactory(winrt::make<GaussianBlurEffect>(0.0f), {L"Blur.Deviation"});
    if (cache->size() >= 4) cache->erase(cache->begin());
    cache->push_back(Entry{compositor, factory});
    return factory;
}

/// `blur`: what `element` draws, blurred with `radius` points and kept
/// inside its bounds and `corner`. Lazily creates its Composition backdrop
/// pipeline only when `radius > 0.01`, and detaches it once `radius` returns
/// to `<= 0.01` so unblurred elements hold zero backdrop surfaces.
struct BlurLayer : std::enable_shared_from_this<BlurLayer> {
    winrt::weak_ref<xaml::UIElement> element;
    double corner = 0.0;
    composition::CompositionEffectBrush brush{nullptr};
    composition::SpriteVisual sprite{nullptr};
    composition::CompositionRoundedRectangleGeometry shape{nullptr};
    winrt::event_token sizeToken{};
    bool attached = false;

    void EnsureAttached() {
        if (attached) return;
        auto target = element.get();
        if (!target) return;
        auto compositor = xaml::Hosting::ElementCompositionPreview::GetElementVisual(target).Compositor();
        brush = SharedBlurEffectFactory(compositor).CreateBrush();
        brush.SetSourceParameter(L"backdrop", compositor.CreateBackdropBrush());
        sprite = compositor.CreateSpriteVisual();
#if BERN_WINUI
        sprite.IsHitTestVisible(false);
#endif
        sprite.Brush(brush);
        sprite.IsVisible(true);
        shape = compositor.CreateRoundedRectangleGeometry();
        shape.CornerRadius(float2{float(corner), float(corner)});
        sprite.Clip(compositor.CreateGeometricClip(shape));
        if (auto fe = target.try_as<xaml::FrameworkElement>()) {
            float w = static_cast<float>(fe.ActualWidth());
            float h = static_cast<float>(fe.ActualHeight());
            if (w > 0.0f || h > 0.0f) {
                float2 size{w, h};
                sprite.Size(size);
                shape.Size(size);
            }
            sizeToken = fe.SizeChanged([weak = weak_from_this()](auto&&, xaml::SizeChangedEventArgs const& args) {
                auto self = weak.lock();
                if (!self || !self->sprite || !self->shape) return;
                float2 size{args.NewSize().Width, args.NewSize().Height};
                self->sprite.Size(size);
                self->shape.Size(size);
            });
        }
        xaml::Hosting::ElementCompositionPreview::SetElementChildVisual(target, sprite);
        attached = true;
    }

    void Detach() {
        if (!attached) return;
        attached = false;
        if (auto target = element.get()) {
            if (auto fe = target.try_as<xaml::FrameworkElement>(); fe && sizeToken.value != 0) {
                fe.SizeChanged(sizeToken);
                sizeToken = {};
            }
            xaml::Hosting::ElementCompositionPreview::SetElementChildVisual(target, nullptr);
        }
        if (sprite) {
            sprite.Brush(nullptr);
            sprite.Clip(nullptr);
            sprite = nullptr;
        }
        brush = nullptr;
        shape = nullptr;
    }

    void SetRadius(double radius) {
        if (radius > 0.01) {
            EnsureAttached();
            if (brush) brush.Properties().InsertScalar(L"Blur.Deviation", float(radius));
            if (sprite) sprite.IsVisible(true);
        } else {
            Detach();
        }
    }
};

inline std::shared_ptr<BlurLayer> Blur(xaml::UIElement const& element, double radius, double corner) {
    auto layer = std::make_shared<BlurLayer>();
    layer->element = winrt::make_weak(element);
    layer->corner = corner;
    if (radius > 0.01) layer->SetRadius(radius);
    Reactive::OnCleanup([layer] { layer->Detach(); });
    return layer;
}

/// A blur's radius that follows state, springing to each new value with
/// the element's motion; lazily attaches above `0.01` and detaches at zero so
/// unblurred rows hold no backdrop pipeline.
inline void FollowBlur(std::shared_ptr<BlurLayer> const& layer, Ctx const& ctx, Len const& radius, Motion const* motion) {
    BindLen(ctx, radius, motion, [layer](double now) {
        layer->SetRadius(now);
    });
}

/// `glow` on an element: its light, a sprite over it, and whether the
/// pointer is over the element.
struct GlowLight {
    winrt::weak_ref<xaml::FrameworkElement> element;
    composition::SpriteVisual sprite{nullptr};
    composition::CompositionRadialGradientBrush brush{nullptr};
    double radius = 1;
    bool lit = false;
};

/// Lights the glowing elements of `win` the pointer of `args` is over,
/// and darkens the others; without `args`, darkens them all. It goes by
/// where they are, so what lies on top of an element does not keep it dark.
inline void GlowAt(Win& win, xaml::Input::PointerRoutedEventArgs const* args) {
    std::erase_if(win.glows, [](auto const& glow) { return !glow->element.get(); });
    for (auto const& glow : win.glows) {
        auto element = glow->element.get();
        bool lit = false;
        if (args && element.IsLoaded() && element.Visibility() == xaml::Visibility::Visible) {
            auto at = args->GetCurrentPoint(element).Position();
            float width = float(element.ActualWidth()), height = float(element.ActualHeight());
            if (at.X >= 0 && at.Y >= 0 && at.X < width && at.Y < height) {
                lit = true;
                float radius = float(std::min(width, height) * glow->radius);
                glow->brush.EllipseCenter(float2{at.X, at.Y});
                glow->brush.EllipseRadius(float2{radius, radius});
            }
        }
        if (lit == glow->lit) continue;
        glow->lit = lit;
        auto fade = glow->sprite.Compositor().CreateScalarKeyFrameAnimation();
        fade.InsertKeyFrame(1.f, lit ? 1.f : 0.f);
        fade.Duration(std::chrono::milliseconds(180));
        glow->sprite.StartAnimation(L"Opacity", fade);
    }
}

/// Follows the pointer over the window's content for its glowing
/// elements: a mouse while it is over the window, a finger or pen while it
/// presses. The handlers hear events the content handles too, and handle
/// none.
inline void WatchGlows(Win& win) {
    if (win.glowsWatched || !win.root) return;
    win.glowsWatched = true;
    using PointerHandler = xaml::Input::PointerEventHandler;
    std::weak_ptr<bool> alive(win.life);
    Win* owner = &win;
    auto moved = [alive, owner](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        if (alive.expired()) return;
        bool over = args.Pointer().PointerDeviceType() == PointerKind::Mouse || args.Pointer().IsInContact();
        GlowAt(*owner, over ? &args : nullptr);
    };
    win.root.AddHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(PointerHandler(moved)), true);
    win.root.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(PointerHandler(moved)), true);
    auto lifted = [alive, owner](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        if (!alive.expired() && args.Pointer().PointerDeviceType() != PointerKind::Mouse) GlowAt(*owner, nullptr);
    };
    win.root.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(PointerHandler(lifted)), true);
    win.root.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(PointerHandler([alive, owner](auto&&, auto&&) {
        if (!alive.expired()) GlowAt(*owner, nullptr);
    })), true);
    // The content also hears the exits of its parts: only a pointer outside
    // it darkens everything.
    win.root.AddHandler(xaml::UIElement::PointerExitedEvent(), winrt::box_value(PointerHandler([alive, owner](auto&& sender, auto&& args) {
        auto content = sender.try_as<xaml::FrameworkElement>();
        if (alive.expired() || !content) return;
        auto at = args.GetCurrentPoint(content).Position();
        if (at.X >= 0 && at.Y >= 0 && at.X < content.ActualWidth() && at.Y < content.ActualHeight()) return;
        GlowAt(*owner, nullptr);
    })), true);
}

/// `glow`: a white light follows the pointer over `element`, `radius`
/// times its shorter side, `opacity` at the centre, a fifth of that at 55%
/// of the radius, none at the radius, inside `corner`; it fades in and out
/// in 0.18 s. Composition adds light to what lies beneath only through
/// effects, which need Win2D, so the light is laid over with plain
/// transparency.
inline void Glow(Win& win, xaml::UIElement const& element, double radius, double opacity, double corner) {
    auto compositor = xaml::Hosting::ElementCompositionPreview::GetElementVisual(element).Compositor();
    auto glow = std::make_shared<GlowLight>();
    glow->element = winrt::make_weak(element.as<xaml::FrameworkElement>());
    glow->radius = radius;
    glow->brush = compositor.CreateRadialGradientBrush();
    glow->brush.MappingMode(composition::CompositionMappingMode::Absolute);
    std::array<std::pair<float, double>, 3> stops{{{0.f, opacity}, {0.55f, opacity * 0.2}, {1.f, 0.0}}};
    for (auto const& [offset, alpha] : stops)
        glow->brush.ColorStops().Append(compositor.CreateColorGradientStop(offset, winrt::Windows::UI::Color{uint8_t(std::lround(alpha * 255)), 255, 255, 255}));
    glow->sprite = compositor.CreateSpriteVisual();
#if BERN_WINUI
    glow->sprite.IsHitTestVisible(false);
#endif
    glow->sprite.Brush(glow->brush);
    glow->sprite.Opacity(0);
    auto shape = compositor.CreateRoundedRectangleGeometry();
    shape.CornerRadius(float2{float(corner), float(corner)});
    glow->sprite.Clip(compositor.CreateGeometricClip(shape));
    xaml::Hosting::ElementCompositionPreview::SetElementChildVisual(element, glow->sprite);
    auto fe = element.as<xaml::FrameworkElement>();
    auto sizeToken = fe.SizeChanged([sprite = glow->sprite, shape](auto&&, xaml::SizeChangedEventArgs const& args) {
        float2 size{args.NewSize().Width, args.NewSize().Height};
        sprite.Size(size);
        shape.Size(size);
    });
    win.glows.push_back(glow);
    WatchGlows(win);
    Win* owner = &win;
    std::weak_ptr<bool> alive = win.life;
    Reactive::OnCleanup([owner, alive, glow, weakEl = winrt::make_weak(element), sizeToken] {
        if (auto target = weakEl.get()) {
            if (auto f = target.try_as<xaml::FrameworkElement>()) f.SizeChanged(sizeToken);
            xaml::Hosting::ElementCompositionPreview::SetElementChildVisual(target, nullptr);
        }
        if (glow->sprite) {
            glow->sprite.Brush(nullptr);
            glow->sprite.Clip(nullptr);
            glow->sprite = nullptr;
        }
        glow->brush = nullptr;
        if (!alive.expired()) {
            std::erase_if(owner->glows, [&](auto const& item) { return item == glow; });
        }
    });
}

/// `spin`: while `when` holds the element turns about its center, one
/// turn every `period` seconds, counterclockwise below zero; it stops
/// where it is, and stays still with reduced motion.
inline void Spin(xaml::UIElement const& element, Ctx const& ctx, Get when, double period) {
    struct State {
        double turn = 0;
        std::optional<std::chrono::steady_clock::time_point> last;
        winrt::event_token rendering{};
        bool running = false;
    };
    auto state = std::make_shared<State>();
    element.as<xaml::FrameworkElement>().SizeChanged([weak = winrt::make_weak(element)](auto&&, xaml::SizeChangedEventArgs const& args) {
        if (auto element = weak.get()) element.CenterPoint(float3{args.NewSize().Width / 2, args.NewSize().Height / 2, 0});
    });
    auto stop = [state] {
        if (!state->running) return;
        media::CompositionTarget::Rendering(state->rendering);
        bern::CompositorClock::Release();
        state->running = false;
        state->last.reset();
    };
    Reactive::Run([when, ctx, state, stop, period, weak = winrt::make_weak(element)] {
        bool on = R::Truthy(when(ctx)) && !Reduced();
        if (!on) return stop();
        if (state->running) return;
        state->running = true;
        bern::CompositorClock::Acquire();
        state->rendering = media::CompositionTarget::Rendering([state, period, weak](auto&&, auto&&) {
            auto now = std::chrono::steady_clock::now();
            if (state->last) {
                double seconds = std::chrono::duration<double>(now - *state->last).count();
                state->turn = std::fmod(state->turn + seconds / period + 1, 1.0);
                if (auto element = weak.get()) element.Rotation(static_cast<float>(state->turn * 360));
            }
            state->last = now;
        });
    });
    Reactive::OnCleanup(stop);
}

struct DecorateProps {
    Transition const* appear = nullptr;
    Transition const* disappear = nullptr;
    char const* hero = nullptr;
    Get heroKey;
    Motion const* heroMotion = nullptr;
    bool reveal = false;
    char const* appearance = nullptr;
    char const* tint = nullptr;
    Get nudge;
    Motion const* nudgeMotion = nullptr;
    /// `nudge_key`: a nudge each time the value changes; `nudge_scale` how
    /// large it grows.
    Get nudgeKey;
    std::optional<double> nudgeScale;
    /// `spin`: the element turns while this holds, one turn every
    /// `spin_period` seconds.
    Get spin;
    std::optional<double> spinPeriod;
    /// `glow`: the light's radius as a multiple of the shorter side, its
    /// opacity at the centre, and the element's corner.
    std::optional<double> glow;
    std::optional<double> glowOpacity;
    std::optional<double> glowCorner;
    /// `blur`: the radius, written or following state, the element's
    /// corner, and the motion a radius that follows state changes with.
    Len blur;
    std::optional<double> blurCorner;
    Motion const* blurMotion = nullptr;
    /// `opacity`: 0..1, written or following state with `animate`.
    Len opacity;
    Motion const* opacityMotion = nullptr;
    /// `appear_delay`: the entrance waits this much more, and plays on the
    /// first display too.
    std::optional<double> appearDelay;
    /// `reduce_motion`: the whole application runs with reduced motion
    /// while this holds and the element is shown.
    Get reduceMotion;
    std::optional<double> scrollScale;
    std::optional<double> scrollOpacity;
    /// The point of the element the scroll scale grows from, as fractions
    /// of its size; the center when not given.
    std::optional<double> scrollOriginX;
    std::optional<double> scrollOriginY;
    /// `idle_area`: a mouse resting over the element lets its window rest
    /// after these seconds; with areas on screen, resting elsewhere does
    /// not.
    std::optional<double> idleArea;
    /// `cursor_hidden`: hides the pointer cursor over the element while true.
    Get cursorHidden;
};

#if BERN_WINUI
/// Create a transparent WinUI 3 `InputCursor` from `BernHiddenCursorHandle()`.
/// Unlike `ProtectedCursor(nullptr)` (which clears the override and inherits
/// the default arrow), assigning this cursor hides the pointer through WinUI 3's
/// native cursor pipeline. Callers should store the returned cursor on a
/// view-scoped object rather than in a static global so it releases cleanly
/// before process teardown.
inline winrt::Microsoft::UI::Input::InputCursor BernCreateHiddenInputCursor() {
    namespace input = winrt::Microsoft::UI::Input;
    HCURSOR handle = ::bern::BernHiddenCursorHandle();
    if (!handle) return nullptr;
    try {
        auto factory = winrt::get_activation_factory<input::InputCursor, input::IInputCursorStaticsInterop>();
        input::InputCursor cursor{nullptr};
        if (SUCCEEDED(factory->CreateFromHCursor(
                handle,
                reinterpret_cast<input::IInputCursor**>(winrt::put_abi(cursor))))) {
            return cursor;
        }
    } catch (winrt::hresult_error const&) {
    }
    return nullptr;
}
#endif

struct HiddenCursorHook : winrt::implements<HiddenCursorHook, IInspectable> {
    bool hidden = false;
    bool hovered = false;
    uint64_t setCursorToken = 0;
    DWORD hookThreadId = 0;
    HWND rootHwnd = nullptr;
    winrt::weak_ref<xaml::UIElement> elementWeak;
#if BERN_WINUI
    bool hasSavedCursor = false;
    winrt::Microsoft::UI::Input::InputCursor savedCursor{nullptr};
    winrt::Microsoft::UI::Input::InputCursor hiddenCursor{nullptr};
#endif

    ~HiddenCursorHook() {
        UnregisterProbe();
    }

    void UnregisterProbe() {
        if (setCursorToken != 0 && hookThreadId == ::GetCurrentThreadId()) {
            ::bern::BernUnregisterHiddenCursorProbe(setCursorToken);
            setCursorToken = 0;
            hookThreadId = 0;
        }
    }

    static bool HasBlockingPopup(xaml::UIElement const& element) {
        if (!element) return false;
        auto xr = element.XamlRoot();
        if (!xr) return false;
        for (auto const& popup : media::VisualTreeHelper::GetOpenPopupsForXamlRoot(xr)) {
            if (!popup || !popup.IsOpen()) continue;
            auto child = popup.Child();
            if (!child) continue;
            if (child.try_as<controls::ToolTip>()) continue;
            if (child.IsHitTestVisible()) return true;
        }
        return false;
    }

    void SyncProbe() {
        if (hidden && hovered) {
            if (setCursorToken == 0) {
                auto weak = get_weak();
                hookThreadId = ::GetCurrentThreadId();
                setCursorToken = ::bern::BernRegisterHiddenCursorProbe(rootHwnd, [weak](HWND) {
                    if (auto self = weak.get()) {
                        if (!self->hidden || !self->hovered) return false;
                        if (auto el = self->elementWeak.get()) {
                            return !HasBlockingPopup(el);
                        }
                    }
                    return false;
                });
            }
        } else {
            UnregisterProbe();
        }
    }
};

inline winrt::com_ptr<HiddenCursorHook> ExistingHiddenCursor(xaml::UIElement const& element) {
    auto framework = element.try_as<xaml::FrameworkElement>();
    if (!framework) return nullptr;
    auto resources = framework.Resources();
    auto key = winrt::box_value(L"bern.cursorHidden");
    if (!resources.HasKey(key)) return nullptr;
    return winrt::get_self<HiddenCursorHook>(resources.Lookup(key))->get_strong();
}

/// Hide or restore the OS pointer cursor while hovering over `element`.
/// Leaves `element`'s cursor and pointer handlers untouched when `hidden` is
/// false, `installHoverTracker` is false, and no hook was previously installed.
inline void ApplyHiddenCursor(
    xaml::UIElement const& element,
    bool hidden,
    bool installHoverTracker = false,
    HWND rootHwnd = nullptr
) {
    if (!element) return;
    auto hook = ExistingHiddenCursor(element);
    if (!hook) {
        if (!hidden && !installHoverTracker) return;
        auto framework = element.try_as<xaml::FrameworkElement>();
        if (!framework) {
            if (hidden) BernApplyNativeHiddenCursor();
            return;
        }
        hook = winrt::make_self<HiddenCursorHook>();
        hook->elementWeak = winrt::make_weak(element);
        framework.Resources().Insert(winrt::box_value(L"bern.cursorHidden"), hook.as<IInspectable>());
        using PointerHandler = xaml::Input::PointerEventHandler;
        auto weak = hook->get_weak();
        auto applyIfHidden = [weak](auto&&, auto&&) {
            if (auto self = weak.get()) {
                self->hovered = true;
                self->SyncProbe();
                if (self->hidden) BernApplyNativeHiddenCursor();
            }
        };
        element.AddHandler(xaml::UIElement::PointerEnteredEvent(), winrt::box_value(PointerHandler(applyIfHidden)), true);
        element.AddHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(PointerHandler(applyIfHidden)), true);
        element.AddHandler(xaml::UIElement::PointerExitedEvent(), winrt::box_value(PointerHandler([weak](auto&&, auto&&) {
            if (auto self = weak.get()) {
                bool wasHovered = self->hovered;
                self->hovered = false;
                self->SyncProbe();
                if (wasHovered && self->hidden) ::SetCursor(::LoadCursorW(nullptr, IDC_ARROW));
            }
        })), true);
        framework.Unloaded([weak](auto&&, auto&&) {
            if (auto self = weak.get()) {
                bool wasHovered = self->hovered;
                self->hovered = false;
                self->SyncProbe();
                if (wasHovered && self->hidden) ::SetCursor(::LoadCursorW(nullptr, IDC_ARROW));
            }
        });
    }
    bool wasHidden = hook->hidden;
    if (rootHwnd && hook->rootHwnd != rootHwnd) {
        hook->rootHwnd = rootHwnd;
        if (hook->setCursorToken != 0) {
            hook->UnregisterProbe();
        }
    }
    hook->hidden = hidden;
    hook->SyncProbe();
#if BERN_WINUI
    bool restoredCustomCursor = false;
    if (auto prot = element.try_as<xaml::IUIElementProtected>()) {
        if (hidden) {
            if (!hook->hasSavedCursor) {
                hook->savedCursor = prot.ProtectedCursor();
                hook->hasSavedCursor = true;
            }
            if (!hook->hiddenCursor) {
                hook->hiddenCursor = BernCreateHiddenInputCursor();
            }
            if (hook->hiddenCursor) {
                prot.ProtectedCursor(hook->hiddenCursor);
            }
        } else if (hook->hasSavedCursor) {
            restoredCustomCursor = static_cast<bool>(hook->savedCursor);
            prot.ProtectedCursor(hook->savedCursor);
            hook->savedCursor = nullptr;
            hook->hasSavedCursor = false;
        }
    }
#endif
    if (hook->hovered && hidden != wasHidden) {
        if (hidden) {
            BernApplyNativeHiddenCursor();
        } else {
#if BERN_WINUI
            if (!restoredCustomCursor) ::SetCursor(::LoadCursorW(nullptr, IDC_ARROW));
#else
            ::SetCursor(::LoadCursorW(nullptr, IDC_ARROW));
#endif
        }
    }
}

/// `idle_area`: while `area` is on screen, a mouse lets the window rest
/// only over it or another area, after `seconds`. Areas coming and going
/// start the count again, as input does.
inline void WatchIdleArea(Win& win, xaml::UIElement const& area, double seconds) {
    win.idleAreas.emplace_back(winrt::make_weak(area), seconds);
    std::weak_ptr<bool> alive(win.life);
    Win* owner = &win;
    // Once the change is in place, not while elements are built or taken
    // down.
    auto changed = [alive, owner] {
        Host::Post([alive, owner] {
            if (!alive.expired() && owner->idleRest) owner->idleRest();
        });
    };
    changed();
    if (auto framework = area.try_as<xaml::FrameworkElement>()) {
        framework.Loaded([changed](auto&&, auto&&) { changed(); });
        framework.Unloaded([changed](auto&&, auto&&) { changed(); });
    }
    Reactive::OnCleanup([alive, owner, gone = winrt::make_weak(area), changed] {
        if (alive.expired()) return;
        auto element = gone.get();
        std::erase_if(owner->idleAreas, [&](auto const& entry) {
            auto area = entry.first.get();
            return !area || area == element;
        });
        changed();
    });
}

inline xaml::ElementTheme ThemeNamed(std::string_view name) {
    if (name == "dark") return xaml::ElementTheme::Dark;
    if (name == "light") return xaml::ElementTheme::Light;
    return xaml::ElementTheme::Default;
}

/// Exclusive UI-thread lease pool for `TintBrushes()` overrides.
/// WinUI 3 forbids inserting the same `SolidColorBrush` instance into two live
/// `ResourceDictionary` owners simultaneously (which throws `0xc000027b` when a
/// newly mounted element collides with a previous element awaiting
/// `DeferredDispose`). Boxed string keys are value types shared process-wide,
/// while each `TintBrushSet` is exclusively leased to at most one live
/// `FrameworkElement` at a time: theme listeners detach on `OnImmediateCleanup`,
/// while brushes are removed and returned to the bounded free pool only once
/// `OnCleanup` runs and the element has left the live visual tree.
struct TintBrushSet {
    uint64_t themeTickSeen = UINT64_MAX;
    std::optional<uint32_t> lastArgb;
    bool lastDark = false;
    std::vector<media::SolidColorBrush> brushes;
};

inline constexpr size_t kMaxPooledTintBrushSets = 3;

inline std::vector<IInspectable>& TintBrushKeys() {
    static auto* keys = new std::vector<IInspectable>();
    return *keys;
}

inline std::vector<IInspectable> const& EnsureTintBrushKeys() {
    auto& keys = TintBrushKeys();
    auto const& entries = TintBrushes();
    if (keys.size() != entries.size()) {
        keys.clear();
        keys.reserve(entries.size());
        for (auto const& entry : entries) keys.push_back(winrt::box_value(entry.key));
    }
    return keys;
}

inline std::vector<std::shared_ptr<TintBrushSet>>& TintBrushFreePool() {
    static auto* pool = new std::vector<std::shared_ptr<TintBrushSet>>();
    return *pool;
}

inline void ClearTintBrushCache() {
    TintBrushFreePool().clear();
    TintBrushKeys().clear();
}

inline void ApplyTintBrushColors(TintBrushSet& set, winrt::Windows::UI::Color color, uint32_t argb, bool dark, uint64_t tick, bool resolved) {
    auto const& entries = TintBrushes();
    if (resolved) set.themeTickSeen = tick;
    else set.themeTickSeen = (std::numeric_limits<uint64_t>::max)();
    if (set.lastArgb && *set.lastArgb == argb && set.lastDark == dark) return;
    set.lastArgb = argb;
    set.lastDark = dark;
    uint32_t rgb = argb & 0x00FFFFFFu;
    for (size_t i = 0; i < entries.size() && i < set.brushes.size(); ++i) {
        auto const& entry = entries[i];
        auto step = dark ? entry.dark : entry.light;
        set.brushes[i].Color(entry.on ? OnAccent(rgb)
            : entry.selectedText ? SelectedTextHighlight(rgb)
            : (step == 0 ? color : Shade(rgb, step)));
    }
}

inline void UpdateTintBrushSet(TintBrushSet& set, Win* win, bool dark, char const* tintRole) {
    uint64_t tick = themeTick.Peek();
    bool resolved = false;
    auto color = ColorOf(win, dark, Paint(tintRole), 1, &resolved);
    uint32_t rgb = (uint32_t(color.R) << 16) | (uint32_t(color.G) << 8) | color.B;
    uint32_t argb = (uint32_t(color.A) << 24) | rgb;
    ApplyTintBrushColors(set, color, argb, dark, tick, resolved);
}

inline std::shared_ptr<TintBrushSet> AcquireTintBrushSet(Win* win, bool dark, char const* tintRole) {
    EnsureTintBrushKeys();
    auto const& entries = TintBrushes();
    uint64_t tick = themeTick.Peek();
    bool resolved = false;
    auto color = ColorOf(win, dark, Paint(tintRole), 1, &resolved);
    uint32_t rgb = (uint32_t(color.R) << 16) | (uint32_t(color.G) << 8) | color.B;
    uint32_t argb = (uint32_t(color.A) << 24) | rgb;
    auto& pool = TintBrushFreePool();
    std::shared_ptr<TintBrushSet> set;
    for (auto it = pool.begin(); it != pool.end(); ++it) {
        if (*it && (*it)->brushes.size() == entries.size() && (*it)->lastArgb && *(*it)->lastArgb == argb && (*it)->lastDark == dark) {
            set = std::move(*it);
            pool.erase(it);
            if (resolved) set->themeTickSeen = tick;
            return set;
        }
    }
    while (!pool.empty()) {
        auto candidate = std::move(pool.back());
        pool.pop_back();
        if (candidate && candidate->brushes.size() == entries.size()) {
            set = std::move(candidate);
            break;
        }
    }
    if (!set) {
        set = std::make_shared<TintBrushSet>();
        set->brushes.reserve(entries.size());
        for (auto const& entry : entries) {
            media::SolidColorBrush brush;
            brush.Opacity(entry.opacity);
            set->brushes.push_back(std::move(brush));
        }
    }
    ApplyTintBrushColors(*set, color, argb, dark, tick, resolved);
    return set;
}

inline void ReleaseTintBrushSet(xaml::FrameworkElement const& fw, std::shared_ptr<TintBrushSet>& leased) {
    if (!leased) return;
    auto set = std::move(leased);
    bool detached = false;
    if (fw) {
        try {
            auto res = fw.Resources();
            auto const& keys = TintBrushKeys();
            for (auto const& k : keys) {
                if (res.HasKey(k)) res.Remove(k);
            }
            detached = true;
        } catch (winrt::hresult_error const&) {
            detached = false;
        }
    }
    if (detached) {
        auto& pool = TintBrushFreePool();
        if (pool.size() < kMaxPooledTintBrushSets) pool.push_back(std::move(set));
    }
}

/// The motion and appearance props any element takes, applied to the
/// element `build` makes: `appear` and `disappear` transitions, a `hero`
/// key, `reveal: hover`, `appearance`, `nudge`, following scroll with
/// `scroll_scale` and `scroll_opacity`, and `idle_area`.
inline void Decorate(Parent const& p, Ctx const& ctx, DecorateProps props, Build const& build) {
    if (props.reduceMotion) {
        auto token = nextReduceHolder++;
        auto reduce = props.reduceMotion;
        Reactive::Run([ctx, reduce, token] { reduceHolders[token] = R::Truthy(reduce(ctx)); });
        Reactive::OnImmediateCleanup([token] { reduceHolders.erase(token); });
    }
    // Elements inside this one enter with it, not on their own; a
    // staggering container's clock is only for its direct children.
    bool animated = Structure::entering;
    auto* pageAppears = Structure::pageAppearCapture;
    auto clock = ctx.clock;
    Ctx inner = ctx;
    inner.clock = nullptr;
    if (props.appearance) inner.appearance = props.appearance;
    controls::Grid holder;
    Parent target = Parent::Of(holder);
    target.isList = p.isList;
    target.fillRows = p.fillRows;
    target.flow = p.flow;
    target.window = p.window;
    {
        Structure::Scope quiet(false);
        Structure::PageAppearScope stopCapture(nullptr);
        build(target, inner);
    }
    std::vector<xaml::UIElement> made;
    for (auto child : holder.Children()) made.push_back(child);
    holder.Children().Clear();
    for (auto const& element : made) {
        if (props.appearance)
            if (auto framework = element.try_as<xaml::FrameworkElement>()) framework.RequestedTheme(ThemeNamed(props.appearance));
        if (props.tint) {
            if (auto framework = element.try_as<xaml::FrameworkElement>()) {
                char const* tintRole = props.tint;
                bool forcedDark = props.appearance && std::string_view(props.appearance) == "dark";
                bool forcedLight = props.appearance && std::string_view(props.appearance) == "light";
                bool forced = forcedDark || forcedLight;
                Win* win = ctx.win;
                std::weak_ptr<bool> alive = win ? std::weak_ptr<bool>(win->life) : std::weak_ptr<bool>();
                auto weakFramework = winrt::make_weak(framework);
                struct TintLeaseState {
                    std::shared_ptr<TintBrushSet> leased;
                    bool silenced = false;
                    bool released = false;
                    winrt::event_token themeToken{};
                    winrt::event_token loadedToken{};
                };
                auto state = std::make_shared<TintLeaseState>();
                auto refresh = [weakFramework, state, tintRole, forced, forcedDark, win, alive] {
                    if (state->silenced || state->released) return;
                    auto fw = weakFramework.get();
                    if (!fw) return;
                    Win* liveWin = (win && !alive.expired()) ? win : nullptr;
                    bool dark = forced ? forcedDark : IsDark(fw);
                    if (!state->leased) {
                        auto next = AcquireTintBrushSet(liveWin, dark, tintRole);
                        auto const& keys = EnsureTintBrushKeys();
                        try {
                            auto res = fw.Resources();
                            for (size_t i = 0; i < keys.size() && i < next->brushes.size(); ++i) {
                                res.Insert(keys[i], next->brushes[i]);
                            }
                            state->leased = std::move(next);
                        } catch (winrt::hresult_error const&) {
                            try {
                                auto res = fw.Resources();
                                for (auto const& k : keys) {
                                    if (res.HasKey(k)) res.Remove(k);
                                }
                            } catch (winrt::hresult_error const&) {
                            }
                        }
                    } else {
                        UpdateTintBrushSet(*state->leased, liveWin, dark, tintRole);
                    }
                };
                Reactive::Run([refresh] {
                    themeTick.Get();
                    refresh();
                });
                if (!forced) state->themeToken = framework.ActualThemeChanged([refresh](auto&&, auto&&) { refresh(); });
                state->loadedToken = framework.Loaded([refresh](auto&&, auto&&) { refresh(); });
                auto stopListeners = [weakFramework, state] {
                    if (state->silenced) return;
                    state->silenced = true;
                    if (auto fw = weakFramework.get()) {
                        if (state->themeToken.value) {
                            fw.ActualThemeChanged(state->themeToken);
                            state->themeToken = {};
                        }
                        if (state->loadedToken.value) {
                            fw.Loaded(state->loadedToken);
                            state->loadedToken = {};
                        }
                    }
                };
                Reactive::OnImmediateCleanup(stopListeners);
                Reactive::OnCleanup([weakFramework, state, stopListeners] {
                    stopListeners();
                    if (state->released) return;
                    auto fw = weakFramework.get();
                    if (!fw) {
                        state->released = true;
                        state->leased.reset();
                        return;
                    }
                    if (!fw.XamlRoot() || !fw.IsLoaded()) {
                        state->released = true;
                        ReleaseTintBrushSet(fw, state->leased);
                        return;
                    }
                    // Still in the live visual tree (playing a `disappear`
                    // transition): keep its brushes until removal triggers
                    // `Unloaded`, while never returning them to the pool early.
                    auto unloadToken = std::make_shared<winrt::event_token>();
                    *unloadToken = fw.Unloaded([weakFramework, state, unloadToken](auto&&, auto&&) {
                        if (state->released) return;
                        state->released = true;
                        if (auto el = weakFramework.get()) {
                            if (unloadToken->value) {
                                el.Unloaded(*unloadToken);
                                *unloadToken = {};
                            }
                            ReleaseTintBrushSet(el, state->leased);
                        } else {
                            state->leased.reset();
                        }
                    });
                });
            }
        }
        xaml::UIElement shown = element;
        if (props.opacity.Given()) {
            shown = Wrap(shown);
            BindLen(ctx, props.opacity, props.opacityMotion, [weak = winrt::make_weak(shown)](double value) {
                if (auto target = weak.get()) target.Opacity((std::clamp)(value, 0.0, 1.0));
            });
        }
        if ((props.scrollScale || props.scrollOpacity) && ctx.scroll) {
            auto wrapper = Wrap(shown);
            ScrollEffect(wrapper, ctx.scroll, props.scrollScale.value_or(1), props.scrollOpacity.value_or(1),
                props.scrollOriginX.value_or(0.5), props.scrollOriginY.value_or(0.5));
            shown = wrapper;
        }
        // Turning goes on a wrapper of its own, inside the one other motion
        // moves and scales.
        if (props.spin) {
            shown = Wrap(shown);
            Spin(shown, ctx, props.spin, props.spinPeriod.value_or(1));
        }
        // A wrapper of its own for each: a Composition sprite over the
        // element, the light outside the blur and the turning, so it stays
        // sharp and under the pointer.
        if (props.blur.Given()) {
            shown = Wrap(shown);
            auto layer = Blur(shown, props.blur.fixed.value_or(0), props.blurCorner.value_or(0));
            if (props.blur.bound) FollowBlur(layer, ctx, props.blur, props.blurMotion);
        }
        if (props.glow && ctx.win) {
            shown = Wrap(shown);
            Glow(*ctx.win, shown, *props.glow, props.glowOpacity.value_or(0.4), props.glowCorner.value_or(0));
        }
        // What moves goes on a wrapper of its own: the one that follows
        // scrolling belongs to its Composition expressions.
        bool moves = props.appear || props.disappear || props.hero || props.nudge || props.nudgeKey || props.reveal || props.scrollScale ||
            props.scrollOpacity;
        if (moves) shown = Wrap(shown);
        p.Add(shown);
        if (props.idleArea && ctx.win) WatchIdleArea(*ctx.win, shown, *props.idleArea);
        if (props.cursorHidden) {
            auto hidden = props.cursorHidden;
            auto weak = winrt::make_weak(shown);
            Reactive::Run([hidden, ctx, weak] {
                bool hide = R::Truthy(hidden(ctx));
                HWND rootHwnd = ctx.win ? ctx.win->hwnd : nullptr;
                if (auto target = weak.get()) ApplyHiddenCursor(target, hide, true, rootHwnd);
            });
            Reactive::OnCleanup([weak] {
                if (auto target = weak.get()) ApplyHiddenCursor(target, false);
            });
        }
        // With a delay the entrance plays on the first display too.
        if (props.appear) {
            if (pageAppears && !clock && !props.appearDelay && pageAppears->size() < 4)
                pageAppears->push_back(Structure::PageAppearTarget{winrt::make_weak(shown), *props.appear});
            if (animated || (clock && clock->play) || props.appearDelay)
                PlayTransition(shown, *props.appear, true, nullptr, (clock && clock->play ? Turn(clock) : 0) + props.appearDelay.value_or(0));
        }
        if (props.disappear) {
            auto hook = winrt::make_self<LeaveHook>();
            auto transition = *props.disappear;
            hook->leave = [weak = winrt::make_weak(shown), transition](std::function<void()> done) {
                auto element = weak.get();
                if (!element) return done();
                element.IsHitTestVisible(false);
                PlayTransition(element, transition, false, done);
            };
            shown.as<xaml::FrameworkElement>().Resources().Insert(winrt::box_value(L"bern.leave"), hook.as<IInspectable>());
        }
        if (props.hero && ctx.win) {
            std::string key = props.hero;
            if (props.heroKey) key += "-" + R::KeyText(Reactive::Untrack([&] { return props.heroKey(ctx); }));
            Hero::Enter(key, shown, ctx.win, props.heroMotion);
            std::weak_ptr<bool> alive = ctx.win->life;
            Reactive::OnImmediateCleanup([key, weak = winrt::make_weak(shown), win = ctx.win, alive] {
                if (alive.expired() || win->closed) return;
                if (auto element = weak.get()) Hero::Leave(key, element, win);
            });
        }
        if (props.nudgeKey) {
            auto key = props.nudgeKey;
            auto motion = props.nudgeMotion;
            double scale = props.nudgeScale.value_or(1.06);
            auto before = std::make_shared<Value>(Reactive::Untrack([&] { return key(ctx); }));
            Reactive::Run([key, ctx, before, motion, scale, weak = winrt::make_weak(shown)] {
                auto now = key(ctx);
                if (!(now == *before))
                    if (auto element = weak.get()) Reactive::Untrack([&] {
                        NudgeOnce(element, motion, scale);
                        return 0;
                    });
                *before = now;
            });
        }
        if (props.nudge) {
            auto when = props.nudge;
            auto motion = props.nudgeMotion;
            double scale = props.nudgeScale.value_or(1.06);
            auto before = std::make_shared<bool>(Reactive::Untrack([&] { return R::Truthy(when(ctx)); }));
            Reactive::Run([when, ctx, before, motion, scale, weak = winrt::make_weak(shown)] {
                bool now = R::Truthy(when(ctx));
                if (now && !*before)
                    if (auto element = weak.get()) Reactive::Untrack([&] {
                        NudgeOnce(element, motion, scale);
                        return 0;
                    });
                *before = now;
            });
        }
        if (props.reveal && p.panel) {
            // Shown while the pointer is over the container, or the
            // element has the keyboard focus.
            LayersOf(shown)->Get("reveal")->opacity->Set(0);
            static Motion const fade{0.2, 1};
            auto state = std::make_shared<std::pair<bool, bool>>(false, false);
            auto weak = winrt::make_weak(shown);
            auto show = [weak, state] {
                if (auto element = weak.get()) LayerTo(element, "reveal", 0, 0, 1, 1, state->first || state->second ? 1 : 0, &fade);
            };
            using PointerHandler = xaml::Input::PointerEventHandler;
            p.panel.AddHandler(xaml::UIElement::PointerEnteredEvent(), winrt::box_value(PointerHandler([state, show](auto&&, auto&&) {
                state->first = true;
                show();
            })), true);
            p.panel.AddHandler(xaml::UIElement::PointerExitedEvent(), winrt::box_value(PointerHandler([state, show](auto&&, auto&&) {
                state->first = false;
                show();
            })), true);
            shown.GotFocus([state, show](auto&&, auto&&) {
                state->second = true;
                show();
            });
            shown.LostFocus([state, show](auto&&, auto&&) {
                state->second = false;
                show();
            });
        }
    }
}

// ---------------------------------------------------------------------------
// Rails

/// A strip that places each child at a fraction of its length, or between
/// two. Across the rail the children share one line, so it is as thick as
/// the thickest. Along it the rail asks for no length where one is given:
/// it takes the length it is placed with, which rows and columns give by
/// its role and a stack by its other layers. The rail takes no clicks; its
/// children do.
struct RailPanel : controls::PanelT<RailPanel> {
    bool vertical = false;
    /// Which point of an element sits at its fraction: 0 its start, 0.5
    /// its center, 1 its end.
    double anchor = 0.5;
    /// How far the scale runs past each end.
    double overhang = 0;
    struct Spot {
        winrt::weak_ref<xaml::UIElement> element;
        bool span = false;
        double at = 0, from = 0, to = 0;
    };
    std::vector<std::shared_ptr<Spot>> spots;

    std::shared_ptr<Spot> SpotOf(xaml::UIElement const& child) const {
        for (auto const& spot : spots)
            if (spot->element.get() == child) return spot;
        return nullptr;
    }

    static double Fraction(double value) { return (std::clamp)(std::isfinite(value) ? value : 0.0, 0.0, 1.0); }

    Size MeasureOverride(Size available) {
        float length = vertical ? available.Height : available.Width;
        float across = vertical ? available.Width : available.Height;
        float thickest = 0, longest = 0;
        for (auto child : Children()) {
            auto spot = SpotOf(child);
            float along = INFINITY;
            if (spot && spot->span && !std::isinf(length)) along = static_cast<float>(std::abs(Fraction(spot->to) - Fraction(spot->from)) * (length + 2 * overhang));
            child.Measure(vertical ? Size{across, along} : Size{along, across});
            auto desired = child.DesiredSize();
            thickest = (std::max)(thickest, vertical ? desired.Width : desired.Height);
            longest = (std::max)(longest, vertical ? desired.Height : desired.Width);
        }
        // Asking for the room it was offered would make a stack as large
        // as that room, a progress bar wider than the picture it is on.
        float main = std::isinf(length) ? longest : 0;
        return vertical ? Size{thickest, main} : Size{main, thickest};
    }

    Size ArrangeOverride(Size final) {
        // The scale: the rail's length and the overhang past both ends.
        float past = static_cast<float>(overhang);
        float length = (vertical ? final.Height : final.Width) + 2 * past;
        float across = vertical ? final.Width : final.Height;
        for (auto child : Children()) {
            auto spot = SpotOf(child);
            auto desired = child.DesiredSize();
            float size = vertical ? desired.Height : desired.Width;
            float start = 0;
            if (spot && spot->span) {
                double a = Fraction(spot->from), b = Fraction(spot->to);
                start = static_cast<float>((std::min)(a, b) * length) - past;
                size = static_cast<float>(std::abs(b - a) * length);
            } else if (spot) {
                start = static_cast<float>(Fraction(spot->at) * length - anchor * size) - past;
            }
            child.Arrange(vertical ? Rect{0, start, across, size} : Rect{start, 0, size, across});
        }
        return final;
    }
};

struct RailProps {
    char const* axis = nullptr;
    char const* anchor = nullptr;
    Len overhang;
};

inline void Rail(Parent const& p, Ctx const& ctx, RailProps props, Build const& children) {
    auto impl = winrt::make_self<RailPanel>();
    impl->vertical = props.axis && std::string_view(props.axis) == "vertical";
    std::string_view anchor = props.anchor ? props.anchor : "center";
    impl->anchor = anchor == "start" ? 0.0 : anchor == "end" ? 1.0 : 0.5;
    controls::Panel panel = impl.as<controls::Panel>();
    if (props.overhang.Given()) {
        auto rail = impl.get();
        BindLen(ctx, props.overhang, nullptr, [rail, weak = winrt::make_weak(panel)](double value) {
            rail->overhang = value;
            if (auto panel = weak.get()) panel.InvalidateArrange();
        });
    }
    // It fills only along its axis; across, it is as thick as its children
    // unless one of them fills that way.
    SetRole(panel, impl->vertical ? L"bern-rail-h" : L"bern-rail-w");
    auto inner = ctx;
    inner.rail = std::make_shared<RailInfo const>(RailInfo{impl->vertical, std::string(anchor), impl.get(), panel});
    children(Parent::Of(panel), inner);
    p.Add(panel);
}

struct PlaceProps {
    Len at, from, to;
    Motion const* animate = nullptr;
};

/// Places the element `build` makes on the rail it stands in. Fractions
/// outside 0…1 stop at the ends; with `animate` the element springs to a
/// new place.
inline void Place(Parent const& p, Ctx const& ctx, PlaceProps props, Build const& build) {
    auto rail = ctx.rail;
    if (!rail || !rail->panel) {
        build(p, ctx);
        return;
    }
    std::vector<xaml::UIElement> before;
    for (auto child : rail->element.Children()) before.push_back(child);
    build(p, ctx);
    std::vector<xaml::UIElement> added;
    for (auto child : rail->element.Children())
        if (std::find(before.begin(), before.end(), child) == before.end()) added.push_back(child);
    for (auto const& element : added) {
        auto spot = std::make_shared<RailPanel::Spot>();
        spot->element = winrt::make_weak(element);
        spot->span = !props.at.Given();
        rail->panel->spots.push_back(spot);
        auto panel = rail->element;
        auto relayout = [panel] { panel.InvalidateMeasure(); };
        if (spot->span) {
            BindLen(ctx, props.from, props.animate, [spot, relayout](double v) { spot->from = v; relayout(); });
            BindLen(ctx, props.to, props.animate, [spot, relayout](double v) { spot->to = v; relayout(); });
        } else {
            BindLen(ctx, props.at, props.animate, [spot, relayout](double v) { spot->at = v; relayout(); });
        }
        RailPanel* owner = rail->panel;
        Reactive::OnCleanup([owner, spot, keep = winrt::make_weak(panel)] {
            if (keep.get()) std::erase(owner->spots, spot);
        });
    }
}

}
