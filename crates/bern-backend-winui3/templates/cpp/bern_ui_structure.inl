// Bern runtime for Windows, XAML part 5 of 7: conditional and repeated
// content, the containers that navigate, page headers, queries and video.
// Generated build input; do not edit.

namespace B {

/// Content that a builder replaces: the current scope and region.
struct Slot : std::enable_shared_from_this<Slot> {
    Parent region;
    std::unique_ptr<Scope> owner;

    explicit Slot(Parent target) : region(std::move(target)) {}

    static std::shared_ptr<Slot> In(Parent target) {
        auto slot = std::make_shared<Slot>(std::move(target));
        Reactive::OnImmediateCleanup([slot] { slot->Silence(); });
        Reactive::OnCleanup([slot] { slot->End(); });
        return slot;
    }

    void Silence() {
        if (owner) owner->Silence();
    }

    void End() {
        auto current = std::move(owner);
        if (!current) return;
        current->Silence();
        if (DeferredDispose::IsDraining()) {
            DeferredDispose::EnqueueFront(std::move(current));
        } else {
            current->Dispose();
        }
    }

    /// Replace the content with what `build` makes, outside any effect.
    void Fill(std::function<void(Parent const&)> const& build, bool immediate = false) {
        Reactive::Untrack([&] {
            auto old = std::move(owner);
            if (old) old->Silence();
            auto detached = region.ClearDetached(immediate);
            if (old || !detached.empty()) {
                DeferredDispose::Enqueue(std::move(old), nullptr, std::move(detached));
            }
            auto next = std::make_unique<Scope>();
            next->Run([&] {
                Structure::PageAppearScope stopCapture(nullptr);
                build(region);
            });
            owner = std::move(next);
            return 0;
        });
    }

    void Clear(bool immediate = false) {
        Reactive::Untrack([&] {
            auto old = std::move(owner);
            if (old) old->Silence();
            auto detached = region.ClearDetached(immediate);
            if (old || !detached.empty()) {
                DeferredDispose::Enqueue(std::move(old), nullptr, std::move(detached));
            }
            return 0;
        });
    }
};

/// Conditional content: `branch` picks an arm, or none. Only a change of
/// arm rebuilds; the arm's own bindings update in place. What a change
/// after the first display mounts plays its `appear` transition.
inline void When(Parent const& p, Ctx const& ctx, Branch branch, std::vector<Build> arms, bool immediate = false) {
    auto slot = Slot::In(p.Sub());
    auto state = std::make_shared<std::pair<bool, std::optional<int>>>(false, std::nullopt);
    auto shared = std::make_shared<std::vector<Build>>(std::move(arms));
    Reactive::Run([slot, state, shared, branch, ctx, immediate] {
        auto next = branch(ctx);
        if (state->first && state->second == next) return;
        bool animated = state->first;
        state->first = true;
        state->second = next;
        Structure::Scope structural(animated);
        uint64_t traceStart = bern::Trace::Enabled() ? bern::Trace::Now() : 0;
        if (next && *next >= 0 && *next < static_cast<int>(shared->size())) {
            auto arm = (*shared)[*next];
            slot->Fill([&](Parent const& region) { arm(region, ctx); }, immediate);
        } else {
            slot->Clear(immediate);
        }
        if (traceStart != 0) {
            uint64_t traceEnd = bern::Trace::Now();
            if (traceEnd > traceStart + 500) bern::Trace::UiSpan("ui.when.fill", traceStart, traceEnd, next ? static_cast<uint64_t>(*next) : 999);
        }
    });
}

inline void PresentWhen(Parent const& p, Ctx const& ctx, Get condition, Build view) {
    When(p, ctx, [condition](Ctx const& c) -> std::optional<int> {
        if (R::Truthy(condition(c))) return 0;
        return std::nullopt;
    }, {std::move(view)}, true);
}

/// Fade elements newly mounted into `region` from 0 to 1 over 150 ms unless
/// motion is reduced.
inline void FadeInRegion(Parent const& region) {
    if (Reduced() || !region.region) return;
    static Motion const fadeMotion{0.15, 1.0};
    std::vector<xaml::UIElement> mounted;
    region.region->Elements(mounted, false);
    for (auto const& element : mounted) {
        if (!element.try_as<xaml::FrameworkElement>()) continue;
        auto layer = LayersOf(element)->Get("skeleton");
        layer->opacity->Set(0.0);
        layer->opacity->To(1.0, &fadeMotion);
    }
}

/// Mark a mounted skeleton region non-interactive and announce it once as
/// loading to screen readers.
inline void MarkSkeletonRegion(Parent const& region, std::wstring const& label) {
    if (!region.region) return;
    std::vector<xaml::UIElement> mounted;
    region.region->Elements(mounted, false);
    bool announced = false;
    for (auto const& element : mounted) {
        element.IsHitTestVisible(false);
        if (!announced) {
            announced = true;
            xaml::Automation::AutomationProperties::SetAccessibilityView(element, xaml::Automation::Peers::AccessibilityView::Control);
            xaml::Automation::AutomationProperties::SetName(element, label);
        } else {
            xaml::Automation::AutomationProperties::SetAccessibilityView(element, xaml::Automation::Peers::AccessibilityView::Raw);
        }
    }
}

/// Anti-flicker skeleton host: waits 120 ms before revealing `skeleton` when
/// `active` is truthy so fast loads never flash, and fades `content` in over
/// 150 ms once ready.
inline void SkeletonHost(Parent const& p, Ctx const& ctx, Get active, Build skeleton, Build content) {
    auto slot = Slot::In(p.Sub());
    struct State {
        bool started = false;
        bool wasActive = false;
        bool showingSkeleton = false;
        bool hadContent = false;
        uint64_t generation = 0;
        bool disposed = false;
    };
    auto state = std::make_shared<State>();
    Reactive::OnImmediateCleanup([state] {
        state->disposed = true;
        ++state->generation;
    });
    Reactive::Run([slot, state, active, skeleton, content, ctx] {
        bool now = R::Truthy(active(ctx));
        if (state->started && state->wasActive == now) return;
        state->started = true;
        state->wasActive = now;
        uint64_t mine = ++state->generation;
        if (now) {
            Host::After(std::chrono::milliseconds(120), [slot, state, skeleton, ctx, mine] {
                if (state->disposed || state->generation != mine || !state->wasActive) return;
                state->showingSkeleton = true;
                Structure::Scope structural(true);
                slot->Fill([&](Parent const& region) {
                    skeleton(region, ctx);
                    MarkSkeletonRegion(region, std::wstring(bern::Text::Tr("bern.query.loading")));
                }, true);
            });
        } else {
            uint64_t traceStart = bern::Trace::Enabled() ? bern::Trace::Now() : 0;
            bool fromSkeleton = state->showingSkeleton;
            state->showingSkeleton = false;
            state->hadContent = true;
            Structure::Scope structural(fromSkeleton);
            slot->Fill([&](Parent const& region) {
                content(region, ctx);
                if (fromSkeleton) FadeInRegion(region);
            }, true);
            if (traceStart != 0) {
                uint64_t traceEnd = bern::Trace::Now();
                if (traceEnd > traceStart + 500) bern::Trace::UiSpan("ui.skeleton.fill", traceStart, traceEnd, fromSkeleton ? 1 : 0);
            }
        }
    });
}

/// An arm builder that runs in a fixed context.
inline Build In(Build build, Ctx fixed) {
    return [build, fixed](Parent const& p, Ctx const&) { build(p, fixed); };
}

/// `if let Some(var) = value { then } else { otherwise }`.
inline void IfLet(Parent const& p, Ctx const& ctx, char const* variable, Get value, Build then, Build otherwise = nullptr) {
    auto inner = ctx.WithLocal(variable, [value, ctx] { return R::Some(value(ctx)).value_or(Value::Unit()); });
    std::vector<Build> arms{In(then, inner)};
    bool hasElse = static_cast<bool>(otherwise);
    if (hasElse) arms.push_back(otherwise);
    When(p, ctx, [value, hasElse](Ctx const& c) -> std::optional<int> {
        if (value(c).IsSome()) return 0;
        if (hasElse) return 1;
        return std::nullopt;
    }, std::move(arms));
}

/// One arm of a `match`: the variant (none for `_`), its content and the
/// names its payload fields bind.
struct MatchArm {
    std::optional<uint32_t> variant;
    Build build;
    std::vector<std::pair<char const*, int>> bindings;
};

inline MatchArm Arm(std::optional<uint32_t> variant, Build build, std::initializer_list<std::pair<char const*, int>> bindings = {}) {
    return MatchArm{variant, std::move(build), bindings};
}

/// Bounded LRU keep-alive host for top-level page switches (`Tabs`,
/// `SplitView` detail `Match`). Each visited page builds lazily into its own
/// `FlexPanel` container and `Scope`, stays mounted while collapsed on switch
/// away, and is evicted (LRU) when the cache exceeds `limit`.
struct KeepAlivePages : std::enable_shared_from_this<KeepAlivePages> {
    struct Entry {
        int64_t key = 0;
        controls::Panel host{nullptr};
        std::unique_ptr<Scope> owner;
        Cell<bool> shown{false};
        Cell<Value> payload{Value::Unit()};
        uint64_t lastUsed = 0;
        uint64_t surfaceGen = 0;
        std::shared_ptr<PageSurfaceRegistry> surfaces = std::make_shared<PageSurfaceRegistry>();
        std::vector<Structure::PageAppearTarget> appears;
        std::weak_ptr<KeepAlivePages> nested;
    };

    controls::Grid container;
    controls::ContentControl focusSink{nullptr};
    size_t limit = 3;
    uint64_t useSeq = 0;
    bool hasShownAny = false;
    bool inheritInitialSwitch = false;
    uint64_t inheritInitialEpoch = 0;
    uint64_t lastTransitionEpoch = 0;
    std::optional<int64_t> activeKey;
    std::vector<std::shared_ptr<Entry>> entries;

    inline static std::weak_ptr<KeepAlivePages>* activeNestedSlot = nullptr;
    inline static bool activeParentSwitching = false;
    inline static uint64_t activeParentEpoch = 0;
    inline static uint64_t fallbackTransitionEpoch = 0;

    struct NestedSlotScope {
        std::weak_ptr<KeepAlivePages>* savedSlot;
        bool savedSwitching;
        uint64_t savedEpoch;
        explicit NestedSlotScope(std::weak_ptr<KeepAlivePages>* slot, bool switching, uint64_t epoch)
            : savedSlot(activeNestedSlot), savedSwitching(activeParentSwitching), savedEpoch(activeParentEpoch) {
            activeNestedSlot = slot;
            activeParentSwitching = switching;
            activeParentEpoch = epoch;
        }
        ~NestedSlotScope() {
            activeNestedSlot = savedSlot;
            activeParentSwitching = savedSwitching;
            activeParentEpoch = savedEpoch;
        }
    };

    static void ResetEntryTransition(Entry const& entry) {
        if (auto child = entry.nested.lock()) {
            child->ResetActiveTransition();
            return;
        }
        if (!entry.appears.empty()) {
            for (auto const& item : entry.appears) {
                if (auto el = item.element.get()) {
                    if (ExistingLayers(el)) LayerSet(el, "enter", 0, 0, 1, 1, 1);
                }
            }
        } else if (entry.host && ExistingLayers(entry.host)) {
            LayerSet(entry.host, "enter", 0, 0, 1, 1, 1);
        }
    }

    void ResetActiveTransition() {
        if (!activeKey) return;
        for (auto const& entry : entries) {
            if (entry->key == *activeKey) {
                ResetEntryTransition(*entry);
                return;
            }
        }
    }

    void PlayEntryTransition(Entry const& entry, uint64_t epoch) {
        if (auto child = entry.nested.lock()) {
            if (child->lastTransitionEpoch != epoch) child->ReplayActiveTransition(epoch);
            lastTransitionEpoch = epoch;
            return;
        }
        lastTransitionEpoch = epoch;
        if (!entry.appears.empty()) {
            for (auto const& item : entry.appears) {
                if (auto el = item.element.get()) PlayTransition(el, item.transition, true);
            }
        } else if (entry.host) {
            PlayTransition(entry.host, kKeepAlivePageEnter, true);
        }
    }

    void ReplayActiveTransition(uint64_t epoch) {
        if (!activeKey) return;
        for (auto const& entry : entries) {
            if (entry->key == *activeKey) {
                PlayEntryTransition(*entry, epoch);
                return;
            }
        }
    }

    explicit KeepAlivePages(size_t maxPages = 3) : limit(maxPages) {
        MarkFill(container);
        focusSink = controls::ContentControl();
        focusSink.IsTabStop(false);
        focusSink.UseSystemFocusVisuals(false);
        focusSink.IsHitTestVisible(false);
        focusSink.HorizontalAlignment(xaml::HorizontalAlignment::Left);
        focusSink.VerticalAlignment(xaml::VerticalAlignment::Top);
        focusSink.Width(0);
        focusSink.Height(0);
        focusSink.LostFocus([weakSink = winrt::make_weak(focusSink)](auto&&, auto&&) {
            if (auto sink = weakSink.get()) sink.IsTabStop(false);
        });
        xaml::Automation::AutomationProperties::SetAccessibilityView(focusSink, xaml::Automation::Peers::AccessibilityView::Raw);
        container.Children().Append(focusSink);
    }

    static std::shared_ptr<KeepAlivePages> Create(size_t maxPages = 3, bool bindNested = false) {
        auto pages = std::make_shared<KeepAlivePages>(maxPages);
        if (bindNested && Structure::pageAppearCapture && activeNestedSlot && activeNestedSlot->expired()) {
            *activeNestedSlot = pages;
            pages->inheritInitialSwitch = activeParentSwitching;
            pages->inheritInitialEpoch = activeParentEpoch;
        }
        Reactive::OnImmediateCleanup([pages] { pages->SilenceAll(); });
        Reactive::OnCleanup([pages] { pages->DisposeAll(); });
        return pages;
    }

    void AttachWindow(Ctx const& ctx) {
        Win* win = ctx.win;
        if (!win || win->closed) return;
        // Nested KeepAlivePages inside an outer keep-alive page are already
        // owned by their parent entry's `nested` link; registering them at the
        // window level would double-trigger restore and wake collapsed siblings.
        if (ctx.pageSurfaces && ctx.pageSurfaces != win->windowSurfaces) return;
        std::erase_if(win->surfaceGroups, [](Win::SurfaceGroup const& group) { return group.owner.expired(); });
        std::weak_ptr<KeepAlivePages> weakPages = shared_from_this();
        auto parentShown = ctx.shown;
        win->surfaceGroups.push_back(Win::SurfaceGroup{
            weakPages,
            [weakPages] {
                if (auto live = weakPages.lock()) live->TrimAllSurfaces(true);
            },
            [weakPages, parentShown] {
                if (!IsShownPeeked(parentShown)) return;
                if (auto live = weakPages.lock()) live->RestoreActiveSurfaces();
            }});
    }

    /// Move focus out of `host` before collapsing or evicting it so keyboard
    /// focus is never left stranded inside a `Visibility::Collapsed` subtree.
    void ReleaseFocusFrom(controls::Panel const& host) {
        if (!host) return;
        try {
            auto xamlRoot = host.XamlRoot();
            if (!xamlRoot) return;
            auto focused = xaml::Input::FocusManager::GetFocusedElement(xamlRoot);
            if (!focused) return;
            bool inHost = false;
            for (auto node = focused.try_as<xaml::DependencyObject>(); node; node = media::VisualTreeHelper::GetParent(node)) {
                if (node == host) {
                    inHost = true;
                    break;
                }
            }
            if (!inHost) return;
            if (focusSink) {
                focusSink.IsTabStop(true);
                if (focusSink.Focus(xaml::FocusState::Programmatic)) return;
                focusSink.IsTabStop(false);
            }
            for (auto node = media::VisualTreeHelper::GetParent(container); node; node = media::VisualTreeHelper::GetParent(node)) {
                if (auto ctrl = node.try_as<controls::Control>()) {
                    if (ctrl.IsEnabled() && ctrl.Visibility() == xaml::Visibility::Visible
                        && ctrl.Focus(xaml::FocusState::Programmatic)) {
                        return;
                    }
                }
            }
        } catch (...) {
        }
    }

    static void TrimEntrySurfaces(Entry& entry) {
        if (entry.surfaces) entry.surfaces->Trim();
        if (auto child = entry.nested.lock()) child->TrimAllSurfaces(false);
        DecodedCache::Trim(512u << 10);
        bern::pictures::TrimMemoryCache();
        DeferredDispose::RequestIdleTrim();
    }

    static void ScheduleSurfaceRestore(std::shared_ptr<Entry> const& entry) {
        if (!entry) return;
        if (auto child = entry->nested.lock()) child->RestoreActiveSurfaces();
        if (!entry->surfaces || (!entry->surfaces->trimmed && entry->surfaces->pendingRestore.empty())) return;
        uint64_t gen = ++entry->surfaceGen;
        if (!entry->surfaces->BeginRestore()) return;
        std::weak_ptr<Entry> weakEntry = entry;
        auto pump = std::make_shared<std::function<void()>>();
        *pump = [weakEntry, gen, pump] {
            auto live = weakEntry.lock();
            if (!live || live->surfaceGen != gen || !live->shown.Peek() || !live->surfaces) return;
            if (!live->surfaces->RestoreSlice(1.0)) {
                FrameQueue::Schedule([pump] { (*pump)(); });
            }
        };
        FrameQueue::Schedule([pump] { (*pump)(); });
    }

    static void ScheduleSurfaceTrim(std::shared_ptr<Entry> const& entry, bool delayed) {
        if (!entry) return;
        uint64_t gen = ++entry->surfaceGen;
        std::weak_ptr<Entry> weakEntry = entry;
        auto run = [weakEntry, gen] {
            auto live = weakEntry.lock();
            if (!live || live->surfaceGen != gen || live->shown.Peek()) return;
            TrimEntrySurfaces(*live);
        };
        if (delayed) {
            Host::After(std::chrono::milliseconds(180), std::move(run));
        } else {
            FrameQueue::Schedule(std::move(run));
        }
    }

    void EvictInactive() {
        if (!activeKey) return;
        std::vector<std::shared_ptr<Entry>> kept;
        for (auto& entry : entries) {
            if (!entry) continue;
            if (entry->key == *activeKey) {
                kept.push_back(std::move(entry));
                continue;
            }
            ++entry->surfaceGen;
            if (entry->surfaces) entry->surfaces->Clear();
            if (entry->shown.Peek()) entry->shown.Set(false);
            if (entry->owner) entry->owner->Silence();
            uint32_t idx = 0;
            if (container.Children().IndexOf(entry->host, idx)) container.Children().RemoveAt(idx);
            DeferredDispose::Enqueue(std::move(entry->owner), std::move(entry->host));
        }
        entries = std::move(kept);
    }

    void TrimAllSurfaces(bool evictInactive = false) {
        if (evictInactive) EvictInactive();
        for (auto& entry : entries) {
            if (!entry) continue;
            ++entry->surfaceGen;
            if (entry->surfaces) entry->surfaces->Trim();
            if (auto child = entry->nested.lock()) child->TrimAllSurfaces(evictInactive);
        }
        DecodedCache::Trim(512u << 10);
        bern::pictures::TrimMemoryCache();
        DeferredDispose::RequestIdleTrim();
    }

    void RestoreActiveSurfaces() {
        if (!activeKey) return;
        for (auto& entry : entries) {
            if (entry && entry->key == *activeKey) {
                ScheduleSurfaceRestore(entry);
                return;
            }
        }
    }

    void HideAll() {
        activeKey.reset();
        auto snapshot = entries;
        Reactive::Batch([&] {
            for (auto& entry : snapshot) {
                if (entry->shown.Peek()) entry->shown.Set(false);
                if (entry->host.Visibility() != xaml::Visibility::Collapsed) {
                    ResetEntryTransition(*entry);
                    ReleaseFocusFrom(entry->host);
                    entry->host.Visibility(xaml::Visibility::Collapsed);
                }
                ScheduleSurfaceTrim(entry, true);
            }
        });
    }

