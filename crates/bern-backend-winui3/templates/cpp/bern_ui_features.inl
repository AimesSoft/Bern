// Bern runtime for Windows, XAML part 6 of 7: the controls media
// applications need. Scroll views that come to rest on an item, popover
// and split buttons on flyouts, notices, the inspector pane, drop areas,
// pinch and swipe gestures, the open panel and keyboard shortcuts.
// Generated build input; do not edit.

namespace B {

/// A transparent shield surrounds the editing region. XAML pointer events
/// bubble after the target sees them, so intercepting on the root alone is too
/// late for sliders; these four surfaces receive the outside press first.
inline void FocusRegion(Parent const& p, Ctx const& ctx, Build const& children) {
    controls::ContentControl holder;
    holder.IsTabStop(false);
    holder.UseSystemFocusVisuals(false);
    holder.HorizontalContentAlignment(xaml::HorizontalAlignment::Stretch);
    holder.VerticalContentAlignment(xaml::VerticalAlignment::Stretch);
    controls::Grid content;
    children(Parent::Of(content), ctx);
    holder.Content(content);
    p.Add(holder);
    if (!ctx.win || !ctx.win->root) return;
    auto root = ctx.win->root;
    controls::Canvas shield;
    shield.Visibility(xaml::Visibility::Collapsed);
    controls::Canvas::SetZIndex(shield, 10000);
    controls::Grid::SetRowSpan(shield, (std::max)(1, static_cast<int>(root.RowDefinitions().Size())));
    controls::Grid::SetColumnSpan(shield, (std::max)(1, static_cast<int>(root.ColumnDefinitions().Size())));
    std::array<controls::Border, 4> edges;
    for (auto const& edge : edges) {
        edge.Background(media::SolidColorBrush(winrt::Windows::UI::Color{0, 0, 0, 0}));
        shield.Children().Append(edge);
    }
    root.Children().Append(shield);
    auto held = std::make_shared<std::optional<uint32_t>>();
    auto weakHolder = winrt::make_weak(holder);
    auto weakShield = winrt::make_weak(shield);
    auto weakRoot = winrt::make_weak(root);
    auto update = [weakHolder, weakShield, weakRoot, edges, held] {
        auto holder = weakHolder.get(); auto shield = weakShield.get(); auto root = weakRoot.get();
        if (!holder || !shield || !root) return;
        bool editing = false;
        if (holder.IsLoaded() && holder.Visibility() == xaml::Visibility::Visible) {
            auto focused = xaml::Input::FocusManager::GetFocusedElement(root.XamlRoot());
            if (focused && (focused.try_as<controls::TextBox>() || focused.try_as<controls::PasswordBox>())) {
                for (auto node = focused.try_as<xaml::DependencyObject>(); node; node = media::VisualTreeHelper::GetParent(node)) {
                    if (node == holder) { editing = true; break; }
                }
            }
        }
        bool shown = editing || held->has_value();
        auto visibility = shown ? xaml::Visibility::Visible : xaml::Visibility::Collapsed;
        if (shield.Visibility() != visibility) shield.Visibility(visibility);
        if (!shown) return;
        auto box = holder.TransformToVisual(root).TransformBounds({0, 0, static_cast<float>(holder.ActualWidth()), static_cast<float>(holder.ActualHeight())});
        double width = root.ActualWidth(), height = root.ActualHeight();
        double left = (std::clamp)(static_cast<double>(box.X), 0.0, width);
        double right = (std::clamp)(static_cast<double>(box.X + box.Width), left, width);
        double top = (std::clamp)(static_cast<double>(box.Y), 0.0, height);
        double bottom = (std::clamp)(static_cast<double>(box.Y + box.Height), top, height);
        std::array<std::array<double, 4>, 4> rects{{
            {0, 0, width, top}, {0, bottom, width, height - bottom},
            {0, top, left, bottom - top}, {right, top, width - right, bottom - top}
        }};
        for (size_t i = 0; i < edges.size(); ++i) {
            auto const& edge = edges[i]; auto const& rect = rects[i];
            if (controls::Canvas::GetLeft(edge) != rect[0]) controls::Canvas::SetLeft(edge, rect[0]);
            if (controls::Canvas::GetTop(edge) != rect[1]) controls::Canvas::SetTop(edge, rect[1]);
            if (edge.Width() != rect[2]) edge.Width(rect[2]);
            if (edge.Height() != rect[3]) edge.Height(rect[3]);
        }
    };
    shield.PointerPressed([weakHolder, weakShield, held](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        *held = args.Pointer().PointerId();
        args.Handled(true);
        if (auto shield = weakShield.get()) shield.CapturePointer(args.Pointer());
        if (auto holder = weakHolder.get()) holder.Focus(xaml::FocusState::Programmatic);
    });
    auto release = [weakShield, held, update](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        if (*held != args.Pointer().PointerId()) return;
        args.Handled(true);
        held->reset();
        if (auto shield = weakShield.get()) shield.ReleasePointerCapture(args.Pointer());
        update();
    };
    shield.PointerReleased(release);
    shield.PointerCanceled(release);
    shield.PointerCaptureLost(release);
    auto focus = root.GotFocus([update](auto&&, auto&&) { update(); });
    auto layout = root.LayoutUpdated([update](auto&&, auto&&) { update(); });
    Reactive::OnCleanup([weakRoot, shield, focus, layout] {
        if (auto root = weakRoot.get()) {
            root.GotFocus(focus);
            root.LayoutUpdated(layout);
            uint32_t index;
            if (root.Children().IndexOf(shield, index)) root.Children().RemoveAt(index);
        }
    });
}

/// An explicit window drag region: transparent hit-testable `Grid` hosting its
/// child, starting a window move on primary-button press outside interactive
/// controls.
inline void WindowDragArea(Parent const& p, Ctx const& ctx, Build const& children) {
    controls::Grid area;
    SetRole(area, L"bern-wrap");
    area.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
    auto childParent = Parent::Of(area);
    childParent.window = p.window;
    children(childParent, ctx);
    p.Add(area);
    if (ctx.win) WindowManager::WireDragArea(ctx.win, area);
}

// ---------------------------------------------------------------------------
// Scroll views

struct ScrollProps {
    char const* axis = nullptr;
    /// Where scrolling comes to rest: an item at the `start` or `center`.
    char const* snap = nullptr;
    /// The key of the item at rest, followed and set.
    std::optional<Field> position;
    /// `nudge`: the item `position` scrolls to gives a nudge on arrival.
    char const* arrival = nullptr;
    Motion const* nudgeMotion = nullptr;
    Motion const* reflow = nullptr;
    /// Scroll without showing the scroll bar.
    bool hideIndicators = false;
    /// Show the scroll bar only for a mouse.
    bool mouseIndicators = false;
    /// Where it opens: the point at this fraction of the content at the
    /// same fraction of the view.
    std::optional<double> openAt;
    /// Where it opens centered: the point at this fraction of the content
    /// in the middle of the view, or as near it as the content reaches.
    Len openCenter;
    /// `anchor`: the item of `position` stands this fraction of the way
    /// down the view (and the item), rather than at its start.
    std::optional<double> anchor;
    /// `browsing`: set while the person scrolls the view, a fling
    /// included.
    std::optional<Field> browsing;
    /// `page`: an integer session field whose increments or decrements page
    /// forward or backward across laid-out items in the viewport.
    std::optional<Field> page;
    /// `wheel: cross`: map vertical mouse wheel turns to horizontal scrolling.
    bool crossWheel = false;
    /// `drag_scroll`: let desktop left-button pointer dragging scroll content.
    Get dragScroll;
    /// `restore_key`: persist and restore the scroll offset along the scroll axis.
    Get restoreKey;
    /// `scroll_to`: item key scrolled into view when `scroll_key` changes.
    Get scrollTo;
    /// `scroll_key`: trigger token whose changes after mount scroll to `scroll_to`.
    Get scrollKey;
    /// `clip`: explicitly clip overflowing content to the scroll view's bounds.
    Get clip;
};

struct ScrollSpan {
    double start = 0.0;
    double end = 0.0;
    std::string key;
};

inline void CancelButtonCaptures(xaml::UIElement const& area);

/// The scroll offset that puts `item` at the anchor of `scroll`: the point
/// `fraction` of the way along the item at the same fraction of the view
/// (0 its start, 0.5 its center).
inline std::optional<double> OffsetOf(ScrollInfo const& scroll, xaml::UIElement const& item, double fraction) {
    auto viewer = scroll.viewer.get();
    if (!viewer) return std::nullopt;
    auto content = viewer.Content().try_as<xaml::UIElement>();
    auto framework = item.try_as<xaml::FrameworkElement>();
    if (!content || !framework) return std::nullopt;
    try {
        // The middle stays put while the item scales about it, as a nudge
        // does.
        double extent = scroll.horizontal ? framework.ActualWidth() : framework.ActualHeight();
        auto middle = item.TransformToVisual(content).TransformPoint({static_cast<float>(framework.ActualWidth() / 2), static_cast<float>(framework.ActualHeight() / 2)});
        // The room left before the first item is outside the content.
        auto room = content.as<xaml::FrameworkElement>().Margin();
        double start = (scroll.horizontal ? middle.X + room.Left : middle.Y + room.Top) - extent / 2;
        double port = scroll.horizontal ? viewer.ViewportWidth() : viewer.ViewportHeight();
        double offset = start - (port - extent) * fraction;
        double most = scroll.horizontal ? viewer.ScrollableWidth() : viewer.ScrollableHeight();
        return (std::clamp)(offset, 0.0, (std::max)(0.0, most));
    } catch (winrt::hresult_error const&) {
        return std::nullopt;
    }
}

/// The element of the row of `key` in a grid of `scroll` that builds only
/// the rows near the view, built there; none when no such grid has it.
inline xaml::UIElement RevealItem(ScrollInfo& scroll, std::string const& key) {
    for (auto const& [token, reveal] : scroll.reveal)
        if (auto element = reveal(key)) return element;
    return nullptr;
}

/// The items of `scroll` still on screen, by key.
inline std::vector<std::pair<std::string, xaml::UIElement>> ItemsOf(ScrollInfo& scroll) {
    std::vector<std::pair<std::string, xaml::UIElement>> items;
    for (auto const& [token, item] : scroll.items)
        if (auto element = item.second.get(); element && element.as<xaml::FrameworkElement>().IsLoaded()) items.emplace_back(item.first, element);
    return items;
}

/// Content-coordinate `[start, end]` spans of tracked items in `scroll`, sorted
/// along the scroll axis.
inline std::vector<ScrollSpan> ScrollItemSpans(ScrollInfo& scroll) {
    std::vector<ScrollSpan> spans;
    auto viewer = scroll.viewer.get();
    if (!viewer) return spans;
    auto content = viewer.Content().try_as<xaml::UIElement>();
    if (!content) return spans;
    auto room = content.as<xaml::FrameworkElement>().Margin();
    for (auto const& [key, item] : ItemsOf(scroll)) {
        auto framework = item.try_as<xaml::FrameworkElement>();
        if (!framework) continue;
        double extent = scroll.horizontal ? framework.ActualWidth() : framework.ActualHeight();
        if (extent <= 0.0) continue;
        try {
            auto middle = item.TransformToVisual(content).TransformPoint(
                {static_cast<float>(framework.ActualWidth() / 2), static_cast<float>(framework.ActualHeight() / 2)});
            double start = (scroll.horizontal ? middle.X + room.Left : middle.Y + room.Top) - extent / 2.0;
            spans.push_back(ScrollSpan{start, start + extent, key});
        } catch (winrt::hresult_error const&) {
        }
    }
    std::sort(spans.begin(), spans.end(), [](ScrollSpan const& a, ScrollSpan const& b) { return a.start < b.start; });
    return spans;
}

/// Target scroll offset and item key for one page step forward (`forward == true`)
/// or backward (`forward == false`) from `originOffset` within `viewport`.
inline std::optional<std::pair<double, std::string>> ScrollPageTarget(
    std::vector<ScrollSpan> const& items, double originOffset, double viewport, double maxOffset, bool forward) {
    constexpr double eps = 2.0;
    if (viewport <= 0.0 || maxOffset <= 0.0) return std::nullopt;
    if (items.empty()) {
        double target = forward ? (std::min)(originOffset + viewport, maxOffset) : (std::max)(originOffset - viewport, 0.0);
        return std::make_pair(target, std::string{});
    }
    if (forward) {
        size_t found = items.size();
        for (size_t i = 0; i < items.size(); ++i) {
            if (items[i].end - originOffset > viewport + eps) {
                found = i;
                break;
            }
        }
        if (found == items.size()) return std::make_pair(maxOffset, items.back().key);
        size_t target = (items[found].start - originOffset <= eps && found + 1 < items.size()) ? (found + 1) : found;
        double next = (std::clamp)(items[target].start, 0.0, maxOffset);
        if (next <= originOffset + eps && originOffset < maxOffset - eps) next = (std::min)(originOffset + viewport, maxOffset);
        return std::make_pair(next, items[target].key);
    }
    if (originOffset <= eps) return std::make_pair(0.0, items.front().key);
    size_t cur = items.size();
    for (size_t i = 0; i < items.size(); ++i) {
        if (items[i].start - originOffset >= -eps) {
            cur = i;
            break;
        }
    }
    if (cur == 0) return std::make_pair(0.0, items[0].key);
    size_t anchorRight = cur - 1;
    size_t k = anchorRight;
    for (size_t cand = anchorRight;; --cand) {
        double left = (cand == 0) ? 0.0 : items[cand].start;
        if (items[anchorRight].end - left <= viewport + eps) {
            k = cand;
        } else {
            break;
        }
        if (cand == 0) break;
    }
    double next = (k == 0) ? 0.0 : (std::clamp)(items[k].start, 0.0, maxOffset);
    if (next >= originOffset - eps && originOffset > eps) next = (std::max)(originOffset - viewport, 0.0);
    return std::make_pair(next, items[k].key);
}

// ---------------------------------------------------------------------------
// Grids that build only the rows near the view

/// `Parent`, by a name the panel below can use: inside it `Parent` is the
/// element's own `Parent()`.
using RowParent = Parent;

/// A grid of one `ForEach` in a vertical scroll view that builds only the
/// rows near what is in sight: one view's height before and after the
/// effective viewport the scroll view gives it, or what the scroll view
/// shows while that is empty. A row out of sight takes the height it had
/// when last built, or that of the first item built; outside a scroll view
/// every row is built. Rows are built and dropped outside layout, after the
/// sight or the items change. Laid out as `GridPanel`.
struct LazyGridPanel : controls::PanelT<LazyGridPanel> {
    static constexpr double kBuildBudgetMs = 1.2;

    double minWidth = 120;
    double spacing = 8;
    std::optional<double> rowSpacing;
    std::optional<double> cellRatio;
    double cellExtra = 0;
    xaml::Thickness padding{0, 0, 0, 0};
    B::Motion const* reflow = nullptr;
    Places places;
    /// A list from a column (`EachProps::align`).
    bool list = false;
    /// Whether the enclosing kept-alive page is currently visible.
    bool pageShown = true;

    struct Item {
        std::string key;
        Cell<Value> value;
        Cell<bool> alive{true};
        std::unique_ptr<Scope> owner;
        controls::Grid host;
        /// The row's region in its host: removing it plays the
        /// `disappear` of what is in it.
        RowParent outer;
        RowParent region;
    };
    /// Rows whose item is gone, playing their `disappear` where they were.
    std::vector<std::pair<controls::Grid, Rect>> leaving;
    /// Where each built row was last arranged, by key.
    std::unordered_map<std::string, Rect> arranged;
    std::vector<Value> values;
    std::vector<std::string> keys;
    std::unordered_map<std::string, std::shared_ptr<Item>> built;
    /// Heights of built items by key, at the width they were measured at;
    /// the guess for the rest.
    std::unordered_map<std::string, float> heights;
    float guess = 0;
    float laidWidth = -1;
    /// In a vertical scroll view, and what of the grid is in sight there.
    bool scrolls = false;
    std::optional<Rect> sight;
    /// No effective viewport to go by. XAML Islands on Windows 10 only ever
    /// gives an empty one, and stops reporting it while the view scrolls.
    bool blind = true;
    /// The last layout: columns, their width, where each row starts.
    size_t columns = 1;
    float cell = 0;
    std::vector<float> starts{0.0f};
    std::function<std::shared_ptr<Item>(size_t)> make;
    std::function<void(std::shared_ptr<Item> const&)> drop;
    bool posted = false;
    bool disposed = false;
    bool trimmedWhileHidden = false;

    float Horizontal() const { return static_cast<float>(padding.Left + padding.Right); }
    float Vertical() const { return static_cast<float>(padding.Top + padding.Bottom); }
    float RowGap() const { return static_cast<float>(rowSpacing.value_or(spacing)); }
    std::optional<float> CellHeight(float width) const {
        if (!cellRatio || *cellRatio <= 0) return std::nullopt;
        return static_cast<float>(width / *cellRatio + cellExtra);
    }
    size_t Rows() const { return starts.size() - 1; }

    /// Where each row starts, from the heights known.
    void Lay() {
        size_t count = keys.size();
        size_t rows = (count + columns - 1) / columns;
        starts.assign(rows + 1, 0.0f);
        auto fixed = CellHeight(cell);
        float at = 0;
        for (size_t row = 0; row < rows; ++row) {
            starts[row] = at;
            float tallest = fixed.value_or(0.0f);
            if (!fixed) {
                for (size_t i = row * columns; i < (std::min)(count, (row + 1) * columns); ++i) {
                    auto found = heights.find(keys[i]);
                    tallest = (std::max)(tallest, found != heights.end() ? found->second : guess);
                }
            }
            at += tallest + RowGap();
        }
        starts[rows] = at;
    }

    /// The first row whose bottom is below `y`.
    size_t RowAt(float y) const {
        size_t low = 0, high = Rows();
        while (low < high) {
            size_t mid = (low + high) / 2;
            if (starts[mid + 1] - RowGap() <= y) low = mid + 1;
            else high = mid;
        }
        return low;
    }

    /// Number of leading rows whose items have all been measured with zero height.
    size_t MeasuredZeroRows() const {
        size_t rows = Rows();
        size_t count = keys.size();
        for (size_t row = 0; row < rows; ++row) {
            size_t end = (std::min)(count, (row + 1) * columns);
            for (size_t i = row * columns; i < end; ++i) {
                auto found = heights.find(keys[i]);
                if (found == heights.end() || found->second > 0.0f) return row;
            }
        }
        return rows;
    }

    /// The rows currently inside the visible viewport (without preload margin).
    std::pair<size_t, size_t> VisibleRange() const {
        size_t rows = Rows();
        if (!scrolls) return {0, rows};
        size_t first = (std::min)(rows, (8 + columns - 1) / columns);
        if (!sight || sight->Height <= 0 || laidWidth < 0) return {0, first};
        if (guess <= 0 && !CellHeight(cell)) return {0, (std::min)(rows, MeasuredZeroRows() + first)};
        float top = sight->Y - static_cast<float>(padding.Top);
        size_t from = (std::min)(rows, RowAt((std::max)(0.0f, top)));
        size_t to = (std::min)(rows, RowAt((std::max)(0.0f, top + sight->Height)) + 1);
        return {from, (std::max)(from, to)};
    }

    /// The rows to build, from the first to before the last.
    std::pair<size_t, size_t> Wanted() const {
        size_t rows = Rows();
        if (!scrolls) return {0, rows};
        size_t first = (std::min)(rows, (8 + columns - 1) / columns);
        if (!sight || sight->Height <= 0 || laidWidth < 0) return {0, first};
        if (guess <= 0 && !CellHeight(cell)) return {0, (std::min)(rows, MeasuredZeroRows() + first)};
        float top = sight->Y - static_cast<float>(padding.Top);
        size_t from = (std::min)(rows, RowAt((std::max)(0.0f, top - sight->Height * 0.15f)));
        size_t to = (std::min)(rows, RowAt((std::max)(0.0f, top + sight->Height * 1.10f)) + 1);
        return {from, (std::max)(from, to)};
    }

    /// Whether the rows built are the rows wanted.
    bool Current() const {
        auto [from, to] = Wanted();
        size_t end = (std::min)(keys.size(), to * columns);
        size_t start = (std::min)(end, from * columns);
        if (built.size() != end - start) return false;
        for (size_t i = start; i < end; ++i)
            if (!built.contains(keys[i])) return false;
        return true;
    }

    /// Reclaim bloated offscreen rows when a page is hidden while keeping the
    /// current preload band intact so hot tab returns never thrash row creation.
    void TrimOffscreen() {
        if (disposed || !scrolls || built.empty()) return;
        auto [from, to] = Wanted();
        size_t end = (std::min)(keys.size(), to * columns);
        size_t start = (std::min)(end, from * columns);
        size_t wantedCount = end - start;
        if (built.size() <= wantedCount) return;
        std::unordered_set<std::string> keepKeys;
        keepKeys.reserve(wantedCount);
        for (size_t i = start; i < end; ++i) keepKeys.insert(keys[i]);
        bool trimmed = false;
        for (auto it = built.begin(); it != built.end();) {
            if (keepKeys.contains(it->first)) {
                ++it;
                continue;
            }
            auto item = std::move(it->second);
            arranged.erase(it->first);
            it = built.erase(it);
            if (drop) drop(item);
            trimmed = true;
        }
        if (trimmed) InvalidateMeasure();
    }

    /// Release every virtualized child subtree while the enclosing kept-alive
    /// page or reusable window is hidden, preserving `keys`, `values`, cached
    /// row heights, estimated height, and scroll offset for sub-millisecond
    /// return followed by frame-budgeted viewport refill.
    void TrimWhenHidden() {
        if (disposed || !scrolls) return;
        trimmedWhileHidden = true;
        posted = false;
        if (built.empty() && leaving.empty()) return;
        for (auto& [key, item] : built) {
            item->alive.Mutate() = false;
            if (item->owner) item->owner->Silence();
            DeferredDispose::Enqueue(std::move(item->owner), std::move(item->host));
        }
        built.clear();
        arranged.clear();
        for (auto& [host, place] : leaving) {
            DeferredDispose::Enqueue(nullptr, std::move(host));
        }
        leaving.clear();
        Children().Clear();
    }

    void RestoreAfterHidden() {
        if (!trimmedWhileHidden) return;
        trimmedWhileHidden = false;
        if (!disposed && !keys.empty()) Later();
    }

    /// Build the rows wanted within the per-frame time budget and drop the rest.
    void Update(bool synchronous = false, std::string const* priorityKey = nullptr) {
        uint64_t traceStart = bern::Trace::Enabled() ? bern::Trace::Now() : 0;
        posted = false;
        if (disposed || !make || trimmedWhileHidden) return;
        auto [from, to] = Wanted();
        size_t end = (std::min)(keys.size(), to * columns);
        size_t start = (std::min)(end, from * columns);
        auto [visFrom, visTo] = VisibleRange();
        size_t visEnd = (std::min)(end, (std::max)(start, visTo * columns));
        size_t visStart = (std::min)(visEnd, (std::max)(start, visFrom * columns));

        std::unordered_map<std::string, std::shared_ptr<Item>> next;
        std::vector<size_t> missingVisible;
        std::vector<size_t> missingBuffer;
        std::optional<size_t> priorityIndex;
        for (size_t i = start; i < end; ++i) {
            if (auto found = built.find(keys[i]); found != built.end()) {
                next.emplace(keys[i], std::move(found->second));
                built.erase(found);
            } else if (priorityKey && keys[i] == *priorityKey) {
                priorityIndex = i;
            } else if (i >= visStart && i < visEnd) {
                missingVisible.push_back(i);
            } else {
                missingBuffer.push_back(i);
            }
        }

        double startMs = bern::QpcMillis();
        size_t builtNow = 0;
        bool sliced = false;
        auto tryBuild = [&](size_t idx, bool force) -> bool {
            if (!force && !synchronous && builtNow > 0) {
                double elapsed = bern::QpcMillis() - startMs;
                double avgItemMs = elapsed / static_cast<double>(builtNow);
                if (elapsed >= kBuildBudgetMs || (elapsed + avgItemMs * 0.75) > kBuildBudgetMs * 1.35) {
                    sliced = true;
                    return false;
                }
            }
            if (auto item = make(idx)) {
                next.emplace(keys[idx], std::move(item));
                ++builtNow;
            }
            return true;
        };
        if (priorityIndex) tryBuild(*priorityIndex, true);
        for (size_t idx : missingVisible) {
            if (!tryBuild(idx, false)) break;
        }
        if (!sliced) {
            for (size_t idx : missingBuffer) {
                if (!tryBuild(idx, false)) break;
            }
        }

        // A row whose item is gone plays its `disappear` where it was; a row
        // only scrolled out of range is detached immediately and disposed across frames.
        std::unordered_set<std::string> present(keys.begin(), keys.end());
        for (auto& [key, item] : built) {
            auto place = arranged.find(key);
            if (!present.contains(key) && place != arranged.end() && item->region.HasLeave()) {
                item->alive.Mutate() = false;
                item->owner->Dispose();
                item->outer.Remove(item->region);
                leaving.emplace_back(item->host, place->second);
            } else {
                drop(item);
            }
            if (place != arranged.end()) arranged.erase(place);
        }
        built = std::move(next);
        // Rows that have left are taken away.
        std::erase_if(leaving, [this](auto const& gone) {
            if (gone.first.Children().Size() > 0) return false;
            uint32_t at = 0;
            if (Children().IndexOf(gone.first, at)) Children().RemoveAt(at);
            return true;
        });
        InvalidateMeasure();
        if (sliced) Later();
        if (traceStart != 0) {
            uint64_t traceEnd = bern::Trace::Now();
            if (traceEnd > traceStart + 500) bern::Trace::UiSpan("ui.lazy_grid.update", traceStart, traceEnd, static_cast<uint64_t>(builtNow));
        }
    }

    /// `Update` on the next compositor frame so incremental slices never starve rendering.
    void Later() {
        if (disposed || posted || trimmedWhileHidden) return;
        posted = true;
        FrameQueue::Schedule([weak = get_weak()] {
            if (auto self = weak.get(); self && !self->disposed) self->Update();
        });
    }