    void EvictKey(int64_t key) {
        for (auto it = entries.begin(); it != entries.end(); ++it) {
            if ((*it)->key != key) continue;
            auto entry = std::move(*it);
            entries.erase(it);
            if (activeKey && *activeKey == key) activeKey.reset();
            ++entry->surfaceGen;
            if (entry->surfaces) entry->surfaces->Clear();
            if (entry->shown.Peek()) entry->shown.Set(false);
            ReleaseFocusFrom(entry->host);
            if (entry->owner) entry->owner->Dispose();
            uint32_t idx = 0;
            if (container.Children().IndexOf(entry->host, idx)) container.Children().RemoveAt(idx);
            return;
        }
    }

    void SilenceAll() {
        for (auto& entry : entries) {
            if (entry) ++entry->surfaceGen;
            if (entry && entry->owner) entry->owner->Silence();
        }
    }

    void DisposeAll() {
        activeKey.reset();
        auto dying = std::move(entries);
        entries.clear();
        for (auto& entry : dying) {
            ++entry->surfaceGen;
            if (entry->surfaces) entry->surfaces->Clear();
            if (entry->shown.Peek()) entry->shown.Set(false);
            if (entry->owner) entry->owner->Dispose();
        }
        container.Children().Clear();
    }

    void Activate(int64_t key, Value const& payloadValue,
        std::function<void(Parent const&, Cell<bool>, Cell<Value>, std::shared_ptr<PageSurfaceRegistry> const&)> const& build) {
        bool const traced = bern::Trace::Enabled();
        uint64_t const traceStart = traced ? bern::Trace::Now() : 0;
        bool hot = false;
        bool const samePage = activeKey && *activeKey == key;
        bool const inherited = inheritInitialSwitch;
        uint64_t const inheritedEpoch = inheritInitialEpoch;
        inheritInitialSwitch = false;
        inheritInitialEpoch = 0;
        bool const switching = (hasShownAny || inherited) && !samePage;
        uint64_t const epoch = switching
            ? (inheritedEpoch != 0 ? inheritedEpoch
                : (Reactive::drainDepth > 0 ? Reactive::drainEpoch : ((++fallbackTransitionEpoch) | (uint64_t{1} << 63))))
            : 0;
        uint64_t seq = ++useSeq;
        std::shared_ptr<Entry> target;
        auto snapshot = entries;
        Reactive::Batch([&] {
            for (auto& entry : snapshot) {
                if (entry->key == key) {
                    target = entry;
                } else {
                    if (entry->shown.Peek()) entry->shown.Set(false);
                    if (entry->host.Visibility() != xaml::Visibility::Collapsed) {
                        ResetEntryTransition(*entry);
                        ReleaseFocusFrom(entry->host);
                        entry->host.Visibility(xaml::Visibility::Collapsed);
                    }
                }
            }
            activeKey = key;
            if (target) {
                hot = true;
                target->lastUsed = seq;
                if (target->payload.Peek() != payloadValue) target->payload.Set(payloadValue);
                if (target->host.Visibility() != xaml::Visibility::Visible)
                    target->host.Visibility(xaml::Visibility::Visible);
                if (!target->shown.Peek()) target->shown.Set(true);
                ScheduleSurfaceRestore(target);
                if (switching) PlayEntryTransition(*target, epoch);
            } else {
                auto host = MakeFlex();
                MarkFill(host);
                container.Children().Append(host);
                auto entry = std::make_shared<Entry>();
                entry->key = key;
                entry->host = host;
                entry->owner = std::make_unique<Scope>();
                entry->shown = Cell<bool>(true);
                entry->payload = Cell<Value>(payloadValue);
                entry->lastUsed = seq;
                entries.push_back(entry);
                auto shownCell = entry->shown;
                auto payloadCell = entry->payload;
                entry->owner->Run([&] {
                    Structure::Scope structural(switching);
                    Structure::PageAppearScope capture(&entry->appears);
                    NestedSlotScope nestedScope(&entry->nested, switching, epoch);
                    build(Parent::Of(host), shownCell, payloadCell, entry->surfaces);
                });
                if (switching) {
                    lastTransitionEpoch = epoch;
                    if (entry->appears.empty() && entry->nested.expired()) {
                        PlayTransition(entry->host, kKeepAlivePageEnter, true);
                    }
                }
            }
            hasShownAny = true;
            while (entries.size() > limit) {
                auto victim = entries.end();
                for (auto it = entries.begin(); it != entries.end(); ++it) {
                    if ((*it)->key == key) continue;
                    if (victim == entries.end() || (*it)->lastUsed < (*victim)->lastUsed) victim = it;
                }
                if (victim == entries.end()) break;
                auto dropped = std::move(*victim);
                entries.erase(victim);
                ++dropped->surfaceGen;
                if (dropped->surfaces) dropped->surfaces->Clear();
                if (dropped->shown.Peek()) dropped->shown.Set(false);
                if (dropped->owner) dropped->owner->Silence();
                uint32_t idx = 0;
                if (container.Children().IndexOf(dropped->host, idx)) container.Children().RemoveAt(idx);
                DeferredDispose::Enqueue(std::move(dropped->owner), std::move(dropped->host));
            }
            // Keep at most the single most-recently-inactive page warm for 180 ms
            // for fast back-and-forth toggling, and trim older inactive pages
            // immediately to reclaim hidden bitmap memory without delay.
            if (!samePage) {
                std::shared_ptr<Entry> newestInactive;
                for (auto& entry : entries) {
                    if (entry->key == key) continue;
                    if (!newestInactive || entry->lastUsed > newestInactive->lastUsed) newestInactive = entry;
                }
                for (auto& entry : entries) {
                    if (entry->key == key) continue;
                    bool isNewestInactive = (entry == newestInactive);
                    if (!entry->surfaces || !entry->surfaces->trimmed) {
                        if (isNewestInactive) {
                            ScheduleSurfaceTrim(entry, true);
                        } else {
                            ++entry->surfaceGen;
                            TrimEntrySurfaces(*entry);
                        }
                    }
                }
            }
        });
        if (traced) {
            bern::Trace::UiSpan(hot ? "ui.keep_alive.activate.hot" : "ui.keep_alive.activate.cold",
                traceStart, bern::Trace::Now(), static_cast<uint64_t>(key));
        }
    }
};

inline void Match(Parent const& p, Ctx const& ctx, Get value, std::vector<MatchArm> arms, bool keepAlive = false) {
    if (!keepAlive) {
        std::vector<std::optional<uint32_t>> variants;
        std::vector<Build> builders;
        for (auto& arm : arms) {
            variants.push_back(arm.variant);
            auto inner = ctx;
            for (auto const& [name, field] : arm.bindings)
                inner = inner.WithLocal(name, [value, ctx, field] { return R::Payload(value(ctx), field); });
            builders.push_back(In(arm.build, inner));
        }
        When(p, ctx, [value, variants](Ctx const& c) -> std::optional<int> {
            auto tag = R::Tag(value(c));
            for (size_t i = 0; i < variants.size(); ++i)
                if (variants[i] && variants[i] == tag) return static_cast<int>(i);
            for (size_t i = 0; i < variants.size(); ++i)
                if (!variants[i]) return static_cast<int>(i);
            return std::nullopt;
        }, std::move(builders));
        return;
    }
    auto pages = KeepAlivePages::Create(2, true);
    pages->AttachWindow(ctx);
    auto sharedArms = std::make_shared<std::vector<MatchArm>>(std::move(arms));
    p.Add(pages->container);
    Reactive::Run([pages, sharedArms, value, ctx] {
        auto current = value(ctx);
        auto tag = R::Tag(current);
        std::optional<int> matched;
        for (size_t i = 0; i < sharedArms->size(); ++i)
            if ((*sharedArms)[i].variant && *(*sharedArms)[i].variant == tag) {
                matched = static_cast<int>(i);
                break;
            }
        if (!matched) {
            for (size_t i = 0; i < sharedArms->size(); ++i)
                if (!(*sharedArms)[i].variant) {
                    matched = static_cast<int>(i);
                    break;
                }
        }
        Reactive::Untrack([&] {
            if (!matched) {
                pages->HideAll();
                return 0;
            }
            auto const& arm = (*sharedArms)[*matched];
            pages->Activate(*matched, current, [&](Parent const& region, Cell<bool> shown, Cell<Value> armPayload, std::shared_ptr<PageSurfaceRegistry> const& surfaces) {
                auto inner = ctx.WithShown(shown).WithPageSurfaces(surfaces);
                for (auto const& [name, field] : arm.bindings)
                    inner = inner.WithLocal(name, [armPayload, field] { return R::Payload(armPayload.Get(), field); });
                arm.build(region, inner);
            });
            return 0;
        });
    });
}

struct PreviewPanel : controls::PanelT<PreviewPanel> {
    Size MeasureOverride(Size available) {
        for (auto child : Children()) child.Measure(Size{available.Width, std::numeric_limits<float>::infinity()});
        return Size{std::isfinite(available.Width) ? available.Width : 0,
                    std::isfinite(available.Height) ? available.Height : 0};
    }
    Size ArrangeOverride(Size final) {
        for (auto child : Children()) child.Arrange(Rect{0, 0, final.Width, final.Height});
        media::RectangleGeometry clip;
        clip.Rect(Rect{0, 0, final.Width, final.Height});
        Clip(clip);
        return final;
    }
};

struct EachProps {
    Get items;
    int key = 0;
    char const* variable = "item";
    /// Rows added in one update appear one after another, this many
    /// seconds apart.
    std::optional<double> stagger;
    /// The container's children slide to their new places.
    Motion const* reflow = nullptr;
    /// A list from a column (`leading`, `center` or `trailing`): its rows
    /// stand across as the column's children would.
    char const* align = nullptr;
};

/// Keyed rows: a row keeps its elements, controls and state while its key
/// stays; its value is a cell the row's bindings read. Rows added after the
/// first display play their `appear` transition, in turn with `stagger`.
inline void Each(Parent const& p, Ctx const& ctx, EachProps props, Build row) {
    auto items = props.items;
    int key = props.key;
    char const* variable = props.variable;
    if (props.reflow && p.panel) SetReflow(p.panel, props.reflow);
    // Rows of one update take turns; a staggering list that appears in an
    // update plays its rows in turn.
    auto rowsCtx = props.stagger ? Staggered(ctx, *props.stagger) : ctx;
    auto first = std::make_shared<bool>(true);
    struct Row {
        std::string key;
        Cell<Value> value;
        std::unique_ptr<Scope> owner;
        Parent region;
    };
    auto region = p.Sub();
    auto rows = std::make_shared<std::vector<std::shared_ptr<Row>>>();
    Reactive::OnImmediateCleanup([rows] {
        for (auto& existing : *rows)
            if (existing && existing->owner) existing->owner->Silence();
    });
    Reactive::OnCleanup([rows] {
        for (auto& existing : *rows) existing->owner->Dispose();
        rows->clear();
    });
    std::string name = variable;
    Reactive::Run([region, rows, items, key, name, row, ctx = rowsCtx, first] {
        auto list = R::AsList(items(ctx));
        bool animated = !*first;
        *first = false;
        Reactive::Untrack([&] {
            Structure::Scope structural(animated);
            Structure::PageAppearScope stopCapture(nullptr);
            std::vector<std::string> orderBefore;
            std::unordered_map<std::string, std::shared_ptr<Row>> old;
            for (auto& existing : *rows) {
                orderBefore.push_back(existing->key);
                old[existing->key] = existing;
            }
            std::vector<std::shared_ptr<Row>> next;
            for (auto const& item : list) {
                auto id = R::KeyText(R::At(item, {key}));
                if (auto found = old.find(id); found != old.end()) {
                    found->second->value.Set(item);
                    next.push_back(found->second);
                    old.erase(found);
                    continue;
                }
                auto created = std::make_shared<Row>(Row{id, Cell<Value>(item), std::make_unique<Scope>(), region.Sub()});
                auto cell = created->value;
                auto rowCtx = ctx.WithKey([id] { return id; }).WithLocal(name, [cell] { return cell.Get(); });
                created->owner->Run([&] { row(created->region, rowCtx); });
                // The row's element, known by its key: scroll views find
                // their items this way.
                if (ctx.scroll && ctx.scroll->tracksItems) {
                    std::vector<xaml::UIElement> elements;
                    created->region.region->Elements(elements, false);
                    if (!elements.empty()) TrackScrollItem(ctx.scroll, *created->owner, id, elements.front());
                }
                next.push_back(created);
            }
            for (auto& [id, stale] : old) {
                stale->owner->Dispose();
                region.Remove(stale->region);
            }
            // New rows were added at the end; reorder only when the kept rows
            // changed order.
            std::vector<std::string> kept;
            for (auto const& id : orderBefore)
                if (std::any_of(next.begin(), next.end(), [&](auto const& r) { return r->key == id; })) kept.push_back(id);
            bool inOrder = kept.size() <= next.size();
            for (size_t i = 0; inOrder && i < kept.size(); ++i) inOrder = next[i]->key == kept[i];
            if (!inOrder) {
                std::vector<Parent> order;
                for (auto const& r : next) order.push_back(r->region);
                region.Reorder(order);
            }
            *rows = std::move(next);
            return 0;
        });
    });
}

namespace PreviewListPace {
struct Queue {
    std::deque<std::function<void()>> tasks;
    bool scheduled = false;
};

inline Queue& Shared() {
    static auto* queue = new Queue();
    return *queue;
}

inline void Drain() {
    auto& q = Shared();
    q.scheduled = false;
    double startMs = bern::QpcMillis();
    size_t ran = 0;
    while (!q.tasks.empty()) {
        if (ran > 0 && (bern::QpcMillis() - startMs) >= 1.2) {
            if (!q.scheduled) {
                q.scheduled = true;
                FrameQueue::Schedule([] { Drain(); });
            }
            return;
        }
        auto fn = std::move(q.tasks.front());
        q.tasks.pop_front();
        if (fn) {
            try {
                fn();
            } catch (...) {
                ReportCurrent("preview list");
            }
            ++ran;
        }
    }
}

inline void Schedule(std::function<void()> fn) {
    auto& q = Shared();
    q.tasks.push_back(std::move(fn));
    if (q.scheduled) return;
    q.scheduled = true;
    FrameQueue::Schedule([] { Drain(); });
}
}  // namespace PreviewListPace

inline void PreviewList(Parent const& p, Ctx const& ctx, Get items, int key, char const* variable,
                        double itemHeight, double gap, double moreHeight, Build row) {
    gap = (std::max)(0.0, gap); moreHeight = (std::max)(0.0, moreHeight);
    auto impl = winrt::make_self<PreviewPanel>();
    auto panel = impl.as<controls::Panel>();
    SetRole(panel, L"bern-fill");
    controls::StackPanel column, rows;
    column.Spacing(gap); rows.Spacing(gap);
    column.HorizontalAlignment(xaml::HorizontalAlignment::Center);
    column.VerticalAlignment(xaml::VerticalAlignment::Top);
    column.Children().Append(rows);
    controls::TextBlock more;
    more.FontSize(12); more.Height(moreHeight);
    more.HorizontalAlignment(xaml::HorizontalAlignment::Center);
    column.Children().Append(more);
    panel.Children().Append(column);
    Cell<double> height(0);
    auto resize = panel.SizeChanged([height](auto const&, xaml::SizeChangedEventArgs const& e) mutable { height.Set(e.NewSize().Height); });
    Reactive::OnCleanup([panel, resize] { panel.SizeChanged(resize); });
    auto surfaces = ctx.pageSurfaces ? ctx.pageSurfaces : (ctx.win ? ctx.win->windowSurfaces : nullptr);
    Cell<bool> hiddenTrimmed(surfaces && surfaces->trimmed);
    auto alive = std::make_shared<bool>(true);
    auto paceGen = std::make_shared<uint64_t>(0);
    uint64_t listSurfaceToken = 0;
    if (surfaces) {
        listSurfaceToken = surfaces->RegisterList(
            panel,
            [hiddenTrimmed, alive, paceGen]() mutable {
                uint64_t gen = ++*paceGen;
                PreviewListPace::Schedule([hiddenTrimmed, alive, paceGen, gen]() mutable {
                    if (!*alive || *paceGen != gen) return;
                    if (!hiddenTrimmed.Peek()) {
                        hiddenTrimmed.Set(true);
                        DeferredDispose::RequestIdleTrim();
                    }
                });
            },
            [hiddenTrimmed, alive, paceGen]() mutable {
                uint64_t gen = ++*paceGen;
                PreviewListPace::Schedule([hiddenTrimmed, alive, paceGen, gen]() mutable {
                    if (!*alive || *paceGen != gen) return;
                    if (hiddenTrimmed.Peek()) hiddenTrimmed.Set(false);
                });
            });
    }
    Reactive::OnImmediateCleanup([surfaces, listSurfaceToken, alive, paceGen] {
        *alive = false;
        ++*paceGen;
        if (surfaces && listSurfaceToken != 0) surfaces->UnregisterList(listSurfaceToken);
    });
    Get visible = [items, height, hiddenTrimmed, itemHeight, gap, moreHeight](Ctx const& at) {
        if (hiddenTrimmed.Get()) return Value::List({});
        auto list = R::AsList(items(at));
        auto total = list.size();
        double h = height.Get();
        size_t count = 0;
        if (total && h > 0 && itemHeight > 0) {
            count = total * itemHeight + (total - 1) * gap <= h ? total
                : (std::min)(total, static_cast<size_t>(std::floor((std::max)(0.0, h - moreHeight) / (itemHeight + gap))));
        }
        list.resize(count);
        return Value::List(std::move(list));
    };
    Each(Parent::Of(rows), ctx, EachProps{.items = visible, .key = key, .variable = variable}, row);
    Reactive::Run([ctx, items, visible, height, hiddenTrimmed, moreHeight, rows, more] {
        if (hiddenTrimmed.Get()) {
            rows.Visibility(xaml::Visibility::Collapsed);
            more.Visibility(xaml::Visibility::Collapsed);
            return;
        }
        auto count = R::AsList(visible(ctx)).size();
        auto remaining = R::AsList(items(ctx)).size() - count;
        rows.Visibility(count ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
        more.Text(winrt::to_hstring("+" + std::to_string(remaining)));
        more.Visibility(remaining && height.Get() >= moreHeight ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
    });
    p.Add(panel);
}

/// A list of rows; inside a form section the rows join the section.
inline void List(Parent const& p, Ctx const& ctx, Build const& children) {
    if (p.isList) {
        children(p, ctx);
        return;
    }
    controls::StackPanel rows;
    rows.Spacing(kWinUI ? 4 : 2);
    // Its rows span the width it is given, in a column of any alignment.
    SetRole(rows, L"bern-fill-width");
    children(Parent::OfList(rows), ctx);
    p.Add(rows);
}

/// A page header: the innermost title or title widget, a back button while
/// something can go back, and the page's tools.
inline controls::Grid Header(std::shared_ptr<Page> page, TextFn fallback, bool showTitle) {
    bool titleBar = page && page->inTitleBar;
    controls::Grid grid;
    grid.Margin(xaml::Thickness{0, 0, 0, titleBar ? 0.0 : 8.0});
    grid.ColumnDefinitions().Append(Column(AutoLength()));
    grid.ColumnDefinitions().Append(Column(Star()));
    grid.ColumnDefinitions().Append(Column(AutoLength()));
    controls::Button back;
    back.Content(Icons::Icon("arrow.left", titleBar ? kTitleBarIconSize : 16));
    back.VerticalAlignment(xaml::VerticalAlignment::Center);
    if (titleBar) {
        back.Margin(xaml::Thickness{0, 0, 0, 0});
        back.Padding(xaml::Thickness{0, 0, 0, 0});
        back.Width(kTitleBarButtonWidth);
        back.MinWidth(0);
        back.MinHeight(0);
        back.CornerRadius(xaml::CornerRadius{0, 0, 0, 0});
        Reactive::Run([back, win = page->win] { back.Height(CaptionHeight(win)); });
    } else {
        back.Margin(xaml::Thickness{0, 0, 8, 0});
        back.Padding(xaml::Thickness{10, 8, 10, 8});
    }
    Styles::MakeSubtle(back);
    std::weak_ptr<Page> weak = page;
    back.Click([weak](auto&&, auto&&) {
        if (auto page = weak.lock())
            if (auto action = page->Back()) action();
    });
    controls::TextBlock title;
    if (auto style = Styles::Named(L"TitleTextBlockStyle")) title.Style(style);
    title.VerticalAlignment(xaml::VerticalAlignment::Center);
    title.TextTrimming(xaml::TextTrimming::CharacterEllipsis);
    controls::ContentControl holder;
    holder.HorizontalContentAlignment(xaml::HorizontalAlignment::Stretch);
    holder.VerticalAlignment(xaml::VerticalAlignment::Center);
    // The way back and the leading tools share the first column.
    controls::StackPanel leading;
    leading.Orientation(controls::Orientation::Horizontal);
    leading.VerticalAlignment(xaml::VerticalAlignment::Center);
    leading.Children().Append(back);
    page->leadingTools.VerticalAlignment(xaml::VerticalAlignment::Center);
    page->leadingTools.Margin(xaml::Thickness{0, 0, titleBar ? 0.0 : 8.0, 0});
    leading.Children().Append(page->leadingTools);
    controls::Grid::SetColumn(holder, 1);
    controls::Grid::SetColumn(page->tools, 2);
    page->tools.VerticalAlignment(xaml::VerticalAlignment::Center);
    page->tools.Margin(xaml::Thickness{titleBar ? 0.0 : 8.0, 0, 0, 0});
    grid.Children().Append(leading);
    grid.Children().Append(holder);
    grid.Children().Append(page->tools);
    Reactive::Run([grid, back, title, holder, weak, fallback, showTitle] {
        auto page = weak.lock();
        if (!page) return;
        page->version.Track();
        auto backLabel = bern::Text::Tr("bern.navigation.back");
        controls::ToolTipService::SetToolTip(back, winrt::box_value(backLabel));
        xaml::Automation::AutomationProperties::SetName(back, backLabel);
        back.Visibility(page->Back() ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
        if (auto widget = page->TitleWidget()) {
            if (holder.Content() != widget) holder.Content(widget);
        } else {
            auto text = page->Title();
            if (!text && showTitle && fallback) text = fallback();
            title.Text(text.value_or(L""));
            if (holder.Content() != title) holder.Content(title);
        }
        bool empty = !page->Back() && !page->TitleWidget() && !page->HasTools() && !page->HasLeadingTools() &&
            title.Text().empty();
        // An immersive window shows no title bar or toolbar.
        bool immersive = page->win && page->win->immersive.Get();
        grid.Visibility(page->HeaderHidden() || empty || immersive ? xaml::Visibility::Collapsed : xaml::Visibility::Visible);
    });
    return grid;
}

/// The sidebar's destinations, which may come and go with `if`, `match`
/// and `ForEach`: each item registers while it is mounted.
struct SidebarRegistry {
    struct Entry {
        int64_t token = 0;
        Value value;
        std::string name;
        TextFn label;
        controls::NavigationViewItem item{nullptr};
        std::shared_ptr<StyleState> state;
        std::function<void()> restyle;
        std::optional<bool> lastSelected;
    };
    std::vector<Entry> entries;
    controls::NavigationView view{nullptr};
    Ctx ctx;
    Field selection;
    Get fallback;
    bern::Version version;
    int64_t next = 1;
    bool updating = false;
    bool settling = false;

    /// Mounted items in the order they show.
    std::vector<Entry const*> Ordered() const {
        std::vector<std::pair<uint32_t, Entry const*>> found;
        for (auto const& entry : entries) {
            uint32_t index = 0;
            if (view.MenuItems().IndexOf(entry.item, index)) found.emplace_back(index, &entry);
        }
        std::sort(found.begin(), found.end(), [](auto const& a, auto const& b) { return a.first < b.first; });
        std::vector<Entry const*> ordered;
        for (auto const& [index, entry] : found) ordered.push_back(entry);
        return ordered;
    }

    Entry const* Selected(Value const& value) const {
        for (auto const& entry : entries)
            if (entry.value == value) return &entry;
        return nullptr;
    }

    /// The navigation view slides its pill from the old item to the new
    /// only where the two pills line up, measured with each item's move and
    /// scale; otherwise both pills shrink and grow at once. While it
    /// measures, as the selection changes, the items stand at rest; they
    /// are back before the frame is drawn.
    bool resting = false;
    void Rest(bool rest) {
        resting = rest;
        for (auto const& entry : entries)
            if (auto layers = ExistingLayers(entry.item)) layers->Rest(rest);
    }

    /// A selection without a mounted item moves on to `fallback` or the
    /// first item left, once the update that removed it has mounted
    /// whatever replaces it.
    void Settle() {
        settling = false;
        if (entries.empty()) return;
        auto current = ctx.Peek(selection);
        if (Selected(current)) return;
        std::optional<Value> back;
        if (fallback) {
            auto wanted = Reactive::Untrack([&] { return fallback(ctx); });
            if (Selected(wanted)) back = wanted;
        }
        if (!back) {
            auto ordered = Ordered();
            if (!ordered.empty()) back = ordered.front()->value;
        }
        if (back) ctx.Write(selection, *back);
    }
};

struct SidebarItemProps {
    Get value;
    std::variant<char const*, std::function<std::string(Ctx const&)>> name = "";
    Str label;
    char const* icon = nullptr;
    StyleDef const* style = nullptr;
    /// A live count beside the page, hidden at zero.
    Get badge;
};

/// The lightweight resources of a styled sidebar item, in every state.
inline std::vector<std::pair<std::wstring, Paint>> SidebarResources(StyleDef const& style) {
    std::vector<std::pair<std::wstring, Paint>> entries;
    struct State {
        wchar_t const* suffix;
        bool selected, hover, pressed;
    };
    for (auto const& state : {State{L"", false, false, false}, State{L"PointerOver", false, true, false}, State{L"Pressed", false, true, true},
             State{L"Selected", true, false, false}, State{L"SelectedPointerOver", true, true, false}, State{L"SelectedPressed", true, true, true}}) {
        bool quiet = false, system = false;
        auto look = Merged(style, state.selected, state.hover, state.pressed, false, false, quiet, system);
        if (system && state.suffix[0] != 0) continue;
        if (quiet) look = Merged(style, state.selected, false, false, false, false, quiet, system);
        auto background = look.fill ? look.fill : look.background;
        auto foreground = look.foreground ? look.foreground : PairOf(background);
        if (background) entries.emplace_back(std::wstring(L"NavigationViewItemBackground") + state.suffix, *background);
        if (foreground) entries.emplace_back(std::wstring(L"NavigationViewItemForeground") + state.suffix, *foreground);
    }
    // A filled selection needs no pill beside it.
    if (style.selected && style.selected->fill) entries.emplace_back(L"NavigationViewSelectionIndicatorForeground", Paint{"transparent"});
    return entries;
}

/// One sidebar destination; it is part of the selection while mounted.
inline void SidebarItem(Parent const& p, Ctx const& ctx, SidebarItemProps props) {
    auto registry = ctx.sidebar;
    if (!registry || !props.value) return;
    auto value = Reactive::Untrack([&] { return props.value(ctx); });
    std::string name = std::holds_alternative<char const*>(props.name) ? std::string(std::get<char const*>(props.name))
                                                                         : Reactive::Untrack([&] { return std::get<1>(props.name)(ctx); });
    TextFn label = props.label ? Bound(ctx, props.label) : TextFn([] { return winrt::hstring(); });
    controls::NavigationViewItem item;
    if (props.icon) item.Icon(Icons::Icon(props.icon));
    Reactive::Run([item, label] {
        auto text = label();
        item.Content(winrt::box_value(text));
        xaml::Automation::AutomationProperties::SetName(item, text);
    });
    if (props.badge) {
        auto badge = props.badge;
#if BERN_WINUI
        controls::InfoBadge info;
        item.InfoBadge(info);
        Reactive::Run([info, badge, ctx] {
            auto count = static_cast<int32_t>(std::llround(R::AsDouble(badge(ctx))));
            info.Value(count);
            info.Visibility(count > 0 ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
        });
#else
        // The system XAML's navigation items have no badge: the count
        // stands after the label.
        Reactive::Run([item, label, badge, ctx] {
            auto count = static_cast<int64_t>(std::llround(R::AsDouble(badge(ctx))));
            auto text = label();
            item.Content(winrt::box_value(count > 0 ? text + L"  " + winrt::to_hstring(count) : text));
        });
#endif
    }
    SidebarRegistry::Entry entry{registry->next++, value, name, label, item};
    if (auto style = props.style) {
        auto resources = SidebarResources(*style);
        if (!resources.empty()) ApplyThemedPaints(item, resources);
        if (style->corner) item.CornerRadius(xaml::CornerRadius{*style->corner, *style->corner, *style->corner, *style->corner});
        if (style->padding) item.Padding(xaml::Thickness{*style->padding, *style->padding, *style->padding, *style->padding});
        auto state = std::make_shared<StyleState>();
        auto restyle = [weak = winrt::make_weak(item), style, state] {
            if (auto element = weak.get()) MoveTo(element, *style, *state);
        };
        TrackState(item, state, restyle);
        entry.state = state;
        entry.restyle = restyle;
    }
    auto token = entry.token;
    registry->entries.push_back(entry);
    p.Add(item);
    registry->version.Bump();
    Reactive::OnCleanup([registry, token] {
        std::erase_if(registry->entries, [token](auto const& one) { return one.token == token; });
        registry->version.Bump();
    });
}

/// A titled group of sidebar items.
inline void SidebarSection(Parent const& p, Ctx const& ctx, Str title, Build const& children) {
    if (title) {
        controls::NavigationViewItemHeader heading;
        auto text = Bound(ctx, title);
        Reactive::Run([heading, text] { heading.Content(winrt::box_value(text())); });
        p.Add(heading);
    }
    children(p.Sub(), ctx);
}

struct SplitViewProps {
    char const* id = nullptr;
    Field selection;
    Get fallback;
    std::optional<SearchProps> search;
    /// `Sidebar(width:)`: the pane's width.
    std::optional<double> width;
    /// `Detail(titled:)`: whether the detail's header names the selected
    /// destination.
    Get titled;
    StyleDef const* sidebarStyle = nullptr;
    StyleDef const* detailStyle = nullptr;
    /// `Sidebar(collapsed:)`: session flag tracking whether the pane is collapsed.
    std::optional<Field> collapsed;
    /// `Sidebar(persist_width:)`: persist the user-dragged pane width across restarts.
    bool persistWidth = false;
    /// Stable sidebar identifier used with `windowId` when `persistWidth` is true.
    char const* persistKey = nullptr;
};

/// The first element under `node` (itself included) that `pick` accepts,
/// depth first, without looking inside icons.
inline xaml::FrameworkElement FirstUnder(xaml::DependencyObject const& node, std::function<bool(xaml::DependencyObject const&)> const& pick, int depth = 0) {
    if (!node || depth > 40) return nullptr;
    if (pick(node)) return node.try_as<xaml::FrameworkElement>();
    if (node.try_as<controls::IconElement>()) return nullptr;
    int32_t count = media::VisualTreeHelper::GetChildrenCount(node);
    for (int32_t i = 0; i < count; ++i)
        if (auto found = FirstUnder(media::VisualTreeHelper::GetChild(node, i), pick, depth + 1)) return found;
    return nullptr;
}

/// Line the sidebar header's icon and title up with the destinations':
/// its first picture or icon centered on their icon column, its first text
/// at their title column, as the header of a sidebar does elsewhere.
inline void AlignWithItems(controls::NavigationView const& view, xaml::FrameworkElement const& header) {
    auto icon = [](xaml::DependencyObject const& node) { return node.try_as<controls::IconElement>() || node.try_as<controls::Image>(); };
    auto text = [](xaml::DependencyObject const& node) { return static_cast<bool>(node.try_as<controls::TextBlock>()); };
    struct AlignState {
        bool aligned = false;
        double paneWidth = -1.0;
        double headerWidth = -1.0;
        uint32_t itemCount = 0;
    };
    auto state = std::make_shared<AlignState>();
    auto weakHeader = winrt::make_weak(header);
    auto align = [weakView = winrt::make_weak(view), weakHeader, icon, text, state](auto&&, auto&&) {
        auto view = weakView.get();
        auto header = weakHeader.get();
        if (!view || !header || !header.IsLoaded() || header.Visibility() != xaml::Visibility::Visible || !view.IsPaneOpen()
            || !view.XamlRoot() || !view.XamlRoot().Content())
            return;
        double paneW = view.OpenPaneLength();
        double headW = header.ActualWidth();
        uint32_t itemCount = view.MenuItems().Size();
        if (state->aligned && state->paneWidth == paneW && state->headerWidth == headW && state->itemCount == itemCount) return;
        controls::NavigationViewItem item{nullptr};
        for (auto entry : view.MenuItems())
            if ((item = entry.try_as<controls::NavigationViewItem>())) break;
        if (!item || !item.IsLoaded()) return;
        auto itemIcon = item.Icon().try_as<xaml::FrameworkElement>();
        auto itemText = FirstUnder(item, text);
        auto headerIcon = FirstUnder(header, icon);
        auto headerText = FirstUnder(header, text);
        if (!itemIcon || !itemText || !headerIcon || !headerText) return;
        auto root = view.XamlRoot().Content();
        try {
            auto x = [&](xaml::FrameworkElement const& e, double within) {
                return e.TransformToVisual(root).TransformPoint({static_cast<float>(within), 0}).X;
            };
            double move = x(itemIcon, itemIcon.ActualWidth() / 2) - x(headerIcon, headerIcon.ActualWidth() / 2);
            if (std::abs(move) > 0.5) {
                state->aligned = false;
                auto margin = header.Margin();
                margin.Left += move;
                header.Margin(margin);
                return;
            }
            double shift = x(itemText, 0) - x(headerText, 0);
            if (std::abs(shift) > 0.5) {
                state->aligned = false;
                auto margin = headerText.Margin();
                margin.Left = (std::max)(0.0, margin.Left + shift);
                headerText.Margin(margin);
                return;
            }
            state->aligned = true;
            state->paneWidth = paneW;
            state->headerWidth = headW;
            state->itemCount = itemCount;
        } catch (winrt::hresult_error const&) {
        }
    };
    auto layoutToken = header.LayoutUpdated(align);
    Reactive::OnCleanup([weakHeader, layoutToken] {
        if (auto header = weakHeader.get()) header.LayoutUpdated(layoutToken);
    });
}

#if BERN_WINUI
/// The button that folds the pane is the title bar's, beside the window's
/// icon, as in Windows 11 applications. With several split views in a
/// window, the one shown last has it.
inline int64_t paneToggleOwner = 0;

inline void PaneToggle(controls::TitleBar const& bar, controls::NavigationView const& view) {
    auto key = winrt::box_value(L"bern.paneToggle");
    int64_t token = ++paneToggleOwner;
    bar.Resources().Insert(key, winrt::box_value(token));
    // Not while a layer under the bars has faded the title bar out.
    bar.IsPaneToggleButtonVisible(bar.Opacity() > 0);
    auto owns = [key, token](controls::TitleBar const& bar) {
        return bar.Resources().HasKey(key) && winrt::unbox_value<int64_t>(bar.Resources().Lookup(key)) == token;
    };
    auto revoker = bar.PaneToggleRequested(winrt::auto_revoke, [owns, weakView = winrt::make_weak(view)](controls::TitleBar const& sender, auto&&) {
        if (!owns(sender)) return;
        if (auto view = weakView.get()) view.IsPaneOpen(!view.IsPaneOpen());
    });
    auto requested = std::make_shared<decltype(revoker)>(std::move(revoker));
    Reactive::OnCleanup([requested, owns, key, weakBar = winrt::make_weak(bar)] {
        requested->revoke();
        auto bar = weakBar.get();
        if (!bar || !owns(bar)) return;
        bar.Resources().Remove(key);
        bar.IsPaneToggleButtonVisible(false);
    });
}
#endif

/// A pane of no declared width takes the width its edge is dragged to, as
/// a sidebar's divider does elsewhere: at least as wide as on macOS, at
/// most half as wide again as the view's own 320.
inline constexpr double kPaneNarrowest = 180, kPaneWidest = 480;

inline std::wstring SidebarWidthRegPath(std::string const& windowId) {
    std::string bundle = (app && !app->catalog.bundleId.empty()) ? app->catalog.bundleId : "app";
    return L"Software\\" + std::wstring(Wide(bundle)) + L"\\SidebarWidths\\" + std::wstring(Wide(windowId));
}

inline std::optional<double> RestorePersistedSidebarWidth(std::string const& windowId, std::string const& sidebarId) {
    if (windowId.empty() || sidebarId.empty()) return std::nullopt;
    std::wstring subkey = SidebarWidthRegPath(windowId);
    std::wstring valueName = std::wstring(Wide(sidebarId));
    DWORD dw = 0;
    DWORD sz = sizeof(DWORD);
    if (RegGetValueW(HKEY_CURRENT_USER, subkey.c_str(), valueName.c_str(), RRF_RT_REG_DWORD, nullptr, &dw, &sz) != ERROR_SUCCESS)
        return std::nullopt;
    double saved = static_cast<double>(static_cast<int32_t>(dw));
    if (saved <= 0.0) return std::nullopt;
    return std::round((std::clamp)(saved, kPaneNarrowest, kPaneWidest));
}

inline void SavePersistedSidebarWidth(std::string const& windowId, std::string const& sidebarId, double width) {
    if (windowId.empty() || sidebarId.empty() || !std::isfinite(width) || width <= 0.0) return;
    double clamped = std::round((std::clamp)(width, kPaneNarrowest, kPaneWidest));
    std::wstring subkey = SidebarWidthRegPath(windowId);
    std::wstring valueName = std::wstring(Wide(sidebarId));
    HKEY key = nullptr;
    if (RegCreateKeyExW(HKEY_CURRENT_USER, subkey.c_str(), 0, nullptr, 0, KEY_SET_VALUE, nullptr, &key, nullptr) == ERROR_SUCCESS) {
        DWORD dw = static_cast<DWORD>(static_cast<int32_t>(clamped));
        RegSetValueExW(key, valueName.c_str(), 0, REG_DWORD, reinterpret_cast<BYTE const*>(&dw), sizeof(dw));
        RegCloseKey(key);
    }
}

/// The view has no divider of its own: an invisible strip over the open
/// pane's edge takes the pointer and shows the system's resize cursor.
inline xaml::FrameworkElement PaneSizer(controls::NavigationView const& view, std::function<void(double)> onCommit = nullptr) {
    controls::Grid strip;
    strip.Width(8);
    strip.HorizontalAlignment(xaml::HorizontalAlignment::Left);
    strip.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    strip.Background(media::SolidColorBrush(winrt::Windows::UI::Color{0, 0, 0, 0}));
    xaml::Automation::AutomationProperties::SetAccessibilityView(strip, xaml::Automation::Peers::AccessibilityView::Raw);
#if BERN_WINUI
    strip.as<xaml::IUIElementProtected>().ProtectedCursor(
        winrt::Microsoft::UI::Input::InputSystemCursor::Create(winrt::Microsoft::UI::Input::InputSystemCursorShape::SizeWestEast));
#else
    // System XAML has no cursor for an element: the island takes the
    // pointer's cursor as it moves.
    auto resize = [](auto&&, auto&&) { SetCursor(LoadCursorW(nullptr, IDC_SIZEWE)); };
    strip.PointerEntered(resize);
    strip.PointerMoved(resize);
#endif
    auto weakView = winrt::make_weak(view);
    auto weakStrip = winrt::make_weak(strip);
    // Only an open pane beside the content has an edge to drag.
    auto place = [weakView, weakStrip](bool closing = false) {
        auto view = weakView.get();
        auto strip = weakStrip.get();
        if (!view || !strip) return;
        bool shown = !closing && view.IsPaneOpen() && view.DisplayMode() == controls::NavigationViewDisplayMode::Expanded;
        strip.Visibility(shown ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
        strip.Margin(xaml::Thickness{view.OpenPaneLength() - 4, 0, 0, 0});
    };
    place();
    view.DisplayModeChanged([place](auto&&, auto&&) { place(); });
    view.PaneOpened([place](auto&&, auto&&) { place(); });
    view.PaneClosing([place](auto&&, auto&&) { place(true); });
    view.PaneClosed([place](auto&&, auto&&) { place(true); });
    view.RegisterPropertyChangedCallback(controls::NavigationView::OpenPaneLengthProperty(), [place](auto&&, auto&&) { place(); });

    struct Drag {
        bool down = false;
        double x = 0, from = 0;
        std::optional<double> lastCommitted;
    };
    auto drag = std::make_shared<Drag>();
    drag->lastCommitted = std::round((std::clamp)(view.OpenPaneLength(), kPaneNarrowest, kPaneWidest));
    auto commit = [drag, weakView, onCommit]() {
        if (!onCommit) return;
        auto view = weakView.get();
        if (!view) return;
        double width = std::round((std::clamp)(view.OpenPaneLength(), kPaneNarrowest, kPaneWidest));
        if (drag->lastCommitted && std::abs(*drag->lastCommitted - width) < 1.0) return;
        drag->lastCommitted = width;
        onCommit(width);
    };
    using PointerHandler = xaml::Input::PointerEventHandler;
    // Positions are taken in the view, which mirrors them right to left
    // as it mirrors the pane.
    strip.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(PointerHandler([drag, weakView](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const& args) {
        auto view = weakView.get();
        if (!view) return;
        auto point = args.GetCurrentPoint(view);
        if (!point.Properties().IsLeftButtonPressed()) return;
        drag->down = true;
        drag->x = point.Position().X;
        drag->from = view.OpenPaneLength();
        sender.as<xaml::UIElement>().CapturePointer(args.Pointer());
        args.Handled(true);
    })), true);
    strip.AddHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(PointerHandler([drag, weakView](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        auto view = weakView.get();
        if (!drag->down || !view) return;
        double width = drag->from + args.GetCurrentPoint(view).Position().X - drag->x;
        view.OpenPaneLength(std::round((std::clamp)(width, kPaneNarrowest, kPaneWidest)));
        args.Handled(true);
    })), true);
    strip.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(PointerHandler([drag, commit](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const& args) {
        if (!drag->down) return;
        drag->down = false;
        sender.as<xaml::UIElement>().ReleasePointerCapture(args.Pointer());
        commit();
    })), true);
    strip.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(PointerHandler([drag](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const& args) {
        if (!drag->down) return;
        drag->down = false;
        sender.as<xaml::UIElement>().ReleasePointerCapture(args.Pointer());
    })), true);
    strip.AddHandler(xaml::UIElement::PointerCaptureLostEvent(), winrt::box_value(PointerHandler([drag, commit](auto&&, auto&&) {
        if (!drag->down) return;
        drag->down = false;
        commit();
    })), true);
    return strip;
}

/// The navigation view of Windows applications: a pane of destinations
/// with optional search and content at its foot, and a detail page whose
/// header shows the selected destination, the detail's tools and back. The
/// pane collapses as the window narrows, and its button folds it to the
/// view's strip of icons; a pane of no declared width takes the width its
/// edge is dragged to.
inline void SplitView(Parent const& p, Ctx const& ctx, SplitViewProps props, Build const& searchResults, Build const& header, Build const& footer, Build const& sidebar,
    Build const& detail, Build const& detailFooter = nullptr) {
    if (ctx.page) ctx.page->HideHeader(ctx.shown);
    controls::NavigationView view;
    view.IsBackButtonVisible(controls::NavigationViewBackButtonVisible::Collapsed);
    view.IsSettingsVisible(false);
    view.PaneDisplayMode(controls::NavigationViewPaneDisplayMode::Auto);
    // The pane stays open at the usual window widths.
    view.ExpandedModeThresholdWidth(600);
    view.CompactModeThresholdWidth(400);
    view.AlwaysShowHeader(false);
#if BERN_WINUI
    view.IsTitleBarAutoPaddingEnabled(false);
    // The button that folds the pane is in the title bar, in every mode.
    view.IsPaneToggleButtonVisible(false);
    if (ctx.win && ctx.win->titleBar) PaneToggle(ctx.win->titleBar, view);
#else
    // Windows 10's: the button at the top of the pane, in every mode (the
    // system's title bar takes none).
    view.IsPaneToggleButtonVisible(true);
#endif
    MarkFill(view);
    if (props.sidebarStyle && props.sidebarStyle->base.background) {
        auto const& bg = *props.sidebarStyle->base.background;
        ApplyThemedPaints(view, {
            {L"NavigationViewExpandedPaneBackground", bg},
            {L"NavigationViewDefaultPaneBackground", bg},
            {L"NavigationViewTopPaneBackground", bg},
        });
    }
    auto registry = std::make_shared<SidebarRegistry>();
    registry->view = view;
    registry->ctx = ctx;
    registry->selection = props.selection;
    registry->fallback = props.fallback;
    auto selection = props.selection;
    if (props.search && props.search->field) {
        auto box = SearchBox(ctx, *props.search);
        if (searchResults) AttachSearchResults(box, ctx, *props.search, searchResults);
        view.AutoSuggestBox(box);
    }
    std::string persistWinId = ctx.win ? ctx.win->Def().id : "";
    std::string persistSidebarId = props.persistKey ? props.persistKey : (props.id ? props.id : "sidebar");
    if (props.width) view.OpenPaneLength(*props.width);
    else if (props.persistWidth) {
        if (auto saved = RestorePersistedSidebarWidth(persistWinId, persistSidebarId))
            view.OpenPaneLength(*saved);
    }
    // Content pinned above the pane's list, lined up with the
    // destinations. The title bar above names the window.
    if (header) {
        auto top = MakeFlex(false, 8, xaml::Thickness{0, 8, 12, 8});
        header(Parent::Aligned(top, xaml::HorizontalAlignment::Stretch, std::nullopt), ctx.WithShell());
        view.PaneHeader(top);
        AlignWithItems(view, top);
    }
    auto inner = ctx.WithShell();
    inner.sidebar = registry;
    sidebar(Parent::Into(Children::OfVector<IInspectable>(view.MenuItems())), inner);
    if (footer) {
        auto foot = MakeFlex(false, 8, xaml::Thickness{12, 8, 12, 12});
        footer(Parent::Aligned(foot, xaml::HorizontalAlignment::Stretch, std::nullopt), ctx.WithShell());
        view.PaneFooter(foot);
    }
    // The header and footer belong to the open pane: folded to its strip of
    // icons, the pane shows only the destinations, as a sidebar folded away
    // elsewhere takes its header and footer with it.
    auto parts = [weakView = winrt::make_weak(view)](bool open) {
        auto view = weakView.get();
        if (!view) return;
        auto shown = open ? xaml::Visibility::Visible : xaml::Visibility::Collapsed;
        for (auto part : {view.PaneHeader(), view.PaneFooter()})
            if (auto element = part.try_as<xaml::UIElement>()) element.Visibility(shown);
    };
    auto updatingPane = std::make_shared<bool>(false);
    auto recordingPane = std::make_shared<bool>(false);
    auto collapsed = props.collapsed;
    auto syncOpen = [weakView = winrt::make_weak(view), updatingPane, parts](bool open) {
        auto view = weakView.get();
        if (!view) return;
        if (view.IsPaneOpen() != open) {
            *updatingPane = true;
            view.IsPaneOpen(open);
            *updatingPane = false;
        }
        parts(open);
    };
    if (collapsed) {
        bool wantOpen = !Reactive::Untrack([&] { return R::Truthy(ctx.Read(*collapsed)); });
        syncOpen(wantOpen);
        Reactive::Run([ctx, collapsed, syncOpen, recordingPane] {
            bool open = !R::Truthy(ctx.Read(*collapsed));
            if (*recordingPane) return;
            Reactive::Untrack([&] {
                syncOpen(open);
                return 0;
            });
        });
    }
    auto recordPane = [weakView = winrt::make_weak(view), updatingPane, recordingPane, collapsed, ctx](bool open) {
        if (!collapsed || *updatingPane) return;
        auto view = weakView.get();
        if (!view) return;
        // Only persist wide-window toggles; automatic narrow-window folding leaves the user's preference intact.
        double width = view.ActualWidth();
        if (width <= 0 || width < view.ExpandedModeThresholdWidth()) return;
        bool wantCollapsed = !open;
        if (R::Truthy(ctx.Peek(*collapsed)) != wantCollapsed) {
            *recordingPane = true;
            ctx.Write(*collapsed, Value::Bool(wantCollapsed));
            *recordingPane = false;
        }
    };
    auto restoreWide = [weakView = winrt::make_weak(view), collapsed, ctx, syncOpen, parts] {
        auto view = weakView.get();
        if (!view) return;
        if (collapsed && view.DisplayMode() == controls::NavigationViewDisplayMode::Expanded) {
            bool wantOpen = !R::Truthy(ctx.Peek(*collapsed));
            syncOpen(wantOpen);
        } else {
            parts(view.IsPaneOpen());
        }
    };
    view.PaneOpening([parts, recordPane](auto&&, auto&&) {
        parts(true);
        recordPane(true);
    });
    view.PaneClosing([parts, recordPane](auto&&, auto&&) {
        parts(false);
        recordPane(false);
    });
    view.DisplayModeChanged([restoreWide](auto&&, auto&&) { restoreWide(); });
    view.Loaded([restoreWide](auto&&, auto&&) { restoreWide(); });

    Reactive::Run([registry, ctx, selection] {
        registry->version.Track();
        auto value = ctx.Read(selection);
        Reactive::Untrack([&] {
            auto view = registry->view;
            auto entry = registry->Selected(value);
            IInspectable item = entry ? IInspectable(entry->item) : nullptr;
            if (view.SelectedItem() != item) {
                registry->updating = true;
                registry->Rest(true);
                view.SelectedItem(item);
                registry->Rest(false);
                registry->updating = false;
            }
            for (auto& one : registry->entries) {
                bool selected = entry && one.token == entry->token;
                if (!one.lastSelected || *one.lastSelected != selected) {
                    one.lastSelected = selected;
                    one.item.FontWeight(WeightNamed(selected ? "bold" : "regular"));
                    if (one.state && one.state->selected != selected) {
                        one.state->selected = selected;
                        one.restyle();
                    }
                } else if (one.state && one.state->selected != selected) {
                    one.state->selected = selected;
                    one.restyle();
                }
            }
            if (!entry && !registry->settling) {
                registry->settling = true;
                std::weak_ptr<SidebarRegistry> weak = registry;
                Host::Post([weak] {
                    if (auto registry = weak.lock()) registry->Settle();
                });
            }
            return 0;
        });
    });
    // A click or a key chooses an item: the view raises ItemInvoked, then
    // measures its pills, then raises SelectionChanged.
    view.ItemInvoked([weak = std::weak_ptr<SidebarRegistry>(registry), ctx, selection](auto&&, controls::NavigationViewItemInvokedEventArgs const& args) {
        auto registry = weak.lock();
        if (!registry || registry->updating) return;
        auto current = registry->Selected(ctx.Peek(selection));
        if (current && current->item == args.InvokedItemContainer()) return;
        registry->Rest(true);
        // Should the selection stay, nothing raises SelectionChanged.
        std::weak_ptr<SidebarRegistry> later = registry;
        Host::Post([later] {
            if (auto registry = later.lock(); registry && registry->resting) registry->Rest(false);
        });
    });
    view.SelectionChanged([weak = std::weak_ptr<SidebarRegistry>(registry), ctx, selection](auto&&, controls::NavigationViewSelectionChangedEventArgs const& args) {
        auto registry = weak.lock();
        if (registry && registry->resting && !registry->updating) registry->Rest(false);
        if (!registry || registry->updating || !args.SelectedItem()) return;
        for (auto const& entry : registry->entries)
            if (entry.item == args.SelectedItem()) ctx.Write(selection, entry.value);
    });

    TextFn selectedLabel = [registry, ctx, selection] {
        registry->version.Track();
        auto value = ctx.Read(selection);
        if (auto entry = registry->Selected(value)) return entry->label();
        return winrt::hstring();
    };
    auto page = std::make_shared<Page>();
    page->win = ctx.win;
    // Untitled, the detail's pages show their own titles.
    bool titled = !props.titled || Reactive::Untrack([&] { return R::Truthy(props.titled(ctx)); });
    auto bar = Header(page, selectedLabel, titled);
    bar.Margin(xaml::Thickness{24, 8, 24, 8});
    controls::Grid body;
    controls::RowDefinition top;
    top.Height(AutoLength());
    controls::RowDefinition rest;
    rest.Height(Star());
    body.RowDefinitions().Append(top);
    body.RowDefinitions().Append(rest);
    body.Children().Append(bar);
    auto content = MakeFlex();
    controls::Grid::SetRow(content.as<xaml::FrameworkElement>(), 1);
    body.Children().Append(content);
    controls::Panel footerHost = nullptr;
    if (detailFooter) {
        controls::RowDefinition bottom;
        bottom.Height(AutoLength());
        body.RowDefinitions().Append(bottom);
        footerHost = MakeFlex(false, 0);
        controls::Grid::SetRow(footerHost.as<xaml::FrameworkElement>(), 2);
        body.Children().Append(footerHost);
    }
    if (props.detailStyle && props.detailStyle->base.background) {
        PaintWith<controls::Grid>(body, L"Grid", L"Background", *props.detailStyle->base.background,
            +[](controls::Grid const& grid, media::Brush const& brush) { grid.Background(brush); });
    }
    view.Content(body);
    detail(Parent::Of(content), ctx.WithPage(page).WithShell());
    if (detailFooter && footerHost) {
        detailFooter(Parent::Aligned(footerHost, xaml::HorizontalAlignment::Stretch, std::nullopt), ctx.WithShell());
    }

    if (props.id)
        Controls::Register(ctx, props.id, "sidebar", selectedLabel, nullptr,
            Actions{.select = [registry, ctx, selection](std::string const& name) {
                        for (auto const& entry : registry->entries)
                            if (entry.name == name) {
                                ctx.Write(selection, entry.value);
                                return true;
                            }
                        return false;
                    },
                .value = [registry, ctx, selection]() -> std::optional<std::string> {
                    if (auto entry = registry->Selected(ctx.Peek(selection))) return entry->name;
                    return std::nullopt;
                }});
    if (props.width) {
        p.Add(view);
        return;
    }
    controls::Grid frame;
    MarkFill(frame);
    frame.Children().Append(view);
    if (props.persistWidth) {
        frame.Children().Append(PaneSizer(view, [persistWinId, persistSidebarId](double width) {
            SavePersistedSidebarWidth(persistWinId, persistSidebarId, width);
        }));
    } else {
        frame.Children().Append(PaneSizer(view));
    }
    p.Add(frame);
}

/// Push navigation over a typed route path. The root content stays mounted
/// under pushed destinations, so its subscriptions, players and scroll
/// position survive going back; the top route's destination is built on
/// top, and the page header offers back.
inline void Navigation(Parent const& p, Ctx const& ctx, char const* id, Field path, Build const& content, char const* variable, Build destination) {
    controls::Grid stack;
    MarkFill(stack);
    auto root = MakeFlex();
    auto top = MakeFlex();
    top.Visibility(xaml::Visibility::Collapsed);
    stack.Children().Append(root);
    stack.Children().Append(top);
    auto inner = ctx.WithNav(path);
    // The root's tools show only while the root is.
    Cell<bool> rootShown(true);
    content(Parent::Of(root), inner.WithShown(rootShown));

    std::function<bool()> back = [ctx, path] {
        auto routes = R::AsList(ctx.Peek(path));
        if (routes.empty()) return false;
        Values shorter(routes.begin(), routes.end() - 1);
        ctx.Write(path, Value::List(std::move(shorter)));
        return true;
    };
    for (auto [key, modifiers] : {std::pair{winrt::Windows::System::VirtualKey::Escape, winrt::Windows::System::VirtualKeyModifiers::None},
             std::pair{winrt::Windows::System::VirtualKey::Left, winrt::Windows::System::VirtualKeyModifiers::Menu}}) {
        xaml::Input::KeyboardAccelerator accelerator;
        accelerator.Key(key);
        accelerator.Modifiers(modifiers);
        accelerator.Invoked([back, shown = ctx.shown](auto&&, xaml::Input::KeyboardAcceleratorInvokedEventArgs const& args) {
            if (!IsShownPeeked(shown)) return;
            args.Handled(back());
        });
        top.KeyboardAccelerators().Append(accelerator);
    }
    top.KeyboardAcceleratorPlacementMode(xaml::Input::KeyboardAcceleratorPlacementMode::Hidden);

    auto slot = Slot::In(Parent::Of(top));
    auto page = ctx.page;
    std::string name = variable;
    Reactive::Run([root, top, slot, rootShown, inner, page, back, destination, name, ctx, path]() mutable {
        auto routes = R::AsList(ctx.Read(path));
        rootShown.Set(routes.empty());
        if (routes.empty()) {
            root.Visibility(xaml::Visibility::Visible);
            top.Visibility(xaml::Visibility::Collapsed);
            slot->Clear();
            return;
        }
        auto route = routes.back();
        auto routeCtx = inner.WithLocal(name, [route] { return route; });
        slot->Fill([&](Parent const& region) {
            if (page) page->PushBack([back] { back(); }, routeCtx.shown);
            destination(region, routeCtx);
        });
        root.Visibility(xaml::Visibility::Collapsed);
        top.Visibility(xaml::Visibility::Visible);
    });
    if (id)
        Controls::Register(ctx, id, "navigation", [] { return winrt::hstring(); }, nullptr,
            Actions{.back = back, .value = [ctx, path] { return std::optional<std::string>(std::to_string(R::AsList(ctx.Peek(path)).size())); }});
    p.Add(stack);
}

/// A row that pushes its route on the enclosing navigation.
inline void NavLink(Parent const& p, Ctx const& ctx, char const* id, Get route, Str label, Build const& children) {
    auto content = MakeFlex(true, 8);
    children(Parent::Aligned(content, std::nullopt, xaml::VerticalAlignment::Center), ctx);
    std::function<void()> activate = [ctx, route] {
        if (!ctx.nav) return;
        auto routes = R::AsList(ctx.Peek(*ctx.nav));
        Values longer(routes.begin(), routes.end());
        longer.push_back(route(ctx));
        ctx.Write(*ctx.nav, Value::List(std::move(longer)));
    };
    controls::Grid inside;
    inside.ColumnSpacing(12);
    inside.ColumnDefinitions().Append(Column(Star()));
    inside.ColumnDefinitions().Append(Column(AutoLength()));
    inside.Children().Append(content);
    auto chevron = Icons::Icon("chevron.right", 12);
    chevron.VerticalAlignment(xaml::VerticalAlignment::Center);
    controls::Grid::SetColumn(chevron, 1);
    inside.Children().Append(chevron);
    controls::Button button;
    button.Content(inside);
    button.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    button.HorizontalContentAlignment(xaml::HorizontalAlignment::Stretch);
    SetRole(button, L"bern-fill-width");
    if (p.isList) {
        button.Padding(xaml::Thickness{16, 12, 16, 12});
        button.MinHeight(56);
    } else {
        Styles::MakeSubtle(button);
        button.Padding(xaml::Thickness{16, 12, 16, 12});
    }
    auto text = Bound(ctx, label);
    BindName(button, text);
    button.Click([activate](auto&&, auto&&) { activate(); });
    p.Add(button);
    if (ctx.nav) Controls::Register(ctx, id, "link", text, nullptr, Actions{.activate = activate});
}

/// A tab of `Tabs`.
struct TabSpec {
    Get value;
    std::variant<char const*, std::function<std::string(Ctx const&)>> name = "";
    Str label;
    char const* icon = nullptr;
    /// `display: icon`: the icon alone, the label its accessible name and
    /// tooltip.
    bool iconOnly = false;
    Build build;
};

/// The tabs of a `Tabs`, which may come and go: each registers while it is
/// mounted. Visited tabs build lazily and stay alive in a bounded LRU cache.
struct TabsRegistry {
    struct Entry {
        int64_t token = 0;
        Value value;
        std::string name;
        Str label;
        Build build;
        xaml::UIElement item{nullptr};
    };
    std::vector<Entry> entries;
    Ctx ctx;
    Field selection;
    Get fallback;
    bern::Version version;
    int64_t next = 1;
    bool updating = false;
    bool settling = false;
    std::function<std::optional<uint32_t>(xaml::UIElement const&)> position;
    std::function<void(TabsRegistry&, xaml::UIElement const&)> show;
    std::function<void(int64_t)> evict;

    Entry const* Selected(Value const& value) const {
        for (auto const& entry : entries)
            if (entry.value == value) return &entry;
        return nullptr;
    }

    void Settle() {
        settling = false;
        if (entries.empty() || Selected(ctx.Peek(selection))) return;
        std::optional<Value> back;
        if (fallback) {
            auto wanted = Reactive::Untrack([&] { return fallback(ctx); });
            if (Selected(wanted)) back = wanted;
        }
        if (!back) {
            Entry const* first = nullptr;
            uint32_t best = UINT32_MAX;
            for (auto const& entry : entries)
                if (auto at = position(entry.item); at && *at < best) {
                    best = *at;
                    first = &entry;
                }
            if (first) back = first->value;
        }
        if (back) ctx.Write(selection, *back);
    }
};

struct TabsProps {
    char const* id = nullptr;
    Field selection;
    Get fallback;
};

/// `TabAccessory`: a bar kept under the pages while `shown` holds.
struct TabAccessory {
    Get shown;
    Build build;
};

/// Tabs as a selector in the page header, as Windows Settings pages show
/// them: a selector bar in WinUI 3, a row of toggle buttons in the system
/// XAML, which has none.
inline void Tabs(Parent const& p, Ctx const& ctx, TabsProps props, Build const& tabs, TabAccessory const& accessory = {}) {
    auto registry = std::make_shared<TabsRegistry>();
    registry->ctx = ctx;
    registry->selection = props.selection;
    registry->fallback = props.fallback;
    auto selection = props.selection;
    xaml::FrameworkElement selector{nullptr};
    Parent items;
#if BERN_WINUI
    controls::SelectorBar bar;
    selector = bar;
    auto list = Children::OfVector<controls::SelectorBarItem>(bar.Items());
    items = Parent::Into(list);
    registry->position = list->find;
    registry->show = [bar](TabsRegistry& tabs, xaml::UIElement const& item) {
        auto chosen = item ? item.as<controls::SelectorBarItem>() : nullptr;
        if (bar.SelectedItem() == chosen) return;
        tabs.updating = true;
        bar.SelectedItem(chosen);
        tabs.updating = false;
    };
    bar.SelectionChanged([weak = std::weak_ptr<TabsRegistry>(registry), ctx, selection](controls::SelectorBar const& sender, auto&&) {
        auto registry = weak.lock();
        if (!registry || registry->updating || !sender.SelectedItem()) return;
        for (auto const& entry : registry->entries)
            if (entry.item == sender.SelectedItem()) ctx.Write(selection, entry.value);
    });
#else
    controls::StackPanel row;
    row.Orientation(controls::Orientation::Horizontal);
    row.Spacing(2);
    selector = row;
    items = Parent::Of(row);
    auto list = Children::Of(row);
    registry->position = list->find;
    registry->show = [](TabsRegistry& tabs, xaml::UIElement const& item) {
        for (auto const& entry : tabs.entries)
            entry.item.as<controls::Primitives::ToggleButton>().IsChecked(entry.item == item);
    };
#endif
    auto pages = KeepAlivePages::Create(3);
    pages->AttachWindow(ctx);
    registry->evict = [pages](int64_t token) { pages->EvictKey(token); };
    if (ctx.page) ctx.page->PushTitleWidget(selector, ctx.shown);
    else p.Add(selector);
    auto inner = ctx;
    inner.tabs = registry;
    tabs(items, inner);
    auto shown = std::make_shared<int64_t>(0);
    Reactive::Run([registry, ctx, selection, pages, shown] {
        registry->version.Track();
        auto value = ctx.Read(selection);
        Reactive::Untrack([&] {
            auto entry = registry->Selected(value);
            registry->show(*registry, entry ? entry->item : nullptr);
            if (!entry) {
                *shown = 0;
                pages->HideAll();
                if (!registry->settling) {
                    registry->settling = true;
                    std::weak_ptr<TabsRegistry> weak = registry;
                    Host::Post([weak] {
                        if (auto registry = weak.lock()) registry->Settle();
                    });
                }
                return 0;
            }
            if (*shown == entry->token) return 0;
            *shown = entry->token;
            auto build = entry->build;
            pages->Activate(entry->token, Value::Unit(), [&](Parent const& region, Cell<bool> pageShown, Cell<Value>, std::shared_ptr<PageSurfaceRegistry> const& surfaces) {
                build(region, ctx.WithShell().WithShown(pageShown).WithPageSurfaces(surfaces));
            });
            return 0;
        });
    });
    if (props.id)
        Controls::Register(ctx, props.id, "tabs",
            [registry, ctx, selection] {
                registry->version.Track();
                auto entry = registry->Selected(ctx.Read(selection));
                return entry && entry->label ? entry->label(ctx) : winrt::hstring();
            },
            nullptr,
            Actions{.select = [registry, ctx, selection](std::string const& name) {
                        for (auto const& entry : registry->entries)
                            if (entry.name == name) {
                                ctx.Write(selection, entry.value);
                                return true;
                            }
                        return false;
                    },
                .value = [registry, ctx, selection]() -> std::optional<std::string> {
                    if (auto entry = registry->Selected(ctx.Peek(selection))) return entry->name;
                    return std::nullopt;
                }});
    p.Add(pages->container);
    // The accessory below the pages, on a card as a raised bar.
    if (accessory.build) {
        controls::Grid row;
        auto card = Card(row);
        card.Margin(xaml::Thickness{12, 6, 12, 6});
        card.Padding(xaml::Thickness{8, 0, 8, 0});
        card.MinHeight(48);
        accessory.build(Parent::Of(row), ctx.WithShell());
        if (auto shown = accessory.shown)
            Reactive::Run([card, shown, ctx] {
                card.Visibility(R::Truthy(shown(ctx)) ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
            });
        p.Add(card);
    }
}

/// One tab; part of its `Tabs` while mounted.
inline void Tab(Parent const& p, Ctx const& ctx, TabSpec spec) {
    auto registry = ctx.tabs;
    if (!registry || !spec.value) return;
    TabsRegistry::Entry entry;
    entry.token = registry->next++;
    entry.value = Reactive::Untrack([&] { return spec.value(ctx); });
    entry.name = std::holds_alternative<char const*>(spec.name) ? std::string(std::get<char const*>(spec.name))
                                                                  : Reactive::Untrack([&] { return std::get<1>(spec.name)(ctx); });
    entry.label = spec.label;
    entry.build = spec.build;
    auto label = spec.label;
    bool iconOnly = spec.iconOnly && spec.icon;
#if BERN_WINUI
    controls::SelectorBarItem item;
    if (spec.icon) item.Icon(Icons::Icon(spec.icon));
    if (label && !iconOnly)
        Reactive::Run([item, label, ctx] {
            auto lang = Wide(bern::Text::Language());
            auto shown = label(ctx);
            bool langChanged = item.Language() != lang;
            if (langChanged) item.Language(lang);
            if (langChanged && item.Text() == shown && !shown.empty()) item.Text(L"");
            item.Text(shown);
        });
#else
    controls::Primitives::ToggleButton item;
    if (iconOnly) item.Content(Icons::Icon(spec.icon));
    else if (label) Reactive::Run([item, label, ctx] { item.Content(winrt::box_value(label(ctx))); });
    auto value = entry.value;
    auto selection = registry->selection;
    auto clickCtx = ctx;
    clickCtx.tabs.reset();
    item.Click([clickCtx, selection, value](auto&&, auto&&) { clickCtx.Write(selection, value); });
#endif
    if (iconOnly && label)
        Reactive::Run([item, label, ctx] {
            auto name = label(ctx);
            xaml::Automation::AutomationProperties::SetName(item, name);
            controls::ToolTipService::SetToolTip(item, winrt::box_value(name));
        });
    entry.item = item;
    auto token = entry.token;
    registry->entries.push_back(entry);
    p.Add(item);
    registry->version.Bump();
    Reactive::OnCleanup([registry, token] {
        std::erase_if(registry->entries, [token](auto const& one) { return one.token == token; });
        if (registry->evict) registry->evict(token);
        registry->version.Bump();
    });
}

/// Chooses one layout by the width available to it and the breakpoints of
/// `[layouts]`: a size without a layout of its own shows the next larger
/// one, else the next smaller. Engine state and drafts live outside the
/// element tree, so switching keeps them; controls with the same id in
/// every layout are the same control.
inline void Adaptive(Parent const& p, Ctx const& ctx, char const* id, std::array<Build, 4> layouts) {
    auto holder = MakeFlex(false, p.isList ? (kWinUI ? 4 : 2) : 8);
    holder.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    // It takes the width it is given, which it judges the layout size by.
    MarkFullWidth(holder);
    static char const* const kSizes[] = {"compact", "medium", "expanded", "large"};
    auto const& catalog = app->catalog;
    auto sizeOf = [&catalog](double width) {
        return width < catalog.compactBelow.value_or(0) ? 0
            : catalog.mediumBelow && width < *catalog.mediumBelow ? 1
            : !catalog.expandedBelow || width < *catalog.expandedBelow ? 2
            : 3;
    };
    // Until it has measured the room it is given, the window's width
    // stands in: the room is no wider, so a layout built as a narrow window
    // opens, or inserted into it later, is right from its first build.
    Cell<int> size(sizeOf(ctx.win ? ctx.win->width : INFINITY));
    holder.SizeChanged([size, sizeOf](auto&&, xaml::SizeChangedEventArgs const& args) mutable {
        // A hidden layout has no width to judge by; it keeps its size.
        double width = args.NewSize().Width;
        if (width > 0) size.Set(sizeOf(width));
    });
    auto shared = std::make_shared<std::array<Build, 4>>(std::move(layouts));
    auto layoutFor = [shared](int wanted) -> int {
        if ((*shared)[wanted]) return wanted;
        for (int larger = wanted + 1; larger < 4; ++larger)
            if ((*shared)[larger]) return larger;
        for (int smaller = wanted - 1; smaller >= 0; --smaller)
            if ((*shared)[smaller]) return smaller;
        return -1;
    };
    auto region = p.isList ? Parent::OfList(holder) : Parent::Of(holder);
    region.fillRows = p.fillRows;
    auto slot = Slot::In(region);
    auto shown = std::make_shared<int>(-2);
    Reactive::Run([size, shared, layoutFor, slot, ctx, shown] {
        int layout = layoutFor(size.Get());
        if (layout == *shown) return;
        *shown = layout;
        if (layout < 0) slot->Clear();
        else slot->Fill([&](Parent const& target) { (*shared)[layout](target, ctx); });
    });
    if (id)
        Controls::Register(ctx, id, "adaptive", [] { return winrt::hstring(); }, nullptr,
            Actions{.value = [size] { return std::optional<std::string>(kSizes[size.Peek()]); }});
    p.Add(holder);
}

// ---------------------------------------------------------------------------
// Queries: the result of an asynchronous query. The subscription belongs to
// the window instance and ends with this view; parameters are sent again
// only when they change, and only the current answer is shown.

/// A query's state: 0 idle, 1 loading, 2 ready, 3 refreshing, 4 failed.
struct QueryState {
    uint64_t version = 0;
    uint8_t phase = 0;
    std::optional<Value> data;
    std::optional<Failure> error;
    bool operator==(QueryState const& other) const {
        return version == other.version && phase == other.phase && data == other.data && (error.has_value() == other.error.has_value());
    }
};

struct QueryProps {
    char const* id = nullptr;
    int query = 0;
    std::vector<Get> params;
    Str loading;
    Str failed;
    Str empty;
    char const* icon = nullptr;
    char const* variable = "item";
    bool grouped = false;
    Build statusHeader;
    Build skeleton;
};

inline std::optional<QueryState> ReadQueryState(Bytes const& bytes, BType const& result) {
    try {
        Reader reader(bytes);
        QueryState state;
        state.version = reader.U64();
        state.phase = reader.U8();
        auto const& types = app->catalog.types;
        if (state.phase == 2 || state.phase == 3) state.data = Codec::Decode(result, types, reader);
        if (state.phase == 4) {
            if (reader.U8() == 1) state.data = Codec::Decode(result, types, reader);
            state.error = Failure{reader.Text(), reader.Text()};
        }
        return state;
    } catch (DecodeError const&) {
        return std::nullopt;
    }
}

/// What the template shows of the data: nothing when the result is empty and
/// the declaration has an empty state.
inline std::optional<Value> ShownData(Value const& data, BType const& result, bool hasEmpty) {
    if (data.kind == Value::Kind::List && result.kind == BType::Kind::List && hasEmpty && data.Items().empty()) return std::nullopt;
    if (data.kind == Value::Kind::Optional) return R::Some(data);
    return data;
}

inline void PresentQuery(Parent const&, Ctx const&, QueryProps const&, Build const&, BType const&, Cell<QueryState> const&, std::function<void()> const&);

// The calling scope owns the subscription. Only the returned builder mounts UI.
inline Build OwnQuery(Ctx const& ctx, QueryProps props, Build const& templ) {
    auto const& commands = app->catalog.commands;
    if (props.query < 0 || props.query >= static_cast<int>(commands.size())) return [](Parent const&, Ctx const&) {};
    auto const& spec = commands[props.query];
    auto result = spec.result;
    Cell<QueryState> state;
    auto receive = [state, result](Bytes const& bytes) mutable {
        if (auto next = ReadQueryState(bytes, result); next && next->version >= state.Peek().version) state.Set(*next);
    };
    std::optional<uint64_t> subscription;
    {
        if (ctx.win) ctx.win->hasWindowScopedResource = true;
        auto opened = Host::Take(bern_query_open(Host::handle, static_cast<uint32_t>(ctx.win->kind), ctx.win->generation, static_cast<uint32_t>(props.query)));
        Reader openReader(opened);
        if (auto failure = Host::Status(opened, openReader)) {
            QueryState failedState;
            failedState.phase = 4;
            failedState.error = failure;
            state.Set(failedState);
        } else {
            subscription = openReader.U64();
        }
    }
    if (subscription) {
        auto id = *subscription;
        Host::queries[id] = receive;
        Reactive::OnImmediateCleanup([id] {
            Host::queries.erase(id);
            if (Host::handle) bern_query_close(Host::handle, id);
        });
    }
    auto request = [subscription, receive](Bytes const& bytes) mutable {
        if (!subscription || !Host::handle) return;
        auto reply = Host::Take(bern_query_request(Host::handle, *subscription, bytes.data(), bytes.size()));
        Reader reader(reply);
        if (!Host::Status(reply, reader)) receive(Bytes(reply.begin() + 1, reply.end()));
    };
    auto params = std::make_shared<std::vector<Get>>(std::move(props.params));
    auto paramTypes = spec.params;
    auto encode = [params, paramTypes, ctx] {
        Writer w;
        for (size_t i = 0; i < params->size() && i < paramTypes.size(); ++i) Codec::Encode((*params)[i](ctx), paramTypes[i], app->catalog.types, w);
        return w.bytes;
    };
    auto sent = std::make_shared<std::optional<Bytes>>();
    Reactive::Run([encode, sent, request]() mutable {
        auto bytes = encode();
        if (*sent && **sent == bytes) return;
        *sent = bytes;
        Reactive::Untrack([&] { request(bytes); return 0; });
    });
    std::function<void()> retry = [encode, sent, request]() mutable {
        auto bytes = Reactive::Untrack([&] { return encode(); });
        *sent = bytes;
        request(bytes);
    };

    return [props = std::move(props), templ, result, state, retry](Parent const& p, Ctx const& c) {
        if (!props.grouped) {
            PresentQuery(p, c, props, templ, result, state, retry);
            return;
        }
        // Place and Decorate attach to what a builder adds on mount. The
        // status and data regions keep updating inside that same element.
        // Use FlexPanel (not StackPanel) so ScrollView and Spacer children
        // receive bounded vertical space instead of infinite measure height.
        auto group = MakeFlex(false, 0);
        auto inside = p.isList ? Parent::OfList(group) : Parent::Of(group);
        inside.fillRows = p.fillRows;
        PresentQuery(inside, c, props, templ, result, state, retry);
        p.Add(group);
    };
}

inline void Query(Parent const& p, Ctx const& ctx, QueryProps props, Build const& templ) {
    OwnQuery(ctx, std::move(props), templ)(p, ctx);
}

inline void PresentQuery(Parent const& p, Ctx const& ctx, QueryProps const& props, Build const& templ, BType const& result, Cell<QueryState> const& state, std::function<void()> const& retry) {
    bool hasEmpty = static_cast<bool>(props.empty);
    // Which status to show, and whether the template shows data.
    auto key = [state, result, hasEmpty]() -> std::string {
        auto const& current = state.Get();
        auto visible = current.data ? ShownData(*current.data, result, hasEmpty) : std::nullopt;
        if (current.phase == 1 || (current.phase == 0 && !current.data)) return "loading";
        if (current.phase == 4 && !current.data) return "failed";
        if (!visible && hasEmpty) return "empty";
        return "data";
    };
    auto textOf = [ctx](Str const& text, char const* fallback) -> TextFn {
        if (text) return [ctx, text] { return text(ctx); };
        std::string keyName = fallback;
        return [keyName] { return bern::Text::Tr(keyName); };
    };
    auto loadingText = textOf(props.loading, "bern.query.loading");
    auto failedText = textOf(props.failed, "bern.query.failed");
    auto emptyText = textOf(props.empty, "");
    std::string iconName = props.icon ? props.icon : "tray";
    auto add = [](Parent const& target, xaml::FrameworkElement const& element) {
        if (target.isList) target.Add(Card(element));
        else target.Add(element);
    };
    auto retryButton = [retry] {
        controls::Button button;
        Reactive::Run([button] { button.Content(winrt::box_value(bern::Text::Tr("bern.query.retry"))); });
        button.Click([retry](auto&&, auto&&) { retry(); });
        return button;
    };
    auto ring = [](double size) {
        controls::ProgressRing ring;
        ring.IsActive(true);
        ring.Width(size);
        ring.Height(size);
        return ring;
    };
    auto status = [](std::string const& glyph, TextFn const& title, xaml::FrameworkElement const& action) {
        // A status fills across what it stands in, centered there.
        controls::StackPanel column;
        column.Spacing(8);
        SetRole(column, L"bern-fill-width");
        column.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        column.Margin(xaml::Thickness{0, 24, 0, 24});
        auto symbol = Icons::Icon(glyph, 32);
        symbol.HorizontalAlignment(xaml::HorizontalAlignment::Center);
        column.Children().Append(symbol);
        auto heading = TextOf(title);
        heading.HorizontalAlignment(xaml::HorizontalAlignment::Center);
        heading.TextAlignment(xaml::TextAlignment::Center);
        if (auto style = Styles::TextStyle("strong")) heading.Style(style);
        column.Children().Append(heading);
        if (action) {
            action.HorizontalAlignment(xaml::HorizontalAlignment::Center);
            column.Children().Append(action);
        }
        return column;
    };
    auto showedSkeleton = std::make_shared<bool>(false);
    auto skeletonBuild = props.skeleton;
    std::vector<Build> arms{
        [=](Parent const& target, Ctx const& c) {
            if (skeletonBuild) {
                auto delayed = Slot::In(target.Sub());
                auto alive = std::make_shared<bool>(true);
                Reactive::OnCleanup([alive] { *alive = false; });
                Host::After(std::chrono::milliseconds(120), [delayed, alive, showedSkeleton, skeletonBuild, loadingText, c] {
                    if (!*alive) return;
                    *showedSkeleton = true;
                    Structure::Scope structural(true);
                    delayed->Fill([&](Parent const& region) {
                        skeletonBuild(region, c);
                        MarkSkeletonRegion(region, std::wstring(loadingText()));
                    }, true);
                });
                return;
            }
            controls::StackPanel line;
            line.Orientation(controls::Orientation::Horizontal);
            line.Spacing(8);
            line.HorizontalAlignment(xaml::HorizontalAlignment::Center);
            line.Margin(xaml::Thickness{0, 18, 0, 18});
            line.Children().Append(ring(20));
            auto label = TextOf(loadingText);
            label.VerticalAlignment(xaml::VerticalAlignment::Center);
            Secondary(label);
            line.Children().Append(label);
            add(target, line);
        },
        [=](Parent const& target, Ctx const&) { add(target, status("exclamationmark.triangle", failedText, retryButton())); },
        [=](Parent const& target, Ctx const&) { add(target, status(iconName, emptyText, nullptr)); },
        [=](Parent const& target, Ctx const&) {
            controls::StackPanel line;
            line.Orientation(controls::Orientation::Horizontal);
            line.Spacing(8);
            line.Children().Append(ring(16));
            auto label = TextOf(loadingText);
            label.VerticalAlignment(xaml::VerticalAlignment::Center);
            Secondary(label);
            line.Children().Append(label);
            add(target, line);
        },
        [=](Parent const& target, Ctx const&) {
            controls::Grid line;
            SetRole(line, L"bern-fill-width");
            line.ColumnSpacing(8);
            line.ColumnDefinitions().Append(Column(AutoLength()));
            line.ColumnDefinitions().Append(Column(Star()));
            line.ColumnDefinitions().Append(Column(AutoLength()));
            auto warning = Icons::Icon("exclamationmark.triangle");
            warning.VerticalAlignment(xaml::VerticalAlignment::Center);
            line.Children().Append(warning);
            auto label = TextOf(failedText);
            label.VerticalAlignment(xaml::VerticalAlignment::Center);
            controls::Grid::SetColumn(label, 1);
            line.Children().Append(label);
            auto button = retryButton();
            controls::Grid::SetColumn(button, 2);
            line.Children().Append(button);
            add(target, line);
        },
    };
    Branch statusBranch = [key, state](Ctx const&) -> std::optional<int> {
        auto name = key();
        auto phase = state.Get().phase;
        if (name == "loading") return 0;
        if (name == "failed") return 1;
        if (name == "empty") return 2;
        if (name == "data" && phase == 3) return 3;
        if (name == "data" && phase == 4) return 4;
        return std::nullopt;
    };
    Build drawStatus = [arms = std::move(arms), statusBranch](Parent const& target, Ctx const& c) {
        When(target, c, statusBranch, arms);
    };

    auto inner = ctx.WithLocal(props.variable, [state, result, hasEmpty] {
        auto const& current = state.Get();
        if (!current.data) return Value::Unit();
        return ShownData(*current.data, result, hasEmpty).value_or(Value::Unit());
    });
    Build answered = [drawStatus, key, templ, inner, showedSkeleton](Parent const& target, Ctx const& c) {
        drawStatus(target, c);
        Build contentArm = [templ, inner, showedSkeleton](Parent const& region, Ctx const&) {
            templ(region, inner);
            if (*showedSkeleton) {
                *showedSkeleton = false;
                FadeInRegion(region);
            }
        };
        When(target, c, [key](Ctx const&) -> std::optional<int> { if (key() == "data") return 0; return std::nullopt; },
            {std::move(contentArm)});
    };
    if (auto header = props.statusHeader) {
        Build cold = [header, drawStatus, add](Parent const& target, Ctx const& c) {
            auto group = MakeFlex(false, 0);
            auto inside = Parent::Of(group);
            header(inside, c);
            drawStatus(inside, c);
            add(target, group);
        };
        When(p, ctx, [state](Ctx const&) -> std::optional<int> {
            auto const& current = state.Get();
            bool needsHeader = !current.data && (current.phase == 0 || current.phase == 1 || current.phase == 4);
            return needsHeader ? 0 : 1;
        }, {std::move(cold), std::move(answered)}, true);
    } else {
        answered(p, ctx);
    }

    if (props.id)
        Controls::Register(ctx, props.id, "query", [] { return winrt::hstring(); }, nullptr,
            Actions{.activate = retry, .value = [state]() -> std::optional<std::string> {
                        static char const* const names[] = {"idle", "loading", "ready", "refreshing", "failed"};
                        auto const& current = state.Peek();
                        std::string text = std::string(names[(std::min)(static_cast<int>(current.phase), 4)]) + " v" + std::to_string(current.version);
                        if (current.data) {
                            auto const& data = *current.data;
                            if (data.kind == Value::Kind::List) text += " (" + std::to_string(data.Items().size()) + ")";
                            else if (data.kind == Value::Kind::Optional) text += std::string(" (") + (data.IsSome() ? "1" : "0") + ")";
                        }
                        return text;
                    }});
}

// ---------------------------------------------------------------------------
// Video

inline std::optional<std::string> UrlOf(Value value) {
    if (value.kind == Value::Kind::Optional) {
        if (!value.IsSome()) return std::nullopt;
        Value inner = value.Items()[0];
        value = std::move(inner);
    }
    if (value.kind == Value::Kind::Record && !value.Items().empty() && value.Items()[0].kind == Value::Kind::Text) return value.Items()[0].Str();
    return std::nullopt;
}

/// A slider that previews while dragged and commits on release; keyboard
/// changes commit at once.
struct Scrubber {
    controls::Slider slider;
    std::shared_ptr<bool> updating = std::make_shared<bool>(false);
    std::shared_ptr<bool> dragging = std::make_shared<bool>(false);

    Scrubber(std::function<void(double)> commit, std::function<void(double)> preview) {
        auto drag = dragging;
        auto busy = updating;
        auto source = winrt::make_weak(slider);
        slider.IsThumbToolTipEnabled(false);
        slider.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(xaml::Input::PointerEventHandler([drag](auto&&, auto&&) { *drag = true; })), true);
        auto release = [drag, commit, source](auto&&, auto&&) {
            auto slider = source.get();
            if (!slider || !*drag) return;
            *drag = false;
            commit(slider.Value());
        };
        slider.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(xaml::Input::PointerEventHandler(release)), true);
        slider.AddHandler(xaml::UIElement::PointerCaptureLostEvent(), winrt::box_value(xaml::Input::PointerEventHandler(release)), true);
        slider.ValueChanged([busy, drag, commit, preview](auto&&, controls::Primitives::RangeBaseValueChangedEventArgs const& args) {
            if (*busy) return;
            if (*drag) {
                if (preview) preview(args.NewValue());
            } else {
                commit(args.NewValue());
            }
        });
    }

    void Show(double value) const {
        if (*dragging) return;
        *updating = true;
        slider.Value(value);
        *updating = false;
    }
};

inline xaml::FrameworkElement ControlBar(Ctx const& ctx, std::string const& id, std::string const& player) {
    auto send = [ctx, player](MediaOp op, Values args) { MediaOps::Send(ctx, op, player, args); };
    std::function<void()> toggle = [send, player] {
        auto state = Media::Peek(player);
        send(state && state->Playing() ? MediaOp::Pause : MediaOp::Play, {});
    };
    std::function<void(double)> seek = [send](double ms) { send(MediaOp::Seek, {Value::Int(static_cast<int64_t>(std::llround(ms)))}); };
    std::function<void(bool)> setMuted = [send](bool muted) { send(MediaOp::SetMuted, {Value::Bool(muted)}); };
    std::function<void(double)> setVolume = [send](double volume) { send(MediaOp::SetVolume, {Value::Float((std::clamp)(volume, 0.0, 1.0))}); };
    std::function<void()> toggleMute = [setMuted, player] {
        auto state = Media::Peek(player);
        setMuted(!(state && state->muted));
    };

    auto playIcon = Icons::Font("play.fill");
    controls::Button play;
    play.Content(playIcon);
    Styles::MakeSubtle(play);
    play.Click([toggle](auto&&, auto&&) { toggle(); });
    controls::TextBlock positionText;
    positionText.Text(L"0:00");
    positionText.VerticalAlignment(xaml::VerticalAlignment::Center);
    controls::TextBlock durationText;
    durationText.Text(L"--:--");
    durationText.VerticalAlignment(xaml::VerticalAlignment::Center);
    if (auto caption = Styles::TextStyle("caption")) {
        positionText.Style(caption);
        durationText.Style(caption);
    }
    Scrubber position(seek, [positionText](double ms) { positionText.Text(Wide(Media::Time(static_cast<int64_t>(ms)))); });
    position.slider.VerticalAlignment(xaml::VerticalAlignment::Center);
    auto muteIcon = Icons::Font("speaker.wave.3.fill");
    controls::Button mute;
    mute.Content(muteIcon);
    Styles::MakeSubtle(mute);
    mute.Click([toggleMute](auto&&, auto&&) { toggleMute(); });
    Scrubber volume(setVolume, nullptr);
    volume.slider.Minimum(0);
    volume.slider.Maximum(1);
    volume.slider.StepFrequency(0.05);
    volume.slider.SmallChange(0.05);
    volume.slider.LargeChange(0.1);
    volume.slider.Width(96);
    volume.slider.VerticalAlignment(xaml::VerticalAlignment::Center);

    Reactive::Run([=] {
        auto state = Media::State(player);
        bool playing = state && state->Playing();
        auto playLabel = bern::Text::Tr(playing ? "bern.media.pause" : "bern.media.play");
        playIcon.Glyph(Icons::Glyph(playing ? "pause.fill" : "play.fill"));
        controls::ToolTipService::SetToolTip(play, winrt::box_value(playLabel));
        xaml::Automation::AutomationProperties::SetName(play, playLabel);
        play.IsEnabled(state && state->Playable());
        int64_t duration = state && state->durationMs ? *state->durationMs : 0;
        int64_t at = state ? state->positionMs : 0;
        if (!*position.dragging) {
            *position.updating = true;
            position.slider.Maximum(static_cast<double>((std::max)(int64_t{1}, duration)));
            position.slider.StepFrequency(1000);
            position.slider.SmallChange(5000);
            position.slider.LargeChange((std::max)(5000.0, duration / 10.0));
            *position.updating = false;
            position.Show(static_cast<double>((std::min)(at, duration)));
            positionText.Text(Wide(Media::Time(at)));
        }
        position.slider.IsEnabled(state && state->CanSeek());
        xaml::Automation::AutomationProperties::SetName(position.slider, bern::Text::Tr("bern.media.position"));
        if (state && state->durationMs) durationText.Text(Wide(Media::Time(duration)));
        else if (state && state->Playable()) durationText.Text(bern::Text::Tr("bern.media.live"));
        else durationText.Text(L"--:--");
        bool muted = state && state->muted;
        auto muteLabel = bern::Text::Tr(muted ? "bern.media.unmute" : "bern.media.mute");
        muteIcon.Glyph(Icons::Glyph(muted ? "speaker.slash.fill" : "speaker.wave.3.fill"));
        controls::ToolTipService::SetToolTip(mute, winrt::box_value(muteLabel));
        xaml::Automation::AutomationProperties::SetName(mute, muteLabel);
        bool controllable = state && state->Controllable();
        mute.IsEnabled(controllable);
        volume.slider.IsEnabled(controllable);
        volume.Show(state ? state->volume : 1.0);
        xaml::Automation::AutomationProperties::SetName(volume.slider, bern::Text::Tr("bern.media.volume"));
    });

    auto target = [&id](char const* name) { return id + "." + name; };
    Controls::Register(ctx, target("play_pause"), "button",
        [player] { auto s = Media::State(player); return bern::Text::Tr(s && s->Playing() ? "bern.media.pause" : "bern.media.play"); },
        [player] { auto s = Media::State(player); return s && s->Playable(); }, Actions{.activate = toggle});
    Controls::Register(ctx, target("position"), "slider", [] { return bern::Text::Tr("bern.media.position"); },
        [player] { auto s = Media::State(player); return s && s->CanSeek(); },
        Actions{.setNumber = seek, .value = [player] { auto s = Media::Peek(player); return std::optional<std::string>(R::Number(static_cast<double>(s ? s->positionMs : 0))); }});
    Controls::Register(ctx, target("mute"), "switch", [] { return bern::Text::Tr("bern.media.mute"); },
        [player] { auto s = Media::State(player); return s && s->Controllable(); },
        Actions{.activate = toggleMute, .setBool = setMuted, .value = [player] { auto s = Media::Peek(player); return std::optional<std::string>(s && s->muted ? "true" : "false"); }});
    Controls::Register(ctx, target("volume"), "slider", [] { return bern::Text::Tr("bern.media.volume"); },
        [player] { auto s = Media::State(player); return s && s->Controllable(); },
        Actions{.setNumber = setVolume, .value = [player] { auto s = Media::Peek(player); return std::optional<std::string>(R::Number(s ? s->volume : 1.0)); }});

    controls::Grid bar;
    bar.ColumnSpacing(6);
    std::vector<xaml::FrameworkElement> parts{play, positionText, position.slider, durationText, mute, volume.slider};
    for (size_t i = 0; i < parts.size(); ++i) {
        bar.ColumnDefinitions().Append(Column(i == 2 ? Star() : AutoLength()));
        controls::Grid::SetColumn(parts[i], static_cast<int32_t>(i));
        bar.Children().Append(parts[i]);
    }
    return bar;
}

using SwapChainPanelNative = std::conditional_t<kWinUI, IBernWinUISwapChainPanelNative, IBernIslandsSwapChainPanelNative>;
using CompositorSwapChainInterop = std::conditional_t<kWinUI, IBernWinUICompositorSwapChainInterop, IBernIslandsCompositorInterop>;
using CompositorGraphicsInterop = std::conditional_t<kWinUI, IBernWinUICompositorInterop, IBernIslandsCompositorInterop>;
using DrawingSurfaceInterop = std::conditional_t<kWinUI, IBernWinUIDrawingSurfaceInterop, IBernIslandsDrawingSurfaceInterop>;
#if BERN_WINUI
namespace directx = winrt::Microsoft::Graphics::DirectX;
#else
namespace directx = winrt::Windows::Graphics::DirectX;
#endif

inline composition::ICompositionSurface MakeSwapChainSurface(composition::Compositor const& compositor, ::IUnknown* swapChain) {
    if (!compositor || !swapChain) return nullptr;
    auto interop = compositor.try_as<CompositorSwapChainInterop>();
    if (!interop) return nullptr;
    winrt::com_ptr<::IUnknown> raw;
    if (FAILED(interop->CreateCompositionSurfaceForSwapChain(swapChain, raw.put())) || !raw) return nullptr;
    composition::ICompositionSurface surface{nullptr};
    if (FAILED(raw->QueryInterface(winrt::guid_of<composition::ICompositionSurface>(), winrt::put_abi(surface)))) return nullptr;
    return surface;
}

inline bool BindSwapChainHandle(composition::SpriteVisual const& sprite, composition::CompositionSurfaceBrush const& brush, HANDLE handle) {
    if (!sprite || !brush) return false;
    if (!handle) {
        sprite.Brush(nullptr);
        brush.Surface(nullptr);
        return true;
    }
    auto interop = sprite.Compositor().try_as<CompositorSwapChainInterop>();
    if (!interop) return false;
    winrt::com_ptr<::IUnknown> raw;
    if (FAILED(interop->CreateCompositionSurfaceForHandle(handle, raw.put())) || !raw) return false;
    composition::ICompositionSurface surface{nullptr};
    if (FAILED(raw->QueryInterface(winrt::guid_of<composition::ICompositionSurface>(), winrt::put_abi(surface))) || !surface) return false;
    brush.Surface(surface);
    sprite.Brush(brush);
    return true;
}

/// A dual-path Composition video surface as the application's media kernel
/// sees it: while the visual or any ancestor is translucent (`0 < Opacity < 1`),
/// frames are copied on the GPU into a CompositionDrawingSurface (which alpha-
/// blends cleanly over underlying XAML without swap-chain punch-through); once
/// fully opaque, the brush switches atomically to the zero-copy DXGI swap chain.
struct KernelPanel : winrt::implements<KernelPanel, SwapChainPanelNative, IBernCompositionVideoTarget> {
    composition::SpriteVisual sprite{nullptr};
    composition::CompositionSurfaceBrush brush{nullptr};
    std::mutex lock;
    /// Guarded by the lock.
    winrt::com_ptr<IDXGISwapChain> chain;
    IDXGISwapChain* applied = nullptr;
    winrt::com_ptr<ID3D11Texture2D> blendedTex;
    uint64_t blendedSeq = 0;
    uint64_t appliedBlendedSeq = 0;
    bool detached = false;
    /// Read from the kernel's thread, written on the UI thread. Starts true so
    /// a newly mounted view with an entrance fade never exposes a raw swap
    /// chain before its ancestor opacity watchers attach.
    std::atomic<bool> needsBlended{true};

    /// UI-thread-only state.
    bool opacityInitialized = false;
    bool showingDrawingSurface = false;
    bool drawingHasFrame = false;
    composition::ICompositionSurface swapChainSurface{nullptr};
    winrt::com_ptr<ID3D11Device> d3dDevice;
    winrt::com_ptr<ID2D1Device> d2dDevice;
    composition::CompositionGraphicsDevice graphicsDevice{nullptr};
    composition::CompositionDrawingSurface drawingSurface{nullptr};
    uint32_t drawingW = 0;
    uint32_t drawingH = 0;
    DXGI_FORMAT drawingFmt = DXGI_FORMAT_UNKNOWN;

    KernelPanel(composition::SpriteVisual shown, composition::CompositionSurfaceBrush surfaceBrush)
        : sprite(std::move(shown)), brush(std::move(surfaceBrush)) {}

    HRESULT __stdcall SetSwapChain(IDXGISwapChain* next) noexcept override {
        {
            std::lock_guard guard(lock);
            if (detached) return S_OK;
            chain.copy_from(next);
        }
        try {
            Host::Post([self = get_strong()] { self->Apply(); });
        } catch (...) {
            return E_FAIL;
        }
        return S_OK;
    }

    HRESULT __stdcall GetNeedsBlendedFrame(BOOL* needed) noexcept override {
        if (!needed) return E_POINTER;
        *needed = needsBlended.load(std::memory_order_acquire) ? TRUE : FALSE;
        return S_OK;
    }