    Size MeasureOverride(Size available) {
        if (disposed) {
            float prevH = Rows() ? (std::max)(0.0f, starts.back() - RowGap()) : 0.0f;
            float prevW = laidWidth >= 0.0f ? laidWidth : 0.0f;
            return Size{prevW + Horizontal(), prevH + Vertical()};
        }
        float inner = std::isinf(available.Width) ? 0.0f : (std::max)(0.0f, available.Width - Horizontal());
        // A list from a column given any width wants that of its widest row
        // built, as the column would.
        if (list && std::isinf(available.Width)) {
            for (auto& [key, item] : built) {
                item->host.Measure(Size{INFINITY, INFINITY});
                inner = (std::max)(inner, item->host.DesiredSize().Width);
            }
        }
        // Another width wraps text otherwise: heights are measured again.
        if (inner != laidWidth) {
            laidWidth = inner;
            heights.clear();
            guess = 0;
        }
        auto gap = static_cast<float>(spacing);
        columns = (std::max)(static_cast<size_t>((inner + gap) / static_cast<float>((std::max)(1.0, minWidth) + spacing)), size_t{1});
        cell = (std::max)(0.0f, (inner - gap * static_cast<float>(columns - 1)) / static_cast<float>(columns));
        for (auto& [key, item] : built) {
            item->host.Measure(Size{cell, INFINITY});
            float height = item->host.DesiredSize().Height;
            heights[key] = height;
            if (guess <= 0 && height > 0) guess = height;
        }
        for (auto& [host, place] : leaving) host.Measure(Size{place.Width, place.Height});
        Lay();
        // Rows that have left are taken away after this layout.
        bool left = std::any_of(leaving.begin(), leaving.end(), [](auto const& gone) { return gone.first.Children().Size() == 0; });
        if (!trimmedWhileHidden && (!Current() || left)) Later();
        float total = Rows() ? starts.back() - RowGap() : 0.0f;
        if (scrolls && built.empty() && !keys.empty() && !CellHeight(cell) && guess <= 0.0f && Rows() > 0) {
            float estRow = list ? 56.0f : (cell > 0.0f ? cell : 120.0f);
            total = static_cast<float>(Rows()) * (estRow + RowGap()) - RowGap();
        }
        return Size{inner + Horizontal(), total + Vertical()};
    }

    Size ArrangeOverride(Size final) {
        if (disposed) return final;
        auto gap = static_cast<float>(spacing);
        auto fixed = CellHeight(cell);
        std::vector<std::pair<xaml::UIElement, winrt::Windows::Foundation::Point>> now;
        for (size_t i = 0; i < keys.size() && i / columns < Rows(); ++i) {
            auto found = built.find(keys[i]);
            if (found == built.end()) continue;
            size_t row = i / columns;
            float rowHeight = starts[row + 1] - RowGap() - starts[row];
            // In a row of cells, taller content runs into the gap below.
            float height = fixed ? (std::max)(*fixed, found->second->host.DesiredSize().Height) : rowHeight;
            Rect rect{static_cast<float>(padding.Left) + static_cast<float>(i % columns) * (cell + gap), static_cast<float>(padding.Top) + starts[row], cell, height};
            found->second->host.Arrange(rect);
            arranged[keys[i]] = rect;
            if (reflow) now.emplace_back(found->second->host, winrt::Windows::Foundation::Point{rect.X, rect.Y});
        }
        for (auto& [host, place] : leaving) host.Arrange(place);
        if (reflow) places.Arranged(reflow, std::move(now));
        return final;
    }
};

/// `Grid` whose items are one `ForEach`: in a vertical scroll view it builds
/// only the rows near what is in sight (`LazyGridPanel`); elsewhere it
/// builds them all. A built row keeps its elements, controls and state
/// while its key stays and it is near the view; its value is a cell the
/// row's bindings read.
inline void LazyGrid(Parent const& p, Ctx const& ctx, GridProps props, EachProps each, Build row) {
    auto impl = winrt::make_self<LazyGridPanel>();
    impl->reflow = props.reflow ? props.reflow : each.reflow;
    controls::Panel panel = impl.as<controls::Panel>();
    SetRole(panel, L"bern-fill-width");
    LazyGridPanel* grid = impl.get();
    KeepReflow(panel, [grid](Motion const* motion) { grid->reflow = motion; });
    auto viewport = ctx.scroll ? ctx.scroll->viewer.get() : nullptr;
    grid->scrolls = viewport && !ctx.scroll->horizontal;
    auto keep = winrt::make_weak(panel);
    auto relayout = [keep, grid] {
        if (auto panel = keep.get(); panel && !grid->disposed) panel.InvalidateMeasure();
    };
    BindLen(ctx, props.minWidth, props.animate, [grid, relayout](double v) {
        grid->minWidth = (std::max)(1.0, v);
        relayout();
    });
    BindLen(ctx, props.gap, props.animate, [grid, relayout](double v) {
        grid->spacing = (std::max)(0.0, v);
        relayout();
    });
    BindPadding(ctx, props.padding, props.paddingX, props.paddingY, props.animate, [grid, relayout](double x, double y) {
        grid->padding = xaml::Thickness{x, y, x, y};
        relayout();
    });
    BindLen(ctx, props.rowGap, props.animate, [grid, relayout](double v) {
        grid->rowSpacing = (std::max)(0.0, v);
        relayout();
    });
    grid->cellRatio = props.cellRatio;
    BindLen(ctx, props.cellExtra, props.animate, [grid, relayout](double v) {
        grid->cellExtra = v;
        relayout();
    });
    // Rows added in one update take turns with `stagger`, and play their
    // `appear` transition; rows built as the view scrolls do not.
    auto stagger = each.stagger ? each.stagger : props.stagger;
    auto rowsCtx = stagger ? Staggered(ctx, *stagger) : ctx;
    auto animated = std::make_shared<bool>(false);
    std::string name = each.variable;
    auto scroll = ctx.scroll;
    std::optional<xaml::HorizontalAlignment> across;
    if (each.align) {
        std::string_view align = each.align;
        across = align == "center" ? xaml::HorizontalAlignment::Center
            : align == "trailing" ? xaml::HorizontalAlignment::Right
            : xaml::HorizontalAlignment::Left;
    }
    grid->make = [grid, row, rowsCtx, name, scroll, animated, across](size_t i) {
        auto id = grid->keys[i];
        controls::Grid host;
        auto outer = across ? Parent::Aligned(host, across, std::nullopt) : Parent::Of(host);
        auto region = outer.Sub();
        auto item = std::make_shared<LazyGridPanel::Item>(LazyGridPanel::Item{id, Cell<Value>(grid->values[i]), Cell<bool>(true), std::make_unique<Scope>(), host, outer, region});
        auto cell = item->value;
        auto rowCtx = rowsCtx.WithShown(item->alive).WithKey([id] { return id; }).WithLocal(name, [cell] { return cell.Get(); });
        Structure::Scope structural(*animated);
        Structure::PageAppearScope stopCapture(nullptr);
        Reactive::Untrack([&] {
            item->owner->Run([&] { row(item->region, rowCtx); });
            return 0;
        });
        grid->Children().Append(item->host);
        // The row's element, known by its key: scroll views find their
        // items this way.
        if (scroll && scroll->tracksItems && item->host.Children().Size() > 0)
            TrackScrollItem(scroll, *item->owner, id, item->host.Children().GetAt(0));
        return item;
    };
    grid->drop = [grid](std::shared_ptr<LazyGridPanel::Item> const& item) {
        item->alive.Mutate() = false;
        if (item->owner) item->owner->Silence();
        uint32_t at = 0;
        if (grid->Children().IndexOf(item->host, at)) grid->Children().RemoveAt(at);
        DeferredDispose::Enqueue(std::move(item->owner), std::move(item->host));
    };
    // What the scroll view shows, in the grid's coordinates. Reading from the
    // owning ScrollViewer keeps the viewport intact even while an ancestor
    // Composition translation (such as an entry sheet transition) clips
    // EffectiveViewportChanged against the window bounds, or on XAML Islands
    // where EffectiveViewportChanged reports an empty rect.
    auto look = [keep, grid, scroll] {
        auto panel = keep.get();
        if (!panel || grid->disposed || !grid->scrolls) return;
        auto viewer = scroll->viewer.get();
        if (!viewer) return;
        auto port = static_cast<float>(viewer.ViewportHeight());
        if (port <= 0) return;
        try {
            auto content = viewer.Content().try_as<xaml::UIElement>();
            if (!content) return;
            auto origin = panel.TransformToVisual(content).TransformPoint({0, 0});
            grid->sight = Rect{0, static_cast<float>(viewer.VerticalOffset()) - origin.Y, static_cast<float>(panel.ActualWidth()), port};
        } catch (winrt::hresult_error const&) {
        }
    };
    auto sighted = panel.EffectiveViewportChanged([grid, look, scroll](xaml::FrameworkElement const&, xaml::EffectiveViewportChangedEventArgs const& args) {
        if (grid->disposed) return;
        auto viewport = args.EffectiveViewport();
        grid->blind = viewport.Height < 0;
        if (grid->blind || (grid->scrolls && scroll && scroll->viewer.get())) look();
        else grid->sight = viewport;
        if (grid->scrolls && !grid->Current()) grid->Later();
    });
    winrt::event_token viewed{}, sized{}, loadedToken{};
    uint64_t revealToken = 0;
    // A scroll view's `position` reaches rows not built yet.
    if (grid->scrolls) {
        auto follow = [grid, look](auto&&, auto&&) {
            if (grid->disposed) return;
            look();
            if (!grid->Current()) grid->Later();
        };
        viewed = viewport.ViewChanged(follow);
        sized = viewport.SizeChanged(follow);
        loadedToken = panel.Loaded(follow);
        look();
        revealToken = scroll->nextReveal++;
        scroll->reveal.emplace(revealToken, [keep, grid, weakViewer = scroll->viewer](std::string const& key) -> xaml::UIElement {
            auto panel = keep.get();
            auto viewer = weakViewer.get();
            if (!panel || grid->disposed || !grid->make || !viewer) return nullptr;
            auto at = std::find(grid->keys.begin(), grid->keys.end(), key);
            if (at == grid->keys.end()) return nullptr;
            size_t row = static_cast<size_t>(at - grid->keys.begin()) / grid->columns;
            if (row >= grid->Rows()) return nullptr;
            // Stand near the row, and build the rows in sight there.
            float port = static_cast<float>(viewer.ViewportHeight());
            float y = static_cast<float>(grid->padding.Top) + grid->starts[row];
            try {
                auto content = viewer.Content().try_as<xaml::UIElement>();
                if (content) {
                    auto origin = panel.TransformToVisual(content).TransformPoint({0, 0});
                    viewer.ChangeView(nullptr, static_cast<double>(origin.Y + y), nullptr, true);
                }
            } catch (winrt::hresult_error const&) {
            }
            if (port > 0) grid->sight = Rect{0, y, static_cast<float>(panel.ActualWidth()), port};
            grid->trimmedWhileHidden = false;
            grid->Update(false, &key);
            auto found = grid->built.find(key);
            if (found == grid->built.end() || found->second->host.Children().Size() == 0) return nullptr;
            return found->second->host.Children().GetAt(0);
        });
    }
    bool fromColumn = each.align != nullptr;
    grid->list = fromColumn;
    if (ctx.shown) {
        grid->pageShown = ctx.PeekShown();
        Reactive::Run([keep, grid, shown = ctx.shown] {
            bool visible = IsShownTracked(shown);
            auto panel = keep.get();
            if (!panel || grid->pageShown == visible) return;
            grid->pageShown = visible;
            Reactive::Untrack([&] {
                if (!visible) {
                    Host::Post([keep, grid] {
                        if (auto p = keep.get(); p && !grid->disposed && !grid->pageShown) grid->TrimOffscreen();
                    });
                } else if (!grid->disposed) {
                    if (grid->trimmedWhileHidden) grid->RestoreAfterHidden();
                    else if (!grid->Current()) grid->Later();
                }
                return 0;
            });
        });
    }
    auto surfaces = ctx.pageSurfaces ? ctx.pageSurfaces : (ctx.win ? ctx.win->windowSurfaces : nullptr);
    uint64_t listSurfaceToken = 0;
    if (surfaces) {
        if (surfaces->trimmed && grid->scrolls && !grid->pageShown) grid->trimmedWhileHidden = true;
        listSurfaceToken = surfaces->RegisterList(
            panel,
            [keep, grid] {
                if (auto p = keep.get(); p && !grid->disposed) grid->TrimWhenHidden();
            },
            [keep, grid] {
                if (auto p = keep.get(); p && !grid->disposed) grid->RestoreAfterHidden();
            });
    }
    Reactive::Run([grid, scroll, fromColumn, items = each.items, key = each.key, ctx = rowsCtx, animated, first = std::make_shared<bool>(true)] {
        auto list = R::AsList(items(ctx));
        // A list without rows takes no place, nor a gap, in its column.
        if (fromColumn) {
            auto wanted = list.empty() ? xaml::Visibility::Collapsed : xaml::Visibility::Visible;
            if (grid->Visibility() != wanted) {
                grid->Visibility(wanted);
                // Collapsed, it was never measured, and its containers were
                // laid out without it: measured again from the old, empty
                // constraint it would stay zero wide, its rows built and out
                // of sight, until the window changed size. They measure it
                // again, up to the scroll view.
                xaml::DependencyObject at = *grid;
                while (at) {
                    if (auto element = at.try_as<xaml::UIElement>()) element.InvalidateMeasure();
                    if (at.try_as<controls::ScrollViewer>()) break;
                    at = media::VisualTreeHelper::GetParent(at);
                }
            }
        }
        Reactive::Untrack([&] {
            grid->values.assign(list.begin(), list.end());
            grid->keys.clear();
            for (auto const& item : list) grid->keys.push_back(R::KeyText(R::At(item, {key})));
            // Rows still near the view follow their items' new values.
            for (size_t i = 0; i < list.size(); ++i)
                if (auto found = grid->built.find(grid->keys[i]); found != grid->built.end()) found->second->value.Set(list[i]);
            bool wasFirst = *first;
            *animated = !wasFirst;
            *first = false;
            grid->Lay();
            bool deferInitial = wasFirst && grid->scrolls && (!scroll || !scroll->wantsInitialPosition) && grid->built.empty() && !grid->keys.empty();
            if (grid->trimmedWhileHidden) {
                // Hidden and trimmed: keep keys/estimates fresh and refill on restore.
            } else if (deferInitial) {
                // Defer initial row creation inside scrollable views to the next
                // compositor frame after first MeasureOverride so mounting a fresh
                // list/grid stays sub-4ms without breaking non-scrolling or
                // `open_at`/`open_center` layout contracts.
                grid->InvalidateMeasure();
            } else {
                grid->Update();
            }
            *animated = false;
            return 0;
        });
    });
    Reactive::OnImmediateCleanup([impl, sighted, scroll, viewed, sized, loadedToken, revealToken, surfaces, listSurfaceToken] {
        impl->disposed = true;
        impl->make = nullptr;
        impl->drop = nullptr;
        if (surfaces && listSurfaceToken != 0) surfaces->UnregisterList(listSurfaceToken);
        impl->EffectiveViewportChanged(sighted);
        if (loadedToken.value) impl->Loaded(loadedToken);
        if (impl->scrolls) {
            scroll->reveal.erase(revealToken);
            if (auto viewer = scroll->viewer.get()) {
                viewer.ViewChanged(viewed);
                viewer.SizeChanged(sized);
            }
        }
        for (auto& [key, item] : impl->built) {
            item->alive.Mutate() = false;
            if (item->owner) item->owner->Silence();
        }
    });
    Reactive::OnCleanup([impl] {
        // Detach the panel visually at once, then drain row scopes and detached
        // hosts across subsequent UI frames to avoid synchronous teardown stalls.
        if (auto rawParent = media::VisualTreeHelper::GetParent(*impl)) {
            if (auto parent = rawParent.try_as<controls::Panel>()) {
                uint32_t at = 0;
                if (parent.Children().IndexOf(*impl, at)) parent.Children().RemoveAt(at);
            }
        }
        impl->Children().Clear();
        for (auto& [key, item] : impl->built) {
            item->alive.Mutate() = false;
            if (item->owner) item->owner->Silence();
            DeferredDispose::Enqueue(std::move(item->owner), std::move(item->host));
        }
        impl->built.clear();
    });
    Place(p, panel);
}

/// A row of one `ForEach` in a horizontal scroll view that builds only the
/// items near what is in sight (±1 viewport around `HorizontalOffset` and
/// `ViewportWidth`) and caches measured widths by key.
struct LazyRowPanel : controls::PanelT<LazyRowPanel> {
    static constexpr double kBuildBudgetMs = 1.2;

    double spacing = 8;
    xaml::Thickness padding{0, 0, 0, 0};
    xaml::VerticalAlignment cross = xaml::VerticalAlignment::Center;
    B::Motion const* reflow = nullptr;
    Places places;

    struct Item {
        std::string key;
        Cell<Value> value;
        Cell<bool> alive{true};
        std::unique_ptr<Scope> owner;
        controls::Grid host;
        RowParent outer;
        RowParent region;
    };
    std::vector<std::pair<controls::Grid, Rect>> leaving;
    std::unordered_map<std::string, Rect> arranged;
    std::vector<Value> values;
    std::vector<std::string> keys;
    std::unordered_map<std::string, std::shared_ptr<Item>> built;
    std::unordered_map<std::string, float> widths;
    float guess = 0;
    bool laid = false;
    bool scrolls = false;
    bool pageShown = true;
    std::optional<Rect> sight;
    bool blind = true;
    std::vector<float> starts{0.0f};
    std::function<std::shared_ptr<Item>(size_t)> make;
    std::function<void(std::shared_ptr<Item> const&)> drop;
    bool posted = false;
    bool disposed = false;
    bool trimmedWhileHidden = false;
    float lastTallest = 0.0f;

    float Horizontal() const { return static_cast<float>(padding.Left + padding.Right); }
    float Vertical() const { return static_cast<float>(padding.Top + padding.Bottom); }
    float Gap() const { return static_cast<float>(spacing); }

    void Lay() {
        size_t count = keys.size();
        starts.assign(count + 1, 0.0f);
        float gap = Gap();
        float at = 0;
        for (size_t i = 0; i < count; ++i) {
            starts[i] = at;
            auto found = widths.find(keys[i]);
            float w = found != widths.end() ? found->second : guess;
            at += w + gap;
        }
        starts[count] = at;
    }

    size_t ItemAt(float x) const {
        size_t count = keys.size();
        size_t low = 0, high = count;
        float gap = Gap();
        while (low < high) {
            size_t mid = (low + high) / 2;
            if (starts[mid + 1] - gap <= x) low = mid + 1;
            else high = mid;
        }
        return low;
    }

    /// Number of leading items that have all been measured with zero width.
    size_t MeasuredZeroItems() const {
        size_t count = keys.size();
        for (size_t i = 0; i < count; ++i) {
            auto found = widths.find(keys[i]);
            if (found == widths.end() || found->second > 0.0f) return i;
        }
        return count;
    }

    std::pair<size_t, size_t> VisibleRange() const {
        size_t count = keys.size();
        if (!scrolls) return {0, count};
        size_t first = (std::min)(count, size_t{8});
        if (!sight || !laid) return {0, first};
        float port = sight->Width;
        if (port <= 0) return {0, first};
        if (guess <= 0) return {0, (std::min)(count, MeasuredZeroItems() + first)};
        float left = sight->X - static_cast<float>(padding.Left);
        size_t from = (std::min)(count, ItemAt((std::max)(0.0f, left)));
        size_t to = (std::min)(count, ItemAt((std::max)(0.0f, left + port)) + 1);
        return {from, (std::max)(from, to)};
    }

    std::pair<size_t, size_t> Wanted() const {
        size_t count = keys.size();
        if (!scrolls) return {0, count};
        size_t first = (std::min)(count, size_t{8});
        if (!sight || !laid) return {0, first};
        float port = sight->Width;
        if (port <= 0) return {0, first};
        if (guess <= 0) return {0, (std::min)(count, MeasuredZeroItems() + first)};
        float left = sight->X - static_cast<float>(padding.Left);
        size_t from = (std::min)(count, ItemAt((std::max)(0.0f, left - port * 0.15f)));
        size_t to = (std::min)(count, ItemAt((std::max)(0.0f, left + port * 1.10f)) + 1);
        return {from, (std::max)(from, to)};
    }

    /// Release off-screen buffer items while this row lives on a collapsed
    /// kept-alive page, keeping visible items warm for instant hot return.
    void TrimOffscreen() {
        if (disposed || !scrolls || !drop || built.empty()) return;
        auto [visStart, visEnd] = VisibleRange();
        std::unordered_set<std::string> keep;
        for (size_t i = visStart; i < (std::min)(keys.size(), visEnd); ++i) keep.insert(keys[i]);
        bool trimmed = false;
        for (auto it = built.begin(); it != built.end();) {
            if (!keep.contains(it->first)) {
                auto item = std::move(it->second);
                arranged.erase(it->first);
                it = built.erase(it);
                drop(item);
                trimmed = true;
            } else {
                ++it;
            }
        }
        if (trimmed) InvalidateMeasure();
    }

    /// Release every virtualized child subtree while the enclosing kept-alive
    /// page or reusable window is hidden, preserving `keys`, `values`, cached
    /// item widths, row height, and horizontal scroll offset.
    void TrimWhenHidden() {
        if (disposed || !scrolls) return;
        trimmedWhileHidden = true;
        posted = false;
        if (built.empty() && leaving.empty()) return;
        for (auto& [key, item] : built) {
            item->alive.Mutate() = false;
            if (item->owner) item->owner->Silence();
            DeferredDispose::Enqueue(std::move(item->owner), std::move(item->host));
        }
        built.clear();
        arranged.clear();
        for (auto& [host, place] : leaving) {
            DeferredDispose::Enqueue(nullptr, std::move(host));
        }
        leaving.clear();
        Children().Clear();
    }

    void RestoreAfterHidden() {
        if (!trimmedWhileHidden) return;
        trimmedWhileHidden = false;
        if (!disposed && !keys.empty()) Later();
    }

    bool Current() const {
        auto [from, to] = Wanted();
        size_t end = (std::min)(keys.size(), to);
        size_t start = (std::min)(end, from);
        if (built.size() != end - start) return false;
        for (size_t i = start; i < end; ++i)
            if (!built.contains(keys[i])) return false;
        return true;
    }

    void Update(bool synchronous = false, std::string const* priorityKey = nullptr) {
        uint64_t traceStart = bern::Trace::Enabled() ? bern::Trace::Now() : 0;
        posted = false;
        if (disposed || !make || trimmedWhileHidden) return;
        auto [from, to] = Wanted();
        size_t end = (std::min)(keys.size(), to);
        size_t start = (std::min)(end, from);
        auto [visFrom, visTo] = VisibleRange();
        size_t visEnd = (std::min)(end, (std::max)(start, visTo));
        size_t visStart = (std::min)(visEnd, (std::max)(start, visFrom));

        std::unordered_map<std::string, std::shared_ptr<Item>> next;
        std::vector<size_t> missingVisible;
        std::vector<size_t> missingBuffer;
        std::optional<size_t> priorityIndex;
        for (size_t i = start; i < end; ++i) {
            if (auto found = built.find(keys[i]); found != built.end()) {
                next.emplace(keys[i], std::move(found->second));
                built.erase(found);
            } else if (priorityKey && keys[i] == *priorityKey) {
                priorityIndex = i;
            } else if (i >= visStart && i < visEnd) {
                missingVisible.push_back(i);
            } else {
                missingBuffer.push_back(i);
            }
        }

        double startMs = bern::QpcMillis();
        size_t builtNow = 0;
        bool sliced = false;
        auto tryBuild = [&](size_t idx, bool force) -> bool {
            if (!force && !synchronous && builtNow > 0) {
                double elapsed = bern::QpcMillis() - startMs;
                double avgItemMs = elapsed / static_cast<double>(builtNow);
                if (elapsed >= kBuildBudgetMs || (elapsed + avgItemMs * 0.75) > kBuildBudgetMs * 1.35) {
                    sliced = true;
                    return false;
                }
            }
            if (auto item = make(idx)) {
                next.emplace(keys[idx], std::move(item));
                ++builtNow;
            }
            return true;
        };
        if (priorityIndex) tryBuild(*priorityIndex, true);
        for (size_t idx : missingVisible) {
            if (!tryBuild(idx, false)) break;
        }
        if (!sliced) {
            for (size_t idx : missingBuffer) {
                if (!tryBuild(idx, false)) break;
            }
        }

        std::unordered_set<std::string> present(keys.begin(), keys.end());
        for (auto& [key, item] : built) {
            auto place = arranged.find(key);
            if (!present.contains(key) && place != arranged.end()) {
                item->owner->Dispose();
                item->outer.Remove(item->region);
                leaving.emplace_back(item->host, place->second);
            } else {
                drop(item);
            }
            if (place != arranged.end()) arranged.erase(place);
        }
        built = std::move(next);
        std::erase_if(leaving, [this](auto const& gone) {
            if (gone.first.Children().Size() > 0) return false;
            uint32_t at = 0;
            if (Children().IndexOf(gone.first, at)) Children().RemoveAt(at);
            return true;
        });
        InvalidateMeasure();
        if (sliced) Later();
        if (traceStart != 0) {
            uint64_t traceEnd = bern::Trace::Now();
            if (traceEnd > traceStart + 500) bern::Trace::UiSpan("ui.lazy_row.update", traceStart, traceEnd, static_cast<uint64_t>(builtNow));
        }
    }

    void Later() {
        if (disposed || posted || trimmedWhileHidden) return;
        posted = true;
        FrameQueue::Schedule([weak = get_weak()] {
            if (auto self = weak.get(); self && !self->disposed) self->Update();
        });
    }

    Size MeasureOverride(Size available) {
        if (disposed) {
            float prevW = keys.empty() ? 0.0f : (std::max)(0.0f, starts.back() - Gap());
            return Size{prevW + Horizontal(), lastTallest + Vertical()};
        }
        laid = true;
        float availH = std::isinf(available.Height) ? INFINITY : (std::max)(0.0f, available.Height - Vertical());
        float tallest = 0.0f;
        for (auto& [key, item] : built) {
            item->host.Measure(Size{INFINITY, availH});
            auto desired = item->host.DesiredSize();
            float w = desired.Width;
            widths[key] = w;
            if (guess <= 0 && w > 0) guess = w;
            tallest = (std::max)(tallest, desired.Height);
        }
        if (scrolls && built.empty() && !keys.empty() && lastTallest > 0.0f) {
            tallest = lastTallest;
        } else {
            lastTallest = tallest;
        }
        for (auto& [host, place] : leaving) host.Measure(Size{place.Width, place.Height});
        Lay();
        bool left = std::any_of(leaving.begin(), leaving.end(), [](auto const& gone) { return gone.first.Children().Size() == 0; });
        if (!trimmedWhileHidden && (!Current() || left)) Later();
        float total = keys.empty() ? 0.0f : (std::max)(0.0f, starts.back() - Gap());
        if (scrolls && built.empty() && !keys.empty() && guess <= 0.0f) {
            total = static_cast<float>(keys.size()) * (120.0f + Gap()) - Gap();
        }
        return Size{total + Horizontal(), tallest + Vertical()};
    }