    HRESULT __stdcall PresentBlendedTexture(::IUnknown* texture) noexcept override {
        {
            std::lock_guard guard(lock);
            if (detached) return S_OK;
            blendedTex = nullptr;
            if (texture) texture->QueryInterface(__uuidof(ID3D11Texture2D), blendedTex.put_void());
            ++blendedSeq;
        }
        try {
            Host::Post([self = get_strong()] { self->ApplyBlended(); });
        } catch (...) {
            return E_FAIL;
        }
        return S_OK;
    }

    void ReleaseDrawingSurface() {
        {
            std::lock_guard guard(lock);
            blendedTex = nullptr;
        }
        drawingSurface = nullptr;
        drawingW = drawingH = 0;
        drawingFmt = DXGI_FORMAT_UNKNOWN;
        drawingHasFrame = false;
    }

    void SetNeedsBlended(bool want) {
        if (detached) return;
        bool prev = needsBlended.exchange(want, std::memory_order_acq_rel);
        if (prev != want || !opacityInitialized) {
            opacityInitialized = true;
            SyncBrush();
            if (!want && swapChainSurface) ReleaseDrawingSurface();
        }
    }

    void SyncBrush() {
        if (detached || !sprite || !brush) return;
        if (needsBlended.load(std::memory_order_acquire)) {
            if (drawingHasFrame && drawingSurface) {
                if (!showingDrawingSurface || !sprite.Brush()) {
                    brush.Surface(drawingSurface);
                    sprite.Brush(brush);
                    showingDrawingSurface = true;
                }
            } else {
                // Keep the visual empty while translucent until a drawing-
                // surface frame lands so the raw DXGI swap chain never punches
                // through underlying XAML layers.
                sprite.Brush(nullptr);
                brush.Surface(nullptr);
                showingDrawingSurface = false;
            }
            return;
        }
        if (swapChainSurface) {
            if (showingDrawingSurface || !sprite.Brush()) {
                brush.Surface(swapChainSurface);
                sprite.Brush(brush);
                showingDrawingSurface = false;
            }
        } else if (drawingHasFrame && drawingSurface) {
            if (!showingDrawingSurface || !sprite.Brush()) {
                brush.Surface(drawingSurface);
                sprite.Brush(brush);
                showingDrawingSurface = true;
            }
        } else {
            sprite.Brush(nullptr);
            brush.Surface(nullptr);
            showingDrawingSurface = false;
        }
    }