    Size ArrangeOverride(Size final) {
        if (disposed) return final;
        float innerH = (std::max)(0.0f, final.Height - Vertical());
        float gap = Gap();
        std::vector<std::pair<xaml::UIElement, winrt::Windows::Foundation::Point>> now;
        for (size_t i = 0; i < keys.size() && i + 1 < starts.size(); ++i) {
            auto found = built.find(keys[i]);
            if (found == built.end()) continue;
            float w = (std::max)(0.0f, starts[i + 1] - gap - starts[i]);
            float natH = found->second->host.DesiredSize().Height;
            float itemH = (cross == xaml::VerticalAlignment::Stretch) ? innerH : (std::min)(natH, innerH);
            float y = static_cast<float>(padding.Top);
            if (cross == xaml::VerticalAlignment::Center) y += (std::max)(0.0f, innerH - itemH) / 2.0f;
            else if (cross == xaml::VerticalAlignment::Bottom) y += (std::max)(0.0f, innerH - itemH);
            Rect rect{static_cast<float>(padding.Left) + starts[i], y, w, (std::max)(0.0f, itemH)};
            found->second->host.Arrange(rect);
            arranged[keys[i]] = rect;
            if (reflow) now.emplace_back(found->second->host, winrt::Windows::Foundation::Point{rect.X, rect.Y});
        }
        for (auto& [host, place] : leaving) host.Arrange(place);
        if (reflow) places.Arranged(reflow, std::move(now));
        return final;
    }
};

/// `Row` whose items are one `ForEach`: in a horizontal scroll view it builds
/// only the items near what is in sight (±1 viewport) and caches each item's
/// width; elsewhere it builds them all.
inline void LazyRow(Parent const& p, Ctx const& ctx, StackProps props, EachProps each, Build itemBuild) {
    auto impl = winrt::make_self<LazyRowPanel>();
    impl->reflow = each.reflow;
    std::string_view align = props.align ? props.align : "";
    impl->cross = align == "top" || align == "baseline" ? xaml::VerticalAlignment::Top
        : align == "bottom" ? xaml::VerticalAlignment::Bottom
        : align == "fill" ? xaml::VerticalAlignment::Stretch
        : xaml::VerticalAlignment::Center;
    controls::Panel panel = impl.as<controls::Panel>();
    SetRole(panel, L"bern-row");
    LazyRowPanel* row = impl.get();
    KeepReflow(panel, [row](Motion const* motion) { row->reflow = motion; });
    auto keep = winrt::make_weak(panel);
    auto relayout = [keep, row] {
        if (auto panel = keep.get(); panel && !row->disposed) panel.InvalidateMeasure();
    };
    BindLen(ctx, props.gap, props.animate, [row, relayout](double v) {
        row->spacing = (std::max)(0.0, v);
        relayout();
    });
    BindPadding(ctx, props.padding, props.paddingX, props.paddingY, props.animate, [row, relayout](double x, double y) {
        row->padding = xaml::Thickness{x, y, x, y};
        relayout();
    });
    BindLen(ctx, props.width, props.animate, [panel](double v) { panel.Width((std::max)(0.0, v)); });
    BindLen(ctx, props.maxWidth, props.animate, [panel](double v) { panel.MaxWidth(v > 0.0 ? v : std::numeric_limits<double>::infinity()); });
    BindLen(ctx, props.height, props.animate, [panel](double v) { panel.Height((std::max)(0.0, v)); });

    auto rowsCtx = each.stagger ? Staggered(ctx, *each.stagger) : ctx;
    auto animated = std::make_shared<bool>(false);
    std::string name = each.variable;
    auto scroll = ctx.scroll;
    auto cross = impl->cross;
    row->make = [row, itemBuild, rowsCtx, name, scroll, animated, cross](size_t i) {
        auto id = row->keys[i];
        controls::Grid host;
        host.VerticalAlignment(cross);
        auto outer = Parent::Aligned(host, std::nullopt, cross);
        auto region = outer.Sub();
        auto item = std::make_shared<LazyRowPanel::Item>(LazyRowPanel::Item{id, Cell<Value>(row->values[i]), Cell<bool>(true), std::make_unique<Scope>(), host, outer, region});
        auto cell = item->value;
        auto itemCtx = rowsCtx.WithShown(item->alive).WithKey([id] { return id; }).WithLocal(name, [cell] { return cell.Get(); });
        Structure::Scope structural(*animated);
        Structure::PageAppearScope stopCapture(nullptr);
        Reactive::Untrack([&] {
            item->owner->Run([&] { itemBuild(item->region, itemCtx); });
            return 0;
        });
        row->Children().Append(item->host);
        if (scroll && scroll->tracksItems && item->host.Children().Size() > 0)
            TrackScrollItem(scroll, *item->owner, id, item->host.Children().GetAt(0));
        return item;
    };
    row->drop = [row](std::shared_ptr<LazyRowPanel::Item> const& item) {
        item->alive.Mutate() = false;
        if (item->owner) item->owner->Silence();
        uint32_t at = 0;
        if (row->Children().IndexOf(item->host, at)) row->Children().RemoveAt(at);
        DeferredDispose::Enqueue(std::move(item->owner), std::move(item->host));
    };

    struct ScrollHook {
        winrt::weak_ref<controls::ScrollViewer> viewer;
        winrt::event_token viewed{};
        winrt::event_token sized{};
        std::shared_ptr<ScrollInfo> scroll;
        uint64_t revealToken = 0;
    };
    auto hook = std::make_shared<ScrollHook>();
    hook->scroll = (ctx.scroll && ctx.scroll->horizontal) ? ctx.scroll : nullptr;
    auto look = [keep, row, hook] {
        auto panel = keep.get();
        auto viewer = hook->viewer.get();
        if (!panel || !viewer || row->disposed || !row->scrolls) return;
        auto port = static_cast<float>(viewer.ViewportWidth());
        if (port <= 0) return;
        try {
            auto content = viewer.Content().try_as<xaml::UIElement>();
            if (!content) return;
            auto origin = panel.TransformToVisual(content).TransformPoint({0, 0});
            row->sight = Rect{static_cast<float>(viewer.HorizontalOffset()) - origin.X, 0, port, static_cast<float>(panel.ActualHeight())};
        } catch (winrt::hresult_error const&) {
        }
    };
    auto attachViewer = [row, hook, look](controls::ScrollViewer const& viewer) {
        if (!viewer || row->disposed || hook->viewer.get() == viewer) return;
        if (auto old = hook->viewer.get()) {
            if (hook->viewed.value) old.ViewChanged(hook->viewed);
            if (hook->sized.value) old.SizeChanged(hook->sized);
        }
        hook->viewer = winrt::make_weak(viewer);
        row->scrolls = true;
        auto follow = [row, look](auto&&, auto&&) {
            if (row->disposed) return;
            look();
            if (!row->Current()) row->Later();
        };
        hook->viewed = viewer.ViewChanged(follow);
        hook->sized = viewer.SizeChanged(follow);
        look();
        if (!row->Current()) row->Later();
    };
    if (hook->scroll) {
        if (auto viewer = hook->scroll->viewer.get()) attachViewer(viewer);
        hook->revealToken = hook->scroll->nextReveal++;
        hook->scroll->reveal.emplace(hook->revealToken, [keep, row, weakViewer = hook->scroll->viewer](std::string const& key) -> xaml::UIElement {
            auto panel = keep.get();
            auto viewer = weakViewer.get();
            if (!panel || row->disposed || !row->make || !viewer) return nullptr;
            auto at = std::find(row->keys.begin(), row->keys.end(), key);
            if (at == row->keys.end()) return nullptr;
            size_t idx = static_cast<size_t>(at - row->keys.begin());
            if (idx >= row->starts.size()) return nullptr;
            float port = static_cast<float>(viewer.ViewportWidth());
            float x = static_cast<float>(row->padding.Left) + row->starts[idx];
            try {
                auto content = viewer.Content().try_as<xaml::UIElement>();
                if (content) {
                    auto origin = panel.TransformToVisual(content).TransformPoint({0, 0});
                    viewer.ChangeView(static_cast<double>(origin.X + x), nullptr, nullptr, true);
                }
            } catch (winrt::hresult_error const&) {
            }
            if (port > 0) row->sight = Rect{x, 0, port, static_cast<float>(panel.ActualHeight())};
            row->trimmedWhileHidden = false;
            row->Update(false, &key);
            auto found = row->built.find(key);
            if (found == row->built.end() || found->second->host.Children().Size() == 0) return nullptr;
            return found->second->host.Children().GetAt(0);
        });
    }
    auto loadedToken = panel.Loaded([keep, row, hook, look, attachViewer](auto&&, auto&&) {
        if (row->disposed) return;
        if (hook->viewer.get()) {
            look();
            if (!row->Current()) row->Later();
            return;
        }
        auto panel = keep.get();
        if (!panel) return;
        for (xaml::DependencyObject at = media::VisualTreeHelper::GetParent(panel); at; at = media::VisualTreeHelper::GetParent(at)) {
            if (auto outer = at.try_as<controls::ScrollViewer>(); outer && outer.HorizontalScrollMode() != controls::ScrollMode::Disabled) {
                attachViewer(outer);
                break;
            }
        }
    });
    auto sighted = panel.EffectiveViewportChanged([row, look, hook](xaml::FrameworkElement const&, xaml::EffectiveViewportChangedEventArgs const& args) {
        if (row->disposed) return;
        auto viewport = args.EffectiveViewport();
        row->blind = viewport.Width < 0;
        if (row->blind || hook->viewer.get()) look();
        else row->sight = viewport;
        if (row->scrolls && !row->Current()) row->Later();
    });
    if (ctx.shown) {
        row->pageShown = ctx.PeekShown();
        Reactive::Run([keep, row, shown = ctx.shown] {
            bool visible = IsShownTracked(shown);
            auto panel = keep.get();
            if (!panel || row->pageShown == visible) return;
            row->pageShown = visible;
            Reactive::Untrack([&] {
                if (!visible) {
                    Host::Post([keep, row] {
                        if (auto p = keep.get(); p && !row->disposed && !row->pageShown) row->TrimOffscreen();
                    });
                } else if (!row->disposed) {
                    if (row->trimmedWhileHidden) row->RestoreAfterHidden();
                    else if (!row->Current()) row->Later();
                }
                return 0;
            });
        });
    }
    auto surfaces = ctx.pageSurfaces ? ctx.pageSurfaces : (ctx.win ? ctx.win->windowSurfaces : nullptr);
    uint64_t listSurfaceToken = 0;
    if (surfaces) {
        if (surfaces->trimmed && row->scrolls && !row->pageShown) row->trimmedWhileHidden = true;
        listSurfaceToken = surfaces->RegisterList(
            panel,
            [keep, row] {
                if (auto p = keep.get(); p && !row->disposed) row->TrimWhenHidden();
            },
            [keep, row] {
                if (auto p = keep.get(); p && !row->disposed) row->RestoreAfterHidden();
            });
    }
    Reactive::Run([row, hook, items = each.items, key = each.key, ctx = rowsCtx, animated, first = std::make_shared<bool>(true)] {
        auto list = R::AsList(items(ctx));
        Reactive::Untrack([&] {
            row->values.assign(list.begin(), list.end());
            row->keys.clear();
            for (auto const& item : list) row->keys.push_back(R::KeyText(R::At(item, {key})));
            std::unordered_set<std::string> present(row->keys.begin(), row->keys.end());
            std::erase_if(row->widths, [&present](auto const& entry) { return !present.contains(entry.first); });
            for (size_t i = 0; i < list.size(); ++i)
                if (auto found = row->built.find(row->keys[i]); found != row->built.end()) found->second->value.Set(list[i]);
            bool wasFirst = *first;
            *animated = !wasFirst;
            *first = false;
            row->Lay();
            bool deferInitial = wasFirst && row->scrolls && (!hook->scroll || !hook->scroll->wantsInitialPosition) && row->built.empty() && !row->keys.empty();
            if (row->trimmedWhileHidden) {
                // Hidden and trimmed: keep keys/widths fresh and refill on restore.
            } else if (deferInitial) {
                row->InvalidateMeasure();
            } else {
                row->Update();
            }
            *animated = false;
            return 0;
        });
    });
    Reactive::OnImmediateCleanup([impl, sighted, loadedToken, hook, surfaces, listSurfaceToken] {
        impl->disposed = true;
        impl->make = nullptr;
        impl->drop = nullptr;
        if (surfaces && listSurfaceToken != 0) surfaces->UnregisterList(listSurfaceToken);
        impl->EffectiveViewportChanged(sighted);
        impl->Loaded(loadedToken);
        if (hook->scroll) hook->scroll->reveal.erase(hook->revealToken);
        if (auto viewer = hook->viewer.get()) {
            if (hook->viewed.value) {
                viewer.ViewChanged(hook->viewed);
                hook->viewed = {};
            }
            if (hook->sized.value) {
                viewer.SizeChanged(hook->sized);
                hook->sized = {};
            }
        }
        for (auto& [key, item] : impl->built) {
            item->alive.Mutate() = false;
            if (item->owner) item->owner->Silence();
        }
    });
    Reactive::OnCleanup([impl] {
        impl->Children().Clear();
        for (auto& [key, item] : impl->built) {
            item->alive.Mutate() = false;
            if (item->owner) item->owner->Silence();
            DeferredDispose::Enqueue(std::move(item->owner), std::move(item->host));
        }
        impl->built.clear();
    });
    Place(p, panel);
}

/// In-flight wheel target stored on an enclosing vertical `ScrollViewer` so
/// consecutive wheel notches across sibling horizontal views accumulate smoothly.
struct WheelTarget : winrt::implements<WheelTarget, IInspectable> {
    double target = 0;
    double lastOffset = 0;
    uint64_t at = 0;
    bool cross = false;
};

/// A mouse wheel turned over a view that only scrolls across scrolls the
/// page around it, as it does on the other targets; with `crossWheel`, a
/// vertical mouse wheel also scrolls the horizontal view itself. With Shift
/// held, and on a wheel that tilts, native horizontal handling applies.
inline void PassWheel(controls::ScrollViewer const& scroller, bool crossWheel = false) {
    auto wheel = xaml::Input::PointerEventHandler([weak = winrt::make_weak(scroller), crossWheel](IInspectable const&, xaml::Input::PointerRoutedEventArgs const& args) {
        auto viewer = weak.get();
        if (!viewer || args.Handled()) return;
        using winrt::Windows::System::VirtualKeyModifiers;
        auto modifiers = args.KeyModifiers();
        // A touchpad pinch arrives as a wheel with Control, which the key
        // state shows even where the event's modifiers do not.
        bool shift = (modifiers & VirtualKeyModifiers::Shift) == VirtualKeyModifiers::Shift || GetKeyState(VK_SHIFT) < 0;
        bool control = (modifiers & VirtualKeyModifiers::Control) == VirtualKeyModifiers::Control || GetKeyState(VK_CONTROL) < 0;
        if (shift || control) return;
        auto properties = args.GetCurrentPoint(viewer).Properties();
        if (properties.IsHorizontalMouseWheel()) return;
        int32_t delta = properties.MouseWheelDelta();
        if (delta == 0) return;
        if (crossWheel && viewer.ScrollableWidth() > 0) {
            args.Handled(true);
            auto targetKey = winrt::box_value(L"bern.wheelTarget");
            auto resources = viewer.Resources();
            winrt::com_ptr<WheelTarget> turning;
            if (resources.HasKey(targetKey)) {
                turning = winrt::get_self<WheelTarget>(resources.Lookup(targetKey))->get_strong();
            } else {
                turning = winrt::make_self<WheelTarget>();
                resources.Insert(targetKey, turning.as<IInspectable>());
            }
            UINT lines = 3;
            SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, &lines, 0);
            double notch = lines == WHEEL_PAGESCROLL ? viewer.ViewportWidth() : lines * 32.0;
            uint64_t now = GetTickCount64();
            double offset = viewer.HorizontalOffset();
            double lo = (std::min)(turning->lastOffset, turning->target) - 2.0;
            double hi = (std::max)(turning->lastOffset, turning->target) + 2.0;
            bool continuing = now - turning->at < 300 && offset >= lo && offset <= hi;
            double from = continuing ? turning->target : offset;
            turning->lastOffset = offset;
            turning->target = (std::clamp)(from - notch * delta / WHEEL_DELTA, 0.0, viewer.ScrollableWidth());
            turning->at = now;
            turning->cross = true;
            viewer.ChangeView(turning->target, nullptr, nullptr, std::abs(delta) < WHEEL_DELTA || Reduced());
            return;
        }
        controls::ScrollViewer page{nullptr};
        auto wheelKey = winrt::box_value(L"bern.wheel");
        for (xaml::DependencyObject at = viewer; at; at = media::VisualTreeHelper::GetParent(at)) {
            if (auto fw = at.try_as<xaml::FrameworkElement>()) {
                auto resources = fw.Resources();
                if (resources.HasKey(wheelKey)) {
                    if (auto hook = winrt::get_self<WheelHook>(resources.Lookup(wheelKey)); hook && hook->turn && hook->turn(delta)) {
                        args.Handled(true);
                        return;
                    }
                }
            }
            if (at != viewer) {
                if (auto outer = at.try_as<controls::ScrollViewer>(); outer && outer.VerticalScrollMode() != controls::ScrollMode::Disabled && outer.ScrollableHeight() > 0) {
                    double off = outer.VerticalOffset();
                    bool canScroll = delta > 0 ? off > 0.5 : off < outer.ScrollableHeight() - 0.5;
                    if (canScroll) {
                        page = outer;
                        break;
                    }
                }
            }
        }
        if (!page) return;
        args.Handled(true);
        auto targetKey = winrt::box_value(L"bern.wheelTarget");
        auto resources = page.Resources();
        winrt::com_ptr<WheelTarget> turning;
        if (resources.HasKey(targetKey)) {
            turning = winrt::get_self<WheelTarget>(resources.Lookup(targetKey))->get_strong();
        } else {
            turning = winrt::make_self<WheelTarget>();
            resources.Insert(targetKey, turning.as<IInspectable>());
        }
        UINT lines = 3;
        SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, &lines, 0);
        double notch = lines == WHEEL_PAGESCROLL ? page.ViewportHeight() : lines * 32.0;
        // Notches that follow one another add up, though the view is still
        // on its way to where the last one sent it; drop the cached target if
        // the view was moved elsewhere in the meantime.
        uint64_t now = GetTickCount64();
        double offset = page.VerticalOffset();
        double lo = (std::min)(turning->lastOffset, turning->target) - 2.0;
        double hi = (std::max)(turning->lastOffset, turning->target) + 2.0;
        bool continuing = now - turning->at < 300 && offset >= lo && offset <= hi;
        double from = continuing ? turning->target : offset;
        turning->lastOffset = offset;
        turning->target = (std::clamp)(from - notch * delta / WHEEL_DELTA, 0.0, page.ScrollableHeight());
        turning->at = now;
        page.ChangeView(nullptr, turning->target, nullptr, std::abs(delta) < WHEEL_DELTA || Reduced());
    });
    // Inside the view, so that it comes before the view's own handling.
    auto watched = std::make_shared<bool>(false);
    scroller.Loaded([wheel, watched](IInspectable const& sender, auto&&) {
        auto viewer = sender.as<controls::ScrollViewer>();
        if (*watched || media::VisualTreeHelper::GetChildrenCount(viewer) == 0) return;
        if (auto inside = media::VisualTreeHelper::GetChild(viewer, 0).try_as<xaml::UIElement>()) {
            *watched = true;
            inside.AddHandler(xaml::UIElement::PointerWheelChangedEvent(), winrt::box_value(wheel), false);
        }
    });
}