    void Apply() {
        winrt::com_ptr<IDXGISwapChain> next;
        {
            std::lock_guard guard(lock);
            if (detached) return;
            next = chain;
            if (next.get() == applied) return;
            applied = next.get();
        }
        if (!sprite || !brush) return;
        if (!next) {
            swapChainSurface = nullptr;
            drawingHasFrame = false;
            SyncBrush();
            return;
        }
        swapChainSurface = MakeSwapChainSurface(sprite.Compositor(), next.get());
        if (!swapChainSurface) {
            Report("video: the surface does not take the media kernel's swap chain");
            return;
        }
        if (!showingDrawingSurface) {
            brush.Surface(nullptr);
            sprite.Brush(nullptr);
        }
        SyncBrush();
        if (!needsBlended.load(std::memory_order_acquire) && drawingSurface) ReleaseDrawingSurface();
    }

    bool EnsureDrawingSurface(ID3D11Device* dev, uint32_t width, uint32_t height, DXGI_FORMAT fmt) {
        if (!sprite || !dev || width == 0 || height == 0) return false;
        directx::DirectXPixelFormat dxFmt{};
        if (fmt == DXGI_FORMAT_B8G8R8A8_UNORM) dxFmt = directx::DirectXPixelFormat::B8G8R8A8UIntNormalized;
        else if (fmt == DXGI_FORMAT_R16G16B16A16_FLOAT) dxFmt = directx::DirectXPixelFormat::R16G16B16A16Float;
        else return false;

        if (!graphicsDevice || d3dDevice.get() != dev) {
            drawingSurface = nullptr;
            graphicsDevice = nullptr;
            d2dDevice = nullptr;
            d3dDevice = nullptr;
            drawingW = drawingH = 0;
            drawingFmt = DXGI_FORMAT_UNKNOWN;
            drawingHasFrame = false;
            showingDrawingSurface = false;

            if (winrt::com_ptr<ID3D10Multithread> mt;
                SUCCEEDED(dev->QueryInterface(__uuidof(ID3D10Multithread), mt.put_void())) && mt) {
                mt->SetMultithreadProtected(TRUE);
            }

            auto compInterop = sprite.Compositor().try_as<CompositorGraphicsInterop>();
            if (!compInterop) return false;
            winrt::com_ptr<::IUnknown> gdRaw;
            HRESULT hr = compInterop->CreateGraphicsDevice(dev, gdRaw.put());
            if (FAILED(hr) || !gdRaw) {
                winrt::com_ptr<IDXGIDevice> dxgiDev;
                winrt::com_ptr<ID2D1Factory1> d2dFactory;
                winrt::com_ptr<ID2D1Device> d2d;
                D2D1_FACTORY_OPTIONS opts{};
                if (FAILED(dev->QueryInterface(__uuidof(IDXGIDevice), dxgiDev.put_void())) ||
                    FAILED(D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, __uuidof(ID2D1Factory1), &opts, d2dFactory.put_void())) ||
                    FAILED(d2dFactory->CreateDevice(dxgiDev.get(), d2d.put())))
                    return false;
                hr = compInterop->CreateGraphicsDevice(d2d.get(), gdRaw.put());
                if (FAILED(hr) || !gdRaw) return false;
                d2dDevice = std::move(d2d);
            }
            composition::CompositionGraphicsDevice gd{nullptr};
            if (FAILED(gdRaw->QueryInterface(winrt::guid_of<composition::ICompositionGraphicsDevice>(), winrt::put_abi(gd))) || !gd)
                return false;
            d3dDevice.copy_from(dev);
            graphicsDevice = std::move(gd);
        }