/// A scrolling container. With `snap`, scrolling comes to rest with an item
/// at the start or center; `position` follows the item at rest, and where
/// nothing snaps also while it scrolls, and scrolls to the item it is set
/// to, with a nudge on arrival for `arrival: nudge`.
/// Items are the rows of the lists inside, each known by its key.
inline void ScrollView(Parent const& p, Ctx const& ctx, ScrollProps props, Build const& children) {
    bool horizontal = props.axis && std::string_view(props.axis) == "horizontal";
    auto panel = MakeFlex(horizontal, 8);
    if (props.reflow) SetReflow(panel, props.reflow);
    controls::ScrollViewer scroller;
    scroller.Content(panel);
    // `Hidden` still scrolls, without a scroll bar.
    auto scrolling = props.hideIndicators ? controls::ScrollBarVisibility::Hidden : controls::ScrollBarVisibility::Auto;
    scroller.HorizontalScrollBarVisibility(horizontal ? scrolling : controls::ScrollBarVisibility::Disabled);
    scroller.VerticalScrollBarVisibility(horizontal ? controls::ScrollBarVisibility::Disabled : scrolling);
    scroller.HorizontalScrollMode(horizontal ? controls::ScrollMode::Enabled : controls::ScrollMode::Disabled);
    scroller.VerticalScrollMode(horizontal ? controls::ScrollMode::Disabled : controls::ScrollMode::Enabled);
    SetRole(scroller, horizontal ? L"bern-fill-width" : L"bern-fill");
    if (horizontal) PassWheel(scroller, props.crossWheel);
    if (props.mouseIndicators) {
        // `Auto` shows the bar as a mouse moves over the view; touch and
        // pen hide it before panning would show their thin indicator.
        using PointerHandler = xaml::Input::PointerEventHandler;
        auto follow = PointerHandler([horizontal](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const& args) {
            auto viewer = sender.as<controls::ScrollViewer>();
            auto shown = args.Pointer().PointerDeviceType() == PointerKind::Mouse ? controls::ScrollBarVisibility::Auto : controls::ScrollBarVisibility::Hidden;
            if ((horizontal ? viewer.HorizontalScrollBarVisibility() : viewer.VerticalScrollBarVisibility()) == shown) return;
            if (horizontal) viewer.HorizontalScrollBarVisibility(shown);
            else viewer.VerticalScrollBarVisibility(shown);
        });
        scroller.AddHandler(xaml::UIElement::PointerEnteredEvent(), winrt::box_value(follow), true);
        scroller.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(follow), true);
    }
    auto scroll = std::make_shared<ScrollInfo>();
    scroll->viewer = winrt::make_weak(scroller);
    scroll->horizontal = horizontal;
    scroll->tracksItems = props.snap || props.position.has_value() || props.page.has_value() || static_cast<bool>(props.scrollTo);
    scroll->wantsInitialPosition = props.openAt.has_value() || props.openCenter.Given();
    auto inner = ctx;
    inner.scroll = scroll;
    children(Parent::Of(panel), inner);
    p.Add(scroller);
    if (props.clip) {
        media::RectangleGeometry clipGeom;
        auto clipActive = std::make_shared<bool>(false);
        auto lastW = std::make_shared<float>(-1.0f);
        auto lastH = std::make_shared<float>(-1.0f);
        auto weakClip = winrt::make_weak(scroller);
        auto syncClip = [weakClip, clipGeom, clipActive, lastW, lastH]() {
            auto viewer = weakClip.get();
            if (!viewer) return;
            if (!*clipActive) {
                if (viewer.Clip()) viewer.Clip(nullptr);
                return;
            }
            float w = static_cast<float>(viewer.ActualWidth());
            float h = static_cast<float>(viewer.ActualHeight());
            if (!(w > 0.0f && h > 0.0f)) return;
            if (std::abs(w - *lastW) <= 0.5f && std::abs(h - *lastH) <= 0.5f && viewer.Clip()) return;
            *lastW = w;
            *lastH = h;
            clipGeom.Rect({0.0f, 0.0f, w, h});
            if (!viewer.Clip()) viewer.Clip(clipGeom);
        };
        scroller.SizeChanged([syncClip](auto const&, auto const&) { syncClip(); });
        Reactive::Run([ctx, readClip = props.clip, clipActive, syncClip] {
            *clipActive = R::Truthy(readClip(ctx));
            syncClip();
        });
    }
    bool hasInitialSavedRestore = false;
    std::function<void()> cancelRestorePending;
    if (props.restoreKey) {
        static BoundedScrollOffsets fallbackScrollOffsets;
        auto win = ctx.win;
        std::weak_ptr<bool> winAlive = win ? std::weak_ptr<bool>(win->life) : std::weak_ptr<bool>();
        auto loadSaved = [win, winAlive](std::string const& key) -> std::optional<double> {
            BoundedScrollOffsets* store = nullptr;
            if (win) {
                if (winAlive.expired()) return std::nullopt;
                store = &win->scrollOffsets;
            } else {
                store = &fallbackScrollOffsets;
            }
            return store->Find(key);
        };
        auto saveOffset = [win, winAlive](std::string const& key, double offset) {
            if (key.empty() || !std::isfinite(offset)) return;
            BoundedScrollOffsets* store = nullptr;
            if (win) {
                if (winAlive.expired()) return;
                store = &win->scrollOffsets;
            } else {
                store = &fallbackScrollOffsets;
            }
            store->Save(key, offset);
        };
        std::string initialKey = R::KeyText(Reactive::Untrack([&] { return props.restoreKey(ctx); }));
        if (!initialKey.empty() && loadSaved(initialKey).has_value()) {
            hasInitialSavedRestore = true;
        }
        struct RestoreState {
            std::string activeKey;
            bool initialized = false;
            std::optional<double> pendingTarget;
            std::optional<double> lastApplied;
            bool applying = false;
            bool userInteracted = false;
            bool live = true;
            winrt::event_token layoutToken{};
            winrt::event_token viewToken{};
        };
        auto restore = std::make_shared<RestoreState>();
        cancelRestorePending = [restore] {
            restore->pendingTarget.reset();
            restore->lastApplied.reset();
        };
        auto weak = winrt::make_weak(scroller);
        auto currentOffset = [horizontal](controls::ScrollViewer const& viewer) -> double {
            return (std::max)(0.0, horizontal ? viewer.HorizontalOffset() : viewer.VerticalOffset());
        };
        auto applyPending = [restore, scroll, horizontal](controls::ScrollViewer const& viewer) {
            if (!restore->live || !restore->pendingTarget || restore->userInteracted) return;
            double port = horizontal ? viewer.ViewportWidth() : viewer.ViewportHeight();
            if (port <= 0.0) return;
            double target = *restore->pendingTarget;
            if (target <= 0.0) {
                restore->applying = true;
                scroll->byCode = true;
                if (horizontal) viewer.ChangeView(0.0, nullptr, nullptr, true);
                else viewer.ChangeView(nullptr, 0.0, nullptr, true);
                restore->applying = false;
                restore->pendingTarget.reset();
                restore->lastApplied.reset();
                return;
            }
            double room = (std::max)(0.0, horizontal ? viewer.ScrollableWidth() : viewer.ScrollableHeight());
            if (room <= 0.0) return;
            double clamped = (std::min)(target, room);
            restore->applying = true;
            restore->lastApplied = clamped;
            scroll->byCode = true;
            if (horizontal) viewer.ChangeView(clamped, nullptr, nullptr, true);
            else viewer.ChangeView(nullptr, clamped, nullptr, true);
            restore->applying = false;
            if (room >= target - 0.5) {
                restore->pendingTarget.reset();
                restore->lastApplied.reset();
            }
        };
        restore->layoutToken = scroller.LayoutUpdated([weak, restore, applyPending](auto&&, auto&&) {
            if (!restore->live || !restore->pendingTarget) return;
            if (auto viewer = weak.get()) applyPending(viewer);
        });
        restore->viewToken = scroller.ViewChanged([weak, restore, scroll, currentOffset, saveOffset](auto&&, controls::ScrollViewerViewChangedEventArgs const& args) {
            if (!restore->live || restore->applying || restore->activeKey.empty()) return;
            auto viewer = weak.get();
            if (!viewer) return;
            double now = currentOffset(viewer);
            if (restore->pendingTarget) {
                bool userMoved = scroll->dragging || (args.IsIntermediate() && !scroll->byCode);
                if (!userMoved && restore->lastApplied && std::abs(now - *restore->lastApplied) > 2.0 && (now > 1.0 || *restore->lastApplied > 2.0)) {
                    userMoved = true;
                }
                if (userMoved) {
                    restore->userInteracted = true;
                    restore->pendingTarget.reset();
                    restore->lastApplied.reset();
                    saveOffset(restore->activeKey, now);
                }
                return;
            }
            saveOffset(restore->activeKey, now);
        });
        auto wheelCancel = xaml::Input::PointerEventHandler([restore](IInspectable const&, xaml::Input::PointerRoutedEventArgs const&) {
            if (!restore->live || !restore->pendingTarget) return;
            restore->userInteracted = true;
            restore->pendingTarget.reset();
            restore->lastApplied.reset();
        });
        scroller.AddHandler(xaml::UIElement::PointerWheelChangedEvent(), winrt::box_value(wheelCancel), true);
        auto getKey = props.restoreKey;
        Reactive::Run([ctx, getKey, restore, weak, currentOffset, loadSaved, saveOffset, applyPending] {
            std::string nextKey = R::KeyText(getKey(ctx));
            Reactive::Untrack([&] {
                if (!restore->live) return 0;
                if (restore->initialized && nextKey == restore->activeKey) return 0;
                if (restore->initialized && !restore->activeKey.empty() && !restore->pendingTarget) {
                    if (auto viewer = weak.get()) saveOffset(restore->activeKey, currentOffset(viewer));
                }
                bool hadKey = restore->initialized && !restore->activeKey.empty();
                restore->initialized = true;
                restore->activeKey = nextKey;
                restore->userInteracted = false;
                restore->lastApplied.reset();
                if (!nextKey.empty()) {
                    if (auto saved = loadSaved(nextKey)) {
                        restore->pendingTarget = (std::max)(0.0, *saved);
                    } else if (hadKey) {
                        restore->pendingTarget = 0.0;
                    } else {
                        restore->pendingTarget.reset();
                    }
                    if (auto viewer = weak.get()) applyPending(viewer);
                } else {
                    restore->pendingTarget.reset();
                }
                return 0;
            });
        });
        Reactive::OnImmediateCleanup([weak, restore, currentOffset, saveOffset, wheelCancel] {
            if (restore->live && !restore->activeKey.empty() && !restore->pendingTarget) {
                if (auto viewer = weak.get()) saveOffset(restore->activeKey, currentOffset(viewer));
            }
            restore->live = false;
            if (auto viewer = weak.get()) {
                if (restore->layoutToken.value) {
                    viewer.LayoutUpdated(restore->layoutToken);
                    restore->layoutToken = {};
                }
                if (restore->viewToken.value) {
                    viewer.ViewChanged(restore->viewToken);
                    restore->viewToken = {};
                }
                viewer.RemoveHandler(xaml::UIElement::PointerWheelChangedEvent(), winrt::box_value(wheelCancel));
            }
        });
    }
    if (props.openAt && !hasInitialSavedRestore) {
        // Once it first knows how far it scrolls, it stands at that
        // fraction of it, then disconnects its layout listener.
        double at = (std::clamp)(*props.openAt, 0.0, 1.0);
        auto opened = std::make_shared<bool>(false);
        auto token = std::make_shared<winrt::event_token>();
        *token = scroller.LayoutUpdated([weak = winrt::make_weak(scroller), at, opened, token, horizontal](auto&&, auto&&) {
            auto viewer = weak.get();
            if (!viewer || *opened) return;
            double room = horizontal ? viewer.ScrollableWidth() : viewer.ScrollableHeight();
            if (room <= 0) return;
            *opened = true;
            if (token->value) {
                viewer.LayoutUpdated(*token);
                *token = {};
            }
            if (horizontal) viewer.ChangeView(at * room, nullptr, nullptr, true);
            else viewer.ChangeView(nullptr, at * room, nullptr, true);
        });
        Reactive::OnImmediateCleanup([weak = winrt::make_weak(scroller), opened, token] {
            *opened = true;
            if (token->value) {
                if (auto viewer = weak.get()) viewer.LayoutUpdated(*token);
                *token = {};
            }
        });
    }
    if (props.openCenter.Given() && !hasInitialSavedRestore) {
        // Read once, untracked: the view opens there and then scrolls freely.
        double at = (std::clamp)(Reactive::Untrack([&] { return props.openCenter.Now(ctx); }), 0.0, 1.0);
        auto opened = std::make_shared<bool>(false);
        auto token = std::make_shared<winrt::event_token>();
        *token = scroller.LayoutUpdated([weak = winrt::make_weak(scroller), at, opened, token, horizontal](auto&&, auto&&) {
            auto viewer = weak.get();
            if (!viewer || *opened) return;
            double room = horizontal ? viewer.ScrollableWidth() : viewer.ScrollableHeight();
            if (room <= 0) return;
            *opened = true;
            if (token->value) {
                viewer.LayoutUpdated(*token);
                *token = {};
            }
            double port = horizontal ? viewer.ViewportWidth() : viewer.ViewportHeight();
            double middle = (std::clamp)(at * (room + port) - port / 2, 0.0, room);
            if (horizontal) viewer.ChangeView(middle, nullptr, nullptr, true);
            else viewer.ChangeView(nullptr, middle, nullptr, true);
        });
        Reactive::OnImmediateCleanup([weak = winrt::make_weak(scroller), opened, token] {
            *opened = true;
            if (token->value) {
                if (auto viewer = weak.get()) viewer.LayoutUpdated(*token);
                *token = {};
            }
        });
    }
    // Scrolled by hand: the view moves, and not because it was asked to.
    std::function<void(bool)> setBrowsing;
    if (props.browsing) {
        auto field = *props.browsing;
        auto browseSeq = std::make_shared<uint64_t>(0);
        struct BrowsingState {
            uint64_t wheelSeq = 0;
            bool desired = false;
            bool intermediate = false;
            bool wheelActive = false;
            bool live = true;
            winrt::event_token viewToken{};
        };
        auto state = std::make_shared<BrowsingState>();
        state->desired = R::Truthy(Reactive::Untrack([&] { return ctx.Peek(field); }));
        std::weak_ptr<bool> alive = ctx.win ? std::weak_ptr<bool>(ctx.win->life) : std::weak_ptr<bool>();
        setBrowsing = [scroll, ctx, field, browseSeq, state, alive](bool byHand) {
            if (!state->live || state->desired == byHand) return;
            state->desired = byHand;
            uint64_t seq = ++*browseSeq;
            // `ViewChanged` may arrive during measure/arrange, when content
            // bound to `browsing` cannot modify child collections.
            Host::Post([scroll, ctx, field, byHand, browseSeq, state, seq, alive] {
                if (alive.expired() || *browseSeq != seq) return;
                if (!state->live) return;
                auto viewer = scroll->viewer.get();
                if (!viewer || !viewer.IsLoaded()) return;
                if (R::Truthy(ctx.Peek(field)) != byHand) ctx.Write(field, Value::Bool(byHand));
            });
        };
        state->viewToken = scroller.ViewChanged([scroll, state, setBrowsing](auto&&, controls::ScrollViewerViewChangedEventArgs const& args) {
            if (!state->live) return;
            state->intermediate = args.IsIntermediate() && !scroll->byCode;
            if (!args.IsIntermediate() && !scroll->dragging) scroll->byCode = false;
            bool byHand = scroll->dragging || state->intermediate || state->wheelActive;
            setBrowsing(byHand);
        });
        auto wheelBrowse = xaml::Input::PointerEventHandler([scroll, state, setBrowsing, alive](IInspectable const&, xaml::Input::PointerRoutedEventArgs const&) {
            if (!state->live) return;
            state->wheelActive = true;
            uint64_t wseq = ++state->wheelSeq;
            setBrowsing(true);
            Host::After(std::chrono::milliseconds(180), [scroll, state, setBrowsing, wseq, alive] {
                if (!state->live || alive.expired() || state->wheelSeq != wseq) return;
                state->wheelActive = false;
                if (!scroll->dragging && !state->intermediate) {
                    setBrowsing(false);
                }
            });
        });
        scroller.AddHandler(xaml::UIElement::PointerWheelChangedEvent(), winrt::box_value(wheelBrowse), true);
        Reactive::OnImmediateCleanup([weak = winrt::make_weak(scroller), state, wheelBrowse] {
            state->live = false;
            if (auto viewer = weak.get()) {
                if (state->viewToken.value) {
                    viewer.ViewChanged(state->viewToken);
                    state->viewToken = {};
                }
                viewer.RemoveHandler(xaml::UIElement::PointerWheelChangedEvent(), winrt::box_value(wheelBrowse));
            }
        });
    }
    struct ScrollPageState {
        std::optional<int64_t> lastPage;
        std::optional<double> pendingOffset;
        double fromOffset = 0.0;
        uint64_t pendingAt = 0;
    };
    auto pageState = std::make_shared<ScrollPageState>();
    std::function<void(std::string const&)> writePosition;
    std::function<void()> cancelPositionTravel;
    std::function<bool(double)> snapSettle;
    if (props.snap || props.position) {
        // Items come to rest at the center only with `snap: center`; a position
        // alone is kept at the start, or at its `anchor`, as on the other
        // targets.
        bool center = props.snap && std::string_view(props.snap) == "center";
        double fraction = center ? 0.5 : props.anchor.value_or(0);
        bool startSnap = props.snap && std::string_view(props.snap) == "start";
        auto padding = [scroll, weakPanel = winrt::make_weak(panel), center, startSnap, horizontal] {
            if (!center && !startSnap) return;
            auto panel = weakPanel.get();
            auto viewer = scroll->viewer.get();
            if (!panel || !viewer) return;
            double largest = 0;
            double lastOffset = -INFINITY;
            double lastSize = 0;
            for (auto const& [key, item] : ItemsOf(*scroll)) {
                auto framework = item.as<xaml::FrameworkElement>();
                double size = horizontal ? framework.ActualWidth() : framework.ActualHeight();
                largest = (std::max)(largest, size);
                auto offset = OffsetOf(*scroll, item, 0);
                if (offset && *offset > lastOffset) { lastOffset = *offset; lastSize = size; }
            }
            double port = horizontal ? viewer.ViewportWidth() : viewer.ViewportHeight();
            double room = center ? (std::max)(0.0, (port - largest) / 2) : 0;
            double tail = startSnap && lastSize > 0 ? (std::max)(0.0, port - lastSize) : room;
            auto flex = panel.as<xaml::FrameworkElement>();
            auto margin = horizontal ? xaml::Thickness{room, 0, tail, 0} : xaml::Thickness{0, room, 0, tail};
            auto now = flex.Margin();
            if (std::abs(now.Left - margin.Left) > 0.5 || std::abs(now.Top - margin.Top) > 0.5 ||
                std::abs(now.Right - margin.Right) > 0.5 || std::abs(now.Bottom - margin.Bottom) > 0.5) flex.Margin(margin);
        };
        scroller.SizeChanged([padding](auto&&, auto&&) { padding(); });
        panel.as<xaml::FrameworkElement>().SizeChanged([padding](auto&&, auto&&) { padding(); });
        auto nearest = [scroll, fraction]() -> std::optional<std::pair<std::string, xaml::UIElement>> {
            auto viewer = scroll->viewer.get();
            if (!viewer) return std::nullopt;
            double now = scroll->horizontal ? viewer.HorizontalOffset() : viewer.VerticalOffset();
            std::optional<std::pair<std::string, xaml::UIElement>> best;
            double distance = INFINITY;
            for (auto const& item : ItemsOf(*scroll)) {
                auto offset = OffsetOf(*scroll, item.second, fraction);
                if (!offset) continue;
                double gap = std::abs(*offset - now);
                if (gap < distance) {
                    distance = gap;
                    best = item;
                }
            }
            return best;
        };
        auto scrollTo = [scroll, fraction](xaml::UIElement const& item, bool smooth) {
            auto viewer = scroll->viewer.get();
            if (!viewer) return;
            auto offset = OffsetOf(*scroll, item, fraction);
            if (!offset) return;
            scroll->byCode = true;
            if (scroll->horizontal) viewer.ChangeView(*offset, nullptr, nullptr, !smooth || Reduced());
            else viewer.ChangeView(nullptr, *offset, nullptr, !smooth || Reduced());
        };
        // Scrolling comes to rest on the nearest item only with `snap`; without
        // `snap`, the view rests where the person leaves it and `position` follows
        // the item nearest the anchor while scrolling as well.
        auto travelling = std::make_shared<winrt::weak_ref<xaml::UIElement>>();
        auto placed = std::make_shared<bool>(false);
        auto writeSeq = std::make_shared<uint64_t>(0);
        auto position = props.position;
        bool nudges = props.arrival && std::string_view(props.arrival) == "nudge";
        auto nudgeMotion = props.nudgeMotion;
        // Writes the item the view stands at, once the layout that moved the view
        // is over: while it is arranged, content that follows the position cannot
        // come or go. A later write, a change of the field or a scroll the field
        // asked for drops one still waiting; where nothing snaps the position also
        // follows the scrolling. `telling` keeps what the view says from scrolling
        // it.
        auto telling = std::make_shared<bool>(false);
        auto tell = [scroll, nearest, position, ctx, travelling, writeSeq, telling] {
            if (!position) return;
            uint64_t seq = ++*writeSeq;
            std::weak_ptr<bool> alive = ctx.win ? std::weak_ptr<bool>(ctx.win->life) : std::weak_ptr<bool>();
            Host::Post([scroll, nearest, position, ctx, travelling, writeSeq, seq, telling, alive] {
                if (alive.expired() || *writeSeq != seq || travelling->get()) return;
                auto viewer = scroll->viewer.get();
                if (!viewer || !viewer.IsLoaded()) return;
                auto item = nearest();
                if (!item || R::KeyText(ctx.Peek(*position)) == item->first) return;
                auto const& type = app->catalog.sessions[position->session].fields[position->field].second;
                Value key = type.kind == BType::Kind::Int ? Value::Int(std::strtoll(item->first.c_str(), nullptr, 10)) : Value::Text(item->first);
                struct Reset {
                    std::shared_ptr<bool> flag;
                    ~Reset() { *flag = false; }
                };
                *telling = true;
                Reset reset{telling};
                ctx.Write(*position, key);
            });
        };
        if (position) {
            writePosition = [scroll, position, ctx, travelling, writeSeq, telling](std::string const& keyText) {
                if (keyText.empty()) return;
                *travelling = nullptr;
                uint64_t seq = ++*writeSeq;
                std::weak_ptr<bool> alive = ctx.win ? std::weak_ptr<bool>(ctx.win->life) : std::weak_ptr<bool>();
                Host::Post([scroll, position, ctx, writeSeq, seq, telling, alive, keyText] {
                    if (alive.expired() || *writeSeq != seq) return;
                    auto viewer = scroll->viewer.get();
                    if (!viewer || !viewer.IsLoaded()) return;
                    if (R::KeyText(ctx.Peek(*position)) == keyText) return;
                    auto const& type = app->catalog.sessions[position->session].fields[position->field].second;
                    Value key = type.kind == BType::Kind::Int ? Value::Int(std::strtoll(keyText.c_str(), nullptr, 10)) : Value::Text(keyText);
                    struct Reset {
                        std::shared_ptr<bool> flag;
                        ~Reset() { *flag = false; }
                    };
                    *telling = true;
                    Reset reset{telling};
                    ctx.Write(*position, key);
                });
            };
        }
        cancelPositionTravel = [travelling] { *travelling = nullptr; };
        if (props.snap) {
            snapSettle = [scroll, fraction, nearest, scrollTo](double velocity) -> bool {
                auto viewer = scroll->viewer.get();
                if (!viewer) return false;
                double now = scroll->horizontal ? viewer.HorizontalOffset() : viewer.VerticalOffset();
                std::optional<std::pair<std::string, xaml::UIElement>> target = nearest();
                if (std::abs(velocity) > 150.0) {
                    std::vector<std::pair<double, xaml::UIElement>> ordered;
                    for (auto const& item : ItemsOf(*scroll)) {
                        if (auto off = OffsetOf(*scroll, item.second, fraction)) ordered.emplace_back(*off, item.second);
                    }
                    std::sort(ordered.begin(), ordered.end(), [](auto const& a, auto const& b) { return a.first < b.first; });
                    if (velocity > 0.0) {
                        for (auto const& entry : ordered) {
                            if (entry.first > now + 1.0) { target = std::make_pair(std::string{}, entry.second); break; }
                        }
                    } else {
                        for (auto it = ordered.rbegin(); it != ordered.rend(); ++it) {
                            if (it->first < now - 1.0) { target = std::make_pair(std::string{}, it->second); break; }
                        }
                    }
                }
                if (!target) return false;
                auto offset = OffsetOf(*scroll, target->second, fraction);
                if (!offset || std::abs(*offset - now) <= 1.0) return false;
                scrollTo(target->second, true);
                return !Reduced();
            };
        }
        scroller.ViewChanged([scroll, nearest, scrollTo, travelling, placed, tell, position, ctx, nudges, nudgeMotion, fraction, pageState, snaps = props.snap != nullptr, crossWheel = props.crossWheel && horizontal](auto&&, controls::ScrollViewerViewChangedEventArgs const& args) {
            if (!*placed) return;
            if (scroll->dragging) {
                if (!snaps && !travelling->get()) tell();
                return;
            }
            if (args.IsIntermediate()) {
                if (pageState->pendingOffset) return;
                if (!snaps && !travelling->get()) tell();
                return;
            }
            auto viewer = scroll->viewer.get();
            if (!viewer) return;
            bool fromCrossWheel = false;
            if (crossWheel) {
                auto targetKey = winrt::box_value(L"bern.wheelTarget");
                auto resources = viewer.Resources();
                if (resources.HasKey(targetKey)) {
                    if (auto turning = winrt::get_self<WheelTarget>(resources.Lookup(targetKey)); turning && turning->cross) {
                        turning->cross = false;
                        fromCrossWheel = true;
                    }
                }
            }
            double now = scroll->horizontal ? viewer.HorizontalOffset() : viewer.VerticalOffset();
            if (pageState->pendingOffset) {
                if (std::abs(now - *pageState->pendingOffset) <= 2.0) {
                    pageState->pendingOffset.reset();
                    return;
                }
                if (GetTickCount64() - pageState->pendingAt >= 150) {
                    pageState->pendingOffset.reset();
                } else {
                    return;
                }
            }
            auto item = nearest();
            if (!item) return;
            if (fromCrossWheel) {
                *travelling = nullptr;
            }
            if (auto arrived = travelling->get()) {
                // A scroll the field asked for: until it reaches its item, the
                // view goes on to it (a row built only now has the view stand
                // near it first) rather than resting on another.
                auto at = OffsetOf(*scroll, arrived, fraction);
                if (at && std::abs(*at - now) > 1) return;
                *travelling = nullptr;
                if (nudges && arrived == item->second) NudgeOnce(arrived, nudgeMotion);
                return;
            }
            auto offset = OffsetOf(*scroll, item->second, fraction);
            if (snaps && !fromCrossWheel && offset && std::abs(*offset - now) > 1) {
                scrollTo(item->second, true);
                return;
            }
            if (position && R::KeyText(ctx.Peek(*position)) != item->first) tell();
        });
        if (!position) {
            *placed = true;
        } else {
            // Setting the field scrolls to its item.
            Reactive::Run([scroll, position, ctx, placed, travelling, writeSeq, scrollTo, nearest, telling] {
                auto key = R::KeyText(ctx.Read(*position));
                Reactive::Untrack([&] {
                    if (*telling) return 0;
                    ++*writeSeq;
                    if (!*placed) return 0;
                    for (auto const& [itemKey, item] : ItemsOf(*scroll)) {
                        if (itemKey != key) continue;
                        auto at = nearest();
                        if (at && at->first == key) return 0;
                        *travelling = winrt::make_weak(item);
                        scrollTo(item, true);
                        return 0;
                    }
                    // A row of a grid not built yet: built near the view, then
                    // scrolled to once it is laid out.
                    if (auto item = RevealItem(*scroll, key)) {
                        *travelling = winrt::make_weak(item);
                        Host::After(std::chrono::milliseconds(40), [scrollTo, weak = winrt::make_weak(item)] {
                            if (auto item = weak.get()) scrollTo(item, true);
                        });
                    }
                    return 0;
                });
            });
            // The first display starts at the field's item, without a nudge.
            auto token = std::make_shared<winrt::event_token>();
            *token = scroller.LayoutUpdated([weak = winrt::make_weak(scroller), token, scroll, position, ctx, placed, scrollTo, padding](auto&&, auto&&) {
                auto viewer = weak.get();
                if (!viewer || viewer.ViewportWidth() <= 0 || ItemsOf(*scroll).empty()) return;
                viewer.LayoutUpdated(*token);
                padding();
                Host::Post([scroll, position, ctx, placed, scrollTo] {
                    auto key = R::KeyText(ctx.Peek(*position));
                    bool found = false;
                    for (auto const& [itemKey, item] : ItemsOf(*scroll))
                        if (itemKey == key) {
                            scrollTo(item, false);
                            found = true;
                        }
                    if (!found) {
                        if (auto item = RevealItem(*scroll, key)) {
                            Host::After(std::chrono::milliseconds(40), [scrollTo, weak = winrt::make_weak(item)] {
                                if (auto item = weak.get()) scrollTo(item, false);
                            });
                        }
                    }
                    Host::After(std::chrono::milliseconds(140), [placed] { *placed = true; });
                });
            });
        }
    }
    if (props.page) {
        auto pageField = *props.page;
        if (!props.snap && !props.position) {
            scroller.ViewChanged([scroll, pageState](auto&&, controls::ScrollViewerViewChangedEventArgs const& args) {
                if (args.IsIntermediate() || !pageState->pendingOffset) return;
                auto viewer = scroll->viewer.get();
                if (!viewer) { pageState->pendingOffset.reset(); return; }
                double now = scroll->horizontal ? viewer.HorizontalOffset() : viewer.VerticalOffset();
                if (std::abs(now - *pageState->pendingOffset) <= 2.0 || GetTickCount64() - pageState->pendingAt >= 150) {
                    pageState->pendingOffset.reset();
                }
            });
        }
        auto readPage = [](Value const& value) -> int64_t {
            return value.kind == Value::Kind::Int ? value.i : static_cast<int64_t>(std::llround(R::AsDouble(value)));
        };
        Reactive::Run([scroll, ctx, pageField, pageState, horizontal, readPage, writePosition, cancelPositionTravel] {
            int64_t next = readPage(ctx.Read(pageField));
            Reactive::Untrack([&] {
                if (!pageState->lastPage) {
                    pageState->lastPage = next;
                    return 0;
                }
                int64_t delta = next - *pageState->lastPage;
                pageState->lastPage = next;
                if (delta == 0) return 0;
                auto viewer = scroll->viewer.get();
                if (!viewer || !viewer.IsLoaded()) return 0;
                double viewport = horizontal ? viewer.ViewportWidth() : viewer.ViewportHeight();
                double maxOffset = (std::max)(0.0, horizontal ? viewer.ScrollableWidth() : viewer.ScrollableHeight());
                if (viewport <= 0.0 || maxOffset <= 0.0) return 0;
                double currentOffset = horizontal ? viewer.HorizontalOffset() : viewer.VerticalOffset();
                uint64_t nowMs = GetTickCount64();
                double originOffset = currentOffset;
                if (pageState->pendingOffset) {
                    double lo = (std::min)(pageState->fromOffset, *pageState->pendingOffset) - 2.0;
                    double hi = (std::max)(pageState->fromOffset, *pageState->pendingOffset) + 2.0;
                    if (nowMs - pageState->pendingAt < 1000 && currentOffset >= lo && currentOffset <= hi) {
                        originOffset = *pageState->pendingOffset;
                    } else {
                        pageState->pendingOffset.reset();
                    }
                }
                auto spans = ScrollItemSpans(*scroll);
                bool forward = delta > 0;
                int64_t steps = delta < 0 ? -delta : delta;
                double targetOffset = originOffset;
                std::string targetKey;
                for (int64_t step = 0; step < steps; ++step) {
                    auto result = ScrollPageTarget(spans, targetOffset, viewport, maxOffset, forward);
                    if (!result) break;
                    targetOffset = result->first;
                    targetKey = result->second;
                }
                if (std::abs(targetOffset - currentOffset) <= 0.5 && !pageState->pendingOffset) return 0;
                if (cancelPositionTravel) cancelPositionTravel();
                scroll->byCode = true;
                if (!Reduced() && std::abs(targetOffset - currentOffset) > 1.0) {
                    pageState->fromOffset = currentOffset;
                    pageState->pendingOffset = targetOffset;
                    pageState->pendingAt = nowMs;
                } else {
                    pageState->pendingOffset.reset();
                }
                if (horizontal) viewer.ChangeView(targetOffset, nullptr, nullptr, Reduced());
                else viewer.ChangeView(nullptr, targetOffset, nullptr, Reduced());
                if (writePosition && !targetKey.empty()) writePosition(targetKey);
                return 0;
            });
        });
    }
    if (props.scrollTo && props.scrollKey) {
        struct ScrollToState {
            bool initialized = false;
            std::string lastKey;
            uint64_t version = 0;
            bool inFlight = false;
            bool revealing = false;
            winrt::weak_ref<xaml::UIElement> pendingItem;
            std::optional<double> expectedOffset;
            bool live = true;
            winrt::event_token viewToken{};
        };
        auto st = std::make_shared<ScrollToState>();
        auto weak = winrt::make_weak(scroller);
        double fraction = (std::clamp)(props.anchor.value_or(0.5), 0.0, 1.0);
        bool nudges = props.arrival && std::string_view(props.arrival) == "nudge";
        auto nudgeMotion = props.nudgeMotion;
        auto getTarget = props.scrollTo;
        auto getKey = props.scrollKey;
        std::weak_ptr<bool> winAlive = ctx.win ? std::weak_ptr<bool>(ctx.win->life) : std::weak_ptr<bool>();
        bool hasWin = ctx.win != nullptr;
        auto isAlive = [st, winAlive, hasWin]() {
            return st->live && (!hasWin || !winAlive.expired());
        };
        auto cancelPending = [st] {
            ++st->version;
            st->inFlight = false;
            st->revealing = false;
            st->pendingItem = nullptr;
            st->expectedOffset.reset();
        };
        auto finishArrival = [st, nudges, nudgeMotion](xaml::UIElement const& item) {
            st->inFlight = false;
            st->revealing = false;
            st->pendingItem = nullptr;
            st->expectedOffset.reset();
            if (nudges) NudgeOnce(item, nudgeMotion);
        };
        auto performScroll = [scroll, weak, st, fraction, nudges, finishArrival, isAlive, cancelPositionTravel, cancelRestorePending](
            xaml::UIElement const& item, uint64_t ver) {
            if (!isAlive() || st->version != ver) return;
            auto viewer = weak.get();
            if (!viewer || !viewer.IsLoaded()) return;
            auto offset = OffsetOf(*scroll, item, fraction);
            if (!offset) {
                if (!scroll->dragging) scroll->byCode = false;
                return;
            }
            double now = scroll->horizontal ? viewer.HorizontalOffset() : viewer.VerticalOffset();
            bool smooth = !Reduced();
            if (cancelPositionTravel) cancelPositionTravel();
            if (cancelRestorePending) cancelRestorePending();
            if (std::abs(*offset - now) <= 1.0) {
                if (!scroll->dragging) scroll->byCode = false;
                if (nudges) finishArrival(item);
                return;
            }
            st->inFlight = true;
            if (nudges) {
                st->pendingItem = winrt::make_weak(item);
                st->expectedOffset = *offset;
            } else {
                st->pendingItem = nullptr;
                st->expectedOffset.reset();
            }
            scroll->byCode = true;
            bool moved = scroll->horizontal
                ? viewer.ChangeView(*offset, nullptr, nullptr, !smooth)
                : viewer.ChangeView(nullptr, *offset, nullptr, !smooth);
            if (!moved) {
                st->inFlight = false;
                if (!scroll->dragging) scroll->byCode = false;
                if (nudges) finishArrival(item);
                return;
            }
            if (!smooth) {
                Host::Post([scroll, st, ver, itemWeak = winrt::make_weak(item), finishArrival, isAlive] {
                    if (!isAlive() || st->version != ver) return;
                    if (!scroll->dragging) scroll->byCode = false;
                    if (auto target = st->pendingItem.get()) {
                        if (target == itemWeak.get()) finishArrival(target);
                    } else {
                        st->inFlight = false;
                    }
                });
            }
        };
        st->viewToken = scroller.ViewChanged([weak, st, scroll, fraction, finishArrival, cancelPending](auto&&, controls::ScrollViewerViewChangedEventArgs const& args) {
            if (!st->live) return;
            if (scroll->dragging || (args.IsIntermediate() && !scroll->byCode)) {
                if (st->inFlight || st->pendingItem.get()) cancelPending();
                return;
            }
            if (args.IsIntermediate()) return;
            if (!st->inFlight) return;
            st->inFlight = false;
            if (!scroll->dragging) scroll->byCode = false;
            auto target = st->pendingItem.get();
            if (!target) {
                st->expectedOffset.reset();
                return;
            }
            auto viewer = weak.get();
            if (!viewer) {
                st->pendingItem = nullptr;
                st->expectedOffset.reset();
                return;
            }
            double now = scroll->horizontal ? viewer.HorizontalOffset() : viewer.VerticalOffset();
            auto at = OffsetOf(*scroll, target, fraction);
            double want = at.value_or(st->expectedOffset.value_or(now));
            if (std::abs(want - now) <= 4.0) {
                finishArrival(target);
            } else {
                st->pendingItem = nullptr;
                st->expectedOffset.reset();
            }
        });
        auto wheelCancel = xaml::Input::PointerEventHandler([scroll, st, cancelPending](IInspectable const&, xaml::Input::PointerRoutedEventArgs const&) {
            if (!st->live) return;
            if ((st->inFlight || st->revealing) && !scroll->dragging) scroll->byCode = false;
            cancelPending();
        });
        auto pressCancel = xaml::Input::PointerEventHandler([weak, scroll, st, cancelPending](IInspectable const&, xaml::Input::PointerRoutedEventArgs const& args) {
            if (!st->live) return;
            if (args.Pointer().PointerDeviceType() != PointerKind::Mouse) {
                if ((st->inFlight || st->revealing) && !scroll->dragging) scroll->byCode = false;
                cancelPending();
                return;
            }
            auto viewer = weak.get();
            if (!viewer) return;
            for (auto node = args.OriginalSource().try_as<xaml::DependencyObject>();
                 node && node != viewer;
                 node = media::VisualTreeHelper::GetParent(node)) {
                if (node.try_as<controls::Primitives::ScrollBar>()) {
                    if ((st->inFlight || st->revealing) && !scroll->dragging) scroll->byCode = false;
                    cancelPending();
                    return;
                }
            }
        });
        scroller.AddHandler(xaml::UIElement::PointerWheelChangedEvent(), winrt::box_value(wheelCancel), true);
        scroller.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(pressCancel), true);
        Reactive::Run([ctx, getKey, getTarget, scroll, weak, st, performScroll, cancelPending, cancelRestorePending, isAlive] {
            std::string nextKey = R::KeyText(getKey(ctx));
            Reactive::Untrack([&] {
                if (!isAlive()) return 0;
                if (!st->initialized) {
                    st->initialized = true;
                    st->lastKey = nextKey;
                    return 0;
                }
                if (nextKey == st->lastKey) return 0;
                st->lastKey = nextKey;
                std::string targetKey = R::KeyText(getTarget(ctx));
                cancelPending();
                uint64_t ver = st->version;
                Host::Post([scroll, weak, st, targetKey, ver, performScroll, cancelRestorePending, isAlive] {
                    if (!isAlive() || st->version != ver) return;
                    auto viewer = weak.get();
                    if (!viewer || !viewer.IsLoaded()) return;
                    for (auto const& [itemKey, item] : ItemsOf(*scroll)) {
                        if (itemKey == targetKey) {
                            performScroll(item, ver);
                            return;
                        }
                    }
                    if (!targetKey.empty()) {
                        scroll->byCode = true;
                        if (auto item = RevealItem(*scroll, targetKey)) {
                            if (cancelRestorePending) cancelRestorePending();
                            st->revealing = true;
                            Host::After(std::chrono::milliseconds(40), [scroll, performScroll, st, ver, weakItem = winrt::make_weak(item), isAlive] {
                                if (!isAlive() || st->version != ver) return;
                                st->revealing = false;
                                if (auto ready = weakItem.get()) performScroll(ready, ver);
                                else if (!scroll->dragging) scroll->byCode = false;
                            });
                        } else if (!scroll->dragging) {
                            scroll->byCode = false;
                        }
                    }
                });
                return 0;
            });
        });
        Reactive::OnCleanup([weak, st, wheelCancel, pressCancel] {
            st->live = false;
            ++st->version;
            st->inFlight = false;
            st->revealing = false;
            st->pendingItem = nullptr;
            st->expectedOffset.reset();
            if (auto viewer = weak.get()) {
                if (st->viewToken.value) {
                    viewer.ViewChanged(st->viewToken);
                    st->viewToken = {};
                }
                viewer.RemoveHandler(xaml::UIElement::PointerWheelChangedEvent(), winrt::box_value(wheelCancel));
                viewer.RemoveHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(pressCancel));
            }
        });
    }
    if (props.dragScroll) {
        auto dragEnabled = props.dragScroll;
        struct DragState {
            bool down = false;
            bool dragging = false;
            uint32_t pointer = 0;
            double startX = 0.0;
            double startY = 0.0;
            double lastX = 0.0;
            double lastY = 0.0;
            double startOffset = 0.0;
            double velocity = 0.0;
            uint64_t lastMs = 0;
        };
        auto drag = std::make_shared<DragState>();
        auto live = std::make_shared<bool>(true);
        auto weak = winrt::make_weak(scroller);
        auto isExcludedSource = [](xaml::DependencyObject source, xaml::DependencyObject const& stopAt) -> bool {
            for (auto node = source; node && node != stopAt; node = media::VisualTreeHelper::GetParent(node)) {
                if (node.try_as<controls::Primitives::ScrollBar>() ||
                    node.try_as<controls::TextBox>() ||
                    node.try_as<controls::RichEditBox>() ||
                    node.try_as<controls::PasswordBox>()) {
                    return true;
                }
            }
            return false;
        };
        auto cancel = [drag, scroll, weak, setBrowsing] {
            bool captured = drag->dragging;
            drag->down = false;
            drag->dragging = false;
            drag->velocity = 0.0;
            scroll->dragging = false;
            if (captured) {
                if (auto viewer = weak.get()) viewer.ReleasePointerCaptures();
                if (setBrowsing) setBrowsing(false);
            }
        };
        using PointerHandler = xaml::Input::PointerEventHandler;
        auto move = [drag, live, weak, scroll, horizontal, pageState, setBrowsing, cancel](xaml::Input::PointerRoutedEventArgs const& args) {
            if (!*live || !drag->down || args.Pointer().PointerId() != drag->pointer) return;
            auto viewer = weak.get();
            if (!viewer) { cancel(); return; }
            auto pos = args.GetCurrentPoint(viewer).Position();
            double dx = pos.X - drag->startX;
            double dy = pos.Y - drag->startY;
            double primary = horizontal ? dx : dy;
            double cross = horizontal ? dy : dx;
            if (!drag->dragging) {
                if (std::abs(primary) <= 5.0 && std::abs(cross) <= 5.0) return;
                if (std::abs(primary) <= std::abs(cross)) {
                    drag->down = false;
                    return;
                }
                CancelButtonCaptures(viewer);
                if (!viewer.CapturePointer(args.Pointer())) { cancel(); return; }
                drag->dragging = true;
                scroll->dragging = true;
                pageState->pendingOffset.reset();
                auto targetKey = winrt::box_value(L"bern.wheelTarget");
                auto resources = viewer.Resources();
                if (resources.HasKey(targetKey)) {
                    if (auto turning = winrt::get_self<WheelTarget>(resources.Lookup(targetKey))) {
                        turning->cross = false;
                    }
                }
                drag->lastX = pos.X;
                drag->lastY = pos.Y;
                drag->lastMs = GetTickCount64();
                drag->velocity = 0.0;
                if (setBrowsing) setBrowsing(true);
            }
            args.Handled(true);
            uint64_t nowMs = GetTickCount64();
            double dt = nowMs > drag->lastMs ? static_cast<double>(nowMs - drag->lastMs) / 1000.0 : 0.0;
            double stepDelta = horizontal ? (pos.X - drag->lastX) : (pos.Y - drag->lastY);
            if (dt > 0.001 && dt < 0.25) {
                double inst = -stepDelta / dt;
                drag->velocity = drag->velocity * 0.6 + inst * 0.4;
            } else if (dt >= 0.25) {
                drag->velocity = 0.0;
            }
            drag->lastX = pos.X;
            drag->lastY = pos.Y;
            drag->lastMs = nowMs;
            double room = (std::max)(0.0, horizontal ? viewer.ScrollableWidth() : viewer.ScrollableHeight());
            double next = (std::clamp)(drag->startOffset - primary, 0.0, room);
            scroll->byCode = false;
            if (horizontal) viewer.ChangeView(next, nullptr, nullptr, true);
            else viewer.ChangeView(nullptr, next, nullptr, true);
        };
        auto end = [drag, live, weak, scroll, horizontal, move, setBrowsing, snapSettle](xaml::Input::PointerRoutedEventArgs const& args) {
            if (!*live || !drag->down || args.Pointer().PointerId() != drag->pointer) return;
            bool wasDragging = drag->dragging;
            if (wasDragging) move(args);
            double velocity = drag->velocity;
            uint64_t lastMs = drag->lastMs;
            drag->down = false;
            drag->dragging = false;
            drag->velocity = 0.0;
            scroll->dragging = false;
            if (!wasDragging) return;
            args.Handled(true);
            auto viewer = weak.get();
            if (viewer) viewer.ReleasePointerCapture(args.Pointer());
            if (GetTickCount64() - lastMs > 120) velocity = 0.0;
            bool animating = false;
            if (viewer) {
                if (snapSettle) {
                    animating = snapSettle(velocity);
                } else if (!Reduced() && std::abs(velocity) > 120.0) {
                    double room = (std::max)(0.0, horizontal ? viewer.ScrollableWidth() : viewer.ScrollableHeight());
                    double viewport = horizontal ? viewer.ViewportWidth() : viewer.ViewportHeight();
                    double current = horizontal ? viewer.HorizontalOffset() : viewer.VerticalOffset();
                    double coast = (std::clamp)(velocity * 0.18, -viewport * 0.9, viewport * 0.9);
                    double target = (std::clamp)(current + coast, 0.0, room);
                    if (std::abs(target - current) > 1.0) {
                        scroll->byCode = false;
                        if (horizontal) viewer.ChangeView(target, nullptr, nullptr, false);
                        else viewer.ChangeView(nullptr, target, nullptr, false);
                        animating = true;
                    }
                }
            }
            if (!animating && setBrowsing) setBrowsing(false);
        };
        scroller.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(PointerHandler([drag, live, weak, ctx, dragEnabled, horizontal, isExcludedSource](IInspectable const&, xaml::Input::PointerRoutedEventArgs const& args) {
            if (!*live || drag->down) return;
            if (args.Pointer().PointerDeviceType() != PointerKind::Mouse) return;
            if (!Reactive::Untrack([&] { return R::Truthy(dragEnabled(ctx)); })) return;
            auto viewer = weak.get();
            if (!viewer) return;
            double room = horizontal ? viewer.ScrollableWidth() : viewer.ScrollableHeight();
            if (room <= 0.0) return;
            auto point = args.GetCurrentPoint(viewer);
            if (!point.Properties().IsLeftButtonPressed()) return;
            if (isExcludedSource(args.OriginalSource().try_as<xaml::DependencyObject>(), viewer)) return;
            drag->down = true;
            drag->dragging = false;
            drag->pointer = args.Pointer().PointerId();
            drag->startX = point.Position().X;
            drag->startY = point.Position().Y;
            drag->lastX = point.Position().X;
            drag->lastY = point.Position().Y;
            drag->startOffset = horizontal ? viewer.HorizontalOffset() : viewer.VerticalOffset();
            drag->velocity = 0.0;
            drag->lastMs = GetTickCount64();
        })), true);
        scroller.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(PointerHandler([end](auto&&, auto const& args) { end(args); })), true);
        scroller.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(PointerHandler([drag, cancel](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
            if (drag->down && args.Pointer().PointerId() == drag->pointer) cancel();
        })), true);
        scroller.PointerCaptureLost([drag, cancel, weak](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
            auto viewer = weak.get();
            if (viewer && args.OriginalSource() == viewer && drag->down && args.Pointer().PointerId() == drag->pointer) cancel();
        });
        struct RootEvents {
            winrt::weak_ref<xaml::UIElement> root;
            PointerHandler moved{nullptr}, released{nullptr}, canceled{nullptr};
            void Detach() {
                if (auto element = root.get()) {
                    element.RemoveHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(moved));
                    element.RemoveHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(released));
                    element.RemoveHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(canceled));
                }
                root = {};
            }
        };
        auto events = std::make_shared<RootEvents>();
        events->moved = PointerHandler([move](auto&&, auto const& args) { move(args); });
        events->released = PointerHandler([end](auto&&, auto const& args) { end(args); });
        events->canceled = PointerHandler([drag, cancel](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
            if (drag->down && args.Pointer().PointerId() == drag->pointer) cancel();
        });
        scroller.Loaded([events, weak, live](auto&&, auto&&) {
            if (!*live) return;
            events->Detach();
            auto viewer = weak.get();
            if (!viewer || !viewer.XamlRoot()) return;
            auto root = viewer.XamlRoot().Content();
            events->root = winrt::make_weak(root);
            root.AddHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(events->moved), true);
            root.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(events->released), true);
            root.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(events->canceled), true);
        });
        scroller.Unloaded([events, cancel](auto&&, auto&&) { events->Detach(); cancel(); });
        Reactive::OnCleanup([events, cancel, live] { *live = false; events->Detach(); cancel(); });
    }
}