        if (!drawingSurface || drawingFmt != fmt) {
            try {
                drawingSurface = graphicsDevice.CreateDrawingSurface(
                    Size{static_cast<float>(width), static_cast<float>(height)},
                    dxFmt,
                    directx::DirectXAlphaMode::Premultiplied);
            } catch (...) {
                drawingSurface = nullptr;
                return false;
            }
            drawingW = width;
            drawingH = height;
            drawingFmt = fmt;
            showingDrawingSurface = false;
        } else if (drawingW != width || drawingH != height) {
            auto dsInterop = drawingSurface.try_as<DrawingSurfaceInterop>();
            if (dsInterop && SUCCEEDED(dsInterop->Resize(SIZE{static_cast<LONG>(width), static_cast<LONG>(height)}))) {
                drawingW = width;
                drawingH = height;
            } else {
                try {
                    drawingSurface = graphicsDevice.CreateDrawingSurface(
                        Size{static_cast<float>(width), static_cast<float>(height)},
                        dxFmt,
                        directx::DirectXAlphaMode::Premultiplied);
                } catch (...) {
                    drawingSurface = nullptr;
                    return false;
                }
                drawingW = width;
                drawingH = height;
                showingDrawingSurface = false;
            }
        }
        return static_cast<bool>(drawingSurface);
    }