// ---------------------------------------------------------------------------
// The open panel

/// The file types of the open panel for `kinds`: extensions with the dot,
/// or `*` for any file.
inline std::vector<std::wstring> PanelTypes(char const* kinds) {
    std::vector<std::wstring> types;
    for (auto const& word : FileWords(kinds)) {
        if (word == "any" || word == "folder") return {L"*"};
        if (word[0] == '.') {
            types.push_back(std::wstring(Wide(word)));
            continue;
        }
        for (auto const& [kind, extensions] : app->catalog.fileKinds)
            if (kind == word)
                for (auto const& ext : extensions) types.push_back(L"." + std::wstring(Wide(ext)));
    }
    if (types.empty()) types.push_back(L"*");
    return types;
}

/// The shell's open dialog, for a folder or for `types`; the path chosen,
/// nothing on cancel. It runs its own message loop.
inline std::optional<std::wstring> OpenDialog(HWND hwnd, bool folder, std::vector<std::wstring> const& types) {
    auto dialog = winrt::create_instance<IFileOpenDialog>(CLSID_FileOpenDialog);
    FILEOPENDIALOGOPTIONS options{};
    winrt::check_hresult(dialog->GetOptions(&options));
    options |= FOS_FORCEFILESYSTEM;
    if (folder) options |= FOS_PICKFOLDERS;
    winrt::check_hresult(dialog->SetOptions(options));
    std::wstring spec;
    for (auto const& type : types) {
        if (!spec.empty()) spec += L';';
        spec += type == L"*" ? L"*.*" : L"*" + type;
    }
    if (!folder) {
        COMDLG_FILTERSPEC filter{spec.c_str(), spec.c_str()};
        winrt::check_hresult(dialog->SetFileTypes(1, &filter));
    }
    auto shown = dialog->Show(hwnd);
    if (shown == HRESULT_FROM_WIN32(ERROR_CANCELLED)) return std::nullopt;
    winrt::check_hresult(shown);
    winrt::com_ptr<IShellItem> item;
    winrt::check_hresult(dialog->GetResult(item.put()));
    PWSTR path = nullptr;
    winrt::check_hresult(item->GetDisplayName(SIGDN_FILESYSPATH, &path));
    std::wstring chosen(path);
    CoTaskMemFree(path);
    return chosen;
}

/// The system's open panel for `kinds`, on the context's window; `give`
/// runs with the chosen file's URL, nothing on cancel. Not the WinRT pickers:
/// in a XAML island on Windows 10 they show nothing and report nothing.
inline void PickFile(Ctx ctx, char const* kinds, std::function<void(std::string const&)> give) {
    bool folder = false;
    for (auto const& word : FileWords(kinds)) folder = folder || word == "folder";
    auto types = PanelTypes(kinds);
    bool windowed = ctx.win != nullptr;
    auto hwnd = windowed ? ctx.win->hwnd : nullptr;
    auto alive = windowed ? std::weak_ptr<bool>(ctx.win->life) : std::weak_ptr<bool>();
    // After the click that asked: the dialog's loop would run inside it.
    Host::Post([=] {
        try {
            auto chosen = OpenDialog(hwnd, folder, types);
            if (chosen && (!windowed || !alive.expired())) give(Host::FileUrl(*chosen));
        } catch (winrt::hresult_error const& error) {
            Report("open panel: " + Utf8(error.message()));
        }
    });
}

inline std::vector<std::wstring> OpenDialogMany(HWND hwnd, bool folder, std::vector<std::wstring> const& types) {
    auto dialog = winrt::create_instance<IFileOpenDialog>(CLSID_FileOpenDialog);
    FILEOPENDIALOGOPTIONS options{};
    winrt::check_hresult(dialog->GetOptions(&options));
    options |= FOS_FORCEFILESYSTEM | FOS_ALLOWMULTISELECT;
    if (folder) options |= FOS_PICKFOLDERS;
    winrt::check_hresult(dialog->SetOptions(options));
    std::wstring spec;
    for (auto const& type : types) {
        if (!spec.empty()) spec += L';';
        spec += type == L"*" ? L"*.*" : L"*" + type;
    }
    if (!folder) {
        COMDLG_FILTERSPEC filter{spec.c_str(), spec.c_str()};
        winrt::check_hresult(dialog->SetFileTypes(1, &filter));
    }
    auto shown = dialog->Show(hwnd);
    if (shown == HRESULT_FROM_WIN32(ERROR_CANCELLED)) return {};
    winrt::check_hresult(shown);
    winrt::com_ptr<IShellItemArray> items;
    winrt::check_hresult(dialog->GetResults(items.put()));
    DWORD count = 0;
    winrt::check_hresult(items->GetCount(&count));
    std::vector<std::wstring> out;
    out.reserve(count);
    for (DWORD i = 0; i < count; ++i) {
        winrt::com_ptr<IShellItem> item;
        winrt::check_hresult(items->GetItemAt(i, item.put()));
        PWSTR path = nullptr;
        winrt::check_hresult(item->GetDisplayName(SIGDN_FILESYSPATH, &path));
        out.emplace_back(path);
        CoTaskMemFree(path);
    }
    return out;
}

inline void PickFiles(Ctx ctx, char const* kinds, std::function<void(std::vector<std::string> const&)> give) {
    bool folder = false;
    for (auto const& word : FileWords(kinds)) folder = folder || word == "folder";
    auto types = PanelTypes(kinds);
    bool windowed = ctx.win != nullptr;
    auto hwnd = windowed ? ctx.win->hwnd : nullptr;
    auto alive = windowed ? std::weak_ptr<bool>(ctx.win->life) : std::weak_ptr<bool>();
    Host::Post([=] {
        try {
            auto chosen = OpenDialogMany(hwnd, folder, types);
            if (!chosen.empty() && (!windowed || !alive.expired())) {
                std::vector<std::string> urls;
                urls.reserve(chosen.size());
                for (auto const& p : chosen) urls.push_back(Host::FileUrl(p));
                give(urls);
            }
        } catch (winrt::hresult_error const& error) {
            Report("open panel: " + Utf8(error.message()));
        }
    });
}

inline std::optional<std::wstring> SaveDialog(HWND hwnd, std::wstring const& suggested, std::vector<std::wstring> const& types) {
    auto dialog = winrt::create_instance<IFileSaveDialog>(CLSID_FileSaveDialog);
    FILEOPENDIALOGOPTIONS options{};
    winrt::check_hresult(dialog->GetOptions(&options));
    options |= FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT;
    winrt::check_hresult(dialog->SetOptions(options));
    if (!suggested.empty()) winrt::check_hresult(dialog->SetFileName(suggested.c_str()));
    std::wstring spec;
    std::wstring defaultExt;
    for (auto const& type : types) {
        if (!spec.empty()) spec += L';';
        spec += type == L"*" ? L"*.*" : L"*" + type;
        if (defaultExt.empty() && type.size() > 1 && type[0] == L'.') defaultExt = type.substr(1);
    }
    COMDLG_FILTERSPEC filter{spec.c_str(), spec.c_str()};
    winrt::check_hresult(dialog->SetFileTypes(1, &filter));
    if (!defaultExt.empty()) winrt::check_hresult(dialog->SetDefaultExtension(defaultExt.c_str()));
    auto shown = dialog->Show(hwnd);
    if (shown == HRESULT_FROM_WIN32(ERROR_CANCELLED)) return std::nullopt;
    winrt::check_hresult(shown);
    winrt::com_ptr<IShellItem> item;
    winrt::check_hresult(dialog->GetResult(item.put()));
    PWSTR path = nullptr;
    winrt::check_hresult(item->GetDisplayName(SIGDN_FILESYSPATH, &path));
    std::wstring chosen(path);
    CoTaskMemFree(path);
    return chosen;
}

inline void SaveFile(Ctx ctx, char const* kinds, std::wstring suggested, std::function<void(std::string const&, std::string const&)> give) {
    auto types = PanelTypes(kinds);
    bool windowed = ctx.win != nullptr;
    auto hwnd = windowed ? ctx.win->hwnd : nullptr;
    auto alive = windowed ? std::weak_ptr<bool>(ctx.win->life) : std::weak_ptr<bool>();
    Host::Post([=] {
        try {
            auto chosen = SaveDialog(hwnd, suggested, types);
            if (chosen && (!windowed || !alive.expired())) give(Host::FileUrl(*chosen), Utf8(winrt::hstring(*chosen)));
        } catch (winrt::hresult_error const& error) {
            Report("save panel: " + Utf8(error.message()));
        }
    });
}

// ---------------------------------------------------------------------------
// Keyboard shortcuts

/// A key of a shortcut literal as a virtual key.
inline std::optional<winrt::Windows::System::VirtualKey> KeyOf(std::string const& key) {
    using winrt::Windows::System::VirtualKey;
    static std::map<std::string, VirtualKey> const named{
        {"space", VirtualKey::Space}, {"escape", VirtualKey::Escape}, {"return", VirtualKey::Enter}, {"tab", VirtualKey::Tab},
        {"delete", VirtualKey::Back}, {"up", VirtualKey::Up}, {"down", VirtualKey::Down}, {"left", VirtualKey::Left},
        {"right", VirtualKey::Right}, {"home", VirtualKey::Home}, {"end", VirtualKey::End}, {"pageup", VirtualKey::PageUp},
        {"pagedown", VirtualKey::PageDown},
    };
    if (auto found = named.find(key); found != named.end()) return found->second;
    if (key.size() != 1) return std::nullopt;
    char c = key[0];
    if (c >= 'a' && c <= 'z') return static_cast<VirtualKey>('A' + (c - 'a'));
    if (c >= '0' && c <= '9') return static_cast<VirtualKey>(c);
    static std::map<char, int> const symbols{{',', VK_OEM_COMMA}, {'.', VK_OEM_PERIOD}, {'-', VK_OEM_MINUS}, {'=', VK_OEM_PLUS},
        {';', VK_OEM_1}, {'/', VK_OEM_2}, {'`', VK_OEM_3}, {'[', VK_OEM_4}, {'\\', VK_OEM_5}, {']', VK_OEM_6}, {'\'', VK_OEM_7}};
    if (auto found = symbols.find(c); found != symbols.end()) return static_cast<VirtualKey>(found->second);
    return std::nullopt;
}