    void ApplyBlended() {
        winrt::com_ptr<ID3D11Texture2D> srcTex;
        {
            std::lock_guard guard(lock);
            if (detached) return;
            if (blendedSeq == appliedBlendedSeq) return;
            appliedBlendedSeq = blendedSeq;
            srcTex = blendedTex;
        }
        if (!sprite || !brush) return;
        if (!srcTex) {
            drawingHasFrame = false;
            SyncBrush();
            return;
        }
        if (!needsBlended.load(std::memory_order_acquire) && swapChainSurface) return;
        D3D11_TEXTURE2D_DESC desc{};
        srcTex->GetDesc(&desc);
        winrt::com_ptr<ID3D11Device> dev;
        srcTex->GetDevice(dev.put());
        if (!EnsureDrawingSurface(dev.get(), desc.Width, desc.Height, desc.Format)) return;
        auto dsInterop = drawingSurface.try_as<DrawingSurfaceInterop>();
        if (!dsInterop) return;

        bool updated = false;
        winrt::com_ptr<IDXGISurface> dstSurf;
        POINT offset{};
        if (SUCCEEDED(dsInterop->BeginDraw(nullptr, __uuidof(IDXGISurface), dstSurf.put_void(), &offset)) && dstSurf) {
            bool copied = false;
            if (auto dstTex = dstSurf.try_as<ID3D11Texture2D>()) {
                winrt::com_ptr<ID3D11DeviceContext> immCtx;
                dev->GetImmediateContext(immCtx.put());
                if (immCtx) {
                    D3D11_BOX box{0, 0, 0, desc.Width, desc.Height, 1};
                    immCtx->CopySubresourceRegion(dstTex.get(), 0, static_cast<UINT>(offset.x), static_cast<UINT>(offset.y), 0, srcTex.get(), 0, &box);
                    copied = true;
                }
            }
            dstSurf = nullptr;
            if (SUCCEEDED(dsInterop->EndDraw()) && copied) updated = true;
        } else {
            winrt::com_ptr<ID2D1DeviceContext> d2dCtx;
            if (SUCCEEDED(dsInterop->BeginDraw(nullptr, __uuidof(ID2D1DeviceContext), d2dCtx.put_void(), &offset)) && d2dCtx) {
                bool copied = false;
                winrt::com_ptr<IDXGISurface> srcSurf;
                if (SUCCEEDED(srcTex->QueryInterface(__uuidof(IDXGISurface), srcSurf.put_void())) && srcSurf) {
                    D2D1_BITMAP_PROPERTIES1 bp = D2D1::BitmapProperties1(
                        D2D1_BITMAP_OPTIONS_NONE,
                        D2D1::PixelFormat(desc.Format, D2D1_ALPHA_MODE_PREMULTIPLIED));
                    winrt::com_ptr<ID2D1Bitmap1> bmp;
                    if (SUCCEEDED(d2dCtx->CreateBitmapFromDxgiSurface(srcSurf.get(), &bp, bmp.put())) && bmp) {
                        d2dCtx->SetUnitMode(D2D1_UNIT_MODE_PIXELS);
                        d2dCtx->SetTransform(D2D1::Matrix3x2F::Identity());
                        d2dCtx->SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
                        d2dCtx->DrawBitmap(bmp.get(), D2D1::RectF(
                            static_cast<float>(offset.x), static_cast<float>(offset.y),
                            static_cast<float>(offset.x + desc.Width), static_cast<float>(offset.y + desc.Height)));
                        copied = true;
                    }
                }
                d2dCtx = nullptr;
                if (SUCCEEDED(dsInterop->EndDraw()) && copied) updated = true;
            }
        }
        if (updated) {
            drawingHasFrame = true;
            SyncBrush();
        }
    }

    /// Temporarily release attached surfaces while the host page is hidden;
    /// unlike `Detach()`, keeps `sprite` and `brush` ready for re-attachment.
    void Suspend() {
        {
            std::lock_guard guard(lock);
            chain = nullptr;
            applied = nullptr;
            blendedTex = nullptr;
        }
        try {
            if (sprite) sprite.Brush(nullptr);
            if (brush) brush.Surface(nullptr);
        } catch (...) {
        }
        swapChainSurface = nullptr;
        drawingSurface = nullptr;
        drawingW = drawingH = 0;
        drawingFmt = DXGI_FORMAT_UNKNOWN;
        drawingHasFrame = false;
        showingDrawingSurface = false;
    }

    /// The kernel no longer draws into the visual: release all surfaces.
    void Detach() {
        {
            std::lock_guard guard(lock);
            detached = true;
            chain = nullptr;
            applied = nullptr;
            blendedTex = nullptr;
        }
        try {
            if (sprite) sprite.Brush(nullptr);
            if (brush) brush.Surface(nullptr);
        } catch (...) {
        }
        swapChainSurface = nullptr;
        drawingSurface = nullptr;
        graphicsDevice = nullptr;
        d2dDevice = nullptr;
        d3dDevice = nullptr;
        drawingHasFrame = false;
        showingDrawingSurface = false;
        sprite = nullptr;
        brush = nullptr;
    }
};

/// A player's frames on screen: the swap chain its media engine or media
/// kernel draws into, bound to a Composition SpriteVisual via
/// CompositionSurfaceBrush. For external media kernels, translucent periods
/// (`0 < Opacity < 1` on the view or any ancestor) composite through a
/// CompositionDrawingSurface and switch back to the DXGI swap chain at full
/// opacity.
struct VideoScreen : std::enable_shared_from_this<VideoScreen> {
    controls::Border surface;
    composition::SpriteVisual sprite{nullptr};
    composition::CompositionSurfaceBrush brush{nullptr};
    controls::Grid frame{nullptr};
    std::string fit;
    Media::Frames frames;
    HANDLE shown = nullptr;
    uint64_t token = 0;
    /// Clipped by a rounded Composition clip instead of the frame's own.
    bool rounded = false;
    /// The kernel's view of the surface, its attachment and the size it has.
    winrt::com_ptr<KernelPanel> kernel;
    std::string view;
    std::string viewToken;
    std::string playerId;
    std::string windowId;
    Media::SurfaceSize reported;
    bool pageShown = true;
    bool disposed = false;
    winrt::weak_ref<xaml::XamlRoot> watchedRoot;
    winrt::event_token rootChanged{};
    std::vector<std::pair<winrt::weak_ref<xaml::UIElement>, int64_t>> opacityWatchers;

    void InitVisual() {
        auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(surface);
        auto compositor = visual.Compositor();
        brush = compositor.CreateSurfaceBrush();
        brush.Stretch(composition::CompositionStretch::Fill);
        sprite = compositor.CreateSpriteVisual();
#if BERN_WINUI
        sprite.IsHitTestVisible(false);
#endif
        xaml::Hosting::ElementCompositionPreview::SetElementChildVisual(surface, sprite);
    }

    void UpdateEffectiveOpacity() {
        if (disposed || !kernel || !surface) return;
        double effective = 1.0;
        xaml::DependencyObject node = surface;
        while (node) {
            if (auto elem = node.try_as<xaml::UIElement>()) {
                effective *= elem.Opacity();
                if (effective < 0.999) break;
            }
            node = media::VisualTreeHelper::GetParent(node);
        }
        kernel->SetNeedsBlended(effective < 0.999);
    }

    void WatchOpacityAncestors() {
        if (disposed || !kernel || !surface) return;
        UnwatchOpacityAncestors();
        std::weak_ptr<VideoScreen> weak = shared_from_this();
        xaml::DependencyObject node = surface;
        while (node) {
            if (auto elem = node.try_as<xaml::UIElement>()) {
                int64_t cb = elem.RegisterPropertyChangedCallback(
                    xaml::UIElement::OpacityProperty(),
                    [weak](xaml::DependencyObject const&, xaml::DependencyProperty const&) {
                        if (auto screen = weak.lock()) screen->UpdateEffectiveOpacity();
                    });
                opacityWatchers.emplace_back(winrt::make_weak(elem), cb);
            }
            node = media::VisualTreeHelper::GetParent(node);
        }
        UpdateEffectiveOpacity();
    }

    void UnwatchOpacityAncestors() {
        for (auto& [weakElem, cb] : opacityWatchers) {
            if (auto elem = weakElem.get()) {
                try { elem.UnregisterPropertyChangedCallback(xaml::UIElement::OpacityProperty(), cb); } catch (...) {}
            }
        }
        opacityWatchers.clear();
    }

    void WatchRoot() {
        if (disposed || !frame) return;
        auto root = frame.XamlRoot();
        if (!root) return;
        if (auto current = watchedRoot.get(); current == root) return;
        UnwatchRoot();
        watchedRoot = winrt::make_weak(root);
        std::weak_ptr<VideoScreen> weak = shared_from_this();
        rootChanged = root.Changed([weak](auto&&, auto&&) {
            if (auto screen = weak.lock()) screen->Layout();
        });
    }

    void UnwatchRoot() {
        if (auto root = watchedRoot.get(); root && rootChanged.value != 0) {
            try { root.Changed(rootChanged); } catch (...) {}
        }
        watchedRoot = nullptr;
        rootChanged = {};
    }

    void Show(Media::Frames const& next) {
        if (disposed || !pageShown) return;
        frames = next;
        if (next.chain != shown) {
            shown = next.chain;
            if (!BindSwapChainHandle(sprite, brush, shown) && shown)
                Report("video: the surface does not take the media engine's swap chain");
        }
        Layout();
    }

    void AttachMediaEngine() {
        if (disposed || kernel || !pageShown) return;
        std::weak_ptr<VideoScreen> weak = shared_from_this();
        if (!token) {
            token = Media::Show(playerId, [weak](Media::Frames const& next) {
                if (auto screen = weak.lock()) screen->Show(next);
            });
        }
        if (viewToken.empty()) {
            viewToken = Media::AttachView(playerId, windowId);
        }
    }

    void DetachMediaEngine() {
        if (kernel) return;
        if (!viewToken.empty()) {
            Media::DetachView(viewToken);
            viewToken.clear();
        }
        if (token) {
            Media::Hide(token);
            token = 0;
        }
        shown = nullptr;
        frames = {};
        try {
            if (sprite) sprite.Brush(nullptr);
            if (brush) brush.Surface(nullptr);
        } catch (...) {
        }
    }

    void SetPageShown(bool nextShown) {
        if (disposed || pageShown == nextShown) return;
        pageShown = nextShown;
        if (!pageShown) {
            UnwatchOpacityAncestors();
            UnwatchRoot();
            if (kernel) {
                if (!view.empty()) {
                    Media::Detach(view);
                    view.clear();
                }
                kernel->Suspend();
            } else {
                DetachMediaEngine();
            }
            return;
        }
        if (kernel) {
            if (frame && frame.IsLoaded()) WatchOpacityAncestors();
            Layout();
        } else {
            AttachMediaEngine();
            Layout();
        }
    }

    void Layout() {
        if (disposed || !pageShown || !frame || !sprite) return;
        WatchRoot();
        if (kernel && opacityWatchers.empty()) WatchOpacityAncestors();
        double w = frame.ActualWidth(), h = frame.ActualHeight();
        if (w <= 0 || h <= 0) return;
        if (!rounded) {
            media::RectangleGeometry clip;
            clip.Rect({0, 0, static_cast<float>(w), static_cast<float>(h)});
            frame.Clip(clip);
        }
        if (kernel) {
            auto size = Size();
            // A DXGI composition swap chain draws 1:1 in the visual's local
            // pixel coordinates; sizing the visual to the physical back-buffer
            // dimensions and scaling down to DIPs matches both the swap chain
            // and the physical-pixel CompositionDrawingSurface identically.
            sprite.Offset(float3{0, 0, 0});
            sprite.Size(float2{static_cast<float>(size.width), static_cast<float>(size.height)});
            sprite.Scale(float3{static_cast<float>(w / size.width), static_cast<float>(h / size.height), 1.0f});
            if (view.empty()) {
                reported = size;
                SwapChainPanelNative* native = kernel.get();
                view = Media::Attach(native, reported, FitCode(), playerId, windowId);
            } else if (size != reported) {
                reported = size;
                Media::Resize(view, size);
            }
            return;
        }
        if (!frames.width || !frames.height) return;
        // The swap chain keeps the video's shape: the fitted rectangle for
        // `contain`, the covering one for `cover`, which the frame crops,
        // and for `fill`, stretched to the frame.
        double aspect = double(frames.width) / frames.height;
        bool wider = w / h > aspect;
        bool covers = fit == "cover" || fit == "fill";
        double cw = wider == covers ? w : h * aspect;
        double ch = wider == covers ? w / aspect : h;
        double dw = fit == "fill" ? w : cw, dh = fit == "fill" ? h : ch;
        auto root = frame.XamlRoot();
        double s = root ? root.RasterizationScale() : 1.0;
        long pw = (std::max)(1L, std::lround(cw * s)), ph = (std::max)(1L, std::lround(ch * s));
        // On whole pixels, so that the frames stay sharp.
        float left = static_cast<float>(std::round((w - dw) / 2 * s) / s);
        float top = static_cast<float>(std::round((h - dh) / 2 * s) / s);
        sprite.Offset(float3{left, top, 0});
        sprite.Size(float2{static_cast<float>(pw), static_cast<float>(ph)});
        sprite.Scale(float3{static_cast<float>(dw / pw), static_cast<float>(dh / ph), 1.0f});
        Media::Resize(token, static_cast<uint32_t>(pw), static_cast<uint32_t>(ph));
    }

    /// The frame in the pixels of its display.
    Media::SurfaceSize Size() const {
        auto root = frame.XamlRoot();
        double s = root ? root.RasterizationScale() : 1.0;
        auto pixels = [s](double dips) { return static_cast<uint32_t>((std::max)(1L, std::lround(dips * s))); };
        return {pixels(frame.ActualWidth()), pixels(frame.ActualHeight()), s};
    }

    uint32_t FitCode() const { return fit == "cover" ? 1 : fit == "fill" ? 2 : 0; }
};

/// A video's picture above its control bar: the picture takes the height
/// it is given, or 16:9 of its width where the height is unbounded, and at
/// least 120.
struct VideoPanel : controls::PanelT<VideoPanel> {
    static constexpr float kGap = 6;
    bool fillsContainer = false;

    float Bar(Size available) {
        if (Children().Size() < 2) return 0;
        auto bar = Children().GetAt(1);
        bar.Measure(Size{available.Width, INFINITY});
        return bar.DesiredSize().Height + kGap;
    }

    Size MeasureOverride(Size available) {
        float width = std::isinf(available.Width) ? 640.0f : available.Width;
        float bar = Bar(Size{width, available.Height});
        float picture = std::isinf(available.Height) ? std::round(width * 9.0f / 16) : available.Height - bar;
        picture = (std::max)(fillsContainer ? 0.0f : 120.0f, picture);
        if (Children().Size() > 0) Children().GetAt(0).Measure(Size{width, picture});
        return Size{std::isinf(available.Width) ? width : 0.0f, picture + bar};
    }

    Size ArrangeOverride(Size final) {
        float bar = Children().Size() > 1 ? Children().GetAt(1).DesiredSize().Height + kGap : 0;
        float picture = (std::max)(fillsContainer ? 0.0f : 120.0f, final.Height - bar);
        if (Children().Size() > 0) Children().GetAt(0).Arrange(Rect{0, 0, final.Width, picture});
        if (Children().Size() > 1) Children().GetAt(1).Arrange(Rect{0, picture + kGap, final.Width, (std::max)(0.0f, bar - kGap)});
        return Size{final.Width, picture + bar};
    }
};