/// Whether a `ShortcutInput` waits for a key: it takes every key
/// meanwhile, and no accelerator runs.
inline bool shortcutRecording = false;
/// Number of `ShortcutInput` instances currently waiting for a key.
inline int shortcutRecordingCount = 0;

/// Track per-instance shortcut recording state with reference counting so
/// sibling or newly mounted `ShortcutInput` controls never clear another
/// active recorder or prematurely resume system-wide global shortcuts.
inline void SetShortcutRecordingInstance(std::shared_ptr<bool> const& active, bool next) {
    if (!active || *active == next) return;
    *active = next;
    if (next) {
        if (++shortcutRecordingCount == 1) {
            shortcutRecording = true;
            bern_global_shortcut_set_suspended(1);
        }
    } else if (shortcutRecordingCount > 0 && --shortcutRecordingCount == 0) {
        shortcutRecording = false;
        bern_global_shortcut_set_suspended(0);
    }
}

/// A text in Bern's form, modifiers in order and the key in lower case;
/// "" for an empty text, nothing for one that is no shortcut.
inline std::optional<std::string> NormalizedShortcut(std::string const& text) {
    std::vector<std::string> parts;
    std::string part;
    for (char c : text + "+") {
        if (c == '+') {
            auto begin = part.find_first_not_of(" \t");
            auto end = part.find_last_not_of(" \t");
            parts.push_back(begin == std::string::npos ? std::string() : part.substr(begin, end - begin + 1));
            part.clear();
        } else {
            part += static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
        }
    }
    if (parts.size() == 1 && parts[0].empty()) return std::string();
    auto key = parts.back();
    parts.pop_back();
    static std::vector<std::string> const order{"cmd", "ctrl", "alt", "shift"};
    static std::vector<std::string> const named{"space", "escape", "return", "tab", "delete", "up", "down", "left",
        "right", "home", "end", "pageup", "pagedown"};
    for (size_t i = 0; i < parts.size(); ++i) {
        if (std::find(order.begin(), order.end(), parts[i]) == order.end()) return std::nullopt;
        if (std::find(parts.begin() + i + 1, parts.end(), parts[i]) != parts.end()) return std::nullopt;
    }
    bool printable = key.size() == 1 && key[0] > 32 && key[0] < 127;
    if (!printable && std::find(named.begin(), named.end(), key) == named.end()) return std::nullopt;
    std::string out;
    for (auto const& modifier : order)
        if (std::find(parts.begin(), parts.end(), modifier) != parts.end()) out += modifier + "+";
    return out + key;
}

/// The name Bern gives a virtual key, as shortcuts write keys.
inline std::optional<std::string> KeyName(winrt::Windows::System::VirtualKey key) {
    using winrt::Windows::System::VirtualKey;
    static std::map<VirtualKey, std::string> const named{
        {VirtualKey::Space, "space"}, {VirtualKey::Escape, "escape"}, {VirtualKey::Enter, "return"}, {VirtualKey::Tab, "tab"},
        {VirtualKey::Back, "delete"}, {VirtualKey::Delete, "delete"}, {VirtualKey::Up, "up"}, {VirtualKey::Down, "down"},
        {VirtualKey::Left, "left"}, {VirtualKey::Right, "right"}, {VirtualKey::Home, "home"}, {VirtualKey::End, "end"},
        {VirtualKey::PageUp, "pageup"}, {VirtualKey::PageDown, "pagedown"},
    };
    if (auto found = named.find(key); found != named.end()) return found->second;
    int code = static_cast<int>(key);
    if (code >= 'A' && code <= 'Z') return std::string(1, static_cast<char>('a' + (code - 'A')));
    if (code >= '0' && code <= '9') return std::string(1, static_cast<char>(code));
    static std::map<int, char> const symbols{{VK_OEM_COMMA, ','}, {VK_OEM_PERIOD, '.'}, {VK_OEM_MINUS, '-'}, {VK_OEM_PLUS, '='},
        {VK_OEM_1, ';'}, {VK_OEM_2, '/'}, {VK_OEM_3, '`'}, {VK_OEM_4, '['}, {VK_OEM_5, '\\'}, {VK_OEM_6, ']'}, {VK_OEM_7, '\''}};
    if (auto found = symbols.find(code); found != symbols.end()) return std::string(1, found->second);
    return std::nullopt;
}

/// The key and modifiers a shortcut in Bern's form names.
inline std::optional<std::pair<winrt::Windows::System::VirtualKey, winrt::Windows::System::VirtualKeyModifiers>> ChordOf(char const* keys) {
    using winrt::Windows::System::VirtualKeyModifiers;
    std::string all = keys ? keys : "";
    std::vector<std::string> parts;
    std::string part;
    for (char c : all + "+") {
        if (c == '+') {
            if (!part.empty()) parts.push_back(part);
            part.clear();
        } else {
            part += c;
        }
    }
    if (parts.empty()) return std::nullopt;
    auto key = KeyOf(parts.back());
    if (!key) return std::nullopt;
    auto modifiers = VirtualKeyModifiers::None;
    for (size_t i = 0; i + 1 < parts.size(); ++i) {
        if (parts[i] == "cmd" || parts[i] == "ctrl") modifiers |= VirtualKeyModifiers::Control;
        else if (parts[i] == "alt") modifiers |= VirtualKeyModifiers::Menu;
        else if (parts[i] == "shift") modifiers |= VirtualKeyModifiers::Shift;
    }
    return std::pair{*key, modifiers};
}

/// The modifiers held down now.
inline winrt::Windows::System::VirtualKeyModifiers HeldModifiers() {
    using winrt::Windows::System::VirtualKeyModifiers;
    auto held = VirtualKeyModifiers::None;
    if (GetKeyState(VK_CONTROL) < 0) held |= VirtualKeyModifiers::Control;
    if (GetKeyState(VK_MENU) < 0) held |= VirtualKeyModifiers::Menu;
    if (GetKeyState(VK_SHIFT) < 0) held |= VirtualKeyModifiers::Shift;
    return held;
}

/// Whether `root`'s focused element is a text editor that consumes plain keys.
inline bool TextControlFocused(xaml::FrameworkElement const& root) {
    if (!root || !root.XamlRoot()) return false;
    auto focused = xaml::Input::FocusManager::GetFocusedElement(root.XamlRoot());
    if (!focused) return false;
    if (focused.try_as<controls::TextBox>() || focused.try_as<controls::PasswordBox>() || focused.try_as<controls::RichEditBox>()) return true;
    auto cls = winrt::get_class_name(focused);
    return std::wstring_view(cls).find(L"WebView") != std::wstring_view::npos;
}

/// Whether a modal dialog or native menu flyout is currently open in this XamlRoot.
inline bool HasOpenBlockingPopup(xaml::FrameworkElement const& scopeRoot) {
    if (!scopeRoot || !scopeRoot.XamlRoot()) return false;
    for (auto const& popup : media::VisualTreeHelper::GetOpenPopupsForXamlRoot(scopeRoot.XamlRoot())) {
        if (!popup || !popup.IsOpen()) continue;
        auto child = popup.Child();
        if (!child) continue;
        if (child.try_as<controls::MenuFlyoutPresenter>() || child.try_as<controls::ContentDialog>()) return true;
        auto cls = winrt::get_class_name(child);
        if (std::wstring_view(cls).find(L"MenuFlyout") != std::wstring_view::npos ||
            std::wstring_view(cls).find(L"ContentDialog") != std::wstring_view::npos) {
            return true;
        }
    }
    return false;
}

/// Whether the focused editor or active XamlRoot currently has an open
/// suggestion/dropdown popup (`AutoSuggestBox` suggestion list, `ComboBox`
/// dropdown, or transient `FlyoutPresenter` such as search results) that
/// should consume Escape before a window-level Escape shortcut fires.
inline bool FocusedEditorHasOpenPopup(xaml::FrameworkElement const& scopeRoot) {
    if (!scopeRoot || !scopeRoot.XamlRoot()) return false;
    auto xamlRoot = scopeRoot.XamlRoot();
    if (auto focused = xaml::Input::FocusManager::GetFocusedElement(xamlRoot)) {
        if (auto node = focused.try_as<xaml::DependencyObject>()) {
            for (xaml::DependencyObject current = node; current; current = media::VisualTreeHelper::GetParent(current)) {
                if (auto suggest = current.try_as<controls::AutoSuggestBox>(); suggest && suggest.IsSuggestionListOpen()) {
                    return true;
                }
                if (auto combo = current.try_as<controls::ComboBox>(); combo && combo.IsDropDownOpen()) {
                    return true;
                }
                // An open ComboBox dropdown hosts its focused ComboBoxItem inside a
                // separate PopupRoot whose visual parent chain does not reach ComboBox.
                if (current.try_as<controls::ComboBoxItem>()) {
                    return true;
                }
            }
        }
    }
    for (auto const& popup : media::VisualTreeHelper::GetOpenPopupsForXamlRoot(xamlRoot)) {
        if (!popup || !popup.IsOpen()) continue;
        auto child = popup.Child();
        if (!child) continue;
        if (child.try_as<controls::FlyoutPresenter>()) return true;
        auto cls = winrt::get_class_name(child);
        if (std::wstring_view(cls).find(L"FlyoutPresenter") != std::wstring_view::npos) {
            return true;
        }
    }
    return false;
}

/// Dispatches mounted window/control and menu-bar shortcuts during tunneling
/// `PreviewKeyDown` so focused buttons or menus do not swallow keys such as
/// Space before the shortcut sees them.
inline bool DispatchWindowShortcut(Win* win, xaml::FrameworkElement const& scopeRoot, xaml::Input::KeyRoutedEventArgs const& args, bool fromPopover) {
    using winrt::Windows::System::VirtualKey;
    using winrt::Windows::System::VirtualKeyModifiers;
    if (!win || args.Handled() || shortcutRecording) return false;
    if (GetKeyState(VK_LWIN) < 0 || GetKeyState(VK_RWIN) < 0) return false;
    auto targetKey = args.Key();
    if (fromPopover && targetKey == VirtualKey::Escape) return false;
    auto held = HeldModifiers();
    bool plain = (held & (VirtualKeyModifiers::Control | VirtualKeyModifiers::Menu)) == VirtualKeyModifiers::None;
    // During active Windows IME composition, WinUI delivers VirtualKey::Process (229)
    // instead of VirtualKey::Escape, so `plainEscape` stays false and IME cancels first.
    bool plainEscape = held == VirtualKeyModifiers::None && targetKey == VirtualKey::Escape;
    bool standardTextEdit = held == VirtualKeyModifiers::Control &&
        (targetKey == VirtualKey::X || targetKey == VirtualKey::C || targetKey == VirtualKey::V || targetKey == VirtualKey::A);
    if (HasOpenBlockingPopup(scopeRoot)) return false;
    if (plainEscape && (win->openSearchPalettes > 0 || FocusedEditorHasOpenPopup(scopeRoot))) return false;
    if ((plain || standardTextEdit) && !plainEscape && TextControlFocused(scopeRoot)) return false;
    // Active `Shortcut(hold:)` entries own their key's tap/hold lifecycle.
    for (auto const& hold : win->holdShortcuts) {
        if (hold && hold->key == targetKey && hold->modifiers == held && (!hold->active || hold->active())) {
            return false;
        }
    }
    auto tryList = [&](std::vector<std::shared_ptr<Win::WindowShortcut>> const& list) -> bool {
        auto snapshot = list;
        for (auto it = snapshot.rbegin(); it != snapshot.rend(); ++it) {
            auto const& entry = *it;
            if (!entry || entry->key != targetKey || entry->modifiers != held || !entry->invoked) continue;
            if (entry->invoked()) {
                if (entry->quiet) {
                    win->quietKeyConsumed = targetKey;
                    uint64_t seq = ++win->quietKeySeq;
                    std::weak_ptr<bool> alive(win->life);
                    Host::Post([win, alive, seq] {
                        if (!alive.expired() && win->quietKeySeq == seq) win->quietKeyConsumed.reset();
                    });
                }
                args.Handled(true);
                return true;
            }
        }
        return false;
    };
    if (tryList(win->shortcuts)) return true;
    return tryList(win->menuBarShortcuts);
}

/// Ensures `win->root` has the single tunneling `PreviewKeyDown` dispatcher.
inline void EnsureShortcutPreview(Win* win) {
    if (!win || !win->root || win->shortcutPreviewInstalled) return;
    win->shortcutPreviewInstalled = true;
    std::weak_ptr<bool> alive(win->life);
    auto weakRoot = winrt::make_weak(win->root);
    auto handler = xaml::Input::KeyEventHandler([win, alive, weakRoot](auto&&, xaml::Input::KeyRoutedEventArgs const& args) {
        if (alive.expired()) return;
        if (auto root = weakRoot.get()) DispatchWindowShortcut(win, root, args, false);
    });
    win->root.AddHandler(xaml::UIElement::PreviewKeyDownEvent(), winrt::box_value(handler), false);
}

/// While mounted, `keys` (`cmd` is Control on Windows) calls `invoked`,
/// which says whether it handled them, as a tunneling shortcut of the
/// window. Without Control or Alt the keys are text while a text field has
/// the focus. With `quiet`, which says whether they are enabled, the keys
/// do not wake a window at rest.
inline void Accelerator(Ctx const& ctx, char const* keys, std::function<bool()> invoked, std::function<bool()> quiet = nullptr) {
    if (!ctx.win || !ctx.win->root) return;
    auto chord = ChordOf(keys);
    if (!chord) return;
    auto [targetKey, modifiers] = *chord;
    EnsureShortcutPreview(ctx.win);
    bool isQuiet = static_cast<bool>(quiet);
    std::weak_ptr<bool> alive(ctx.win->life);
    auto shown = ctx.shown;
    auto scopeLive = Reactive::current ? Reactive::current->LiveToken() : nullptr;
    auto entry = std::make_shared<Win::WindowShortcut>(Win::WindowShortcut{
        ++ctx.win->nextShortcutToken,
        targetKey,
        modifiers,
        [invoked = std::move(invoked), shown, scopeLive] {
            if ((scopeLive && !*scopeLive) || !IsShownPeeked(shown)) return false;
            return invoked();
        },
        isQuiet,
    });
    ctx.win->shortcuts.push_back(entry);
    Reactive::OnImmediateCleanup([win = ctx.win, alive, entry] {
        if (!alive.expired()) std::erase(win->shortcuts, entry);
    });
    if (quiet) {
        auto quietShown = [quiet = std::move(quiet), shown, scopeLive] { return (!scopeLive || *scopeLive) && IsShownPeeked(shown) && quiet(); };
        auto qentry = std::make_shared<Win::QuietKey>(Win::QuietKey{targetKey, modifiers, std::move(quietShown)});
        ctx.win->quietKeys.push_back(qentry);
        Reactive::OnImmediateCleanup([win = ctx.win, alive, qentry] {
            if (!alive.expired()) std::erase(win->quietKeys, qentry);
        });
    }
}

/// While mounted, the keys the text `keys` names call `invoked`: the
/// accelerator follows the text as it changes, and none stands while it is
/// empty or no shortcut.
inline void BoundAccelerator(Ctx const& ctx, Str keys, std::function<bool()> invoked, std::function<bool()> quiet = nullptr) {
    Reactive::Run([ctx, keys, invoked, quiet] {
        auto normal = NormalizedShortcut(Utf8(keys(ctx)));
        if (normal && !normal->empty()) Accelerator(ctx, normal->c_str(), invoked, quiet);
    });
}

/// What the shortcut of the control `id` in this context does: its
/// `action` (`activate` or `focus`), as the external entries do; a split
/// button's flips its toggle. A disabled control's shortcut does nothing.
inline std::function<bool()> ControlShortcut(Ctx const& ctx, char const* id, char const* action) {
    auto target = ctx.Target(id);
    std::string kind = action ? action : "activate";
    return [target, kind] {
        for (auto const& [token, entry] : Controls::entries) {
            if (!entry.IsShown() || entry.target != target) continue;
            if (entry.enabled && !Reactive::Untrack([&] { return entry.enabled(); })) return false;
            auto const& actions = entry.actions;
            if (kind == "focus" && actions.focus) actions.focus();
            // A split button's shortcut flips its toggle, as a switch's does.
            else if (entry.role == "split_button" && actions.setBool && actions.value) actions.setBool(actions.value() != "true");
            else if (actions.activate) actions.activate();
            return true;
        }
        return false;
    };
}

/// While mounted, `keys` runs the shortcut of the control `id`.
inline void Shortcut(Ctx const& ctx, char const* keys, char const* id, char const* action) {
    Accelerator(ctx, keys, ControlShortcut(ctx, id, action));
}

/// While mounted, the keys the text `keys` names run the shortcut of the
/// control `id`.
inline void Shortcut(Ctx const& ctx, Str keys, char const* id, char const* action) {
    BoundAccelerator(ctx, std::move(keys), ControlShortcut(ctx, id, action));
}

/// A menu button whose items follow dynamic control flow (`if`, `if let`,
/// `match`, `ForEach`). Keeps `state->plan`, closed-state `Controls::Register`,
/// and item `Shortcut` listeners synchronized reactively while still building
/// XAML flyout entries lazily on `Opening`.
inline void Menu(Parent const& p, Ctx const& ctx, char const* id, Str const& label, char const* icon, MenuLook look,
    std::function<std::vector<std::optional<MenuItemDef>>(Ctx const&)> buildItems) {
    auto state = std::make_shared<LazyMenuState>();
    state->hideDisabled = look.hideDisabled;
    state->appearance = ctx.appearance;
    state->win = ctx.win;
    if (ctx.win) state->winAlive = ctx.win->life;
    Reactive::Run([state, ctx, buildItems = std::move(buildItems)] {
        auto items = buildItems ? buildItems(ctx) : std::vector<std::optional<MenuItemDef>>{};
        Reactive::Untrack([&] {
            state->plan = MenuPlan(ctx, items);
            for (auto const& item : items) {
                if (!item || !item->id || !*item->id) continue;
                auto const& itemCtx = item->ctx ? *item->ctx : ctx;
                if (item->boundShortcut) Shortcut(itemCtx, item->boundShortcut, item->id, "activate");
                else if (item->shortcut && *item->shortcut) Shortcut(itemCtx, item->shortcut, item->id, "activate");
            }
        });
    });
    MenuWithState(p, ctx, id, label, icon, look, std::move(state));
}

struct KeyShortcutProps {
    char const* keys = nullptr;
    /// The text the keys follow instead of `keys`.
    Str bound;
    Get enabled;
    /// The keys do not wake a window at rest.
    bool quiet = false;
    Act action;
    /// `hold`: true while the keys are held longer than `holdAfter`
    /// seconds; a shorter press runs the action as the keys are let go.
    std::optional<Field> hold;
    std::optional<double> holdAfter;
};

/// While mounted, `keys` told apart by how long they are held: let go
/// within `after`, they run `tapped`; held longer, `hold` is true until
/// they are let go. The keys repeating while held do nothing more. With
/// `quiet` they do not wake a window at rest.
inline void HoldKeys(Ctx const& ctx, char const* keys, std::function<bool()> isEnabled, std::function<void()> tapped, Field hold, double after, bool quiet) {
    if (!ctx.win || !ctx.win->root) return;
    auto chord = ChordOf(keys);
    if (!chord) return;
    auto [key, modifiers] = *chord;
    double delay = after > 0 ? after : 0.3;
    struct State {
        bool down = false;
        bool held = false;
        uint64_t generation = 0;
    };
    auto state = std::make_shared<State>();
    auto setHold = [ctx, hold, state](bool on) {
        if (state->held == on) return;
        state->held = on;
        SetDraft(ctx, hold, Value::Bool(on));
    };
    auto release = [state, setHold] {
        if (!state->down && !state->held) return;
        state->down = false;
        ++state->generation;
        setHold(false);
    };
    bool typed = (modifiers & (winrt::Windows::System::VirtualKeyModifiers::Control | winrt::Windows::System::VirtualKeyModifiers::Menu)) ==
        winrt::Windows::System::VirtualKeyModifiers::None;
    auto root = ctx.win->root;
    auto weakRoot = winrt::make_weak(root);
    auto inText = [typed, weakRoot] {
        if (!typed) return false;
        auto element = weakRoot.get();
        return element && TextControlFocused(element);
    };
    auto shown = ctx.shown;
    auto down = xaml::Input::KeyEventHandler([key, modifiers, state, isEnabled, delay, setHold, inText, weakRoot, shown](auto&&, xaml::Input::KeyRoutedEventArgs const& args) {
        if (args.Handled() || shortcutRecording || !IsShownPeeked(shown) || args.Key() != key) return;
        if (GetKeyState(VK_LWIN) < 0 || GetKeyState(VK_RWIN) < 0) return;
        if (auto element = weakRoot.get(); element && HasOpenBlockingPopup(element)) return;
        if (HeldModifiers() != modifiers || inText()) return;
        if (state->down) {
            args.Handled(true);
            return;
        }
        // Ignore auto-repeat events for a key pressed before the window focused.
        if (args.KeyStatus().WasKeyDown) return;
        if (!isEnabled()) return;
        state->down = true;
        auto generation = ++state->generation;
        Host::After(std::chrono::milliseconds(static_cast<int64_t>(delay * 1000)), [state, generation, setHold] {
            if (state->down && state->generation == generation) setHold(true);
        });
        args.Handled(true);
    });
    auto up = xaml::Input::KeyEventHandler([key, state, setHold, tapped, isEnabled](auto&&, xaml::Input::KeyRoutedEventArgs const& args) {
        if (args.Key() != key || !state->down) return;
        state->down = false;
        ++state->generation;
        if (state->held) setHold(false);
        else if (tapped && !shortcutRecording && isEnabled()) tapped();
        args.Handled(true);
    });
    // The same boxed handlers go in and come out again. Use tunneling preview
    // events so focused buttons do not swallow Space before `HoldKeys` sees it
    // (text editors remain guarded by `inText()`).
    auto downBox = winrt::box_value(down);
    auto upBox = winrt::box_value(up);
    root.AddHandler(xaml::UIElement::PreviewKeyDownEvent(), downBox, true);
    root.AddHandler(xaml::UIElement::PreviewKeyUpEvent(), upBox, true);
    // Focus leaving the window (WM_ACTIVATE or LosingFocus) releases any hold.
    auto lost = root.LosingFocus([release](auto&&, xaml::Input::LosingFocusEventArgs const& args) {
        if (!args.NewFocusedElement()) release();
    });
    auto deactivateCb = std::make_shared<std::function<void()>>(release);
    ctx.win->onDeactivate.push_back(deactivateCb);
    std::weak_ptr<bool> alive(ctx.win->life);
    Win* win = ctx.win;
    auto holdEntry = std::make_shared<Win::HoldShortcut>(Win::HoldShortcut{
        ++win->nextShortcutToken,
        key,
        modifiers,
        [state, isEnabled, shown] { return IsShownPeeked(shown) && (state->down || isEnabled()); },
    });
    win->holdShortcuts.push_back(holdEntry);
    if (quiet) {
        auto quietEnabled = [state, isEnabled, inText, shown] { return IsShownPeeked(shown) && !inText() && (state->down || isEnabled()); };
        auto entry = std::make_shared<Win::QuietKey>(Win::QuietKey{key, modifiers, std::move(quietEnabled), true});
        win->quietKeys.push_back(entry);
        Reactive::OnImmediateCleanup([win, alive, entry] {
            if (!alive.expired()) std::erase(win->quietKeys, entry);
        });
    }
    if (shown) {
        Reactive::Run([shown, release] {
            if (!IsShownTracked(shown)) Reactive::Untrack([&] { release(); return 0; });
        });
    }
    Reactive::OnImmediateCleanup([weakRoot, downBox, upBox, lost, win, alive, deactivateCb, release, holdEntry] {
        release();
        if (!alive.expired()) {
            std::erase(win->onDeactivate, deactivateCb);
            std::erase(win->holdShortcuts, holdEntry);
        }
        auto root = weakRoot.get();
        if (!root) return;
        root.RemoveHandler(xaml::UIElement::PreviewKeyDownEvent(), downBox);
        root.RemoveHandler(xaml::UIElement::PreviewKeyUpEvent(), upBox);
        root.LosingFocus(lost);
    });
}

/// `Shortcut`: its keys run the action while it is mounted and enabled,
/// without a control on screen.
inline void KeyShortcut(Parent const&, Ctx const& ctx, KeyShortcutProps props) {
    auto enabled = props.enabled;
    auto action = props.action;
    std::function<bool()> isEnabledFirst = [ctx, enabled] { return !enabled || Reactive::Untrack([&] { return R::Truthy(enabled(ctx)); }); };
    if (props.hold) {
        std::function<void()> tapped;
        if (action) tapped = [ctx, action] { action(ctx); };
        double after = props.holdAfter.value_or(0.3);
        if (props.bound)
            Reactive::Run([ctx, keys = props.bound, isEnabledFirst, tapped, hold = *props.hold, after, quiet = props.quiet] {
                auto normal = NormalizedShortcut(Utf8(keys(ctx)));
                if (normal && !normal->empty()) HoldKeys(ctx, normal->c_str(), isEnabledFirst, tapped, hold, after, quiet);
            });
        else
            HoldKeys(ctx, props.keys, isEnabledFirst, tapped, *props.hold, after, props.quiet);
        return;
    }
    if (!action) return;
    std::function<bool()> isEnabled = isEnabledFirst;
    std::function<bool()> invoked = [ctx, isEnabled, action] {
        if (!isEnabled()) return false;
        action(ctx);
        return true;
    };
    auto quiet = props.quiet ? isEnabled : std::function<bool()>();
    if (props.bound) BoundAccelerator(ctx, props.bound, std::move(invoked), std::move(quiet));
    else Accelerator(ctx, props.keys, std::move(invoked), std::move(quiet));
}

struct ShortcutInputProps {
    char const* id = "";
    Str label;
    /// The shortcut the state holds; a choice runs `change` with it.
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    Str prompt;
    Str empty;
    Get enabled;
    bool labelHidden = false;
};

/// `ShortcutInput`: a button showing the shortcut as Windows writes it;
/// pressed, it takes the next key with its modifiers. Escape leaves the
/// shortcut as it was, Backspace or Delete alone clears it, and leaving the
/// button stops waiting. While it waits, no accelerator runs.
inline void ShortcutInput(Parent const& p, Ctx const& ctx, ShortcutInputProps props) {
    auto model = ModelOf(ctx, std::nullopt, nullptr, props.current, props.change);
    if (!model.read) return;
    auto text = Bound(ctx, props.label);
    auto prompt = Bound(ctx, props.prompt);
    auto empty = Bound(ctx, props.empty);
    auto isEnabled = Enabled(ctx, props.enabled);
    Cell<bool> recording(false);
    // The shortcut as key caps, one per key, on a button with no frame of
    // its own; while it waits, the prompt.
    controls::Button button;
    Styles::MakeSubtle(button);
    button.MinWidth(0);
    button.MinHeight(0);
    button.Padding(xaml::Thickness{2, 2, 2, 2});
    Reactive::Run([button, model, recording, prompt, empty] {
        if (recording.Get()) {
            button.Padding(xaml::Thickness{8, 3, 8, 4});
            button.Content(winrt::box_value(prompt ? prompt() : bern::Text::Tr("bern.shortcut.prompt")));
            return;
        }
        auto keys = R::AsText(model.read());
        auto shown = keys.empty() ? winrt::hstring() : ShortcutText(keys.c_str());
        if (shown.empty()) {
            button.Padding(xaml::Thickness{8, 3, 8, 4});
            button.Content(winrt::box_value(empty ? empty() : bern::Text::Tr("bern.shortcut.none")));
            return;
        }
        button.Padding(xaml::Thickness{2, 2, 2, 2});
        button.Content(KeyCaps(keys.c_str(), true));
    });
    auto recordingActive = std::make_shared<bool>(false);
    Reactive::Run([recording, recordingActive] { SetShortcutRecordingInstance(recordingActive, recording.Get()); });
    Reactive::OnImmediateCleanup([recordingActive] { SetShortcutRecordingInstance(recordingActive, false); });
    if (isEnabled)
        Reactive::Run([button, isEnabled, recording] {
            bool on = isEnabled();
            button.IsEnabled(on);
            // A copy shares the cell; the captured one is const here.
            auto waiting = recording;
            if (!on) waiting.Set(false);
        });
    button.Click([recording](auto&&, auto&&) {
        auto waiting = recording;
        waiting.Set(!recording.Peek());
    });
    button.LostFocus([recording](auto&&, auto&&) {
        auto waiting = recording;
        waiting.Set(false);
    });
    button.PreviewKeyDown([recording, model](auto&&, xaml::Input::KeyRoutedEventArgs const& args) {
        if (!recording.Peek()) return;
        args.Handled(true);
        using winrt::Windows::System::VirtualKey;
        auto key = args.Key();
        auto waiting = recording;
        if (key == VirtualKey::Escape) {
            waiting.Set(false);
            return;
        }
        auto down = [](int code) { return (GetKeyState(code) & 0x8000) != 0; };
        std::string keys;
        if (down(VK_CONTROL)) keys += "cmd+";
        if (down(VK_MENU)) keys += "alt+";
        if (down(VK_SHIFT)) keys += "shift+";
        auto name = KeyName(key);
        // Modifiers alone, and keys Bern has no name for, wait for another.
        if (!name) return;
        waiting.Set(false);
        model.write(Value::Text(keys.empty() && *name == "delete" ? std::string() : keys + *name));
    });
    BindName(button, text);
    KeepWidth(button);
    if (p.isList) p.Add(props.labelHidden ? xaml::UIElement(Card(button)) : xaml::UIElement(LabeledCard(text, button)));
    else if (props.labelHidden || !text) p.Add(button);
    else p.Add(LabeledCard(text, button));
    Controls::Register(ctx, props.id, "shortcut_input", text, isEnabled,
        Actions{.edit = [model](std::string const& value) {
                    if (auto keys = NormalizedShortcut(value)) model.write(Value::Text(*keys));
                },
            .value = [model] { return std::optional<std::string>(R::AsText(model.peek())); }});
}

// ---------------------------------------------------------------------------
// Popover and split buttons

/// The flyout of content built while it shows, unmounted when it closes.
struct Popover {
    controls::Flyout flyout;
    std::unique_ptr<Scope> owner;
    controls::Panel content{nullptr};
    bool open = false;
    bool silenced = false;
    uint64_t generation = 0;
    xaml::Style cachedStyle{nullptr};
    std::optional<bool> cachedDark;
    int64_t cachedTick = -1;
    double cachedMaxWidth = 0.0;

    void Mount(Build const& build, Ctx const& ctx) {
        Unmount();
        content = MakeFlex(false, 12, xaml::Thickness{4, 4, 4, 4});
        content.MinWidth(240);
        if (ctx.win) {
            auto win = ctx.win;
            std::weak_ptr<bool> alive(win->life);
            auto weakContent = winrt::make_weak(content);
            content.AddHandler(
                xaml::UIElement::PreviewKeyDownEvent(),
                winrt::box_value(xaml::Input::KeyEventHandler([win, alive, weakContent](auto&&, xaml::Input::KeyRoutedEventArgs const& args) {
                    if (alive.expired()) return;
                    if (auto root = weakContent.get()) DispatchWindowShortcut(win, root, args, true);
                })),
                false);
        }
        owner = std::make_unique<Scope>();
        owner->Run([&] { build(Parent::Of(content), ctx); });
        flyout.Content(content);
    }

    void Unmount() {
        if (owner) owner->Dispose();
        owner.reset();
        if (content) content.Children().Clear();
        content = nullptr;
        flyout.Content(nullptr);
    }
};

/// The platform's in-app acrylic in the dark or light appearance: the
/// material of transient surfaces, blurring the window's content behind.
inline media::Brush InAppAcrylic(bool dark) {
#if !BERN_WINUI
    // On Windows 10 XAML Islands, `SystemControlAcrylicElementBrush` from
    // global `Application.Current.Resources` resolves against the OS theme
    // instead of the in-app `RequestedTheme` (producing light acrylic behind
    // white text when OS is Light and app is Dark, or vice versa). Construct
    // an explicit theme-pinned `AcrylicBrush` with solid fallback.
    auto color = dark ? winrt::Windows::UI::Color{255, 0x2B, 0x2B, 0x2B}
                      : winrt::Windows::UI::Color{255, 0xF2, 0xF2, 0xF2};
    try {
        media::AcrylicBrush brush;
        brush.BackgroundSource(media::AcrylicBackgroundSource::Backdrop);
        brush.TintColor(color);
        brush.TintOpacity(dark ? 0.78 : 0.80);
        brush.FallbackColor(color);
        return brush;
    } catch (winrt::hresult_error const&) {
        return RoleBrush("surface.raised", dark);
    }
#else
    auto resources = xaml::Application::Current().Resources();
    for (auto theme : dark ? std::initializer_list<wchar_t const*>{L"Dark", L"Default"} : std::initializer_list<wchar_t const*>{L"Light"})
        if (auto value = ThemeValue(resources, theme, L"AcrylicInAppFillColorDefaultBrush"))
            if (auto brush = value.try_as<media::Brush>()) return brush;
    return nullptr;
#endif
}

/// Maximum width in DIPs for a popover's `FlyoutPresenter`. WinUI 3's
/// `DefaultFlyoutPresenterStyle` caps `MaxWidth` at `FlyoutThemeMaxWidth`
/// (456 DIP) and leaves horizontal scrolling enabled, which clips wider
/// popovers on the right and displays a bottom horizontal scrollbar. Lift
/// that cap to the available monitor work area (or window width when
/// constrained to root bounds), matching the desktop screen-bounded popover
/// sizing on other backends.
inline double PopoverMaxWidth(Win* win, bool constrainToRoot) {
    if (!win) return 960.0;
    if (!constrainToRoot && win->hwnd) {
        MONITORINFO mi{};
        mi.cbSize = sizeof(mi);
        if (HMONITOR mon = MonitorFromWindow(win->hwnd, MONITOR_DEFAULTTONEAREST); mon && GetMonitorInfoW(mon, &mi)) {
            double scale = win->Scale();
            if (scale > 0.0 && std::isfinite(scale)) {
                double workW = static_cast<double>(mi.rcWork.right - mi.rcWork.left) / scale;
                if (workW > 0.0 && std::isfinite(workW)) return (std::max)(240.0, workW - 44.0);
            }
        }
    }
    if (win->root) {
        double rootW = win->root.ActualWidth();
        if (rootW > 0.0 && std::isfinite(rootW)) return (std::max)(240.0, rootW - 32.0);
    }
    return 960.0;
}

inline std::shared_ptr<Popover> MakePopover(Ctx const& ctx, Build content, bool windowTheme = false, StyleDef const* style = nullptr) {
    auto popover = std::make_shared<Popover>();
    auto inner = ctx.WithoutTooltip();
    inner.inTitleBar = false;
    inner.inShell = true;
    inner.shadows.clear();
    inner.foreground.reset();
    if (windowTheme) inner.appearance.clear();
    // Without a color of its own the bubble uses a theme-pinned WinUI 3
    // `DesktopAcrylicController` backdrop (matching native Windows 11 flyouts
    // while keeping dark popovers dark even inside a light window, and
    // blurring hardware-composited video underneath) and in-app acrylic on the
    // system XAML. Backdrop and presenter style are created lazily on first open
    // so closed popovers incur zero `XamlReader::Load` or acrylic allocation.
    bool material = !(style && style->base.background);
    bool constrainToRoot = true;
#if BERN_WINUI
    bool useAcrylic = material && DesktopAcrylicAvailable();
    auto backdrop = std::make_shared<winrt::com_ptr<ThemedAcrylicBackdrop>>();
    if (useAcrylic) {
        constrainToRoot = false;
        popover->flyout.ShouldConstrainToRootBounds(false);
    } else if (material) {
        constrainToRoot = true;
        popover->flyout.ShouldConstrainToRootBounds(true);
    }
#else
    if (material) {
        constrainToRoot = true;
        popover->flyout.ShouldConstrainToRootBounds(true);
    }
#endif
#if !BERN_WINUI
    struct LivePresenterState {
        winrt::weak_ref<controls::FlyoutPresenter> presenter;
        bool dark = false;
        int64_t tick = -1;
        bool valid = false;
        media::Brush bg{nullptr};
        media::Brush border{nullptr};
        media::Brush fg{nullptr};
        bool brushesValid = false;
        bool brushesDark = false;
        int64_t brushesTick = -1;
    };
    auto liveState = std::make_shared<LivePresenterState>();
    Reactive::OnCleanup([liveState] {
        liveState->presenter = nullptr;
        liveState->bg = nullptr;
        liveState->border = nullptr;
        liveState->fg = nullptr;
        liveState->valid = false;
        liveState->brushesValid = false;
    });
#endif
    std::weak_ptr<Popover> weak = popover;
    auto apply = [weak, ctx, inner, style, material, constrainToRoot
#if BERN_WINUI
        , backdrop, useAcrylic
#else
        , liveState
#endif
    ](bool force = false) {
        auto popover = weak.lock();
        if (!popover) return;
        bool dark = !inner.appearance.empty() ? (inner.appearance == "dark")
            : (ctx.win && ctx.win->appearanceMode == "dark") ? true
            : (ctx.win && ctx.win->appearanceMode == "light") ? false
            : (ctx.win && ctx.win->root && IsDark(ctx.win->root));
#if BERN_WINUI
        if (useAcrylic) {
            if (!*backdrop) {
                *backdrop = winrt::make_self<ThemedAcrylicBackdrop>(dark);
                popover->flyout.SystemBackdrop((*backdrop).as<media::SystemBackdrop>());
            } else {
                (*backdrop)->SetDark(dark);
            }
        }
#endif
        auto theme = dark ? xaml::ElementTheme::Dark : xaml::ElementTheme::Light;
        int64_t tick = themeTick.Peek();
        double maxW = PopoverMaxWidth(ctx.win, constrainToRoot);
        bool needStyle = force || !popover->cachedStyle || !popover->cachedDark || *popover->cachedDark != dark || popover->cachedTick != tick
            || std::abs(popover->cachedMaxWidth - maxW) > 1.0;
#if !BERN_WINUI
        controls::FlyoutPresenter livePresenter{nullptr};
        if (popover->content) {
            auto node = media::VisualTreeHelper::GetParent(popover->content);
            while (node) {
                if (auto presenter = node.try_as<controls::FlyoutPresenter>()) {
                    livePresenter = presenter;
                    break;
                }
                node = media::VisualTreeHelper::GetParent(node);
            }
        }
        bool needLiveSync = livePresenter && (needStyle || !liveState->valid
            || liveState->presenter.get() != livePresenter
            || liveState->dark != dark
            || liveState->tick != tick);
        if ((needStyle || needLiveSync)
            && (force || !liveState->brushesValid || liveState->brushesDark != dark || liveState->brushesTick != tick)) {
            liveState->bg = nullptr;
            liveState->border = nullptr;
            liveState->fg = nullptr;
            if (style && style->base.background) {
                liveState->bg = media::SolidColorBrush(ColorOf(ctx.win, dark, *style->base.background));
            } else if (material) {
                if (hasRuntimePalette) {
                    liveState->bg = RoleBrush("surface.raised", dark);
                } else if (auto acrylic = InAppAcrylic(dark)) {
                    liveState->bg = acrylic;
                } else {
                    liveState->bg = RoleBrush("surface.raised", dark);
                }
                liveState->border = RoleBrush("control.border", dark);
            }
            if (style && style->base.foreground) {
                liveState->fg = media::SolidColorBrush(ColorOf(ctx.win, dark, *style->base.foreground));
            } else {
                liveState->fg = RoleBrush("text.primary", dark);
            }
            liveState->brushesDark = dark;
            liveState->brushesTick = tick;
            liveState->brushesValid = true;
        }
        media::Brush const& activeBg = liveState->bg;
        media::Brush const& activeBorder = liveState->border;
        media::Brush const& activeFg = liveState->fg;
#endif
        if (needStyle) {
            auto look = xaml::Markup::XamlReader::Load(LR"(<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" TargetType="FlyoutPresenter" />)").as<xaml::Style>();
            // The platform's material (acrylic) in the bubble's own appearance:
            // the default style would take it from the window's.
            if (auto themed = PresenterTheme(L"FlyoutPresenter", dark ? "dark" : "light")) look.BasedOn(themed);
            look.Setters().Append(xaml::Setter(xaml::FrameworkElement::RequestedThemeProperty(), winrt::box_value(theme)));
            // Override DefaultFlyoutPresenterStyle's 456 DIP MaxWidth cap and
            // auto horizontal scrollbar on this popover presenter only (leaving
            // PresenterTheme and default padding untouched for all other controls).
            look.Setters().Append(xaml::Setter(xaml::FrameworkElement::MaxWidthProperty(), winrt::box_value(maxW)));
            look.Setters().Append(xaml::Setter(controls::ScrollViewer::HorizontalScrollModeProperty(), winrt::box_value(controls::ScrollMode::Disabled)));
            look.Setters().Append(xaml::Setter(controls::ScrollViewer::HorizontalScrollBarVisibilityProperty(), winrt::box_value(controls::ScrollBarVisibility::Disabled)));
#if BERN_WINUI
            if (style && style->base.background) {
                look.Setters().Append(xaml::Setter(controls::Control::BackgroundProperty(), media::SolidColorBrush(ColorOf(ctx.win, dark, *style->base.background))));
            } else if (material) {
                if (useAcrylic) {
                    look.Setters().Append(xaml::Setter(controls::Control::BackgroundProperty(), media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent())));
                } else if (auto acrylic = InAppAcrylic(dark)) {
                    look.Setters().Append(xaml::Setter(controls::Control::BackgroundProperty(), acrylic));
                }
            }
            if (style && style->base.foreground) look.Setters().Append(xaml::Setter(controls::Control::ForegroundProperty(), media::SolidColorBrush(ColorOf(ctx.win, dark, *style->base.foreground))));
#else
            if (activeBg) look.Setters().Append(xaml::Setter(controls::Control::BackgroundProperty(), activeBg));
            if (activeBorder) look.Setters().Append(xaml::Setter(controls::Control::BorderBrushProperty(), activeBorder));
            if (activeFg) look.Setters().Append(xaml::Setter(controls::Control::ForegroundProperty(), activeFg));
#endif
            popover->cachedStyle = look;
            popover->cachedDark = dark;
            popover->cachedTick = tick;
            popover->cachedMaxWidth = maxW;
            popover->flyout.FlyoutPresenterStyle(look);
        }
        if (popover->content) {
            popover->content.RequestedTheme(theme);
#if BERN_WINUI
            if (needStyle && popover->cachedStyle) {
                // Already-open flyouts must change alongside their window.
                auto node = media::VisualTreeHelper::GetParent(popover->content);
                while (node) {
                    if (auto presenter = node.try_as<controls::FlyoutPresenter>()) {
                        presenter.Style(popover->cachedStyle);
                        break;
                    }
                    node = media::VisualTreeHelper::GetParent(node);
                }
            }
#else
            if (needLiveSync && livePresenter) {
                if (popover->cachedStyle) livePresenter.Style(popover->cachedStyle);
                livePresenter.RequestedTheme(theme);
                if (activeBg) livePresenter.Background(activeBg);
                if (activeBorder) livePresenter.BorderBrush(activeBorder);
                if (activeFg) livePresenter.Foreground(activeFg);
                liveState->presenter = winrt::make_weak(livePresenter);
                liveState->dark = dark;
                liveState->tick = tick;
                liveState->valid = true;
            }
#endif
        }
    };
    if (ctx.win && ctx.win->root) {
        auto root = ctx.win->root;
        auto token = root.ActualThemeChanged([weak, apply
#if !BERN_WINUI
            , liveState
#endif
        ](auto&&, auto&&) {
            if (auto popover = weak.lock()) {
                if (popover->open) apply(true);
                else {
                    popover->cachedStyle = nullptr;
#if !BERN_WINUI
                    liveState->brushesValid = false;
#endif
                }
            }
        });
        Reactive::OnCleanup([root, token] { root.ActualThemeChanged(token); });
    }
    Reactive::Run([weak, apply
#if !BERN_WINUI
        , liveState
#endif
    ] {
        (void)themeTick.Get();
        Reactive::Untrack([&] {
            if (auto popover = weak.lock(); popover && !popover->silenced) {
                if (popover->open) apply(true);
                else {
                    popover->cachedStyle = nullptr;
#if !BERN_WINUI
                    liveState->brushesValid = false;
#endif
                }
            }
            return 0;
        });
    });
    popover->flyout.Opening([weak, content, inner, apply](auto&&, auto&&) {
        if (auto popover = weak.lock(); popover && !popover->silenced) {
            ++popover->generation;
            popover->open = true;
            popover->Mount(content, inner);
            apply(false);
        }
    });
    popover->flyout.Opened([weak, apply](auto&&, auto&&) {
        if (auto popover = weak.lock(); popover && !popover->silenced) {
            popover->open = true;
            apply(false);
        }
        Snapshot::Schedule();
    });
    popover->flyout.Closing([weak](auto&&, controls::Primitives::FlyoutBaseClosingEventArgs const& args) {
        if (args.Cancel()) return;
        if (auto popover = weak.lock()) popover->open = false;
    });
    popover->flyout.Closed([weak, win = ctx.win, alive = ctx.win ? std::weak_ptr<bool>(ctx.win->life) : std::weak_ptr<bool>()](auto&&, auto&&) {
        if (auto popover = weak.lock()) {
            popover->open = false;
            uint64_t gen = popover->generation;
            // After the closing animation has used the content; guard against
            // rapid reopen incrementing `generation` before this post runs.
            Host::Post([weak, gen] {
                if (auto popover = weak.lock(); popover && !popover->open && popover->generation == gen) popover->Unmount();
            });
        }
#if BERN_WINUI
        if (win && !alive.expired()) RestoreWindowedPopupImeFocus(win);
#endif
        Snapshot::Schedule();
    });
    Reactive::OnImmediateCleanup([popover, win = ctx.win, alive = ctx.win ? std::weak_ptr<bool>(ctx.win->life) : std::weak_ptr<bool>()] {
        popover->silenced = true;
        if (popover->owner) popover->owner->Silence();
        popover->flyout.Hide();
#if BERN_WINUI
        if (win && !alive.expired()) RestoreWindowedPopupImeFocus(win);
#endif
    });
    Reactive::OnCleanup([popover] {
        popover->Unmount();
    });
    return popover;
}

struct PopoverButtonProps {
    char const* id = "";
    Str label;
    char const* icon = nullptr;
    std::optional<Field> presented;
    bool windowTheme = false;
    StyleDef const* style = nullptr;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    /// `prominence: plain`: words without a background, as a plain button.
    bool plain = false;
    /// `font_size`: the size of the icon.
    std::optional<double> iconSize;
    /// `shape: capsule` / `height`: sizes the trigger button like `Menu` and `IconButton`.
    std::optional<ControlShape> shape;
    /// `placement`: `above` or `below` the button; else where Windows puts it.
    char const* placement = nullptr;
};

/// A button that shows its children in a popover, such as a volume slider.
/// The children mount while the popover shows. `presented` follows the
/// popover and opens or closes it; external entries open it with
/// `activate`.
inline void PopoverButton(Parent const& p, Ctx const& ctx, PopoverButtonProps props, Build const& content) {
    controls::Button button;
    auto text = Bound(ctx, props.label);
    if (props.icon) {
        // As an `IconButton`: the icon with 10 on each side, `height` × `height`,
        // or Windows title-bar caption-button geometry when sitting beside the
        // window's caption buttons, with no background until pointed at.
        double size = props.iconSize.value_or(ctx.inTitleBar ? kTitleBarIconSize : 16);
        xaml::FrameworkElement glyph = ctx.shadows.empty()
            ? xaml::FrameworkElement(Icons::Icon(props.icon, size))
            : Icons::Shadowed(ctx, props.icon, size, ctx.shadows, ctx.foreground ? *ctx.foreground : Paint{"icon.primary"});
        button.Content(glyph);
        Styles::MakeSubtle(button);
        button.BorderThickness(xaml::Thickness{0, 0, 0, 0});
        auto square = [button](double d) {
            double side = (std::max)(0.0, d);
            button.Width(side);
            button.Height(side);
            button.MinWidth(0);
            button.MinHeight(0);
            button.Padding(xaml::Thickness{0, 0, 0, 0});
        };
        if (props.shape && props.shape->height.Given()) {
            BindLen(ctx, props.shape->height, nullptr, square);
        } else if (ctx.inTitleBar) {
            button.Width(kTitleBarButtonWidth);
            button.MinWidth(0);
            button.MinHeight(0);
            button.Padding(xaml::Thickness{0, 0, 0, 0});
            button.CornerRadius(xaml::CornerRadius{0, 0, 0, 0});
            Reactive::Run([button, win = ctx.win] { button.Height(CaptionHeight(win)); });
        } else {
            square(size + 20);
        }
    } else {
        button.Content(TextOf(text));
        if (props.plain) {
            Styles::MakeSubtle(button);
            button.BorderThickness(xaml::Thickness{0, 0, 0, 0});
        }
        ShapeControl(ctx, button, props.shape);
    }
    if (text)
        Reactive::Run([button, text, hasTooltip = ctx.hasTooltip] {
            auto name = text();
            if (!hasTooltip) SetToolTip(button, winrt::box_value(name));
            xaml::Automation::AutomationProperties::SetName(button, name);
        });
    auto popover = MakePopover(ctx, content, props.windowTheme, props.style);
    PlaceFlyout(popover->flyout, props.placement);
    button.Flyout(popover->flyout);
    auto model = ModelOf(ctx, props.presented, nullptr, props.current, props.change);
    if (model.read) {
        struct Presentation {
            bool live = true;
            winrt::event_token loadedToken{};
            winrt::event_token openedToken{};
            winrt::event_token closingToken{};
            winrt::event_token closedToken{};
        };
        auto pres = std::make_shared<Presentation>();
        auto weak = winrt::make_weak(button);
        auto cancelLoaded = [pres](xaml::FrameworkElement const& btn) {
            if (btn && pres->loadedToken.value) {
                btn.Loaded(pres->loadedToken);
                pres->loadedToken = {};
            }
        };
        pres->openedToken = popover->flyout.Opened([pres, model, popover](auto&&, auto&&) {
            if (!pres->live || popover->silenced) return;
            if (model.peek() != Value::Bool(true)) model.write(Value::Bool(true));
        });
        pres->closingToken = popover->flyout.Closing([pres, model, popover](auto&&, controls::Primitives::FlyoutBaseClosingEventArgs const& args) {
            if (!pres->live || popover->silenced) return;
            if (!args.Cancel() && model.peek() != Value::Bool(false)) model.write(Value::Bool(false));
        });
        pres->closedToken = popover->flyout.Closed([pres, model, popover](auto&&, auto&&) {
            if (!pres->live || popover->silenced) return;
            if (!popover->open && model.peek() != Value::Bool(false)) model.write(Value::Bool(false));
        });
        Reactive::OnImmediateCleanup([pres, popover, weak, cancelLoaded] {
            pres->live = false;
            if (auto btn = weak.get()) cancelLoaded(btn);
            if (pres->openedToken.value) { popover->flyout.Opened(pres->openedToken); pres->openedToken = {}; }
            if (pres->closingToken.value) { popover->flyout.Closing(pres->closingToken); pres->closingToken = {}; }
            if (pres->closedToken.value) { popover->flyout.Closed(pres->closedToken); pres->closedToken = {}; }
        });
        Reactive::Run([pres, model, popover, weak, cancelLoaded] {
            bool want = model.read() == Value::Bool(true);
            Reactive::Untrack([&] {
                if (!pres->live || popover->silenced) return 0;
                auto button = weak.get();
                if (!button) return 0;
                // Presented from the start: open once the button is shown.
                if (want && !popover->open) {
                    if (button.IsLoaded()) {
                        cancelLoaded(button);
                        popover->flyout.ShowAt(button);
                    } else if (!pres->loadedToken.value) {
                        pres->loadedToken = button.Loaded([pres, model, popover, cancelLoaded](IInspectable const& sender, auto&&) {
                            auto btn = sender.try_as<xaml::FrameworkElement>();
                            cancelLoaded(btn);
                            if (!pres->live || popover->silenced || popover->open || !btn || !btn.IsLoaded()) return;
                            if (model.peek() == Value::Bool(true)) popover->flyout.ShowAt(btn);
                        });
                    }
                } else if (!want) {
                    cancelLoaded(button);
                    if (popover->open) popover->flyout.Hide();
                }
                return 0;
            });
        });
    }
    Controls::Register(ctx, props.id, "popover_button", text, nullptr,
        Actions{.activate = [popover, weak = winrt::make_weak(button)] {
                    if (popover->silenced) return;
                    if (auto button = weak.get()) popover->flyout.ShowAt(button);
                },
            .value = [popover] { return std::optional<std::string>(popover->open ? "open" : "closed"); }});
    KeepWidth(button);
    if (p.isList && !ctx.toolbar) p.Add(Card(button));
    else p.Add(button);
}