struct VideoProps {
    char const* id = "";
    Get source;
    char const* player = nullptr;
    Str label;
    bool controls = true;
    char const* fit = nullptr;
    bool fillsContainer = false;
    /// Rounds the picture, following its expression with `animate`.
    Len corner;
    Motion const* animate = nullptr;
};

/// A video of a declaration's own player (`source`) or of an application
/// player, with the standard command-driven control bar.
inline void Video(Parent const& p, Ctx const& ctx, VideoProps props) {
    auto win = ctx.win;
    TextFn labelText = props.label ? Bound(ctx, props.label) : TextFn([] { return bern::Text::Tr("bern.media.video"); });
    std::string playerId = props.player ? std::string(props.player) : win->id + "/" + ctx.Target(props.id);
    if (win) win->hasWindowScopedResource = true;
    if (props.source) {
        if (auto failure = Media::Create(playerId, win->id)) {
            win->Fail(*failure);
        } else {
            Reactive::OnImmediateCleanup([playerId] { Media::Release(playerId); });
            auto bound = std::make_shared<std::optional<std::optional<std::string>>>();
            auto source = props.source;
            Reactive::Run([bound, source, ctx, playerId, win] {
                auto url = UrlOf(source(ctx));
                if (*bound && **bound == url) return;
                *bound = url;
                if (auto failure = Reactive::Untrack([&] { return Media::Bind(playerId, url); })) win->Fail(*failure);
            });
        }
    }

    controls::Grid frame;
    frame.MinHeight(props.fillsContainer ? 0 : 120);
    // Keep custom-chrome (`controls: none`) video surfaces transparent like
    // macOS and Linux so they never cover an underlying still frame with a
    // light theme surface before the first decoded frame is presented.
    if (props.controls) {
        if (auto style = Styles::Themed(L"Grid", {{L"Background", Keys::VideoBackground}})) frame.Style(style);
    }
    auto screen = std::make_shared<VideoScreen>();
    screen->frame = frame;
    screen->fit = props.fit ? props.fit : "contain";
    screen->playerId = playerId;
    screen->windowId = win->id;
    screen->pageShown = ctx.PeekShown();
    auto element = screen->surface;
    element.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    element.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    element.IsHitTestVisible(false);
    screen->InitVisual();
    frame.Children().Append(element);
    controls::StackPanel status;
    status.Spacing(6);
    status.HorizontalAlignment(xaml::HorizontalAlignment::Center);
    status.VerticalAlignment(xaml::VerticalAlignment::Center);
    status.MaxWidth(420);
    frame.Children().Append(status);
    std::weak_ptr<VideoScreen> weak = screen;
    frame.SizeChanged([weak](auto&&, auto&&) {
        if (auto screen = weak.lock()) screen->Layout();
    });
    frame.Loaded([weak](auto&&, auto&&) {
        if (auto screen = weak.lock(); screen && screen->pageShown) {
            screen->WatchOpacityAncestors();
            screen->Layout();
        }
    });
    frame.Unloaded([weak](auto&&, auto&&) {
        if (auto screen = weak.lock()) {
            screen->UnwatchOpacityAncestors();
            screen->UnwatchRoot();
        }
    });
    if (Media::Kernel()) {
        screen->kernel = winrt::make_self<KernelPanel>(screen->sprite, screen->brush);
        Reactive::OnImmediateCleanup([screen] {
            screen->disposed = true;
            screen->UnwatchOpacityAncestors();
            screen->UnwatchRoot();
            if (!screen->view.empty()) {
                Media::Detach(screen->view);
                screen->view.clear();
            }
            screen->kernel->Detach();
            try { xaml::Hosting::ElementCompositionPreview::SetElementChildVisual(screen->surface, nullptr); } catch (...) {}
            screen->sprite = nullptr;
            screen->brush = nullptr;
        });
    } else {
        if (screen->pageShown) screen->AttachMediaEngine();
        Reactive::OnImmediateCleanup([screen] {
            screen->disposed = true;
            screen->UnwatchRoot();
            screen->DetachMediaEngine();
            try {
                xaml::Hosting::ElementCompositionPreview::SetElementChildVisual(screen->surface, nullptr);
            } catch (...) {}
            screen->sprite = nullptr;
            screen->brush = nullptr;
        });
    }
    bool const ownsPlayer = static_cast<bool>(props.source);
    if (ctx.shown) {
        Reactive::Run([weak, ctx, ownsPlayer, playerId] {
            bool shown = ctx.Shown();
            Reactive::Untrack([&] {
                if (!shown && ownsPlayer) {
                    if (auto st = Media::Peek(playerId); st && st->Playing()) {
                        Media::Send(MediaOp::Pause, playerId, {}, nullptr);
                    }
                }
                if (auto screen = weak.lock()) screen->SetPageShown(shown);
                return 0;
            });
        });
    }
    Reactive::Run([element, status, playerId, labelText] {
        auto state = Media::State(playerId);
        element.Opacity(state && state->ShowsFrames() ? 1.0 : 0.0);
        status.Children().Clear();
        auto add = [&](char const* icon, winrt::hstring const& title, std::optional<std::string> const& detail) {
            auto symbol = Icons::Icon(icon, 32);
            symbol.HorizontalAlignment(xaml::HorizontalAlignment::Center);
            status.Children().Append(symbol);
            controls::TextBlock heading;
            heading.Text(title);
            heading.HorizontalAlignment(xaml::HorizontalAlignment::Center);
            if (auto style = Styles::TextStyle("strong")) heading.Style(style);
            status.Children().Append(heading);
            if (detail) {
                controls::TextBlock note;
                note.Text(Wide(*detail));
                note.TextWrapping(xaml::TextWrapping::Wrap);
                note.TextAlignment(xaml::TextAlignment::Center);
                note.MaxLines(3);
                note.TextTrimming(xaml::TextTrimming::CharacterEllipsis);
                Secondary(note);
                status.Children().Append(note);
            }
        };
        if (!state || state->Is(Phase::Unavailable)) {
            add("film", bern::Text::Tr("bern.media.unavailable"), std::nullopt);
        } else if (state->Is(Phase::Idle)) {
            add("film", bern::Text::Tr("bern.media.empty"), std::nullopt);
        } else if (state->Is(Phase::Loading)) {
            controls::ProgressRing ring;
            ring.IsActive(true);
            ring.Width(32);
            ring.Height(32);
            status.Children().Append(ring);
        } else if (state->Is(Phase::Failed)) {
            add("exclamationmark.triangle", bern::Text::Tr("bern.media.failed"), state->error);
        }
        xaml::Automation::AutomationProperties::SetName(element, labelText());
        xaml::Automation::AutomationProperties::SetHelpText(element, Wide(state ? state->Describe() : std::string()));
    });
    Controls::Register(ctx, props.id, "video", labelText, nullptr,
        Actions{.value = [playerId]() -> std::optional<std::string> {
            if (auto state = Media::Peek(playerId)) return state->Describe();
            return std::nullopt;
        }});
    if (props.corner.Given()) {
        // A rounded Composition clip, which also clips the swap chain.
        screen->rounded = true;
        auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(frame);
        auto compositor = visual.Compositor();
        auto geometry = compositor.CreateRoundedRectangleGeometry();
        visual.Clip(compositor.CreateGeometricClip(geometry));
        frame.SizeChanged([geometry](auto&&, xaml::SizeChangedEventArgs const& args) {
            geometry.Size(float2{args.NewSize().Width, args.NewSize().Height});
        });
        BindLen(ctx, props.corner, props.animate, [geometry](double r) {
            float radius = static_cast<float>((std::max)(0.0, r));
            geometry.CornerRadius(float2{radius, radius});
        });
    }
    // The picture takes the space it is given, or 16:9 of its width.
    auto impl = winrt::make_self<VideoPanel>();
    impl->fillsContainer = props.fillsContainer;
    controls::Panel container = impl.as<controls::Panel>();
    SetRole(container, L"bern-fill");
    container.Children().Append(frame);
    if (props.controls) container.Children().Append(ControlBar(ctx, props.id, playerId));
    if (p.isList) p.Add(Card(container));
    else p.Add(container);
}


// ---------------------------------------------------------------------------
// Tables

/// A column of a `Table`: its heading and what each row shows in it.
struct TableColumnDef {
    Str title;
    /// Its width; columns without one share what the others leave.
    std::optional<double> width;
    /// Whether the rows are sorted by it, and the other way round.
    Get sorted;
    Get descending;
    /// A click on its heading.
    Act sort;
    Build cell;
};

struct TableProps {
    char const* id = "";
    Str label;
    Get items;
    int key = 0;
    char const* variable = "item";
    /// The keys of the chosen rows, in the rows' order.
    std::optional<Field> selection;
    /// A double click or Enter on the chosen rows.
    Act primary;
};

/// `Table`: headings above the system list's rows, as the details view of
/// File Explorer. The list chooses rows (Ctrl and Shift add to the
/// choice); its context menu opens over the chosen rows, and a row outside
/// them becomes the choice first. A click on a heading runs its column's
/// action. Rows keep their elements while their key stays, as `Each`'s.
inline void Table(Parent const& p, Ctx const& ctx, TableProps props, std::vector<TableColumnDef> columns, std::vector<std::optional<MenuItemDef>> menu) {
    auto text = Bound(ctx, props.label);
    // The heading and every row share the columns' widths.
    auto define = [widths = [&] {
        std::vector<std::optional<double>> widths;
        for (auto const& column : columns) widths.push_back(column.width);
        return widths;
    }()](controls::Grid const& grid) {
        grid.ColumnSpacing(12);
        for (auto const& width : widths) grid.ColumnDefinitions().Append(Column(width ? xaml::GridLength{*width, xaml::GridUnitType::Pixel} : Star()));
    };
    controls::Grid table;
    MarkFill(table);
    table.RowDefinitions().Append([] { controls::RowDefinition row; row.Height(AutoLength()); return row; }());
    table.RowDefinitions().Append([] { controls::RowDefinition row; row.Height(Star()); return row; }());
    controls::Grid heading;
    define(heading);
    heading.Padding(xaml::Thickness{0, 0, 0, 4});
    for (size_t i = 0; i < columns.size(); ++i) {
        auto const& column = columns[i];
        controls::StackPanel label;
        label.Orientation(controls::Orientation::Horizontal);
        label.Spacing(6);
        auto title = TextOf(Bound(ctx, column.title));
        title.TextWrapping(xaml::TextWrapping::NoWrap);
        title.TextTrimming(xaml::TextTrimming::CharacterEllipsis);
        Secondary(title);
        label.Children().Append(title);
        if (column.sorted) {
            auto arrow = Icons::Font("chevron.up", 10);
            arrow.VerticalAlignment(xaml::VerticalAlignment::Center);
            Reactive::Run([arrow, ctx, sorted = column.sorted, descending = column.descending] {
                bool on = R::Truthy(sorted(ctx));
                bool down = descending && R::Truthy(descending(ctx));
                arrow.Visibility(on ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
                arrow.Glyph(Icons::Glyph(down ? "chevron.down" : "chevron.up"));
            });
            label.Children().Append(arrow);
        }
        xaml::FrameworkElement shown = label;
        if (auto sort = Run(ctx, column.sort)) {
            controls::Button button;
            Styles::MakeSubtle(button);
            button.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
            button.HorizontalContentAlignment(xaml::HorizontalAlignment::Left);
            button.Padding(xaml::Thickness{6, 4, 6, 4});
            button.Content(label);
            BindName(button, Bound(ctx, column.title));
            button.Click([sort](auto&&, auto&&) { sort(); });
            shown = button;
        } else {
            label.Margin(xaml::Thickness{6, 4, 6, 4});
            label.VerticalAlignment(xaml::VerticalAlignment::Center);
        }
        controls::Grid::SetColumn(shown, static_cast<int32_t>(i));
        heading.Children().Append(shown);
    }
    controls::Grid::SetRow(heading, 0);
    table.Children().Append(heading);

    controls::ListView list;
    list.SelectionMode(controls::ListViewSelectionMode::Extended);
    BindName(list, text);
    controls::Grid::SetRow(list, 1);
    table.Children().Append(list);

    struct Row {
        std::string key;
        Value keyValue;
        Cell<Value> value;
        std::unique_ptr<Scope> owner;
        controls::ListViewItem item;
        controls::Grid cells;
    };
    auto rows = std::make_shared<std::vector<std::shared_ptr<Row>>>();
    // The list's own changes of the choice, not the draft's, go to the draft.
    auto syncing = std::make_shared<bool>(false);
    Reactive::OnImmediateCleanup([rows] {
        for (auto& row : *rows)
            if (row && row->owner) row->owner->Silence();
    });
    Reactive::OnCleanup([rows] {
        for (auto& row : *rows) row->owner->Dispose();
        rows->clear();
    });
    auto selection = props.selection;
    auto show = [rows, syncing](Value const& chosen) {
        std::unordered_set<std::string> keys;
        for (auto const& key : R::AsList(chosen)) keys.insert(R::KeyText(key));
        *syncing = true;
        for (auto& row : *rows)
            if (bool on = keys.contains(row->key); row->item.IsSelected() != on) row->item.IsSelected(on);
        *syncing = false;
    };
    // The heading starts where the rows' cells do (deduplicated per layout width
    // so resizing a multi-hundred-row table runs `TransformToVisual` once).
    auto alignedDims = std::make_shared<std::pair<double, double>>(-1.0, -1.0);
    auto align = [weak = winrt::make_weak(heading), table = winrt::make_weak(table), alignedDims](controls::Grid const& cells) {
        auto head = weak.get();
        auto whole = table.get();
        if (!head || !whole || cells.ActualWidth() <= 0) return;
        double tw = whole.ActualWidth(), cw = cells.ActualWidth();
        if (alignedDims->first == tw && alignedDims->second == cw) return;
        try {
            auto at = cells.TransformToVisual(whole).TransformPoint({0, 0});
            double right = tw - at.X - cw;
            xaml::Thickness next{at.X, 0, (std::max)(0.0, right), 0};
            if (head.Margin() != next) head.Margin(next);
            *alignedDims = {tw, cw};
        } catch (winrt::hresult_error const&) {
        }
    };
    std::string name = props.variable;
    Reactive::Run([list, rows, syncing, show, align, selection, define, columns, items = props.items, key = props.key, name, ctx] {
        auto values = R::AsList(items(ctx));
        Reactive::Untrack([&] {
            std::unordered_map<std::string, std::shared_ptr<Row>> old;
            for (auto& existing : *rows) old[existing->key] = existing;
            std::vector<std::shared_ptr<Row>> next;
            for (auto const& value : values) {
                auto keyValue = R::At(value, {key});
                auto id = R::KeyText(keyValue);
                if (auto found = old.find(id); found != old.end()) {
                    found->second->value.Set(value);
                    next.push_back(found->second);
                    old.erase(found);
                    continue;
                }
                controls::ListViewItem item;
                item.HorizontalContentAlignment(xaml::HorizontalAlignment::Stretch);
                controls::Grid cells;
                define(cells);
                item.Content(cells);
                auto created = std::make_shared<Row>(Row{id, keyValue, Cell<Value>(value), std::make_unique<Scope>(), item, cells});
                auto cell = created->value;
                auto rowCtx = ctx.WithKey([id] { return id; }).WithLocal(name, [cell] { return cell.Get(); });
                created->owner->Run([&] {
                    for (size_t i = 0; i < columns.size(); ++i) {
                        auto holder = MakeFlex(true);
                        holder.VerticalAlignment(xaml::VerticalAlignment::Center);
                        controls::Grid::SetColumn(holder, static_cast<int32_t>(i));
                        cells.Children().Append(holder);
                        if (columns[i].cell) columns[i].cell(Parent::Of(holder), rowCtx);
                    }
                });
                cells.SizeChanged([align, weak = winrt::make_weak(cells)](auto&&, auto&&) {
                    if (auto cells = weak.get()) align(cells);
                });
                next.push_back(created);
            }
            *syncing = true;
            auto shown = list.Items();
            for (auto& [id, stale] : old) {
                stale->owner->Dispose();
                uint32_t at = 0;
                if (shown.IndexOf(stale->item, at)) shown.RemoveAt(at);
            }
            for (uint32_t i = 0; i < next.size(); ++i) {
                auto const& want = next[i]->item;
                if (i < shown.Size() && shown.GetAt(i) == want) continue;
                uint32_t at = 0;
                if (shown.IndexOf(want, at)) shown.RemoveAt(at);
                shown.InsertAt(i, want);
            }
            *syncing = false;
            *rows = std::move(next);
            if (selection) show(ctx.Peek(*selection));
            return 0;
        });
    });
    if (selection) {
        auto field = *selection;
        Reactive::Run([ctx, field, show] { show(ctx.Read(field)); });
        list.SelectionChanged([rows, syncing, ctx, field](auto&&, auto&&) {
            if (*syncing) return;
            Values keys;
            for (auto& row : *rows)
                if (row->item.IsSelected()) keys.push_back(row->keyValue);
            SetDraft(ctx, field, Value::List(std::move(keys)));
        });
    }
    // The row an event happened in.
    auto rowAt = [rows](winrt::Windows::Foundation::IInspectable const& source) -> std::shared_ptr<Row> {
        for (auto node = source.try_as<xaml::DependencyObject>(); node; node = media::VisualTreeHelper::GetParent(node)) {
            if (auto item = node.try_as<controls::ListViewItem>()) {
                for (auto& row : *rows)
                    if (row->item == item) return row;
                return nullptr;
            }
        }
        return nullptr;
    };
    auto primary = Run(ctx, props.primary);
    if (primary) {
        list.DoubleTapped([rowAt, primary](auto&&, xaml::Input::DoubleTappedRoutedEventArgs const& args) {
            if (rowAt(args.OriginalSource())) primary();
        });
        list.KeyDown([rowAt, primary](auto&&, xaml::Input::KeyRoutedEventArgs const& args) {
            if (IsEnter(args) && rowAt(args.OriginalSource())) {
                args.Handled(true);
                primary();
            }
        });
    }
    if (!menu.empty()) {
        auto state = std::make_shared<LazyMenuState>();
        state->plan = MenuPlan(ctx, menu);
        state->appearance = ctx.appearance;
        state->themed = true;
        controls::MenuFlyout flyout;
        ThemeMenu(flyout, ctx.appearance);
        AttachLazyMenu(flyout, state);
        Reactive::OnImmediateCleanup([state, flyout] {
            state->disposed = true;
            flyout.Hide();
        });
        Reactive::OnCleanup([state, flyout] {
            state->Clear(flyout);
        });
        // A right click, the menu key or Shift+F10.
        list.ContextRequested([flyout, rowAt, ctx, selection](auto&&, xaml::Input::ContextRequestedEventArgs const& args) {
            auto row = rowAt(args.OriginalSource());
            if (!row) return;
            if (selection && !row->item.IsSelected()) SetDraft(ctx, *selection, Value::List(Values{row->keyValue}));
            controls::Primitives::FlyoutShowOptions options;
            winrt::Windows::Foundation::Point point{};
            if (args.TryGetPosition(row->item, point)) options.Position(point);
            flyout.ShowAt(row->item, options);
            args.Handled(true);
        });
    }
    Actions actions{.activate = primary};
    if (selection) {
        auto field = *selection;
        actions.select = [rows, ctx, field](std::string const& wanted) {
            std::set<std::string> keys;
            std::string part;
            for (char c : wanted + ",") {
                if (c != ',') {
                    part += c;
                    continue;
                }
                if (!part.empty()) keys.insert(part);
                part.clear();
            }
            Values chosen;
            for (auto& row : *rows)
                if (keys.erase(row->key)) chosen.push_back(row->keyValue);
            if (!keys.empty()) return false;
            SetDraft(ctx, field, Value::List(std::move(chosen)));
            return true;
        };
        actions.value = [ctx, field] {
            std::string joined;
            for (auto const& key : R::AsList(ctx.Peek(field))) joined += (joined.empty() ? "" : ",") + R::KeyText(key);
            return std::optional<std::string>(joined);
        };
    }
    Controls::Register(ctx, props.id, "table", text ? text : TextFn([] { return winrt::hstring(); }), nullptr, std::move(actions));
    p.Add(table);
}

}