struct SplitButtonProps {
    char const* id = "";
    Str label;
    char const* icon = nullptr;
    std::optional<Field> field;
    /// Runs after the draft changed.
    Act then;
    /// `checked:`: engine state the toggle shows; a change runs `change`
    /// with the new value.
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    Str more;
    std::optional<ControlShape> shape;
};

/// A toggle linked with a part that shows `content` in a popover, such as
/// the settings of what it turns on: the toggle split button of Windows.
/// External entries turn it on or off with `set_bool` and open the popover
/// with `activate`.
inline void SplitButton(Parent const& p, Ctx const& ctx, SplitButtonProps props, Build const& content) {
    auto model = ModelOf(ctx, props.field, props.then, props.current, props.change);
    if (!model.read) return;
    controls::ToggleSplitButton button;
    auto text = Bound(ctx, props.label);
    // Its icon and label, as the design shows it; a toolbar's icon alone.
    if (props.icon && ctx.toolbar) button.Content(Icons::Icon(props.icon));
    else button.Content(Content(text, props.icon));
    if (text)
        Reactive::Run([button, text, hasTooltip = ctx.hasTooltip] {
            auto name = text();
            if (!hasTooltip) SetToolTip(button, winrt::box_value(name));
            xaml::Automation::AutomationProperties::SetName(button, name);
        });
    auto updating = std::make_shared<bool>(false);
    Reactive::Run([button, model, updating] {
        bool on = model.read() == Value::Bool(true);
        if (button.IsChecked() != on) {
            *updating = true;
            button.IsChecked(on);
            *updating = false;
        }
    });
    button.IsCheckedChanged([updating, model](controls::ToggleSplitButton const& sender, auto&&) {
        if (!*updating) model.write(Value::Bool(sender.IsChecked()));
    });
    ShapeControl(ctx, button, props.shape);
    auto popover = MakePopover(ctx, content);
    button.Flyout(popover->flyout);
    // The part that opens the popover is named for screen readers.
    auto more = Bound(ctx, props.more);
    button.Loaded([more, weak = winrt::make_weak(button)](auto&&, auto&&) {
        auto button = weak.get();
        if (!button) return;
        auto part = TemplatePart(button, L"SecondaryButton");
        if (!part) return;
        if (more) Reactive::Run([part, more] { xaml::Automation::AutomationProperties::SetName(part, more()); });
        else xaml::Automation::AutomationProperties::SetName(part, bern::Text::Tr("bern.split.more"));
    });
    Controls::Register(ctx, props.id, "split_button", text, nullptr,
        Actions{.activate = [popover, weak = winrt::make_weak(button)] {
                    if (auto button = weak.get()) popover->flyout.ShowAt(button);
                },
            .setBool = [model](bool on) { model.write(Value::Bool(on)); },
            .value = [model] { return std::optional<std::string>(model.peek() == Value::Bool(true) ? "true" : "false"); }});
    KeepWidth(button);
    if (p.isList && !ctx.toolbar) p.Add(Card(button));
    else p.Add(button);
}

// ---------------------------------------------------------------------------
// Notices

struct ToastProps {
    Str content;
    char const* icon = nullptr;
    Get key;
    std::optional<double> duration;
    Motion const* motion = nullptr;
};

/// A short notice that shows when it appears or `key` changes and hides
/// itself after `duration` seconds, read out politely: a floating frosted
/// acrylic notice where it stands.
inline void Toast(Parent const& p, Ctx const& ctx, ToastProps props) {
    controls::Grid place;
    place.HorizontalAlignment(xaml::HorizontalAlignment::Center);
    place.Margin(xaml::Thickness{12, 0, 12, 16});
    place.IsHitTestVisible(false);
    p.Add(place);
    auto shown = std::make_shared<xaml::UIElement>(nullptr);
    auto hide = [shown, place] {
        auto node = *shown;
        *shown = nullptr;
        if (!node) return;
        static Motion const away{0.25, 1};
        LayerTo(node, "enter", 0, 16, 1, 1, 0, Reduced() ? nullptr : &away, [place, node] {
            uint32_t index;
            if (place.Children().IndexOf(node, index)) place.Children().RemoveAt(index);
        });
    };
    auto generation = std::make_shared<int64_t>(0);
    auto content = props.content;
    auto key = props.key;
    double duration = props.duration.value_or(3);
    auto motion = props.motion;
    std::string icon = props.icon ? props.icon : "";
    // The notice shows again only for a new key or text: the getters read
    // the engine state they are part of, which changes far more often.
    auto last = std::make_shared<std::optional<std::pair<Value, winrt::hstring>>>();
    Reactive::Run([ctx, content, key, shown, place, hide, generation, duration, motion, icon, last] {
        auto now = key ? key(ctx) : Value();
        auto text = content ? content(ctx) : winrt::hstring();
        if (*last && (*last)->first == now && (*last)->second == text) return;
        *last = std::pair{now, text};
        Reactive::Untrack([&] {
            if (*shown) {
                uint32_t index;
                if (place.Children().IndexOf(*shown, index)) place.Children().RemoveAt(index);
            }
            constexpr double kToastCorner = kWinUI ? 8.0 : 4.0;
            controls::Border notice;
            notice.CornerRadius(xaml::CornerRadius{kToastCorner, kToastCorner, kToastCorner, kToastCorner});
            notice.Padding(xaml::Thickness{16, 10, 16, 10});
            notice.BorderThickness(xaml::Thickness{1, 1, 1, 1});
            notice.IsHitTestVisible(false);
            if (!ctx.appearance.empty())
                notice.RequestedTheme(ctx.appearance == "dark" ? xaml::ElementTheme::Dark : xaml::ElementTheme::Light);
            if (auto style = Styles::Themed(L"Border", {
                    {L"Background", kWinUI ? L"AcrylicInAppFillColorDefaultBrush" : L"SystemControlAcrylicElementBrush"},
                    {L"BorderBrush", kWinUI ? L"SurfaceStrokeColorFlyoutBrush" : L"SystemControlTransientBorderBrush"},
                }))
                notice.Style(style);
            controls::StackPanel row;
            row.Orientation(controls::Orientation::Horizontal);
            row.Spacing(8);
            row.VerticalAlignment(xaml::VerticalAlignment::Center);
            if (!icon.empty()) {
                auto glyph = Icons::Icon(icon, 16);
                glyph.VerticalAlignment(xaml::VerticalAlignment::Center);
                row.Children().Append(glyph);
            }
            controls::TextBlock label;
            if (auto textStyle = Styles::TextStyle("body")) label.Style(textStyle);
            label.Text(text);
            label.TextWrapping(xaml::TextWrapping::Wrap);
            label.VerticalAlignment(xaml::VerticalAlignment::Center);
            row.Children().Append(label);
            notice.Child(row);
            notice.HorizontalAlignment(xaml::HorizontalAlignment::Center);
            notice.VerticalAlignment(xaml::VerticalAlignment::Center);
            xaml::Automation::AutomationProperties::SetLiveSetting(notice, xaml::Automation::Peers::AutomationLiveSetting::Polite);
            xaml::Automation::AutomationProperties::SetName(notice, text);
            auto wrapper = Wrap(notice);
            wrapper.IsHitTestVisible(false);
            auto shadow = std::make_shared<ShadowImage>();
            shadow->radius = 12;
            shadow->y = 4;
            shadow->opacity = 0.16;
            shadow->corner = kToastCorner;
            wrapper.Children().InsertAt(0, shadow->host);
            notice.SizeChanged([shadow, weak = winrt::make_weak(notice)](auto&&, xaml::SizeChangedEventArgs const& args) {
                auto border = weak.get();
                if (!border) return;
                shadow->width = args.NewSize().Width;
                shadow->height = args.NewSize().Height;
                shadow->scale = ScaleOf(border);
                shadow->Draw();
            });
            place.Children().Append(wrapper);
            *shown = wrapper;
            LayerSet(wrapper, "enter", 0, 24, 1, 1, 0);
            LayerTo(wrapper, "enter", 0, 0, 1, 1, 1, motion);
            if (auto peer = xaml::Automation::Peers::FrameworkElementAutomationPeer::FromElement(notice))
                peer.RaiseAutomationEvent(xaml::Automation::Peers::AutomationEvents::LiveRegionChanged);
            auto mine = ++*generation;
            Host::After(std::chrono::milliseconds(static_cast<int64_t>(duration * 1000)), [generation, mine, hide] {
                if (*generation == mine) hide();
            });
            return 0;
        });
    });
    Reactive::OnCleanup([generation] { ++*generation; });
}

// ---------------------------------------------------------------------------
// The inspector

struct InspectorProps {
    std::optional<Field> presented;
    std::optional<double> width;
};

/// A side panel at the trailing edge of the container it stands in, shown
/// while `presented`: a split view's pane that pushes the container's other
/// content aside, sliding in and out.
inline void Inspector(Parent const& p, Ctx const& ctx, InspectorProps props, Build const& content, Build const& inspector) {
    controls::SplitView split;
    split.PanePlacement(controls::SplitViewPanePlacement::Right);
    split.DisplayMode(controls::SplitViewDisplayMode::Inline);
    split.OpenPaneLength(props.width.value_or(280));
    MarkFill(split);
    auto main = MakeFlex();
    MarkFill(main);
    content(Parent::Of(main), ctx);
    split.Content(main);
    auto pane = MakeFlex(false, 12, xaml::Thickness{16, 16, 16, 16});
    controls::ScrollViewer scroller;
    scroller.Content(pane);
    scroller.HorizontalScrollBarVisibility(controls::ScrollBarVisibility::Disabled);
    inspector(Parent::Aligned(pane, xaml::HorizontalAlignment::Stretch, std::nullopt), ctx);
    split.Pane(scroller);
    if (auto style = Styles::Themed(L"SplitView", {{L"PaneBackground", kWinUI ? L"LayerFillColorDefaultBrush" : L"SystemControlBackgroundChromeMediumLowBrush"}}))
        split.Style(style);
    if (props.presented) {
        auto field = *props.presented;
        auto updating = std::make_shared<bool>(false);
        Reactive::Run([split, ctx, field, updating] {
            bool open = ctx.Read(field) == Value::Bool(true);
            if (split.IsPaneOpen() != open) {
                *updating = true;
                split.IsPaneOpen(open);
                *updating = false;
            }
        });
        split.PaneClosed([ctx, field, updating](auto&&, auto&&) {
            if (!*updating) SetDraft(ctx, field, Value::Bool(false));
        });
    }
    p.Add(split);
}

// ---------------------------------------------------------------------------
// Drop areas and gestures

/// The one child of a gesture or drop area, in a panel that fills the way
/// the child does.
inline controls::Grid Area(Ctx const& ctx, Build const& content) {
    controls::Grid area;
    auto inner = MakeFlex();
    content(Parent::Of(inner), ctx);
    area.Children().Append(inner);
    SetRole(area, L"bern-wrap");
    // The whole area takes the pointer, not only what it shows.
    area.Background(media::SolidColorBrush(winrt::Windows::UI::Color{0, 0, 0, 0}));
    return area;
}

struct DropProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    char const* files = nullptr;
    std::optional<Field> over;
    bool opens = false;
    Act action;
};

/// Take the first dropped file of `files`, once the drag says which.
inline winrt::fire_and_forget TakeDrop(winrt::Windows::ApplicationModel::DataTransfer::DataPackageView view, xaml::DragOperationDeferral deferral,
    std::function<void(std::string const&)> give, char const* files) {
    winrt::apartment_context ui;
    try {
        auto items = co_await view.GetStorageItemsAsync();
        co_await ui;
        for (auto const& item : items) {
            auto url = Host::FileUrl(std::wstring(item.Path()));
            if (!url.empty() && Accepts(url, files)) {
                give(url);
                break;
            }
        }
    } catch (winrt::hresult_error const& error) {
        Report("drop: " + Utf8(error.message()));
    }
    deferral.Complete();
}

/// Its content accepts a file dragged onto it: while one of `files` is
/// over it `over` is true; dropping stores the file in `field` and runs the
/// action. With `opens`, files the system opens the application with
/// arrive here too.
inline void Drop(Parent const& p, Ctx const& ctx, DropProps props, Build const& content) {
    if (!props.field) return;
    auto field = *props.field;
    auto area = Area(ctx, content);
    area.AllowDrop(true);
    auto run = Run(ctx, props.action);
    auto files = props.files;
    std::function<void(std::string const&)> give = [ctx, field, run](std::string const& url) {
        GiveFile(ctx, field, url);
        if (run) run();
    };
    auto over = props.over;
    auto setOver = [ctx, over](bool value) {
        if (over) SetDraft(ctx, *over, Value::Bool(value));
    };
    using namespace winrt::Windows::ApplicationModel::DataTransfer;
    area.DragEnter([setOver](auto&&, xaml::DragEventArgs const& args) {
        if (!args.DataView().Contains(StandardDataFormats::StorageItems())) return;
        args.AcceptedOperation(DataPackageOperation::Copy);
        setOver(true);
    });
    area.DragOver([](auto&&, xaml::DragEventArgs const& args) {
        if (args.DataView().Contains(StandardDataFormats::StorageItems())) args.AcceptedOperation(DataPackageOperation::Copy);
    });
    area.DragLeave([setOver](auto&&, auto&&) { setOver(false); });
    area.Drop([setOver, give, files](auto&&, xaml::DragEventArgs const& args) {
        setOver(false);
        auto view = args.DataView();
        if (!view.Contains(StandardDataFormats::StorageItems())) return;
        TakeDrop(view, args.GetDeferral(), give, files);
    });
    auto text = Bound(ctx, props.label);
    BindName(area, text);
    if (props.opens) {
        // Files opened with the application: those it started with, then
        // those later launches hand over.
        auto take = [give, files](std::vector<std::string> const& urls) {
            for (auto const& url : urls)
                if (Accepts(url, files)) {
                    give(url);
                    return true;
                }
            return false;
        };
        if (!Host::openedFiles.empty()) {
            auto urls = Host::openedFiles;
            Host::openedFiles.clear();
            Host::Post([take, urls] { take(urls); });
        }
        auto previous = Host::onOpen;
        Host::onOpen = [take, previous](std::vector<std::string> const& urls) {
            if (take(urls)) Host::openedFiles.clear();
            else if (previous) previous(urls);
        };
        Reactive::OnImmediateCleanup([previous] { Host::onOpen = previous; });
    }
    Controls::Register(ctx, props.id, "drop", text, nullptr,
        Actions{.value = [ctx, field] { return R::Url(ctx.Peek(field)); }, .setFile = give, .files = files ? files : "any"});
    p.Add(area);
}

/// Files the system opens the application with go to the engine when
/// `[[app.opens]]` declares them and no drop area takes them first: those
/// it started with, then those later launches hand over.
inline void OpenFilesInEngine() {
    auto take = [](std::vector<std::string> const& urls) {
        for (auto const& url : urls)
            if (Accepts(url, app->catalog.opens.c_str()))
                bern_files_opened(reinterpret_cast<uint8_t const*>(url.data()), url.size());
    };
    Host::onOpen = [take](std::vector<std::string> const& urls) {
        take(urls);
        Host::openedFiles.clear();
    };
    Host::Post([take] {
        auto urls = Host::openedFiles;
        Host::openedFiles.clear();
        take(urls);
    });
}

// Desktop XAML has no reversible per-host brightness override. This only
// describes the scoped API: it does not claim Windows cannot adjust monitors.
// Do not change global gamma/WMI settings or write the requested value.
inline void ScreenBrightness(Ctx const& ctx, Field available) {
    SetDraft(ctx, available, Value::Bool(false));
    Reactive::OnImmediateCleanup([ctx, available] { SetDraft(ctx, available, Value::Bool(false)); });
}

struct GestureProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    double min = 0, max = 1;
    char const* axis = nullptr;
    std::optional<double> distance;
    bool track = false;
    Act action;
    bool continuous = false;
    std::optional<Field> active;
    Act onCommit;
};

/// Pinching the content — two fingers, or a touchpad pinch, which arrives
/// as a wheel with Control — scales `field` within `min` and `max`; the
/// action runs when the gesture ends.
inline void Pinch(Parent const& p, Ctx const& ctx, GestureProps props, Build const& content) {
    if (!props.field) return;
    auto field = *props.field;
    auto area = Area(ctx, content);
    double low = props.min, high = props.max;
    auto run = Run(ctx, props.action);
    auto set = [ctx, field, low, high](double value) { SetDraft(ctx, field, Value::Float((std::clamp)(value, low, high))); };
    auto settle = std::make_shared<int64_t>(0);
    area.AddHandler(xaml::UIElement::PointerWheelChangedEvent(), winrt::box_value(xaml::Input::PointerEventHandler([ctx, field, set, run, settle](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const& args) {
        // A touchpad pinch arrives as a wheel with Control, which the key
        // state shows even where the event's modifiers do not.
        bool control = (args.KeyModifiers() & winrt::Windows::System::VirtualKeyModifiers::Control) == winrt::Windows::System::VirtualKeyModifiers::Control ||
            GetKeyState(VK_CONTROL) < 0;
        if (!control) return;
        auto delta = args.GetCurrentPoint(sender.as<xaml::UIElement>()).Properties().MouseWheelDelta();
        set(R::AsDouble(ctx.Peek(field)) * std::exp(delta / 120.0 * 0.1));
        args.Handled(true);
        auto mine = ++*settle;
        Host::After(std::chrono::milliseconds(200), [settle, mine, run] {
            if (*settle == mine && run) run();
        });
    })), true);
    area.ManipulationMode(xaml::Input::ManipulationModes::Scale);
    auto start = std::make_shared<double>(0);
    area.ManipulationStarted([start, ctx, field](auto&&, auto&&) { *start = R::AsDouble(ctx.Peek(field)); });
    area.ManipulationDelta([start, set](auto&&, xaml::Input::ManipulationDeltaRoutedEventArgs const& args) {
        set(*start * args.Cumulative().Scale);
    });
    area.ManipulationCompleted([run](auto&&, auto&&) {
        if (run) run();
    });
    auto text = Bound(ctx, props.label);
    BindName(area, text);
    Controls::Register(ctx, props.id, "pinch", text, nullptr,
        Actions{.setNumber = [set, run](double value) {
                    set(value);
                    if (run) run();
                },
            .value = [ctx, field] { return std::optional<std::string>(R::Number(R::AsDouble(ctx.Peek(field)))); }});
    p.Add(area);
}

/// Dragging over the content along `axis` moves `field` through its range
/// over `distance` units (up and right increase it); the action runs when
/// the pointer lifts.
// Revoke only native button captures when a drag wins. This handles both
// Button { Swipe { ... } } and Swipe { Button { ... } } without intercepting
// ordinary clicks or altering buttons that have no DoubleTap.
inline void CancelButtonCaptures(xaml::UIElement const& area) {
    auto revoke = [](xaml::DependencyObject const& node) {
        if (auto button = node.try_as<controls::Button>()) button.ReleasePointerCaptures();
    };
    std::function<void(xaml::DependencyObject const&)> descendants = [&](auto const& node) {
        revoke(node);
        for (int i = 0, n = xaml::Media::VisualTreeHelper::GetChildrenCount(node); i < n; ++i)
            descendants(xaml::Media::VisualTreeHelper::GetChild(node, i));
    };
    descendants(area);
    for (auto node = xaml::Media::VisualTreeHelper::GetParent(area); node; node = xaml::Media::VisualTreeHelper::GetParent(node)) revoke(node);
}

inline void Swipe(Parent const& p, Ctx const& ctx, GestureProps props, Build const& content) {
    if (!props.field) return;
    auto field = *props.field;
    auto area = Area(ctx, content);
    double low = props.min, high = props.max;
    bool vertical = !props.axis || std::string_view(props.axis) == "vertical";
    double reach = props.distance.value_or(300);
    bool track = props.track;
    auto run = Run(ctx, props.action);
    auto commit = Run(ctx, props.onCommit);
    auto set = [ctx, field, low, high](double value) { SetDraft(ctx, field, Value::Float((std::clamp)(value, low, high))); };
    // XAML may deliver Unloaded after the window has released its session.
    // A live view being removed still clears the drag flag on its owner.
    std::weak_ptr<bool> owner = ctx.win ? ctx.win->life : std::weak_ptr<bool>{};
    auto active = [ctx, field = props.active, owner](bool value) {
        if (field && !owner.expired() && !ctx.win->closed && !ctx.win->hiddenReusable)
            SetDraft(ctx, *field, Value::Bool(value));
    };
    active(false);
    auto drag = std::make_shared<SwipeDrag>();
    auto live = std::make_shared<bool>(true);
    auto weak = winrt::make_weak(area);
    auto cancel = [drag, active, weak] {
        bool captured = drag->moving;
        drag->Cancel();
        active(false);
        if (captured) if (auto element = weak.get()) element.ReleasePointerCaptures();
    };
    using PointerHandler = xaml::Input::PointerEventHandler;
    auto move = [drag, live, weak, vertical, reach, track, set, low, high, active, run, continuous = props.continuous, cancel](xaml::Input::PointerRoutedEventArgs const& args) {
        if (!*live || !drag->down || args.Pointer().PointerId() != drag->pointer) return;
        auto element = weak.get();
        if (!element) { cancel(); return; }
        auto at = args.GetCurrentPoint(element).Position();
        if (track) {
            auto value = drag->MoveTrack(at.X, at.Y, element.ActualWidth(), element.ActualHeight(), vertical, low, high);
            args.Handled(true);
            if (value && *live) {
                set(*value);
                if (continuous && *live && run) run();
            }
            return;
        }
        bool wasMoving = drag->moving;
        auto value = drag->Move(at.X, at.Y, vertical, GestureMetric(element, vertical ? SM_CYDRAG : SM_CXDRAG), reach, low, high);
        if (drag->moving && !wasMoving) {
            CancelButtonCaptures(element);
            if (!element.CapturePointer(args.Pointer())) { cancel(); return; }
            active(true);
        }
        if (!drag->moving) return;
        args.Handled(true);
        if (value && *live) {
            set(*value);
            if (continuous && *live && run) run();
        }
    };
    auto end = [drag, live, weak, move, active, run, commit, continuous = props.continuous](xaml::Input::PointerRoutedEventArgs const& args) {
        if (!*live || !drag->down || args.Pointer().PointerId() != drag->pointer) return;
        FinishSwipe(continuous,
            [&] {
                move(args); // final value and continuous action, still active
                bool moved = drag->End();
                if (moved) args.Handled(true);
                return moved;
            },
            [&] { if (run) run(); },
            [&] { if (commit) commit(); },
            [&] {
                drag->Cancel();
                active(false);
                if (auto element = weak.get()) element.ReleasePointerCapture(args.Pointer());
            });
    };
    area.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(PointerHandler([drag, live, ctx, field, track, vertical, low, high, set, run, continuous = props.continuous, active, cancel](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const& args) {
        if (!*live || drag->down) return;
        auto element = sender.as<xaml::FrameworkElement>();
        auto point = args.GetCurrentPoint(element);
        if (!point.Properties().IsLeftButtonPressed()) return;
        if (track) {
            CancelButtonCaptures(element);
            if (!element.CapturePointer(args.Pointer())) { cancel(); return; }
            // GetCurrentPoint(element) already mirrors X in RTL layouts.
            double value = drag->BeginTrack(
                args.Pointer().PointerId(),
                point.Position().X,
                point.Position().Y,
                element.ActualWidth(),
                element.ActualHeight(),
                vertical,
                low,
                high);
            args.Handled(true);
            active(true);
            if (*live) {
                set(value);
                if (continuous && *live && run) run();
            }
            return;
        }
        drag->Begin(args.Pointer().PointerId(), point.Position().X, point.Position().Y, R::AsDouble(ctx.Peek(field)));
        active(false);
    })), true);
    area.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(PointerHandler([end](auto&&, auto const& args) { end(args); })), true);
    area.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(PointerHandler([drag, cancel](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        if (drag->down && args.Pointer().PointerId() == drag->pointer) cancel();
    })), true);
    area.PointerCaptureLost([drag, cancel, weak](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        // A descendant button losing its old capture is expected on claim.
        auto element = weak.get();
        if (element && args.OriginalSource() == element && drag->down && args.Pointer().PointerId() == drag->pointer) cancel();
    });
    // A containing native Button initially owns pointer capture. Observe the
    // root's handled moves until the axis wins; then capture on the Swipe so
    // it keeps receiving events outside its bounds. Per-control move handlers
    // alone never see a pointer captured by an ancestor Button.
    struct RootEvents {
        winrt::weak_ref<xaml::UIElement> root;
        PointerHandler moved{nullptr}, released{nullptr}, canceled{nullptr};
        void Detach() {
            if (auto element = root.get()) {
                element.RemoveHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(moved));
                element.RemoveHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(released));
                element.RemoveHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(canceled));
            }
            root = {};
        }
    };
    auto events = std::make_shared<RootEvents>();
    events->moved = PointerHandler([move](auto&&, auto const& args) { move(args); });
    events->released = PointerHandler([end](auto&&, auto const& args) { end(args); });
    events->canceled = PointerHandler([drag, cancel](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        if (drag->down && args.Pointer().PointerId() == drag->pointer) cancel();
    });
    area.Loaded([events, weak, live](auto&&, auto&&) {
        if (!*live) return;
        events->Detach();
        auto element = weak.get();
        if (!element || !element.XamlRoot()) return;
        auto root = element.XamlRoot().Content();
        events->root = winrt::make_weak(root);
        root.AddHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(events->moved), true);
        root.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(events->released), true);
        root.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(events->canceled), true);
    });
    area.Unloaded([events, cancel, live](auto&&, auto&&) {
        if (!*live) return; // OnCleanup has already detached and canceled.
        events->Detach();
        cancel();
    });
    Reactive::OnCleanup([events, cancel, live] { *live = false; events->Detach(); cancel(); });
    auto text = Bound(ctx, props.label);
    BindName(area, text);
    Controls::Register(ctx, props.id, "swipe", text, nullptr,
        Actions{.setNumber = [set, run, commit](double value) {
                    set(value);
                    if (run) run();
                    if (commit) commit();
                },
            .value = [ctx, field] { return std::optional<std::string>(R::Number(R::AsDouble(ctx.Peek(field)))); }});
    p.Add(area);
}

}
