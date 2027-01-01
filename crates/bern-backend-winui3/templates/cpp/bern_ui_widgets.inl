// Bern runtime for Windows, XAML part 4 of 7: standard controls and
// containers. Inside a form section each control is a card row, as Windows
// Settings lays them out; elsewhere it is the plain control.
// Generated build input; do not edit.

namespace B {

inline bool& TooltipsEnabledFlag() {
    static bool enabled = true;
    return enabled;
}

struct TooltipBinding {
    winrt::weak_ref<xaml::DependencyObject> element;
    IInspectable value;
};

inline std::vector<TooltipBinding>& TooltipBindings() {
    static auto* bindings = new std::vector<TooltipBinding>();
    return *bindings;
}

inline void RefreshTooltip(xaml::DependencyObject const& element, IInspectable const& value, bool enabled) {
    if (enabled) {
        controls::ToolTipService::SetToolTip(element, value);
    } else {
        if (auto tip = value.try_as<controls::ToolTip>()) {
            tip.IsOpen(false);
        }
        controls::ToolTipService::SetToolTip(element, nullptr);
    }
}

inline void SetTooltipsEnabled(bool enabled) {
    bool& flag = TooltipsEnabledFlag();
    if (flag == enabled) return;
    flag = enabled;
    auto& bindings = TooltipBindings();
    for (auto it = bindings.begin(); it != bindings.end();) {
        if (auto element = it->element.get()) {
            RefreshTooltip(element, it->value, enabled);
            ++it;
        } else {
            it = bindings.erase(it);
        }
    }
}

inline bool TooltipsEnabled() {
    return TooltipsEnabledFlag();
}

inline void UnregisterToolTip(xaml::DependencyObject const& element) {
    if (!element) return;
    auto& bindings = TooltipBindings();
    for (auto it = bindings.begin(); it != bindings.end();) {
        if (auto existing = it->element.get()) {
            if (winrt::get_abi(existing) == winrt::get_abi(element)) {
                if (auto tip = it->value.try_as<controls::ToolTip>()) {
                    tip.IsOpen(false);
                }
                it = bindings.erase(it);
            } else {
                ++it;
            }
        } else {
            it = bindings.erase(it);
        }
    }
    controls::ToolTipService::SetToolTip(element, nullptr);
}

template <typename T>
inline void SetToolTip(xaml::DependencyObject const& element, T const& value) {
    IInspectable object = value;
    if (!element) return;
    auto& bindings = TooltipBindings();
    bool found = false;
    for (auto it = bindings.begin(); it != bindings.end();) {
        if (auto existing = it->element.get()) {
            if (winrt::get_abi(existing) == winrt::get_abi(element)) {
                it->value = object;
                found = true;
                ++it;
            } else {
                ++it;
            }
        } else {
            it = bindings.erase(it);
        }
    }
    if (!found) bindings.push_back(TooltipBinding{winrt::make_weak(element), object});
    if (TooltipsEnabled()) {
        controls::ToolTipService::SetToolTip(element, object);
    } else {
        if (auto tip = object.try_as<controls::ToolTip>()) tip.IsOpen(false);
        controls::ToolTipService::SetToolTip(element, nullptr);
    }
}

/// `shape: capsule` and `height` of a system control. Fluent 2 has no
/// capsule buttons, so a capsule keeps the control's own corners and
/// takes the height.
struct ControlShape {
    bool capsule = false;
    Len height;
};

/// A rounded Composition clip on `element`, its radius from `radius` for
/// the element's size each time that changes; returns the geometry, whose
/// radius may also be set later.
inline composition::CompositionRoundedRectangleGeometry RoundedClip(xaml::FrameworkElement const& element, std::function<float(float, float)> radius) {
    auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(element);
    auto compositor = visual.Compositor();
    auto geometry = compositor.CreateRoundedRectangleGeometry();
    visual.Clip(compositor.CreateGeometricClip(geometry));
    // The size it has already, until it changes.
    float w0 = static_cast<float>(element.ActualWidth()), h0 = static_cast<float>(element.ActualHeight());
    geometry.Size(float2{w0, h0});
    if (radius) {
        float r = (std::max)(0.0f, (std::min)({radius(w0, h0), w0 / 2, h0 / 2}));
        geometry.CornerRadius(float2{r, r});
    }
    element.SizeChanged([geometry, radius](auto&&, xaml::SizeChangedEventArgs const& args) {
        float w = args.NewSize().Width, h = args.NewSize().Height;
        geometry.Size(float2{w, h});
        if (radius) {
            float r = (std::max)(0.0f, (std::min)({radius(w, h), w / 2, h / 2}));
            geometry.CornerRadius(float2{r, r});
        }
    });
    return geometry;
}

/// A control of `shape`: its own height, with the corners of its style.
inline void ShapeControl(Ctx const& ctx, controls::Control const& control, std::optional<ControlShape> const& shape) {
    if (!shape) return;
    if (shape->height.Given()) {
        BindLen(ctx, shape->height, nullptr, [control](double h) {
            control.Height((std::max)(0.0, h));
            control.MinHeight(0);
        });
        // The style's padding is known once the control is in the tree:
        // keep its sides, drop the top and bottom.
        auto weak = winrt::make_weak(control);
        auto token = std::make_shared<winrt::event_token>();
        *token = control.Loaded([weak, token](auto&&, auto&&) {
            auto control = weak.get();
            if (!control) return;
            control.Loaded(*token);
            auto padding = control.Padding();
            control.Padding(xaml::Thickness{padding.Left, 0, padding.Right, 0});
        });
    }
}

/// A weight of `text { … }`, as XAML's.
inline winrt::Windows::UI::Text::FontWeight WeightNamed(std::string_view name) {
    uint16_t weight = name == "ultralight" ? 100 : name == "thin" ? 200 : name == "light" ? 300 : name == "medium" ? 500
        : name == "semibold" ? 600 : name == "bold" ? 700 : name == "heavy" ? 800 : name == "black" ? 900 : 400;
    return winrt::Windows::UI::Text::FontWeight{weight};
}

/// Resolve a font family name against process-registered local fonts.
inline media::FontFamily ResolveFontFamily(winrt::hstring const& name) {
    return media::FontFamily(bern::ResolveFontSource(name));
}

inline winrt::hstring TrimFontFamily(winrt::hstring const& value) {
    std::wstring_view view(value);
    auto isSpace = [](wchar_t c) { return c == L' ' || c == L'\t' || c == L'\r' || c == L'\n'; };
    while (!view.empty() && isSpace(view.front())) view.remove_prefix(1);
    while (!view.empty() && isSpace(view.back())) view.remove_suffix(1);
    return winrt::hstring(view);
}

/// Bind optional local/global font family to a `TextBlock` (and optional `over`
/// highlight clone). Priority: local `fontFamily` > `WindowSet(font_family:)`
/// (skipped for `style == "code"`) > untouched native default.
inline void BindTextFontFamily(controls::TextBlock const& block, Ctx const& ctx, char const* style,
    Str const& localFont, controls::TextBlock const& over = controls::TextBlock{nullptr}) {
    bool isCode = style && std::string_view(style) == "code";
    if (!localFont && (!hasGlobalFontFamily || isCode)) return;
    auto applied = std::make_shared<bool>(false);
    Reactive::Run([localFont, isCode, ctx, weak = winrt::make_weak(block), weakOver = winrt::make_weak(over), applied] {
        winrt::hstring local = localFont ? TrimFontFamily(localFont(ctx)) : winrt::hstring();
        winrt::hstring global = (!isCode && hasGlobalFontFamily) ? TrimFontFamily(globalFontFamily.Get()) : winrt::hstring();
        winrt::hstring resolved = !local.empty() ? local : global;
        auto tb = weak.get();
        if (!tb) return;
        auto ov = weakOver.get();
        if (resolved.empty()) {
            if (*applied) {
                if (isCode) {
                    auto mono = media::FontFamily(L"Cascadia Mono, Consolas");
                    tb.FontFamily(mono);
                    if (ov) ov.FontFamily(mono);
                } else {
                    tb.ClearValue(controls::TextBlock::FontFamilyProperty());
                    if (ov) ov.ClearValue(controls::TextBlock::FontFamilyProperty());
                }
                *applied = false;
            }
            return;
        }
        auto fam = ResolveFontFamily(resolved);
        tb.FontFamily(fam);
        if (ov) ov.FontFamily(fam);
        *applied = true;
    });
}

/// A text style by Bern's name, with the weight and size `style!` gives it.
inline void ApplyTextStyle(controls::TextBlock const& block, char const* style) {
    // `control`: the font of the control it stands in, which the text
    // inherits, as a button's title does.
    if (style && std::string_view(style) == "control") return;
    if (auto named = Styles::TextStyle(style)) block.Style(named);
    // `code`: Windows' monospaced font, Consolas where Cascadia is missing.
    if (style && std::string_view(style) == "code") block.FontFamily(media::FontFamily(L"Cascadia Mono, Consolas"));
    std::string name = style ? style : "body";
    for (auto const& [entry, weight, size] : app->catalog.textStyles) {
        if (entry != name) continue;
        block.FontWeight(WeightNamed(weight));
        if (size) block.FontSize(*size);
    }
}

inline TextFn Bound(Ctx const& ctx, Str const& text) {
    if (!text) return nullptr;
    return [ctx, text] { return text(ctx); };
}

inline std::function<bool()> Enabled(Ctx const& ctx, Get const& enabled) {
    if (!enabled) return nullptr;
    return [ctx, enabled] { return R::Truthy(enabled(ctx)); };
}

inline std::function<void()> Run(Ctx const& ctx, Act const& action) {
    if (!action) return nullptr;
    return [ctx, action] { action(ctx); };
}

/// Propagate `tag` through `node` and its visual descendants so DirectWrite
/// re-runs `IDWriteFontFallback` for CJK glyphs when the language switches at
/// runtime (setting `Language` on the root alone does not invalidate cached
/// text layouts of already-realized `TextBlock`s).
inline void ApplyLanguageToTree(xaml::DependencyObject const& node, winrt::hstring const& tag) {
    if (!node) return;
    if (auto fe = node.try_as<xaml::FrameworkElement>()) {
        if (fe.Language() != tag) fe.Language(tag);
    }
    if (auto tb = node.try_as<controls::TextBlock>()) {
        tb.Language(tag);
        auto inlines = tb.Inlines();
        uint32_t inlineCount = inlines.Size();
        bool plainText = inlineCount == 0 || (inlineCount == 1 && static_cast<bool>(inlines.GetAt(0).try_as<xaml::Documents::Run>()));
        if (!plainText) {
            for (uint32_t i = 0; i < inlineCount; ++i) {
                if (auto te = inlines.GetAt(i).try_as<xaml::Documents::TextElement>()) te.Language(tag);
            }
            tb.InvalidateMeasure();
        } else {
            // Only toggle `Text` when it is a locally written string; writing a
            // local value to a template/binding-driven `TextBlock` (such as
            // `SelectorBarItem`, `ComboBox`, or `ContentDialog` buttons) would
            // permanently overwrite `{TemplateBinding Text}` / `{Binding}`.
            bool hasLocalText = false;
            try {
                if (!tb.GetBindingExpression(controls::TextBlock::TextProperty())) {
                    auto local = tb.ReadLocalValue(controls::TextBlock::TextProperty());
                    hasLocalText = local && local != xaml::DependencyProperty::UnsetValue() && static_cast<bool>(local.try_as<winrt::hstring>());
                }
            } catch (winrt::hresult_error const&) {
            }
            if (hasLocalText) {
                auto s = tb.Text();
                if (!s.empty()) {
                    tb.Text(L"");
                    tb.Text(s);
                }
            } else {
                tb.InvalidateMeasure();
            }
        }
    } else if (auto rtb = node.try_as<controls::RichTextBlock>()) {
        rtb.Language(tag);
    } else if (auto box = node.try_as<controls::TextBox>()) {
        box.Language(tag);
    } else if (auto pw = node.try_as<controls::PasswordBox>()) {
        pw.Language(tag);
    } else if (auto reb = node.try_as<controls::RichEditBox>()) {
        reb.Language(tag);
    }
    int32_t count = media::VisualTreeHelper::GetChildrenCount(node);
    for (int32_t i = 0; i < count; ++i) ApplyLanguageToTree(media::VisualTreeHelper::GetChild(node, i), tag);
}

/// RAII guard for `*updating` re-entrancy suppression flags so a WinRT error
/// inside a reactive UI sync never leaves a picker or control permanently muted.
struct UpdatingGuard {
    bool& flag;
    bool previous;
    explicit UpdatingGuard(bool& target) : flag(target), previous(target) { flag = true; }
    ~UpdatingGuard() { flag = previous; }
    UpdatingGuard(UpdatingGuard const&) = delete;
    UpdatingGuard& operator=(UpdatingGuard const&) = delete;
};

inline void BindText(controls::TextBlock const& block, TextFn const& text) {
    if (!text) return;
    Reactive::Run([block, text] {
        auto lang = Wide(bern::Text::Language());
        auto value = text();
        bool langChanged = block.Language() != lang;
        if (langChanged) block.Language(lang);
        if (langChanged && block.Text() == value && !value.empty()) block.Text(L"");
        block.Text(value);
    });
}

inline void BindName(xaml::UIElement const& element, TextFn const& text) {
    if (!text) return;
    Reactive::Run([element, text] { xaml::Automation::AutomationProperties::SetName(element, text()); });
}

inline controls::TextBlock TextOf(TextFn const& text) {
    controls::TextBlock block;
    block.TextWrapping(xaml::TextWrapping::Wrap);
    BindText(block, text);
    return block;
}

/// Secondary text, in both themes.
inline void Secondary(controls::TextBlock const& block) { block.Opacity(0.65); }

inline xaml::GridLength Star() { return xaml::GridLength{1, xaml::GridUnitType::Star}; }
inline xaml::GridLength AutoLength() { return xaml::GridLength{0, xaml::GridUnitType::Auto}; }

inline controls::ColumnDefinition Column(xaml::GridLength width) {
    controls::ColumnDefinition column;
    column.Width(width);
    return column;
}

inline controls::RowDefinition GridRow(xaml::GridLength height) {
    controls::RowDefinition row;
    row.Height(height);
    return row;
}

/// A card row of a form section holding `content`.
inline controls::Border Card(xaml::UIElement const& content) {
    if (auto framework = content.try_as<xaml::FrameworkElement>(); framework && framework.VerticalAlignment() == xaml::VerticalAlignment::Stretch)
        framework.VerticalAlignment(xaml::VerticalAlignment::Center);
    controls::Border card;
    card.Child(content);
    if (auto style = Styles::Named(L"BernCard")) card.Style(style);
    return card;
}

/// A card row: a label on the left and a control on the right.
inline controls::Border LabeledCard(TextFn const& label, xaml::FrameworkElement const& control) {
    controls::Grid grid;
    grid.ColumnSpacing(12);
    grid.ColumnDefinitions().Append(Column(Star()));
    grid.ColumnDefinitions().Append(Column(AutoLength()));
    auto caption = TextOf(label);
    caption.VerticalAlignment(xaml::VerticalAlignment::Center);
    grid.Children().Append(caption);
    control.VerticalAlignment(xaml::VerticalAlignment::Center);
    controls::Grid::SetColumn(control, 1);
    grid.Children().Append(control);
    return Card(grid);
}

/// Add an element as it fits the parent: plainly, or as a card row.
inline void Place(Parent const& p, xaml::UIElement const& element) {
    if (p.isList) p.Add(Card(element));
    else p.Add(element);
}

inline controls::StackPanel Stacked(TextFn const& label, xaml::UIElement const& control) {
    controls::StackPanel panel;
    panel.Spacing(6);
    if (label) panel.Children().Append(TextOf(label));
    panel.Children().Append(control);
    return panel;
}

// ---------------------------------------------------------------------------

struct TextProps {
    Str content;
    /// JSON scalar-indexed [start, end, reading] ranges.
    Str ruby;
    char const* style = nullptr;
    char const* emphasis = nullptr;
    /// `color:`: the accent or a status role the text is drawn in.
    char const* color = nullptr;
    /// `mark:`: a role whose color bands each line.
    char const* mark = nullptr;
    /// At most this many lines, the last ending with an ellipsis.
    std::optional<double> lines;
    Len fontSize;
    /// The height of each line.
    Len lineHeight;
    /// `markdown`: the content is inline Markdown.
    bool markdown = false;
    /// `bold`: the text is bold while this holds, else in its style's
    /// weight.
    Get bold;
    /// `lit`: as far through its characters as this as they are, the rest
    /// faded; below zero, all of it.
    Len lit;
    /// `lit_path`: seconds and characters, which `lit` at zero or above
    /// follows by itself; `lit_clock` is the second it showed at `lit_since`.
    Str litPath;
    Len litClock;
    Len litSince;
    /// `animate`: a size that follows state springs to each new value.
    Motion const* animate = nullptr;
    /// `selectable`: user may select and copy the text.
    bool selectable = false;
    /// `effect`: `""`/`"none"`, `"shadow"`, or `"outline"` (8-direction 1 DIP stroke).
    Get effect;
    /// `font_family`: optional font family override (`""` inherits window/default).
    Str fontFamily;
    /// `align`: horizontal line alignment (`"leading"`, `"center"`, or `"trailing"`).
    char const* align = nullptr;
    /// `streaming`: fade newly appended characters in while true.
    Get streaming;
};

struct StreamingSlice {
    size_t start = 0;
    size_t end = 0;
    std::chrono::steady_clock::time_point startTime{};
    media::SolidColorBrush brush{nullptr};
};

inline size_t SnapUtf16Boundary(std::wstring_view text, size_t at) {
    if (at >= text.size()) return text.size();
    if (at > 0 && text[at] >= 0xDC00 && text[at] <= 0xDFFF && text[at - 1] >= 0xD800 && text[at - 1] <= 0xDBFF) {
        return at - 1;
    }
    return at;
}

inline size_t AdvanceUtf16Scalars(std::wstring_view text, size_t at, size_t scalars) {
    for (size_t i = 0; i < scalars && at < text.size(); ++i) {
        size_t step = (text[at] >= 0xD800 && text[at] <= 0xDBFF && at + 1 < text.size()
            && text[at + 1] >= 0xDC00 && text[at + 1] <= 0xDFFF) ? 2 : 1;
        at += step;
    }
    return at;
}

inline winrt::Windows::UI::Color StreamingBaseColor(controls::TextBlock const& block) {
    if (auto brush = block.Foreground().try_as<media::SolidColorBrush>()) return brush.Color();
    return IsDark(block) ? winrt::Windows::UI::Colors::White() : winrt::Windows::UI::Colors::Black();
}

inline double StreamingSliceAlpha(
    std::chrono::steady_clock::time_point now,
    std::chrono::steady_clock::time_point startTime) {
    constexpr double kDurationMs = 280.0;
    double elapsedMs = std::chrono::duration<double, std::milli>(now - startTime).count();
    if (elapsedMs <= 0.0) return 0.0;
    if (elapsedMs >= kDurationMs) return 1.0;
    double p = elapsedMs / kDurationMs;
    double inv = 1.0 - p;
    return 1.0 - inv * inv * inv;
}

/// `Text(streaming:)`: fade newly appended 3-character slices in with a 16 ms
/// staggered wave (120 ms burst cap) and a 280 ms cubic ease-out, driven by
/// `CompositionTarget::Rendering` via native `xaml::Documents::Run` brushes.
/// Stops the frame callback and restores static `block.Text(text)` once done.
inline void BindStreamingText(
    controls::TextBlock const& block,
    TextFn const& text,
    std::function<bool()> streaming) {
    if (!text) return;
    struct State {
        bool mounted = false;
        winrt::hstring currentText;
        size_t committed = 0;
        std::vector<StreamingSlice> slices;
        winrt::event_token rendering{};
        bool running = false;
        bool usingInlines = false;
    };
    auto state = std::make_shared<State>();
    auto weak = winrt::make_weak(block);

    auto stop = [state] {
        if (!state->running) return;
        media::CompositionTarget::Rendering(state->rendering);
        bern::CompositorClock::Release();
        state->running = false;
    };

    auto setStatic = [state](controls::TextBlock const& tb, winrt::hstring const& value, bool langChanged) {
        if (state->usingInlines) {
            tb.Inlines().Clear();
            state->usingInlines = false;
        }
        if (langChanged && tb.Text() == value && !value.empty()) tb.Text(L"");
        tb.Text(value);
    };

    auto appendBurst = [state](std::wstring_view view, size_t from, std::chrono::steady_clock::time_point now) {
        constexpr size_t kSliceChars = 3;
        constexpr auto kStagger = std::chrono::milliseconds(16);
        constexpr auto kMaxBurst = std::chrono::milliseconds(120);
        auto maxStart = now + kMaxBurst;
        size_t pos = from;
        while (pos < view.size()) {
            size_t next = AdvanceUtf16Scalars(view, pos, kSliceChars);
            auto startAt = state->slices.empty()
                ? now
                : (std::min)(maxStart, (std::max)(now, state->slices.back().startTime + kStagger));
            state->slices.push_back(StreamingSlice{pos, next, startAt, nullptr});
            pos = next;
        }
    };

    auto rebuildInlines = [state](controls::TextBlock const& tb, std::chrono::steady_clock::time_point now) {
        std::wstring_view view(state->currentText);
        auto base = StreamingBaseColor(tb);
        auto inlines = tb.Inlines();
        inlines.Clear();
        state->usingInlines = true;
        size_t prefixEnd = SnapUtf16Boundary(view, state->committed);
        if (prefixEnd > 0) {
            xaml::Documents::Run run;
            run.Text(winrt::hstring(view.substr(0, prefixEnd)));
            inlines.Append(run);
        }
        for (auto& slice : state->slices) {
            size_t s = SnapUtf16Boundary(view, slice.start);
            size_t e = SnapUtf16Boundary(view, slice.end);
            if (e <= s) {
                slice.brush = nullptr;
                continue;
            }
            double alpha = StreamingSliceAlpha(now, slice.startTime);
            auto color = base;
            color.A = static_cast<std::uint8_t>(std::round(static_cast<double>(base.A) * alpha));
            media::SolidColorBrush brush(color);
            slice.brush = brush;
            xaml::Documents::Run run;
            run.Text(winrt::hstring(view.substr(s, e - s)));
            run.Foreground(brush);
            inlines.Append(run);
        }
    };

    auto ensureRunning = [state, weak, stop, setStatic, rebuildInlines] {
        if (state->running) return;
        state->running = true;
        bern::CompositorClock::Acquire();
        state->rendering = media::CompositionTarget::Rendering([state, weak, stop, setStatic, rebuildInlines](auto&&, auto&&) {
            auto tb = weak.get();
            if (!tb || !state->running) {
                stop();
                return;
            }
            if (Reduced() || state->slices.empty()) {
                state->committed = state->currentText.size();
                state->slices.clear();
                stop();
                setStatic(tb, state->currentText, false);
                return;
            }
            auto now = std::chrono::steady_clock::now();
            size_t doneCount = 0;
            while (doneCount < state->slices.size()
                && StreamingSliceAlpha(now, state->slices[doneCount].startTime) >= 1.0) {
                ++doneCount;
            }
            if (doneCount > 0) {
                state->committed = (std::min)(state->slices[doneCount - 1].end, static_cast<size_t>(state->currentText.size()));
                state->slices.erase(state->slices.begin(), state->slices.begin() + static_cast<std::ptrdiff_t>(doneCount));
                if (state->slices.empty()) {
                    state->committed = state->currentText.size();
                    stop();
                    setStatic(tb, state->currentText, false);
                    return;
                }
                rebuildInlines(tb, now);
                return;
            }
            auto base = StreamingBaseColor(tb);
            for (auto& slice : state->slices) {
                if (!slice.brush) continue;
                double alpha = StreamingSliceAlpha(now, slice.startTime);
                auto color = base;
                color.A = static_cast<std::uint8_t>(std::round(static_cast<double>(base.A) * alpha));
                slice.brush.Color(color);
            }
        });
    };

    Reactive::Run([weak, text, streaming, state, stop, setStatic, appendBurst, rebuildInlines, ensureRunning] {
        auto tb = weak.get();
        if (!tb) {
            stop();
            return;
        }
        auto lang = Wide(bern::Text::Language());
        auto value = text();
        bool isStreaming = streaming ? streaming() : false;
        bool reduced = Reduced();
        bool langChanged = tb.Language() != lang;
        if (langChanged) tb.Language(lang);

        if (!state->mounted) {
            state->mounted = true;
            state->currentText = value;
            if (!isStreaming || reduced || value.empty()) {
                state->committed = value.size();
                state->slices.clear();
                stop();
                setStatic(tb, value, langChanged);
                return;
            }
            state->committed = 0;
            state->slices.clear();
            auto now = std::chrono::steady_clock::now();
            appendBurst(std::wstring_view(value), 0, now);
            rebuildInlines(tb, now);
            ensureRunning();
            return;
        }

        bool textChanged = (value != state->currentText);
        state->currentText = value;

        if (reduced) {
            state->committed = value.size();
            state->slices.clear();
            stop();
            setStatic(tb, value, langChanged);
            return;
        }

        if (!isStreaming) {
            if (!textChanged && !state->slices.empty()) {
                if (langChanged) rebuildInlines(tb, std::chrono::steady_clock::now());
                return;
            }
            state->committed = value.size();
            state->slices.clear();
            stop();
            setStatic(tb, value, langChanged);
            return;
        }

        std::wstring_view view(value);
        size_t newLen = view.size();
        auto now = std::chrono::steady_clock::now();
        while (!state->slices.empty()
            && StreamingSliceAlpha(now, state->slices.front().startTime) >= 1.0) {
            state->committed = (std::min)(state->slices.front().end, newLen);
            state->slices.erase(state->slices.begin());
        }
        state->committed = SnapUtf16Boundary(view, (std::min)(state->committed, newLen));
        std::vector<StreamingSlice> kept;
        kept.reserve(state->slices.size());
        size_t cursor = state->committed;
        for (auto& slice : state->slices) {
            size_t s = SnapUtf16Boundary(view, (std::max)(cursor, (std::min)(slice.start, newLen)));
            size_t e = SnapUtf16Boundary(view, (std::min)(slice.end, newLen));
            if (e > s) {
                slice.start = s;
                slice.end = e;
                kept.push_back(std::move(slice));
                cursor = e;
            }
        }
        state->slices = std::move(kept);

        if (cursor < newLen) {
            appendBurst(view, cursor, now);
        }

        if (state->slices.empty()) {
            state->committed = newLen;
            stop();
            setStatic(tb, value, langChanged);
            return;
        }

        rebuildInlines(tb, now);
        ensureRunning();
    });
    Reactive::OnCleanup(stop);
}

/// `lit`: what stands after its whole characters in `text` faded.
inline void FadeAfter(controls::TextBlock const& block, std::wstring_view text, double lit) {
    block.TextHighlighters().Clear();
    if (lit < 0) return;
    std::size_t at = 0;
    for (auto left = static_cast<std::int64_t>(lit); left > 0 && at < text.size(); --left) {
        at += (text[at] >= 0xD800 && text[at] < 0xDC00) ? 2 : 1;
    }
    if (at >= text.size()) return;
    auto color = winrt::Windows::UI::Colors::White();
    if (auto brush = block.Foreground().try_as<xaml::Media::SolidColorBrush>()) color = brush.Color();
    color.A = static_cast<std::uint8_t>(color.A * 0.4);
    xaml::Documents::TextHighlighter faded;
    faded.Ranges().Append({static_cast<std::int32_t>(at), static_cast<std::int32_t>(text.size() - at)});
    faded.Foreground(xaml::Media::SolidColorBrush(color));
    faded.Background(xaml::Media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
    block.TextHighlighters().Append(faded);
}

/// Where a `lit` stands. It moves many times a second, nearly always inside
/// one character, and only the clip has to follow it there.
struct LitPlace {
    std::int64_t whole = -2;
    winrt::hstring text;
    bool found = false;
    winrt::Windows::Foundation::Rect character{};
    media::RectangleGeometry clip{nullptr};
};

/// Give `over` what `block` looks like.
inline void CopyLook(controls::TextBlock const& block, controls::TextBlock const& over) {
    over.FontSize(block.FontSize());
    over.FontFamily(block.FontFamily());
    over.FontStyle(block.FontStyle());
    over.FontStretch(block.FontStretch());
    over.CharacterSpacing(block.CharacterSpacing());
    over.Margin(block.Margin());
    over.FontWeight(block.FontWeight());
    over.Foreground(block.Foreground());
    over.MaxLines(block.MaxLines());
    over.TextTrimming(block.TextTrimming());
    over.TextWrapping(block.TextWrapping());
    over.TextAlignment(block.TextAlignment());
    over.LineStackingStrategy(block.LineStackingStrategy());
    over.LineHeight(block.LineHeight());
}

/// Find the character `lit` stops in, and give `over` what `block` looks like.
inline void FindPart(controls::TextBlock const& block, controls::TextBlock const& over, double lit, LitPlace& place) {
    place.found = false;
    CopyLook(block, over);
    auto start = block.ContentStart(), end = block.ContentEnd();
    if (!start || !end) return;
    using Direction = xaml::Documents::LogicalDirection;
    auto left = static_cast<std::int64_t>(lit);
    for (int offset = 0; offset < 100000; ++offset) {
        auto here = start.GetPositionAtOffset(offset, Direction::Forward);
        if (!here || here.Offset() >= end.Offset()) return;
        auto next = start.GetPositionAtOffset(offset + 1, Direction::Forward);
        if (!next) return;
        auto from = here.GetCharacterRect(Direction::Forward);
        auto to = next.GetCharacterRect(Direction::Forward);
        // A rectangle has no width here: the next one's place gives it.
        bool sameLine = std::abs(from.Y - to.Y) < 1;
        float width = sameLine ? to.X - from.X : static_cast<float>(block.FontSize());
        if (width <= 0) continue;
        if (left-- > 0) continue;
        place.character = winrt::Windows::Foundation::Rect{from.X, from.Y, width, from.Height};
        place.found = true;
        if (!place.clip) {
            place.clip = media::RectangleGeometry();
            over.Clip(place.clip);
        }
        return;
    }
}

/// `lit`: the part of the character it stops in, from that character's left:
/// `over`, the same text unfaded above `block`, shows only there.
inline void LightPart(controls::TextBlock const& block, controls::TextBlock const& over, double lit, LitPlace& place) {
    double part = lit - std::floor(lit);
    if (lit < 0 || part <= 0) {
        over.Visibility(xaml::Visibility::Collapsed);
        return;
    }
    over.Opacity(block.Opacity());
    if (!place.found) FindPart(block, over, lit, place);
    if (!place.found) {
        over.Visibility(xaml::Visibility::Collapsed);
        return;
    }
    auto box = place.character;
    place.clip.Rect(winrt::Windows::Foundation::Rect{box.X, box.Y, box.Width * static_cast<float>(part), box.Height});
    over.Visibility(xaml::Visibility::Visible);
}

/// `lit_path`: seconds and characters, in order, apart by spaces. The place
/// moves evenly from each to the next, and stays at the first before it and
/// the last after it.
struct LitRoute {
    std::vector<std::pair<double, double>> points;

    LitRoute() = default;
    explicit LitRoute(winrt::hstring const& path) {
        wchar_t const* at = path.c_str();
        wchar_t* end = nullptr;
        std::vector<double> numbers;
        for (double value = wcstod(at, &end); end != at; value = wcstod(at, &end)) {
            numbers.push_back(value);
            at = end;
        }
        for (size_t index = 0; index + 1 < numbers.size(); index += 2) points.emplace_back(numbers[index], numbers[index + 1]);
    }

    double At(double second) const {
        if (points.empty()) return 0;
        if (second <= points.front().first) return points.front().second;
        for (size_t index = 1; index < points.size(); ++index) {
            if (second >= points[index].first) continue;
            auto [from, start] = points[index - 1];
            auto [to, end] = points[index];
            return start + (end - start) * (second - from) / (to - from);
        }
        return points.back().second;
    }
};

/// A `Text` on a route. The system's compositor moves the cut along a line of
/// text, off the UI thread: this thread only starts it, for each line of text
/// and whenever the route or its clock changes.
struct RubyLitInk {
    composition::CompositionRectangleGeometry clip{nullptr};
    float left = 0, row = 0, width = 0, height = 0;
};

struct LitPlay {
    winrt::weak_ref<controls::TextBlock> shown, above;
    bool on = false;
    winrt::hstring text, path;
    LitRoute route;
    double clock = 0, since = 0;
    /// Where each character stands; empty until it is measured again.
    std::vector<winrt::Windows::Foundation::Rect> characters;
    /// How many characters stand lit before the cut's line of text.
    std::int64_t lit = -1;
    composition::CompositionRectangleGeometry clip{nullptr};
    std::vector<RubyLitInk> rubyInk;
    double rubyPlace = -1;
    /// What is started later belongs to this turn, and a new one ends it.
    std::uint64_t turn = 0;
};

inline double UnixSeconds() {
    return std::chrono::duration<double>(std::chrono::system_clock::now().time_since_epoch()).count();
}

/// Where each character of `block` stands: a rectangle has no width here, so
/// the next one's place gives it.
inline void MeasureCharacters(controls::TextBlock const& block, std::vector<winrt::Windows::Foundation::Rect>& characters) {
    characters.clear();
    auto start = block.ContentStart(), end = block.ContentEnd();
    if (!start || !end) return;
    using Direction = xaml::Documents::LogicalDirection;
    for (int offset = 0; offset < 100000; ++offset) {
        auto here = start.GetPositionAtOffset(offset, Direction::Forward);
        if (!here || here.Offset() >= end.Offset()) return;
        auto next = start.GetPositionAtOffset(offset + 1, Direction::Forward);
        if (!next) return;
        auto from = here.GetCharacterRect(Direction::Forward);
        auto to = next.GetCharacterRect(Direction::Forward);
        bool sameLine = std::abs(from.Y - to.Y) < 1;
        float width = sameLine ? to.X - from.X : static_cast<float>(block.FontSize());
        if (width > 0) characters.push_back({from.X, from.Y, width, from.Height});
    }
}

/// Readings use the same measured character cut and 0.4 faded alpha as
/// the base text; their compositor clips are animated by PlayLit's stops.
inline void UpdateRubyLit(std::shared_ptr<LitPlay> const& play, double place) {
    play->rubyPlace = place;
    auto block = play->shown.get();
    if (!block || play->rubyInk.empty()) return;
    std::vector<winrt::Windows::Foundation::Rect> measured;
    auto const* characters = &play->characters;
    if (characters->empty()) { MeasureCharacters(block, measured); characters = &measured; }
    auto whole = static_cast<size_t>((std::max)(0.0, place));
    bool all = place < 0 || whole >= characters->size();
    winrt::Windows::Foundation::Rect cut{};
    if (!all) cut = (*characters)[whole];
    float edge = cut.X + cut.Width * static_cast<float>(place - std::floor(place));
    for (auto const& ink : play->rubyInk) {
        float width = all || ink.row < cut.Y - 1 ? ink.width : ink.row > cut.Y + 1 ? 0.0f
            : (std::clamp)(edge - ink.left, 0.0f, ink.width);
        ink.clip.StopAnimation(L"Size");
        ink.clip.Size(float2{width, ink.height});
    }
}

inline void AnimateRubyLit(std::shared_ptr<LitPlay> const& play, std::vector<std::pair<double, float>> const& stops,
    double second, double ends, float row) {
    if (ends - second <= 0.002) return;
    for (auto const& ink : play->rubyInk) {
        if (std::abs(ink.row - row) >= 1) continue;
        auto compositor = ink.clip.Compositor();
        auto motion = compositor.CreateVector2KeyFrameAnimation();
        auto even = compositor.CreateLinearEasingFunction();
        for (auto const& [at, x] : stops) {
            float progress = static_cast<float>((std::min)(1.0, (at - second) / (ends - second)));
            motion.InsertKeyFrame(progress, float2{(std::clamp)(x - ink.left, 0.0f, ink.width), ink.height}, even);
        }
        motion.Duration(std::chrono::duration_cast<winrt::Windows::Foundation::TimeSpan>(std::chrono::duration<double>(ends - second)));
        ink.clip.StartAnimation(L"Size", motion);
    }
}

/// Start the cut from where the clock has it now, along the line of text it
/// is in, and come back for the next.
inline void PlayLit(std::shared_ptr<LitPlay> const& play) {
    auto block = play->shown.get();
    auto over = play->above.get();
    if (!block || !over) return;
    auto turn = ++play->turn;
    auto clear = [&] {
        if (play->lit != -1) block.TextHighlighters().Clear();
        play->lit = -1;
        over.Visibility(xaml::Visibility::Collapsed);
        UpdateRubyLit(play, -1);
    };
    if (!play->on || play->route.points.empty()) return clear();
    if (play->characters.empty()) {
        CopyLook(block, over);
        MeasureCharacters(block, play->characters);
    }
    auto const& characters = play->characters;
    double second = play->clock + (play->since > 0 ? UnixSeconds() - play->since : 0);
    double place = (std::max)(0.0, play->route.At(second));
    auto whole = static_cast<size_t>(place);
    if (whole >= characters.size()) return clear();
    UpdateRubyLit(play, place);
    // The line of text the cut is in.
    auto sameLine = [&](size_t index) { return std::abs(characters[index].Y - characters[whole].Y) < 1; };
    size_t first = whole, last = whole + 1;
    while (first > 0 && sameLine(first - 1)) --first;
    while (last < characters.size() && sameLine(last)) ++last;
    // Caret coordinates may be negative (a leading glyph bearing). They
    // are positions, not clip widths: keep that origin in the clip offset.
    float left = 0;
    for (size_t index = first; index < last; ++index) left = (std::min)(left, characters[index].X);
    auto clipWidth = [left](float x) { return (std::max)(0.0f, x - left); };
    auto edge = [&](double at) {
        auto index = static_cast<size_t>(at);
        if (index >= last) return characters[last - 1].X + characters[last - 1].Width;
        return characters[index].X + characters[index].Width * static_cast<float>(at - std::floor(at));
    };
    if (play->lit != static_cast<std::int64_t>(first)) {
        FadeAfter(block, play->text, static_cast<double>(first));
        play->lit = static_cast<std::int64_t>(first);
    }
    if (!play->clip) {
        auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(over);
        auto compositor = visual.Compositor();
        play->clip = compositor.CreateRectangleGeometry();
        visual.Clip(compositor.CreateGeometricClip(play->clip));
    }
    auto top = characters[whole].Y, height = characters[whole].Height;
    play->clip.StopAnimation(L"Size");
    play->clip.Offset(float2{left, top});
    play->clip.Size(float2{clipWidth(edge(place)), height});
    over.Opacity(block.Opacity());
    over.Visibility(xaml::Visibility::Visible);
    if (play->since <= 0) return;
    // Where the cut is to be, one stop at each whole character too:
    // characters are not all as wide.
    std::vector<std::pair<double, float>> stops{{second, edge(place)}};
    auto const& points = play->route.points;
    double ends = second;
    for (size_t index = 1; index < points.size(); ++index) {
        double from = points[index - 1].first, start = points[index - 1].second;
        double to = points[index].first, end = points[index].second;
        if (to <= second) continue;
        if (from > second) stops.emplace_back(from, edge(start));
        if (end > start) {
            double limit = static_cast<double>(last);
            for (double character = std::floor(play->route.At((std::max)(second, from))) + 1; character < end && character <= limit; character += 1) {
                ends = from + (to - from) * (character - start) / (end - start);
                stops.emplace_back(ends, edge(character));
            }
            if (end > limit) break;
        }
        stops.emplace_back(to, edge(end));
        ends = to;
    }
    if (ends - second > 0.002) {
        auto compositor = play->clip.Compositor();
        auto even = compositor.CreateLinearEasingFunction();
        auto motion = compositor.CreateVector2KeyFrameAnimation();
        double length = ends - second;
        for (auto const& [at, x] : stops) {
            float progress = static_cast<float>((std::min)(1.0, (at - second) / length));
            motion.InsertKeyFrame(progress, float2{clipWidth(x), height}, even);
        }
        motion.Duration(std::chrono::duration_cast<winrt::Windows::Foundation::TimeSpan>(std::chrono::duration<double>(length)));
        play->clip.StartAnimation(L"Size", motion);
        AnimateRubyLit(play, stops, second, ends, top);
    }
    auto wait = std::chrono::milliseconds(static_cast<long long>((ends - second) * 1000) + 20);
    Host::After(wait, [play, turn] {
        if (play->turn == turn) PlayLit(play);
    });
}

/// After a change that moves the characters: a size may be springing, and
/// only where they come to rest counts.
inline void SettleLit(std::shared_ptr<LitPlay> const& play) {
    play->characters.clear();
    auto turn = ++play->turn;
    if (auto over = play->above.get()) over.Visibility(xaml::Visibility::Collapsed);
    Host::After(std::chrono::milliseconds(40), [play, turn] {
        if (play->turn == turn) PlayLit(play);
    });
}

/// `Text(markdown)` here: the words of inline Markdown without its marks,
/// a link shown by its words; a backslash keeps the next mark.
inline winrt::hstring PlainMarkdown(std::wstring_view source) {
    std::wstring out;
    for (size_t at = 0; at < source.size();) {
        wchar_t c = source[at];
        if (c == L'\\' && at + 1 < source.size()) {
            out += source[at + 1];
            at += 2;
        } else if (source.substr(at, 2) == L"~~") {
            at += 2;
        } else if (c == L'*' || c == L'_' || c == L'`') {
            at += 1;
        } else if (c == L'[' && source.find(L"](", at) != std::wstring_view::npos
                   && source.find(L')', source.find(L"](", at) + 2) != std::wstring_view::npos) {
            auto middle = source.find(L"](", at);
            out += PlainMarkdown(source.substr(at + 1, middle - at - 1));
            at = source.find(L')', middle + 2) + 1;
        } else {
            out += c;
            at += 1;
        }
    }
    return winrt::hstring(out);
}

/// `Text(color:)`: `shown` inside a presenter whose foreground, the role's
/// theme resource, its text takes; the text keeps its own style.
inline xaml::FrameworkElement Colored(xaml::FrameworkElement const& shown, char const* color) {
    if (!color) return shown;
    controls::ContentPresenter presenter;
    SetRole(presenter, L"bern-colored");
    PaintWith<controls::ContentPresenter>(presenter, L"ContentPresenter", L"Foreground", Paint{color},
        [](controls::ContentPresenter const& e, media::Brush const& b) { e.Foreground(b); });
    presenter.Content(shown);
    return presenter;
}

struct RubyRange {
    size_t start, end;
    winrt::hstring reading;
};

/// Scalar boundaries are converted to UTF-16 offsets, never inserted into
/// the base text (including the indices used by lit_path).
inline std::vector<size_t> RubyOffsets(std::wstring_view text) {
    std::vector<size_t> offsets;
    for (size_t at = 0; at < text.size();) {
        offsets.push_back(at);
        at += text[at] >= 0xD800 && text[at] <= 0xDBFF && at + 1 < text.size()
            && text[at + 1] >= 0xDC00 && text[at + 1] <= 0xDFFF ? 2 : 1;
    }
    offsets.push_back(text.size());
    return offsets;
}

inline std::vector<RubyRange> RubyRanges(std::wstring_view text, winrt::hstring const& source) {
    using namespace winrt::Windows::Data::Json;
    std::vector<RubyRange> ranges;
    JsonArray array;
    if (source.empty() || !JsonArray::TryParse(source, array)) return ranges;
    auto offsets = RubyOffsets(text);
    size_t previous = 0;
    for (auto const& value : array) {
        if (value.ValueType() != JsonValueType::Array) continue;
        auto item = value.GetArray();
        if (item.Size() != 3 || item.GetAt(0).ValueType() != JsonValueType::Number
            || item.GetAt(1).ValueType() != JsonValueType::Number || item.GetAt(2).ValueType() != JsonValueType::String) continue;
        double a = item.GetNumberAt(0), b = item.GetNumberAt(1);
        if (!std::isfinite(a) || !std::isfinite(b) || a < previous || a >= b
            || b >= static_cast<double>(offsets.size()) || std::floor(a) != a || std::floor(b) != b) continue;
        auto reading = item.GetStringAt(2);
        auto start = static_cast<size_t>(a), end = static_cast<size_t>(b);
        if (reading.empty() || std::wstring_view(reading).find_first_of(L"\r\n") != std::wstring_view::npos
            || text.substr(offsets[start], offsets[end] - offsets[start]).find_first_of(L"\r\n") != std::wstring_view::npos) continue;
        ranges.push_back({start, end, reading});
        previous = end;
    }
    return ranges;
}

inline std::vector<RubyRange> RubySourceRanges(winrt::hstring const& raw, winrt::hstring const& plain, winrt::hstring const& source, bool markdown) {
    auto ranges = RubyRanges(raw, source);
    if (!markdown) return ranges;
    std::wstring_view text(raw);
    if (text.find_first_of(L"\uFDD0\uFDD1") != std::wstring_view::npos) return {};
    auto offsets = RubyOffsets(text);
    std::vector<RubyRange> mapped;
    for (auto const& range : ranges) {
        std::wstring marked(text.substr(0, offsets[range.start]));
        marked += L'\uFDD0';
        marked += text.substr(offsets[range.start], offsets[range.end] - offsets[range.start]);
        marked += L'\uFDD1';
        marked += text.substr(offsets[range.end]);
        std::wstring result(PlainMarkdown(marked));
        auto start = result.find(L'\uFDD0'), end = result.find(L'\uFDD1');
        if (start == std::wstring::npos || end == std::wstring::npos || start >= end) continue;
        result.erase(end, 1); result.erase(start, 1);
        if (result != std::wstring_view(plain)) continue;
        auto a = RubyOffsets(std::wstring_view(result).substr(0, start)).size() - 1;
        auto b = RubyOffsets(std::wstring_view(result).substr(0, end - 1)).size() - 1;
        if (a < b) mapped.push_back({a, b, range.reading});
    }
    return mapped;
}

/// `BERN_RUBY_LOG`: each drawing of annotations on stderr, what it found
/// to place and where the characters stood.
inline bool RubyLogging() {
    static bool const on = [] {
        char* value = nullptr;
        size_t size = 0;
        bool set = _dupenv_s(&value, &size, "BERN_RUBY_LOG") == 0 && value && *value;
        std::free(value);
        return set;
    }();
    return on;
}

/// The annotations use native TextPointer character rectangles, splitting
/// across the same wrapped rows and shrinking into each base advance.
/// False when a character had no rectangle yet: a TextBlock has them only
/// once its text has been laid out for rendering, which can come after the
/// layout pass that asked, so the drawing is not done.
inline bool DrawRuby(controls::TextBlock const& block, controls::Canvas const& layer, std::vector<RubyRange> const& ranges, std::shared_ptr<LitPlay> const& play) {
    if (layer.Children().Size()) layer.Children().Clear();
    if (play) play->rubyInk.clear();
    if (ranges.empty()) return true;
    auto text = block.Text();
    auto offsets = RubyOffsets(text);
    using Direction = xaml::Documents::LogicalDirection;
    bool ready = block.ActualWidth() > 0 && block.ActualHeight() > 0;
    size_t placed = 0;
    winrt::Windows::Foundation::Rect seen{};
    // Reading `Inlines()` on a `TextBlock` set through `Text()` builds an
    // `InlineCollection` without initializing the block's text view, leaving
    // `Run.ContentStart()` character rectangles empty until `block.ContentStart()`
    // initializes that view.
    (void)block.ContentStart();
    auto first = block.Inlines().Size() ? block.Inlines().GetAt(0).ContentStart() : block.ContentStart();
    if (!first) ready = false;
    for (auto const& range : ranges) {
        if (!ready) break;
        if (range.end >= offsets.size()) continue;
        auto readingOffsets = RubyOffsets(range.reading);
        for (size_t at = range.start; at < range.end;) {
            auto pointer = first.GetPositionAtOffset(static_cast<int32_t>(offsets[at]), Direction::Forward);
            if (!pointer) { ready = false; break; }
            auto rect = pointer.GetCharacterRect(Direction::Forward);
            seen = rect;
            if (rect.Height <= 0) { ready = false; break; }
            // Rows cut off by `lines` keep no annotations.
            if (rect.Y >= block.ActualHeight()) break;
            float left = rect.X, right = rect.X;
            size_t end = at;
            while (end < range.end) {
                auto here = first.GetPositionAtOffset(static_cast<int32_t>(offsets[end]), Direction::Forward);
                auto next = first.GetPositionAtOffset(static_cast<int32_t>(offsets[end + 1]), Direction::Forward);
                if (!here || !next) break;
                auto from = here.GetCharacterRect(Direction::Forward), to = next.GetCharacterRect(Direction::Forward);
                if (std::abs(from.Y - rect.Y) >= 1) break;
                left = (std::min)(left, from.X);
                right = (std::max)(right, std::abs(to.Y - from.Y) < 1 ? to.X : from.X + static_cast<float>(block.FontSize()));
                ++end;
            }
            if (end == at) { ready = false; break; }
            auto count = readingOffsets.size() - 1;
            size_t a = count * (at - range.start) / (range.end - range.start);
            size_t b = count * (end - range.start) / (range.end - range.start);
            if (b > a && right > left) {
                controls::TextBlock ink;
                ink.Text(winrt::hstring(std::wstring_view(range.reading).substr(readingOffsets[a], readingOffsets[b] - readingOffsets[a])));
                ink.FontFamily(block.FontFamily());
                ink.FontWeight(block.FontWeight());
                ink.FontStyle(block.FontStyle());
                ink.FontStretch(block.FontStretch());
                ink.Foreground(block.Foreground());
                ink.Opacity(block.Opacity());
                ink.FontSize(block.FontSize() * 0.5);
                ink.IsHitTestVisible(false);
                xaml::Automation::AutomationProperties::SetAccessibilityView(ink, xaml::Automation::Peers::AccessibilityView::Raw);
                ink.Measure({100000.0f, 100000.0f});
                double width = ink.DesiredSize().Width;
                if (width > right - left) {
                    ink.FontSize(ink.FontSize() * (right - left) / width);
                    ink.Measure({100000.0f, 100000.0f});
                }
                auto origin = block.TransformToVisual(layer).TransformPoint({0, 0});
                float inkLeft = left + (right - left - ink.DesiredSize().Width) / 2;
                if (play) {
                    controls::Grid pair;
                    pair.Width(ink.DesiredSize().Width);
                    pair.Height(ink.DesiredSize().Height);
                    pair.IsHitTestVisible(false);
                    xaml::Automation::AutomationProperties::SetAccessibilityView(pair, xaml::Automation::Peers::AccessibilityView::Raw);
                    controls::TextBlock bright;
                    CopyLook(ink, bright);
                    bright.Text(ink.Text());
                    bright.IsHitTestVisible(false);
                    xaml::Automation::AutomationProperties::SetAccessibilityView(bright, xaml::Automation::Peers::AccessibilityView::Raw);
                    bright.Opacity(block.Opacity());
                    ink.Opacity(block.Opacity() * 0.4);
                    pair.Children().Append(ink);
                    pair.Children().Append(bright);
                    auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(bright);
                    auto clip = visual.Compositor().CreateRectangleGeometry();
                    clip.Size(float2{static_cast<float>(pair.Width()), static_cast<float>(pair.Height())});
                    visual.Clip(visual.Compositor().CreateGeometricClip(clip));
                    play->rubyInk.push_back({clip, inkLeft, rect.Y, static_cast<float>(pair.Width()), static_cast<float>(pair.Height())});
                    controls::Canvas::SetLeft(pair, origin.X + inkLeft);
                    controls::Canvas::SetTop(pair, origin.Y + rect.Y - pair.Height());
                    layer.Children().Append(pair);
                } else {
                    controls::Canvas::SetLeft(ink, origin.X + inkLeft);
                    controls::Canvas::SetTop(ink, origin.Y + rect.Y - ink.DesiredSize().Height);
                    layer.Children().Append(ink);
                }
                ++placed;
            }
            at = end;
        }
    }
    if (RubyLogging()) {
        char line[256];
        std::snprintf(line, sizeof line, "ruby: %zu ranges, %zu placed%s; text %.1f x %.1f, last character at %.1f, %.1f, %.1f high",
            ranges.size(), placed, ready ? "" : ", characters not laid out yet", block.ActualWidth(), block.ActualHeight(), seen.X, seen.Y, seen.Height);
        Report(line);
    }
    if (play) {
        UpdateRubyLit(play, play->rubyPlace);
        if (play->on && !play->route.points.empty()) PlayLit(play);
    }
    return ready;
}

/// A drawing that found no character rectangles comes back once frames
/// have been rendered, as many as a second of them, while nothing else
/// draws it again: the layout stays as it is, so no layout pass would.
struct RubyRetry {
    winrt::event_token token{};
    bool waiting = false;
    int frames = 0;
    /// The latest drawing asked for: an earlier one is out of date.
    std::function<bool()> draw;
};

inline void DrawRubyAfterFrames(std::shared_ptr<RubyRetry> const& retry, std::function<bool()> draw) {
    retry->frames = 0;
    retry->draw = std::move(draw);
    if (retry->waiting) return;
    retry->waiting = true;
    // Held only while it waits: a block that is gone counts as drawn.
    retry->token = media::CompositionTarget::Rendering([retry](auto&&, auto&&) {
        if (!retry->waiting) return;
        bool done = retry->draw();
        if (!done && ++retry->frames < 60) return;
        if (!done) Report("ruby: characters still not laid out after 60 frames");
        media::CompositionTarget::Rendering(retry->token);
        retry->waiting = false;
        retry->draw = nullptr;
    });
}

/// Attach after native content, marks and the fractional lit layer have
/// been composed. LayoutUpdated is guarded: drawing never restarts layout.
inline xaml::FrameworkElement WithRuby(xaml::FrameworkElement const& shown, controls::TextBlock const& block,
    controls::TextBlock const& over, Ctx const& ctx, TextProps const& props, std::shared_ptr<LitPlay> const& play) {
    if (!props.ruby) return shown;
    controls::Grid holder;
    SetRole(holder, L"bern-text-box");
    controls::Canvas layer;
    layer.IsHitTestVisible(false);
    holder.Children().Append(shown);
    holder.Children().Append(layer);
    auto ranges = std::make_shared<std::vector<RubyRange>>();
    auto source = Bound(ctx, props.ruby);
    auto original = Bound(ctx, props.content);
    bool markdown = props.markdown;
    auto originalHeight = block.LineHeight();
    auto originalStrategy = block.LineStackingStrategy();
    (void)over;
    auto originalMargin = shown.Margin();
    auto target = winrt::make_weak(shown);
    auto minimum = std::make_shared<double>(originalHeight);
    if (props.lineHeight.Given()) BindLen(ctx, props.lineHeight, nullptr, [minimum](double value) { *minimum = value; });
    auto revision = std::make_shared<std::uint64_t>(0);
    Reactive::Run([source, original, markdown, ranges, weak = winrt::make_weak(block), originalMargin, originalStrategy, minimum, revision, target] {
        if (auto text = weak.get()) {
            *ranges = RubySourceRanges(original ? original() : winrt::hstring(), text.Text(), source(), markdown);
            auto margin = originalMargin;
            if (!ranges->empty()) margin.Top += text.FontSize() * 0.55;
            if (auto element = target.get()) element.Margin(margin);
            text.LineStackingStrategy(ranges->empty() ? originalStrategy : xaml::LineStackingStrategy::BlockLineHeight);
            text.LineHeight(ranges->empty() ? *minimum : (std::max)(*minimum, text.FontSize() * 1.65));
            ++*revision;
        }
    });
    struct Stamp { winrt::hstring text; double width = -1, height = -1, size = -1, line = -1; uint16_t weight = 0; winrt::hstring family; std::uint64_t revision = 0; };
    auto stamp = std::make_shared<Stamp>();
    auto retry = std::make_shared<RubyRetry>();
    auto weakBlock = winrt::make_weak(block);
    auto layoutToken = block.LayoutUpdated([weak = weakBlock, layer, source, original, markdown, ranges, stamp, minimum, originalMargin, originalStrategy, revision, target, play, retry](auto&&, auto&&) {
        auto text = weak.get();
        if (!text || !text.IsLoaded() || text.Visibility() != xaml::Visibility::Visible) return;
        if (stamp->text != text.Text()) { *ranges = RubySourceRanges(original ? original() : winrt::hstring(), text.Text(), source(), markdown); ++*revision; }
        auto strategy = ranges->empty() ? originalStrategy : xaml::LineStackingStrategy::BlockLineHeight;
        auto size = text.FontSize();
        auto height = ranges->empty() ? *minimum : (std::max)(*minimum, size * 1.65);
        auto margin = originalMargin;
        if (!ranges->empty()) margin.Top += size * 0.55;
        // XAML's text setters invalidate layout even when the value is
        // unchanged. A LayoutUpdated handler must reach a fixed point
        // before drawing, rather than scheduling another layout forever.
        bool changed = false;
        if (text.LineStackingStrategy() != strategy) {
            text.LineStackingStrategy(strategy);
            changed = true;
        }
        // XAML stores these dimensions as floats behind its double API.
        // Compare at that precision so a round trip cannot restart layout.
        if (static_cast<float>(text.LineHeight()) != static_cast<float>(height)) {
            text.LineHeight(height);
            changed = true;
        }
        if (auto element = target.get(); element && static_cast<float>(element.Margin().Top) != static_cast<float>(margin.Top)) {
            element.Margin(margin);
            changed = true;
        }
        if (changed) {
            stamp->width = -1;
            return;
        }
        auto family = text.FontFamily() ? text.FontFamily().Source() : winrt::hstring();
        if (stamp->text == text.Text() && stamp->width == text.ActualWidth() && stamp->height == text.ActualHeight()
            && stamp->size == size && stamp->line == height && stamp->weight == text.FontWeight().Weight
            && stamp->family == family && stamp->revision == *revision) return;
        *stamp = {text.Text(), text.ActualWidth(), text.ActualHeight(), size, height, text.FontWeight().Weight, family, *revision};
        if (DrawRuby(text, layer, *ranges, play)) return;
        // Drawn again from the same stamp: a later layout pass that changes
        // it draws for itself.
        DrawRubyAfterFrames(retry, [weak, layer, ranges, stamp, play, drawn = *stamp] {
            auto text = weak.get();
            if (!text || stamp->text != drawn.text || stamp->width != drawn.width || stamp->height != drawn.height
                || stamp->size != drawn.size || stamp->line != drawn.line || stamp->weight != drawn.weight
                || stamp->family != drawn.family || stamp->revision != drawn.revision) return true;
            return DrawRuby(text, layer, *ranges, play);
        });
    });
    Reactive::OnCleanup([weakBlock, layoutToken, retry] {
        if (auto text = weakBlock.get()) text.LayoutUpdated(layoutToken);
        if (retry->waiting) {
            media::CompositionTarget::Rendering(retry->token);
            retry->waiting = false;
            retry->draw = nullptr;
        }
    });
    return holder;
}

/// `Text(effect:)`: `"shadow"` (soft offset shadow layer) or `"outline"`
/// (8-direction 1 DIP contrasting stroke) wrapped in a native `Grid`.
/// When `props.effect` is unset, `Text` emits no wrapper at all.
inline xaml::FrameworkElement WithTextEffect(xaml::FrameworkElement const& shown, controls::TextBlock const& block,
    TextFn const& content, Ctx const& ctx, TextProps const& props) {
    if (!props.effect) return shown;
    controls::Grid container;
    SetRole(container, L"bern-text-box");
    container.HorizontalAlignment(shown.HorizontalAlignment());
    container.VerticalAlignment(shown.VerticalAlignment());
    controls::Grid effectLayer;
    effectLayer.IsHitTestVisible(false);
    container.Children().Append(effectLayer);
    container.Children().Append(shown);
    auto themeCell = std::make_shared<Cell<int>>(0);
    container.ActualThemeChanged([themeCell](auto&&, auto&&) { themeCell->Set(themeCell->Peek() + 1); });
    auto makeClone = [content, style = props.style, fontFamily = props.fontFamily, lines = props.lines, fontSize = props.fontSize,
                         animate = props.animate, bold = props.bold, lineHeight = props.lineHeight, ctx,
                         weakMain = winrt::make_weak(block)](double dx, double dy, winrt::Windows::UI::Color color) {
        auto clone = TextOf(content);
        ApplyTextStyle(clone, style);
        BindTextFontFamily(clone, ctx, style, fontFamily);
        clone.IsHitTestVisible(false);
        clone.IsTextSelectionEnabled(false);
        clone.Foreground(media::SolidColorBrush(color));
        if (auto main = weakMain.get()) {
            clone.TextAlignment(main.TextAlignment());
            clone.HorizontalAlignment(main.HorizontalAlignment());
            clone.VerticalAlignment(main.VerticalAlignment());
        }
        if (lines && *lines > 0.0) {
            clone.MaxLines(static_cast<int32_t>((std::max)(1.0, *lines)));
            clone.TextTrimming(xaml::TextTrimming::CharacterEllipsis);
        }
        BindLen(ctx, fontSize, animate, [clone](double size) { clone.FontSize((std::max)(1.0, size)); });
        if (bold) {
            auto weight = clone.FontWeight();
            Reactive::Run([bold, ctx, weight, weak = winrt::make_weak(clone)] {
                bool on = R::Truthy(bold(ctx));
                if (auto t = weak.get()) t.FontWeight(on ? WeightNamed("bold") : weight);
            });
        }
        if (lineHeight.Given()) {
            clone.LineStackingStrategy(xaml::LineStackingStrategy::BlockLineHeight);
            BindLen(ctx, lineHeight, nullptr, [clone](double height) { clone.LineHeight((std::max)(0.0, height)); });
        }
        media::TranslateTransform offset;
        offset.X(dx);
        offset.Y(dy);
        clone.RenderTransform(offset);
        return clone;
    };
    Reactive::Run([effect = props.effect, ctx, effectLayer, weakContainer = winrt::make_weak(container), themeCell, makeClone] {
        (void)themeCell->Get();
        (void)themeTick.Get();
        std::string mode = R::AsText(effect(ctx));
        effectLayer.Children().Clear();
        if (mode.empty() || mode == "none") return;
        auto host = weakContainer.get();
        bool dark = host ? IsDark(host) : (ctx.win && ctx.win->root && IsDark(ctx.win->root));
        if (mode == "shadow") {
            winrt::Windows::UI::Color shadowColor = dark
                ? winrt::Windows::UI::Color{135, 0, 0, 0}
                : winrt::Windows::UI::Color{42, 0, 0, 0};
            effectLayer.Children().Append(makeClone(0.0, 1.0, shadowColor));
        } else if (mode == "outline") {
            winrt::Windows::UI::Color strokeColor = dark
                ? winrt::Windows::UI::Color{235, 0, 0, 0}
                : winrt::Windows::UI::Color{235, 255, 255, 255};
            static constexpr std::array<std::pair<double, double>, 8> kOffsets{{
                {-1.0, -1.0}, {0.0, -1.0}, {1.0, -1.0},
                {-1.0,  0.0},              {1.0,  0.0},
                {-1.0,  1.0}, {0.0,  1.0}, {1.0,  1.0},
            }};
            for (auto const& [dx, dy] : kOffsets) {
                effectLayer.Children().Append(makeClone(dx, dy, strokeColor));
            }
        }
    });
    return container;
}

inline void Text(Parent const& p, Ctx const& ctx, TextProps props) {
    auto content = Bound(ctx, props.content);
    if (props.markdown && content) content = [source = content] { return PlainMarkdown(source()); };
    controls::TextBlock block{nullptr};
    if (props.streaming && content) {
        block = controls::TextBlock();
        block.TextWrapping(xaml::TextWrapping::Wrap);
        ApplyTextStyle(block, props.style);
        BindStreamingText(block, content, Enabled(ctx, props.streaming));
    } else {
        block = TextOf(content);
        ApplyTextStyle(block, props.style);
    }
    if (props.align) {
        std::string_view align = props.align;
        if (align == "center") block.TextAlignment(xaml::TextAlignment::Center);
        else if (align == "trailing") block.TextAlignment(xaml::TextAlignment::Right);
        else if (align == "leading") block.TextAlignment(xaml::TextAlignment::Left);
    }
    if (props.selectable) block.IsTextSelectionEnabled(true);
    if (props.lines && *props.lines > 0.0) {
        block.MaxLines(static_cast<int32_t>((std::max)(1.0, *props.lines)));
        block.TextTrimming(xaml::TextTrimming::CharacterEllipsis);
    }
    BindLen(ctx, props.fontSize, props.animate, [block](double size) { block.FontSize((std::max)(1.0, size)); });
    if (props.bold) {
        auto weight = block.FontWeight();
        Reactive::Run([bold = props.bold, ctx, weight, weak = winrt::make_weak(block)] {
            bool on = R::Truthy(bold(ctx));
            if (auto text = weak.get()) text.FontWeight(on ? WeightNamed("bold") : weight);
        });
    }
    controls::TextBlock over{nullptr};
    std::shared_ptr<LitPlay> rubyPlay;
    if (props.lit.Given()) {
        over = TextOf(content);
        ApplyTextStyle(over, props.style);
        if (props.align) over.TextAlignment(block.TextAlignment());
        over.IsHitTestVisible(false);
        over.Visibility(xaml::Visibility::Collapsed);
        auto place = std::make_shared<LitPlace>();
        auto play = std::make_shared<LitPlay>();
        rubyPlay = play;
        play->shown = winrt::make_weak(block);
        play->above = winrt::make_weak(over);
        auto route = Bound(ctx, props.litPath);
        if (route) {
            block.SizeChanged([play](auto&&, auto&&) {
                if (play->on) SettleLit(play);
            });
            Reactive::Run([lit = props.lit, route, clock = props.litClock, since = props.litSince, ctx, content, play] {
                bool on = lit.Now(ctx) >= 0;
                auto path = on ? winrt::hstring(route()) : winrt::hstring();
                auto text = on && content ? winrt::to_hstring(content()) : winrt::hstring();
                play->clock = on && clock.Given() ? clock.Now(ctx) : 0;
                play->since = on && since.Given() ? since.Now(ctx) : 0;
                bool same = on == play->on && path == play->path && text == play->text;
                play->on = on;
                if (same) return PlayLit(play);
                play->path = path;
                play->text = text;
                play->route = LitRoute(path);
                SettleLit(play);
            });
        }
        else {
            // The characters stand elsewhere once the lines wrap differently.
            block.SizeChanged([place](auto&&, auto&&) { place->whole = -2; });
            Reactive::Run([lit = props.lit, ctx, content, weak = winrt::make_weak(block), above = winrt::make_weak(over), place, play] {
                double count = lit.Now(ctx);
                UpdateRubyLit(play, count);
                auto text = content ? winrt::to_hstring(content()) : winrt::hstring();
                auto shown = weak.get();
                if (!shown) return;
                auto whole = count < 0 ? std::int64_t{-1} : static_cast<std::int64_t>(count);
                if (whole != place->whole || text != place->text) {
                    FadeAfter(shown, text, count);
                    place->whole = whole;
                    place->text = text;
                    place->found = false;
                }
                if (auto copy = above.get()) LightPart(shown, copy, count, *place);
            });
        }
    }
    if (props.lineHeight.Given()) {
        block.LineStackingStrategy(xaml::LineStackingStrategy::BlockLineHeight);
        BindLen(ctx, props.lineHeight, nullptr, [block](double height) { block.LineHeight((std::max)(0.0, height)); });
    }
    BindTextFontFamily(block, ctx, props.style, props.fontFamily, over);
    if (props.emphasis && (std::string_view(props.emphasis) == "secondary" || std::string_view(props.emphasis) == "tertiary")) Secondary(block);
    if (!props.mark && over) {
        controls::Grid holder;
        SetRole(holder, L"bern-text-box");
        holder.Children().Append(block);
        holder.Children().Append(over);
        auto shown = props.effect ? WithTextEffect(holder, block, content, ctx, props) : xaml::FrameworkElement(holder);
        Place(p, Colored(WithRuby(shown, block, over, ctx, props, rubyPlay), props.color));
        return;
    }
    if (!props.mark) {
        auto shown = props.effect ? WithTextEffect(block, block, content, ctx, props) : xaml::FrameworkElement(block);
        Place(p, Colored(WithRuby(shown, block, over, ctx, props, rubyPlay), props.color));
        return;
    }
    // The marks lie behind the text in a layer of their own.
    controls::Grid holder;
    SetRole(holder, L"bern-text-box");
    controls::Canvas layer;
    layer.IsHitTestVisible(false);
    holder.Children().Append(layer);
    holder.Children().Append(block);
    Paint paint{props.mark};
    auto redraw = [weak = winrt::make_weak(block), layer, paint] {
        if (auto text = weak.get()) DrawMarks(text, layer, paint);
    };
    block.SizeChanged([redraw](auto&&, auto&&) { redraw(); });
    // After a new text is laid out.
    Reactive::Run([content, weak = winrt::make_weak(block), redraw] {
        if (content) content();
        if (auto text = weak.get()) {
            auto token = std::make_shared<winrt::event_token>();
            *token = text.LayoutUpdated([weak, token, redraw](auto&&, auto&&) {
                if (auto text = weak.get()) text.LayoutUpdated(*token);
                redraw();
            });
        }
    });
    if (over) holder.Children().Append(over);
    auto shown = props.effect ? WithTextEffect(holder, block, content, ctx, props) : xaml::FrameworkElement(holder);
    Place(p, Colored(WithRuby(shown, block, over, ctx, props, rubyPlay), props.color));
}

struct LabelProps {
    Str title;
    char const* icon = nullptr;
    char const* style = nullptr;
    /// The size of the title and the icon.
    std::optional<double> fontSize;
    char const* color = nullptr;
    /// `display: icon`: the icon alone, the title its accessible name.
    bool iconOnly = false;
};

inline Paint IconForeground(Ctx const& ctx, char const* color, std::optional<Paint> const& styleFg = std::nullopt, bool accent = false) {
    if (color) return Paint{color};
    if (styleFg && styleFg->Given()) return *styleFg;
    if (ctx.foreground && ctx.foreground->Given()) return *ctx.foreground;
    return Paint{accent ? "on_accent" : "icon.primary"};
}

inline void Label(Parent const& p, Ctx const& ctx, LabelProps props) {
    auto title = Bound(ctx, props.title);
    if (props.iconOnly && props.icon) {
        bool shadowed = !ctx.shadows.empty();
        xaml::FrameworkElement icon = shadowed
            ? Icons::Shadowed(ctx, props.icon, props.fontSize.value_or(16), ctx.shadows, IconForeground(ctx, props.color))
            : xaml::FrameworkElement(Icons::Icon(props.icon, props.fontSize.value_or(16)));
        if (title)
            Reactive::Run([icon, title, hasTooltip = ctx.hasTooltip] {
                auto name = title();
                xaml::Automation::AutomationProperties::SetName(icon, name);
                if (!hasTooltip) SetToolTip(icon, winrt::box_value(name));
            });
        Place(p, shadowed ? icon : Colored(icon, props.color));
        return;
    }
    // The icon scales with the text, as a symbol in a label does, and
    // stands a little more than half the text's size before it.
    auto block = TextOf(title);
    block.VerticalAlignment(xaml::VerticalAlignment::Center);
    ApplyTextStyle(block, props.style);
    BindTextFontFamily(block, ctx, props.style, Str{});
    if (props.fontSize) block.FontSize(*props.fontSize);
    double size = block.FontSize();
    controls::StackPanel row;
    row.Orientation(controls::Orientation::Horizontal);
    row.Spacing((std::clamp)(std::round(size * 0.6), 4.0, 12.0));
    if (props.icon) {
        double iconSize = std::round(size * 1.15);
        xaml::FrameworkElement icon = ctx.shadows.empty()
            ? xaml::FrameworkElement(Icons::Icon(props.icon, iconSize))
            : Icons::Shadowed(ctx, props.icon, iconSize, ctx.shadows, IconForeground(ctx, props.color));
        icon.VerticalAlignment(xaml::VerticalAlignment::Center);
        row.Children().Append(icon);
    }
    row.Children().Append(block);
    Place(p, Colored(row, props.color));
}

inline xaml::UIElement Content(TextFn const& text, char const* icon) {
    if (icon && text) {
        controls::StackPanel content;
        content.Orientation(controls::Orientation::Horizontal);
        content.Spacing(8);
        content.Children().Append(Icons::Icon(icon));
        content.Children().Append(TextOf(text));
        return content;
    }
    if (icon) return Icons::Icon(icon);
    return TextOf(text);
}

/// The kinds of a `files:` literal, such as `"video .srt"`.
inline std::vector<std::string> FileWords(char const* kinds) {
    std::vector<std::string> words;
    std::string text = kinds ? kinds : "any";
    std::string word;
    for (char c : text + " ") {
        if (c == ' ' || c == ',') {
            if (!word.empty()) words.push_back(word);
            word.clear();
        } else {
            word += static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
        }
    }
    return words;
}

/// The extension of a file name or URL, lowercase, without the dot.
inline std::string ExtensionOf(std::string const& name) {
    auto path = name.substr(0, name.find_first_of("?#"));
    auto dot = path.find_last_of('.');
    auto slash = path.find_last_of("/\\");
    if (dot == std::string::npos || (slash != std::string::npos && dot < slash)) return {};
    auto ext = path.substr(dot + 1);
    for (auto& c : ext) c = static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    return ext;
}

/// Whether a file named `name` (or at a URL) is one of `kinds`; a `file:`
/// URL of a folder is one only where `kinds` has `folder`.
inline bool Accepts(std::string const& name, char const* kinds) {
    auto words = FileWords(kinds);
    if (std::find(words.begin(), words.end(), "any") != words.end()) return true;
    if (auto path = Host::FilePath(name)) {
        DWORD attributes = GetFileAttributesW(path->c_str());
        if (attributes != INVALID_FILE_ATTRIBUTES && (attributes & FILE_ATTRIBUTE_DIRECTORY))
            return std::find(words.begin(), words.end(), "folder") != words.end();
    }
    auto ext = ExtensionOf(name);
    for (auto const& word : words) {
        if (word == "folder") continue;
        if (word[0] == '.') {
            if (ext == word.substr(1)) return true;
            continue;
        }
        for (auto const& [kind, extensions] : app->catalog.fileKinds)
            if (kind == word && std::find(extensions.begin(), extensions.end(), ext) != extensions.end()) return true;
    }
    return false;
}

/// A `MediaSource` for `url`.
inline Value SourceValue(std::string const& url) { return Value::Record({Value::Text(url)}); }

/// Give a picked or dropped file to `field`: a `MediaSource`, optional one,
/// list of them, or a `String`.
inline void GiveFile(Ctx const& ctx, Field field, std::string const& url) {
    auto const& type = app->catalog.sessions[field.session].fields[field.field].second;
    if (type.kind == BType::Kind::Text) {
        ctx.Write(field, Value::Text(url));
        return;
    }
    auto value = SourceValue(url);
    if (type.kind == BType::Kind::List) {
        ctx.Write(field, Value::List({std::move(value)}));
    } else if (type.kind == BType::Kind::Optional) {
        ctx.Write(field, Value::Some(std::move(value)));
    } else {
        ctx.Write(field, std::move(value));
    }
}

inline void GiveFiles(Ctx const& ctx, Field field, std::vector<std::string> const& urls) {
    auto const& type = app->catalog.sessions[field.session].fields[field.field].second;
    if (type.kind == BType::Kind::List) {
        std::vector<Value> list;
        list.reserve(urls.size());
        for (auto const& url : urls) list.push_back(SourceValue(url));
        ctx.Write(field, Value::List(std::move(list)));
    } else if (!urls.empty()) {
        GiveFile(ctx, field, urls.front());
    }
}

inline void GiveSaveTarget(Ctx const& ctx, Field field, std::string const& url, std::string const& path) {
    auto const& type = app->catalog.sessions[field.session].fields[field.field].second;
    if (type.kind == BType::Kind::Text) {
        ctx.Write(field, Value::Text(path.empty() ? url : path));
        return;
    }
    GiveFile(ctx, field, url);
}

inline void PickFile(Ctx ctx, char const* kinds, std::function<void(std::string const&)> give);
inline void PickFiles(Ctx ctx, char const* kinds, std::function<void(std::vector<std::string> const&)> give);
inline void SaveFile(Ctx ctx, char const* kinds, std::wstring suggested, std::function<void(std::string const&, std::string const&)> give);
inline winrt::fire_and_forget PasteText(Ctx ctx, Field field, std::function<void()> then);

struct MenuItemDef {
    char const* id = "";
    Str label;
    char const* icon = nullptr;
    char const* role = nullptr;
    Get enabled;
    Get checked;
    Act action;
    std::optional<Field> pick;
    std::optional<Field> save;
    Str suggestedName;
    char const* files = nullptr;
    std::optional<Field> paste;
    /// Shown beside the item; the shortcut itself is registered on its own.
    char const* shortcut = nullptr;
    /// The text the shortcut follows instead of `shortcut`.
    Str boundShortcut;
    /// Optional per-item context for entries created inside dynamic `Menu` control flow.
    std::optional<Ctx> ctx;
};

/// Sets a context menu of `items` on `element`, defined after the menus.
inline void ContextMenuOn(Ctx const& ctx, xaml::UIElement const& element, std::vector<std::optional<MenuItemDef>> const& items);

// BEGIN portable gesture state
// These state machines are also compiled on hosts without XAML. All platform
// event adapters below use them; the tests do not substitute a second model.
enum class TapResult { None, Single, Pending, Double };
struct ButtonTaps {
    uint64_t generation = 0, at = 0;
    bool down = false, second = false, pending = false;
    double x = 0, y = 0;
    bool Press(uint64_t now, double px, double py, uint64_t interval, double distanceX, double distanceY) {
        bool twice = pending && now - at <= interval && std::abs(px - x) <= distanceX && std::abs(py - y) <= distanceY;
        bool flush = pending && !twice;
        ++generation;
        pending = false; down = true; second = twice; at = now; x = px; y = py;
        return flush;
    }
    bool Move(double px, double py, double thresholdX, double thresholdY) {
        if (down && (std::abs(px - x) > thresholdX || std::abs(py - y) > thresholdY)) { Cancel(); return true; }
        return false;
    }
    TapResult Click() {
        if (!down) return TapResult::None;
        down = false;
        if (second) { second = false; return TapResult::Double; }
        pending = true;
        return TapResult::Pending;
    }
    TapResult Expire(uint64_t mine) {
        if (mine == generation && pending) { pending = false; return TapResult::Single; }
        return TapResult::None;
    }
    void Cancel() { ++generation; down = second = pending = false; }
};
struct SwipeDrag {
    bool down = false, moving = false, denied = false;
    uint32_t pointer = 0;
    double x = 0, y = 0, from = 0, last = 0;
    static double TrackValue(double px, double py, double width, double height, bool vertical, double low, double high) {
        double span = vertical ? height : width;
        double fraction = 0.0;
        if (span > 0.0) {
            fraction = vertical ? (1.0 - py / span) : (px / span);
            fraction = (std::clamp)(fraction, 0.0, 1.0);
        }
        return (std::clamp)(low + fraction * (high - low), low, high);
    }
    void Begin(uint32_t id, double px, double py, double value) {
        down = true; moving = denied = false; pointer = id; x = px; y = py; from = last = value;
    }
    double BeginTrack(uint32_t id, double px, double py, double width, double height, bool vertical, double low, double high) {
        double value = TrackValue(px, py, width, height, vertical, low, high);
        down = true; moving = true; denied = false; pointer = id; x = px; y = py; from = last = value;
        return value;
    }
    std::optional<double> Move(double px, double py, bool vertical, double threshold, double reach, double low, double high) {
        if (!down || denied) return std::nullopt;
        double along = vertical ? y - py : px - x;
        double across = vertical ? px - x : py - y;
        if (!moving) {
            if (std::abs(across) > threshold && std::abs(across) > std::abs(along)) { denied = true; return std::nullopt; }
            if (std::abs(along) <= threshold || std::abs(along) <= std::abs(across)) return std::nullopt;
            moving = true;
        }
        double value = (std::clamp)(from + along / (std::max)(1.0, reach) * (high - low), low, high);
        if (value == last) return std::nullopt;
        last = value;
        return value;
    }
    std::optional<double> MoveTrack(double px, double py, double width, double height, bool vertical, double low, double high) {
        if (!down || !moving) return std::nullopt;
        double value = TrackValue(px, py, width, height, vertical, low, high);
        if (value == last) return std::nullopt;
        last = value;
        return value;
    }
    bool End() { bool moved = moving; down = moving = false; return moved; }
    void Cancel() { down = moving = false; }
};
// `active = false` can synchronously rebuild a Watch and overwrite the
// draft. Final value, action and commit must all precede cleanup, including
// when any callback throws.
template<class Prepare, class Action, class Commit, class Cleanup>
inline void FinishSwipe(bool continuous, Prepare prepare, Action action, Commit commit, Cleanup cleanup) {
    struct Finally {
        Cleanup& cleanup;
        ~Finally() noexcept(false) { cleanup(); }
    } finally{cleanup};
    if (prepare()) {
        if (!continuous) action();
        commit();
    }
}
// END portable gesture state

// System metrics are physical pixels; XAML pointer positions are logical DIPs.
inline double GestureMetric(xaml::UIElement const& element, int metric) {
    double scale = element.XamlRoot() ? element.XamlRoot().RasterizationScale() : 1.0;
    return (std::max)(1.0, GetSystemMetricsForDpi(metric, static_cast<UINT>(96 * scale)) / scale);
}

#if BERN_WINUI
/// Whether a pointer press on `element` landed inside the window's native
/// trailing caption-button strip while a covering or `under_bars` layer is
/// active. Popup/Dialog/Flyout buttons are not descendants of `win->root` and
/// are excluded so floating chrome is never suppressed.
inline bool PointerHitsCaptionButtons(Win* win, xaml::UIElement const& element, xaml::Input::PointerRoutedEventArgs const& args) {
    if (!win || !win->root || (win->covering.Peek() <= 0 && win->underBars.Peek() <= 0)) return false;
    bool inRoot = false;
    for (xaml::DependencyObject node = element; node; node = media::VisualTreeHelper::GetParent(node)) {
        if (node == win->root) {
            inRoot = true;
            break;
        }
    }
    if (!inRoot) return false;
    try {
        auto pos = args.GetCurrentPoint(win->root).Position();
        return WindowManager::IsPointInCaptionButtons(*win, pos);
    } catch (winrt::hresult_error const&) {
        return false;
    }
}
#endif

inline bool CanStartButtonWindowDrag(Win* win, std::weak_ptr<bool> const& winAlive, std::function<bool()> const& windowDrag) {
    if (!windowDrag || !win || winAlive.expired() || win->closed || !win->hwnd || win->owner || win->Def().passThrough) return false;
    if (win->fullscreen.Peek()) return false;
#if BERN_WINUI
    if (win->window && win->window.AppWindow() &&
        win->window.AppWindow().Presenter().Kind() == winrt::Microsoft::UI::Windowing::AppWindowPresenterKind::FullScreen)
        return false;
#endif
    return windowDrag();
}

inline int ButtonWindowDragThreshold(Win* win) {
    double scale = win ? win->Scale() : 1.0;
    return (std::max)(4, static_cast<int>(std::lround(4.0 * scale)));
}

enum class ButtonDragMove { None, Started, Moved, Ended };

/// Pointer-driven window drag state for `Button(window_drag:)`. Uses XAML
/// pointer capture + `SetWindowPos` (matching `WireDragArea`) instead of
/// posting `WM_NCLBUTTONDOWN(HTCAPTION)`, which stalls under WinUI 3's
/// `InputSite` input thread until mouse release.
struct ButtonWindowDragState {
    bool armed = false;
    bool active = false;
    uint32_t pointerId = 0;
    POINT origin{};
    POINT winOrigin{};

    void Arm(Win* win, std::weak_ptr<bool> const& winAlive, std::function<bool()> const& windowDrag, xaml::Input::PointerRoutedEventArgs const& args) {
        armed = false;
        if (active) return;
        if (args.Pointer().PointerDeviceType() != PointerKind::Mouse || !CanStartButtonWindowDrag(win, winAlive, windowDrag)) return;
        POINT cursor{};
        RECT wr{};
        if (!GetCursorPos(&cursor) || !GetWindowRect(win->hwnd, &wr)) return;
        armed = true;
        pointerId = args.Pointer().PointerId();
        origin = cursor;
        winOrigin = {wr.left, wr.top};
    }

    void Finish(Win* win, std::weak_ptr<bool> const& winAlive, controls::Button const& btn) {
        armed = false;
        if (!active) return;
        active = false;
        if (win && !winAlive.expired() && !win->closed) {
            WindowManager::EndPointerWindowDrag(*win, btn);
        } else if (btn) {
            try { btn.ReleasePointerCaptures(); } catch (winrt::hresult_error const&) {}
        }
    }

    ButtonDragMove Move(Win* win, std::weak_ptr<bool> const& winAlive, std::function<bool()> const& windowDrag, controls::Button const& btn, xaml::Input::PointerRoutedEventArgs const& args) {
        if ((!armed && !active) || pointerId != args.Pointer().PointerId() || args.Pointer().PointerDeviceType() != PointerKind::Mouse) return ButtonDragMove::None;
        if (!WindowManager::IsPointerDragStillPressed(args)) {
            bool wasActive = active;
            Finish(win, winAlive, btn);
            return wasActive ? ButtonDragMove::Ended : ButtonDragMove::None;
        }
        POINT now{};
        if (!GetCursorPos(&now)) return active ? ButtonDragMove::Moved : ButtonDragMove::None;
        bool justStarted = false;
        if (!active) {
            int threshold = ButtonWindowDragThreshold(win);
            if (std::abs(now.x - origin.x) < threshold && std::abs(now.y - origin.y) < threshold) return ButtonDragMove::None;
            armed = false;
            if (!CanStartButtonWindowDrag(win, winAlive, windowDrag)) return ButtonDragMove::None;
            if (IsZoomed(win->hwnd)) {
                RECT maxRect{};
                double ratioX = 0.5;
                int offsetY = 24;
                if (GetWindowRect(win->hwnd, &maxRect) && maxRect.right > maxRect.left) {
                    ratioX = std::clamp(static_cast<double>(now.x - maxRect.left) / static_cast<double>(maxRect.right - maxRect.left), 0.05, 0.95);
                    offsetY = (std::max)(8, static_cast<int>(now.y - maxRect.top));
                }
                ShowWindow(win->hwnd, SW_RESTORE);
                RECT restored{};
                if (GetWindowRect(win->hwnd, &restored)) {
                    int rw = restored.right - restored.left;
                    int rh = restored.bottom - restored.top;
                    origin = now;
                    winOrigin = {
                        now.x - static_cast<int>(std::lround(ratioX * rw)),
                        now.y - (std::min)(offsetY, (std::max)(8, rh / 2))
                    };
                }
            }
            active = true;
            justStarted = true;
            WindowManager::BeginPointerWindowDrag(*win);
            if (btn) {
                try { btn.CapturePointer(args.Pointer()); } catch (winrt::hresult_error const&) {}
            }
        }
        args.Handled(true);
        int nx = winOrigin.x + (now.x - origin.x);
        int ny = winOrigin.y + (now.y - origin.y);
        RECT cur{};
        bool hasCur = GetWindowRect(win->hwnd, &cur) != FALSE;
        if (hasCur) {
            WindowManager::SnapFloatingWindowPos(*win, nx, ny, cur.right - cur.left, cur.bottom - cur.top);
        }
        if (!hasCur || cur.left != nx || cur.top != ny) {
            SetWindowPos(win->hwnd, nullptr, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        return justStarted ? ButtonDragMove::Started : ButtonDragMove::Moved;
    }
};

template <class Point>
inline bool IsPrimaryPointerPress(xaml::Input::PointerRoutedEventArgs const& args, Point const& point) {
    auto kind = args.Pointer().PointerDeviceType();
    auto props = point.Properties();
    if (kind == PointerKind::Mouse) return props.IsLeftButtonPressed();
    if (kind == PointerKind::Touch) return true;
    if (kind == PointerKind::Pen) return !props.IsRightButtonPressed() && !props.IsBarrelButtonPressed();
    return props.IsLeftButtonPressed();
}

inline int64_t RepeatDurationMs(double seconds, double fallback) {
    double resolved = (std::isfinite(seconds) && seconds > 0.0) ? seconds : fallback;
    return (std::max)(int64_t{1}, static_cast<int64_t>(std::llround(resolved * 1000.0)));
}

/// Hold-to-repeat timer state for `Button(repeat:)` and `IconButton(repeat:)`.
/// Uses a `DispatcherQueueTimer` (WinUI 3 & XAML Islands compatible) that fires
/// once after `repeatDelay` and then every `repeatInterval` while the pointer
/// remains pressed inside the button and `enabled && repeat` stay true.
struct ButtonRepeatState : std::enable_shared_from_this<ButtonRepeatState> {
    bool active = false;
    bool repeated = false;
    uint32_t pointerId = 0;
    PointerKind deviceKind = PointerKind::Mouse;
    winrt::Windows::Foundation::Point origin{};
    uint64_t gen = 0;
    dispatching::DispatcherQueueTimer timer{nullptr};
    winrt::event_token tickToken{};

    void Stop() {
        ++gen;
        active = false;
        repeated = false;
        if (timer) {
            timer.Stop();
            if (tickToken.value) {
                timer.Tick(tickToken);
                tickToken = {};
            }
            timer = nullptr;
        }
    }

    template <class OnFire>
    void Arm(controls::Button const& btn, xaml::Input::PointerRoutedEventArgs const& args,
        winrt::Windows::Foundation::Point const& pos, double delaySec, double intervalSec,
        std::function<bool()> const& repeatEnabled, OnFire&& onFire) {
        Stop();
        if (!btn || !btn.IsLoaded() || !btn.IsEnabled() || !repeatEnabled) return;
        if (!Reactive::Untrack([&] { return repeatEnabled(); })) return;
        dispatching::DispatcherQueue queue{nullptr};
#if BERN_WINUI
        queue = btn.DispatcherQueue();
#endif
        if (!queue) queue = dispatching::DispatcherQueue::GetForCurrentThread();
        if (!queue) return;

        active = true;
        repeated = false;
        pointerId = args.Pointer().PointerId();
        deviceKind = args.Pointer().PointerDeviceType();
        origin = pos;
        uint64_t myGen = gen;
        int64_t delayMs = RepeatDurationMs(delaySec, 0.35);
        int64_t intervalMs = RepeatDurationMs(intervalSec, 0.1);

        auto t = queue.CreateTimer();
        t.IsRepeating(false);
        t.Interval(std::chrono::milliseconds(delayMs));
        timer = t;
        auto weakSelf = weak_from_this();
        auto weakBtn = winrt::make_weak(btn);
        auto fireCb = std::forward<OnFire>(onFire);
        tickToken = t.Tick([weakSelf, weakBtn, myGen, intervalMs, repeatEnabled, fireCb](auto&&, auto&&) {
            auto self = weakSelf.lock();
            if (!self || !self->active || self->gen != myGen) return;
            auto b = weakBtn.get();
            if (!b || !b.IsLoaded() || !b.IsEnabled() || !Reactive::Untrack([&] { return repeatEnabled(); })) {
                self->Stop();
                return;
            }
            bool first = !self->repeated;
            self->repeated = true;
            fireCb();
            if (!self->active || self->gen != myGen) return;
            if (!b.IsLoaded() || !b.IsEnabled() || !Reactive::Untrack([&] { return repeatEnabled(); })) {
                self->Stop();
                return;
            }
            if (first && self->timer) {
                self->timer.Stop();
                self->timer.Interval(std::chrono::milliseconds(intervalMs));
                self->timer.IsRepeating(true);
                self->timer.Start();
            }
        });
        t.Start();
    }

    template <class Point>
    bool CheckMoved(controls::Button const& btn, xaml::Input::PointerRoutedEventArgs const& args, Point const& point) {
        if (!active || pointerId != args.Pointer().PointerId()) return false;
        bool stillDown = (deviceKind == PointerKind::Mouse)
            ? point.Properties().IsLeftButtonPressed()
            : args.Pointer().IsInContact();
        if (!stillDown) {
            Stop();
            return true;
        }
        auto pos = point.Position();
        double bw = btn.ActualWidth();
        double bh = btn.ActualHeight();
        if (bw > 0.0 && bh > 0.0 && (pos.X < 0.0 || pos.Y < 0.0 || pos.X > bw || pos.Y > bh)) {
            Stop();
            return true;
        }
        double minDrag = (deviceKind == PointerKind::Touch) ? 16.0 : 8.0;
        double dragX = (std::max)(minDrag, GestureMetric(btn, SM_CXDRAG));
        double dragY = (std::max)(minDrag, GestureMetric(btn, SM_CYDRAG));
        if (std::abs(pos.X - origin.X) > dragX || std::abs(pos.Y - origin.Y) > dragY) {
            Stop();
            return true;
        }
        return false;
    }
};

inline void ButtonClicks(Win* win, controls::Button const& button, std::function<void()> const& single, std::function<void()> const& twice,
    std::function<bool()> const& windowDrag = {}, std::function<bool()> const& repeat = {}, double repeatDelay = 0.35, double repeatInterval = 0.1) {
    std::weak_ptr<bool> winAlive = win ? std::weak_ptr<bool>(win->life) : std::weak_ptr<bool>();
    bool hasRepeat = static_cast<bool>(repeat && single);
    if (!twice) {
        if (!single && !windowDrag) return;
        if (hasRepeat || (win && (windowDrag
#if BERN_WINUI
            || true
#else
            || false
#endif
        ))) {
            struct Guard {
                bool live = true;
                bool suppressed = false;
                uint64_t suppressedGen = 0;
                ButtonWindowDragState drag;
                std::shared_ptr<ButtonRepeatState> repeat;
            };
            auto guard = std::make_shared<Guard>();
            if (hasRepeat) guard->repeat = std::make_shared<ButtonRepeatState>();
            auto weak = winrt::make_weak(button);
            std::shared_ptr<std::function<void()>> deactivateCb;
            if (hasRepeat && win && !winAlive.expired()) {
                deactivateCb = std::make_shared<std::function<void()>>([guard] {
                    if (guard->repeat) guard->repeat->Stop();
                    if (guard->suppressed) {
                        auto gen = guard->suppressedGen;
                        Host::After(std::chrono::milliseconds(0), [guard, gen] {
                            if (guard->suppressedGen == gen) guard->suppressed = false;
                        });
                    }
                });
                win->onDeactivate.push_back(deactivateCb);
            }
            if (hasRepeat) {
                Reactive::Run([repeat, guard] {
                    if (!repeat()) {
                        Reactive::Untrack([&] {
                            if (guard->repeat) guard->repeat->Stop();
                            return 0;
                        });
                    }
                });
            }
            using Handler = xaml::Input::PointerEventHandler;
            button.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(Handler([win, winAlive, guard, windowDrag, hasRepeat, repeat, repeatDelay, repeatInterval, single, weak](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const& args) {
                auto element = sender.as<xaml::UIElement>();
                auto point = args.GetCurrentPoint(element);
                bool primary = hasRepeat ? IsPrimaryPointerPress(args, point) : point.Properties().IsLeftButtonPressed();
                if (!primary) return;
                if (guard->repeat && guard->repeat->active && guard->repeat->pointerId != args.Pointer().PointerId()) return;
                ++guard->suppressedGen;
#if BERN_WINUI
                guard->suppressed = win && !winAlive.expired() && PointerHitsCaptionButtons(win, element, args);
#else
                guard->suppressed = false;
#endif
                if (!guard->suppressed) {
                    guard->drag.Arm(win, winAlive, windowDrag, args);
                    if (guard->repeat) {
                        if (auto btn = weak.get()) {
                            guard->repeat->Arm(btn, args, point.Position(), repeatDelay, repeatInterval, repeat, [guard, single] {
                                if (!guard->live) {
                                    if (guard->repeat) guard->repeat->Stop();
                                    return;
                                }
                                guard->drag.armed = false;
                                ++guard->suppressedGen;
                                guard->suppressed = true;
                                single();
                            });
                        }
                    }
                } else {
                    guard->drag.armed = false;
                    if (guard->repeat) guard->repeat->Stop();
                }
            })), true);
            if (windowDrag || hasRepeat) {
                button.AddHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(Handler([win, winAlive, guard, windowDrag, weak](IInspectable const&, xaml::Input::PointerRoutedEventArgs const& args) {
                    auto btn = weak.get();
                    if (!btn) return;
                    if (windowDrag) {
                        auto outcome = guard->drag.Move(win, winAlive, windowDrag, btn, args);
                        if (outcome == ButtonDragMove::Started) {
                            if (guard->repeat) guard->repeat->Stop();
                            ++guard->suppressedGen;
                            guard->suppressed = true;
                            return;
                        } else if (outcome == ButtonDragMove::Ended && guard->suppressed) {
                            auto gen = guard->suppressedGen;
                            Host::After(std::chrono::milliseconds(0), [guard, gen] {
                                if (guard->suppressedGen == gen) guard->suppressed = false;
                            });
                            return;
                        }
                    }
                    if (guard->repeat && guard->repeat->active) {
                        auto point = args.GetCurrentPoint(btn);
                        guard->repeat->CheckMoved(btn, args, point);
                    }
                })), true);
            }
            if (hasRepeat) {
                button.AddHandler(xaml::UIElement::PointerExitedEvent(), winrt::box_value(Handler([guard](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
                    if (guard->repeat && guard->repeat->active && guard->repeat->pointerId == args.Pointer().PointerId()) {
                        guard->repeat->Stop();
                    }
                })), true);
                button.IsEnabledChanged([guard](IInspectable const& sender, xaml::DependencyPropertyChangedEventArgs const&) {
                    if (auto ctrl = sender.try_as<controls::Control>(); ctrl && !ctrl.IsEnabled()) {
                        if (guard->repeat) guard->repeat->Stop();
                        if (guard->suppressed) {
                            auto gen = guard->suppressedGen;
                            Host::After(std::chrono::milliseconds(0), [guard, gen] {
                                if (guard->suppressedGen == gen) guard->suppressed = false;
                            });
                        }
                    }
                });
            }
            button.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(Handler([win, winAlive, guard, weak](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
                if (guard->repeat && guard->repeat->active && guard->repeat->pointerId == args.Pointer().PointerId()) {
                    guard->repeat->Stop();
                }
                if (guard->drag.pointerId == args.Pointer().PointerId() || guard->drag.active) {
                    guard->drag.Finish(win, winAlive, weak.get());
                }
                if (!guard->suppressed) return;
                auto gen = guard->suppressedGen;
                Host::After(std::chrono::milliseconds(0), [guard, gen] {
                    if (guard->suppressedGen == gen) guard->suppressed = false;
                });
            })), true);
            auto onCanceled = Handler([win, winAlive, guard, weak](auto&&, auto&&) {
                if (guard->repeat) guard->repeat->Stop();
                guard->drag.Finish(win, winAlive, weak.get());
                ++guard->suppressedGen;
                guard->suppressed = false;
            });
            auto onCaptureLost = Handler([win, winAlive, guard, weak](auto&&, auto&&) {
                if (guard->repeat) guard->repeat->Stop();
                guard->drag.Finish(win, winAlive, weak.get());
                if (!guard->suppressed) return;
                auto gen = guard->suppressedGen;
                Host::After(std::chrono::milliseconds(0), [guard, gen] {
                    if (guard->suppressedGen == gen) guard->suppressed = false;
                });
            });
            if (hasRepeat) {
                button.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(onCanceled), true);
                button.AddHandler(xaml::UIElement::PointerCaptureLostEvent(), winrt::box_value(onCaptureLost), true);
            } else {
                button.PointerCanceled(onCanceled);
                button.PointerCaptureLost(onCaptureLost);
            }
            button.AddHandler(xaml::UIElement::PreviewKeyDownEvent(), winrt::box_value(xaml::Input::KeyEventHandler([win, winAlive, guard, weak](auto&&, auto&&) {
                if (guard->repeat) guard->repeat->Stop();
                guard->drag.Finish(win, winAlive, weak.get());
                ++guard->suppressedGen;
                guard->suppressed = false;
            })), true);
            button.Unloaded([win, winAlive, guard, weak](auto&&, auto&&) {
                if (guard->repeat) guard->repeat->Stop();
                guard->drag.Finish(win, winAlive, weak.get());
                ++guard->suppressedGen;
                guard->suppressed = false;
            });
            Reactive::OnCleanup([win, winAlive, guard, weak, deactivateCb] {
                guard->live = false;
                if (guard->repeat) guard->repeat->Stop();
                if (deactivateCb && win && !winAlive.expired()) {
                    std::erase(win->onDeactivate, deactivateCb);
                }
                guard->drag.Finish(win, winAlive, weak.get());
                ++guard->suppressedGen;
                guard->suppressed = false;
            });
            if (single) {
                button.Click([single, guard](auto&&, auto&&) {
                    if (!guard->live) return;
                    if (guard->repeat) guard->repeat->Stop();
                    if (guard->suppressed) {
                        ++guard->suppressedGen;
                        guard->suppressed = false;
                        return;
                    }
                    single();
                });
            }
            return;
        }
        if (single) button.Click([single](auto&&, auto&&) { single(); });
        return;
    }
    struct State {
        ButtonTaps taps;
        bool pointer = false, contact = false, live = true;
        bool suppressed = false;
        uint64_t suppressedGen = 0;
        ButtonWindowDragState drag;
        std::shared_ptr<ButtonRepeatState> repeat;
        uint32_t id = 0;
    };
    auto state = std::make_shared<State>();
    if (hasRepeat) state->repeat = std::make_shared<ButtonRepeatState>();
    auto weak = winrt::make_weak(button);
    std::shared_ptr<std::function<void()>> deactivateCb;
    if (hasRepeat && win && !winAlive.expired()) {
        deactivateCb = std::make_shared<std::function<void()>>([state] {
            if (state->repeat) state->repeat->Stop();
            if (state->suppressed) {
                auto gen = state->suppressedGen;
                Host::After(std::chrono::milliseconds(0), [state, gen] {
                    if (state->suppressedGen == gen) state->suppressed = false;
                });
            }
        });
        win->onDeactivate.push_back(deactivateCb);
    }
    if (hasRepeat) {
        Reactive::Run([repeat, state] {
            if (!repeat()) {
                Reactive::Untrack([&] {
                    if (state->repeat) state->repeat->Stop();
                    return 0;
                });
            }
        });
    }
    using Handler = xaml::Input::PointerEventHandler;
    button.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(Handler([state, single, win, winAlive, windowDrag, hasRepeat, repeat, repeatDelay, repeatInterval, weak](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const& args) {
        auto element = sender.as<xaml::UIElement>();
        auto point = args.GetCurrentPoint(element);
        bool primary = hasRepeat ? IsPrimaryPointerPress(args, point) : point.Properties().IsLeftButtonPressed();
        if (state->contact || !primary) return;
        state->drag.armed = false;
#if BERN_WINUI
        if (win && !winAlive.expired() && PointerHitsCaptionButtons(win, element, args)) {
            if (state->repeat) state->repeat->Stop();
            ++state->suppressedGen;
            state->suppressed = true;
            return;
        }
#endif
        ++state->suppressedGen;
        state->suppressed = false;
        state->drag.Arm(win, winAlive, windowDrag, args);
        state->pointer = state->contact = true;
        state->id = args.Pointer().PointerId();
        bool flush = state->taps.Press(GetTickCount64(), point.Position().X, point.Position().Y, GetDoubleClickTime(),
            GestureMetric(element, SM_CXDOUBLECLK) / 2, GestureMetric(element, SM_CYDOUBLECLK) / 2);
        if (flush && single) single();
        if (state->repeat) {
            if (auto btn = weak.get()) {
                state->repeat->Arm(btn, args, point.Position(), repeatDelay, repeatInterval, repeat, [state, single] {
                    if (!state->live) {
                        if (state->repeat) state->repeat->Stop();
                        return;
                    }
                    state->drag.armed = false;
                    state->taps.Cancel();
                    state->pointer = state->contact = false;
                    ++state->suppressedGen;
                    state->suppressed = true;
                    single();
                });
            }
        }
    })), true);
    button.AddHandler(xaml::UIElement::PointerMovedEvent(), winrt::box_value(Handler([state, win, winAlive, windowDrag, weak](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const& args) {
        if (auto btn = weak.get()) {
            auto outcome = state->drag.Move(win, winAlive, windowDrag, btn, args);
            if (outcome == ButtonDragMove::Started) {
                if (state->repeat) state->repeat->Stop();
                state->taps.Cancel();
                state->pointer = state->contact = false;
                ++state->suppressedGen;
                state->suppressed = true;
                return;
            }
            if (outcome == ButtonDragMove::Moved) return;
            if (outcome == ButtonDragMove::Ended) {
                if (state->suppressed) {
                    auto gen = state->suppressedGen;
                    Host::After(std::chrono::milliseconds(0), [state, gen] {
                        if (state->suppressedGen == gen) state->suppressed = false;
                    });
                }
                return;
            }
            if (state->repeat && state->repeat->active) {
                auto point = args.GetCurrentPoint(btn);
                state->repeat->CheckMoved(btn, args, point);
            }
        }
        if (!state->pointer || state->id != args.Pointer().PointerId()) return;
        auto element = sender.as<xaml::UIElement>();
        auto point = args.GetCurrentPoint(element);
        state->taps.Move(point.Position().X, point.Position().Y, GestureMetric(element, SM_CXDRAG), GestureMetric(element, SM_CYDRAG));
    })), true);
    if (hasRepeat) {
        button.AddHandler(xaml::UIElement::PointerExitedEvent(), winrt::box_value(Handler([state](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
            if (state->repeat && state->repeat->active && state->repeat->pointerId == args.Pointer().PointerId()) {
                state->repeat->Stop();
            }
        })), true);
        button.IsEnabledChanged([state](IInspectable const& sender, xaml::DependencyPropertyChangedEventArgs const&) {
            if (auto ctrl = sender.try_as<controls::Control>(); ctrl && !ctrl.IsEnabled()) {
                if (state->repeat) state->repeat->Stop();
                if (state->suppressed) {
                    auto gen = state->suppressedGen;
                    Host::After(std::chrono::milliseconds(0), [state, gen] {
                        if (state->suppressedGen == gen) state->suppressed = false;
                    });
                }
            }
        });
    }
    button.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(Handler([state, win, winAlive, weak](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        if (state->repeat && state->repeat->active && state->repeat->pointerId == args.Pointer().PointerId()) {
            state->repeat->Stop();
        }
        if (state->drag.pointerId == args.Pointer().PointerId() || state->drag.active) {
            state->drag.Finish(win, winAlive, weak.get());
        }
        if (state->suppressed) {
            auto gen = state->suppressedGen;
            Host::After(std::chrono::milliseconds(0), [state, gen] {
                if (state->suppressedGen == gen) state->suppressed = false;
            });
        }
        if (state->id != args.Pointer().PointerId()) return;
        state->contact = false;
        auto generation = state->taps.generation;
        // The native Button class handler emits Click on this same event.
        Host::After(std::chrono::milliseconds(0), [state, generation] {
            if (state->taps.generation != generation) return;
            state->pointer = false;
            if (state->taps.down) state->taps.Cancel();
        });
    })), true);
    auto onCanceled = Handler([state, win, winAlive, weak](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        if (state->repeat) state->repeat->Stop();
        if (state->drag.pointerId == args.Pointer().PointerId() || state->drag.active) {
            state->drag.Finish(win, winAlive, weak.get());
        }
        if (state->suppressed) {
            ++state->suppressedGen;
            state->suppressed = false;
        }
        if (state->id != args.Pointer().PointerId()) return;
        state->taps.Cancel(); state->pointer = state->contact = false;
    });
    auto onCaptureLost = Handler([state, win, winAlive, weak](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
        if (state->repeat) state->repeat->Stop();
        if (state->drag.pointerId == args.Pointer().PointerId() || state->drag.active) {
            state->drag.Finish(win, winAlive, weak.get());
        }
        if (state->suppressed) {
            auto gen = state->suppressedGen;
            Host::After(std::chrono::milliseconds(0), [state, gen] {
                if (state->suppressedGen == gen) state->suppressed = false;
            });
        }
        if (state->id != args.Pointer().PointerId()) return;
        state->contact = false;
        auto generation = state->taps.generation;
        // ReleasePointerCapture may precede Click in the native release
        // handler. Only a press that did not become a click is canceled.
        Host::After(std::chrono::milliseconds(0), [state, generation] {
            if (state->taps.generation != generation) return;
            state->pointer = false;
            if (state->taps.down) state->taps.Cancel();
        });
    });
    if (hasRepeat) {
        button.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(onCanceled), true);
        button.AddHandler(xaml::UIElement::PointerCaptureLostEvent(), winrt::box_value(onCaptureLost), true);
    } else {
        button.PointerCanceled(onCanceled);
        button.PointerCaptureLost(onCaptureLost);
    }
    button.AddHandler(xaml::UIElement::PreviewKeyDownEvent(), winrt::box_value(xaml::Input::KeyEventHandler([state, win, winAlive, weak](auto&&, auto&&) {
        if (state->repeat) state->repeat->Stop();
        state->drag.Finish(win, winAlive, weak.get());
        state->taps.Cancel(); state->pointer = state->contact = false;
        ++state->suppressedGen; state->suppressed = false;
    })), true);
    button.Click([state, single, twice, weak](auto&&, auto&&) {
        if (!state->live) return;
        if (state->repeat) state->repeat->Stop();
        if (state->suppressed) {
            ++state->suppressedGen;
            state->suppressed = false;
            return;
        }
        if (!state->pointer) {
            state->taps.Cancel();
            if (single) single();
            return;
        }
        state->pointer = false;
        auto outcome = state->taps.Click();
        if (outcome == TapResult::Double) twice();
        else if (outcome == TapResult::Pending) {
            auto generation = state->taps.generation;
            Host::After(std::chrono::milliseconds(GetDoubleClickTime()), [state, single, generation, weak] {
                auto button = weak.get();
                if (state->taps.Expire(generation) == TapResult::Single && state->live && button && button.IsLoaded() && button.IsEnabled() && single) single();
            });
        }
    });
    button.Unloaded([state, win, winAlive, weak](auto&&, auto&&) {
        if (state->repeat) state->repeat->Stop();
        state->drag.Finish(win, winAlive, weak.get());
        state->taps.Cancel(); state->pointer = state->contact = false;
        ++state->suppressedGen; state->suppressed = false;
    });
    Reactive::OnCleanup([state, win, winAlive, weak, deactivateCb] {
        state->live = false;
        if (state->repeat) state->repeat->Stop();
        if (deactivateCb && win && !winAlive.expired()) {
            std::erase(win->onDeactivate, deactivateCb);
        }
        state->drag.Finish(win, winAlive, weak.get());
        state->taps.Cancel(); state->pointer = state->contact = false;
        ++state->suppressedGen; state->suppressed = false;
    });
}

struct PointerEventsProps {
    Act doubleTap;
    std::vector<std::optional<MenuItemDef>> menu;
    Act wheelUp;
    Act wheelDown;
    Act hover;
    double hoverDelay = 0;
    std::optional<Field> hoverState;
    /// The element is a native control (a slider): its parts are its own,
    /// and it may handle the pointer before its events do.
    bool own = false;
};

/// Whether a double tap on `source` is a control's inside `owner`, such
/// as twice on a button of a video's control bar, rather than the owner's.
inline bool TapInControl(IInspectable const& source, xaml::DependencyObject const& owner) {
    try {
        for (auto node = source.try_as<xaml::DependencyObject>(); node && node != owner; node = media::VisualTreeHelper::GetParent(node))
            if (node.try_as<controls::Primitives::ButtonBase>() || node.try_as<controls::Slider>() || node.try_as<controls::ToggleSwitch>() ||
                node.try_as<controls::TextBox>() || node.try_as<controls::Primitives::Selector>())
                return true;
    } catch (winrt::hresult_error const&) {
    }
    return false;
}

/// The pointer events an element declares, on the elements `build` makes:
/// a double click or tap, a context menu, and turns of the wheel. The
/// handlers go on those elements themselves, so the layout stays as it is
/// and single clicks still reach what they show.
inline void PointerEvents(Parent const& p, Ctx const& ctx, PointerEventsProps props, Build const& build) {
    if (!p.region) return build(p, ctx);
    auto before = p.region->items.size();
    build(p, ctx);
    std::vector<xaml::UIElement> made;
    for (auto i = before; i < p.region->items.size(); ++i)
        if (auto const& element = p.region->items[i].element) made.push_back(element);
    auto live = std::make_shared<bool>(true);
    Reactive::OnCleanup([live] { *live = false; });
    auto twice = Run(ctx, props.doubleTap);
    auto up = Run(ctx, props.wheelUp), down = Run(ctx, props.wheelDown);
    auto hover = Run(ctx, props.hover);
    auto hoverState = props.hoverState;
    double hoverDelay = props.hoverDelay;
    bool own = props.own;
    std::weak_ptr<bool> winAlive = ctx.win ? std::weak_ptr<bool>(ctx.win->life) : std::weak_ptr<bool>();
    for (auto const& element : made) {
        // A XAML Panel with a null Background is transparent to hit-testing:
        // give it a transparent brush so empty areas of Stack/Column/Row/Grid
        // still receive DoubleTap, ContextMenu, Hover and Wheel events.
        if (auto panel = element.try_as<controls::Panel>(); panel && !panel.Background()) {
            panel.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
        }
        // An owner inside takes the event first and marks it handled; only
        // a native control's own handling is looked past.
        if (twice)
            element.AddHandler(xaml::UIElement::DoubleTappedEvent(), winrt::box_value(xaml::Input::DoubleTappedEventHandler([live, twice, own](IInspectable const& sender, xaml::Input::DoubleTappedRoutedEventArgs const& args) {
                if (!*live || (!own && TapInControl(args.OriginalSource(), sender.as<xaml::DependencyObject>()))) return;
                args.Handled(true);
                twice();
            })), own);
        if (!props.menu.empty()) ContextMenuOn(ctx, element, props.menu);
        if (hover || hoverState) {
            auto timer = std::make_shared<dispatching::DispatcherQueueTimer>(nullptr);
            auto token = std::make_shared<winrt::event_token>();
            auto inside = std::make_shared<bool>(false);
            auto stopTimer = [timer, token] {
                if (*timer) {
                    timer->Stop();
                    if (token->value) {
                        timer->Tick(*token);
                        *token = {};
                    }
                    *timer = nullptr;
                }
            };
            auto leave = [ctx, hoverState, inside, stopTimer, winAlive](bool deferWrite) {
                bool wasInside = *inside;
                *inside = false;
                stopTimer();
                if (!wasInside || !hoverState) return;
                auto field = *hoverState;
                if (deferWrite) {
                    Host::Post([ctx, field, winAlive] {
                        if (winAlive.expired()) return;
                        if (R::Truthy(ctx.Peek(field))) ctx.Write(field, Value::Bool(false));
                    });
                } else if (R::Truthy(ctx.Peek(field))) {
                    ctx.Write(field, Value::Bool(false));
                }
            };
            Reactive::OnCleanup([live, leave] {
                *live = false;
                leave(true);
            });
            using PointerHandler = xaml::Input::PointerEventHandler;
            element.AddHandler(xaml::UIElement::PointerEnteredEvent(), winrt::box_value(PointerHandler([live, ctx, hover, hoverState, hoverDelay, timer, token, inside, stopTimer](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const&) {
                if (!*live) return;
                if (auto ctrl = sender.try_as<controls::Control>(); ctrl && !ctrl.IsEnabled()) return;
                if (*inside) return;
                stopTimer();
                *inside = true;
                if (hoverState && !R::Truthy(ctx.Peek(*hoverState))) {
                    ctx.Write(*hoverState, Value::Bool(true));
                }
                if (!hover) return;
                if (hoverDelay <= 0) {
                    hover();
                    return;
                }
                dispatching::DispatcherQueue queue{ nullptr };
#if BERN_WINUI
                if (auto el = sender.try_as<xaml::UIElement>()) queue = el.DispatcherQueue();
#endif
                if (!queue) queue = dispatching::DispatcherQueue::GetForCurrentThread();
                if (!queue) return;
                auto t = queue.CreateTimer();
                t.IsRepeating(false);
                auto ms = static_cast<int64_t>((std::max)(1.0, std::round(hoverDelay * 1000.0)));
                t.Interval(std::chrono::milliseconds(ms));
                *timer = t;
                *token = t.Tick([live, hover, timer, token](auto&&, auto&&) {
                    if (*timer) {
                        timer->Stop();
                        if (token->value) {
                            timer->Tick(*token);
                            *token = {};
                        }
                        *timer = nullptr;
                    }
                    if (*live) hover();
                });
                t.Start();
            })), true);
            element.AddHandler(xaml::UIElement::PointerExitedEvent(), winrt::box_value(PointerHandler([leave](auto&&, auto&&) { leave(false); })), true);
            element.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(PointerHandler([leave](auto&&, auto&&) { leave(false); })), true);
            if (auto fe = element.try_as<xaml::FrameworkElement>()) {
                fe.Unloaded([leave](auto&&, auto&&) { leave(true); });
            }
            if (auto ctrl = element.try_as<controls::Control>()) {
                ctrl.IsEnabledChanged([leave](IInspectable const& sender, xaml::DependencyPropertyChangedEventArgs const&) {
                    if (auto c = sender.try_as<controls::Control>(); c && !c.IsEnabled()) leave(false);
                });
            }
        }
        if (!up && !down) continue;
        auto rest = std::make_shared<int32_t>(0);
        auto takeWheel = [live, up, down, rest](int32_t delta) -> bool {
            if (!*live || delta == 0) return false;
            auto const& action = delta > 0 ? up : down;
            if (!action) return false;
            if ((delta > 0) != (*rest > 0)) *rest = 0;
            *rest += delta;
            // A touchpad turns in small steps; a notch of a wheel is one
            // action, however many steps make it.
            while (*live && *rest >= WHEEL_DELTA) {
                *rest -= WHEEL_DELTA;
                if (up) up();
            }
            while (*live && *rest <= -WHEEL_DELTA) {
                *rest += WHEEL_DELTA;
                if (down) down();
            }
            return true;
        };
        if (!own) {
            if (auto framework = element.try_as<xaml::FrameworkElement>()) {
                auto key = winrt::box_value(L"bern.wheel");
                auto resources = framework.Resources();
                std::function<bool(int32_t)> prev;
                if (resources.HasKey(key))
                    if (auto existing = winrt::get_self<WheelHook>(resources.Lookup(key))) prev = existing->turn;
                auto hook = winrt::make_self<WheelHook>();
                hook->turn = [prev, takeWheel](int32_t delta) { return (prev && prev(delta)) || takeWheel(delta); };
                resources.Insert(key, hook.as<IInspectable>());
            }
        }
        element.AddHandler(xaml::UIElement::PointerWheelChangedEvent(), winrt::box_value(xaml::Input::PointerEventHandler([takeWheel](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const& args) {
            // A touchpad pinch arrives as a wheel with Control, which is
            // `Pinch`'s; the key state shows it where the modifiers do not.
            bool control = (args.KeyModifiers() & winrt::Windows::System::VirtualKeyModifiers::Control) == winrt::Windows::System::VirtualKeyModifiers::Control ||
                GetKeyState(VK_CONTROL) < 0;
            auto properties = args.GetCurrentPoint(sender.as<xaml::UIElement>()).Properties();
            if (control || properties.IsHorizontalMouseWheel()) return;
            // The element takes the turn: an enclosing scroll view does not
            // scroll as well.
            if (takeWheel(properties.MouseWheelDelta())) args.Handled(true);
        })), own);
    }
}

struct ButtonProps {
    char const* id = "";
    Str label;
    char const* icon = nullptr;
    char const* role = nullptr;
    char const* prominence = nullptr;
    char const* cursor = nullptr;
    Get enabled;
    Act action;
    StyleDef const* style = nullptr;
    /// `pick:`: the session field a chosen file goes into before the
    /// action runs.
    std::optional<Field> pick;
    std::optional<Field> save;
    Str suggestedName;
    char const* files = nullptr;
    /// `paste:`: the draft the clipboard's text goes into before the action
    /// runs.
    std::optional<Field> paste;
    std::optional<ControlShape> shape;
    /// `width: fill`: across its container.
    bool fill = false;
    std::optional<double> iconSize;
    /// `ContextMenu`: what a secondary click or pressing and holding opens.
    std::vector<std::optional<MenuItemDef>> menu;
    Act doubleTap;
    Get windowDrag;
    Get repeat;
    double repeatDelay = 0.35;
    double repeatInterval = 0.1;
};

/// What a button does: its action, after asking for a file with `pick` or
/// `save`, or reading the clipboard with `paste`. `give` is what external
/// entries (`ui.set_file`) and the open panel use.
struct ButtonRun {
    std::function<void()> activate;
    std::function<void(std::string const&)> give;
};

inline ButtonRun RunOf(Ctx const& ctx, std::optional<Field> pick, char const* files, Act const& action, std::optional<Field> paste = std::nullopt, std::optional<Field> save = std::nullopt, Str const& suggestedName = nullptr) {
    ButtonRun run;
    auto act = Run(ctx, action);
    if (paste) {
        run.activate = [ctx, field = *paste, act] { PasteText(ctx, field, act); };
        return run;
    }
    if (save) {
        auto field = *save;
        auto suggested = suggestedName ? Bound(ctx, suggestedName) : nullptr;
        run.give = [ctx, field, act](std::string const& url) {
            GiveSaveTarget(ctx, field, url, "");
            if (act) act();
        };
        run.activate = [ctx, field, files, suggested, act] {
            std::wstring name = suggested ? std::wstring(suggested()) : std::wstring();
            SaveFile(ctx, files ? files : "any", std::move(name), [ctx, field, act](std::string const& url, std::string const& path) {
                GiveSaveTarget(ctx, field, url, path);
                if (act) act();
            });
        };
        return run;
    }
    if (!pick) {
        run.activate = act;
        return run;
    }
    auto field = *pick;
    run.give = [ctx, field, act](std::string const& url) {
        GiveFile(ctx, field, url);
        if (act) act();
    };
    bool isList = app->catalog.sessions[field.session].fields[field.field].second.kind == BType::Kind::List;
    if (isList) {
        run.activate = [ctx, field, files, act] {
            PickFiles(ctx, files ? files : "any", [ctx, field, act](std::vector<std::string> const& urls) {
                GiveFiles(ctx, field, urls);
                if (act) act();
            });
        };
    } else {
        run.activate = [ctx, files, give = run.give] { PickFile(ctx, files ? files : "any", give); };
    }
    return run;
}

inline bool LookHasTransform(Look const& look) {
    return look.offsetX.has_value() || look.offsetY.has_value() || look.scaleX.has_value() || look.scaleY.has_value() || look.opacity.has_value();
}

inline bool StyleHasTransform(StyleDef const& style) {
    if (LookHasTransform(style.base)) return true;
    for (auto const* st : {&style.hover, &style.pressed, &style.selected, &style.focus, &style.disabled})
        if (*st && LookHasTransform(**st)) return true;
    return false;
}

/// When a subtle/frameless button overrides hover/pressed fills without a base
/// background (or border), seed explicit transparent base/disabled entries so
/// `ApplyThemedPaints` matches their zero-alpha RGB to the hover color and
/// WinUI 3's `BrushTransition` fades cleanly without passing through dark gray.
inline void SeedTransparentButtonBase(std::vector<std::pair<std::wstring, Paint>>& resources, std::wstring const& prefix) {
    auto hasKey = [&](std::wstring const& key) {
        for (auto const& [k, _] : resources)
            if (k == key) return true;
        return false;
    };
    std::wstring bg = prefix + L"Background";
    if (!hasKey(bg) && (hasKey(bg + L"PointerOver") || hasKey(bg + L"Pressed"))) {
        resources.emplace_back(bg, Paint{"transparent"});
        if (!hasKey(bg + L"Disabled")) resources.emplace_back(bg + L"Disabled", Paint{"transparent"});
    }
    std::wstring border = prefix + L"BorderBrush";
    if (!hasKey(border) && (hasKey(border + L"PointerOver") || hasKey(border + L"Pressed"))) {
        resources.emplace_back(border, Paint{"transparent"});
        if (!hasKey(border + L"Disabled")) resources.emplace_back(border + L"Disabled", Paint{"transparent"});
    }
}

/// Show `style!`'s look on a button: its lightweight resources, corner,
/// padding and size; its scale, offset, opacity and shadow on `moving`.
inline void StyleButton(controls::Button const& button, xaml::UIElement const& moving, StyleDef const* style, std::shared_ptr<ShadowImage> shadow = nullptr,
    std::shared_ptr<ContentShadow> cast = nullptr, std::shared_ptr<ShadowedIconState> selfShadowedIcon = nullptr,
    Paint defaultIconForeground = Paint{"icon.primary"}, bool accent = false, bool transparentBase = false) {
    if (!style) return;
    if (style->draws) {
        std::wstring prefix = accent ? L"AccentButton" : L"Button";
        auto resources = ButtonResources(*style, accent ? L"AccentButton" : L"Button");
        if (transparentBase && !resources.empty()) SeedTransparentButtonBase(resources, prefix);
        if (!resources.empty()) ApplyThemedPaints(button, resources);
    }
    if (style->corner) button.CornerRadius(xaml::CornerRadius{*style->corner, *style->corner, *style->corner, *style->corner});
    if (style->padding) button.Padding(xaml::Thickness{*style->padding, *style->padding, *style->padding, *style->padding});
    if (style->size) {
        std::string_view size = style->size;
        double height = size == "small" ? 24 : size == "large" ? 42 : size == "extra_large" ? 52 : 32;
        double font = size == "small" ? 12 : size == "large" ? 15 : size == "extra_large" ? 17 : 14;
        double inline_ = size == "small" ? 8 : size == "large" ? 18 : size == "extra_large" ? 22 : 12;
        button.MinHeight(height);
        button.MinWidth(height);
        button.FontSize(font);
        if (!style->padding) button.Padding(xaml::Thickness{inline_, 0, inline_, 0});
    }
    bool hasShadow = static_cast<bool>(shadow || cast);
    bool hasIconFg = static_cast<bool>(selfShadowedIcon);
    auto needsState = [hasShadow, hasIconFg](std::optional<Look> const& st) {
        return st && (LookHasTransform(*st) || st->quiet || st->system || (hasShadow && st->shadow) || (hasIconFg && st->foreground));
    };
    uint8_t trackMask = 0;
    if (needsState(style->hover)) trackMask |= kTrackHover;
    if (needsState(style->pressed)) trackMask |= kTrackPressed;
    if (needsState(style->focus)) trackMask |= kTrackFocus;
    if (needsState(style->disabled)) trackMask |= kTrackDisabled;
    if (trackMask == 0 && !LookHasTransform(style->base) && !hasShadow && !hasIconFg) return;

    auto state = std::make_shared<StyleState>();
    auto initialized = std::make_shared<bool>(false);
    auto changed = [weak = winrt::make_weak(moving), weakButton = winrt::make_weak(button), style, state, shadow, cast, selfShadowedIcon, defaultIconForeground, initialized] {
        auto element = weak.get();
        if (!element) return;
        MoveTo(element, *style, *state);
        if (shadow || cast || selfShadowedIcon) {
            bool quiet = false, system = false;
            auto look = Merged(*style, state->selected, state->hover, state->pressed, state->focus, state->disabled, quiet, system);
            if (selfShadowedIcon) selfShadowedIcon->SetForeground(look.foreground ? *look.foreground : defaultIconForeground);
            if (shadow || cast) {
                static Motion const fade{0.25, 1};
                if (look.shadow) {
                    auto [radius, y, opacity] = *look.shadow;
                    if (cast) {
                        cast->SetActive(true);
                        cast->Set(radius, y, opacity);
                    }
                    if (shadow) {
                        bool sizeChanged = false;
                        if (auto b = weakButton.get(); b && b.ActualWidth() > 0 && b.ActualHeight() > 0) {
                            double nextWidth = b.ActualWidth();
                            double nextHeight = b.ActualHeight();
                            double nextScale = ScaleOf(b);
                            if (nextWidth != shadow->width || nextHeight != shadow->height || nextScale != shadow->scale) {
                                shadow->width = nextWidth;
                                shadow->height = nextHeight;
                                shadow->scale = nextScale;
                                sizeChanged = true;
                            }
                        }
                        if (sizeChanged || radius != shadow->radius || y != shadow->y || opacity != shadow->opacity || !shadow->bitmap) {
                            shadow->radius = radius;
                            shadow->y = y;
                            shadow->opacity = opacity;
                            shadow->Draw();
                        }
                    }
                } else if (cast) {
                    cast->SetActive(false);
                }
                xaml::UIElement shown = shadow ? xaml::UIElement(shadow->host) : xaml::UIElement(cast->host);
                double targetOpacity = look.shadow ? 1 : 0;
                if (!*initialized) {
                    *initialized = true;
                    if (targetOpacity <= 0) {
                        shown.Visibility(xaml::Visibility::Collapsed);
                    } else {
                        shown.Visibility(xaml::Visibility::Visible);
                        LayerSet(shown, "state", 0, 0, 1, 1, targetOpacity);
                    }
                } else {
                    if (targetOpacity > 0 && shown.Visibility() != xaml::Visibility::Visible) {
                        shown.Visibility(xaml::Visibility::Visible);
                        if (!ExistingLayers(shown)) LayerSet(shown, "state", 0, 0, 1, 1, 0.0);
                    }
                    if (ExistingLayers(shown) || targetOpacity > 0) {
                        LayerTo(shown, "state", 0, 0, 1, 1, targetOpacity, &fade);
                    }
                }
            } else {
                *initialized = true;
            }
        }
    };
    if (trackMask != 0) TrackState(button, state, changed, trackMask);
    changed();
}

/// Whether a style draws no surface in any state, as a bare glyph's.
inline bool Surfaceless(StyleDef const& style) {
    auto bare = [](Look const& look) { return !look.background && !look.border && !look.fill; };
    for (auto const* state : {&style.hover, &style.pressed, &style.selected, &style.focus, &style.disabled})
        if (*state && !bare(**state)) return false;
    return bare(style.base);
}

/// A styled control with a shadow: the shadow behind it, both moving
/// together in a wrapper. Returns the wrapper (or `button` directly when the
/// style defines neither shadow nor transforms). A control without a surface
/// casts the shadow from what it shows (`cast`), one with a surface from
/// its shape (`shadow`).
inline xaml::UIElement Shadowed(controls::Button const& button, StyleDef const* style, std::shared_ptr<ShadowImage>& shadow, std::shared_ptr<ContentShadow>& cast) {
    bool shadows = style->base.shadow || (style->hover && style->hover->shadow) || (style->pressed && style->pressed->shadow);
    if (!shadows) {
        if (!StyleHasTransform(*style)) return button;
        return Wrap(button);
    }
    auto wrapper = Wrap(button);
    if (Surfaceless(*style)) {
        cast = std::make_shared<ContentShadow>();
        cast->SetActive(false);
        cast->host.Visibility(xaml::Visibility::Collapsed);
        wrapper.Children().InsertAt(0, cast->host);
        cast->Follow(button);
        auto disposed = std::make_shared<bool>(false);
        wrapper.Unloaded([cast, disposed](auto&&, auto&&) {
            if (*disposed) cast->Detach();
        });
        Reactive::OnCleanup([cast, disposed, weak = winrt::make_weak(wrapper)] {
            *disposed = true;
            auto grid = weak.get();
            if (!grid || !grid.IsLoaded()) cast->Detach();
        });
        return wrapper;
    }
    shadow = std::make_shared<ShadowImage>();
    shadow->corner = style->corner.value_or(4);
    shadow->host.Visibility(xaml::Visibility::Collapsed);
    wrapper.Children().InsertAt(0, shadow->host);
    button.SizeChanged([weak = std::weak_ptr<ShadowImage>(shadow), button = winrt::make_weak(button)](auto&&, xaml::SizeChangedEventArgs const& args) {
        auto image = weak.lock();
        auto control = button.get();
        if (!image || !control) return;
        image->width = args.NewSize().Width;
        image->height = args.NewSize().Height;
        image->scale = ScaleOf(control);
        if (image->radius > 0 && image->opacity > 0) image->Draw();
    });
    return wrapper;
}

/// Take the keyboard focus to `control`, while it lives.
inline std::function<void()> FocusOf(controls::Control const& control) {
    return [weak = winrt::make_weak(control)] {
        if (auto control = weak.get()) control.Focus(xaml::FocusState::Programmatic);
    };
}

/// `default_focus`: the keyboard focus starts on the control `id` once it
/// is on screen, unless something in its window has it.
inline void DefaultFocus(Ctx const& ctx, char const* id) {
    if (!ctx.win || !ctx.win->root) return;
    // The one-shot focus timer must see a fully attached, active window.
    if (ctx.win->initialChromePending) ctx.win->initialFocusRequested = true;
    auto target = ctx.Target(id);
    Host::After(std::chrono::milliseconds(0), [target, root = winrt::make_weak(ctx.win->root)] {
        auto element = root.get();
        if (!element || !element.XamlRoot()) return;
        auto focused = xaml::Input::FocusManager::GetFocusedElement(element.XamlRoot());
        if (focused && focused.try_as<controls::Control>()) return;
        for (auto const& [token, entry] : Controls::entries) {
            if (!entry.IsShown()) continue;
            if (entry.target == target && entry.actions.focus) {
                entry.actions.focus();
                return;
            }
        }
    });
}

/// `auto_focus`: focuses an input control `id` once when it mounts, even if
/// another control in its window already holds focus.
inline void AutoFocus(Ctx const& ctx, char const* id) {
    if (!ctx.win || !ctx.win->root) return;
    if (ctx.win->initialChromePending) ctx.win->initialFocusRequested = true;
    auto target = ctx.Target(id);
    Host::After(std::chrono::milliseconds(0), [target, root = winrt::make_weak(ctx.win->root)] {
        auto element = root.get();
        if (!element || !element.XamlRoot()) return;
        for (auto const& [token, entry] : Controls::entries) {
            if (!entry.IsShown()) continue;
            if (entry.target == target && entry.actions.focus) {
                entry.actions.focus();
                return;
            }
        }
    });
}

inline void ApplyButtonCursor(controls::Button const& button, char const* cursor) {
    if (!cursor || std::string_view(cursor) != "pointer") return;
#if BERN_WINUI
    button.as<xaml::IUIElementProtected>().ProtectedCursor(
        winrt::Microsoft::UI::Input::InputSystemCursor::Create(winrt::Microsoft::UI::Input::InputSystemCursorShape::Hand));
#else
    auto weak = winrt::make_weak(button);
    auto hand = [weak](auto&&, auto&&) {
        if (auto current = weak.get(); current && current.IsEnabled()) SetCursor(LoadCursorW(nullptr, IDC_HAND));
    };
    button.PointerEntered(hand);
    button.PointerMoved(hand);
#endif
}

/// The widest border a style draws in any state; 0 when it draws none.
inline double BorderWidth(StyleDef const& style) {
    double width = 0;
    for (auto look : {std::optional<Look>(style.base), style.hover, style.pressed, style.selected, style.focus, style.disabled})
        if (look && look->border) width = (std::max)(width, look->borderWidth.value_or(1.0));
    return width;
}

inline void Button(Parent const& p, Ctx const& ctx, ButtonProps props) {
    controls::Button button;
    ApplyButtonCursor(button, props.cursor);
    auto text = Bound(ctx, props.label);
    button.Content(Content(text, props.icon));
    std::string_view prominence = props.prominence ? props.prominence : "";
    std::string_view role = props.role ? props.role : "";
    bool accentStyle = false;
    bool plain = prominence == "plain";
    if (prominence == "prominent") {
        if (auto accent = Styles::Named(L"AccentButtonStyle")) {
            button.Style(accent);
            accentStyle = true;
        }
    } else if (plain) {
        Styles::MakeSubtle(button);
        double border = props.style ? BorderWidth(*props.style) : 0;
        button.BorderThickness(xaml::Thickness{border, border, border, border});
    } else if (role == "destructive") {
        Styles::MakeCritical(button);
    }
    BindName(button, text);
    auto isEnabled = Enabled(ctx, props.enabled);
    if (isEnabled) Reactive::Run([button, isEnabled] { button.IsEnabled(isEnabled()); });
    auto run = RunOf(ctx, props.pick, props.files, props.action, props.paste, props.save, props.suggestedName);
    auto drag = props.windowDrag ? std::function<bool()>([ctx, get = props.windowDrag] { return R::Truthy(get(ctx)); }) : std::function<bool()>{};
    auto repeat = props.repeat ? std::function<bool()>([ctx, get = props.repeat] { return R::Truthy(get(ctx)); }) : std::function<bool()>{};
    ButtonClicks(ctx.win, button, run.activate, Run(ctx, props.doubleTap), drag, repeat, props.repeatDelay, props.repeatInterval);
    Controls::Register(ctx, props.id, "button", text, isEnabled, Actions{.activate = run.activate, .focus = FocusOf(button), .setFile = run.give, .files = props.files});
    if (!props.menu.empty()) ContextMenuOn(ctx, button, props.menu);
    xaml::UIElement shown = button;
    bool sized = props.shape && props.shape->height.Given();
    ShapeControl(ctx, button, props.shape);
    if (props.fill || p.fillRows) {
        button.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        if (p.fillRows && !props.fill) button.HorizontalContentAlignment(xaml::HorizontalAlignment::Left);
        SetRole(button, L"bern-fill-width");
    } else {
        KeepWidth(button);
    }
    if (props.style) {
        std::shared_ptr<ShadowImage> shadow;
        std::shared_ptr<ContentShadow> cast;
        auto wrapper = Shadowed(button, props.style, shadow, cast);
        StyleButton(button, wrapper, props.style, shadow, cast, nullptr, Paint{"icon.primary"}, accentStyle, plain);
        if (!plain) {
            if (double border = BorderWidth(*props.style); border > 0)
                button.BorderThickness(xaml::Thickness{border, border, border, border});
        }
        if (sized) button.MinHeight(0);
        shown = wrapper;
    }
    if (p.isList && !ctx.toolbar) p.Add(Card(shown));
    else p.Add(shown);
}

/// A button showing its content instead of a label: no frame of its own,
/// the content as it is; a style's corner clips it.
inline void ContentButton(Parent const& p, Ctx const& ctx, ButtonProps props, Build const& content) {
    controls::Button button;
    ApplyButtonCursor(button, props.cursor);
    auto holder = MakeFlex();
    content(Parent::Of(holder), ctx);
    button.Content(holder);
    button.HorizontalContentAlignment(xaml::HorizontalAlignment::Stretch);
    button.VerticalContentAlignment(xaml::VerticalAlignment::Stretch);
    // A capsule is the platform's button around the content, as it is
    // around a label; otherwise the content is all there is.
    bool framed = props.shape && props.shape->capsule;
    bool accentStyle = false;
    if (framed) {
        if (std::string_view(props.prominence ? props.prominence : "") == "prominent")
            if (auto accent = Styles::Named(L"AccentButtonStyle")) {
                button.Style(accent);
                accentStyle = true;
            }
    } else {
        // No frame: no border either, so the content and a style's padding
        // give its size, as on the other platforms.
        button.Padding(xaml::Thickness{0, 0, 0, 0});
        button.BorderThickness(xaml::Thickness{0, 0, 0, 0});
        Styles::MakeSubtle(button);
    }
    // A button takes its content's size; `width: fill`, a full-width row
    // container (such as search suggestions), or filling content stretches it.
    Mirror(button, holder);
    if (props.fill || p.fillRows) {
        button.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        if (!FillsRow(holder)) SetRole(button, FillsColumn(holder) ? L"bern-fill" : L"bern-fill-width");
    } else if (FillsRow(holder)) {
        button.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    } else {
        KeepWidth(button);
    }
    // Content that does not fill the height stands in the middle of a
    // taller button, as a label does.
    if (FillsColumn(holder)) button.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    else button.VerticalContentAlignment(xaml::VerticalAlignment::Center);
    auto text = Bound(ctx, props.label);
    BindName(button, text);
    auto isEnabled = Enabled(ctx, props.enabled);
    if (isEnabled) Reactive::Run([button, isEnabled] { button.IsEnabled(isEnabled()); });
    auto run = RunOf(ctx, props.pick, props.files, props.action, props.paste, props.save, props.suggestedName);
    auto drag = props.windowDrag ? std::function<bool()>([ctx, get = props.windowDrag] { return R::Truthy(get(ctx)); }) : std::function<bool()>{};
    auto repeat = props.repeat ? std::function<bool()>([ctx, get = props.repeat] { return R::Truthy(get(ctx)); }) : std::function<bool()>{};
    ButtonClicks(ctx.win, button, run.activate, Run(ctx, props.doubleTap), drag, repeat, props.repeatDelay, props.repeatInterval);
    Controls::Register(ctx, props.id, "button", text, isEnabled, Actions{.activate = run.activate, .focus = FocusOf(button), .setFile = run.give, .files = props.files});
    if (!props.menu.empty()) ContextMenuOn(ctx, button, props.menu);
    xaml::UIElement shown = button;
    // A capsule clips its content to the button's corners.
    ShapeControl(ctx, button, props.shape);
    if (props.shape && props.shape->capsule)
        RoundedClip(holder.as<xaml::FrameworkElement>(), [weak = winrt::make_weak(button)](float, float) {
            auto button = weak.get();
            return button ? static_cast<float>(button.CornerRadius().TopLeft) : 0.0f;
        });
    if (props.style) {
        std::shared_ptr<ShadowImage> shadow;
        std::shared_ptr<ContentShadow> cast;
        auto wrapper = Shadowed(button, props.style, shadow, cast);
        StyleButton(button, wrapper, props.style, shadow, cast, nullptr, Paint{"icon.primary"}, accentStyle, !framed);
        // A border the style draws stands inside its padding.
        if (!framed)
            if (double width = BorderWidth(*props.style); width > 0) {
                double inside = (std::max)(0.0, props.style->padding.value_or(0) - width);
                button.BorderThickness(xaml::Thickness{width, width, width, width});
                button.Padding(xaml::Thickness{inside, inside, inside, inside});
            }
        // The corner clips the content where the button's shape is, padding
        // included: a rounded Composition clip around the content.
        if (props.style->corner) {
            float r = static_cast<float>(*props.style->corner);
            button.CornerRadius(xaml::CornerRadius{r, r, r, r});
            auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(holder);
            auto compositor = visual.Compositor();
            auto geometry = compositor.CreateRoundedRectangleGeometry();
            geometry.CornerRadius(float2{r, r});
            visual.Clip(compositor.CreateGeometricClip(geometry));
            // The button's bounds, in the content's coordinates (deduplicated
            // across paired `holder`/`button` SizeChanged events).
            auto lastDims = std::make_shared<std::array<float, 4>>(std::array<float, 4>{-1.0f, -1.0f, -1.0f, -1.0f});
            auto fit = [geometry, lastDims, weakButton = winrt::make_weak(button), weakHolder = winrt::make_weak(holder.as<xaml::FrameworkElement>())] {
                auto button = weakButton.get();
                auto content = weakHolder.get();
                if (!button || !content) return;
                float bw = static_cast<float>(button.ActualWidth());
                float bh = static_cast<float>(button.ActualHeight());
                float hw = static_cast<float>(content.ActualWidth());
                float hh = static_cast<float>(content.ActualHeight());
                if (bw <= 0 || bh <= 0) return;
                std::array<float, 4> cur{bw, bh, hw, hh};
                if (*lastDims == cur) return;
                winrt::Windows::Foundation::Point at{};
                try {
                    at = content.TransformToVisual(button).TransformPoint({0, 0});
                } catch (winrt::hresult_error const&) {
                    return;
                }
                *lastDims = cur;
                geometry.Offset(float2{-at.X, -at.Y});
                geometry.Size(float2{bw, bh});
            };
            holder.as<xaml::FrameworkElement>().SizeChanged([fit](auto&&, auto&&) { fit(); });
            button.SizeChanged([fit](auto&&, auto&&) { fit(); });
        }
        shown = wrapper;
    }
    p.Add(shown);
}

struct IconButtonProps {
    char const* id = "";
    Str label;
    char const* icon = "circle";
    char const* role = nullptr;
    char const* prominence = nullptr;
    Get enabled;
    Act action;
    StyleDef const* style = nullptr;
    std::optional<Field> pick;
    std::optional<Field> save;
    Str suggestedName;
    char const* files = nullptr;
    std::optional<Field> paste;
    /// `height`: a button of that size, round when prominent.
    std::optional<ControlShape> shape;
    bool fill = false;
    /// `font_size`: the size of the icon.
    std::optional<double> iconSize;
    Get iconProgress;
    char const* badgeIcon = nullptr;
    Get badgeVisible;
    char const* color = nullptr;
    Get repeat;
    double repeatDelay = 0.35;
    double repeatInterval = 0.1;
};

/// Decorations share the native glyph's bounds without changing its measurement.
inline xaml::FrameworkElement IconGlyph(Ctx const& ctx, IconButtonProps const& props) {
    double size = props.iconSize.value_or(16);
    auto base = Icons::Icon(props.icon, size);
    controls::Grid layers;
    layers.IsHitTestVisible(false);
    layers.Children().Append(base);
    if (props.iconProgress) {
        auto fill = Icons::Icon(props.icon, size);
        if (auto style = Styles::Themed(L"IconElement", {{L"Foreground", RoleKey("accent")}})) fill.Style(style);
        media::RectangleGeometry clip;
        fill.Clip(clip);
        auto fraction = std::make_shared<double>(0);
        fill.SizeChanged([clip, fraction](auto const& sender, auto const&) {
            auto glyph = sender.template as<xaml::FrameworkElement>();
            clip.Rect({0, 0, static_cast<float>(glyph.ActualWidth()), static_cast<float>(glyph.ActualHeight() * *fraction)});
        });
        Reactive::Run([ctx, value = props.iconProgress, fraction, fill, clip] {
            double valueNow = R::AsDouble(value(ctx));
            *fraction = std::isfinite(valueNow) ? (std::clamp)(valueNow, 0.0, 1.0) : 0;
            clip.Rect({0, 0, static_cast<float>(fill.ActualWidth()), static_cast<float>(fill.ActualHeight() * *fraction)});
        });
        layers.Children().Append(fill);
    }
    if (props.badgeIcon) {
        controls::Canvas overlay;
        overlay.Width(0);
        overlay.Height(0);
        overlay.HorizontalAlignment(xaml::HorizontalAlignment::Right);
        overlay.VerticalAlignment(xaml::VerticalAlignment::Bottom);
        controls::Border badge;
        badge.Width(size * 0.52);
        badge.Height(size * 0.52);
        badge.CornerRadius({size, size, size, size});
        if (auto style = Styles::Themed(L"Border", {{L"Background", RoleKey("surface.canvas")}})) badge.Style(style);
        auto glyph = Icons::Icon(props.badgeIcon, size * 0.4);
        if (auto style = Styles::Themed(L"IconElement", {{L"Foreground", RoleKey("accent")}})) glyph.Style(style);
        badge.Child(glyph);
        controls::Canvas::SetLeft(badge, -size * 0.46);
        controls::Canvas::SetTop(badge, -size * 0.46);
        overlay.Children().Append(badge);
        if (props.badgeVisible) Reactive::Run([ctx, value = props.badgeVisible, overlay] {
            overlay.Visibility(R::Truthy(value(ctx)) ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
        });
        layers.Children().Append(overlay);
    }
    xaml::Automation::AutomationProperties::SetAccessibilityView(layers, xaml::Automation::Peers::AccessibilityView::Raw);
    return layers;
}

/// An icon button named by its label, as a Fluent app bar button: no
/// background until pointed at, the control's own corners; with `height`
/// that size. `prominent` takes the accent, and with `height` is a round
/// button of that diameter (the design's play button).
inline void IconButton(Parent const& p, Ctx const& ctx, IconButtonProps props) {
    controls::Button button;
    if (!props.iconSize && ctx.inTitleBar) props.iconSize = kTitleBarIconSize;
    std::string_view prominence = props.prominence ? props.prominence : "";
    bool sized = props.shape && props.shape->height.Given();
    bool accent = prominence == "prominent";
    bool plain = prominence == "plain";
    bool drawsSurface = props.style && (props.style->base.background || props.style->base.border || props.style->base.fill);
    bool ownSelfShadow = props.style && Surfaceless(*props.style) && props.style->base.shadow.has_value()
        && !(props.style->hover && props.style->hover->shadow) && !(props.style->pressed && props.style->pressed->shadow)
        && !(props.style->selected && props.style->selected->shadow);
    auto shadows = ctx.shadows;
    if (ownSelfShadow) shadows.push_back(*props.style->base.shadow);
    auto baseFg = IconForeground(ctx, props.color, props.style ? props.style->base.foreground : std::nullopt, accent);
    std::shared_ptr<ShadowedIconState> selfShadowedIcon;
    if (!shadows.empty() && !props.iconProgress && !props.badgeIcon)
        selfShadowedIcon = ShadowedIconState::Create(ctx, props.icon, props.iconSize.value_or(16), std::move(shadows), baseFg);
    xaml::FrameworkElement glyph = selfShadowedIcon
        ? xaml::FrameworkElement(selfShadowedIcon->root)
        : (props.iconProgress || props.badgeIcon)
        ? IconGlyph(ctx, props)
        : xaml::FrameworkElement(Icons::Icon(props.icon, props.iconSize.value_or(16)));
    button.Content(selfShadowedIcon ? glyph : Colored(glyph, props.color));
    bool accentStyle = false;
    if (accent) {
        if (auto style = Styles::Named(L"AccentButtonStyle")) {
            button.Style(style);
            accentStyle = true;
        }
    } else if (plain || !drawsSurface) {
        Styles::MakeSubtle(button);
        double border = props.style ? BorderWidth(*props.style) : 0;
        button.BorderThickness(xaml::Thickness{border, border, border, border});
    } else if (props.style) {
        double border = BorderWidth(*props.style);
        button.BorderThickness(xaml::Thickness{border, border, border, border});
    }
    // A square around the icon: `height`, a style's control size, title-bar
    // caption-button geometry when sitting beside Windows' caption buttons,
    // or the icon with 10 on each side, as an app bar button.
    auto square = [button, accent](double d) {
        double size = (std::max)(0.0, d);
        button.Width(size);
        button.Height(size);
        button.MinWidth(0);
        button.MinHeight(0);
        button.Padding(xaml::Thickness{0, 0, 0, 0});
        if (accent) button.CornerRadius(xaml::CornerRadius{size / 2, size / 2, size / 2, size / 2});
    };
    if (sized) {
        BindLen(ctx, props.shape->height, nullptr, square);
    } else if (props.style && props.style->size) {
        std::string_view size = props.style->size;
        square(size == "small" ? 24 : size == "large" ? 42 : size == "extra_large" ? 52 : 32);
    } else if (ctx.inTitleBar && !accent) {
        button.Width(kTitleBarButtonWidth);
        button.MinWidth(0);
        button.MinHeight(0);
        button.Padding(xaml::Thickness{0, 0, 0, 0});
        button.CornerRadius(xaml::CornerRadius{0, 0, 0, 0});
        Reactive::Run([button, win = ctx.win] { button.Height(CaptionHeight(win)); });
    } else {
        square(props.iconSize.value_or(16) + 20);
    }
    auto text = Bound(ctx, props.label);
    if (text)
        Reactive::Run([button, text, hasTooltip = ctx.hasTooltip] {
            auto name = text();
            if (!hasTooltip) SetToolTip(button, winrt::box_value(name));
            xaml::Automation::AutomationProperties::SetName(button, name);
        });
    auto isEnabled = Enabled(ctx, props.enabled);
    if (isEnabled) Reactive::Run([button, isEnabled] { button.IsEnabled(isEnabled()); });
    auto run = RunOf(ctx, props.pick, props.files, props.action, props.paste, props.save, props.suggestedName);
    if (props.repeat) {
        auto repeat = std::function<bool()>([ctx, get = props.repeat] { return R::Truthy(get(ctx)); });
        ButtonClicks(ctx.win, button, run.activate, {}, {}, repeat, props.repeatDelay, props.repeatInterval);
    } else if (run.activate) {
        button.Click([activate = run.activate](auto&&, auto&&) { activate(); });
    }
    Controls::Register(ctx, props.id, "button", text, isEnabled, Actions{.activate = run.activate, .focus = FocusOf(button), .setFile = run.give, .files = props.files});
    xaml::UIElement shown = button;
    if (props.style) {
        std::shared_ptr<ShadowImage> shadow;
        std::shared_ptr<ContentShadow> cast;
        xaml::UIElement wrapper = (ownSelfShadow && selfShadowedIcon)
            ? (StyleHasTransform(*props.style) ? xaml::UIElement(Wrap(button)) : xaml::UIElement(button))
            : Shadowed(button, props.style, shadow, cast);
        StyleButton(button, wrapper, props.style, shadow, cast, selfShadowedIcon, baseFg, accentStyle, !accent && (plain || !drawsSurface));
        // An explicit `height` or style size owns the square bounds, not a text
        // button's padding or minimum height.
        if (sized) {
            button.MinWidth(0);
            button.MinHeight(0);
            button.Padding(xaml::Thickness{0, 0, 0, 0});
        } else if (props.style->size && !props.style->padding) {
            button.Padding(xaml::Thickness{0, 0, 0, 0});
        }
        shown = wrapper;
    }
    KeepWidth(button);
    Place(p, shown);
}

/// Text editing: changes update the model; its changes from elsewhere
/// update the text without echoing back, except while `held` says the
/// user's text stands. Returns whether an update from the model is in
/// progress.
inline std::shared_ptr<bool> Editable(std::function<winrt::hstring()> read, std::function<void(winrt::hstring const&)> write, std::function<winrt::hstring()> source,
    std::function<bool()> held = nullptr) {
    auto updating = std::make_shared<bool>(false);
    Reactive::Run([read, write, source, held, updating] {
        auto value = source();
        if (held && held()) return;
        if (Reactive::Untrack([&] { return read(); }) != value) {
            *updating = true;
            write(value);
            *updating = false;
        }
    });
    return updating;
}

/// Text editing of a draft field.
inline std::shared_ptr<bool> Editable(std::function<winrt::hstring()> read, std::function<void(winrt::hstring const&)> write, Ctx const& ctx, Field field) {
    return Editable(std::move(read), std::move(write), [ctx, field] { return Wide(R::AsText(ctx.Read(field))); });
}

inline void SetDraft(Ctx const& ctx, Field field, Value const& value) {
    if (!(ctx.Peek(field) == value)) ctx.Write(field, value);
}

/// Put the clipboard's text into `field`, then run `then`; a clipboard
/// without text leaves both alone.
inline winrt::fire_and_forget PasteText(Ctx ctx, Field field, std::function<void()> then) {
    using namespace winrt::Windows::ApplicationModel::DataTransfer;
    auto alive = ctx.win ? std::weak_ptr<bool>(ctx.win->life) : std::weak_ptr<bool>();
    winrt::hstring text;
    try {
        auto content = Clipboard::GetContent();
        if (!content.Contains(StandardDataFormats::Text())) co_return;
        text = co_await content.GetTextAsync();
    } catch (winrt::hresult_error const& error) {
        Report("clipboard: " + Utf8(error.message()));
        co_return;
    }
    if (text.empty() || (ctx.win && alive.expired())) co_return;
    SetDraft(ctx, field, Value::Text(Utf8(text)));
    if (then) then();
}

inline bool IsEnter(xaml::Input::KeyRoutedEventArgs const& args) {
    return args.Key() == winrt::Windows::System::VirtualKey::Enter;
}

#if BERN_WINUI
/// First descendant child HWND whose class name matches `className`.
inline HWND FindDescendantHwndByClass(HWND parent, wchar_t const* className) {
    if (!parent || !IsWindow(parent)) return nullptr;
    struct Search {
        wchar_t const* cls;
        HWND found = nullptr;
    } search{className, nullptr};
    EnumChildWindows(
        parent,
        [](HWND child, LPARAM lp) -> BOOL {
            auto* s = reinterpret_cast<Search*>(lp);
            wchar_t buf[128]{};
            if (GetClassNameW(child, buf, static_cast<int>(std::size(buf))) > 0 && wcscmp(buf, s->cls) == 0) {
                s->found = child;
                return FALSE;
            }
            return TRUE;
        },
        reinterpret_cast<LPARAM>(&search));
    return search.found;
}

/// Whether `element` currently resides inside an open windowed popup
/// (`ShouldConstrainToRootBounds == false`).
inline bool IsInWindowedPopup(xaml::UIElement const& element) {
    auto root = element ? element.XamlRoot() : nullptr;
    if (!root) return false;
    auto popups = media::VisualTreeHelper::GetOpenPopupsForXamlRoot(root);
    if (popups.Size() == 0) return false;
    for (xaml::DependencyObject node = element; node; node = media::VisualTreeHelper::GetParent(node)) {
        for (auto const& popup : popups) {
            if (popup.IsOpen() && !popup.ShouldConstrainToRootBounds() && popup.Child() == node) return true;
        }
    }
    return false;
}

/// Find the owned windowed popup host HWND and its `InputSiteWindowClass`
/// child HWND for a focused text input inside an unconstrained WinUI 3 popup.
/// WinUI 3 keeps Win32 focus on the owner island while RichEdit/TSF queries
/// the popup's own island input HWND via `ITextHost2::TxGetWindow`, which
/// breaks CJK IME composition unless Win32 keyboard focus moves to that input
/// HWND (see microsoft/microsoft-ui-xaml#11412).
inline std::pair<HWND, HWND> FindWindowedPopupInputHwnd(HWND ownerHwnd, xaml::UIElement const& element) {
    if (!ownerHwnd || !IsWindow(ownerHwnd) || !IsInWindowedPopup(element)) return {nullptr, nullptr};
    std::optional<POINT> targetPt;
    if (auto fe = element.try_as<xaml::FrameworkElement>(); fe && fe.XamlRoot()) {
        try {
            double scale = fe.XamlRoot().RasterizationScale();
            auto pt = fe.TransformToVisual(nullptr).TransformPoint(
                {static_cast<float>(fe.ActualWidth() / 2.0), static_cast<float>(fe.ActualHeight() / 2.0)});
            POINT screenPt{static_cast<LONG>(std::lround(pt.X * scale)), static_cast<LONG>(std::lround(pt.Y * scale))};
            if (ClientToScreen(ownerHwnd, &screenPt)) targetPt = screenPt;
        } catch (winrt::hresult_error const&) {
        }
    }
    struct Search {
        HWND owner;
        std::optional<POINT> target;
        HWND matchedHost = nullptr;
        HWND matchedInput = nullptr;
        HWND fallbackHost = nullptr;
        HWND fallbackInput = nullptr;
    } search{ownerHwnd, targetPt};
    EnumThreadWindows(
        GetCurrentThreadId(),
        [](HWND hwnd, LPARAM lp) -> BOOL {
            auto* s = reinterpret_cast<Search*>(lp);
            if (hwnd == s->owner || !IsWindowVisible(hwnd)) return TRUE;
            if (GetWindow(hwnd, GW_OWNER) != s->owner) return TRUE;
            HWND input = FindDescendantHwndByClass(hwnd, L"InputSiteWindowClass");
            if (!input) return TRUE;
            if (!s->fallbackHost) {
                s->fallbackHost = hwnd;
                s->fallbackInput = input;
            }
            if (s->target) {
                RECT rc{};
                if (GetWindowRect(hwnd, &rc) && PtInRect(&rc, *s->target)) {
                    s->matchedHost = hwnd;
                    s->matchedInput = input;
                    return FALSE;
                }
            }
            return TRUE;
        },
        reinterpret_cast<LPARAM>(&search));
    if (search.matchedInput) return {search.matchedHost, search.matchedInput};
    return {search.fallbackHost, search.fallbackInput};
}

/// Return Win32 keyboard focus from a windowed popup back to its owner island
/// when the text input loses focus or the popup closes, without stealing focus
/// from unrelated applications.
inline void RestoreWindowedPopupImeFocus(Win* win) {
    if (!win || win->closed || !win->hwnd || !win->imePopupHwnd) return;
    HWND popupHost = win->imePopupHwnd;
    win->imePopupHwnd = nullptr;
    HWND active = GetActiveWindow();
    HWND focused = GetFocus();
    bool inPopup = (active == popupHost) || (focused && GetAncestor(focused, GA_ROOT) == popupHost);
    if (inPopup && IsWindow(win->hwnd)) {
        HWND mainInput = FindDescendantHwndByClass(win->hwnd, L"InputSiteWindowClass");
        ::SetFocus(mainInput ? mainInput : win->hwnd);
    } else if (IsWindow(win->hwnd) && GetForegroundWindow() != win->hwnd) {
        SendMessageW(win->hwnd, WM_NCACTIVATE, FALSE, 0);
    }
}

/// Move Win32 keyboard focus onto the windowed popup's `InputSiteWindowClass`
/// HWND so RichEdit and Windows TSF/IME share the focused HWND.
inline bool FocusWindowedPopupForIme(Win* win, xaml::UIElement const& element) {
    if (!win || win->closed || !win->hwnd) return false;
    auto [popupHost, popupInput] = FindWindowedPopupInputHwnd(win->hwnd, element);
    if (!popupInput) return false;
    win->imePopupHwnd = popupHost;
    if (::GetFocus() != popupInput) ::SetFocus(popupInput);
    return true;
}

/// Keep Win32 focus aligned with the windowed popup's input HWND whenever a
/// text editing control inside an unconstrained popup receives keyboard focus.
inline void EnableWindowedPopupIme(xaml::FrameworkElement const& control, Win* win) {
    if (!win) return;
    std::weak_ptr<bool> alive(win->life);
    control.GotFocus([weak = winrt::make_weak(control), win, alive](auto&&, auto&&) {
        if (alive.expired() || win->closed) return;
        auto el = weak.get();
        if (!el) return;
        if (!FocusWindowedPopupForIme(win, el)) {
            Host::Post([weak, win, alive] {
                if (alive.expired() || win->closed) return;
                if (auto el = weak.get(); el && el.try_as<controls::Control>()
                    && el.as<controls::Control>().FocusState() != xaml::FocusState::Unfocused) {
                    FocusWindowedPopupForIme(win, el);
                }
            });
        }
    });
    control.LostFocus([win, alive](auto&&, auto&&) {
        if (alive.expired() || win->closed || !win->imePopupHwnd) return;
        Host::Post([win, alive] {
            if (alive.expired() || win->closed || !win->imePopupHwnd || !win->root || !win->root.XamlRoot()) return;
            auto focused = xaml::Input::FocusManager::GetFocusedElement(win->root.XamlRoot());
            if (auto fe = focused.try_as<xaml::UIElement>()) {
                if ((fe.try_as<controls::TextBox>() || fe.try_as<controls::PasswordBox>()) && IsInWindowedPopup(fe)) return;
            }
            RestoreWindowedPopupImeFocus(win);
        });
    });
}
#endif

struct TextInputProps {
    char const* id = "";
    Str label;
    /// `label_hidden`: the label names the field without showing.
    bool labelHidden = false;
    std::optional<Field> field;
    /// `current:`: text read from state, whose every edit runs `change`;
    /// the user's text stands while the field has the focus.
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    Str prompt;
    char const* kind = nullptr;
    Act submit;
};

inline void TextInput(Parent const& p, Ctx const& ctx, TextInputProps props) {
    if (!props.field && !props.current) return;
    // What the field shows and where an edit goes.
    std::function<winrt::hstring()> source;
    std::function<void(std::string const&)> commit;
    if (props.current) {
        source = [ctx, current = props.current] { return Wide(R::AsText(current(ctx))); };
        commit = [ctx, change = props.change](std::string const& value) {
            if (change) change(ctx, Value::Text(value));
        };
    } else {
        source = [ctx, field = *props.field] { return Wide(R::AsText(ctx.Read(field))); };
        commit = [ctx, field = *props.field](std::string const& value) { SetDraft(ctx, field, Value::Text(value)); };
    }
    bool controlled = !!props.current;
    // A controlled field keeps the user's text while focused and shows the
    // state's again when the focus leaves.
    auto focused = [](xaml::Controls::Control const& control) { return control && control.FocusState() != xaml::FocusState::Unfocused; };
    auto text = Bound(ctx, props.label);
    auto placeholder = Bound(ctx, props.prompt);
    auto run = Run(ctx, props.submit);
    std::string_view kind = props.kind ? props.kind : "";
    bool secure = kind == "secure", multiline = kind == "multiline";
    xaml::FrameworkElement control{nullptr};
    std::function<void()> focus;
    // A field takes the free width of its row and gives way when the row
    // is narrow, as a text field does in a SwiftUI stack; in a column it
    // spans the column.
    if (secure) {
        controls::PasswordBox box;
        box.MinWidth(64);
        if (placeholder) Reactive::Run([box, placeholder] { box.PlaceholderText(placeholder()); });
        std::function<bool()> held;
        if (controlled) held = [weak = winrt::make_weak(box), focused] { return focused(weak.get()); };
        auto updating = Editable([box] { return box.Password(); }, [box](auto const& v) { box.Password(v); }, source, held);
        box.PasswordChanged([weak = winrt::make_weak(box), updating, commit](auto&&, auto&&) {
            if (auto box = weak.get(); box && !*updating) commit(Utf8(box.Password()));
        });
        if (controlled)
            box.LostFocus([weak = winrt::make_weak(box), updating, source](auto&&, auto&&) {
                auto box = weak.get();
                auto value = Reactive::Untrack([&] { return source(); });
                if (!box || box.Password() == value) return;
                *updating = true;
                box.Password(value);
                *updating = false;
            });
        if (run) box.KeyDown([run](auto&&, xaml::Input::KeyRoutedEventArgs const& args) { if (IsEnter(args)) run(); });
        focus = FocusOf(box);
        control = box;
    } else {
        controls::TextBox box;
        box.MinWidth(64);
        box.AcceptsReturn(multiline);
        box.TextWrapping(multiline ? xaml::TextWrapping::Wrap : xaml::TextWrapping::NoWrap);
        if (multiline) box.MinHeight(80);
        if (placeholder) Reactive::Run([box, placeholder] { box.PlaceholderText(placeholder()); });
        std::function<bool()> held;
        if (controlled) held = [weak = winrt::make_weak(box), focused] { return focused(weak.get()); };
        auto updating = Editable([box] { return box.Text(); }, [box](auto const& v) { box.Text(v); }, source, held);
        box.TextChanged([weak = winrt::make_weak(box), updating, commit](auto&&, auto&&) {
            if (auto box = weak.get(); box && !*updating) commit(Utf8(box.Text()));
        });
        if (controlled)
            box.LostFocus([weak = winrt::make_weak(box), updating, source](auto&&, auto&&) {
                auto box = weak.get();
                auto value = Reactive::Untrack([&] { return source(); });
                if (!box || box.Text() == value) return;
                *updating = true;
                box.Text(value);
                *updating = false;
            });
        if (run && !multiline) box.KeyDown([run](auto&&, xaml::Input::KeyRoutedEventArgs const& args) { if (IsEnter(args)) run(); });
        focus = FocusOf(box);
        control = box;
    }
    BindName(control, text);
#if BERN_WINUI
    EnableWindowedPopupIme(control, ctx.win);
#endif
    SetRole(control, L"bern-fill-width");
    if (p.isList) {
        if (multiline || props.labelHidden) {
            control.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
            p.Add(Card(props.labelHidden ? xaml::UIElement(control) : xaml::UIElement(Stacked(text, control))));
        } else {
            p.Add(LabeledCard(text, control));
        }
    } else if (props.labelHidden) {
        p.Add(control);
    } else {
        auto stacked = Stacked(text, control);
        Mirror(stacked, control);
        p.Add(stacked);
    }
    Actions actions{.edit = commit, .submit = run, .focus = std::move(focus)};
    if (!secure) actions.value = [source] { return std::optional<std::string>(Utf8(Reactive::Untrack([&] { return source(); }))); };
    Controls::Register(ctx, props.id, "text_input", text, nullptr, std::move(actions));
}

struct SearchProps {
    char const* id = "";
    std::optional<Field> field;
    Str prompt;
    Act submit;
    /// A palette's prompt inside its panel.
    Str panelPrompt;
    /// A palette's panel size; a field in the page its own size.
    std::optional<double> width;
    std::optional<double> height;
    std::optional<double> fontSize;
    /// The results show on focus, before anything is typed.
    bool suggest = false;
    /// Show only the search icon on a palette trigger.
    bool iconOnly = false;
    /// A palette's springs: growing out of its field, following its
    /// results' height, going back into the field.
    Motion const* grow = nullptr;
    Motion const* follow = nullptr;
    Motion const* shrink = nullptr;
};

inline controls::AutoSuggestBox SearchBox(Ctx const& ctx, SearchProps const& props) {
    auto field = *props.field;
    auto placeholder = Bound(ctx, props.prompt);
    controls::AutoSuggestBox box;
    box.QueryIcon(controls::SymbolIcon(controls::Symbol::Find));
    if (placeholder)
        Reactive::Run([box, placeholder] {
            auto text = placeholder();
            box.PlaceholderText(text);
            xaml::Automation::AutomationProperties::SetName(box, text);
        });
    auto updating = Editable([box] { return box.Text(); }, [box](auto const& v) { box.Text(v); }, ctx, field);
    box.TextChanged([weak = winrt::make_weak(box), updating, ctx, field](auto&&, auto&&) {
        if (auto box = weak.get(); box && !*updating) SetDraft(ctx, field, Value::Text(Utf8(box.Text())));
    });
    auto run = Run(ctx, props.submit);
    box.QuerySubmitted([run](auto&&, auto&&) { if (run) run(); });
#if BERN_WINUI
    EnableWindowedPopupIme(box, ctx.win);
#endif
    Controls::Register(ctx, props.id, "search", placeholder ? placeholder : TextFn([] { return winrt::hstring(); }), nullptr,
        Actions{.edit = [ctx, field](std::string const& value) { SetDraft(ctx, field, Value::Text(value)); },
            .submit = run,
            .value = [ctx, field] { return std::optional<std::string>(R::AsText(ctx.Peek(field))); },
            .focus = [weak = winrt::make_weak(box)] {
                if (auto box = weak.get()) box.Focus(xaml::FocusState::Programmatic);
            }});
    return box;
}

/// A flyout presenter style for content in an `appearance:` part.
/// A resource of one theme (`Dark`/`Default` or `Light`) in the
/// application's theme dictionaries, through merged dictionaries.
inline winrt::Windows::Foundation::IInspectable ThemeValue(xaml::ResourceDictionary const& dictionary, wchar_t const* theme, wchar_t const* key, int depth = 0) {
    if (!dictionary || depth > 8) return nullptr;
    try {
        auto themes = dictionary.ThemeDictionaries();
        if (auto boxed = winrt::box_value(theme); themes.HasKey(boxed))
            if (auto inner = themes.Lookup(boxed).try_as<xaml::ResourceDictionary>()) {
                if (auto boxedKey = winrt::box_value(key); inner.HasKey(boxedKey)) return inner.Lookup(boxedKey);
                if (auto value = ThemeValue(inner, theme, key, depth + 1)) return value;
            }
        for (auto merged : dictionary.MergedDictionaries())
            if (auto value = ThemeValue(merged, theme, key, depth + 1)) return value;
    } catch (winrt::hresult_error const&) {
    }
    return nullptr;
}

/// The look of a flyout opened from a surface of a fixed appearance, such
/// as a dark player in a light window. The theme alone turns the items'
/// text over but leaves the presenter's surface in the window's theme, so
/// the style also takes that theme's own surface and border brushes.
inline xaml::Style PresenterTheme(wchar_t const* target, std::string const& appearance) {
    if (appearance.empty()) return nullptr;
    static auto* cache = new std::map<std::wstring, xaml::Style>();
    static int64_t cachedTick = -1;
    int64_t tick = themeTick.Peek();
    if (cachedTick != tick) {
        cache->clear();
        cachedTick = tick;
    }
    std::wstring key = std::wstring(target) + L"|" + std::wstring(Wide(appearance));
    if (auto found = cache->find(key); found != cache->end()) return found->second;
    bool dark = appearance == "dark";
    xaml::Style style{nullptr};
    try {
        style = xaml::Markup::XamlReader::Load(LR"(<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" TargetType=")" + std::wstring(target) +
            LR"("><Setter Property="RequestedTheme" Value=")" + std::wstring(dark ? L"Dark" : L"Light") + L"\" /></Style>")
                    .as<xaml::Style>();
        std::wstring_view kind(target);
        // Preserve the WinUI 3 default presenter style (rounded corners,
        // subtle border, padding and template); without BasedOn, an explicit
        // presenter style bypasses XamlControlsResources' implicit style and
        // falls back to the legacy square-cornered base style.
        wchar_t const* baseKey = kind == L"MenuFlyoutPresenter" ? L"DefaultMenuFlyoutPresenterStyle"
            : kind == L"FlyoutPresenter" ? L"DefaultFlyoutPresenterStyle" : nullptr;
        if (baseKey) {
            if (auto base = Styles::Named(baseKey)) style.BasedOn(base);
        }
        wchar_t const* background = kind == L"MenuFlyoutPresenter" ? L"MenuFlyoutPresenterBackground" : kind == L"FlyoutPresenter" ? L"FlyoutPresenterBackground" : nullptr;
        wchar_t const* border = kind == L"MenuFlyoutPresenter" ? L"MenuFlyoutPresenterBorderBrush" : kind == L"FlyoutPresenter" ? L"FlyoutBorderThemeBrush" : nullptr;
#if BERN_WINUI
        auto resources = xaml::Application::Current().Resources();
        auto lookup = [&](wchar_t const* name) -> winrt::Windows::Foundation::IInspectable {
            if (!name) return nullptr;
            for (auto theme : dark ? std::initializer_list<wchar_t const*>{L"Dark", L"Default"} : std::initializer_list<wchar_t const*>{L"Light"})
                if (auto value = ThemeValue(resources, theme, name)) return value;
            return nullptr;
        };
        if (auto value = lookup(background)) {
            style.Setters().Append(xaml::Setter(controls::Control::BackgroundProperty(), value));
        }
        if (auto value = lookup(border)) {
            style.Setters().Append(xaml::Setter(controls::Control::BorderBrushProperty(), value));
        }
#else
        // On Windows 10 XAML Islands, global ThemeDictionaries brushes resolve
        // against the OS system theme rather than the presenter's RequestedTheme.
        // Always assign explicit role brushes matching the requested dark/light mode.
        if (background) {
            style.Setters().Append(xaml::Setter(controls::Control::BackgroundProperty(), RoleBrush("surface.raised", dark)));
        }
        if (border) {
            style.Setters().Append(xaml::Setter(controls::Control::BorderBrushProperty(), RoleBrush("control.border", dark)));
        }
        if (background || border) {
            style.Setters().Append(xaml::Setter(controls::Control::ForegroundProperty(), RoleBrush("text.primary", dark)));
        }
#endif
    } catch (winrt::hresult_error const& error) {
        Report("styles: " + Utf8(error.message()));
    }
    cache->emplace(key, style);
    return style;
}

#if BERN_WINUI
inline bool DesktopAcrylicAvailable() {
    try {
        return winrt::Microsoft::UI::Composition::SystemBackdrops::DesktopAcrylicController::IsSupported();
    } catch (winrt::hresult_error const&) {
        return false;
    }
}

/// Native WinUI 3 `DesktopAcrylicController` system backdrop pinned to an
/// explicit light or dark theme, so transient flyouts and menus opened from a
/// dark surface inside a light window (or vice versa) keep matching dark/light
/// frosted glass instead of inheriting the window's theme.
struct ThemedAcrylicBackdrop : media::SystemBackdropT<ThemedAcrylicBackdrop> {
    winrt::Microsoft::UI::Composition::SystemBackdrops::SystemBackdropTheme theme;
    winrt::Microsoft::UI::Composition::SystemBackdrops::DesktopAcrylicController controller{nullptr};
    winrt::Microsoft::UI::Composition::SystemBackdrops::SystemBackdropConfiguration config{nullptr};

    explicit ThemedAcrylicBackdrop(bool dark)
        : theme(dark ? winrt::Microsoft::UI::Composition::SystemBackdrops::SystemBackdropTheme::Dark
                     : winrt::Microsoft::UI::Composition::SystemBackdrops::SystemBackdropTheme::Light) {}

    void ApplyProperties() {
        if (!controller) return;
        bool dark = theme == winrt::Microsoft::UI::Composition::SystemBackdrops::SystemBackdropTheme::Dark;
        if (dark) {
            controller.TintColor(winrt::Windows::UI::Color{255, 44, 44, 44});
            controller.FallbackColor(winrt::Windows::UI::Color{255, 44, 44, 44});
            controller.TintOpacity(0.05f);
            controller.LuminosityOpacity(0.45f);
        } else {
            controller.TintColor(winrt::Windows::UI::Color{255, 255, 255, 255});
            controller.FallbackColor(winrt::Windows::UI::Color{255, 249, 249, 249});
            controller.TintOpacity(0.0f);
            controller.LuminosityOpacity(0.25f);
        }
    }

    void SetDark(bool dark) {
        using winrt::Microsoft::UI::Composition::SystemBackdrops::SystemBackdropTheme;
        theme = dark ? SystemBackdropTheme::Dark : SystemBackdropTheme::Light;
        if (config) config.Theme(theme);
        ApplyProperties();
    }

    void OnTargetConnected(winrt::Microsoft::UI::Composition::ICompositionSupportsSystemBackdrop const& target,
        xaml::XamlRoot const& xamlRoot) {
        SystemBackdropT::OnTargetConnected(target, xamlRoot);
        using namespace winrt::Microsoft::UI::Composition::SystemBackdrops;
        if (!DesktopAcrylicController::IsSupported()) return;
        config = GetDefaultSystemBackdropConfiguration(target, xamlRoot);
        config.IsInputActive(true);
        config.Theme(theme);
        controller = DesktopAcrylicController();
        controller.Kind(DesktopAcrylicKind::Base);
        controller.SetSystemBackdropConfiguration(config);
        ApplyProperties();
        controller.AddSystemBackdropTarget(target);
    }

    void OnTargetDisconnected(winrt::Microsoft::UI::Composition::ICompositionSupportsSystemBackdrop const& target) {
        if (controller) {
            controller.RemoveSystemBackdropTarget(target);
            controller.Close();
            controller = nullptr;
        }
        config = nullptr;
        SystemBackdropT::OnTargetDisconnected(target);
    }

    void OnDefaultSystemBackdropConfigurationChanged(
        winrt::Microsoft::UI::Composition::ICompositionSupportsSystemBackdrop const& target,
        xaml::XamlRoot const& xamlRoot) {
        if (config) {
            auto next = GetDefaultSystemBackdropConfiguration(target, xamlRoot);
            config.IsInputActive(true);
            config.IsHighContrast(next.IsHighContrast());
            config.Theme(theme);
            ApplyProperties();
        }
    }
};
#endif

/// Attach a transient results flyout below a search box while it is in use.
inline void AttachSearchResults(controls::AutoSuggestBox const& box, Ctx const& ctx, SearchProps const& props, Build const& results) {
    if (!props.field || !results) return;
    auto content = MakeFlex(false, 2, xaml::Thickness{4, 4, 4, 4});
    auto rows = Parent::Of(content);
    rows.fillRows = true;
    results(rows, ctx.WithShell());
    controls::Flyout flyout;
    auto configureListPresenter = [](xaml::Style const& look) {
        // Match AutoSuggestBox's compact dropdown list geometry instead of
        // FlyoutPresenter's dialog-sized FlyoutContentPadding.
        look.Setters().Append(xaml::Setter(controls::Control::PaddingProperty(), winrt::box_value(xaml::Thickness{0, 0, 0, 0})));
        look.Setters().Append(xaml::Setter(xaml::FrameworkElement::MinHeightProperty(), winrt::box_value(0.0)));
        look.Setters().Append(xaml::Setter(xaml::FrameworkElement::MaxHeightProperty(), winrt::box_value(374.0)));
        look.Setters().Append(xaml::Setter(controls::ScrollViewer::HorizontalScrollModeProperty(), winrt::box_value(controls::ScrollMode::Disabled)));
        look.Setters().Append(xaml::Setter(controls::ScrollViewer::HorizontalScrollBarVisibilityProperty(), winrt::box_value(controls::ScrollBarVisibility::Disabled)));
    };
#if BERN_WINUI
    // Use WinUI 3's DWM DesktopAcrylicController system backdrop on a
    // windowed flyout (`ShouldConstrainToRootBounds(false)`): WinUI 3's
    // default FlyoutPresenterBackground (`AcrylicInAppFillColorDefaultBrush`)
    // and DesktopAcrylicKind::Base use ~0.85 luminosity opacity (nearly opaque
    // over light sidebars), while Thin uses a dark gray #D3D3D3 light tint.
    // Explicitly tuned DesktopAcrylicController properties provide clearly
    // visible Windows 11 frosted glass in both light and dark themes.
    bool useDesktopAcrylic = DesktopAcrylicAvailable();
    winrt::com_ptr<ThemedAcrylicBackdrop> backdrop;
    bool initialDark = ctx.appearance.empty() ? (ctx.win && ctx.win->root && IsDark(ctx.win->root)) : ctx.appearance == "dark";
    if (useDesktopAcrylic) {
        flyout.ShouldConstrainToRootBounds(false);
        backdrop = winrt::make_self<ThemedAcrylicBackdrop>(initialDark);
        flyout.SystemBackdrop(backdrop.as<media::SystemBackdrop>());
    } else {
        flyout.ShouldConstrainToRootBounds(true);
    }
    auto applyStyle = [flyout, ctx, backdrop, useDesktopAcrylic, configureListPresenter] {
        bool dark = ctx.appearance.empty() ? (ctx.win && ctx.win->root && IsDark(ctx.win->root)) : ctx.appearance == "dark";
        if (backdrop) backdrop->SetDark(dark);
        auto look = xaml::Markup::XamlReader::Load(LR"(<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" TargetType="FlyoutPresenter" />)").as<xaml::Style>();
        if (!ctx.appearance.empty()) {
            if (auto themed = PresenterTheme(L"FlyoutPresenter", dark ? "dark" : "light")) look.BasedOn(themed);
        } else if (auto base = Styles::Named(L"DefaultFlyoutPresenterStyle")) {
            look.BasedOn(base);
        }
        look.Setters().Append(xaml::Setter(xaml::FrameworkElement::RequestedThemeProperty(), winrt::box_value(dark ? xaml::ElementTheme::Dark : xaml::ElementTheme::Light)));
        configureListPresenter(look);
        if (useDesktopAcrylic) {
            look.Setters().Append(xaml::Setter(controls::Control::BackgroundProperty(), media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent())));
        }
        flyout.FlyoutPresenterStyle(look);
    };
    applyStyle();
    if (ctx.win && ctx.win->root && ctx.appearance.empty()) {
        auto root = ctx.win->root;
        auto token = root.ActualThemeChanged([applyStyle](auto&&, auto&&) { applyStyle(); });
        Reactive::OnCleanup([root, token] { root.ActualThemeChanged(token); });
    }
#else
    auto look = xaml::Markup::XamlReader::Load(LR"(<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" TargetType="FlyoutPresenter" />)").as<xaml::Style>();
    if (auto themed = PresenterTheme(L"FlyoutPresenter", ctx.appearance)) look.BasedOn(themed);
    else if (auto base = Styles::Named(L"DefaultFlyoutPresenterStyle")) look.BasedOn(base);
    configureListPresenter(look);
    flyout.FlyoutPresenterStyle(look);
#endif
    flyout.Content(content);
    auto field = *props.field;
    auto weakBox = winrt::make_weak(box);
    auto open = std::make_shared<bool>(false);
    // The field's text box inside the search box has the focus.
    auto focused = std::make_shared<bool>(false);
    bool suggest = props.suggest;
    auto show = [weakBox, flyout, content, open, focused, ctx, field, suggest] {
        auto box = weakBox.get();
        if (!box || !box.XamlRoot()) return;
        bool isFocused = *focused || box.FocusState() != xaml::FocusState::Unfocused;
        bool typed = suggest || !R::AsText(ctx.Peek(field)).empty();
        if (isFocused && typed && !*open) {
            content.MinWidth(box.ActualWidth() > 0 ? (std::max)(160.0, box.ActualWidth() - 2.0) : 200.0);
            controls::Primitives::FlyoutShowOptions options;
            options.ShowMode(controls::Primitives::FlyoutShowMode::Transient);
            options.Placement(controls::Primitives::FlyoutPlacementMode::BottomEdgeAlignedLeft);
            flyout.ShowAt(box, options);
        } else if (!typed && *open) {
            flyout.Hide();
        }
    };
    flyout.Opened([open, weakBox, content](auto&&, auto&&) {
        *open = true;
        if (auto box = weakBox.get()) content.MinWidth(box.ActualWidth() > 0 ? (std::max)(160.0, box.ActualWidth() - 2.0) : 200.0);
        Snapshot::Schedule();
    });
    flyout.Closed([open](auto&&, auto&&) {
        *open = false;
        Snapshot::Schedule();
    });
    box.GotFocus([show, focused](auto&&, auto&&) {
        *focused = true;
        show();
    });
    box.LostFocus([focused](auto&&, auto&&) { *focused = false; });
    box.TextChanged([focused, show](controls::AutoSuggestBox const&, controls::AutoSuggestBoxTextChangedEventArgs const& args) {
        if (args.Reason() == controls::AutoSuggestionBoxTextChangeReason::UserInput) {
            *focused = true;
            show();
        }
    });
    Reactive::Run([ctx, field, show] {
        ctx.Read(field);
        Reactive::Untrack([&] {
            show();
            return 0;
        });
    });
    // Choosing a result closes the list after the button's Click runs.
    content.AddHandler(xaml::UIElement::TappedEvent(), winrt::box_value(xaml::Input::TappedEventHandler([flyout](auto&&, auto&&) {
        Host::Post([flyout] { flyout.Hide(); });
    })), true);
    Reactive::OnImmediateCleanup([flyout] { flyout.Hide(); });
}

inline void ApplyMenuItemsLanguage(winrt::Windows::Foundation::Collections::IVector<controls::MenuFlyoutItemBase> const& items, winrt::hstring const& tag) {
    for (auto const& item : items) {
        if (item.Language() != tag) item.Language(tag);
        if (auto sub = item.try_as<controls::MenuFlyoutSubItem>()) ApplyMenuItemsLanguage(sub.Items(), tag);
    }
}

/// A menu in the appearance of the region it opens from (a player's dark
/// bar), as a context menu there is: that appearance's text and, where the
/// system has it, its frosted glass. Without an appearance of its own the
/// menu keeps the window's.
inline void ThemeMenu(controls::MenuFlyout const& flyout, std::string const& appearance, bool registerLanguageOpening = true, Win* win = nullptr) {
    if (!flyout) return;
#if BERN_WINUI
    (void)win;
    if (registerLanguageOpening) {
        ApplyMenuItemsLanguage(flyout.Items(), Wide(bern::Text::PeekLanguage()));
        flyout.Opening([weak = winrt::make_weak(flyout)](auto&&, auto&&) {
            if (auto menu = weak.get()) ApplyMenuItemsLanguage(menu.Items(), Wide(bern::Text::PeekLanguage()));
        });
    }
    if (appearance.empty()) return;
    bool dark = appearance == "dark";
    auto style = xaml::Markup::XamlReader::Load(LR"(<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" TargetType="MenuFlyoutPresenter" />)").as<xaml::Style>();
    if (auto themed = PresenterTheme(L"MenuFlyoutPresenter", appearance)) style.BasedOn(themed);
    style.Setters().Append(xaml::Setter(xaml::FrameworkElement::RequestedThemeProperty(), winrt::box_value(dark ? xaml::ElementTheme::Dark : xaml::ElementTheme::Light)));
    if (DesktopAcrylicAvailable()) {
        flyout.SystemBackdrop(winrt::make<ThemedAcrylicBackdrop>(dark));
        style.Setters().Append(xaml::Setter(controls::Control::BackgroundProperty(), media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent())));
    }
    flyout.MenuFlyoutPresenterStyle(style);
#else
    auto applyWin10MenuTheme = [appearance, win, alive = win ? std::weak_ptr<bool>(win->life) : std::weak_ptr<bool>()](controls::MenuFlyout const& flyout) {
        if (!flyout) return;
        std::string resolved = appearance;
        if (resolved.empty() && win && !alive.expired() && !win->closed) {
            if (win->appearanceMode == "dark" || win->appearanceMode == "light") resolved = win->appearanceMode;
            else if (win->root) resolved = IsDark(win->root) ? "dark" : "light";
        }
        if (resolved.empty()) {
            if (auto target = flyout.Target()) resolved = IsDark(target) ? "dark" : "light";
        }
        if (resolved.empty()) return;
        if (auto style = PresenterTheme(L"MenuFlyoutPresenter", resolved)) {
            flyout.MenuFlyoutPresenterStyle(style);
            // A popup window of its own would draw the window's material behind
            // a fixed-appearance region's text: keep regional overrides inside
            // the window, while window-level menus stay unconstrained.
            if (!appearance.empty()) flyout.ShouldConstrainToRootBounds(true);
        }
    };
    if (registerLanguageOpening) {
        ApplyMenuItemsLanguage(flyout.Items(), Wide(bern::Text::PeekLanguage()));
        flyout.Opening([weak = winrt::make_weak(flyout), applyWin10MenuTheme](auto&&, auto&&) {
            if (auto menu = weak.get()) {
                ApplyMenuItemsLanguage(menu.Items(), Wide(bern::Text::PeekLanguage()));
                applyWin10MenuTheme(menu);
            }
        });
    }
    applyWin10MenuTheme(flyout);
#endif
}

/// A search field; with results, they show below it while it is in use.
inline void Search(Parent const& p, Ctx const& ctx, SearchProps props, Build const& results) {
    if (!props.field) return;
    auto box = SearchBox(ctx, props);
    if (ctx.toolbar) box.Width(240);
    // A field standing in the page at its own size; without one it takes
    // the free width of its row and spans its column, as a text field does.
    if (props.width) box.Width(*props.width);
    else if (!ctx.toolbar) SetRole(box, L"bern-fill-width");
    if (props.height) box.Height(*props.height);
    if (props.fontSize) box.FontSize(*props.fontSize);
    if (results) AttachSearchResults(box, ctx, props, results);
    Place(p, box);
}

struct SwitchProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    /// Runs after the draft changed.
    Act then;
    /// `checked:`: engine state the switch shows; a change runs `change`
    /// with the new value.
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    char const* style = nullptr;
    char const* icon = nullptr;
    bool labelHidden = false;
    std::optional<ControlShape> shape;
    /// A `style!` variant: its `foreground` colors the knob while on.
    StyleDef const* look = nullptr;
};

/// What a control shows and how a change is made: a draft field, after
/// which an action runs, or a value read from state whose change runs a
/// command.
struct Model {
    std::function<Value()> read;
    std::function<Value()> peek;
    std::function<void(Value const&)> write;
};

inline Model ModelOf(Ctx const& ctx, std::optional<Field> field, Act then, Get current, std::function<void(Ctx const&, Value const&)> change) {
    Model model;
    if (current) {
        model.read = [ctx, current] { return current(ctx); };
        model.peek = [ctx, current] { return Reactive::Untrack([&] { return current(ctx); }); };
        model.write = [ctx, change](Value const& value) {
            if (change) change(ctx, value);
        };
    } else if (field) {
        auto f = *field;
        model.read = [ctx, f] { return ctx.Read(f); };
        model.peek = [ctx, f] { return ctx.Peek(f); };
        model.write = [ctx, f, then](Value const& value) {
            SetDraft(ctx, f, value);
            if (then) then(ctx);
        };
    }
    return model;
}

inline void Switch(Parent const& p, Ctx const& ctx, SwitchProps props) {
    auto model = ModelOf(ctx, props.field, props.then, props.current, props.change);
    if (!model.read) return;
    auto text = Bound(ctx, props.label);
    auto updating = std::make_shared<bool>(false);
    auto on = [model] { return model.read() == Value::Bool(true); };
    auto set = [model](bool value) { model.write(Value::Bool(value)); };
    std::function<void()> flip = [model] { model.write(Value::Bool(!(model.peek() == Value::Bool(true)))); };
    Actions actions{.activate = flip,
        .setBool = set,
        .value = [model] { return std::optional<std::string>(model.peek() == Value::Bool(true) ? "true" : "false"); }};
    if ((props.style && std::string_view(props.style) == "button") || ctx.toolbar) {
        // A button that stays pressed while on; in a toolbar its icon alone.
        controls::Primitives::ToggleButton toggle;
        bool iconOnly = props.icon && ctx.toolbar;
        if (iconOnly) toggle.Content(Icons::Icon(props.icon));
        else toggle.Content(Content(text, props.icon));
        if (text)
            Reactive::Run([toggle, text, hasTooltip = ctx.hasTooltip] {
                auto name = text();
                if (!hasTooltip) SetToolTip(toggle, winrt::box_value(name));
                xaml::Automation::AutomationProperties::SetName(toggle, name);
            });
        Reactive::Run([toggle, on, updating] {
            bool value = on();
            auto current = toggle.IsChecked();
            if (!current || current.Value() != value) {
                *updating = true;
                toggle.IsChecked(value);
                *updating = false;
            }
        });
        toggle.Checked([updating, set](auto&&, auto&&) { if (!*updating) set(true); });
        toggle.Unchecked([updating, set](auto&&, auto&&) { if (!*updating) set(false); });
        ShapeControl(ctx, toggle, props.shape);
        KeepWidth(toggle);
        if (p.isList && !ctx.toolbar) p.Add(props.labelHidden ? xaml::UIElement(Card(toggle)) : xaml::UIElement(LabeledCard(text, toggle)));
        else p.Add(toggle);
        Controls::Register(ctx, props.id, "switch", text, nullptr, std::move(actions));
        return;
    }
    if (props.style && std::string_view(props.style) == "checkbox") {
        controls::CheckBox check;
        if (text && !props.labelHidden) check.Content(TextOf(text));
        check.MinWidth(0);
        BindName(check, text);
        Reactive::Run([check, on, updating] {
            bool value = on();
            auto current = check.IsChecked();
            if (!current || current.Value() != value) {
                *updating = true;
                check.IsChecked(value);
                *updating = false;
            }
        });
        check.Checked([updating, set](auto&&, auto&&) { if (!*updating) set(true); });
        check.Unchecked([updating, set](auto&&, auto&&) { if (!*updating) set(false); });
        Place(p, check);
    } else {
        controls::ToggleSwitch toggle;
        // The switch alone, as the design draws it: its label says what it
        // turns on, so no “On”/“Off” beside it.
        toggle.OnContent(nullptr);
        toggle.OffContent(nullptr);
        toggle.MinWidth(0);
        toggle.Loaded([](IInspectable const& sender, auto&&) {
            auto t = sender.try_as<controls::ToggleSwitch>();
            if (!t) return;
            auto switchArea = TemplatePart(t, L"SwitchAreaGrid");
            if (!switchArea) return;
            auto innerGrid = media::VisualTreeHelper::GetParent(switchArea).try_as<controls::Grid>();
            if (!innerGrid) return;
            // Win10 UWP generic.xaml hardcodes MinWidth="154" on the inner Grid.
            innerGrid.MinWidth(0);
            // Collapse the 12 DIP spacer column between switch and On/Off content when empty.
            if (!t.OnContent() && !t.OffContent()) {
                auto cols = innerGrid.ColumnDefinitions();
                if (cols.Size() >= 3) {
                    auto spacer = cols.GetAt(1);
                    spacer.Width(xaml::GridLength{0, xaml::GridUnitType::Pixel});
                    spacer.MaxWidth(0);
                }
            }
        });
        // The style's foreground is the knob while on, in every state.
        if (props.look && props.look->base.foreground) {
            auto knob = *props.look->base.foreground;
            ApplyThemedPaints(toggle, {{L"ToggleSwitchKnobFillOn", knob}, {L"ToggleSwitchKnobFillOnPointerOver", knob},
                {L"ToggleSwitchKnobFillOnPressed", knob}});
        }
        BindName(toggle, text);
        Reactive::Run([toggle, on, updating] {
            bool value = on();
            if (toggle.IsOn() != value) {
                *updating = true;
                toggle.IsOn(value);
                *updating = false;
            }
        });
        toggle.Toggled([weak = winrt::make_weak(toggle), updating, set](auto&&, auto&&) {
            if (auto toggle = weak.get(); toggle && !*updating) set(toggle.IsOn());
        });
        if (p.isList) {
            p.Add(props.labelHidden ? xaml::UIElement(Card(toggle)) : xaml::UIElement(LabeledCard(text, toggle)));
        } else {
            if (text && !props.labelHidden) toggle.Header(TextOf(text));
            p.Add(toggle);
        }
    }
    Controls::Register(ctx, props.id, "switch", text, nullptr, std::move(actions));
}

struct SliderProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    /// `current:`: engine state the slider shows; letting go runs
    /// `change` with the new value.
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    bool continuous = false;
    std::optional<double> min, max, step;
    char const* minIcon = nullptr;
    char const* maxIcon = nullptr;
    Act commit;
    bool labelHidden = false;
    /// `hover`: where the pointer is along the track while it is over the
    /// slider, and none otherwise.
    std::optional<Field> hover;
    /// `axis: vertical`: upright, the minimum at the bottom, as tall as it
    /// is given.
    bool vertical = false;
};

/// Where the pointer is along a slider's travel, from 0 at its minimum to
/// 1 at its maximum. The thumb's centre travels the track less one thumb.
/// Positions relative to the track already run from its minimum end, the
/// right one when it flows right to left.
inline double SliderFraction(controls::Slider const& slider, xaml::Input::PointerRoutedEventArgs const& args) {
    if (slider.Orientation() == controls::Orientation::Vertical) {
        // Upright: the minimum is at the bottom unless reversed.
        xaml::UIElement track = slider;
        double height = slider.ActualHeight(), inset = 0;
        if (auto thumb = TemplatePart(slider, L"VerticalThumb")) {
            inset = thumb.ActualHeight();
            if (auto frame = media::VisualTreeHelper::GetParent(thumb).try_as<xaml::FrameworkElement>()) {
                track = frame;
                height = frame.ActualHeight();
            }
        }
        double travel = height - inset;
        double y = args.GetCurrentPoint(track).Position().Y;
        double fromTop = travel > 0 ? (std::clamp)((y - inset / 2) / travel, 0.0, 1.0) : 0.0;
        return slider.IsDirectionReversed() ? fromTop : 1 - fromTop;
    }
    xaml::UIElement track = slider;
    double width = slider.ActualWidth(), inset = 0;
    if (auto thumb = TemplatePart(slider, L"HorizontalThumb")) {
        inset = thumb.ActualWidth();
        if (auto frame = media::VisualTreeHelper::GetParent(thumb).try_as<xaml::FrameworkElement>()) {
            track = frame;
            width = frame.ActualWidth();
        }
    }
    double travel = width - inset;
    double x = args.GetCurrentPoint(track).Position().X;
    double fraction = travel > 0 ? (std::clamp)((x - inset / 2) / travel, 0.0, 1.0) : 0.0;
    return slider.IsDirectionReversed() ? 1 - fraction : fraction;
}

/// A slider: dragging only updates this window's draft as a preview, and
/// releasing commits once; keyboard changes commit at once. A slider
/// showing engine state moves only itself while dragged and runs its
/// command on release.
inline void Slider(Parent const& p, Ctx const& ctx, SliderProps props) {
    if (!props.field && !props.current) return;
    auto text = Bound(ctx, props.label);
    double low = props.min.value_or(0), high = props.max.value_or(1);
    double step = props.step.value_or((high - low) / 100);
    controls::Slider slider;
    slider.Minimum(low);
    slider.Maximum(high);
    slider.StepFrequency(step);
    slider.SmallChange(step);
    slider.LargeChange((high - low) / 10);
    if (props.vertical) {
        slider.Orientation(controls::Orientation::Vertical);
        slider.MinHeight(80);
        slider.HorizontalAlignment(xaml::HorizontalAlignment::Center);
        slider.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    } else {
        slider.MinWidth(props.labelHidden ? 48 : 200);
        slider.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    }
    auto run = Run(ctx, props.commit);
    auto snap = [low, high, explicitStep = props.step](double value) {
        if (explicitStep && *explicitStep > 0) value = low + std::round((value - low) / *explicitStep) * *explicitStep;
        return (std::clamp)(value, low, high);
    };
    struct SliderState {
        bool updating = false;
        bool dragging = false;
        bool alive = true;
        bool pendingCommit = false;
        bool hasCommitted = false;
        uint64_t pendingGen = 0;
        uint64_t awaitingGen = 0;
        double latest = 0.0;
        std::optional<double> lastSubmitted;
        std::optional<double> awaitingValue;
        std::chrono::steady_clock::time_point lastCommitAt{};
        std::chrono::steady_clock::time_point awaitingUntil{};
    };
    auto state = std::make_shared<SliderState>();
    auto field = props.field;
    auto current = props.current;
    auto change = props.change;
    auto read = [ctx, field, current] { return field ? ctx.Read(*field) : current(ctx); };
    auto peek = [ctx, field, current] { return field ? ctx.Peek(*field) : Reactive::Untrack([&] { return current(ctx); }); };
    // Where the value goes: the draft, then the action; or the command.
    auto give = [ctx, field, change, run](double value, bool done) {
        if (field) {
            SetDraft(ctx, *field, Value::Float(value));
            if (done && run) run();
        } else if (done && change) {
            change(ctx, Value::Float(value));
        }
    };
    auto submit = [state, give](double value, bool force) {
        if (!state->alive) return;
        if (!force && state->lastSubmitted && std::abs(*state->lastSubmitted - value) <= 1e-12) return;
        state->lastSubmitted = value;
        state->lastCommitAt = std::chrono::steady_clock::now();
        state->hasCommitted = true;
        give(value, true);
    };
    auto scheduleContinuous = [state, submit](double value) {
        state->latest = value;
        auto now = std::chrono::steady_clock::now();
        constexpr auto kInterval = std::chrono::milliseconds(16);
        if (!state->hasCommitted || now - state->lastCommitAt >= kInterval) {
            ++state->pendingGen;
            state->pendingCommit = false;
            submit(value, false);
        } else if (!state->pendingCommit) {
            state->pendingCommit = true;
            uint64_t gen = ++state->pendingGen;
            auto wait = std::chrono::duration_cast<std::chrono::milliseconds>(kInterval - (now - state->lastCommitAt));
            if (wait.count() < 1) wait = std::chrono::milliseconds(1);
            Host::After(wait, [state, gen, submit] {
                if (!state->alive || !state->pendingCommit || state->pendingGen != gen) return;
                state->pendingCommit = false;
                submit(state->latest, false);
            });
        }
    };
    auto armAwait = [state, peek, weak = winrt::make_weak(slider)](double target) {
        double currentVal = R::AsDouble(peek());
        if (std::abs(currentVal - target) <= 1e-6) {
            state->awaitingValue.reset();
            ++state->awaitingGen;
            return;
        }
        state->awaitingValue = target;
        state->awaitingUntil = std::chrono::steady_clock::now() + std::chrono::milliseconds(350);
        uint64_t gen = ++state->awaitingGen;
        Host::After(std::chrono::milliseconds(350), [state, gen, peek, weak] {
            if (!state->alive || state->dragging || state->pendingCommit || state->awaitingGen != gen || !state->awaitingValue) return;
            state->awaitingValue.reset();
            double settled = R::AsDouble(peek());
            state->lastSubmitted = settled;
            if (auto slider = weak.get(); slider && std::abs(slider.Value() - settled) > 1e-12) {
                state->updating = true;
                slider.Value(settled);
                state->updating = false;
            }
        });
    };
    Reactive::Run([slider, read, state] {
        double value = R::AsDouble(read());
        if (!state->alive || state->dragging || state->pendingCommit) return;
        if (state->awaitingValue) {
            if (std::abs(value - *state->awaitingValue) <= 1e-6) {
                state->awaitingValue.reset();
                ++state->awaitingGen;
            } else if (std::chrono::steady_clock::now() < state->awaitingUntil) {
                return;
            } else {
                state->awaitingValue.reset();
                ++state->awaitingGen;
            }
        }
        state->lastSubmitted = value;
        if (std::abs(slider.Value() - value) > 1e-12) {
            state->updating = true;
            slider.Value(value);
            state->updating = false;
        }
    });
    slider.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(xaml::Input::PointerEventHandler([state](auto&&, auto&&) {
        state->dragging = true;
        state->awaitingValue.reset();
        ++state->awaitingGen;
    })), true);
    auto release = [state, submit, armAwait, weak = winrt::make_weak(slider), snap, continuous = props.continuous](auto&&, auto&&) {
        if (!state->dragging) return;
        state->dragging = false;
        ++state->pendingGen;
        state->pendingCommit = false;
        if (auto slider = weak.get()) {
            double finalVal = snap(slider.Value());
            submit(finalVal, !continuous);
            armAwait(finalVal);
        }
    };
    slider.AddHandler(xaml::UIElement::PointerReleasedEvent(), winrt::box_value(xaml::Input::PointerEventHandler(release)), true);
    slider.AddHandler(xaml::UIElement::PointerCaptureLostEvent(), winrt::box_value(xaml::Input::PointerEventHandler(release)), true);
    slider.ValueChanged([state, give, submit, scheduleContinuous, armAwait, snap, continuous = props.continuous](auto&&, controls::Primitives::RangeBaseValueChangedEventArgs const& args) {
        if (state->updating || !state->alive) return;
        double next = snap(args.NewValue());
        if (state->dragging) {
            if (continuous) scheduleContinuous(next);
            else give(next, false);
        } else {
            ++state->pendingGen;
            state->pendingCommit = false;
            submit(next, !continuous);
            armAwait(next);
        }
    });
    Reactive::OnCleanup([state, submit, continuous = props.continuous] {
        if (continuous && state->dragging && state->pendingCommit) {
            state->pendingCommit = false;
            submit(state->latest, false);
        }
        state->alive = false;
        ++state->pendingGen;
        ++state->awaitingGen;
    });
    BindName(slider, text);
    if (props.hover) {
        auto hover = *props.hover;
        auto last = std::make_shared<std::optional<double>>();
        auto set = [ctx, hover, last](std::optional<double> at) {
            if (*last == at) return;
            *last = at;
            SetDraft(ctx, hover, at ? Value::Some(Value::Float(*at)) : Value::None());
        };
        // PointerExited is raised directly on the slider when the pointer
        // leaves it (including when a popup or flyout covers it at the same
        // coordinates), so always clear hover there. Capture loss may happen
        // while the pointer is still over the slider, so check bounds for it.
        auto follow = [set](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const& args) {
            if (args.Pointer().PointerDeviceType() == PointerKind::Touch) return;
            auto slider = sender.as<controls::Slider>();
            auto at = args.GetCurrentPoint(slider).Position();
            bool over = at.X >= 0 && at.Y >= 0 && at.X < slider.ActualWidth() && at.Y < slider.ActualHeight();
            set(over ? std::optional<double>(SliderFraction(slider, args)) : std::nullopt);
        };
        auto clear = [set](auto&&, auto&&) { set(std::nullopt); };
        using Handler = xaml::Input::PointerEventHandler;
        for (auto const& routed : {xaml::UIElement::PointerEnteredEvent(), xaml::UIElement::PointerMovedEvent(),
                 xaml::UIElement::PointerCaptureLostEvent()})
            slider.AddHandler(routed, winrt::box_value(Handler(follow)), true);
        slider.AddHandler(xaml::UIElement::PointerExitedEvent(), winrt::box_value(Handler(clear)), true);
        slider.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(Handler(clear)), true);
        Reactive::OnImmediateCleanup([set] { set(std::nullopt); });
    }
    controls::Grid track;
    if (props.vertical) {
        // Upright: the maximum's icon above, the minimum's below.
        track.RowSpacing(8);
        track.RowDefinitions().Append(GridRow(AutoLength()));
        track.RowDefinitions().Append(GridRow(Star()));
        track.RowDefinitions().Append(GridRow(AutoLength()));
        if (props.maxIcon) {
            auto icon = Icons::Icon(props.maxIcon, 14);
            icon.HorizontalAlignment(xaml::HorizontalAlignment::Center);
            track.Children().Append(icon);
        }
        controls::Grid::SetRow(slider, 1);
        track.Children().Append(slider);
        if (props.minIcon) {
            auto icon = Icons::Icon(props.minIcon, 14);
            icon.HorizontalAlignment(xaml::HorizontalAlignment::Center);
            controls::Grid::SetRow(icon, 2);
            track.Children().Append(icon);
        }
    } else {
        track.ColumnSpacing(8);
        track.ColumnDefinitions().Append(Column(AutoLength()));
        track.ColumnDefinitions().Append(Column(Star()));
        track.ColumnDefinitions().Append(Column(AutoLength()));
        if (props.minIcon) {
            auto icon = Icons::Icon(props.minIcon, 14);
            icon.VerticalAlignment(xaml::VerticalAlignment::Center);
            track.Children().Append(icon);
        }
        controls::Grid::SetColumn(slider, 1);
        track.Children().Append(slider);
        if (props.maxIcon) {
            auto icon = Icons::Icon(props.maxIcon, 14);
            icon.VerticalAlignment(xaml::VerticalAlignment::Center);
            controls::Grid::SetColumn(icon, 2);
            track.Children().Append(icon);
        }
    }
    xaml::UIElement content{nullptr};
    if (props.labelHidden) {
        content = track;
    } else if (props.vertical) {
        // Vertical slider with a visible label: give the track the remaining height.
        controls::Grid box;
        box.RowSpacing(6);
        box.RowDefinitions().Append(GridRow(AutoLength()));
        box.RowDefinitions().Append(GridRow(Star()));
        auto caption = TextOf(text);
        caption.HorizontalAlignment(xaml::HorizontalAlignment::Center);
        box.Children().Append(caption);
        controls::Grid::SetRow(track, 1);
        box.Children().Append(track);
        content = box;
    } else {
        content = Stacked(text, track);
    }
    // A slider takes the width it is given, as on the other targets; an
    // upright one the height.
    SetRole(content.as<xaml::FrameworkElement>(), props.vertical ? L"bern-fill-height" : L"bern-fill-width");
    if (p.isList) p.Add(Card(content));
    else p.Add(content);
    Controls::Register(ctx, props.id, "slider", text, nullptr,
        Actions{.setNumber = [give, snap](double number) { give(snap(number), true); },
            .value = [peek] { return std::optional<std::string>(R::Number(R::AsDouble(peek()))); }});
}

struct ColorPickerProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    Act commit;
    bool labelHidden = false;
    double width = 0;
    double height = 0;
    double corner = -1;
};

/// A 24-bit sRGB color (`0xRRGGBB`) swatch button whose flyout hosts the
/// native WinUI ColorPicker.
inline void ColorPicker(Parent const& p, Ctx const& ctx, ColorPickerProps props) {
    if (!props.field && !props.current) return;
    auto text = Bound(ctx, props.label);
    auto field = props.field;
    auto current = props.current;
    auto change = props.change;
    auto run = Run(ctx, props.commit);
    auto read = [ctx, field, current] { return field ? ctx.Read(*field) : current(ctx); };
    auto peek = [ctx, field, current] { return field ? ctx.Peek(*field) : Reactive::Untrack([&] { return current(ctx); }); };
    auto asRgb = [](Value const& v) -> uint32_t {
        long long n = v.kind == Value::Kind::Int ? v.i : static_cast<long long>(std::llround(R::AsDouble(v)));
        return static_cast<uint32_t>((std::clamp)(n, 0LL, 0xffffffLL));
    };
    auto toColor = [](uint32_t rgb) {
        return winrt::Windows::UI::Color{255, static_cast<uint8_t>((rgb >> 16) & 0xff),
            static_cast<uint8_t>((rgb >> 8) & 0xff), static_cast<uint8_t>(rgb & 0xff)};
    };
    auto toRgb = [](winrt::Windows::UI::Color c) -> uint32_t {
        return (static_cast<uint32_t>(c.R) << 16) | (static_cast<uint32_t>(c.G) << 8) | static_cast<uint32_t>(c.B);
    };
    auto give = [ctx, field, change, run](uint32_t rgb) {
        rgb &= 0xffffffu;
        if (field) {
            auto const& ty = app->catalog.sessions[field->session].fields[field->field].second;
            Value out = ty.kind == BType::Kind::Int ? Value::Int(static_cast<int64_t>(rgb)) : Value::Float(static_cast<double>(rgb));
            SetDraft(ctx, *field, out);
            if (run) run();
        } else if (change) {
            change(ctx, Value::Float(static_cast<double>(rgb)));
        }
    };

    controls::Button button;
    controls::Border swatch;
    bool compact = props.width > 0 || props.height > 0;
    if (compact) {
        double w = props.width > 0 ? props.width : (props.height > 0 ? props.height : 44.0);
        double h = props.height > 0 ? props.height : (props.width > 0 ? props.width : 26.0);
        double outerCorner = props.corner >= 0 ? props.corner : 2.0;
        double innerCorner = props.corner >= 0 ? props.corner : 1.0;
        button.Width(w);
        button.Height(h);
        button.MinWidth(0);
        button.MinHeight(0);
        button.Padding(xaml::Thickness{0, 0, 0, 0});
        button.CornerRadius(xaml::CornerRadius{outerCorner, outerCorner, outerCorner, outerCorner});
        button.BorderThickness(xaml::Thickness{1, 1, 1, 1});
        button.BorderBrush(media::SolidColorBrush(winrt::Windows::UI::Color{180, 0, 0, 0}));
        swatch.MinWidth(0);
        swatch.MinHeight(0);
        swatch.CornerRadius(xaml::CornerRadius{innerCorner, innerCorner, innerCorner, innerCorner});
        swatch.BorderThickness(xaml::Thickness{1, 1, 1, 1});
        swatch.BorderBrush(media::SolidColorBrush(winrt::Windows::UI::Color{72, 255, 255, 255}));
    } else {
        double outerCorner = props.corner >= 0 ? props.corner : 6.0;
        double innerCorner = props.corner >= 0 ? (std::max)(0.0, props.corner - 2.0) : 3.0;
        button.Width(44);
        button.Height(26);
        button.Padding(xaml::Thickness{3, 3, 3, 3});
        button.CornerRadius(xaml::CornerRadius{outerCorner, outerCorner, outerCorner, outerCorner});
        swatch.MinWidth(36);
        swatch.MinHeight(18);
        swatch.CornerRadius(xaml::CornerRadius{innerCorner, innerCorner, innerCorner, innerCorner});
        swatch.BorderThickness(xaml::Thickness{1, 1, 1, 1});
        swatch.BorderBrush(media::SolidColorBrush(winrt::Windows::UI::Color{48, 128, 128, 128}));
    }
    button.HorizontalContentAlignment(xaml::HorizontalAlignment::Stretch);
    button.VerticalContentAlignment(xaml::VerticalAlignment::Stretch);
    swatch.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    swatch.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    button.Content(swatch);
    BindName(button, text);

    Reactive::Run([swatch, read, asRgb, toColor] {
        swatch.Background(media::SolidColorBrush(toColor(asRgb(read()))));
    });

    controls::ColorPicker picker;
    picker.IsAlphaEnabled(false);
    picker.IsColorSliderVisible(true);
    picker.IsColorChannelTextInputVisible(true);
    picker.IsHexInputVisible(true);
    auto updating = std::make_shared<bool>(false);
    picker.ColorChanged([updating, give, toRgb](auto&&, controls::ColorChangedEventArgs const& args) {
        if (*updating) return;
        give(toRgb(args.NewColor()));
    });

    controls::Flyout flyout;
#if BERN_WINUI
    // Render the color picker in an unconstrained native popup window so compact
    // utility windows never clip its spectrum, sliders, or channel inputs.
    flyout.ShouldConstrainToRootBounds(false);
    auto applyFlyoutTheme = [flyout, ctx] {
        bool dark = ctx.appearance.empty() ? (ctx.win && ctx.win->root && IsDark(ctx.win->root)) : ctx.appearance == "dark";
        auto look = xaml::Markup::XamlReader::Load(LR"(<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" TargetType="FlyoutPresenter" />)").as<xaml::Style>();
        if (!ctx.appearance.empty()) {
            if (auto themed = PresenterTheme(L"FlyoutPresenter", dark ? "dark" : "light")) look.BasedOn(themed);
        } else if (auto base = Styles::Named(L"DefaultFlyoutPresenterStyle")) {
            look.BasedOn(base);
        }
        look.Setters().Append(xaml::Setter(xaml::FrameworkElement::RequestedThemeProperty(), winrt::box_value(dark ? xaml::ElementTheme::Dark : xaml::ElementTheme::Light)));
        flyout.FlyoutPresenterStyle(look);
    };
    applyFlyoutTheme();
    if (ctx.win && ctx.win->root && ctx.appearance.empty()) {
        auto root = ctx.win->root;
        auto token = root.ActualThemeChanged([applyFlyoutTheme](auto&&, auto&&) { applyFlyoutTheme(); });
        Reactive::OnCleanup([root, token] { root.ActualThemeChanged(token); });
    }
#endif
    flyout.Content(picker);
    flyout.Opening([picker, updating, peek, asRgb, toColor](auto&&, auto&&) {
        *updating = true;
        picker.Color(toColor(asRgb(peek())));
        *updating = false;
    });
    button.Flyout(flyout);

    if (p.isList) {
        p.Add(props.labelHidden ? xaml::UIElement(Card(button)) : xaml::UIElement(LabeledCard(text, button)));
    } else if (props.labelHidden || !text) {
        p.Add(button);
    } else {
        controls::Grid row;
        row.ColumnSpacing(12);
        row.ColumnDefinitions().Append(Column(Star()));
        row.ColumnDefinitions().Append(Column(AutoLength()));
        controls::TextBlock label;
        label.VerticalAlignment(xaml::VerticalAlignment::Center);
        BindText(label, text);
        row.Children().Append(label);
        controls::Grid::SetColumn(button, 1);
        row.Children().Append(button);
        p.Add(row);
    }
    Controls::Register(ctx, props.id, "color_picker", text, nullptr,
        Actions{.setNumber = [give](double number) {
            if (std::isfinite(number)) give(static_cast<uint32_t>((std::clamp)(std::llround(number), 0LL, 0xffffffLL)));
        }, .value = [peek, asRgb] {
            return std::optional<std::string>(std::to_string(asRgb(peek())));
        }});
}

/// One option of a picker: variant index, variant name and label.
struct PickOption {
    uint32_t value = 0;
    char const* name = "";
    Str label;
};

/// A row of exclusive toggle buttons: the segmented control of the system
/// XAML, which has no selector bar.
struct Segments {
    xaml::FrameworkElement element{nullptr};
    std::function<void(int)> select;
    std::function<void(std::function<void(int)>)> onSelect;
};

/// `shape: capsule` segments: the options on a capsule track, the chosen
/// one on a solid capsule of its own, its text semibold. Uses ToggleButtons
/// so screen readers and UI Automation expose the selected option.
inline Segments MakeCapsuleSegments(Ctx const& ctx, std::vector<Str> const& labels, std::optional<ControlShape> const& shape = std::nullopt) {
    Segments segments;
    controls::Border track;
    track.CornerRadius(xaml::CornerRadius{16, 16, 16, 16});
    track.Padding(xaml::Thickness{3, 3, 3, 3});
    track.HorizontalAlignment(xaml::HorizontalAlignment::Left);
    track.VerticalAlignment(xaml::VerticalAlignment::Center);
    if (auto style = Styles::Themed(L"Border", {{L"Background", RoleKey("fill.subtle")}})) track.Style(style);
    controls::StackPanel row;
    row.Orientation(controls::Orientation::Horizontal);
    track.Child(row);
    struct Item {
        controls::Border thumb;
        controls::Primitives::ToggleButton button;
        controls::TextBlock text;
    };
    auto items = std::make_shared<std::vector<Item>>();
    auto handler = std::make_shared<std::function<void(int)>>();
    auto updating = std::make_shared<bool>(false);
    auto show = [weak = std::weak_ptr<std::vector<Item>>(items), updating](int index) {
        auto items = weak.lock();
        if (!items) return;
        UpdatingGuard guard(*updating);
        for (size_t j = 0; j < items->size(); ++j) {
            bool on = static_cast<int>(j) == index;
            (*items)[j].thumb.Opacity(on ? 1.0 : 0.0);
            (*items)[j].button.IsChecked(on);
            (*items)[j].text.FontWeight(WeightNamed(on ? "semibold" : "regular"));
        }
    };
    xaml::ScalarTransition fade;
    fade.Duration(std::chrono::milliseconds(150));
    winrt::Windows::UI::Color const none{0, 0, 0, 0};
    winrt::Windows::UI::Color const hoverDark = kWinUI ? winrt::Windows::UI::Color{0x0F, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0x1E, 0xFF, 0xFF, 0xFF};
    winrt::Windows::UI::Color const hoverLight = kWinUI ? winrt::Windows::UI::Color{0x09, 0x00, 0x00, 0x00} : winrt::Windows::UI::Color{0x14, 0x00, 0x00, 0x00};
    winrt::Windows::UI::Color const textDark{0xFF, 0xFF, 0xFF, 0xFF};
    winrt::Windows::UI::Color const textLight = kWinUI ? winrt::Windows::UI::Color{0xE4, 0x00, 0x00, 0x00} : winrt::Windows::UI::Color{0xFF, 0x00, 0x00, 0x00};
    auto hoverKey = RoleKey("fill.subtle");
    auto textKey = kWinUI ? L"TextFillColorPrimaryBrush" : L"SystemControlForegroundBaseHighBrush";
    for (size_t i = 0; i < labels.size(); ++i) {
        controls::Grid cell;
        controls::Border thumb;
        thumb.CornerRadius(xaml::CornerRadius{13, 13, 13, 13});
        thumb.BorderThickness(xaml::Thickness{1, 1, 1, 1});
        if (hasRuntimePalette) {
            PaintWith<controls::Border>(thumb, L"Border", L"Background", Paint{"control.thumb"},
                [](controls::Border const& e, media::Brush const& b) { e.Background(b); });
            PaintWith<controls::Border>(thumb, L"Border", L"BorderBrush", Paint{"control.border"},
                [](controls::Border const& e, media::Brush const& b) { e.BorderBrush(b); });
        } else if (auto style = Styles::Themed(L"Border", {{L"Background", RoleKey("control.thumb")}, {L"BorderBrush", RoleKey("control.border")}})) {
            thumb.Style(style);
        }
        thumb.Opacity(0);
        thumb.OpacityTransition(fade);
        controls::Primitives::ToggleButton button;
        Styles::ApplyIsolatedThemeBrushes(button, {
            {L"ToggleButtonBackground", "transparent", nullptr, none, none},
            {L"ToggleButtonBackgroundPointerOver", "fill.subtle", hoverKey, hoverDark, hoverLight},
            {L"ToggleButtonBackgroundPressed", "fill.subtle", hoverKey, hoverDark, hoverLight},
            {L"ToggleButtonBackgroundChecked", "transparent", nullptr, none, none},
            {L"ToggleButtonBackgroundCheckedPointerOver", "transparent", nullptr, none, none},
            {L"ToggleButtonBackgroundCheckedPressed", "transparent", nullptr, none, none},
            {L"ToggleButtonForeground", "text.primary", textKey, textDark, textLight},
            {L"ToggleButtonForegroundPointerOver", "text.primary", textKey, textDark, textLight},
            {L"ToggleButtonForegroundPressed", "text.primary", textKey, textDark, textLight},
            {L"ToggleButtonForegroundChecked", "text.primary", textKey, textDark, textLight},
            {L"ToggleButtonForegroundCheckedPointerOver", "text.primary", textKey, textDark, textLight},
            {L"ToggleButtonForegroundCheckedPressed", "text.primary", textKey, textDark, textLight},
            {L"ToggleButtonBorderBrush", "transparent", nullptr, none, none},
            {L"ToggleButtonBorderBrushPointerOver", "transparent", nullptr, none, none},
            {L"ToggleButtonBorderBrushPressed", "transparent", nullptr, none, none},
            {L"ToggleButtonBorderBrushChecked", "transparent", nullptr, none, none},
            {L"ToggleButtonBorderBrushCheckedPointerOver", "transparent", nullptr, none, none},
            {L"ToggleButtonBorderBrushCheckedPressed", "transparent", nullptr, none, none},
        });
        button.MinWidth(0);
        button.MinHeight(0);
        button.Padding(xaml::Thickness{14, 4, 14, 4});
        button.CornerRadius(xaml::CornerRadius{13, 13, 13, 13});
        controls::TextBlock text;
        auto label = labels[i];
        Reactive::Run([button, text, label, ctx] {
            auto shown = label(ctx);
            text.Text(shown);
            xaml::Automation::AutomationProperties::SetName(button, shown);
        });
        button.Content(text);
        int index = static_cast<int>(i);
        button.Click([show, handler, updating, index](auto&&, auto&&) {
            if (*updating) return;
            show(index);
            if (*handler) (*handler)(index);
        });
        cell.Children().Append(thumb);
        cell.Children().Append(button);
        row.Children().Append(cell);
        items->push_back(Item{thumb, button, text});
    }
    if (shape && shape->height.Given()) {
        BindLen(ctx, shape->height, nullptr, [track, items](double h) {
            double size = (std::max)(0.0, h);
            double outer = size / 2.0;
            double inner = (std::max)(0.0, outer - 3.0);
            track.Height(size);
            track.CornerRadius(xaml::CornerRadius{outer, outer, outer, outer});
            for (auto const& item : *items) {
                item.thumb.CornerRadius(xaml::CornerRadius{inner, inner, inner, inner});
                item.button.CornerRadius(xaml::CornerRadius{inner, inner, inner, inner});
                item.button.Padding(xaml::Thickness{14, 0, 14, 0});
                item.button.VerticalAlignment(xaml::VerticalAlignment::Stretch);
            }
        });
    }
    segments.element = track;
    // The items live as long as the track.
    segments.select = [show, items](int index) { show(index); };
    segments.onSelect = [handler](std::function<void(int)> next) { *handler = std::move(next); };
    return segments;
}

/// Narrow a `ComboBox`'s default `MinWidth(160)` when an enclosing container
/// has a narrower explicit `Width` or `MaxWidth`.
inline void FitNarrowCombo(controls::ComboBox const& combo) {
    combo.Loaded([](IInspectable const& sender, auto&&) {
        auto combo = sender.as<controls::ComboBox>();
        double limit = combo.MinWidth();
        for (auto node = media::VisualTreeHelper::GetParent(combo); node; node = media::VisualTreeHelper::GetParent(node)) {
            auto framework = node.try_as<xaml::FrameworkElement>();
            if (!framework) continue;
            double bound = std::numeric_limits<double>::infinity();
            if (!std::isnan(framework.Width())) bound = (std::min)(bound, framework.Width());
            if (std::isfinite(framework.MaxWidth())) bound = (std::min)(bound, framework.MaxWidth());
            if (!std::isfinite(bound)) continue;
            if (bound < limit) {
                combo.MinWidth(0);
                combo.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
            }
            break;
        }
    });
}

inline Segments MakeSegments(Ctx const& ctx, std::vector<Str> const& labels, std::vector<char const*> const& icons = {}) {
    Segments segments;
#if BERN_WINUI
    {
        controls::SelectorBar bar;
        auto items = std::make_shared<std::vector<controls::SelectorBarItem>>();
        for (size_t i = 0; i < labels.size(); ++i) {
            controls::SelectorBarItem item;
            if (i < icons.size() && icons[i]) item.Icon(Icons::Icon(icons[i]));
            auto label = labels[i];
            Reactive::Run([item, label, ctx] {
                auto lang = Wide(bern::Text::Language());
                auto shown = label(ctx);
                bool langChanged = item.Language() != lang;
                if (langChanged) item.Language(lang);
                if (langChanged && item.Text() == shown && !shown.empty()) item.Text(L"");
                item.Text(shown);
            });
            bar.Items().Append(item);
            items->push_back(item);
        }
        auto updating = std::make_shared<bool>(false);
        // At its own width from the leading edge, as the design draws it.
        bar.HorizontalAlignment(xaml::HorizontalAlignment::Left);
        segments.element = bar;
        segments.select = [bar, items, updating](int index) {
            if (index < 0 || index >= static_cast<int>(items->size()) || bar.SelectedItem() == (*items)[index]) return;
            UpdatingGuard guard(*updating);
            bar.SelectedItem((*items)[index]);
        };
        segments.onSelect = [bar, items, updating](std::function<void(int)> handler) {
            bar.SelectionChanged([weak = winrt::make_weak(bar), items, updating, handler](auto&&, auto&&) {
                auto bar = weak.get();
                if (!bar || *updating || !bar.SelectedItem()) return;
                for (size_t i = 0; i < items->size(); ++i)
                    if ((*items)[i] == bar.SelectedItem()) handler(static_cast<int>(i));
            });
        };
    }
#else
    {
        controls::StackPanel row;
        row.Orientation(controls::Orientation::Horizontal);
        row.Spacing(2);
        using Buttons = std::vector<controls::Primitives::ToggleButton>;
        auto buttons = std::make_shared<Buttons>();
        auto handler = std::make_shared<std::function<void(int)>>();
        auto updating = std::make_shared<bool>(false);
        for (size_t i = 0; i < labels.size(); ++i) {
            controls::Primitives::ToggleButton button;
            auto label = labels[i];
            Reactive::Run([button, label, ctx] { button.Content(winrt::box_value(label(ctx))); });
            int index = static_cast<int>(i);
            button.Click([weak = std::weak_ptr<Buttons>(buttons), handler, updating, index](auto&&, auto&&) {
                auto buttons = weak.lock();
                if (!buttons || *updating) return;
                for (size_t j = 0; j < buttons->size(); ++j) (*buttons)[j].IsChecked(static_cast<int>(j) == index);
                if (*handler) (*handler)(index);
            });
            row.Children().Append(button);
            buttons->push_back(button);
        }
        segments.element = row;
        segments.select = [buttons, updating](int index) {
            UpdatingGuard guard(*updating);
            for (size_t j = 0; j < buttons->size(); ++j) (*buttons)[j].IsChecked(static_cast<int>(j) == index);
        };
        segments.onSelect = [handler](std::function<void(int)> next) { *handler = std::move(next); };
    }
#endif
    return segments;
}

/// A `FlowPanel` (defined with `Flow`) whose items are `gap` apart.
inline controls::Panel MakeFlowPanel(double gap);

struct PickerProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    /// Runs after the draft changed.
    Act then;
    /// `selected:`: engine state the picker shows; a choice runs `change`
    /// with the chosen value.
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    std::vector<PickOption> options;
    Str prompt;
    char const* style = nullptr;
    bool labelHidden = false;
    std::optional<ControlShape> shape;
};

/// Case-insensitive UTF-16 substring search for combobox filtering.
inline bool ContainsCaseInsensitive(winrt::hstring const& haystack, winrt::hstring const& needle) {
    if (needle.empty()) return true;
    std::wstring h(haystack.c_str()), n(needle.c_str());
    for (auto& ch : h) ch = static_cast<wchar_t>(towlower(ch));
    for (auto& ch : n) ch = static_cast<wchar_t>(towlower(ch));
    return h.find(n) != std::wstring::npos;
}

inline void Picker(Parent const& p, Ctx const& ctx, PickerProps props) {
    auto model = ModelOf(ctx, props.field, props.then, props.current, props.change);
    if (!model.read || props.options.empty()) return;
    auto text = Bound(ctx, props.label);
    auto prompt = Bound(ctx, props.prompt);
    auto options = std::make_shared<std::vector<PickOption>>(std::move(props.options));
    auto indexOf = [options](Value const& value) -> std::optional<int> {
        if (value.kind != Value::Kind::Enum) return std::nullopt;
        for (size_t i = 0; i < options->size(); ++i)
            if ((*options)[i].value == value.variant) return static_cast<int>(i);
        return std::nullopt;
    };
    auto choose = [model, options](int index) {
        auto value = Value::Enum((*options)[index].value);
        if (!(model.peek() == value)) model.write(value);
    };
    std::string_view style = props.style ? props.style : "";
    xaml::FrameworkElement control{nullptr};
    if (style == "combobox") {
        controls::AutoSuggestBox box;
        box.MinWidth(180);
        box.QueryIcon(controls::SymbolIcon(controls::Symbol::Find));
        if (prompt) Reactive::Run([box, prompt] { box.PlaceholderText(prompt()); });
        else if (text) Reactive::Run([box, text] { box.PlaceholderText(text()); });
        auto updating = std::make_shared<bool>(false);
        auto filter = [weakBox = winrt::make_weak(box), options, ctx](winrt::hstring const& query) {
            auto box = weakBox.get();
            if (!box) return;
            auto items = winrt::single_threaded_vector<winrt::Windows::Foundation::IInspectable>();
            for (auto const& opt : *options) {
                auto lbl = opt.label(ctx);
                if (ContainsCaseInsensitive(lbl, query)) items.Append(winrt::box_value(lbl));
            }
            box.ItemsSource(items);
        };
        Reactive::Run([box, options, model, indexOf, ctx, updating, filter] {
            auto idx = indexOf(model.read());
            winrt::hstring chosen = idx ? (*options)[*idx].label(ctx) : winrt::hstring();
            UpdatingGuard guard(*updating);
            box.Text(chosen);
            filter(winrt::hstring());
        });
        box.GotFocus([filter](auto&&, auto&&) { filter(winrt::hstring()); });
        box.TextChanged([updating, filter](controls::AutoSuggestBox const& sender, controls::AutoSuggestBoxTextChangedEventArgs const& args) {
            if (*updating) return;
            if (args.Reason() == controls::AutoSuggestionBoxTextChangeReason::UserInput) {
                filter(sender.Text());
                sender.IsSuggestionListOpen(true);
            }
        });
        auto pickByLabel = [options, ctx, choose](winrt::hstring const& lbl) {
            for (size_t i = 0; i < options->size(); ++i) {
                if ((*options)[i].label(ctx) == lbl) {
                    choose(static_cast<int>(i));
                    return;
                }
            }
        };
        box.SuggestionChosen([pickByLabel](auto&&, controls::AutoSuggestBoxSuggestionChosenEventArgs const& args) {
            if (auto chosen = args.SelectedItem().try_as<winrt::hstring>()) pickByLabel(*chosen);
        });
        box.QuerySubmitted([pickByLabel](auto&&, controls::AutoSuggestBoxQuerySubmittedEventArgs const& args) {
            if (auto chosen = args.ChosenSuggestion().try_as<winrt::hstring>()) pickByLabel(*chosen);
            else if (!args.QueryText().empty()) pickByLabel(args.QueryText());
        });
        control = box;
    } else if (style == "chips") {
        // A toggle button per option, the chosen one checked. In a flow the
        // buttons are items of the flow; elsewhere they wrap in a flow of
        // their own.
        using Buttons = std::vector<controls::Primitives::ToggleButton>;
        auto buttons = std::make_shared<Buttons>();
        auto check = [](Buttons const& buttons, std::optional<int> chosen) {
            for (size_t j = 0; j < buttons.size(); ++j) buttons[j].IsChecked(chosen && *chosen == static_cast<int>(j));
        };
        // `shape: capsule`: capsules on a subtle fill, the chosen one inverted
        // (high-contrast text color over page surface), with no border.
        bool capsules = props.shape.has_value();
        for (size_t i = 0; i < options->size(); ++i) {
            controls::Primitives::ToggleButton button;
            if (capsules) {
                winrt::Windows::UI::Color const none{0, 0, 0, 0};
                winrt::Windows::UI::Color const restDark = kWinUI ? winrt::Windows::UI::Color{0x0F, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0x1E, 0xFF, 0xFF, 0xFF};
                winrt::Windows::UI::Color const restLight = kWinUI ? winrt::Windows::UI::Color{0x09, 0x00, 0x00, 0x00} : winrt::Windows::UI::Color{0x14, 0x00, 0x00, 0x00};
                winrt::Windows::UI::Color const overDark = kWinUI ? winrt::Windows::UI::Color{0x0A, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0x33, 0xFF, 0xFF, 0xFF};
                winrt::Windows::UI::Color const overLight = kWinUI ? winrt::Windows::UI::Color{0x06, 0x00, 0x00, 0x00} : winrt::Windows::UI::Color{0x28, 0x00, 0x00, 0x00};
                winrt::Windows::UI::Color const onDark{0xFF, 0xFF, 0xFF, 0xFF};
                winrt::Windows::UI::Color const onLight = kWinUI ? winrt::Windows::UI::Color{0xE4, 0x00, 0x00, 0x00} : winrt::Windows::UI::Color{0xFF, 0x00, 0x00, 0x00};
                winrt::Windows::UI::Color const onOverDark = kWinUI ? winrt::Windows::UI::Color{0xC5, 0xFF, 0xFF, 0xFF} : winrt::Windows::UI::Color{0xB8, 0xFF, 0xFF, 0xFF};
                winrt::Windows::UI::Color const onOverLight = kWinUI ? winrt::Windows::UI::Color{0x9E, 0x00, 0x00, 0x00} : winrt::Windows::UI::Color{0x99, 0x00, 0x00, 0x00};
                winrt::Windows::UI::Color const onTextDark = kWinUI ? winrt::Windows::UI::Color{0xFF, 0x20, 0x20, 0x20} : winrt::Windows::UI::Color{0xFF, 0x1F, 0x1F, 0x1F};
                winrt::Windows::UI::Color const onTextLight = kWinUI ? winrt::Windows::UI::Color{0xFF, 0xF3, 0xF3, 0xF3} : winrt::Windows::UI::Color{0xFF, 0xFF, 0xFF, 0xFF};
                auto restKey = RoleKey("fill.subtle");
                auto overKey = kWinUI ? L"SubtleFillColorTertiaryBrush" : L"SystemControlBackgroundListMediumBrush";
                auto onKey = kWinUI ? L"TextFillColorPrimaryBrush" : L"SystemControlForegroundBaseHighBrush";
                auto onOverKey = kWinUI ? L"TextFillColorSecondaryBrush" : L"SystemControlForegroundBaseMediumHighBrush";
                auto onTextKey = kWinUI ? L"SolidBackgroundFillColorBaseBrush" : L"SystemControlPageBackgroundChromeLowBrush";
                Styles::ApplyIsolatedThemeBrushes(button, {
                    {L"ToggleButtonBackground", "fill.subtle", restKey, restDark, restLight},
                    {L"ToggleButtonBackgroundPointerOver", "fill.strong", overKey, overDark, overLight},
                    {L"ToggleButtonBackgroundPressed", "fill.strong", overKey, overDark, overLight},
                    {L"ToggleButtonBackgroundChecked", "text.primary", onKey, onDark, onLight},
                    {L"ToggleButtonBackgroundCheckedPointerOver", "text.secondary", onOverKey, onOverDark, onOverLight},
                    {L"ToggleButtonBackgroundCheckedPressed", "text.secondary", onOverKey, onOverDark, onOverLight},
                    {L"ToggleButtonForegroundChecked", "surface.canvas", onTextKey, onTextDark, onTextLight},
                    {L"ToggleButtonForegroundCheckedPointerOver", "surface.canvas", onTextKey, onTextDark, onTextLight},
                    {L"ToggleButtonForegroundCheckedPressed", "surface.canvas", onTextKey, onTextDark, onTextLight},
                    {L"ToggleButtonBorderBrush", "transparent", nullptr, none, none},
                    {L"ToggleButtonBorderBrushPointerOver", "transparent", nullptr, none, none},
                    {L"ToggleButtonBorderBrushPressed", "transparent", nullptr, none, none},
                    {L"ToggleButtonBorderBrushChecked", "transparent", nullptr, none, none},
                    {L"ToggleButtonBorderBrushCheckedPointerOver", "transparent", nullptr, none, none},
                    {L"ToggleButtonBorderBrushCheckedPressed", "transparent", nullptr, none, none},
                });
                button.CornerRadius(xaml::CornerRadius{14, 14, 14, 14});
                button.Padding(xaml::Thickness{10, 4, 10, 5});
                button.MinWidth(0);
                button.MinHeight(0);
                button.FontSize(13);
            }
            auto label = (*options)[i].label;
            Reactive::Run([button, label, ctx] { button.Content(winrt::box_value(label(ctx))); });
            int index = static_cast<int>(i);
            // A click toggles the button itself: the picker's value says
            // which is checked, also when the chosen chip is clicked again.
            button.Click([choose, check, model, indexOf, index, weak = std::weak_ptr<Buttons>(buttons)](auto&&, auto&&) {
                choose(index);
                if (auto buttons = weak.lock()) check(*buttons, indexOf(model.peek()));
            });
            buttons->push_back(button);
        }
        Reactive::Run([buttons, check, model, indexOf] { check(*buttons, indexOf(model.read())); });
        if (p.flow && props.labelHidden && !ctx.toolbar) {
            for (auto const& button : *buttons) p.Add(button);
        } else {
            auto panel = MakeFlowPanel(8);
            for (auto const& button : *buttons) panel.Children().Append(button);
            control = panel;
        }
    } else if (style == "segmented" || style == "radio" || style == "inline") {
        std::vector<Str> labels;
        for (auto const& option : *options) labels.push_back(option.label);
        // `shape: capsule`: on a capsule track.
        auto segments = props.shape && style == "segmented" ? MakeCapsuleSegments(ctx, labels, props.shape) : MakeSegments(ctx, labels);
        Reactive::Run([segments, model, indexOf] {
            if (auto index = indexOf(model.read())) segments.select(*index);
        });
        segments.onSelect(choose);
        control = segments.element;
    } else if (props.shape) {
        // A capsule: the chosen option on a drop-down button of its own
        // height, opening a menu of the options.
        controls::DropDownButton button;
        button.HorizontalAlignment(xaml::HorizontalAlignment::Left);
        controls::TextBlock chosen;
        button.Content(chosen);
        controls::MenuFlyout flyout;
        for (size_t i = 0; i < options->size(); ++i) {
            controls::ToggleMenuFlyoutItem item;
            auto label = (*options)[i].label;
            Reactive::Run([item, label, ctx] { item.Text(label(ctx)); });
            int index = static_cast<int>(i);
            item.Click([choose, index](auto&&, auto&&) { choose(index); });
            flyout.Items().Append(item);
        }
        ThemeMenu(flyout, ctx.appearance, true, ctx.win);
        button.Flyout(flyout);
        Reactive::Run([chosen, flyout, options, model, indexOf, ctx] {
            auto index = indexOf(model.read());
            chosen.Text(index ? (*options)[*index].label(ctx) : winrt::hstring());
            for (uint32_t i = 0; i < flyout.Items().Size(); ++i)
                if (auto item = flyout.Items().GetAt(i).try_as<controls::ToggleMenuFlyoutItem>()) item.IsChecked(index && *index == static_cast<int>(i));
        });
        ShapeControl(ctx, button, props.shape);
        control = button;
    } else {
        controls::ComboBox combo;
        combo.MinWidth(p.IsHorizontal() ? 96 : 160);
        FitNarrowCombo(combo);
        auto updating = std::make_shared<bool>(false);
        Reactive::Run([combo, options, ctx, model, indexOf, updating] {
            std::vector<winrt::hstring> labels;
            for (auto const& option : *options) labels.push_back(option.label(ctx));
            UpdatingGuard guard(*updating);
            auto selected = combo.SelectedIndex();
            combo.Items().Clear();
            for (auto const& label : labels) combo.Items().Append(winrt::box_value(label));
            combo.SelectedIndex(indexOf(model.peek()).value_or(selected));
        });
        Reactive::Run([combo, model, indexOf, updating] {
            if (auto index = indexOf(model.read()); index && combo.SelectedIndex() != *index) {
                UpdatingGuard guard(*updating);
                combo.SelectedIndex(*index);
            }
        });
        combo.SelectionChanged([weak = winrt::make_weak(combo), choose, updating](auto&&, auto&&) {
            if (auto combo = weak.get(); combo && !*updating && combo.SelectedIndex() >= 0) choose(combo.SelectedIndex());
        });
        control = combo;
    }
    // Chips that are items of a flow have no control of their own.
    if (control) {
        BindName(control, text);
        if (ctx.toolbar || props.labelHidden) p.isList && !ctx.toolbar ? p.Add(Card(control)) : p.Add(control);
        else if (p.isList) p.Add(LabeledCard(text, control));
        else p.Add(Stacked(text, control));
    }
    Controls::Register(ctx, props.id, "picker", text, nullptr,
        Actions{.select = [options, choose](std::string const& name) {
                    for (size_t i = 0; i < options->size(); ++i)
                        if ((*options)[i].name == name) { choose(static_cast<int>(i)); return true; }
                    return false;
                },
            .value = [model, options, indexOf]() -> std::optional<std::string> {
                if (auto index = indexOf(model.peek())) return std::string((*options)[*index].name);
                return std::nullopt;
            }});
}

struct DynamicPickerProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    Act then;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    Get items;
    int keyField = 0;
    int labelField = 0;
    bool keyIsInt = false;
    char const* labelEnum = nullptr;
    Str prompt;
    char const* style = nullptr;
    bool labelHidden = false;
    std::optional<ControlShape> shape;
};

struct DynPickItem {
    Value key;
    std::string keyText;
    winrt::hstring label;
};

inline void DynamicPicker(Parent const& p, Ctx const& ctx, DynamicPickerProps props) {
    auto model = ModelOf(ctx, props.field, props.then, props.current, props.change);
    if (!model.read || !props.items) return;
    auto text = Bound(ctx, props.label);
    auto prompt = Bound(ctx, props.prompt);
    int keyField = props.keyField;
    int labelField = props.labelField;
    bool keyIsInt = props.keyIsInt;
    std::string labelEnum = props.labelEnum ? props.labelEnum : "";
    auto itemsGetter = props.items;
    auto readItems = [ctx, itemsGetter, keyField, labelField, labelEnum]() -> std::vector<DynPickItem> {
        std::vector<DynPickItem> out;
        auto const& list = R::AsList(itemsGetter(ctx));
        out.reserve(list.size());
        for (auto const& row : list) {
            Value k = R::At(row, {keyField});
            Value lv = R::At(row, {labelField});
            winrt::hstring lbl = !labelEnum.empty() && lv.kind == Value::Kind::Enum
                ? bern::Text::Label(labelEnum.c_str(), lv.variant)
                : R::Plain(lv);
            out.push_back(DynPickItem{k, R::KeyText(k), lbl});
        }
        return out;
    };
    auto snapshot = std::make_shared<std::vector<DynPickItem>>();
    auto indexOf = [](std::vector<DynPickItem> const& items, Value const& value) -> std::optional<int> {
        for (size_t i = 0; i < items.size(); ++i)
            if (items[i].key == value) return static_cast<int>(i);
        return std::nullopt;
    };
    auto chooseValue = [model](Value const& value) {
        if (!(model.peek() == value)) model.write(value);
    };
    std::string_view style = props.style ? props.style : "";
    xaml::FrameworkElement control{nullptr};
    if (style == "combobox") {
        controls::AutoSuggestBox box;
        box.MinWidth(180);
        box.QueryIcon(controls::SymbolIcon(controls::Symbol::Find));
        if (prompt) Reactive::Run([box, prompt] { box.PlaceholderText(prompt()); });
        else if (text) Reactive::Run([box, text] { box.PlaceholderText(text()); });
        auto updating = std::make_shared<bool>(false);
        auto shownKeys = std::make_shared<std::vector<Value>>();
        auto filter = [box, snapshot, shownKeys](winrt::hstring const& query) {
            auto items = winrt::single_threaded_vector<winrt::Windows::Foundation::IInspectable>();
            shownKeys->clear();
            for (auto const& opt : *snapshot) {
                if (ContainsCaseInsensitive(opt.label, query)) {
                    items.Append(winrt::box_value(opt.label));
                    shownKeys->push_back(opt.key);
                }
            }
            box.ItemsSource(items);
        };
        Reactive::Run([box, readItems, snapshot, model, indexOf, updating, filter] {
            *snapshot = readItems();
            auto cur = model.read();
            auto idx = indexOf(*snapshot, cur);
            winrt::hstring chosen = idx ? (*snapshot)[*idx].label : winrt::hstring();
            UpdatingGuard guard(*updating);
            box.Text(chosen);
            filter(winrt::hstring());
        });
        box.GotFocus([filter](auto&&, auto&&) { filter(winrt::hstring()); });
        box.TextChanged([updating, filter](controls::AutoSuggestBox const& sender, controls::AutoSuggestBoxTextChangedEventArgs const& args) {
            if (*updating) return;
            if (args.Reason() == controls::AutoSuggestionBoxTextChangeReason::UserInput) {
                filter(sender.Text());
                sender.IsSuggestionListOpen(true);
            }
        });
        auto pickByLabel = [snapshot, chooseValue](winrt::hstring const& lbl) {
            for (auto const& opt : *snapshot) {
                if (opt.label == lbl) {
                    chooseValue(opt.key);
                    return;
                }
            }
        };
        box.SuggestionChosen([pickByLabel](auto&&, controls::AutoSuggestBoxSuggestionChosenEventArgs const& args) {
            if (auto chosen = args.SelectedItem().try_as<winrt::hstring>()) pickByLabel(*chosen);
        });
        box.QuerySubmitted([pickByLabel](auto&&, controls::AutoSuggestBoxQuerySubmittedEventArgs const& args) {
            if (auto chosen = args.ChosenSuggestion().try_as<winrt::hstring>()) pickByLabel(*chosen);
            else if (!args.QueryText().empty()) pickByLabel(args.QueryText());
        });
        control = box;
    } else if (style == "chips" || style == "segmented" || style == "radio" || style == "inline") {
        auto panel = MakeFlowPanel(8);
        Reactive::Run([panel, readItems, snapshot, model, chooseValue] {
            *snapshot = readItems();
            auto cur = model.read();
            panel.Children().Clear();
            for (auto const& opt : *snapshot) {
                controls::Primitives::ToggleButton btn;
                btn.Content(winrt::box_value(opt.label));
                btn.IsChecked(opt.key == cur);
                Value k = opt.key;
                btn.Click([chooseValue, k](auto&&, auto&&) { chooseValue(k); });
                panel.Children().Append(btn);
            }
        });
        control = panel;
    } else if (props.shape) {
        controls::DropDownButton button;
        button.HorizontalAlignment(xaml::HorizontalAlignment::Left);
        controls::TextBlock chosen;
        button.Content(chosen);
        controls::MenuFlyout flyout;
        ThemeMenu(flyout, ctx.appearance, true, ctx.win);
        button.Flyout(flyout);
        Reactive::Run([chosen, flyout, readItems, snapshot, model, indexOf, chooseValue, prompt, text] {
            *snapshot = readItems();
            auto cur = model.read();
            auto idx = indexOf(*snapshot, cur);
            if (idx) chosen.Text((*snapshot)[*idx].label);
            else if (prompt) chosen.Text(prompt());
            else if (text) chosen.Text(text());
            else chosen.Text(L"");
            flyout.Items().Clear();
            for (auto const& opt : *snapshot) {
                controls::ToggleMenuFlyoutItem item;
                item.Text(opt.label);
                item.IsChecked(opt.key == cur);
                Value k = opt.key;
                item.Click([chooseValue, k](auto&&, auto&&) { chooseValue(k); });
                flyout.Items().Append(item);
            }
        });
        ShapeControl(ctx, button, props.shape);
        control = button;
    } else {
        controls::ComboBox combo;
        combo.MinWidth(p.IsHorizontal() ? 96 : 160);
        FitNarrowCombo(combo);
        if (prompt) Reactive::Run([combo, prompt] { combo.PlaceholderText(prompt()); });
        auto updating = std::make_shared<bool>(false);
        Reactive::Run([combo, readItems, snapshot, model, indexOf, updating] {
            *snapshot = readItems();
            auto cur = model.read();
            UpdatingGuard guard(*updating);
            combo.Items().Clear();
            for (auto const& opt : *snapshot) combo.Items().Append(winrt::box_value(opt.label));
            auto idx = indexOf(*snapshot, cur);
            combo.SelectedIndex(idx.value_or(-1));
        });
        combo.SelectionChanged([weak = winrt::make_weak(combo), snapshot, chooseValue, updating](auto&&, auto&&) {
            if (auto combo = weak.get(); combo && !*updating) {
                int idx = combo.SelectedIndex();
                if (idx >= 0 && static_cast<size_t>(idx) < snapshot->size()) chooseValue((*snapshot)[idx].key);
            }
        });
        control = combo;
    }
    if (control) {
        BindName(control, text);
        if (ctx.toolbar || props.labelHidden) p.isList && !ctx.toolbar ? p.Add(Card(control)) : p.Add(control);
        else if (p.isList) p.Add(LabeledCard(text, control));
        else p.Add(Stacked(text, control));
    }
    Controls::Register(ctx, props.id, "picker", text, nullptr,
        Actions{.select = [readItems, chooseValue, keyIsInt](std::string const& name) {
                    auto cur = Reactive::Untrack([&] { return readItems(); });
                    for (auto const& opt : cur) {
                        if (opt.keyText == name) {
                            chooseValue(opt.key);
                            return true;
                        }
                    }
                    (void)keyIsInt;
                    return false;
                },
            .value = [model]() -> std::optional<std::string> {
                return R::KeyText(model.peek());
            }});
}

inline winrt::hstring ShortcutText(char const* keys);

struct TooltipProps {
    Str content;
    /// `keys`: a literal shortcut shown after the text, one key cap per key.
    char const* keys = nullptr;
    /// `boundKeys`: a state-bound shortcut text followed reactively.
    Str boundKeys;
    /// `placement`: `above` or `below` the child; else where Windows puts it.
    char const* placement = nullptr;
    /// `detail`: secondary description revealed after `detailDelay` ms.
    Str detail;
    /// `detailDelay`: delay in milliseconds before expanding `detail`.
    double detailDelay = 500.0;
};

/// Each key of the shortcut `keys` in a cap of its own, as keyboards
/// print them; `filled` caps stand on a fill of their own (in a settings
/// row), others are outlined only (in a tip).
inline controls::StackPanel KeyCaps(char const* keys, bool filled = false) {
    controls::StackPanel caps;
    caps.Orientation(controls::Orientation::Horizontal);
    caps.Spacing(filled ? 4 : 3);
    caps.VerticalAlignment(xaml::VerticalAlignment::Center);
    std::wstring all(ShortcutText(keys));
    std::wstring key;
    auto capBg = kWinUI ? L"ControlFillColorDefaultBrush" : L"SystemControlBackgroundAltHighBrush";
    auto cap = [&caps, filled, capBg](std::wstring const& name) {
        if (name.empty()) return;
        controls::Border border;
        border.CornerRadius({4, 4, 4, 4});
        border.BorderThickness({1, 1, 1, 1});
        border.Padding(filled ? xaml::Thickness{7, 2, 7, 3} : xaml::Thickness{5, 0, 5, 1});
        border.MinWidth(filled ? 28 : 20);
        if (filled) {
            if (auto style = Styles::Themed(L"Border", {{L"BorderBrush", RoleKey("control.border")}, {L"Background", capBg}})) border.Style(style);
        } else if (auto style = Styles::Themed(L"Border", {{L"BorderBrush", RoleKey("control.border")}})) {
            border.Style(style);
        }
        controls::TextBlock glyph;
        glyph.Text(winrt::hstring(name));
        glyph.FontSize(12);
        glyph.HorizontalAlignment(xaml::HorizontalAlignment::Center);
        border.Child(glyph);
        caps.Children().Append(border);
    };
    for (wchar_t c : all) {
        if (c == L'+' && !key.empty()) {
            cap(key);
            key.clear();
        } else {
            key += c;
        }
    }
    cap(key);
    return caps;
}

/// The tip's text, then each key of `keys` in a cap of its own.
inline xaml::UIElement TooltipContent(winrt::hstring const& text, char const* keys) {
    controls::StackPanel row;
    row.Orientation(controls::Orientation::Horizontal);
    row.Spacing(8);
    controls::TextBlock words;
    words.Text(text);
    words.VerticalAlignment(xaml::VerticalAlignment::Center);
    row.Children().Append(words);
    row.Children().Append(KeyCaps(keys));
    return row;
}

/// `Tooltip`: attaches a native tip to its single child without extra
/// wrapper panels: its text, the key caps of `keys` after it, `placement`
/// above or below the child, and optional progressive `detail`.
inline void Tooltip(Parent const& p, Ctx const& ctx, TooltipProps props, Build const& children) {
    if (!p.region) return children(p, ctx);
    auto text = Bound(ctx, props.content);
    auto detail = Bound(ctx, props.detail);
    auto before = p.region->items.size();
    children(p, text ? ctx.WithTooltip() : ctx);
    if (!text) return;
    std::string_view placement = props.placement ? props.placement : "";
    std::string literalKeys = props.keys ? props.keys : "";
    auto boundKeys = props.boundKeys;
    bool hasKeys = !literalKeys.empty() || static_cast<bool>(boundKeys);
    double detailDelay = props.detailDelay;
    for (auto i = before; i < p.region->items.size(); ++i) {
        if (auto const& element = p.region->items[i].element) {
            if (placement == "above") controls::ToolTipService::SetPlacement(element, controls::Primitives::PlacementMode::Top);
            else if (placement == "below") controls::ToolTipService::SetPlacement(element, controls::Primitives::PlacementMode::Bottom);
            if (!detail) {
                if (!hasKeys) {
                    Reactive::Run([element, text] {
                        SetToolTip(element, winrt::box_value(text()));
                    });
                    Reactive::OnCleanup([element] {
                        UnregisterToolTip(element);
                    });
                } else {
                    controls::ToolTip tip;
                    SetToolTip(element, tip);
                    Reactive::OnCleanup([element, tip] {
                        tip.IsOpen(false);
                        UnregisterToolTip(element);
                    });
                    Reactive::Run([tip, text, literalKeys, boundKeys, ctx] {
                        auto label = text();
                        std::string keys = boundKeys ? Utf8(boundKeys(ctx)) : literalKeys;
                        if (keys.empty() || ShortcutText(keys.c_str()).empty()) {
                            tip.Content(winrt::box_value(label));
                        } else {
                            tip.Content(TooltipContent(label, keys.c_str()));
                        }
                        xaml::Automation::AutomationProperties::SetName(tip, label);
                    });
                }
            } else {
                controls::ToolTip tip;
                tip.PlacementTarget(element);
                if (placement == "below") tip.Placement(controls::Primitives::PlacementMode::Bottom);
                else tip.Placement(controls::Primitives::PlacementMode::Top);

                controls::StackPanel body;
                body.Orientation(controls::Orientation::Vertical);
                body.Spacing(4);

                controls::StackPanel header;
                header.Orientation(controls::Orientation::Horizontal);
                header.Spacing(8);

                controls::TextBlock titleBlock;
                titleBlock.VerticalAlignment(xaml::VerticalAlignment::Center);
                header.Children().Append(titleBlock);

                controls::StackPanel keysHost;
                keysHost.Orientation(controls::Orientation::Horizontal);
                keysHost.VerticalAlignment(xaml::VerticalAlignment::Center);
                keysHost.Visibility(xaml::Visibility::Collapsed);
                header.Children().Append(keysHost);
                body.Children().Append(header);

                controls::TextBlock detailBlock;
                detailBlock.FontSize(11);
                if (auto style = Styles::Themed(L"TextBlock", {{L"Foreground", RoleKey("text.secondary")}})) {
                    detailBlock.Style(style);
                }
                detailBlock.TextWrapping(xaml::TextWrapping::Wrap);
                detailBlock.MaxLines(0);
                detailBlock.MaxWidth(280);
                detailBlock.Visibility(xaml::Visibility::Collapsed);
                body.Children().Append(detailBlock);

                tip.Content(body);
                SetToolTip(element, tip);

                auto relayoutTip = [tip, body, detailBlock] {
                    detailBlock.InvalidateMeasure();
                    body.InvalidateMeasure();
                    tip.InvalidateMeasure();
                    if (tip.IsOpen()) {
                        tip.UpdateLayout();
                    }
                };

                auto hasDetailText = std::make_shared<bool>(false);
                auto expanded = std::make_shared<bool>(false);
                Reactive::Run([tip, titleBlock, keysHost, detailBlock, text, detail, literalKeys, boundKeys, ctx, hasDetailText, expanded, relayoutTip] {
                    auto label = text();
                    auto detailText = detail();
                    titleBlock.Text(label);
                    keysHost.Children().Clear();
                    std::string keys = boundKeys ? Utf8(boundKeys(ctx)) : literalKeys;
                    if (!keys.empty() && !ShortcutText(keys.c_str()).empty()) {
                        keysHost.Children().Append(KeyCaps(keys.c_str()));
                        keysHost.Visibility(xaml::Visibility::Visible);
                    } else {
                        keysHost.Visibility(xaml::Visibility::Collapsed);
                    }
                    detailBlock.Text(detailText);
                    *hasDetailText = !detailText.empty();
                    detailBlock.Visibility((*expanded && *hasDetailText) ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
                    relayoutTip();
                    auto accessible = detailText.empty() ? label : winrt::hstring(std::wstring(label) + L"\n" + std::wstring(detailText));
                    xaml::Automation::AutomationProperties::SetName(tip, accessible);
                });

                auto live = std::make_shared<bool>(true);
                auto inside = std::make_shared<bool>(false);
                auto timer = std::make_shared<dispatching::DispatcherQueueTimer>(nullptr);
                auto token = std::make_shared<winrt::event_token>();
                auto stopAndHide = [tip, detailBlock, timer, token, inside, expanded] {
                    *inside = false;
                    *expanded = false;
                    if (*timer) {
                        timer->Stop();
                        if (token->value) {
                            timer->Tick(*token);
                            *token = {};
                        }
                        *timer = nullptr;
                    }
                    detailBlock.Visibility(xaml::Visibility::Collapsed);
                    if (tip.IsOpen()) tip.IsOpen(false);
                };
                Reactive::OnCleanup([live, stopAndHide, element, tip] {
                    *live = false;
                    stopAndHide();
                    tip.PlacementTarget(nullptr);
                    UnregisterToolTip(element);
                });

                using PointerHandler = xaml::Input::PointerEventHandler;
                element.AddHandler(xaml::UIElement::PointerEnteredEvent(), winrt::box_value(PointerHandler([live, tip, detailBlock, detailDelay, hasDetailText, inside, expanded, timer, token, stopAndHide, relayoutTip](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const&) {
                    if (!TooltipsEnabled()) return;
                    if (!*live || *inside) return;
                    stopAndHide();
                    *inside = true;
                    if (detailDelay <= 0.0 && *hasDetailText) {
                        *expanded = true;
                        detailBlock.Visibility(xaml::Visibility::Visible);
                    } else {
                        *expanded = false;
                        detailBlock.Visibility(xaml::Visibility::Collapsed);
                    }
                    tip.IsOpen(true);
                    relayoutTip();
                    if (detailDelay <= 0.0 || !*hasDetailText) return;
                    dispatching::DispatcherQueue queue{ nullptr };
#if BERN_WINUI
                    if (auto el = sender.try_as<xaml::UIElement>()) queue = el.DispatcherQueue();
#endif
                    if (!queue) queue = dispatching::DispatcherQueue::GetForCurrentThread();
                    if (!queue) return;
                    auto t = queue.CreateTimer();
                    t.IsRepeating(false);
                    auto ms = static_cast<int64_t>((std::max)(1.0, std::round(detailDelay)));
                    t.Interval(std::chrono::milliseconds(ms));
                    *timer = t;
                    *token = t.Tick([live, tip, inside, expanded, hasDetailText, detailBlock, timer, token, relayoutTip](auto&&, auto&&) {
                        if (*timer) {
                            timer->Stop();
                            if (token->value) {
                                timer->Tick(*token);
                                *token = {};
                            }
                            *timer = nullptr;
                        }
                        if (!TooltipsEnabled()) {
                            tip.IsOpen(false);
                            return;
                        }
                        if (*live && *inside && *hasDetailText) {
                            *expanded = true;
                            detailBlock.Visibility(xaml::Visibility::Visible);
                            relayoutTip();
                        }
                    });
                    t.Start();
                })), true);
                element.AddHandler(xaml::UIElement::PointerExitedEvent(), winrt::box_value(PointerHandler([stopAndHide](auto&&, auto&&) { stopAndHide(); })), true);
                element.AddHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(PointerHandler([stopAndHide](auto&&, auto&&) { stopAndHide(); })), true);
                element.AddHandler(xaml::UIElement::PointerCanceledEvent(), winrt::box_value(PointerHandler([stopAndHide](auto&&, auto&&) { stopAndHide(); })), true);
                if (auto fe = element.try_as<xaml::FrameworkElement>()) {
                    fe.Unloaded([stopAndHide](auto&&, auto&&) { stopAndHide(); });
                }
            }
        }
    }
}

struct BannerProps {
    char const* id = nullptr;
    char const* severity = nullptr;
    Str title;
    Str content;
    char const* icon = nullptr;
    Str dismissLabel;
    Act dismiss;
};

inline void Banner(Parent const& p, Ctx const& ctx, BannerProps props, Build const& actions) {
    std::string sev = props.severity ? props.severity : "info";
    auto title = Bound(ctx, props.title);
    auto content = Bound(ctx, props.content);
    auto dismissLabel = Bound(ctx, props.dismissLabel);
    auto dismiss = Run(ctx, props.dismiss);
    char const* defaultIcon = sev == "success" ? "checkmark.circle"
        : sev == "warning" ? "exclamationmark.triangle"
        : sev == "error" ? "xmark.circle.fill"
        : "info.circle";
    char const* iconName = props.icon ? props.icon : defaultIcon;
#if BERN_WINUI
    controls::InfoBar bar;
    bar.IsOpen(true);
    bar.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    if (sev == "success") bar.Severity(controls::InfoBarSeverity::Success);
    else if (sev == "warning") bar.Severity(controls::InfoBarSeverity::Warning);
    else if (sev == "error") bar.Severity(controls::InfoBarSeverity::Error);
    else bar.Severity(controls::InfoBarSeverity::Informational);
    bool pathIcon = props.icon && bern::IconPath(iconName) != nullptr;
    if (props.icon && !pathIcon) {
        controls::FontIconSource iconSrc;
        iconSrc.Glyph(Icons::Glyph(iconName));
        iconSrc.FontFamily(media::FontFamily(L"Segoe Fluent Icons"));
        bar.IconSource(iconSrc);
    }
    if (pathIcon) {
        // InfoBar's PathIconSource throws E_INVALIDARG in WinUI 3; draw the
        // path icon inline beside the text inside Content instead.
        bar.IsIconVisible(false);
        controls::StackPanel outer;
        outer.Orientation(controls::Orientation::Horizontal);
        outer.Spacing(12);
        outer.Margin(xaml::Thickness{0, 12, 16, 12});
        auto glyph = Icons::Icon(iconName, 16);
        glyph.VerticalAlignment(xaml::VerticalAlignment::Top);
        glyph.Margin(xaml::Thickness{0, 2, 0, 0});
        outer.Children().Append(glyph);
        controls::StackPanel col;
        col.Spacing(4);
        if (title) {
            auto t = TextOf(title);
            t.FontWeight(WeightNamed("semibold"));
            t.TextWrapping(xaml::TextWrapping::Wrap);
            col.Children().Append(t);
        }
        if (content) {
            auto m = TextOf(content);
            m.TextWrapping(xaml::TextWrapping::Wrap);
            col.Children().Append(m);
        }
        if (actions) {
            controls::StackPanel row;
            row.Orientation(controls::Orientation::Horizontal);
            row.Spacing(8);
            row.Margin(xaml::Thickness{0, 4, 0, 0});
            actions(Parent::Of(row), ctx);
            col.Children().Append(row);
        }
        outer.Children().Append(col);
        bar.Content(outer);
    } else {
        if (title) Reactive::Run([bar, title] { bar.Title(title()); });
        if (content) Reactive::Run([bar, content] { bar.Message(content()); });
        if (actions) {
            controls::StackPanel row;
            row.Orientation(controls::Orientation::Horizontal);
            row.Spacing(8);
            row.Margin(xaml::Thickness{0, 0, 0, 12});
            actions(Parent::Of(row), ctx);
            bar.Content(row);
        }
    }
    bar.IsClosable(static_cast<bool>(dismiss));
    if (dismiss) {
        bar.Closing([dismiss](controls::InfoBar const&, controls::InfoBarClosingEventArgs const& args) {
            args.Cancel(true);
            dismiss();
        });
    }
    SetRole(bar, L"bern-fill-width");
    p.Add(bar);
#else
    controls::Border border;
    border.CornerRadius(xaml::CornerRadius{8, 8, 8, 8});
    border.BorderThickness(xaml::Thickness{1, 1, 1, 1});
    border.Padding(xaml::Thickness{14, 10, 14, 10});
    border.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    std::string role = sev == "success" ? "status.success"
        : sev == "warning" ? "status.warning"
        : sev == "error" ? "status.error"
        : "accent";
    auto paintBorder = [border, win = ctx.win, role] {
        bool dark = IsDark(border);
        border.Background(media::SolidColorBrush(ColorOf(win, dark, Paint(role.c_str()), 0.12)));
        border.BorderBrush(media::SolidColorBrush(ColorOf(win, dark, Paint(role.c_str()), 0.30)));
    };
    paintBorder();
    border.ActualThemeChanged([paintBorder](auto&&, auto&&) { paintBorder(); });
    controls::Grid grid;
    controls::ColumnDefinition c0, c1, c2, c3;
    c0.Width(xaml::GridLength{0, xaml::GridUnitType::Auto});
    c1.Width(xaml::GridLength{1, xaml::GridUnitType::Star});
    c2.Width(xaml::GridLength{0, xaml::GridUnitType::Auto});
    c3.Width(xaml::GridLength{0, xaml::GridUnitType::Auto});
    grid.ColumnDefinitions().Append(c0);
    grid.ColumnDefinitions().Append(c1);
    grid.ColumnDefinitions().Append(c2);
    grid.ColumnDefinitions().Append(c3);
    auto glyph = Icons::Icon(iconName);
    glyph.Margin(xaml::Thickness{0, 2, 12, 0});
    glyph.VerticalAlignment(xaml::VerticalAlignment::Top);
    controls::Grid::SetColumn(glyph, 0);
    grid.Children().Append(glyph);
    controls::StackPanel textCol;
    textCol.Spacing(2);
    if (title) {
        controls::TextBlock tb;
        tb.FontWeight(WeightNamed("semibold"));
        tb.TextWrapping(xaml::TextWrapping::Wrap);
        Reactive::Run([tb, title] { tb.Text(title()); });
        textCol.Children().Append(tb);
    }
    if (content) {
        controls::TextBlock cb;
        cb.TextWrapping(xaml::TextWrapping::Wrap);
        Reactive::Run([cb, content] { cb.Text(content()); });
        textCol.Children().Append(cb);
    }
    controls::Grid::SetColumn(textCol, 1);
    grid.Children().Append(textCol);
    if (actions) {
        controls::StackPanel row;
        row.Orientation(controls::Orientation::Horizontal);
        row.Spacing(8);
        row.Margin(xaml::Thickness{12, 0, 0, 0});
        row.VerticalAlignment(xaml::VerticalAlignment::Center);
        actions(Parent::Of(row), ctx);
        controls::Grid::SetColumn(row, 2);
        grid.Children().Append(row);
    }
    if (dismiss) {
        controls::Button close;
        close.Content(Icons::Icon("xmark"));
        close.Margin(xaml::Thickness{8, 0, 0, 0});
        Styles::MakeSubtle(close);
        close.Click([dismiss](auto&&, auto&&) { dismiss(); });
        controls::Grid::SetColumn(close, 3);
        grid.Children().Append(close);
    }
    border.Child(grid);
    SetRole(border, L"bern-fill-width");
    p.Add(border);
#endif
    if (props.id && *props.id && dismiss) {
        auto label = dismissLabel ? dismissLabel : content;
        Controls::Register(ctx, props.id, "button", label, nullptr, Actions{.activate = dismiss});
    }
}

struct DisclosureProps {
    char const* id = "";
    Str label;
    char const* icon = nullptr;
    std::optional<Field> field;
    Act then;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
};

inline void Disclosure(Parent const& p, Ctx const& ctx, DisclosureProps props, Build const& children) {
    auto text = Bound(ctx, props.label);
    auto local = std::make_shared<Cell<bool>>(false);
    auto model = ModelOf(ctx, props.field, props.then, props.current, props.change);
    auto then = Run(ctx, props.then);
    auto readExpanded = [model, local]() -> bool {
        if (model.read) return R::Truthy(model.read());
        return local->Get();
    };
    auto peekExpanded = [model, local]() -> bool {
        if (model.peek) return R::Truthy(model.peek());
        return local->Peek();
    };
    auto writeExpanded = [model, local, then](bool next) {
        if (model.write) {
            if (R::Truthy(model.peek()) != next) model.write(Value::Bool(next));
        } else {
            if (local->Peek() != next) {
                local->Set(next);
                if (then) then();
            }
        }
    };
    auto body = MakeFlex(false, 8, xaml::Thickness{0, 0, 0, 0}, false);
    children(Parent::Of(body), ctx);
    auto updating = std::make_shared<bool>(false);
#if BERN_WINUI
    controls::Expander expander;
    expander.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    expander.HorizontalContentAlignment(xaml::HorizontalAlignment::Stretch);
    controls::StackPanel header;
    header.Orientation(controls::Orientation::Horizontal);
    header.Spacing(8);
    if (props.icon) header.Children().Append(Icons::Icon(props.icon));
    if (text) header.Children().Append(TextOf(text));
    expander.Header(header);
    expander.Content(body);
    Reactive::Run([expander, readExpanded, updating] {
        bool open = readExpanded();
        if (expander.IsExpanded() != open) {
            *updating = true;
            expander.IsExpanded(open);
            *updating = false;
        }
    });
    expander.Expanding([updating, writeExpanded](auto&&, auto&&) {
        if (!*updating) writeExpanded(true);
    });
    expander.Collapsed([updating, writeExpanded](auto&&, auto&&) {
        if (!*updating) writeExpanded(false);
    });
    BindName(expander, text);
    SetRole(expander, L"bern-fill-width");
    p.Add(expander);
#else
    controls::StackPanel container;
    container.Spacing(6);
    container.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    controls::Primitives::ToggleButton toggle;
    toggle.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    toggle.HorizontalContentAlignment(xaml::HorizontalAlignment::Left);
    controls::StackPanel header;
    header.Orientation(controls::Orientation::Horizontal);
    header.Spacing(8);
    controls::ContentControl chevronHost;
    chevronHost.IsTabStop(false);
    chevronHost.Content(Icons::Icon("chevron.right"));
    header.Children().Append(chevronHost);
    if (props.icon) header.Children().Append(Icons::Icon(props.icon));
    if (text) header.Children().Append(TextOf(text));
    toggle.Content(header);
    body.Margin(xaml::Thickness{16, 0, 0, 0});
    Reactive::Run([toggle, chevronHost, body, readExpanded, updating] {
        bool open = readExpanded();
        *updating = true;
        toggle.IsChecked(open);
        chevronHost.Content(Icons::Icon(open ? "chevron.down" : "chevron.right"));
        body.Visibility(open ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
        *updating = false;
    });
    toggle.Click([updating, writeExpanded, weak = winrt::make_weak(toggle)](auto&&, auto&&) {
        if (*updating) return;
        if (auto btn = weak.get()) writeExpanded(btn.IsChecked().GetBoolean());
    });
    container.Children().Append(toggle);
    container.Children().Append(body);
    BindName(toggle, text);
    SetRole(container, L"bern-fill-width");
    p.Add(container);
#endif
    Controls::Register(ctx, props.id, "disclosure", text, nullptr,
        Actions{
            .activate = [peekExpanded, writeExpanded] { writeExpanded(!peekExpanded()); },
            .setBool = [writeExpanded](bool on) { writeExpanded(on); },
            .value = [peekExpanded]() -> std::optional<std::string> { return std::string(peekExpanded() ? "true" : "false"); },
        });
}

struct NumberInputProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    Act then;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    std::optional<double> min;
    std::optional<double> max;
    std::optional<double> step;
    int precision = 0;
    Get enabled;
    bool labelHidden = false;
};

inline void NumberInput(Parent const& p, Ctx const& ctx, NumberInputProps props) {
    auto model = ModelOf(ctx, props.field, props.then, props.current, props.change);
    if (!model.read) return;
    auto text = Bound(ctx, props.label);
    auto minVal = props.min;
    auto maxVal = props.max;
    double stepVal = props.step.value_or(1.0);
    int precision = (std::clamp)(props.precision, 0, 6);
    auto enabledGetter = props.enabled;
    auto clampAndRound = [minVal, maxVal, precision](double raw) {
        double v = raw;
        if (minVal) v = (std::max)(v, *minVal);
        if (maxVal) v = (std::min)(v, *maxVal);
        double factor = std::pow(10.0, static_cast<double>(precision));
        return std::round(v * factor) / factor;
    };
    auto commitVal = [model, clampAndRound](double raw) {
        if (!std::isfinite(raw)) return;
        double next = clampAndRound(raw);
        double cur = R::AsDouble(model.peek());
        if (std::abs(cur - next) > 1e-12) model.write(Value::Float(next));
    };
    auto updating = std::make_shared<bool>(false);
    xaml::FrameworkElement control{nullptr};
#if BERN_WINUI
    controls::NumberBox box;
    box.MinWidth(140);
    box.SmallChange(stepVal);
    box.LargeChange(stepVal * 10.0);
    box.SpinButtonPlacementMode(controls::NumberBoxSpinButtonPlacementMode::Inline);
    if (minVal) box.Minimum(*minVal);
    if (maxVal) box.Maximum(*maxVal);
    {
        winrt::Windows::Globalization::NumberFormatting::DecimalFormatter fmt;
        fmt.IntegerDigits(1);
        fmt.FractionDigits(precision);
        winrt::Windows::Globalization::NumberFormatting::IncrementNumberRounder rounder;
        rounder.Increment(std::pow(10.0, -precision));
        fmt.NumberRounder(rounder);
        box.NumberFormatter(fmt);
    }
    Reactive::Run([box, model, updating] {
        double val = R::AsDouble(model.read());
        if (std::isnan(box.Value()) || std::abs(box.Value() - val) > 1e-12) {
            *updating = true;
            box.Value(val);
            *updating = false;
        }
    });
    if (enabledGetter) {
        Reactive::Run([box, ctx, enabledGetter] { box.IsEnabled(R::Truthy(enabledGetter(ctx))); });
    }
    box.ValueChanged([updating, commitVal](controls::NumberBox const&, controls::NumberBoxValueChangedEventArgs const& args) {
        if (*updating) return;
        double next = args.NewValue();
        if (std::isfinite(next)) commitVal(next);
    });
    control = box;
#else
    controls::StackPanel row;
    row.Orientation(controls::Orientation::Horizontal);
    row.Spacing(4);
    controls::TextBox edit;
    edit.MinWidth(96);
    controls::Button dec;
    dec.Content(Icons::Icon("minus"));
    controls::Button inc;
    inc.Content(Icons::Icon("plus"));
    auto formatNum = [precision](double v) {
        wchar_t buf[64];
        swprintf(buf, 64, L"%.*f", precision, v);
        return winrt::hstring(buf);
    };
    Reactive::Run([edit, model, updating, formatNum] {
        double val = R::AsDouble(model.read());
        *updating = true;
        edit.Text(formatNum(val));
        *updating = false;
    });
    if (enabledGetter) {
        Reactive::Run([edit, dec, inc, ctx, enabledGetter] {
            bool on = R::Truthy(enabledGetter(ctx));
            edit.IsEnabled(on);
            dec.IsEnabled(on);
            inc.IsEnabled(on);
        });
    }
    auto applyEdit = [weak = winrt::make_weak(edit), commitVal, model, formatNum] {
        if (auto e = weak.get()) {
            try {
                double parsed = std::stod(Utf8(e.Text()));
                commitVal(parsed);
            } catch (...) {
                e.Text(formatNum(R::AsDouble(model.peek())));
            }
        }
    };
    edit.LostFocus([applyEdit](auto&&, auto&&) { applyEdit(); });
    edit.KeyDown([applyEdit](auto&&, xaml::Input::KeyRoutedEventArgs const& args) {
        if (args.Key() == winrt::Windows::System::VirtualKey::Enter) applyEdit();
    });
    dec.Click([model, stepVal, commitVal](auto&&, auto&&) { commitVal(R::AsDouble(model.peek()) - stepVal); });
    inc.Click([model, stepVal, commitVal](auto&&, auto&&) { commitVal(R::AsDouble(model.peek()) + stepVal); });
    row.Children().Append(edit);
    row.Children().Append(dec);
    row.Children().Append(inc);
    control = row;
#endif
    BindName(control, text);
    if (ctx.toolbar || props.labelHidden) p.isList && !ctx.toolbar ? p.Add(Card(control)) : p.Add(control);
    else if (p.isList) p.Add(LabeledCard(text, control));
    else p.Add(Stacked(text, control));
    Controls::Register(ctx, props.id, "number_input", text,
        enabledGetter ? std::function<bool()>([ctx, enabledGetter] { return R::Truthy(enabledGetter(ctx)); }) : nullptr,
        Actions{
            .edit = [commitVal](std::string const& s) {
                try {
                    commitVal(std::stod(s));
                } catch (...) {}
            },
            .setNumber = [commitVal](double v) { commitVal(v); },
            .value = [model]() -> std::optional<std::string> { return R::Number(R::AsDouble(model.peek())); },
        });
}

struct StackProps {
    char const* axis = "column";
    Len gap;
    Len padding;
    Len width;
    Len maxWidth;
    Len height;
    char const* align = nullptr;
    Motion const* animate = nullptr;
    Motion const* reflow = nullptr;
    /// Padding across and along, in place of `padding` there.
    Len paddingX;
    Len paddingY;
    /// True when a `Row` carries trailing `WindowButtons`, placing its action
    /// controls in the native title-bar strip beside the caption buttons.
    bool titleBar = false;
};

/// Bind `padding`, `padding_x` and `padding_y` to `apply`, which takes
/// the horizontal and vertical padding.
inline void BindPadding(Ctx const& ctx, Len const& all, Len const& x, Len const& y, Motion const* motion, std::function<void(double, double)> apply) {
    auto now = std::make_shared<std::array<double, 2>>(std::array<double, 2>{0, 0});
    BindLen(ctx, all, motion, [now, apply, x = x.Given(), y = y.Given()](double v) {
        if (!x) (*now)[0] = (std::max)(0.0, v);
        if (!y) (*now)[1] = (std::max)(0.0, v);
        apply((*now)[0], (*now)[1]);
    });
    BindLen(ctx, x, motion, [now, apply](double v) {
        (*now)[0] = (std::max)(0.0, v);
        apply((*now)[0], (*now)[1]);
    });
    BindLen(ctx, y, motion, [now, apply](double v) {
        (*now)[1] = (std::max)(0.0, v);
        apply((*now)[0], (*now)[1]);
    });
}

inline void Stack(Parent const& p, Ctx const& ctx, StackProps props, Build const& children) {
    bool column = std::string_view(props.axis) == "column";
    auto impl = winrt::make_self<FlexPanel>();
    impl->horizontal = !column;
    impl->spacing = 8;
    impl->reflow = props.reflow;
    controls::Panel panel = impl.as<controls::Panel>();
    SetRole(panel, column ? L"bern-column" : L"bern-row");
    // Lengths follow their expressions, springing with `animate`.
    FlexPanel* flex = impl.get();
    KeepReflow(panel, [flex](Motion const* motion) { flex->reflow = motion; });
    auto keep = winrt::make_weak(panel);
    BindLen(ctx, props.gap, props.animate, [flex, keep](double v) {
        if (!keep.get()) return;
        flex->spacing = (std::max)(0.0, v);
        keep.get().InvalidateMeasure();
    });
    BindPadding(ctx, props.padding, props.paddingX, props.paddingY, props.animate, [flex, keep](double x, double y) {
        if (!keep.get()) return;
        flex->padding = xaml::Thickness{x, y, x, y};
        keep.get().InvalidateMeasure();
    });
    BindLen(ctx, props.width, props.animate, [panel](double v) { panel.Width((std::max)(0.0, v)); });
    BindLen(ctx, props.maxWidth, props.animate, [panel](double v) { panel.MaxWidth(v > 0.0 ? v : std::numeric_limits<double>::infinity()); });
    BindLen(ctx, props.height, props.animate, [panel](double v) { panel.Height((std::max)(0.0, v)); });
    std::string_view align = props.align ? props.align : "";
    if (column) {
        // Without `align` a column is a leading one: what fills across,
        // such as a field, a divider or a grid, fills it, and the rest keeps
        // its own width.
        auto h = align == "center" ? xaml::HorizontalAlignment::Center
            : align == "trailing" ? xaml::HorizontalAlignment::Right
            : xaml::HorizontalAlignment::Left;
        children(Parent::Aligned(panel, h, std::nullopt), ctx);
    } else {
        // On the baseline: each child at its top, then moved down so the
        // first lines of text share one baseline.
        flex->baseline = align == "baseline";
        auto v = align == "top" || align == "baseline" ? xaml::VerticalAlignment::Top
            : align == "bottom" ? xaml::VerticalAlignment::Bottom
            : align == "fill" ? xaml::VerticalAlignment::Stretch
            : xaml::VerticalAlignment::Center;
        children(Parent::Aligned(panel, std::nullopt, v), props.titleBar ? ctx.TitleBar() : ctx);
    }
    Place(p, panel);
}

/// The cells of a `Grid`: equal columns, as many as fit at `minWidth` or
/// wider, filled row by row; each row as tall as its tallest cell.
struct GridPanel : controls::PanelT<GridPanel> {
    double minWidth = 120;
    double spacing = 8;
    /// Between rows; `spacing` when not given.
    std::optional<double> rowSpacing;
    /// `cell_ratio` and `cell_extra`: every row the column width ÷ ratio
    /// \+ extra tall, its cells at the top.
    std::optional<double> cellRatio;
    double cellExtra = 0;
    xaml::Thickness padding{0, 0, 0, 0};
    B::Motion const* reflow = nullptr;
    Places places;

    std::vector<xaml::UIElement> Shown() {
        std::vector<xaml::UIElement> shown;
        for (auto child : Children())
            if (child.Visibility() == xaml::Visibility::Visible) shown.push_back(child);
        return shown;
    }

    /// Columns and their width in `width`; without a bound, one row.
    std::pair<size_t, float> Columns(float width, size_t count) const {
        auto gap = static_cast<float>(spacing);
        double least = (std::max)(1.0, minWidth);
        if (std::isinf(width)) return {(std::max)(count, size_t{1}), static_cast<float>(least)};
        auto columns = (std::max)(static_cast<size_t>((width + gap) / static_cast<float>(least + spacing)), size_t{1});
        return {columns, (std::max)(0.0f, (width - gap * static_cast<float>(columns - 1)) / static_cast<float>(columns))};
    }

    float Horizontal() const { return static_cast<float>(padding.Left + padding.Right); }
    float Vertical() const { return static_cast<float>(padding.Top + padding.Bottom); }

    float RowGap() const { return static_cast<float>(rowSpacing.value_or(spacing)); }
    std::optional<float> CellHeight(float cell) const {
        if (!cellRatio || *cellRatio <= 0) return std::nullopt;
        return static_cast<float>(cell / *cellRatio + cellExtra);
    }

    Size MeasureOverride(Size available) {
        float inner = std::isinf(available.Width) ? INFINITY : (std::max)(0.0f, available.Width - Horizontal());
        auto shown = Shown();
        auto [columns, cell] = Columns(inner, shown.size());
        float height = 0;
        auto fixed = CellHeight(cell);
        for (size_t start = 0; start < shown.size(); start += columns) {
            float row = 0;
            for (size_t i = start; i < (std::min)(start + columns, shown.size()); ++i) {
                shown[i].Measure(Size{cell, INFINITY});
                row = (std::max)(row, shown[i].DesiredSize().Height);
            }
            if (fixed) row = *fixed;
            height += row + (start > 0 ? RowGap() : 0.0f);
        }
        float width = std::isinf(inner) ? (cell + static_cast<float>(spacing)) * static_cast<float>(shown.size()) - static_cast<float>(spacing) : inner;
        return Size{(std::max)(0.0f, width) + Horizontal(), height + Vertical()};
    }

    Size ArrangeOverride(Size final) {
        auto shown = Shown();
        auto [columns, cell] = Columns((std::max)(0.0f, final.Width - Horizontal()), shown.size());
        auto gap = static_cast<float>(spacing);
        float top = static_cast<float>(padding.Top);
        auto fixed = CellHeight(cell);
        std::vector<std::pair<xaml::UIElement, winrt::Windows::Foundation::Point>> now;
        for (size_t start = 0; start < shown.size(); start += columns) {
            auto end = (std::min)(start + columns, shown.size());
            float row = 0;
            for (size_t i = start; i < end; ++i) row = (std::max)(row, shown[i].DesiredSize().Height);
            for (size_t i = start; i < end; ++i) {
                // In a row of cells, taller content runs into the gap below.
                float height = fixed ? (std::max)(*fixed, shown[i].DesiredSize().Height) : row;
                Rect rect{static_cast<float>(padding.Left) + static_cast<float>(i - start) * (cell + gap), top, cell, height};
                shown[i].Arrange(rect);
                if (reflow) now.emplace_back(shown[i], winrt::Windows::Foundation::Point{rect.X, rect.Y});
            }
            top += (fixed ? *fixed : row) + RowGap();
        }
        for (auto child : Children())
            if (child.Visibility() != xaml::Visibility::Visible) child.Arrange(Rect{0, 0, 0, 0});
        if (reflow) places.Arranged(reflow, std::move(now));
        return final;
    }
};

struct GridProps {
    Len minWidth;
    Len gap;
    Len padding;
    Motion const* animate = nullptr;
    Motion const* reflow = nullptr;
    Len rowGap;
    Len paddingX;
    Len paddingY;
    std::optional<double> cellRatio;
    Len cellExtra;
    /// The grid's own `stagger`, for a grid that builds its rows lazily.
    std::optional<double> stagger;
};

inline void Grid(Parent const& p, Ctx const& ctx, GridProps props, Build const& children) {
    auto impl = winrt::make_self<GridPanel>();
    impl->spacing = 8;
    impl->reflow = props.reflow;
    controls::Panel panel = impl.as<controls::Panel>();
    SetRole(panel, L"bern-fill-width");
    GridPanel* grid = impl.get();
    KeepReflow(panel, [grid](Motion const* motion) { grid->reflow = motion; });
    auto keep = winrt::make_weak(panel);
    auto relayout = [keep] {
        if (auto panel = keep.get()) panel.InvalidateMeasure();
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
    children(Parent::Of(panel), ctx);
    Place(p, panel);
}

struct LayersProps {
    char const* align = nullptr;
    Len width;
    Len height;
    Motion const* animate = nullptr;
    Motion const* reflow = nullptr;
    /// A style's surface: background, the color of text and icons, and
    /// corners that clip the layers.
    StyleDef const* style = nullptr;
    /// `enabled: false`: the layers take no input.
    Get enabled;
    /// `under_bars`: while shown, the layers fill the window up to its top
    /// edge, under the title bar and the header.
    bool underBars = false;
    /// Under the bars with controls of its own: a page over the window.
    bool covers = false;
};

/// Whether `element`, through enclosing wrappers and containers (such as
/// `Hero`, `Decorate`, `Adaptive`, `Conditional`, or nested `Layers`), is
/// itself or currently hosts an active window-level `under_bars` layer.
inline bool UnderBars(xaml::UIElement element, int depth = 0) {
    if (!element || depth >= 16) return false;
    element = Unwrapped(element);
    auto framework = element.try_as<xaml::FrameworkElement>();
    if (!framework || framework.Visibility() == xaml::Visibility::Collapsed) return false;
    if (framework.Resources().HasKey(winrt::box_value(L"bern.underBars"))) return true;
    if (element.try_as<controls::NavigationView>() || element.try_as<controls::ScrollViewer>()) return false;
    if (auto holder = element.try_as<controls::ContentControl>()) {
        return UnderBars(holder.Content().try_as<xaml::UIElement>(), depth + 1);
    }
    if (auto border = element.try_as<controls::Border>()) {
        return UnderBars(border.Child(), depth + 1);
    }
    if (auto panel = element.try_as<controls::Panel>()) {
        for (auto const& child : panel.Children()) {
            if (UnderBars(child, depth + 1)) return true;
        }
    }
    return false;
}

/// Locate direct children of `grid` that either carry the `bern.underBars`
/// resource marker directly (such as a covering layer's overlay `Header` bar)
/// or currently host a visible window-level `under_bars` / covering layer by
/// walking upward from `win.underBarLayers` instead of traversing deep
/// descendant trees on every chrome transition.
inline std::vector<xaml::UIElement> CollectUnderBarChildren(controls::Grid const& grid, Win const& win) {
    std::vector<xaml::UIElement> result;
    auto underBarsKey = winrt::box_value(L"bern.underBars");
    for (auto const& child : grid.Children()) {
        if (auto fe = child.try_as<xaml::FrameworkElement>(); fe && fe.Resources().HasKey(underBarsKey)) {
            result.push_back(child);
        }
    }
    if (win.underBarLayers.empty()) return result;
    xaml::DependencyObject gridObj = grid;
    for (auto const& [_, weakLayer] : win.underBarLayers) {
        auto layer = weakLayer.get();
        if (!layer) continue;
        xaml::DependencyObject cur = layer;
        for (int depth = 0; cur && depth < 24; ++depth) {
            if (auto fe = cur.try_as<xaml::FrameworkElement>(); fe && fe.Visibility() == xaml::Visibility::Collapsed) break;
            if (cur != layer && (cur.try_as<controls::NavigationView>() || cur.try_as<controls::ScrollViewer>())) break;
            auto parent = media::VisualTreeHelper::GetParent(cur);
            if (!parent) {
                if (auto fe = cur.try_as<xaml::FrameworkElement>()) parent = fe.Parent();
            }
            if (!parent) break;
            if (parent == gridObj) {
                if (auto child = cur.try_as<xaml::UIElement>()) {
                    if (std::find(result.begin(), result.end(), child) == result.end()) {
                        result.push_back(std::move(child));
                    }
                }
                break;
            }
            cur = parent;
        }
    }
    return result;
}

/// How far the title bar and any standalone menu bar reach over the window's
/// content while an `under_bars` layer spans up to the window's top edge.
inline double TitleBarHeight(Win const& win) {
    if (win.underBars.Peek() <= 0 || win.owner) return 0.0;
    double height = 0.0;
#if BERN_WINUI
    if (win.titleBar && win.titleBar.Visibility() == xaml::Visibility::Visible) {
        height += win.titleBar.ActualHeight();
    }
#else
    if (win.unifiedTitleBar) {
        if (!win.fullscreen.Peek() && !win.chromeHidden) {
            double barH = win.unifiedTitleBar.ActualHeight();
            if (barH <= 0.0 && win.unifiedTitleBar.Visibility() == xaml::Visibility::Visible) {
                barH = win.captionHeight.Peek();
            }
            height += barH;
        }
    } else if (win.bare) {
        UINT dpi = GetDpiForWindow(win.hwnd);
        int caption = GetSystemMetricsForDpi(SM_CYCAPTION, dpi);
        if (!IsZoomed(win.hwnd)) caption += GetSystemMetricsForDpi(SM_CYFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
        height += caption / win.Scale();
    }
#endif
    if (win.menuBar && !win.unifiedMenuBar && win.menuBar.Visibility() == xaml::Visibility::Visible) {
        height += win.menuBar.ActualHeight();
    }
    return height;
}

/// Whether an enclosing `KeepBelowBars` has already shifted an ancestor of
/// `element` down by a positive top-bar offset.
inline bool HasAncestorBarOffset(xaml::DependencyObject element, IInspectable const& key) {
    auto node = media::VisualTreeHelper::GetParent(element);
    for (int depth = 0; node && depth < 16; ++depth) {
        if (auto fe = node.try_as<xaml::FrameworkElement>()) {
            auto resources = fe.Resources();
            if (resources.HasKey(key) && winrt::unbox_value<double>(resources.Lookup(key)) > 0.0) return true;
        }
        node = media::VisualTreeHelper::GetParent(node);
    }
    return false;
}

/// Whether `element` is currently collapsed or inside a collapsed ancestor
/// (such as an inactive `KeepAlivePages` tab) so bar-offset recalculations can
/// be skipped until it becomes visible again.
inline bool IsInHiddenSubtree(xaml::FrameworkElement const& element) {
    if (element.Visibility() != xaml::Visibility::Visible) return true;
    auto node = media::VisualTreeHelper::GetParent(element);
    for (int depth = 0; node && depth < 16; ++depth) {
        if (auto fe = node.try_as<xaml::FrameworkElement>(); fe && fe.Visibility() == xaml::Visibility::Collapsed) return true;
        node = media::VisualTreeHelper::GetParent(node);
    }
    return false;
}

/// While a layer under the bars has the window's content reach up under
/// the title bar, the other layers of a stack written in the window stay
/// below it, as they do on the other targets: each is moved down by the
/// title bar's height, and back when no such layer is shown.
inline void KeepBelowBars(controls::Grid const& layers, Win& win, bool isWindowRoot = true, std::shared_ptr<ShownLink const> shown = nullptr) {
    Win* raw = &win;
    auto added = winrt::box_value(L"bern.barTop");
    auto weakLayers = winrt::make_weak(layers);
    auto appliedAny = std::make_shared<bool>(false);
    auto dirty = std::make_shared<bool>(false);
    auto disposed = std::make_shared<bool>(false);
    auto lastBarTop = std::make_shared<double>(-1.0);
    auto apply = [weakLayers, raw, added, isWindowRoot, shown, appliedAny, dirty, disposed, lastBarTop](bool force) {
        if (*disposed) return;
        auto grid = weakLayers.get();
        if (!grid) return;
        if (shown && !IsShownPeeked(shown)) {
            *dirty = true;
            return;
        }
        bool loaded = grid.IsLoaded();
        if (!force && !*dirty) {
            if (!loaded || grid.Visibility() != xaml::Visibility::Visible) return;
            double currentTop = TitleBarHeight(*raw);
            if (currentTop <= 0.0 && !*appliedAny) {
                *lastBarTop = currentTop;
                return;
            }
        }
        if (loaded && IsInHiddenSubtree(grid)) {
            *dirty = true;
            return;
        }
        *dirty = false;
        double barTop = TitleBarHeight(*raw);
        if (barTop <= 0.0 && !*appliedAny) {
            *lastBarTop = barTop;
            return;
        }
        double top = (barTop > 0.0 && !HasAncestorBarOffset(grid, added)) ? barTop : 0.0;
        bool splitHere = isWindowRoot;
        std::vector<xaml::UIElement> underChildren;
        if (top > 0.0) {
            underChildren = CollectUnderBarChildren(grid, *raw);
            if (!splitHere && !underChildren.empty()) splitHere = true;
        }
        bool anyPositive = false;
        for (auto const& child : grid.Children()) {
            auto framework = child.try_as<xaml::FrameworkElement>();
            if (!framework) continue;
            bool under = (top > 0.0 && splitHere)
                && std::find(underChildren.begin(), underChildren.end(), child) != underChildren.end();
            // A layer found to be under the bars only once its content was
            // built gives back what it was moved down.
            double wanted = (top > 0.0 && splitHere && !under) ? top : 0.0;
            if (wanted > 0.0) anyPositive = true;
            auto resources = framework.Resources();
            double before = resources.HasKey(added) ? winrt::unbox_value<double>(resources.Lookup(added)) : 0.0;
            if (before == wanted) continue;
            auto margin = framework.Margin();
            margin.Top += wanted - before;
            framework.Margin(margin);
            resources.Insert(added, winrt::box_value(wanted));
        }
        *appliedAny = anyPositive;
        *lastBarTop = barTop;
    };
    Reactive::Run([raw, shown, apply, dirty, lastBarTop] {
        // When inside a hidden kept-alive page, stop tracking window chrome
        // cells until the page becomes shown again so covering mount/unmount
        // never walks or mutates hidden background tabs.
        if (shown && !IsShownTracked(shown)) {
            *dirty = true;
            return;
        }
        raw->underBars.Get();
        raw->covering.Get();
        raw->fullscreen.Get();
        raw->captionHeight.Get();
        raw->barLayoutTick.Get();
        Reactive::Untrack([&] {
            double barTop = TitleBarHeight(*raw);
            if (!*dirty && *lastBarTop == barTop) return 0;
            apply(true);
            return 0;
        });
    });
    // Layers shown later, and a title bar or menu bar that changes height.
    auto layoutToken = layers.LayoutUpdated([apply](auto&&, auto&&) { apply(false); });
    auto loadedToken = layers.Loaded([apply, dirty](auto&&, auto&&) {
        if (*dirty) apply(true);
    });
    Reactive::OnImmediateCleanup([weakLayers, layoutToken, loadedToken, disposed] {
        *disposed = true;
        if (auto grid = weakLayers.get()) {
            grid.LayoutUpdated(layoutToken);
            grid.Loaded(loadedToken);
        }
    });
}

/// `Stack`: layers in the one cell of a grid, later ones above earlier
/// ones, as large as the largest; what fills stretches it.
inline void Layers(Parent const& p, Ctx const& ctx, LayersProps props, Build const& children) {
    std::string_view align = props.align ? props.align : "center";
    auto h = align.ends_with("leading") ? xaml::HorizontalAlignment::Left
        : align.ends_with("trailing") ? xaml::HorizontalAlignment::Right
        : xaml::HorizontalAlignment::Center;
    auto v = align.starts_with("top") ? xaml::VerticalAlignment::Top
        : align.starts_with("bottom") ? xaml::VerticalAlignment::Bottom
        : xaml::VerticalAlignment::Center;
    controls::Grid layers;
    SetRole(layers, L"bern-layers");
    // Where a column would stretch the stack, it keeps its size at the
    // leading edge, unless something in it fills.
    layers.HorizontalAlignment(xaml::HorizontalAlignment::Left);
    layers.VerticalAlignment(xaml::VerticalAlignment::Top);
    BindLen(ctx, props.width, props.animate, [layers](double w) { layers.Width((std::max)(0.0, w)); });
    BindLen(ctx, props.height, props.animate, [layers](double w) { layers.Height((std::max)(0.0, w)); });
    std::shared_ptr<Page> overlayPage;
    bool const covers = props.covers && !ctx.inShell;
    bool const windowUnderBars = props.underBars && !ctx.inShell;
    if ((windowUnderBars || covers) && ctx.win) {
        // It fills the window both ways, so its containers give it all
        // their room.
        SetRole(layers, L"bern-layers-wh");
        layers.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        layers.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        Win* win = ctx.win;
        layers.Resources().Insert(winrt::box_value(L"bern.underBars"), winrt::box_value(true));
        static uint64_t serial = 0;
        uint64_t token = ++serial;
        bool pushedBarAppearance = false;
        uint64_t chromeStart = bern::Trace::Enabled() ? bern::Trace::Now() : 0;
        Reactive::Batch([&] {
            win->underBarLayers.emplace_back(token, winrt::make_weak(xaml::UIElement(layers)));
            win->underBars.Set(win->underBars.Peek() + 1);
            if (!covers && !ctx.appearance.empty()) {
                pushedBarAppearance = true;
                win->barAppearances.emplace_back(token, ctx.appearance);
                win->barLook.Set(win->barLook.Peek() + 1);
            }
            if (covers) {
                win->coverings.push_back(Win::CoveringLayer{token, ctx.appearance, winrt::make_weak(xaml::UIElement(layers))});
                win->covering.Set(win->covering.Peek() + 1);
            }
        });
        if (chromeStart != 0) {
            uint64_t chromeEnd = bern::Trace::Now();
            if (chromeEnd > chromeStart + 200) bern::Trace::UiSpan("ui.layers.chrome.mount", chromeStart, chromeEnd, covers ? 1 : 0);
        }
        if (covers) {
            overlayPage = std::make_shared<Page>();
            overlayPage->win = win;
            overlayPage->inTitleBar = true;
            overlayPage->tools.Spacing(0);
            overlayPage->leadingTools.Spacing(0);
        }
        std::weak_ptr<bool> alive = win->life;
        Reactive::OnImmediateCleanup([win, alive, token, pushedBarAppearance, covers] {
            if (alive.expired() || win->closed) return;
            uint64_t unmountStart = bern::Trace::Enabled() ? bern::Trace::Now() : 0;
            Reactive::Batch([&] {
                if (covers) {
                    std::erase_if(win->coverings, [token](auto const& page) { return page.token == token; });
                    win->covering.Set(win->covering.Peek() - 1);
                }
                if (pushedBarAppearance) {
                    std::erase_if(win->barAppearances, [token](auto const& layer) { return layer.first == token; });
                    win->barLook.Set(win->barLook.Peek() + 1);
                }
                std::erase_if(win->underBarLayers, [token](auto const& layer) { return layer.first == token; });
                win->underBars.Set(win->underBars.Peek() - 1);
            });
            if (unmountStart != 0) {
                uint64_t unmountEnd = bern::Trace::Now();
                if (unmountEnd > unmountStart + 200) bern::Trace::UiSpan("ui.layers.chrome.unmount", unmountStart, unmountEnd, covers ? 1 : 0);
            }
        });
    } else if (p.window && !props.width.Given() && !props.height.Given()) {
        // Written directly in a window, a stack without a size fills it and
        // places its smaller layers there by its alignment.
        SetRole(layers, L"bern-layers-wh");
        layers.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        layers.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    } else if (props.underBars) {
        // Inside a navigation shell or detached overlay, an `under_bars`
        // stack still fills its own container without taking over the window
        // chrome.
        SetRole(layers, L"bern-layers-wh");
        layers.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        layers.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    }
    auto childCtx = ctx;
    if ((windowUnderBars || covers) && ctx.win) childCtx.inUnderBars = true;
    if (overlayPage) childCtx.page = overlayPage;
    if (auto style = props.style) {
        if (style->base.foreground) childCtx.foreground = std::make_shared<Paint>(*style->base.foreground);
        if (!Surfaceless(*style) || style->corner.has_value()) {
            childCtx.shadows.clear();
        } else if (style->base.shadow) {
            childCtx.shadows.push_back(*style->base.shadow);
        }
    }
    children(Parent::Aligned(layers, h, v), childCtx);
    if (!windowUnderBars && !ctx.inShell && ctx.win) {
        if (!ctx.inUnderBars) KeepBelowBars(layers, *ctx.win, p.window, ctx.shown);
    }
    if (overlayPage && ctx.win) {
        auto bar = Header(overlayPage, nullptr, false);
        bar.Resources().Insert(winrt::box_value(L"bern.underBars"), winrt::box_value(true));
        bar.VerticalAlignment(xaml::VerticalAlignment::Top);
        bar.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        if (!ctx.appearance.empty()) bar.RequestedTheme(ThemeNamed(ctx.appearance));
        controls::Canvas::SetZIndex(bar, 2);
        Win* win = ctx.win;
        Reactive::Run([bar, win] {
            bool ownBar = !win->fullscreen.Get() && !win->owner;
            double inset = ownBar ? win->rightInset.Get() : 0.0;
#if !BERN_WINUI
            if (ownBar && inset <= 0) inset = 138.0;
#endif
            if (ownBar) {
                bar.Height(CaptionHeight(win));
                bar.Margin(xaml::Thickness{0, 0, inset, 0});
            } else {
                bar.Height(std::numeric_limits<double>::quiet_NaN());
                bar.Margin(xaml::Thickness{12, 8, 12, 0});
            }
#if BERN_WINUI
            WindowManager::QueueTitleBarPassthrough(win);
#else
            WindowManager::QueueDragBarSync(win);
#endif
        });
        layers.Children().Append(bar);
    }
    // Layers that are all backdrops fill along each unconstrained axis, as
    // a single backdrop (`Canvas` or `Rail`) would on its own.
    if (layers.Children().Size() > 0 && (!props.width.Given() || !props.height.Given())) {
        bool allFillW = true, allFillH = true;
        for (auto child : layers.Children()) {
            auto r = RoleOf(Unwrapped(child));
            bool fw = r == L"bern-canvas" || r == L"bern-rail-w" || r == L"bern-rail-wh" || r == L"bern-layers-w" || r == L"bern-layers-wh" || r == L"bern-fill" || r == L"bern-fill-width" || r == L"bern-native";
            bool fh = r == L"bern-canvas" || r == L"bern-rail-h" || r == L"bern-rail-wh" || r == L"bern-layers-h" || r == L"bern-layers-wh" || r == L"bern-fill" || r == L"bern-fill-height" || r == L"bern-native";
            allFillW = allFillW && fw;
            allFillH = allFillH && fh;
        }
        bool wantW = !props.width.Given() && allFillW;
        bool wantH = !props.height.Given() && allFillH;
        if (wantW || wantH) {
            auto cur = std::wstring(RoleOf(layers));
            bool hasW = wantW || cur == L"bern-layers-w" || cur == L"bern-layers-wh";
            bool hasH = wantH || cur == L"bern-layers-h" || cur == L"bern-layers-wh";
            if (hasW && hasH) SetRole(layers, L"bern-layers-wh");
            else if (hasW) SetRole(layers, L"bern-layers-w");
            else if (hasH) SetRole(layers, L"bern-layers-h");
            if (wantW) layers.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
            if (wantH) layers.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        }
    }
    // With a backdrop beside other layers and no width of its own, the
    // stack fills across a column, as a block does, and keeps the height
    // the other layers give; in a row it keeps its width.
    if (!props.width.Given()) {
        bool backdrop = false, others = false;
        for (auto child : layers.Children()) {
            bool canvas = RoleOf(Unwrapped(child)) == L"bern-canvas";
            (canvas ? backdrop : others) = true;
        }
        if (backdrop && others) {
            layers.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
            if (!p.IsHorizontal()) {
                auto role = std::wstring(RoleOf(layers));
                bool h = role.ends_with(L"-h") || role.ends_with(L"-wh");
                SetRole(layers, h ? L"bern-layers-wh" : L"bern-layers-w");
            }
        }
    }
    if (!props.style && !props.enabled) {
        Place(p, layers);
        return;
    }
    // The text and icons take the style's color, and controls are disabled
    // with their holder.
    controls::ContentControl holder;
    holder.HorizontalContentAlignment(xaml::HorizontalAlignment::Stretch);
    holder.VerticalContentAlignment(xaml::VerticalAlignment::Stretch);
    holder.IsTabStop(false);
    holder.Content(layers);
    holder.HorizontalAlignment(layers.HorizontalAlignment());
    holder.VerticalAlignment(layers.VerticalAlignment());
    Mirror(holder, layers);
    xaml::UIElement placed = holder;
    std::shared_ptr<StyleState> hoverState;
    std::function<void()> syncHover;
    if (auto style = props.style) {
        bool const hasHover = style->hover.has_value();
        bool const hasHoverBackground = hasHover && style->hover->background.has_value();
        bool const hasHoverScale = hasHover && (style->hover->scaleX.has_value() || style->hover->scaleY.has_value());
        bool const hasHoverShadow = hasHover && style->hover->shadow.has_value();
        bool const hasTransform = hasHoverScale || LookHasTransform(style->base);
        bool const hasAnyShadow = style->base.shadow.has_value() || hasHoverShadow;
        bool const boxShadow = !Surfaceless(*style) || style->corner.has_value();
        bool const outerShadow = hasAnyShadow && (boxShadow || hasHoverShadow || hasTransform);
        bool const needsWrapper = hasTransform || outerShadow;

        if (!hasHoverBackground) {
            if (auto const& background = style->base.background)
                PaintWith<controls::Grid>(layers, L"Grid", L"Background", *background, [](controls::Grid const& e, media::Brush const& b) { e.Background(b); });
            else if (hasHover)
                layers.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
        }
        if (auto const& foreground = style->base.foreground)
            PaintWith<controls::ContentControl>(holder, L"ContentControl", L"Foreground", *foreground,
                [](controls::ContentControl const& e, media::Brush const& b) { e.Foreground(b); });
        // The border is drawn inside the stack's edge, under its rounded
        // corners.
        if (auto const& border = style->base.border; border && BorderWidth(*style) > 0) {
            double width = BorderWidth(*style);
            layers.BorderThickness(xaml::Thickness{width, width, width, width});
            PaintWith<controls::Grid>(layers, L"Grid", L"BorderBrush", *border, [](controls::Grid const& e, media::Brush const& b) { e.BorderBrush(b); });
        }
        if (style->corner) {
            double r = *style->corner;
            layers.CornerRadius(xaml::CornerRadius{r, r, r, r});
            RoundedClip(layers, [r](float, float) { return static_cast<float>(r); });
        }

        std::shared_ptr<ShadowImage> shadowImage;
        std::shared_ptr<ContentShadow> outerCast;
        if (needsWrapper) {
            auto wrapper = Wrap(holder);
            placed = wrapper;
            if (outerShadow) {
                if (boxShadow) {
                    shadowImage = std::make_shared<ShadowImage>();
                    shadowImage->corner = style->corner.value_or(0);
                    shadowImage->host.Visibility(xaml::Visibility::Collapsed);
                    wrapper.Children().InsertAt(0, shadowImage->host);
                    holder.SizeChanged([weak = std::weak_ptr<ShadowImage>(shadowImage), target = winrt::make_weak(holder)](auto&&, xaml::SizeChangedEventArgs const& args) {
                        auto image = weak.lock();
                        auto control = target.get();
                        if (!image || !control) return;
                        image->width = args.NewSize().Width;
                        image->height = args.NewSize().Height;
                        image->scale = ScaleOf(control);
                        if (image->radius > 0 && image->opacity > 0) image->Draw();
                    });
                } else {
                    outerCast = std::make_shared<ContentShadow>();
                    outerCast->SetActive(false);
                    outerCast->host.Visibility(xaml::Visibility::Collapsed);
                    wrapper.Children().InsertAt(0, outerCast->host);
                    outerCast->Follow(layers);
                    auto disposed = std::make_shared<bool>(false);
                    wrapper.Unloaded([outerCast, disposed](auto&&, auto&&) {
                        if (*disposed) outerCast->Detach();
                    });
                    Reactive::OnCleanup([outerCast, disposed, weak = winrt::make_weak(wrapper)] {
                        *disposed = true;
                        auto grid = weak.get();
                        if (!grid || !grid.IsLoaded()) outerCast->Detach();
                    });
                }
            }
        }

        if (hasHover || hasTransform || outerShadow) {
            hoverState = std::make_shared<StyleState>();
            auto shadowInitialized = std::make_shared<bool>(false);
            auto baseBg = style->base.background;
            std::optional<Paint> hoverBg = hasHoverBackground ? style->hover->background : std::nullopt;
            auto brushFor = [](controls::Grid const& grid, B::Paint const& paint) -> media::Brush {
                bool dark = IsDark(grid);
                if (paint.role) return RoleBrush(paint.role, dark);
                uint32_t rgb = paint.fixed ? (dark ? paint.dark : paint.light) : 0;
                return media::SolidColorBrush(Rgb(rgb));
            };
            syncHover = [weak = winrt::make_weak(layers), weakHolder = winrt::make_weak(holder), weakMoving = winrt::make_weak(placed),
                         style, hoverState, hasHoverBackground, baseBg, hoverBg, brushFor, hasTransform, shadowImage, outerCast, shadowInitialized] {
                auto grid = weak.get();
                if (!grid) return;
                bool enabled = true;
                if (auto h = weakHolder.get()) enabled = h.IsEnabled();
                if (!enabled) hoverState->hover = false;
                bool const activeHover = hoverState->hover && enabled;
                if (hasHoverBackground) {
                    if (activeHover && hoverBg) {
                        grid.Background(brushFor(grid, *hoverBg));
                    } else if (baseBg) {
                        grid.Background(brushFor(grid, *baseBg));
                    } else {
                        grid.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
                    }
                }
                if (hasTransform) {
                    if (auto moving = weakMoving.get()) {
                        StyleState effective = *hoverState;
                        effective.hover = activeHover;
                        MoveTo(moving, *style, effective);
                        hoverState->lastMotion = effective.lastMotion;
                    }
                }
                if (shadowImage || outerCast) {
                    bool quiet = false, system = false;
                    auto look = Merged(*style, false, activeHover, false, false, false, quiet, system);
                    static Motion const fade{0.25, 1};
                    xaml::UIElement shown = shadowImage ? xaml::UIElement(shadowImage->host) : xaml::UIElement(outerCast->host);
                    double targetOpacity = look.shadow ? 1.0 : 0.0;
                    if (!*shadowInitialized) {
                        *shadowInitialized = true;
                        if (targetOpacity <= 0) {
                            if (outerCast) outerCast->SetActive(false);
                            shown.Visibility(xaml::Visibility::Collapsed);
                        } else {
                            shown.Visibility(xaml::Visibility::Visible);
                            LayerSet(shown, "state", 0, 0, 1, 1, targetOpacity);
                        }
                    } else {
                        if (targetOpacity > 0 && shown.Visibility() != xaml::Visibility::Visible) {
                            shown.Visibility(xaml::Visibility::Visible);
                            if (!ExistingLayers(shown)) LayerSet(shown, "state", 0, 0, 1, 1, 0.0);
                        }
                        if (ExistingLayers(shown) || targetOpacity > 0) {
                            LayerTo(shown, "state", 0, 0, 1, 1, targetOpacity, &fade);
                        }
                    }
                    if (look.shadow) {
                        auto [radius, y, opacity] = *look.shadow;
                        if (outerCast) {
                            outerCast->SetActive(true);
                            outerCast->Set(radius, y, opacity);
                        }
                        if (shadowImage) {
                            bool sizeChanged = false;
                            if (auto h = weakHolder.get(); h && h.ActualWidth() > 0 && h.ActualHeight() > 0) {
                                double nextWidth = h.ActualWidth();
                                double nextHeight = h.ActualHeight();
                                double nextScale = ScaleOf(h);
                                if (nextWidth != shadowImage->width || nextHeight != shadowImage->height || nextScale != shadowImage->scale) {
                                    shadowImage->width = nextWidth;
                                    shadowImage->height = nextHeight;
                                    shadowImage->scale = nextScale;
                                    sizeChanged = true;
                                }
                            }
                            if (sizeChanged || radius != shadowImage->radius || y != shadowImage->y || opacity != shadowImage->opacity || !shadowImage->bitmap) {
                                shadowImage->radius = radius;
                                shadowImage->y = y;
                                shadowImage->opacity = opacity;
                                shadowImage->Draw();
                            }
                        }
                    } else if (outerCast) {
                        outerCast->SetActive(false);
                    }
                }
            };
            syncHover();
            if (hasHoverBackground) {
                layers.ActualThemeChanged([syncHover](auto&&, auto&&) { syncHover(); });
            }
            if (hasHover) {
                TrackState(layers, hoverState, syncHover, kTrackHover);
                holder.IsEnabledChanged([weakHolder = winrt::make_weak(holder), hoverState, syncHover](auto&&, auto&&) {
                    if (auto h = weakHolder.get(); h && !h.IsEnabled()) hoverState->hover = false;
                    syncHover();
                });
            }
        }
        // Its texts, icons, pictures and shapes cast the shadow, behind
        // every layer. Record the host in the root region so conditional or
        // repeated children added later insert after it rather than behind it,
        // and keep the casts alive while a leaving stack fades out.
        if (auto const& shadow = style->base.shadow; shadow && !outerShadow) {
            auto cast = std::make_shared<ContentShadow>();
            auto [radius, y, opacity] = *shadow;
            cast->Set(radius, y, opacity);
            auto root = RootRegion(layers);
            root->items.insert(root->items.begin(), Region::Entry{cast->host});
            layers.Children().InsertAt(0, cast->host);
            cast->Follow(layers);
            auto disposed = std::make_shared<bool>(false);
            layers.Unloaded([cast, disposed](auto&&, auto&&) {
                if (*disposed) cast->Detach();
            });
            Reactive::OnCleanup([cast, disposed, weak = winrt::make_weak(layers)] {
                *disposed = true;
                auto grid = weak.get();
                if (!grid || !grid.IsLoaded()) cast->Detach();
            });
        }
    }
    if (auto isEnabled = Enabled(ctx, props.enabled)) {
        Reactive::Run([holder, isEnabled, hoverState, syncHover] {
            bool enabled = isEnabled();
            holder.IsEnabled(enabled);
            if (!enabled && hoverState) hoverState->hover = false;
            if (syncHover) syncHover();
        });
    }
    Place(p, placed);
}

/// The bytes of a declared resource, from `resources` next to the
/// executable; empty when it cannot be read.
inline std::vector<uint8_t> ResourceBytes(std::string_view name) {
    std::wstring path(MAX_PATH, L'\0');
    for (;;) {
        auto length = GetModuleFileNameW(nullptr, path.data(), static_cast<DWORD>(path.size()));
        if (length < path.size()) {
            path.resize(length);
            break;
        }
        path.resize(path.size() * 2);
    }
    std::wstring file = path.substr(0, path.find_last_of(L'\\')) + L"\\resources\\" + std::wstring(Wide(name));
    std::replace(file.begin(), file.end(), L'/', L'\\');
    std::vector<uint8_t> bytes;
    HANDLE handle = CreateFileW(file.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (handle == INVALID_HANDLE_VALUE) return bytes;
    LARGE_INTEGER size{};
    if (GetFileSizeEx(handle, &size) && size.QuadPart > 0 && size.QuadPart < (1LL << 30)) {
        bytes.resize(static_cast<size_t>(size.QuadPart));
        DWORD read = 0;
        if (!ReadFile(handle, bytes.data(), static_cast<DWORD>(bytes.size()), &read, nullptr) || read != bytes.size()) bytes.clear();
    }
    CloseHandle(handle);
    return bytes;
}

/// A picture's frame and fit, with the sizes it has now.
struct PictureProps {
    char const* source = "";
    Str label;
    std::optional<double> width;
    std::optional<double> height;
    char const* fit = nullptr;
    /// The picture fills a frame its container sizes, as one with only an
    /// `aspect` does.
    bool fills = false;
    /// Its sides never change: it is decoded at the size it shows.
    bool fixed = false;
    /// Upper bound in DIPs on the longer side needed when decoded.
    std::optional<double> decodeMax;
    /// The display's pixels per DIP where it shows.
    double scale = 1;
    /// Optional dynamic saturation (0..1) applied to the image's own pixels.
    std::shared_ptr<Cell<double>> saturation;
    /// Optional constant saturation (0..1) baked directly into the decoded bitmap.
    std::optional<double> staticSaturation;
    /// Stable cache key (`resource:`, `url:`, `served:`) for decoded bitmap reuse.
    std::wstring cacheKey;
    /// Static blur radius (>= 4) baked into the decoded bitmap.
    double blur = 0.0;
    /// Static high blur radius (>= 16) rendered on GPU: triggers Nyquist downsampling at decode time.
    double blurDownsample = 0.0;
    /// Upper bound in DIPs for unmeasured images (e.g. `fit: cover` with no
    /// explicit width/height), derived from window bounds (capped at 960 DIP
    /// when non-fullscreen, up to 1920 DIP in fullscreen).
    double fallbackMaxDip = 960.0;
    /// Window physical bounds (each capped at `kMaxDecodeSidePx = 1920`) so
    /// oversized 4K source artwork never allocates multi-ten-MB bitmaps.
    double windowPhysW = 0.0;
    double windowPhysH = 0.0;
    /// Prioritize this decode ahead of normal thumbnails in the background pool.
    bool highPriority = false;
    /// Static `fit: cover` backdrop/fill image eligible for background
    /// downsampled `DecodePicture` + `DecodedCache` reuse.
    bool cacheableCover = false;
    /// Whether the image's size or appearance is driven by an active motion.
    bool animate = false;
    /// Whether the image covers its container edge-to-edge (`covers: true`).
    bool covers = false;
    /// Actual measured DIP dimensions from layout (`ActualWidth`/`ActualHeight`)
    /// for unsized, static `fills` frames (such as `aspect` cards) so background
    /// decoding targets exact 1:1 physical pixels without mutating layout props.
    std::optional<double> measuredWidth;
    std::optional<double> measuredHeight;
    /// Fade from 0 to 1 over 250ms when presented asynchronously.
    bool fadeIn = false;
};

inline constexpr double kMaxDecodeSidePx = 1920.0;

inline bool HighBlurDownsample(PictureProps const& props) {
    return props.blur >= 16.0 || props.blurDownsample >= 16.0;
}

inline bool UsesBackgroundDecode(PictureProps const& props) {
    return props.fixed || props.cacheableCover || props.decodeMax || props.saturation || props.staticSaturation
        || props.blur >= 4.0 || HighBlurDownsample(props) || (props.measuredWidth && props.measuredHeight);
}

inline double HighBlurTargetSide(double displaySide) {
    return (std::clamp)(std::ceil(displaySide / 4.0), 96.0, 320.0);
}

inline std::shared_ptr<Scope> LaterScope();

/// Desaturate premultiplied BGRA8 bytes in place from `src` into `dst`
/// without touching alpha or underlying background pixels.
inline void ApplySaturation(uint8_t const* src, uint8_t* dst, size_t size, double saturation) {
    float s = static_cast<float>((std::clamp)(saturation, 0.0, 1.0));
    if (s >= 0.999f) {
        std::memcpy(dst, src, size);
        return;
    }
    for (size_t i = 0; i + 3 < size; i += 4) {
        float b = src[i + 0];
        float g = src[i + 1];
        float r = src[i + 2];
        float y = 0.0722f * b + 0.7152f * g + 0.2126f * r;
        dst[i + 0] = static_cast<uint8_t>((std::clamp)(std::lround(y + s * (b - y)), 0L, 255L));
        dst[i + 1] = static_cast<uint8_t>((std::clamp)(std::lround(y + s * (g - y)), 0L, 255L));
        dst[i + 2] = static_cast<uint8_t>((std::clamp)(std::lround(y + s * (r - y)), 0L, 255L));
        dst[i + 3] = src[i + 3];
    }
}

/// The size in DIPs a picture of `width` × `height` pixels shows at.
inline std::pair<double, double> ShownSize(PictureProps const& props, double width, double height) {
    std::string_view fit = props.fit ? props.fit : "contain";
    auto cap = [&](std::optional<double> side) -> std::optional<double> {
        if (side && props.decodeMax) return (std::min)(*side, *props.decodeMax);
        return side ? side : props.decodeMax;
    };
    auto bw = cap(props.width), bh = cap(props.height);
    if (bw && bh) {
        if (fit == "fill") return {*bw, *bh};
        double fx = *bw / width, fy = *bh / height;
        double scale = fit == "cover" ? (std::max)(fx, fy) : (std::min)(fx, fy);
        return {width * scale, height * scale};
    }
    if (bw) return {*bw, height * *bw / width};
    if (bh) return {width * *bh / height, *bh};
    return {0, 0};
}

struct PlaceholderScopeHolder : winrt::implements<PlaceholderScopeHolder, IInspectable> {
    std::shared_ptr<Scope> scope;
};

inline void DisposePlaceholder(controls::Grid const& frame) {
    auto key = winrt::box_value(L"bern.placeholder");
    auto resources = frame.Resources();
    if (resources.HasKey(key)) {
        if (auto holder = winrt::get_self<PlaceholderScopeHolder>(resources.Lookup(key)); holder && holder->scope) {
            holder->scope->Dispose();
            holder->scope = nullptr;
        }
        resources.Remove(key);
    }
}

inline void FadeInVisual(xaml::UIElement const& element) {
    if (Reduced()) return;
    try {
        auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(element);
        auto compositor = visual.Compositor();
        auto anim = compositor.CreateScalarKeyFrameAnimation();
        auto ease = compositor.CreateCubicBezierEasingFunction(float2{0.25f, 0.1f}, float2{0.25f, 1.0f});
        anim.InsertKeyFrame(0.0f, 0.0f);
        anim.InsertKeyFrame(1.0f, 1.0f, ease);
        anim.Duration(std::chrono::milliseconds(250));
        visual.StartAnimation(L"Opacity", anim);
    } catch (winrt::hresult_error const&) {
    }
}

inline bool HasPresentedPicture(controls::Grid const& frame) {
    return frame && frame.Resources().HasKey(winrt::box_value(L"bern.presented")) && frame.Children().Size() > 0;
}

inline void SetPresentedPicture(controls::Grid const& frame, bool presented) {
    if (!frame) return;
    auto key = winrt::box_value(L"bern.presented");
    if (presented) frame.Resources().Insert(key, winrt::box_value(true));
    else frame.Resources().Remove(key);
}

struct AnimatedWebpBuffer {
    BernAnimatedPicture raw{};
    bool valid = false;

    AnimatedWebpBuffer() = default;
    AnimatedWebpBuffer(AnimatedWebpBuffer const&) = delete;
    AnimatedWebpBuffer& operator=(AnimatedWebpBuffer const&) = delete;
    AnimatedWebpBuffer(AnimatedWebpBuffer&& other) noexcept : raw(other.raw), valid(other.valid) {
        other.raw = {};
        other.valid = false;
    }
    AnimatedWebpBuffer& operator=(AnimatedWebpBuffer&& other) noexcept {
        if (this != &other) {
            Reset();
            raw = other.raw;
            valid = other.valid;
            other.raw = {};
            other.valid = false;
        }
        return *this;
    }
    ~AnimatedWebpBuffer() { Reset(); }

    void Reset() {
        if (valid) {
            bern_animated_webp_free(raw);
            raw = {};
            valid = false;
        }
    }
};

/// Upper bound in physical pixels on the longer side for animated WebP
/// decoding (0 lets the decoder keep the native size within its memory budget).
inline uint32_t AnimatedWebpMaxSide(PictureProps const& props) {
    double side = 0.0;
    if (props.width && *props.width > 0.0) side = (std::max)(side, *props.width);
    if (props.height && *props.height > 0.0) side = (std::max)(side, *props.height);
    if (props.decodeMax && *props.decodeMax > 0.0) {
        side = side > 0.0 ? (std::min)(side, *props.decodeMax) : *props.decodeMax;
    }
    if (side <= 0.0) return 0;
    double scale = (std::max)(props.scale, 1.0);
    double pixels = std::ceil(side * scale);
    if (pixels < 1.0) return 0;
    if (pixels > 16384.0) return 16384;
    return static_cast<uint32_t>(pixels);
}

struct AnimatedWebpPlayer : std::enable_shared_from_this<AnimatedWebpPlayer> {
    std::shared_ptr<AnimatedWebpBuffer> data;
    media::Imaging::WriteableBitmap bitmap{nullptr};
    dispatching::DispatcherQueueTimer timer{nullptr};
    winrt::event_token tickToken{};
    winrt::event_token unloadedToken{};
    winrt::event_token loadedToken{};
    winrt::weak_ref<controls::Grid> weakFrame;
    std::shared_ptr<Scope> owner;
    std::shared_ptr<Cell<double>> saturation;
    std::optional<double> staticSaturation;
    uint32_t frameIndex = 0;
    bool unloaded = false;
    bool pageShown = true;
    bool stopped = false;

    bool WriteFrame(uint32_t index) {
        if (stopped || !data || !data->valid || !bitmap) return false;
        auto const& raw = data->raw;
        if (raw.frame_count == 0 || index >= raw.frame_count || !raw.pixels) return false;
        size_t const frameBytes = static_cast<size_t>(raw.width) * static_cast<size_t>(raw.height) * 4;
        size_t const offset = static_cast<size_t>(index) * frameBytes;
        if (frameBytes == 0 || offset > raw.pixels_len || raw.pixels_len - offset < frameBytes) return false;
        auto buf = bitmap.PixelBuffer();
        uint8_t* dst = buf.data();
        if (!dst || buf.Length() < frameBytes) return false;
        uint8_t const* src = raw.pixels + offset;
        if (saturation) {
            ApplySaturation(src, dst, frameBytes, saturation->Get());
        } else if (staticSaturation) {
            ApplySaturation(src, dst, frameBytes, *staticSaturation);
        } else {
            std::memcpy(dst, src, frameBytes);
        }
        bitmap.Invalidate();
        return true;
    }

    void ScheduleNext() {
        if (stopped || unloaded || !pageShown || Reduced() || !data || !data->valid || data->raw.frame_count < 2) return;
        dispatching::DispatcherQueue queue{nullptr};
#if BERN_WINUI
        if (auto f = weakFrame.get()) queue = f.DispatcherQueue();
#endif
        if (!queue) queue = dispatching::DispatcherQueue::GetForCurrentThread();
        if (!queue) return;
        if (!timer) {
            timer = queue.CreateTimer();
            timer.IsRepeating(false);
            std::weak_ptr<AnimatedWebpPlayer> weak = shared_from_this();
            tickToken = timer.Tick([weak](auto&&, auto&&) {
                if (auto self = weak.lock()) self->OnTick();
            });
        }
        uint32_t delayMs = 100;
        if (data->raw.delays_ms && frameIndex < data->raw.delays_len) {
            uint32_t d = data->raw.delays_ms[frameIndex];
            delayMs = d < 11 ? 100 : d;
        }
        timer.Interval(std::chrono::milliseconds(delayMs));
        timer.Start();
    }

    void OnTick() {
        if (stopped || unloaded || !pageShown) return;
        auto frame = weakFrame.get();
        if (!frame || (owner && owner->disposed)) {
            Stop(true);
            return;
        }
        if (Reduced() || !data || !data->valid || data->raw.frame_count < 2) {
            if (timer) timer.Stop();
            return;
        }
        frameIndex = (frameIndex + 1) % data->raw.frame_count;
        if (!WriteFrame(frameIndex)) {
            Stop(true);
            return;
        }
        ScheduleNext();
    }

    void SetUnloaded(bool next) {
        if (stopped || unloaded == next) return;
        unloaded = next;
        if (unloaded) {
            if (timer) timer.Stop();
        } else {
            if (owner && owner->disposed) {
                Stop(true);
                return;
            }
            ScheduleNext();
        }
    }

    void SetPageShown(bool next) {
        if (stopped || pageShown == next) return;
        pageShown = next;
        if (!pageShown) {
            if (timer) timer.Stop();
        } else {
            if (owner && owner->disposed) {
                Stop(true);
                return;
            }
            ScheduleNext();
        }
    }

    void Stop(bool removeResource = true);
};

struct AnimatedWebpHolder : winrt::implements<AnimatedWebpHolder, IInspectable> {
    std::shared_ptr<AnimatedWebpPlayer> player;
    ~AnimatedWebpHolder() {
        if (player) player->Stop(false);
    }
};

inline void AnimatedWebpPlayer::Stop(bool removeResource) {
    if (stopped) return;
    stopped = true;
    if (timer) {
        timer.Stop();
        if (tickToken.value) {
            timer.Tick(tickToken);
            tickToken = {};
        }
        timer = nullptr;
    }
    auto frame = weakFrame.get();
    if (frame) {
        if (unloadedToken.value) {
            frame.Unloaded(unloadedToken);
            unloadedToken = {};
        }
        if (loadedToken.value) {
            frame.Loaded(loadedToken);
            loadedToken = {};
        }
        if (removeResource) {
            auto key = winrt::box_value(L"bern.animated_webp");
            auto resources = frame.Resources();
            if (resources.HasKey(key)) {
                if (auto holder = winrt::get_self<AnimatedWebpHolder>(resources.Lookup(key));
                    holder && holder->player.get() == this) {
                    holder->player.reset();
                    resources.Remove(key);
                }
            }
        }
    } else {
        unloadedToken = {};
        loadedToken = {};
    }
    data.reset();
    bitmap = nullptr;
}

inline void StopAnimatedWebp(controls::Grid const& frame) {
    if (!frame) return;
    auto key = winrt::box_value(L"bern.animated_webp");
    auto resources = frame.Resources();
    if (resources.HasKey(key)) {
        std::shared_ptr<AnimatedWebpPlayer> player;
        if (auto holder = winrt::get_self<AnimatedWebpHolder>(resources.Lookup(key)); holder && holder->player) {
            player = std::move(holder->player);
        }
        resources.Remove(key);
        if (player) player->Stop(false);
    }
}

struct FrameDecodeGenHolder : winrt::implements<FrameDecodeGenHolder, IInspectable> {
    std::shared_ptr<std::atomic<uint64_t>> gen = std::make_shared<std::atomic<uint64_t>>(0);
};

inline std::shared_ptr<std::atomic<uint64_t>> FrameDecodeGen(controls::Grid const& frame) {
    auto key = winrt::box_value(L"bern.decode_gen");
    auto resources = frame.Resources();
    if (resources.HasKey(key)) {
        if (auto holder = winrt::get_self<FrameDecodeGenHolder>(resources.Lookup(key)); holder && holder->gen) {
            return holder->gen;
        }
    }
    auto holder = winrt::make_self<FrameDecodeGenHolder>();
    resources.Insert(key, holder.as<IInspectable>());
    return holder->gen;
}

inline uint64_t BumpFrameDecodeGen(controls::Grid const& frame) {
    if (!frame) return 0;
    return FrameDecodeGen(frame)->fetch_add(1, std::memory_order_acq_rel) + 1;
}

struct DecodeTicket;

struct DecodeResumeQueue {
    std::mutex lock;
    std::deque<std::coroutine_handle<>> pending;
    bool running = false;

    static DecodeResumeQueue& Shared() {
        static auto* queue = new DecodeResumeQueue();
        return *queue;
    }

    static VOID CALLBACK DrainCallback(PTP_CALLBACK_INSTANCE, PVOID) noexcept {
        auto& q = Shared();
        for (;;) {
            std::coroutine_handle<> next{};
            {
                std::lock_guard held(q.lock);
                if (q.pending.empty()) {
                    q.running = false;
                    return;
                }
                next = q.pending.front();
                q.pending.pop_front();
            }
            if (next) {
                try {
                    next.resume();
                } catch (...) {
                }
            }
        }
    }

    static void Post(std::coroutine_handle<> h) noexcept {
        if (!h) return;
        auto& q = Shared();
        bool submit = false;
        {
            std::lock_guard held(q.lock);
            q.pending.push_back(h);
            if (!q.running) {
                q.running = true;
                submit = true;
            }
        }
        if (submit) {
            if (!TrySubmitThreadpoolCallback(DrainCallback, nullptr, nullptr)) {
                DrainCallback(nullptr, nullptr);
            }
        }
    }
};

struct DecodeGateSignal : std::enable_shared_from_this<DecodeGateSignal> {
    struct Awaiter {
        std::shared_ptr<DecodeGateSignal> self;
        bool await_ready() const noexcept { return false; }
        bool await_suspend(std::coroutine_handle<> h) noexcept {
            // Move ownership out of the coroutine frame before publishing `h`
            // so `waitLock` is unlocked before `keep` can destroy `*this`.
            auto keep = std::move(self);
            if (!keep) return false;
            std::lock_guard held(keep->waitLock);
            if (keep->signaled) return false;
            keep->handle = h;
            return true;
        }
        void await_resume() const noexcept {}
    };

    std::mutex waitLock;
    bool signaled = false;
    std::coroutine_handle<> handle{};
    std::shared_ptr<DecodeTicket> ticket;
    std::atomic<bool> granted{false};
    bool highPriority = false;

    Awaiter Wait() noexcept { return Awaiter{shared_from_this()}; }

    void Signal() noexcept {
        std::coroutine_handle<> h{};
        {
            std::lock_guard held(waitLock);
            if (signaled) return;
            signaled = true;
            h = std::exchange(handle, nullptr);
        }
        if (h) DecodeResumeQueue::Post(h);
    }
};

struct DecodeTicket {
    std::shared_ptr<std::atomic<uint64_t>> frameGen;
    uint64_t expectedGen = 0;
    std::atomic<bool> cancelled{false};
    std::mutex gateLock;
    std::weak_ptr<DecodeGateSignal> gate;

    bool Stale() const noexcept {
        if (cancelled.load(std::memory_order_acquire)) return true;
        if (frameGen && frameGen->load(std::memory_order_acquire) != expectedGen) return true;
        return false;
    }

    void AttachGate(std::weak_ptr<DecodeGateSignal> sig) {
        std::shared_ptr<DecodeGateSignal> wake;
        {
            std::lock_guard held(gateLock);
            gate = std::move(sig);
            if (Stale()) wake = gate.lock();
        }
        if (wake) wake->Signal();
    }

    void Cancel() {
        cancelled.store(true, std::memory_order_release);
        std::shared_ptr<DecodeGateSignal> wake;
        {
            std::lock_guard held(gateLock);
            wake = gate.lock();
        }
        if (wake) wake->Signal();
    }
};

inline std::shared_ptr<DecodeTicket> MakeDecodeTicket(controls::Grid const& frame, std::shared_ptr<Scope> const& owner) {
    auto ticket = std::make_shared<DecodeTicket>();
    if (frame) {
        ticket->frameGen = FrameDecodeGen(frame);
        ticket->expectedGen = ticket->frameGen->fetch_add(1, std::memory_order_acq_rel) + 1;
    }
    if (owner) {
        if (owner->disposed || owner->silenced) {
            ticket->cancelled.store(true, std::memory_order_release);
        } else {
            std::weak_ptr<DecodeTicket> weakTicket = ticket;
            owner->OnImmediateDispose([weakTicket] {
                if (auto t = weakTicket.lock()) t->Cancel();
            });
            owner->OnDispose([weakTicket] {
                if (auto t = weakTicket.lock()) t->Cancel();
            });
        }
    }
    return ticket;
}

/// Global concurrency gate for background image reads and WIC decodes.
/// Caps active background work at `kMaxConcurrent` slots while excess requests
/// suspend on zero-handle C++20 coroutine awaiters (zero OS wait handles and
/// zero ThreadPool wait threads) and discard cancelled/superseded requests
/// before decode.
namespace DecodePool {
inline constexpr size_t kMaxConcurrent = 4;

struct State {
    std::mutex lock;
    size_t active = 0;
    std::deque<std::shared_ptr<DecodeGateSignal>> waiters;
};

inline State& Shared() {
    static auto* state = new State();
    return *state;
}

inline void ReleaseSlotLocked(State& state, std::shared_ptr<DecodeGateSignal>& next, std::vector<std::shared_ptr<DecodeGateSignal>>& cancelled) {
    auto best = state.waiters.end();
    for (auto it = state.waiters.begin(); it != state.waiters.end();) {
        auto const& sig = *it;
        if (!sig || (sig->ticket && sig->ticket->Stale())) {
            if (sig) cancelled.push_back(sig);
            it = state.waiters.erase(it);
            continue;
        }
        if (best == state.waiters.end() || (sig->highPriority && !(*best)->highPriority)) {
            best = it;
            if (sig->highPriority) break;
        }
        ++it;
    }
    if (best != state.waiters.end()) {
        next = std::move(*best);
        state.waiters.erase(best);
        next->granted.store(true, std::memory_order_release);
        return;
    }
    if (state.active > 0) --state.active;
}

inline void ReleaseSlot() {
    std::shared_ptr<DecodeGateSignal> next;
    std::vector<std::shared_ptr<DecodeGateSignal>> cancelled;
    {
        auto& state = Shared();
        std::lock_guard held(state.lock);
        ReleaseSlotLocked(state, next, cancelled);
    }
    if (next) next->Signal();
    for (auto const& c : cancelled)
        if (c) c->Signal();
}

struct SlotGuard {
    bool held = false;
    SlotGuard() = default;
    explicit SlotGuard(bool acquired) : held(acquired) {}
    SlotGuard(SlotGuard&& other) noexcept : held(other.held) { other.held = false; }
    SlotGuard& operator=(SlotGuard&& other) noexcept {
        if (this != &other) {
            Release();
            held = other.held;
            other.held = false;
        }
        return *this;
    }
    SlotGuard(SlotGuard const&) = delete;
    SlotGuard& operator=(SlotGuard const&) = delete;
    ~SlotGuard() { Release(); }

    void Release() {
        if (!held) return;
        held = false;
        ReleaseSlot();
    }
};

struct AcquireResult {
    bool ok = false;
    std::shared_ptr<DecodeGateSignal> wait;
};

inline AcquireResult TryAcquireOrQueue(std::shared_ptr<DecodeTicket> const& ticket, bool highPriority) {
    if (ticket && ticket->Stale()) return {false, nullptr};
    auto& state = Shared();
    std::shared_ptr<DecodeGateSignal> sig;
    {
        std::lock_guard held(state.lock);
        if (state.active < kMaxConcurrent) {
            ++state.active;
            return {true, nullptr};
        }
        sig = std::make_shared<DecodeGateSignal>();
        sig->ticket = ticket;
        sig->highPriority = highPriority;
        state.waiters.push_back(sig);
    }
    if (ticket) ticket->AttachGate(sig);
    return {true, std::move(sig)};
}

inline bool FinishAcquire(std::shared_ptr<DecodeGateSignal> const& sig, std::shared_ptr<DecodeTicket> const& ticket) {
    if (!sig) return false;
    std::shared_ptr<DecodeGateSignal> next;
    std::vector<std::shared_ptr<DecodeGateSignal>> cancelled;
    bool ok = false;
    {
        auto& state = Shared();
        std::lock_guard held(state.lock);
        if (sig->granted.load(std::memory_order_acquire)) {
            if (ticket && ticket->Stale()) {
                ReleaseSlotLocked(state, next, cancelled);
            } else {
                ok = true;
            }
        } else {
            std::erase(state.waiters, sig);
        }
    }
    if (next) next->Signal();
    for (auto const& c : cancelled)
        if (c) c->Signal();
    return ok;
}

inline void AbandonWait(std::shared_ptr<DecodeGateSignal> const& sig) {
    if (!sig) return;
    std::shared_ptr<DecodeGateSignal> next;
    std::vector<std::shared_ptr<DecodeGateSignal>> cancelled;
    {
        auto& state = Shared();
        std::lock_guard held(state.lock);
        if (sig->granted.load(std::memory_order_acquire)) {
            ReleaseSlotLocked(state, next, cancelled);
        } else {
            std::erase(state.waiters, sig);
        }
    }
    if (next) next->Signal();
    for (auto const& c : cancelled)
        if (c) c->Signal();
}

struct WaitGuard {
    std::shared_ptr<DecodeGateSignal> sig;
    bool settled = false;
    ~WaitGuard() {
        if (!settled && sig) AbandonWait(sig);
    }
    bool Finish(std::shared_ptr<DecodeTicket> const& ticket) {
        if (settled || !sig) return false;
        settled = true;
        return FinishAcquire(sig, ticket);
    }
    void Abandon() {
        if (settled || !sig) return;
        settled = true;
        AbandonWait(sig);
    }
};
}  // namespace DecodePool

inline void ReleasePictureSources(controls::Grid const& frame) {
    if (!frame) return;
    for (auto child : frame.Children()) {
        if (auto img = child.try_as<controls::Image>()) img.Source(nullptr);
    }
}

inline void ClearPictureFrame(controls::Grid const& frame) {
    BumpFrameDecodeGen(frame);
    StopAnimatedWebp(frame);
    SetPresentedPicture(frame, false);
    DisposePlaceholder(frame);
    ReleasePictureSources(frame);
    frame.Children().Clear();
}

/// Atomically swap `frame`'s content once the replacement element is ready so
/// switching sources never flashes an empty frame in between.
inline void ReplaceFrame(controls::Grid const& frame, xaml::UIElement const& next, bool fadeIn = false, bool keepAnimatedWebp = false) {
    if (!keepAnimatedWebp) StopAnimatedWebp(frame);
    DisposePlaceholder(frame);
    ReleasePictureSources(frame);
    frame.Children().Clear();
    frame.Children().Append(next);
    SetPresentedPicture(frame, true);
    if (fadeIn) FadeInVisual(next);
}

inline void ApplySdrImageProps(controls::Image const& image, PictureProps const& props) {
    std::string_view fit = props.fit ? props.fit : "contain";
    bool framed = props.fills || (props.width && props.height);
    image.Stretch(!framed || fit == "contain" ? media::Stretch::Uniform
        : fit == "cover" ? media::Stretch::UniformToFill
        : media::Stretch::Fill);
    if (framed) {
        image.HorizontalAlignment(xaml::HorizontalAlignment::Center);
        image.VerticalAlignment(xaml::VerticalAlignment::Center);
    } else {
        if (props.width) image.Width(*props.width);
        if (props.height) image.Height(*props.height);
        image.HorizontalAlignment(xaml::HorizontalAlignment::Left);
        image.VerticalAlignment(xaml::VerticalAlignment::Top);
    }
}

inline controls::Image MakeSdrImage(PictureProps const& props, TextFn const& name) {
    controls::Image image;
    ApplySdrImageProps(image, props);
    if (name) BindName(image, name);
    else xaml::Automation::AutomationProperties::SetAccessibilityView(image, xaml::Automation::Peers::AccessibilityView::Raw);
    return image;
}

inline bool OwnerEnded(std::shared_ptr<Scope> const& owner) {
    return owner && (owner->disposed || owner->silenced);
}

/// Update an already-presented `controls::Image` source in place when no
/// fade-in is requested, avoiding tearing down and reattaching the XAML element.
inline void PresentImageSource(controls::Grid const& frame, media::ImageSource const& source, PictureProps const& props, TextFn const& name,
    bool keepAnimatedWebp = false, std::shared_ptr<Scope> const& owner = nullptr) {
    if (!keepAnimatedWebp) StopAnimatedWebp(frame);
    if (!props.fadeIn && HasPresentedPicture(frame) && frame.Children().Size() == 1) {
        if (auto existing = frame.Children().GetAt(0).try_as<controls::Image>()) {
            DisposePlaceholder(frame);
            ApplySdrImageProps(existing, props);
            existing.Source(source);
            SetPresentedPicture(frame, true);
            return;
        }
    }
    controls::Image image{nullptr};
    if (Reactive::current) {
        image = MakeSdrImage(props, name);
    } else if (owner && !OwnerEnded(owner)) {
        owner->Run([&] { image = MakeSdrImage(props, name); });
    } else {
        image = controls::Image();
        ApplySdrImageProps(image, props);
        if (name) {
            auto text = Reactive::Untrack([&] { return name(); });
            xaml::Automation::AutomationProperties::SetName(image, text);
        } else {
            xaml::Automation::AutomationProperties::SetAccessibilityView(image, xaml::Automation::Peers::AccessibilityView::Raw);
        }
    }
    image.Source(source);
    ReplaceFrame(frame, image, props.fadeIn, keepAnimatedWebp);
}

inline PictureProps DecodePropsFor(PictureProps const& props) {
    PictureProps decode = props;
    if (!props.width && !props.height && props.measuredWidth && props.measuredHeight) {
        decode.width = props.measuredWidth;
        decode.height = props.measuredHeight;
        return decode;
    }
    if (!props.fixed && props.decodeMax) {
        decode.width.reset();
        decode.height.reset();
    }
    return decode;
}

/// Populate `measuredWidth`/`measuredHeight` from `frame` (or its immediate
/// `FrameworkElement` parent) for static, non-cover layout-sized frames (such
/// as `aspect` cards) so background decoding and `DecodedCache` target exact
/// 1:1 physical pixels instead of over-decoding to `decodeMax` or `fallbackMaxDip`.
inline void ApplyMeasuredDecodeBounds(PictureProps& props, controls::Grid const& frame) {
    if (!frame || props.fixed || props.animate || props.covers || !props.fills || props.width || props.height) return;
    double mw = frame.ActualWidth();
    double mh = frame.ActualHeight();
    if (mw <= 0.0 || mh <= 0.0) {
        if (auto parent = frame.Parent().try_as<xaml::FrameworkElement>()) {
            if (mw <= 0.0) mw = parent.ActualWidth();
            if (mh <= 0.0) mh = parent.ActualHeight();
        }
    }
    if (mw > 0.0 && mh > 0.0) {
        if (props.decodeMax) {
            mw = (std::min)(mw, *props.decodeMax);
            mh = (std::min)(mh, *props.decodeMax);
        }
        props.measuredWidth = mw;
        props.measuredHeight = mh;
    }
}

/// Returns true when `bytes` is a GIF87a/GIF89a stream containing at least two image frames.
inline bool IsAnimatedGif(std::vector<uint8_t> const& bytes) {
    size_t const n = bytes.size();
    if (n < 14) return false;
    bool const gif87 = bytes[0] == 'G' && bytes[1] == 'I' && bytes[2] == 'F'
        && bytes[3] == '8' && bytes[4] == '7' && bytes[5] == 'a';
    bool const gif89 = bytes[0] == 'G' && bytes[1] == 'I' && bytes[2] == 'F'
        && bytes[3] == '8' && bytes[4] == '9' && bytes[5] == 'a';
    if (!gif87 && !gif89) return false;
    size_t pos = 13;
    if (bytes[10] & 0x80) {
        size_t const gct = size_t{3} * (size_t{1} << ((bytes[10] & 0x07) + 1));
        if (pos + gct > n) return false;
        pos += gct;
    }
    int frames = 0;
    while (pos < n) {
        uint8_t const intro = bytes[pos++];
        if (intro == 0x3B) break;
        if (intro == 0x21) {
            if (pos >= n) return false;
            ++pos;
            while (pos < n) {
                uint8_t const len = bytes[pos++];
                if (len == 0) break;
                if (pos + len > n) return false;
                pos += len;
            }
        } else if (intro == 0x2C) {
            if (++frames >= 2) return true;
            if (pos + 9 > n) return false;
            uint8_t const packed = bytes[pos + 8];
            pos += 9;
            if (packed & 0x80) {
                size_t const lct = size_t{3} * (size_t{1} << ((packed & 0x07) + 1));
                if (pos + lct > n) return false;
                pos += lct;
            }
            if (pos >= n) return false;
            ++pos;
            while (pos < n) {
                uint8_t const len = bytes[pos++];
                if (len == 0) break;
                if (pos + len > n) return false;
                pos += len;
            }
        } else {
            break;
        }
    }
    return false;
}

/// UI-thread LRU cache of decoded `SoftwareBitmapSource` objects keyed by
/// `(source, pixel_w, pixel_h, fit, blur_bucket, saturation_bucket)`.
/// Sharing a `SoftwareBitmapSource` across `controls::Image` instances on the
/// UI thread avoids both CPU re-decoding and duplicate GPU texture uploads.
namespace DecodedCache {
inline constexpr size_t kMaxBytes = 1024u << 10;
inline constexpr size_t kMaxSingleEntryBytes = 768u << 10;

struct Key {
    std::wstring source;
    int32_t width = 0;
    int32_t height = 0;
    uint8_t fit = 0;
    uint8_t sizeMode = 0;
    int32_t blur = 0;
    int32_t saturation = 100;
    bool operator==(Key const&) const = default;
};

struct KeyHash {
    size_t operator()(Key const& k) const noexcept {
        size_t h = std::hash<std::wstring>{}(k.source);
        auto mix = [&](size_t v) { h ^= v + 0x9e3779b97f4a7c15ULL + (h << 6) + (h >> 2); };
        mix(static_cast<size_t>(k.width));
        mix(static_cast<size_t>(k.height));
        mix(static_cast<size_t>(k.fit));
        mix(static_cast<size_t>(k.sizeMode));
        mix(static_cast<size_t>(k.blur));
        mix(static_cast<size_t>(k.saturation));
        return h;
    }
};

struct Entry {
    Key key;
    media::Imaging::SoftwareBitmapSource source{nullptr};
    size_t bytes = 0;
};

struct Store {
    std::list<Entry> lru;
    std::unordered_map<Key, std::list<Entry>::iterator, KeyHash> index;
    size_t totalBytes = 0;
};

inline void Trim(size_t targetBytes = 0);

inline Store& State() {
    static auto* store = [] {
        auto* s = new Store();
        DeferredDispose::RegisterIdleTrimHook([] { Trim(256u << 10); });
        return s;
    }();
    return *store;
}

inline bool CacheableSource(std::wstring const& key) {
    return key.starts_with(L"url:") || key.starts_with(L"served:") || key.starts_with(L"resource:");
}

inline std::optional<Key> KeyFor(PictureProps const& props) {
    if (props.saturation || !CacheableSource(props.cacheKey)) return std::nullopt;
    auto shown = DecodePropsFor(props);
    double scale = (std::max)(shown.scale, 1.0);
    auto cap = [&](std::optional<double> side) -> int32_t {
        std::optional<double> dip;
        if (side && shown.decodeMax) dip = (std::min)(*side, *shown.decodeMax);
        else dip = side ? side : shown.decodeMax;
        if (!dip || *dip <= 0.0) return 0;
        return static_cast<int32_t>((std::min)(std::ceil(*dip * scale), 16384.0));
    };
    std::string_view fit = shown.fit ? shown.fit : "contain";
    uint8_t fitCode = fit == "cover" ? 1 : fit == "fill" ? 2 : 0;
    int32_t blurBucket = shown.blur >= 4.0
        ? static_cast<int32_t>(std::lround(shown.blur * 2.0))
        : (shown.blurDownsample >= 16.0 ? -static_cast<int32_t>(std::lround(shown.blurDownsample * 2.0)) : 0);
    int32_t satBucket = shown.staticSaturation
        ? static_cast<int32_t>(std::lround((std::clamp)(*shown.staticSaturation, 0.0, 1.0) * 100.0))
        : 100;
    int32_t wPx = cap(shown.width), hPx = cap(shown.height);
    uint8_t sizeMode = 0;
    if (wPx == 0 && hPx == 0 && shown.blur < 4.0 && !HighBlurDownsample(shown) && shown.fallbackMaxDip > 0.0) {
        wPx = static_cast<int32_t>((std::min)(std::ceil(shown.fallbackMaxDip * scale), 16384.0));
        sizeMode = 1;
    }
    return Key{props.cacheKey, wPx, hPx, fitCode, sizeMode, blurBucket, satBucket};
}

inline void Clear() {
    auto& store = State();
    store.index.clear();
    store.lru.clear();
    store.totalBytes = 0;
}

inline void Trim(size_t targetBytes) {
    auto& store = State();
    while (store.totalBytes > targetBytes && !store.lru.empty()) {
        auto oldest = store.lru.begin();
        store.totalBytes -= oldest->bytes;
        store.index.erase(oldest->key);
        store.lru.pop_front();
    }
}

inline media::Imaging::SoftwareBitmapSource Find(PictureProps const& props) {
    auto key = KeyFor(props);
    if (!key) return nullptr;
    auto& store = State();
    auto found = store.index.find(*key);
    if (found == store.index.end()) return nullptr;
    store.lru.splice(store.lru.end(), store.lru, found->second);
    return found->second->source;
}

inline void Keep(PictureProps const& props, media::Imaging::SoftwareBitmapSource const& source, int32_t pw, int32_t ph) {
    if (!source || pw <= 0 || ph <= 0) return;
    size_t bytes = static_cast<size_t>(pw) * static_cast<size_t>(ph) * 4;
    if (bytes == 0 || bytes > kMaxSingleEntryBytes) return;
    auto key = KeyFor(props);
    if (!key) return;
    auto& store = State();
    if (auto found = store.index.find(*key); found != store.index.end()) {
        store.totalBytes -= found->second->bytes;
        found->second->source = source;
        found->second->bytes = bytes;
        store.totalBytes += bytes;
        store.lru.splice(store.lru.end(), store.lru, found->second);
    } else {
        store.lru.push_back(Entry{*key, source, bytes});
        auto inserted = std::prev(store.lru.end());
        store.index.emplace(inserted->key, inserted);
        store.totalBytes += bytes;
    }
    while (store.totalBytes > kMaxBytes && !store.lru.empty()) {
        auto oldest = store.lru.begin();
        store.totalBytes -= oldest->bytes;
        store.index.erase(oldest->key);
        store.lru.pop_front();
    }
}
}  // namespace DecodedCache

/// Lightweight header dimension sniff for PNG/JPEG/WebP so `LoadPicture` only
/// applies `DecodePixelWidth`/`DecodePixelHeight` to downscale oversized images
/// and never upscales small artwork.
inline std::optional<std::pair<uint32_t, uint32_t>> SniffImageDimensions(std::vector<uint8_t> const& bytes) {
    size_t const n = bytes.size();
    if (n >= 24 && bytes[0] == 0x89 && bytes[1] == 'P' && bytes[2] == 'N' && bytes[3] == 'G'
        && bytes[12] == 'I' && bytes[13] == 'H' && bytes[14] == 'D' && bytes[15] == 'R') {
        uint32_t w = (uint32_t(bytes[16]) << 24) | (uint32_t(bytes[17]) << 16) | (uint32_t(bytes[18]) << 8) | bytes[19];
        uint32_t h = (uint32_t(bytes[20]) << 24) | (uint32_t(bytes[21]) << 16) | (uint32_t(bytes[22]) << 8) | bytes[23];
        if (w > 0 && h > 0) return std::pair{w, h};
    }
    if (n >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8) {
        size_t pos = 2;
        while (pos + 4 <= n) {
            while (pos < n && bytes[pos] != 0xFF) ++pos;
            while (pos < n && bytes[pos] == 0xFF) ++pos;
            if (pos >= n) break;
            uint8_t marker = bytes[pos++];
            if (marker == 0xD8 || marker == 0xD9 || marker == 0x01 || (marker >= 0xD0 && marker <= 0xD7)) continue;
            if (pos + 2 > n) break;
            uint16_t segLen = (uint16_t(bytes[pos]) << 8) | bytes[pos + 1];
            if (segLen < 2 || pos + segLen > n) break;
            if ((marker >= 0xC0 && marker <= 0xC3) || (marker >= 0xC5 && marker <= 0xC7)
                || (marker >= 0xC9 && marker <= 0xCB) || (marker >= 0xCD && marker <= 0xCF)) {
                if (pos + 7 <= n) {
                    uint32_t h = (uint32_t(bytes[pos + 3]) << 8) | bytes[pos + 4];
                    uint32_t w = (uint32_t(bytes[pos + 5]) << 8) | bytes[pos + 6];
                    if (w > 0 && h > 0) return std::pair{w, h};
                }
                break;
            }
            pos += segLen;
        }
    }
    if (n >= 30 && std::memcmp(bytes.data(), "RIFF", 4) == 0 && std::memcmp(bytes.data() + 8, "WEBP", 4) == 0) {
        if (std::memcmp(bytes.data() + 12, "VP8X", 4) == 0) {
            uint32_t w = 1u + (uint32_t(bytes[24]) | (uint32_t(bytes[25]) << 8) | (uint32_t(bytes[26]) << 16));
            uint32_t h = 1u + (uint32_t(bytes[27]) | (uint32_t(bytes[28]) << 8) | (uint32_t(bytes[29]) << 16));
            if (w > 0 && h > 0) return std::pair{w, h};
        } else if (std::memcmp(bytes.data() + 12, "VP8 ", 4) == 0 && bytes[23] == 0x9D && bytes[24] == 0x01 && bytes[25] == 0x2A) {
            uint32_t w = (uint32_t(bytes[26]) | (uint32_t(bytes[27]) << 8)) & 0x3FFFu;
            uint32_t h = (uint32_t(bytes[28]) | (uint32_t(bytes[29]) << 8)) & 0x3FFFu;
            if (w > 0 && h > 0) return std::pair{w, h};
        } else if (std::memcmp(bytes.data() + 12, "VP8L", 4) == 0 && bytes[20] == 0x2F) {
            uint32_t bits = uint32_t(bytes[21]) | (uint32_t(bytes[22]) << 8) | (uint32_t(bytes[23]) << 16) | (uint32_t(bytes[24]) << 24);
            uint32_t w = (bits & 0x3FFFu) + 1u;
            uint32_t h = ((bits >> 14) & 0x3FFFu) + 1u;
            if (w > 0 && h > 0) return std::pair{w, h};
        }
    }
    return std::nullopt;
}

/// Decode `bytes` into `bitmap` on the UI thread, then replace `frame`'s child
/// only once the bitmap has loaded and `owner` is still active.
inline winrt::fire_and_forget LoadPicture(winrt::weak_ref<controls::Grid> weakFrame, std::shared_ptr<std::vector<uint8_t>> bytes, std::string name,
    PictureProps props, TextFn label, std::shared_ptr<Scope> owner, std::shared_ptr<DecodeTicket> ticket = nullptr) {
    if (OwnerEnded(owner) || (ticket && ticket->Stale())) co_return;
    try {
        media::Imaging::BitmapImage bitmap;
        if (Reduced()) bitmap.AutoPlay(false);
        if (!IsAnimatedGif(*bytes)) {
            double scale = (std::max)(props.scale, 1.0);
            std::optional<double> dipW = props.width;
            std::optional<double> dipH = props.height;
            if (!dipW && !dipH) {
                if (auto f = weakFrame.get()) {
                    if (f.ActualWidth() > 0) dipW = f.ActualWidth();
                    if (f.ActualHeight() > 0) dipH = f.ActualHeight();
                    if (!dipW && !dipH) {
                        if (auto parent = f.Parent().try_as<xaml::FrameworkElement>()) {
                            if (parent.ActualWidth() > 0) dipW = parent.ActualWidth();
                            if (parent.ActualHeight() > 0) dipH = parent.ActualHeight();
                        }
                    }
                }
            }
            if (props.decodeMax) {
                if (dipW) dipW = (std::min)(*dipW, *props.decodeMax);
                if (dipH) dipH = (std::min)(*dipH, *props.decodeMax);
                if (!dipW && !dipH) {
                    dipW = *props.decodeMax;
                    dipH = *props.decodeMax;
                }
            }
            bool trulyUnmeasured = !dipW && !dipH;
            double fallbackCap = props.fallbackMaxDip > 0.0 ? props.fallbackMaxDip : 960.0;
            if (trulyUnmeasured) dipW = fallbackCap;
            auto natural = SniffImageDimensions(*bytes);
            auto capDecodePx = [&](double& pxW, double& pxH) {
                double maxSide = (std::max)(pxW, pxH);
                if (maxSide > kMaxDecodeSidePx) {
                    double factor = kMaxDecodeSidePx / maxSide;
                    pxW = (std::max)(1.0, std::floor(pxW * factor));
                    pxH = (std::max)(1.0, std::floor(pxH * factor));
                }
                if (props.windowPhysW > 0.0 && props.windowPhysH > 0.0) {
                    double maxArea = props.windowPhysW * props.windowPhysH;
                    double curArea = pxW * pxH;
                    if (curArea > maxArea && curArea > 0.0) {
                        double factor = std::sqrt(maxArea / curArea);
                        pxW = (std::max)(1.0, std::floor(pxW * factor));
                        pxH = (std::max)(1.0, std::floor(pxH * factor));
                    }
                }
            };
            auto clampPx = [](double v) -> int32_t {
                return static_cast<int32_t>((std::clamp)(std::lround(v), 1L, static_cast<long>(kMaxDecodeSidePx)));
            };
            std::string_view fit = props.fit ? props.fit : "contain";
            if (natural) {
                double srcW = static_cast<double>(natural->first);
                double srcH = static_cast<double>(natural->second);
                double targetW = srcW, targetH = srcH;
                if (dipW && dipH && fit == "fill") {
                    targetW = (std::min)(srcW, std::ceil(*dipW * scale));
                    targetH = (std::min)(srcH, std::ceil(*dipH * scale));
                } else if (dipW || dipH) {
                    double fx = dipW ? ((*dipW * scale) / srcW) : 0.0;
                    double fy = dipH ? ((*dipH * scale) / srcH) : 0.0;
                    double factor = (dipW && dipH) ? (fit == "cover" ? (std::max)(fx, fy) : (std::min)(fx, fy))
                        : (dipW ? fx : fy);
                    if (factor > 0.0 && factor < 1.0) {
                        targetW = (std::max)(1.0, std::ceil(srcW * factor));
                        targetH = (std::max)(1.0, std::ceil(srcH * factor));
                    }
                }
                capDecodePx(targetW, targetH);
                // Strictly downsample only: never upscale small artwork beyond its native pixels.
                targetW = (std::min)(targetW, srcW);
                targetH = (std::min)(targetH, srcH);
                if (targetW < srcW || targetH < srcH) {
                    bitmap.DecodePixelType(media::Imaging::DecodePixelType::Physical);
                    if (fit == "fill") {
                        bitmap.DecodePixelWidth(clampPx(targetW));
                        bitmap.DecodePixelHeight(clampPx(targetH));
                    } else if (targetW >= targetH) {
                        bitmap.DecodePixelWidth(clampPx(targetW));
                    } else {
                        bitmap.DecodePixelHeight(clampPx(targetH));
                    }
                }
            } else if (dipW || dipH || trulyUnmeasured) {
                double maxDip = dipW && dipH ? (std::max)(*dipW, *dipH) : (dipW ? *dipW : (dipH ? *dipH : fallbackCap));
                double maxPx = (std::min)(std::ceil(maxDip * scale), kMaxDecodeSidePx);
                bitmap.DecodePixelType(media::Imaging::DecodePixelType::Physical);
                if (dipW && (!dipH || *dipW >= *dipH)) bitmap.DecodePixelWidth(clampPx(maxPx));
                else bitmap.DecodePixelHeight(clampPx(maxPx));
            }
        }
        winrt::Windows::Storage::Streams::InMemoryRandomAccessStream stream;
        winrt::Windows::Storage::Streams::DataWriter writer(stream);
        writer.WriteBytes(*bytes);
        co_await writer.StoreAsync();
        writer.DetachStream();
        stream.Seek(0);
        co_await bitmap.SetSourceAsync(stream);
        auto frame = weakFrame.get();
        if (!frame || OwnerEnded(owner) || (ticket && ticket->Stale())) co_return;
        PresentImageSource(frame, bitmap, props, label, false, owner);
    } catch (winrt::hresult_error const& error) {
        Report("image " + name + ": " + Utf8(error.message()));
        if (auto f = weakFrame.get(); f && !OwnerEnded(owner) && (!ticket || !ticket->Stale())) ClearPictureFrame(f);
    }
}

/// 3-pass separable box blur directly on a downsampled premultiplied BGRA8 `SoftwareBitmap`.
inline void BoxBlurBitmap(winrt::Windows::Graphics::Imaging::SoftwareBitmap const& bitmap, PictureProps const& shown) {
    if (!bitmap || shown.blur < 4.0) return;
    int32_t pw = bitmap.PixelWidth(), ph = bitmap.PixelHeight();
    if (pw <= 1 || ph <= 1) return;
    double sigma = 0.0;
    if (shown.width && *shown.width > 0 && shown.height && *shown.height > 0)
        sigma = shown.blur * (std::max)(pw / *shown.width, ph / *shown.height);
    else if (shown.width && *shown.width > 0)
        sigma = shown.blur * (pw / *shown.width);
    else if (shown.height && *shown.height > 0)
        sigma = shown.blur * (ph / *shown.height);
    else {
        double longer = static_cast<double>((std::max)(pw, ph));
        sigma = (std::clamp)(shown.blur * (longer / 960.0), 1.0, (std::max)(1.0, longer * 0.25));
    }
    int radius = static_cast<int>((std::clamp)(std::lround(sigma), 1L, static_cast<long>((std::max)(1, (std::min)(pw, ph)))));
    auto buffer = bitmap.LockBuffer(winrt::Windows::Graphics::Imaging::BitmapBufferAccessMode::ReadWrite);
    auto plane = buffer.GetPlaneDescription(0);
    auto ref = buffer.CreateReference();
    auto access = ref.try_as<IBernMemoryBufferByteAccess>();
    uint8_t* raw = nullptr;
    uint32_t cap = 0;
    if (!access || FAILED(access->GetBuffer(&raw, &cap)) || !raw) return;
    size_t needed = static_cast<size_t>(plane.StartIndex) + static_cast<size_t>(ph - 1) * static_cast<size_t>(plane.Stride) + static_cast<size_t>(pw) * 4;
    if (cap < needed) return;
    uint8_t* base = raw + plane.StartIndex;
    int32_t stride = plane.Stride;
    std::vector<uint8_t> tmp(static_cast<size_t>(pw) * static_cast<size_t>(ph) * 4);
    int32_t win = radius * 2 + 1;
    for (int pass = 0; pass < 3; ++pass) {
        for (int32_t y = 0; y < ph; ++y) {
            uint8_t const* row = base + static_cast<size_t>(y) * stride;
            uint8_t* dst = tmp.data() + static_cast<size_t>(y) * pw * 4;
            int32_t acc[4]{};
            for (int32_t k = -radius; k <= radius; ++k) {
                int32_t sx = (std::clamp)(k, 0, pw - 1) * 4;
                for (int c = 0; c < 4; ++c) acc[c] += row[sx + c];
            }
            for (int32_t x = 0; x < pw; ++x) {
                for (int c = 0; c < 4; ++c) dst[x * 4 + c] = static_cast<uint8_t>((acc[c] + win / 2) / win);
                int32_t rem = (std::clamp)(x - radius, 0, pw - 1) * 4;
                int32_t add = (std::clamp)(x + radius + 1, 0, pw - 1) * 4;
                for (int c = 0; c < 4; ++c) acc[c] += row[add + c] - row[rem + c];
            }
        }
        for (int32_t x = 0; x < pw; ++x) {
            int32_t acc[4]{};
            for (int32_t k = -radius; k <= radius; ++k) {
                int32_t sy = (std::clamp)(k, 0, ph - 1);
                uint8_t const* p = tmp.data() + (static_cast<size_t>(sy) * pw + x) * 4;
                for (int c = 0; c < 4; ++c) acc[c] += p[c];
            }
            for (int32_t y = 0; y < ph; ++y) {
                uint8_t* dst = base + static_cast<size_t>(y) * stride + x * 4;
                for (int c = 0; c < 4; ++c) dst[c] = static_cast<uint8_t>((acc[c] + win / 2) / win);
                int32_t rem = (std::clamp)(y - radius, 0, ph - 1);
                int32_t add = (std::clamp)(y + radius + 1, 0, ph - 1);
                uint8_t const* pRem = tmp.data() + (static_cast<size_t>(rem) * pw + x) * 4;
                uint8_t const* pAdd = tmp.data() + (static_cast<size_t>(add) * pw + x) * 4;
                for (int c = 0; c < 4; ++c) acc[c] += pAdd[c] - pRem[c];
            }
        }
    }
}

/// Apply constant saturation in place directly on a BGRA8 `SoftwareBitmap`
/// on the background decode thread (avoids a duplicate CPU buffer on the UI
/// thread when saturation is not dynamically animated).
inline void SaturateBitmapInPlace(winrt::Windows::Graphics::Imaging::SoftwareBitmap const& bitmap, double saturation) {
    if (!bitmap || saturation >= 0.999) return;
    int32_t pw = bitmap.PixelWidth(), ph = bitmap.PixelHeight();
    if (pw <= 0 || ph <= 0) return;
    auto buffer = bitmap.LockBuffer(winrt::Windows::Graphics::Imaging::BitmapBufferAccessMode::ReadWrite);
    auto plane = buffer.GetPlaneDescription(0);
    auto ref = buffer.CreateReference();
    auto access = ref.try_as<IBernMemoryBufferByteAccess>();
    uint8_t* raw = nullptr;
    uint32_t cap = 0;
    if (!access || FAILED(access->GetBuffer(&raw, &cap)) || !raw) return;
    size_t rowBytes = static_cast<size_t>(pw) * 4;
    size_t needed = static_cast<size_t>(plane.StartIndex) + static_cast<size_t>(ph - 1) * static_cast<size_t>(plane.Stride) + rowBytes;
    if (cap < needed) return;
    uint8_t* base = raw + plane.StartIndex;
    for (int32_t y = 0; y < ph; ++y) {
        uint8_t* row = base + static_cast<size_t>(y) * static_cast<size_t>(plane.Stride);
        ApplySaturation(row, row, rowBytes, saturation);
    }
}

/// Decode `bytes` to a premultiplied BGRA8 `SoftwareBitmap` on the caller's
/// background thread, downscaled 1:1 to `shown`'s physical display pixels.
inline winrt::Windows::Foundation::IAsyncOperation<winrt::Windows::Graphics::Imaging::SoftwareBitmap> DecodeSoftwareBitmapAsync(
    std::shared_ptr<std::vector<uint8_t>> bytes, PictureProps shown) {
    namespace imaging = winrt::Windows::Graphics::Imaging;
    winrt::Windows::Storage::Streams::InMemoryRandomAccessStream stream;
    winrt::Windows::Storage::Streams::DataWriter writer(stream);
    writer.WriteBytes(*bytes);
    co_await writer.StoreAsync();
    writer.DetachStream();
    stream.Seek(0);
    auto decoder = co_await imaging::BitmapDecoder::CreateAsync(stream);
    double width = decoder.OrientedPixelWidth(), height = decoder.OrientedPixelHeight();
    imaging::BitmapTransform transform;
    if (width > 0 && height > 0) {
        auto size = ShownSize(shown, width, height);
        double scale = (std::max)(shown.scale, 1.0);
        double targetWidth = std::ceil(size.first * scale), targetHeight = std::ceil(size.second * scale);
        if (targetWidth < 1.0 && targetHeight < 1.0 && shown.fallbackMaxDip > 0.0) {
            double fallbackPx = std::ceil(shown.fallbackMaxDip * scale);
            double maxNatural = (std::max)(width, height);
            if (maxNatural > fallbackPx) {
                double factor = fallbackPx / maxNatural;
                targetWidth = (std::max)(1.0, std::ceil(width * factor));
                targetHeight = (std::max)(1.0, std::ceil(height * factor));
            }
        }
        if (HighBlurDownsample(shown)) {
            double displayW = targetWidth >= 1.0 ? targetWidth : width;
            double displayH = targetHeight >= 1.0 ? targetHeight : height;
            double maxSide = (std::max)(displayW, displayH);
            double nyquistSide = HighBlurTargetSide(maxSide);
            if (maxSide > nyquistSide) {
                double factor = nyquistSide / maxSide;
                targetWidth = (std::max)(1.0, std::ceil(displayW * factor));
                targetHeight = (std::max)(1.0, std::ceil(displayH * factor));
            }
        } else if (shown.blur >= 4.0) {
            double displayW = targetWidth >= 1.0 ? targetWidth : width;
            double displayH = targetHeight >= 1.0 ? targetHeight : height;
            double maxSide = (std::max)(displayW, displayH);
            double blurCapPx = (std::min)(320.0 * scale, 480.0);
            if (maxSide > blurCapPx) {
                double factor = blurCapPx / maxSide;
                targetWidth = (std::max)(1.0, std::ceil(displayW * factor));
                targetHeight = (std::max)(1.0, std::ceil(displayH * factor));
            }
        }
        // Cap oversized (e.g. 4K) bitmaps to at most `kMaxDecodeSidePx` (1920 px)
        // on any side and no larger than the window's physical pixel area.
        double boundedW = targetWidth >= 1.0 ? targetWidth : width;
        double boundedH = targetHeight >= 1.0 ? targetHeight : height;
        double curMaxSide = (std::max)(boundedW, boundedH);
        if (curMaxSide > kMaxDecodeSidePx) {
            double factor = kMaxDecodeSidePx / curMaxSide;
            boundedW = (std::max)(1.0, std::floor(boundedW * factor));
            boundedH = (std::max)(1.0, std::floor(boundedH * factor));
        }
        if (shown.windowPhysW > 0.0 && shown.windowPhysH > 0.0) {
            double maxArea = shown.windowPhysW * shown.windowPhysH;
            double curArea = boundedW * boundedH;
            if (curArea > maxArea && curArea > 0.0) {
                double factor = std::sqrt(maxArea / curArea);
                boundedW = (std::max)(1.0, std::floor(boundedW * factor));
                boundedH = (std::max)(1.0, std::floor(boundedH * factor));
            }
        }
        // Strictly downsample only: never upscale small source images beyond
        // `width x height`; let the WinUI GPU compositor stretch for free.
        if (boundedW < width || boundedH < height) {
            std::string_view fit = shown.fit ? shown.fit : "contain";
            double across = (std::min)(1.0, boundedW / width);
            double down = (std::min)(1.0, boundedH / height);
            if (fit != "fill") {
                double uniform = (std::min)(across, down);
                across = uniform;
                down = uniform;
            }
            // The decoder scales before it turns the picture upright.
            if (decoder.PixelWidth() != decoder.OrientedPixelWidth()) std::swap(across, down);
            uint32_t scaledW = static_cast<uint32_t>((std::max)(1L, std::lround(decoder.PixelWidth() * across)));
            uint32_t scaledH = static_cast<uint32_t>((std::max)(1L, std::lround(decoder.PixelHeight() * down)));
            scaledW = (std::min)(scaledW, decoder.PixelWidth());
            scaledH = (std::min)(scaledH, decoder.PixelHeight());
            if (scaledW < decoder.PixelWidth() || scaledH < decoder.PixelHeight()) {
                transform.ScaledWidth(scaledW);
                transform.ScaledHeight(scaledH);
                transform.InterpolationMode(imaging::BitmapInterpolationMode::Fant);
            }
        }
    }
    auto bitmap = co_await decoder.GetSoftwareBitmapAsync(imaging::BitmapPixelFormat::Bgra8, imaging::BitmapAlphaMode::Premultiplied, transform,
        imaging::ExifOrientationMode::RespectExifOrientation, imaging::ColorManagementMode::ColorManageToSRgb);
    if (shown.blur >= 4.0) BoxBlurBitmap(bitmap, shown);
    if (shown.staticSaturation && *shown.staticSaturation < 0.999) SaturateBitmapInPlace(bitmap, *shown.staticSaturation);
    co_return bitmap;
}

/// Upload an already-decoded `SoftwareBitmap` on the UI thread and atomically
/// replace `frame`'s child once ready so switching sources never flashes blank.
inline winrt::fire_and_forget PresentSoftwareBitmap(winrt::weak_ref<controls::Grid> weakFrame, winrt::Windows::Graphics::Imaging::SoftwareBitmap pixels,
    std::string name, PictureProps props, TextFn label, std::shared_ptr<Scope> owner, std::shared_ptr<DecodeTicket> ticket = nullptr) {
    auto frame = weakFrame.get();
    if (!frame || !pixels || OwnerEnded(owner) || (ticket && ticket->Stale())) {
        pixels = nullptr;
        co_return;
    }
    try {
        int32_t pw = pixels.PixelWidth(), ph = pixels.PixelHeight();
        if (props.saturation) {
            if (pw <= 0 || ph <= 0) {
                pixels = nullptr;
                co_return;
            }
            media::Imaging::WriteableBitmap wb(pw, ph);
            pixels.CopyToBuffer(wb.PixelBuffer());
            pixels = nullptr;
            size_t len = static_cast<size_t>(pw) * static_cast<size_t>(ph) * 4;
            // Lazily hold a clean backup of original pixels only while
            // desaturated (< 1.0); once full color is restored, release the
            // backup immediately so idle images never double-hold CPU buffers.
            auto raw = std::make_shared<std::vector<uint8_t>>();
            auto sat = props.saturation;
            if (owner) {
                owner->OnDispose([raw] {
                    raw->clear();
                    raw->shrink_to_fit();
                });
            }
            auto bind = [wb, raw, sat, len] {
                Reactive::Run([wb, raw, sat, len] {
                    double s = (std::clamp)(sat->Get(), 0.0, 1.0);
                    uint8_t* dst = wb.PixelBuffer().data();
                    if (!dst) return;
                    if (s >= 0.999) {
                        if (!raw->empty()) {
                            std::memcpy(dst, raw->data(), len);
                            wb.Invalidate();
                            raw->clear();
                            raw->shrink_to_fit();
                        }
                        return;
                    }
                    if (raw->empty()) raw->assign(dst, dst + len);
                    ApplySaturation(raw->data(), dst, len, s);
                    wb.Invalidate();
                });
            };
            if (owner) owner->Run(bind);
            else bind();
            PresentImageSource(frame, wb, props, label, false, owner);
            co_return;
        }
        media::Imaging::SoftwareBitmapSource source;
        co_await source.SetBitmapAsync(pixels);
        // Release only our local reference; never force-close the bitmap while
        // WinUI's internal upload/composition threads may still hold a COM ref.
        pixels = nullptr;
        DecodedCache::Keep(props, source, pw, ph);
        frame = weakFrame.get();
        if (!frame || OwnerEnded(owner) || (ticket && ticket->Stale())) co_return;
        PresentImageSource(frame, source, props, label, false, owner);
    } catch (winrt::hresult_error const& error) {
        pixels = nullptr;
        Report("image " + name + ": " + Utf8(error.message()));
        if (auto f = weakFrame.get(); f && !OwnerEnded(owner) && (!ticket || !ticket->Stale())) ClearPictureFrame(f);
    }
}

/// Decode a picture that shows at a size that never changes (`shown`) away
/// from the UI thread, then atomically show it in `frame`. A picture larger
/// than it shows is downscaled on the background thread to match its physical
/// display pixels (1:1) using WIC Fant filtering, and reused via `DecodedCache`.
inline winrt::fire_and_forget DecodePicture(winrt::weak_ref<controls::Grid> weakFrame, std::shared_ptr<std::vector<uint8_t>> bytes, std::string name,
    PictureProps props, PictureProps shown, TextFn label, std::shared_ptr<Scope> owner = nullptr) {
    auto initialFrame = weakFrame.get();
    if (!initialFrame || OwnerEnded(owner)) co_return;
    if (auto cached = DecodedCache::Find(props)) {
        BumpFrameDecodeGen(initialFrame);
        PresentImageSource(initialFrame, cached, props, label, false, owner);
        co_return;
    }
    auto ticket = MakeDecodeTicket(initialFrame, owner);
    initialFrame = nullptr;
    namespace imaging = winrt::Windows::Graphics::Imaging;
    winrt::apartment_context ui;
    auto gate = DecodePool::TryAcquireOrQueue(ticket, props.highPriority);
    if (!gate.ok) co_return;
    if (gate.wait) {
        DecodePool::WaitGuard waitGuard{gate.wait};
        bool waited = false;
        try {
            co_await gate.wait->Wait();
            waited = true;
        } catch (...) {
            waitGuard.Abandon();
        }
        if (!waited || !waitGuard.Finish(ticket)) {
            co_await ui;
            co_return;
        }
    }
    DecodePool::SlotGuard decodeSlot{true};
    if (ticket->Stale()) {
        decodeSlot.Release();
        co_await ui;
        co_return;
    }
    co_await winrt::resume_background();
    if (ticket->Stale()) {
        decodeSlot.Release();
        co_await ui;
        co_return;
    }
    imaging::SoftwareBitmap pixels{nullptr};
    std::string failed;
    try {
        pixels = co_await DecodeSoftwareBitmapAsync(std::move(bytes), shown);
    } catch (winrt::hresult_error const& error) {
        failed = Utf8(error.message());
    }
    decodeSlot.Release();
    if (ticket->Stale()) {
        pixels = nullptr;
        co_await ui;
        co_return;
    }
    co_await ui;
    if (!pixels) {
        Report("image " + name + ": " + failed);
        if (auto f = weakFrame.get(); f && !OwnerEnded(owner) && !ticket->Stale()) ClearPictureFrame(f);
        co_return;
    }
    PresentSoftwareBitmap(std::move(weakFrame), std::move(pixels), std::move(name), std::move(props), std::move(label), std::move(owner), std::move(ticket));
}

/// Present a decoded animated WebP in `frame` using a `WriteableBitmap` driven
/// by a one-shot `DispatcherQueueTimer`.
inline bool PresentAnimatedWebp(controls::Grid const& frame, Ctx const& ctx, std::shared_ptr<AnimatedWebpBuffer> decoded,
    PictureProps const& props, TextFn const& label, std::shared_ptr<Scope> owner) {
    if (!frame || !decoded || !decoded->valid) return false;
    auto const& raw = decoded->raw;
    if (raw.width == 0 || raw.height == 0 || raw.width > 16384 || raw.height > 16384 || raw.frame_count < 2) {
        return false;
    }
    StopAnimatedWebp(frame);
    auto player = std::make_shared<AnimatedWebpPlayer>();
    player->data = std::move(decoded);
    player->weakFrame = winrt::make_weak(frame);
    player->owner = std::move(owner);
    player->saturation = props.saturation;
    player->staticSaturation = props.staticSaturation;
    player->pageShown = ctx.PeekShown();
    try {
        player->bitmap = media::Imaging::WriteableBitmap(
            static_cast<int32_t>(raw.width),
            static_cast<int32_t>(raw.height));
        if (!player->WriteFrame(0)) {
            player->Stop(false);
            return false;
        }
    } catch (winrt::hresult_error const&) {
        player->Stop(false);
        return false;
    }

    auto holder = winrt::make_self<AnimatedWebpHolder>();
    holder->player = player;
    frame.Resources().Insert(winrt::box_value(L"bern.animated_webp"), holder.as<IInspectable>());

    std::weak_ptr<AnimatedWebpPlayer> weak = player;
    player->unloadedToken = frame.Unloaded([weak](auto&&, auto&&) {
        if (auto self = weak.lock()) self->SetUnloaded(true);
    });
    player->loadedToken = frame.Loaded([weak](auto&&, auto&&) {
        if (auto self = weak.lock()) self->SetUnloaded(false);
    });
    if (player->owner) {
        player->owner->OnDispose([weak] {
            if (auto self = weak.lock()) self->Stop(true);
        });
    }
    if (ctx.shown) {
        auto bindShown = [weak, ctx] {
            Reactive::Run([weak, ctx] {
                bool shown = ctx.Shown();
                Reactive::Untrack([&] {
                    if (auto self = weak.lock()) self->SetPageShown(shown);
                    return 0;
                });
            });
        };
        if (player->owner) player->owner->Run(bindShown);
        else bindShown();
    }
    if (props.saturation) {
        auto sat = props.saturation;
        auto bind = [weak, sat] {
            Reactive::Run([weak, sat] {
                sat->Get();
                if (auto self = weak.lock()) self->WriteFrame(self->frameIndex);
            });
        };
        if (player->owner) player->owner->Run(bind);
        else bind();
    }

    PresentImageSource(frame, player->bitmap, props, label, true, player->owner);
    player->ScheduleNext();
    return true;
}

/// Decode an animated WebP away from the UI thread, then present it in `frame`.
/// Falls back to the standard SDR image path if decoding fails or has < 2 frames.
inline winrt::fire_and_forget DecodeAnimatedWebp(winrt::weak_ref<controls::Grid> weakFrame, Ctx ctx, std::shared_ptr<std::vector<uint8_t>> bytes, std::string name,
    PictureProps props, PictureProps shown, TextFn label, std::shared_ptr<Scope> owner = nullptr) {
    auto initialFrame = weakFrame.get();
    if (!initialFrame || OwnerEnded(owner)) co_return;
    auto ticket = MakeDecodeTicket(initialFrame, owner);
    initialFrame = nullptr;
    winrt::apartment_context ui;
    uint32_t maxSide = AnimatedWebpMaxSide(shown);
    auto gate = DecodePool::TryAcquireOrQueue(ticket, props.highPriority);
    if (!gate.ok) co_return;
    if (gate.wait) {
        DecodePool::WaitGuard waitGuard{gate.wait};
        bool waited = false;
        try {
            co_await gate.wait->Wait();
            waited = true;
        } catch (...) {
            waitGuard.Abandon();
        }
        if (!waited || !waitGuard.Finish(ticket)) {
            co_await ui;
            co_return;
        }
    }
    DecodePool::SlotGuard decodeSlot{true};
    if (ticket->Stale()) {
        decodeSlot.Release();
        co_await ui;
        co_return;
    }
    co_await winrt::resume_background();
    if (ticket->Stale()) {
        decodeSlot.Release();
        co_await ui;
        co_return;
    }
    auto decoded = std::make_shared<AnimatedWebpBuffer>();
    if (bern_animated_webp_decode(bytes->data(), bytes->size(), maxSide, &decoded->raw)) {
        decoded->valid = true;
    }
    decodeSlot.Release();
    co_await ui;
    auto frame = weakFrame.get();
    if (!frame || OwnerEnded(owner) || ticket->Stale()) co_return;
    if (!decoded->valid) {
        if (UsesBackgroundDecode(props)) {
            DecodePicture(std::move(weakFrame), std::move(bytes), std::move(name), std::move(props), std::move(shown), std::move(label), std::move(owner));
        } else {
            LoadPicture(std::move(weakFrame), std::move(bytes), std::move(name), std::move(props), std::move(label), std::move(owner), std::move(ticket));
        }
        co_return;
    }
    if (!PresentAnimatedWebp(frame, ctx, std::move(decoded), props, label, std::move(owner))) {
        ClearPictureFrame(frame);
    }
}

/// Show an SDR picture in `frame`, keeping any previous picture visible until
/// the decoded bitmap is ready.
inline void ShowSdr(controls::Grid const& frame, Ctx const& ctx, PictureProps const& props, std::shared_ptr<std::vector<uint8_t>> bytes, TextFn const& name,
    std::shared_ptr<Scope> owner = nullptr) {
    if (bytes->empty()) {
        ClearPictureFrame(frame);
        frame.Children().Append(MakeSdrImage(props, name));
        return;
    }
    if (!owner) owner = LaterScope();
    PictureProps live = props;
    ApplyMeasuredDecodeBounds(live, frame);
    bool const animatedWebp = props.blur < 4.0 && bern_animated_webp_is(bytes->data(), bytes->size());
    if (animatedWebp) {
        DecodeAnimatedWebp(winrt::make_weak(frame), ctx, std::move(bytes), live.source, live, DecodePropsFor(live), name, std::move(owner));
        return;
    }
    bool const animatedGif = !live.saturation && !live.staticSaturation && live.blur < 4.0 && IsAnimatedGif(*bytes);
    if (!animatedGif && UsesBackgroundDecode(live)) {
        DecodePicture(winrt::make_weak(frame), std::move(bytes), live.source, live, DecodePropsFor(live), name, std::move(owner));
    } else {
        auto ticket = MakeDecodeTicket(frame, owner);
        LoadPicture(winrt::make_weak(frame), std::move(bytes), live.source, live, name, std::move(owner), std::move(ticket));
    }
}

// ---------------------------------------------------------------------------
// HDR pictures. XAML's Image shows SDR only, so a PQ or HLG PNG or a JPEG
// with a gain map is decoded by Rust (`bern_picture_decode`) and drawn by
// Direct2D into an scRGB swap chain in a SwapChainPanel, which the system
// compositor shows in HDR. Light is fitted to the display: SDR white at the
// user's SDR brightness, highlights tone mapped to the display's peak, and
// on an SDR display a gain map gives the SDR picture its author made.

namespace Hdr {

using SwapChainPanelNative = std::conditional_t<kWinUI, IBernWinUISwapChainPanelNative, IBernIslandsSwapChainPanelNative>;

/// What a display shows: whether it is in HDR, its SDR white and its peak
/// in nits.
struct Display {
    bool hdr = false;
    float sdrWhite = 80;
    float peak = 80;
    bool operator==(Display const&) const = default;
    /// Peak over SDR white: how much brighter than white it can show.
    float Headroom() const { return hdr ? (std::max)(1.0f, peak / sdrWhite) : 1.0f; }
};

/// The display `hwnd` is on, as DXGI and the display configuration
/// report it now.
inline Display QueryDisplay(HWND hwnd) {
    Display display;
    HMONITOR monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
    winrt::com_ptr<IDXGIFactory1> factory;
    if (FAILED(CreateDXGIFactory1(IID_PPV_ARGS(factory.put())))) return display;
    for (UINT a = 0;; ++a) {
        winrt::com_ptr<IDXGIAdapter1> adapter;
        if (factory->EnumAdapters1(a, adapter.put()) != S_OK) break;
        for (UINT o = 0;; ++o) {
            winrt::com_ptr<IDXGIOutput> output;
            if (adapter->EnumOutputs(o, output.put()) != S_OK) break;
            auto output6 = output.try_as<IDXGIOutput6>();
            DXGI_OUTPUT_DESC1 desc{};
            if (!output6 || FAILED(output6->GetDesc1(&desc)) || desc.Monitor != monitor) continue;
            display.hdr = desc.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
            if (display.hdr) display.peak = desc.MaxLuminance > 0 ? desc.MaxLuminance : 1000.0f;
        }
    }
    if (!display.hdr) return display;
    // The SDR brightness the user chose for this display.
    MONITORINFOEXW info{};
    info.cbSize = sizeof(info);
    GetMonitorInfoW(monitor, &info);
    UINT32 paths = 0, modes = 0;
    if (GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &paths, &modes) != ERROR_SUCCESS) return display;
    std::vector<DISPLAYCONFIG_PATH_INFO> pathInfo(paths);
    std::vector<DISPLAYCONFIG_MODE_INFO> modeInfo(modes);
    if (QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &paths, pathInfo.data(), &modes, modeInfo.data(), nullptr) != ERROR_SUCCESS)
        return display;
    for (UINT32 i = 0; i < paths; ++i) {
        DISPLAYCONFIG_SOURCE_DEVICE_NAME source{};
        source.header = {DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, sizeof(source), pathInfo[i].sourceInfo.adapterId, pathInfo[i].sourceInfo.id};
        if (DisplayConfigGetDeviceInfo(&source.header) != ERROR_SUCCESS || wcscmp(source.viewGdiDeviceName, info.szDevice) != 0) continue;
        DISPLAYCONFIG_SDR_WHITE_LEVEL white{};
        white.header = {DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, sizeof(white), pathInfo[i].targetInfo.adapterId, pathInfo[i].targetInfo.id};
        if (DisplayConfigGetDeviceInfo(&white.header) == ERROR_SUCCESS && white.SDRWhiteLevel > 0)
            display.sdrWhite = white.SDRWhiteLevel * 80.0f / 1000.0f;
        break;
    }
    display.peak = (std::max)(display.peak, display.sdrWhite);
    return display;
}

/// The Direct3D and Direct2D devices every HDR picture draws with.
struct Gpu {
    winrt::com_ptr<ID3D11Device> d3d;
    winrt::com_ptr<IDXGIFactory2> factory;
    winrt::com_ptr<ID2D1DeviceContext> context;
};

inline std::shared_ptr<Gpu>& CurrentGpu() {
    static std::shared_ptr<Gpu> gpu;
    return gpu;
}

/// The devices, made on first use; null when Direct3D is unavailable.
inline std::shared_ptr<Gpu> GetGpu() {
    auto& gpu = CurrentGpu();
    if (gpu) return gpu;
    auto made = std::make_shared<Gpu>();
    UINT flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
    HRESULT hr = D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, flags, nullptr, 0, D3D11_SDK_VERSION, made->d3d.put(), nullptr, nullptr);
    if (FAILED(hr)) {
        made->d3d = nullptr;
        hr = D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_WARP, nullptr, flags, nullptr, 0, D3D11_SDK_VERSION, made->d3d.put(), nullptr, nullptr);
    }
    if (FAILED(hr)) return nullptr;
    auto dxgiDevice = made->d3d.as<IDXGIDevice>();
    winrt::com_ptr<IDXGIAdapter> adapter;
    if (FAILED(dxgiDevice->GetAdapter(adapter.put())) || FAILED(adapter->GetParent(IID_PPV_ARGS(made->factory.put())))) return nullptr;
    winrt::com_ptr<ID2D1Factory1> factory;
    D2D1_FACTORY_OPTIONS options{};
    if (FAILED(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, __uuidof(ID2D1Factory1), &options, factory.put_void()))) return nullptr;
    winrt::com_ptr<ID2D1Device> device;
    if (FAILED(factory->CreateDevice(dxgiDevice.get(), device.put()))) return nullptr;
    if (FAILED(device->CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE, made->context.put()))) return nullptr;
    gpu = made;
    static bool trimHookRegistered = false;
    if (!trimHookRegistered) {
        trimHookRegistered = true;
        DeferredDispose::RegisterIdleTrimHook([] {
            if (auto const& current = CurrentGpu(); current && current->d3d) {
                DeferredDispose::TrimDxgiDevice(current->d3d.get());
            }
        });
    }
    return gpu;
}

/// One HDR picture on screen.
struct View : std::enable_shared_from_this<View> {
    controls::SwapChainPanel panel;
    controls::Grid frame{nullptr};
    Ctx ctx;
    Win* win = nullptr;
    std::shared_ptr<std::vector<uint8_t>> bytes;
    PictureProps props;
    TextFn name;
    bool gainMap = false;
    std::shared_ptr<Gpu> gpu;
    winrt::com_ptr<ID2D1Bitmap1> bitmap;
    uint32_t width = 0, height = 0;
    float peak = 1;
    /// The headroom the gain map was applied for; negative before decoding.
    float decodedFor = -1;
    bool decoding = false;
    Display display;
    winrt::com_ptr<IDXGISwapChain1> chain;
    UINT chainWidth = 0, chainHeight = 0;
    /// Whether the swap chain shows the current bitmap at its size.
    bool rendered = false;
    bool fadedIn = false;
    std::shared_ptr<Scope> owner;

    HWND Window() const { return win ? win->hwnd : nullptr; }

    /// Size the panel from the picture's aspect ratio: the fitted rectangle
    /// for `contain` in a frame, the frame for `cover` and `fill`, the
    /// missing side with one given.
    void Layout() {
        if (!width || !height) return;
        double aspect = double(width) / height;
        std::string_view fit = props.fit ? props.fit : "contain";
        if (props.width && props.height) {
            if (fit == "contain") {
                double w = *props.width, h = *props.height;
                if (w / h > aspect) w = h * aspect;
                else h = w / aspect;
                panel.Width(w);
                panel.Height(h);
            } else {
                panel.Width(*props.width);
                panel.Height(*props.height);
            }
        } else if (props.width) {
            panel.Width(*props.width);
            panel.Height(*props.width / aspect);
        } else if (props.height) {
            panel.Height(*props.height);
            panel.Width(*props.height * aspect);
        }
    }

    /// Show the XAML picture instead, when this one cannot be drawn.
    void FallBack() {
        chain = nullptr;
        bitmap = nullptr;
        if (owner && owner->disposed) return;
        ShowSdr(frame, ctx, props, bytes, name, owner);
    }

    /// Take a decoded picture: premultiply it and make it a Direct2D bitmap.
    void Upload(BernPicture& picture, float headroom) {
        gpu = GetGpu();
        if (!gpu) return FallBack();
        for (size_t i = 0; i + 3 < picture.len; i += 4) {
            float alpha = picture.pixels[i + 3];
            picture.pixels[i] *= alpha;
            picture.pixels[i + 1] *= alpha;
            picture.pixels[i + 2] *= alpha;
        }
        auto properties = D2D1::BitmapProperties1(D2D1_BITMAP_OPTIONS_NONE,
            D2D1::PixelFormat(DXGI_FORMAT_R32G32B32A32_FLOAT, D2D1_ALPHA_MODE_PREMULTIPLIED));
        winrt::com_ptr<ID2D1Bitmap1> made;
        if (FAILED(gpu->context->CreateBitmap(D2D1::SizeU(picture.width, picture.height), picture.pixels, picture.width * 16, properties, made.put()))) {
            Report(std::string("HDR picture ") + props.source + ": too large for the GPU");
            return FallBack();
        }
        bitmap = made;
        width = picture.width;
        height = picture.height;
        peak = picture.peak;
        decodedFor = headroom;
        Layout();
        Render();
    }

    /// Draw the picture for the display it is on now.
    void Render() {
        if (!bitmap || !gpu) return;
        auto now = QueryDisplay(Window());
        bool changed = !(now == display);
        display = now;
        // A gain map applies as much gain as the display has headroom for.
        if (gainMap && !decoding && std::abs(display.Headroom() - decodedFor) > 0.05f) Decode(shared_from_this(), display.Headroom());
        float scaleX = panel.CompositionScaleX(), scaleY = panel.CompositionScaleY();
        double w = panel.ActualWidth(), h = panel.ActualHeight();
        if (w <= 0 || h <= 0) return;
        UINT pw = (std::max)(1L, std::lround(w * scaleX)), ph = (std::max)(1L, std::lround(h * scaleY));
        if (!chain) {
            DXGI_SWAP_CHAIN_DESC1 desc{};
            desc.Width = pw;
            desc.Height = ph;
            desc.Format = DXGI_FORMAT_R16G16B16A16_FLOAT;
            desc.SampleDesc.Count = 1;
            desc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
            desc.BufferCount = 2;
            desc.Scaling = DXGI_SCALING_STRETCH;
            desc.SwapEffect = DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
            desc.AlphaMode = DXGI_ALPHA_MODE_PREMULTIPLIED;
            if (FAILED(gpu->factory->CreateSwapChainForComposition(gpu->d3d.get(), &desc, nullptr, chain.put()))) return FallBack();
            if (auto chain3 = chain.try_as<IDXGISwapChain3>()) chain3->SetColorSpace1(DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709);
            if (FAILED(panel.as<SwapChainPanelNative>()->SetSwapChain(chain.get()))) return FallBack();
            chainWidth = pw;
            chainHeight = ph;
        } else if (pw != chainWidth || ph != chainHeight) {
            if (FAILED(chain->ResizeBuffers(0, pw, ph, DXGI_FORMAT_UNKNOWN, 0))) return FallBack();
            chainWidth = pw;
            chainHeight = ph;
        } else if (!changed && w > 0 && rendered) {
            return;
        }
        if (auto chain2 = chain.try_as<IDXGISwapChain2>()) {
            DXGI_MATRIX_3X2_F inverse{1.0f / scaleX, 0, 0, 1.0f / scaleY, 0, 0};
            chain2->SetMatrixTransform(&inverse);
        }

        auto context = gpu->context;
        winrt::com_ptr<IDXGISurface> surface;
        if (FAILED(chain->GetBuffer(0, IID_PPV_ARGS(surface.put())))) return;
        auto targetProperties = D2D1::BitmapProperties1(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            D2D1::PixelFormat(DXGI_FORMAT_R16G16B16A16_FLOAT, D2D1_ALPHA_MODE_PREMULTIPLIED));
        winrt::com_ptr<ID2D1Bitmap1> target;
        if (FAILED(context->CreateBitmapFromDxgiSurface(surface.get(), &targetProperties, target.put()))) return;

        // scRGB is 80 nits at 1.0; the picture's 1.0 is SDR white.
        float sdrWhite = display.hdr ? display.sdrWhite : 80.0f;
        winrt::com_ptr<ID2D1Effect> white, tone;
        if (FAILED(context->CreateEffect(CLSID_D2D1WhiteLevelAdjustment, white.put())) || FAILED(context->CreateEffect(CLSID_D2D1HdrToneMap, tone.put())))
            return FallBack();
        white->SetInput(0, bitmap.get());
        white->SetValue(D2D1_WHITELEVELADJUSTMENT_PROP_INPUT_WHITE_LEVEL, 80.0f);
        white->SetValue(D2D1_WHITELEVELADJUSTMENT_PROP_OUTPUT_WHITE_LEVEL, sdrWhite);
        tone->SetInputEffect(0, white.get());
        tone->SetValue(D2D1_HDRTONEMAP_PROP_INPUT_MAX_LUMINANCE, peak * sdrWhite);
        tone->SetValue(D2D1_HDRTONEMAP_PROP_OUTPUT_MAX_LUMINANCE, display.hdr ? display.peak : 80.0f);
        tone->SetValue(D2D1_HDRTONEMAP_PROP_DISPLAY_MODE, display.hdr ? D2D1_HDRTONEMAP_DISPLAY_MODE_HDR : D2D1_HDRTONEMAP_DISPLAY_MODE_SDR);
        winrt::com_ptr<ID2D1Image> output;
        tone->GetOutput(output.put());
        winrt::com_ptr<ID2D1Effect> satEffect;
        if (props.saturation) {
            float sat = static_cast<float>((std::clamp)(props.saturation->Peek(), 0.0, 1.0));
            if (sat < 0.999f && SUCCEEDED(context->CreateEffect(CLSID_D2D1Saturation, satEffect.put()))) {
                satEffect->SetInputEffect(0, tone.get());
                satEffect->SetValue(D2D1_SATURATION_PROP_SATURATION, sat);
                output = nullptr;
                satEffect->GetOutput(output.put());
            }
        }

        // `cover` crops the picture to the panel; otherwise the panel has
        // the picture's shape or is stretched by `fill`.
        std::string_view fit = props.fit ? props.fit : "contain";
        float sx = float(pw) / width, sy = float(ph) / height;
        D2D1_RECT_F source{0, 0, float(width), float(height)};
        if (props.width && props.height && fit == "cover") {
            float s = (std::max)(sx, sy);
            float cw = pw / s, ch = ph / s;
            source = {(width - cw) / 2, (height - ch) / 2, (width + cw) / 2, (height + ch) / 2};
            sx = sy = s;
        }
        context->SetTarget(target.get());
        context->SetDpi(96, 96);
        context->BeginDraw();
        context->Clear(D2D1::ColorF(0, 0, 0, 0));
        context->SetTransform(D2D1::Matrix3x2F::Scale(sx, sy));
        context->DrawImage(output.get(), D2D1::Point2F(0, 0), source, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC);
        context->SetTransform(D2D1::Matrix3x2F::Identity());
        HRESULT drawn = context->EndDraw();
        context->SetTarget(nullptr);
        HRESULT presented = SUCCEEDED(drawn) ? chain->Present(1, 0) : drawn;
        rendered = SUCCEEDED(presented);
        if (rendered && frame) {
            StopAnimatedWebp(frame);
            DisposePlaceholder(frame);
            for (uint32_t i = frame.Children().Size(); i-- > 0;) {
                if (frame.Children().GetAt(i) != panel) frame.Children().RemoveAt(i);
            }
            SetPresentedPicture(frame, true);
            if (props.fadeIn && !fadedIn) {
                fadedIn = true;
                FadeInVisual(panel);
            }
        }
        if (presented == D2DERR_RECREATE_TARGET || presented == DXGI_ERROR_DEVICE_REMOVED || presented == DXGI_ERROR_DEVICE_RESET) {
            // The GPU went away: start over with new devices.
            CurrentGpu() = nullptr;
            chain = nullptr;
            bitmap = nullptr;
            Decode(shared_from_this(), display.Headroom());
        }
    }

    /// Decode on a background thread, then upload on this one.
    static winrt::fire_and_forget Decode(std::shared_ptr<View> view, float headroom) {
        winrt::apartment_context ui;
        view->decoding = true;
        auto bytes = view->bytes;
        float applied = view->gainMap ? headroom : 0.0f;
        co_await winrt::resume_background();
        BernPicture picture{};
        bool decoded = bern_picture_decode(bytes->data(), bytes->size(), applied, &picture);
        co_await ui;
        view->decoding = false;
        if (!decoded) {
            Report(std::string("HDR picture ") + view->props.source + ": does not decode");
            view->FallBack();
            co_return;
        }
        view->rendered = false;
        view->Upload(picture, headroom);
        bern_picture_free(picture);
    }
};

/// Every HDR picture on screen, for the display check.
inline std::map<int64_t, std::shared_ptr<View>> views;
inline int64_t nextView = 1;
inline UINT_PTR timer = 0;

/// Once a second, while HDR pictures are on screen, redraw those whose
/// display changed: HDR switched on or off, SDR brightness changed, or the
/// window moved to another display.
inline void CALLBACK Tick(HWND, UINT, UINT_PTR, DWORD) {
    std::map<HWND, Display> seen;
    for (auto& [token, view] : views) {
        auto hwnd = view->Window();
        auto found = seen.find(hwnd);
        if (found == seen.end()) found = seen.emplace(hwnd, QueryDisplay(hwnd)).first;
        if (!(found->second == view->display)) view->Render();
    }
}

/// Put an HDR picture in `frame`, falling back to the XAML picture when it
/// cannot be drawn.
inline void Show(controls::Grid const& frame, Ctx const& ctx, std::shared_ptr<std::vector<uint8_t>> bytes, PictureProps const& props, TextFn name, bool gainMap,
    std::shared_ptr<Scope> owner = nullptr) {
    auto view = std::make_shared<View>();
    view->frame = frame;
    view->ctx = ctx;
    view->win = ctx.win;
    view->bytes = std::move(bytes);
    view->props = props;
    view->name = name;
    view->gainMap = gainMap;
    view->owner = owner ? std::move(owner) : LaterScope();
    std::string_view fit = props.fit ? props.fit : "contain";
    bool framed = props.width && props.height;
    bool centered = framed && fit == "contain";
    view->panel.HorizontalAlignment(centered ? xaml::HorizontalAlignment::Center : framed ? xaml::HorizontalAlignment::Stretch : xaml::HorizontalAlignment::Left);
    view->panel.VerticalAlignment(centered ? xaml::VerticalAlignment::Center : framed ? xaml::VerticalAlignment::Stretch : xaml::VerticalAlignment::Top);
    if (name) BindName(view->panel, name);
    else xaml::Automation::AutomationProperties::SetAccessibilityView(view->panel, xaml::Automation::Peers::AccessibilityView::Raw);
    frame.Children().Append(view->panel);
    std::weak_ptr<View> weak = view;
    view->panel.SizeChanged([weak](auto&&, auto&&) {
        if (auto view = weak.lock()) view->Render();
    });
    view->panel.CompositionScaleChanged([weak](auto&&, auto&&) {
        if (auto view = weak.lock()) view->Render();
    });
    if (props.saturation) {
        auto sat = props.saturation;
        Reactive::Run([weak, sat] {
            sat->Get();
            if (auto view = weak.lock()) view->Render();
        });
    }
    auto token = nextView++;
    views[token] = view;
    if (!timer) timer = SetTimer(nullptr, 0, 1000, Tick);
    Reactive::OnCleanup([token, weak] {
        views.erase(token);
        if (views.empty() && timer) {
            KillTimer(nullptr, timer);
            timer = 0;
        }
        if (auto view = weak.lock(); view && !view->rendered && view->frame) {
            uint32_t idx = 0;
            if (view->frame.Children().IndexOf(view->panel, idx)) view->frame.Children().RemoveAt(idx);
        }
    });
    view->display = QueryDisplay(view->Window());
    View::Decode(view, view->display.Headroom());
}

}

/// The bytes of the file at `path`; empty when it cannot be read.
inline std::vector<uint8_t> FileBytes(std::wstring const& path) {
    std::vector<uint8_t> bytes;
    HANDLE handle = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (handle == INVALID_HANDLE_VALUE) return bytes;
    LARGE_INTEGER size{};
    if (GetFileSizeEx(handle, &size) && size.QuadPart > 0 && size.QuadPart < (1LL << 30)) {
        bytes.resize(static_cast<size_t>(size.QuadPart));
        DWORD read = 0;
        if (!ReadFile(handle, bytes.data(), static_cast<DWORD>(bytes.size()), &read, nullptr) || read != bytes.size()) bytes.clear();
    }
    CloseHandle(handle);
    return bytes;
}

struct ImageProps {
    /// A declared resource, by name.
    char const* source = nullptr;
    /// The declared resource shown in place of `source` where the picture
    /// is dark: the system's, the application's or its part's theme.
    char const* darkSource = nullptr;
    /// Or a `MediaSource` the engine gives: a file, an http(s) URL or a URL
    /// it serves.
    Get url;
    Str label;
    Len width;
    Len height;
    char const* fit = nullptr;
    Motion const* animate = nullptr;
    /// Rounded corners, following state with `animate`.
    Len corner;
    /// `rendering: template`: the picture's alpha in the color of the text
    /// around it.
    bool templated = false;
    /// The picture's proportion in place of its own; alone, the picture
    /// takes its container's width.
    std::optional<double> aspect;
    /// It flies with `hero`, drawn larger than its size on the way.
    bool flies = false;
    /// Without a size, it covers the room its container gives, cropped.
    bool covers = false;
    /// Upper bound in DIPs on the longer side needed when decoded.
    std::optional<double> decodeMax;
    /// Color saturation from 0 (grayscale) to 1 (full color).
    Len saturation;
    /// Optional single child built as a placeholder while loading.
    Build placeholder = nullptr;
    /// Static blur radius (>= 4) baked into the decoded bitmap.
    double blur = 0.0;
    /// Static high blur radius (>= 16) rendered on GPU: triggers Nyquist downsampling at decode time.
    double blurDownsample = 0.0;
};

/// A frame as wide as its container and `aspect` as tall.
struct AspectPanel : controls::PanelT<AspectPanel> {
    double aspect = 1;
    Size MeasureOverride(Size available) {
        float width = std::isinf(available.Width) ? 0 : available.Width;
        float height = static_cast<float>(width / (std::max)(0.01, aspect));
        for (auto child : Children()) child.Measure(Size{width, height});
        return Size{width, height};
    }
    Size ArrangeOverride(Size final) {
        for (auto child : Children()) child.Arrange(Rect{0, 0, final.Width, final.Height});
        return final;
    }
};

/// Proportional width panel for skeleton bars: `min(available, maxWidth) * fraction`,
/// shrinking cleanly in narrow columns while keeping a non-zero fallback in rows.
struct SkeletonBarPanel : controls::PanelT<SkeletonBarPanel> {
    double fraction = 1.0;
    double maxWidth = 0.0;
    double height = 12.0;
    float barWidth = 0.0f;
    Size MeasureOverride(Size available) {
        double fallback = maxWidth > 0 ? maxWidth : 200.0;
        double avail = std::isinf(available.Width) ? fallback : static_cast<double>(available.Width);
        double bounded = maxWidth > 0 ? (std::min)(avail, maxWidth) : avail;
        barWidth = static_cast<float>((std::max)(0.0, bounded * fraction));
        float h = static_cast<float>((std::max)(0.0, height));
        for (auto child : Children()) child.Measure(Size{barWidth, h});
        return Size{barWidth, h};
    }
    Size ArrangeOverride(Size final) {
        float w = (std::max)(0.0f, (std::min)(final.Width, barWidth));
        float h = static_cast<float>((std::max)(0.0, static_cast<double>(final.Height)));
        for (auto child : Children()) child.Arrange(Rect{0, 0, w, h});
        return final;
    }
};

/// The pulsing fill shape inside a `Skeleton` or loading `Image`.
inline controls::Border MakeSkeletonShape(double baseOpacity, bool pulse, double corner, char const* shapeKind) {
    controls::Border shape;
    Background(shape, B::Paint{"text.primary"});
    shape.IsHitTestVisible(false);
    xaml::Automation::AutomationProperties::SetAccessibilityView(shape, xaml::Automation::Peers::AccessibilityView::Raw);
    std::string kind = shapeKind ? shapeKind : "rect";
    if (kind == "capsule" || kind == "circle") {
        shape.SizeChanged([](IInspectable const& sender, xaml::SizeChangedEventArgs const& args) {
            auto border = sender.as<controls::Border>();
            auto s = args.NewSize();
            double r = (std::min)(s.Width, s.Height) * 0.5;
            border.CornerRadius(xaml::CornerRadius{r, r, r, r});
        });
    } else if (corner > 0) {
        shape.CornerRadius(xaml::CornerRadius{corner, corner, corner, corner});
    }
    double opacity = (std::clamp)(baseOpacity, 0.0, 1.0);
    if (pulse && !Reduced()) {
        shape.Opacity(1.0);
        // Claim the Composition visual before any motion LayerStack can write
        // UIElement.CenterPoint on this border.
        try {
            (void)xaml::Hosting::ElementCompositionPreview::GetElementVisual(shape);
        } catch (winrt::hresult_error const&) {
        }
        auto startPulse = [opacity](controls::Border const& border) {
            if (Reduced()) {
                border.Opacity(opacity);
                return;
            }
            try {
                auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(border);
                auto compositor = visual.Compositor();
                auto anim = compositor.CreateScalarKeyFrameAnimation();
                auto ease = compositor.CreateCubicBezierEasingFunction(float2{0.42f, 0.0f}, float2{0.58f, 1.0f});
                anim.InsertKeyFrame(0.0f, static_cast<float>(opacity));
                anim.InsertKeyFrame(0.5f, static_cast<float>(opacity * 0.55), ease);
                anim.InsertKeyFrame(1.0f, static_cast<float>(opacity), ease);
                anim.Duration(std::chrono::milliseconds(1800));
                anim.IterationBehavior(composition::AnimationIterationBehavior::Forever);
                visual.StartAnimation(L"Opacity", anim);
            } catch (winrt::hresult_error const&) {
                border.Opacity(opacity);
            }
        };
        shape.Loaded([startPulse](IInspectable const& sender, auto&&) {
            startPulse(sender.as<controls::Border>());
        });
        shape.Unloaded([](IInspectable const& sender, auto&&) {
            try {
                auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(sender.as<xaml::UIElement>());
                visual.StopAnimation(L"Opacity");
            } catch (winrt::hresult_error const&) {
            }
        });
    } else {
        shape.Opacity(opacity);
    }
    return shape;
}

struct SkeletonProps {
    Len width;
    Len height;
    std::optional<double> fraction;
    Len maxWidth;
    std::optional<double> aspect;
    Len corner;
    char const* shape = nullptr;
    double baseOpacity = 0.07;
    bool pulse = true;
};

/// Non-interactive theme-aware skeleton placeholder shape.
inline void Skeleton(Parent const& p, Ctx const& ctx, SkeletonProps props) {
    double corner = props.corner.Given() ? Reactive::Untrack([&] { return props.corner.Now(ctx); }) : 8.0;
    auto shape = MakeSkeletonShape(props.baseOpacity, props.pulse, corner, props.shape);
    std::string kind = props.shape ? props.shape : "rect";
    std::optional<double> w = props.width.Given() ? std::optional<double>(Reactive::Untrack([&] { return props.width.Now(ctx); })) : std::nullopt;
    std::optional<double> h = props.height.Given() ? std::optional<double>(Reactive::Untrack([&] { return props.height.Now(ctx); })) : std::nullopt;
    if (w) {
        controls::Grid host;
        host.IsHitTestVisible(false);
        xaml::Automation::AutomationProperties::SetAccessibilityView(host, xaml::Automation::Peers::AccessibilityView::Raw);
        host.Width((std::max)(0.0, *w));
        if (h) host.Height((std::max)(0.0, *h));
        else if (props.aspect && *props.aspect > 0) host.Height((std::max)(0.0, *w / *props.aspect));
        else if (kind == "circle") host.Height((std::max)(0.0, *w));
        host.HorizontalAlignment(xaml::HorizontalAlignment::Left);
        host.VerticalAlignment(xaml::VerticalAlignment::Top);
        host.Children().Append(shape);
        Place(p, host);
        return;
    }
    if (props.fraction) {
        auto impl = winrt::make_self<SkeletonBarPanel>();
        impl->fraction = *props.fraction;
        impl->maxWidth = props.maxWidth.Given() ? Reactive::Untrack([&] { return props.maxWidth.Now(ctx); }) : 0.0;
        impl->height = h.value_or(12.0);
        controls::Panel panel = impl.as<controls::Panel>();
        panel.IsHitTestVisible(false);
        xaml::Automation::AutomationProperties::SetAccessibilityView(panel, xaml::Automation::Peers::AccessibilityView::Raw);
        SetRole(panel, L"bern-skeleton-bar");
        panel.Children().Append(shape);
        Place(p, panel);
        return;
    }
    if (props.aspect && *props.aspect > 0) {
        auto impl = winrt::make_self<AspectPanel>();
        impl->aspect = *props.aspect;
        controls::Panel panel = impl.as<controls::Panel>();
        panel.IsHitTestVisible(false);
        xaml::Automation::AutomationProperties::SetAccessibilityView(panel, xaml::Automation::Peers::AccessibilityView::Raw);
        SetRole(panel, L"bern-fill-width");
        panel.Children().Append(shape);
        Place(p, panel);
        return;
    }
    controls::Grid host;
    host.IsHitTestVisible(false);
    xaml::Automation::AutomationProperties::SetAccessibilityView(host, xaml::Automation::Peers::AccessibilityView::Raw);
    SetRole(host, L"bern-fill-width");
    host.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    if (h) {
        host.Height((std::max)(0.0, *h));
    } else {
        SetRole(host, L"bern-fill");
        host.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    }
    host.Children().Append(shape);
    Place(p, host);
}

/// The full path of a declared resource next to the executable.
inline std::wstring ResourcePath(std::string_view name) {
    std::wstring path(MAX_PATH, L'\0');
    for (;;) {
        auto length = GetModuleFileNameW(nullptr, path.data(), static_cast<DWORD>(path.size()));
        if (length < path.size()) {
            path.resize(length);
            break;
        }
        path.resize(path.size() * 2);
    }
    std::wstring file = path.substr(0, path.find_last_of(L'\\')) + L"\\resources\\" + std::wstring(Wide(name));
    std::replace(file.begin(), file.end(), L'/', L'\\');
    return file;
}

inline double LiveFallbackMaxDip(Ctx const& ctx, controls::Grid const& frame = nullptr) {
    if (ctx.win) {
        bool full = ctx.win->fullscreen.Peek();
        double winW = std::isfinite(ctx.win->width) && ctx.win->width > 0.0 ? ctx.win->width : (full ? 1920.0 : 960.0);
        return full ? (std::clamp)(winW, 960.0, 1920.0) : (std::clamp)(winW, 640.0, 960.0);
    }
    if (frame && frame.XamlRoot()) {
        auto rootSize = frame.XamlRoot().Size();
        double rootW = static_cast<double>(rootSize.Width);
        if (rootW > 0.0) return (std::clamp)(rootW, 640.0, 1920.0);
    }
    return 960.0;
}

inline void ApplyWindowDecodeBounds(Ctx const& ctx, PictureProps& props, controls::Grid const& frame = nullptr) {
    ApplyMeasuredDecodeBounds(props, frame);
    props.fallbackMaxDip = LiveFallbackMaxDip(ctx, frame);
    if (ctx.win) {
        props.scale = ctx.win->Scale();
        double w = std::isfinite(ctx.win->width) && ctx.win->width > 0.0 ? ctx.win->width : 0.0;
        double h = 0.0;
        if (ctx.win->root) {
            double rh = ctx.win->root.ActualHeight();
            if (std::isfinite(rh) && rh > 0.0) h = rh;
        }
        if (h <= 0.0 && ctx.win->lastFrame && std::isfinite((*ctx.win->lastFrame)[3]) && (*ctx.win->lastFrame)[3] > 0.0) {
            h = (*ctx.win->lastFrame)[3];
        }
        if (w > 0.0 && h > 0.0) {
            double scale = (std::max)(props.scale, 1.0);
            props.windowPhysW = (std::min)(std::ceil(w * scale), kMaxDecodeSidePx);
            props.windowPhysH = (std::min)(std::ceil(h * scale), kMaxDecodeSidePx);
        }
    } else if (frame && frame.XamlRoot()) {
        auto sz = frame.XamlRoot().Size();
        double scale = (std::max)(props.scale, 1.0);
        if (sz.Width > 0.0 && sz.Height > 0.0) {
            props.windowPhysW = (std::min)(std::ceil(static_cast<double>(sz.Width) * scale), kMaxDecodeSidePx);
            props.windowPhysH = (std::min)(std::ceil(static_cast<double>(sz.Height) * scale), kMaxDecodeSidePx);
        }
    }
}

/// Show encoded picture bytes in `frame`: HDR where the display shows it.
inline void ShowPicture(controls::Grid const& frame, Ctx const& ctx, std::shared_ptr<std::vector<uint8_t>> bytes, PictureProps const& picture, TextFn name,
    std::shared_ptr<Scope> owner = nullptr) {
    PictureProps live = picture;
    ApplyWindowDecodeBounds(ctx, live, frame);
    uint32_t kind = bytes->empty() ? 0 : bern_picture_kind(bytes->data(), bytes->size());
    if (kind != 0 && live.blur < 4.0 && Hdr::GetGpu()) Hdr::Show(frame, ctx, bytes, live, name, kind == 3, std::move(owner));
    else ShowSdr(frame, ctx, live, std::move(bytes), name, std::move(owner));
}

/// A scope that ends with the current one, for what shows later.
inline std::shared_ptr<Scope> LaterScope() {
    auto scope = std::make_shared<Scope>();
    Reactive::OnImmediateCleanup([scope] { scope->Silence(); });
    Reactive::OnCleanup([scope] { scope->Dispose(); });
    return scope;
}

inline void MountPlaceholder(controls::Grid const& frame, Ctx const& ctx, Build const& placeholder, bool covers) {
    BumpFrameDecodeGen(frame);
    StopAnimatedWebp(frame);
    SetPresentedPicture(frame, false);
    DisposePlaceholder(frame);
    ReleasePictureSources(frame);
    frame.Children().Clear();
    if (placeholder) {
        auto phScope = std::make_shared<Scope>();
        auto holder = winrt::make_self<PlaceholderScopeHolder>();
        holder->scope = phScope;
        frame.Resources().Insert(winrt::box_value(L"bern.placeholder"), holder.as<IInspectable>());
        phScope->Run([&] { placeholder(Parent::Of(frame), ctx); });
        Reactive::OnCleanup([weak = winrt::make_weak(frame), phScope] {
            phScope->Dispose();
            if (auto f = weak.get()) f.Resources().Remove(winrt::box_value(L"bern.placeholder"));
        });
    } else if (!covers) {
        auto shape = MakeSkeletonShape(0.07, true, 0.0, "rect");
        shape.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        shape.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        frame.Children().Append(shape);
    }
}

/// Pictures read lately, by file, resource or url, so that a page showing
/// them again shows them at once; bounded by `bern::pictures::kMaxMemoryCacheBytes`
/// across front ends, thread-safely, the least lately used going first.
namespace Recent {
inline std::shared_ptr<std::vector<uint8_t>> Find(std::wstring const& key) {
    return bern::pictures::MemoryFind(key);
}
inline void Keep(std::wstring const& key, std::shared_ptr<std::vector<uint8_t>> const& bytes) {
    bern::pictures::MemoryKeep(key, bytes);
}
}

/// Read a picture's bytes (and decode SDR bitmaps) away from the UI thread in
/// a single background hop, then atomically replace `frame` within `owner`
/// unless that has ended meanwhile (the frame went away or now shows another
/// picture). Reading a file can wait on the disk or on a virus scanner, which
/// must not hold the window still while a page builds.
inline winrt::fire_and_forget ShowLater(winrt::weak_ref<controls::Grid> weak, Ctx ctx, std::wstring key, std::function<std::vector<uint8_t>()> read,
    std::string label, PictureProps picture, TextFn name, std::shared_ptr<Scope> owner, Build placeholder = nullptr) {
    auto initialFrame = weak.get();
    if (!initialFrame || OwnerEnded(owner)) co_return;
    auto ticket = MakeDecodeTicket(initialFrame, owner);
    initialFrame = nullptr;
    namespace imaging = winrt::Windows::Graphics::Imaging;
    winrt::apartment_context ui;
    auto gate = DecodePool::TryAcquireOrQueue(ticket, picture.highPriority);
    if (!gate.ok) co_return;
    if (gate.wait) {
        DecodePool::WaitGuard waitGuard{gate.wait};
        bool waited = false;
        try {
            co_await gate.wait->Wait();
            waited = true;
        } catch (...) {
            waitGuard.Abandon();
        }
        if (!waited || !waitGuard.Finish(ticket)) {
            co_await ui;
            co_return;
        }
    }
    DecodePool::SlotGuard decodeSlot{true};
    if (ticket->Stale()) {
        decodeSlot.Release();
        co_await ui;
        co_return;
    }
    co_await winrt::resume_background();
    if (ticket->Stale()) {
        decodeSlot.Release();
        co_await ui;
        co_return;
    }
    auto bytes = std::make_shared<std::vector<uint8_t>>(read());
    if (ticket->Stale()) {
        decodeSlot.Release();
        co_await ui;
        co_return;
    }
    uint32_t kind = bytes->empty() ? 0 : bern_picture_kind(bytes->data(), bytes->size());
    bool animatedGif = !picture.saturation && !picture.staticSaturation && picture.blur < 4.0 && !bytes->empty() && IsAnimatedGif(*bytes);
    bool animatedWebp = picture.blur < 4.0 && !bytes->empty() && bern_animated_webp_is(bytes->data(), bytes->size());
    std::shared_ptr<AnimatedWebpBuffer> webp;
    if (animatedWebp) {
        auto decoded = std::make_shared<AnimatedWebpBuffer>();
        uint32_t maxSide = AnimatedWebpMaxSide(DecodePropsFor(picture));
        if (bern_animated_webp_decode(bytes->data(), bytes->size(), maxSide, &decoded->raw)) {
            decoded->valid = true;
            webp = std::move(decoded);
        }
    }
    bool decodeHere = !animatedGif && !webp && (kind == 0 || picture.blur >= 4.0) && !bytes->empty()
        && UsesBackgroundDecode(picture);
    imaging::SoftwareBitmap pixels{nullptr};
    std::string decodeFailed;
    if (decodeHere && !ticket->Stale()) {
        try {
            pixels = co_await DecodeSoftwareBitmapAsync(bytes, DecodePropsFor(picture));
        } catch (winrt::hresult_error const& error) {
            decodeFailed = Utf8(error.message());
        }
    }
    decodeSlot.Release();
    if (ticket->Stale()) {
        pixels = nullptr;
        co_await ui;
        co_return;
    }
    co_await ui;
    if (!bytes->empty() && (key.starts_with(L"url:") || key.starts_with(L"served:"))) Recent::Keep(key, bytes);
    auto frame = weak.get();
    if (!frame || OwnerEnded(owner) || ticket->Stale()) {
        pixels = nullptr;
        co_return;
    }
    if (bytes->empty()) {
        Report("image " + label + ": the picture cannot be read");
        if (placeholder) {
            if (owner) owner->Run([&] { MountPlaceholder(frame, ctx, placeholder, true); });
            else MountPlaceholder(frame, ctx, placeholder, true);
        } else {
            ClearPictureFrame(frame);
        }
        co_return;
    }
    if (webp) {
        if (!PresentAnimatedWebp(frame, ctx, std::move(webp), picture, name, owner)) {
            if (placeholder) {
                if (owner) owner->Run([&] { MountPlaceholder(frame, ctx, placeholder, true); });
                else MountPlaceholder(frame, ctx, placeholder, true);
            } else {
                ClearPictureFrame(frame);
            }
        }
        co_return;
    }
    if (decodeHere) {
        if (!pixels) {
            Report("image " + label + ": " + decodeFailed);
            if (placeholder) {
                if (owner) owner->Run([&] { MountPlaceholder(frame, ctx, placeholder, true); });
                else MountPlaceholder(frame, ctx, placeholder, true);
            } else {
                ClearPictureFrame(frame);
            }
            co_return;
        }
        PresentSoftwareBitmap(std::move(weak), std::move(pixels), std::move(label), std::move(picture), std::move(name), std::move(owner), std::move(ticket));
        co_return;
    }
    if (owner) owner->Run([&] { ShowPicture(frame, ctx, bytes, picture, name, owner); });
    else ShowPicture(frame, ctx, bytes, picture, name, owner);
}

/// Show the picture `key` names: at once when it was read lately, else once
/// it has been read. Keeps any previously presented picture visible until the
/// replacement finishes decoding (stale-while-revalidate).
inline void ShowRead(controls::Grid const& frame, Ctx const& ctx, std::wstring key, std::function<std::vector<uint8_t>()> read, std::string label,
    PictureProps const& picture, TextFn const& name, Build const& placeholder = nullptr, std::shared_ptr<Scope> owner = nullptr) {
    if (OwnerEnded(owner)) return;
    PictureProps keyed = picture;
    keyed.cacheKey = key;
    ApplyWindowDecodeBounds(ctx, keyed, frame);
    if (auto cached = DecodedCache::Find(keyed)) {
        BumpFrameDecodeGen(frame);
        keyed.fadeIn = false;
        PresentImageSource(frame, cached, keyed, name, false, owner);
        return;
    }
    if (!owner) owner = LaterScope();
    if (auto bytes = Recent::Find(key)) {
        keyed.fadeIn = false;
        ShowPicture(frame, ctx, bytes, keyed, name, std::move(owner));
        return;
    }
    PictureProps next = keyed;
    bool hadPicture = HasPresentedPicture(frame);
    if (!hadPicture && placeholder) {
        MountPlaceholder(frame, ctx, placeholder, true);
        next.fadeIn = true;
    } else {
        next.fadeIn = false;
    }
    ShowLater(winrt::make_weak(frame), ctx, std::move(key), std::move(read), std::move(label), next, name, std::move(owner), placeholder);
}

/// Download the picture at `url` and show it in the frame within `owner`,
/// unless that has ended meanwhile. A view that leaves stops trying, and
/// one that appears starts over.
inline winrt::fire_and_forget ShowDownloaded(winrt::weak_ref<controls::Grid> weak, Ctx ctx, std::wstring key, std::string url, PictureProps picture, TextFn name, std::shared_ptr<Scope> owner,
    bern::pictures::Priority priority = bern::pictures::Priority::Normal, bool fadeIn = true, Build placeholder = nullptr) {
    if (OwnerEnded(owner)) co_return;
    try {
        if (app && !app->catalog.bundleId.empty()) bern::pictures::SetBundleId(app->catalog.bundleId);
        picture.fadeIn = fadeIn;
        auto waiter = std::make_shared<bern::pictures::Waiter>();
        winrt::apartment_context ui;
        auto holder = weak.get();
        if (!holder || OwnerEnded(owner)) co_return;
        auto appeared = holder.Loaded(winrt::auto_revoke, [waiter](auto&&, auto&&) { waiter->Appeared(); });
        auto left = holder.Unloaded(winrt::auto_revoke, [waiter](auto&&, auto&&) { waiter->Left(); });
        holder = nullptr;
        if (owner) owner->OnImmediateDispose([waiter] { waiter->End(); });
        auto buffer = co_await Pictures::Download(url, waiter, priority);
        co_await ui;
        auto frame = weak.get();
        if (!frame || OwnerEnded(owner)) co_return;
        if (!buffer) {
            if (placeholder) {
                if (owner) owner->Run([&] { MountPlaceholder(frame, ctx, placeholder, true); });
                else MountPlaceholder(frame, ctx, placeholder, true);
            } else {
                ClearPictureFrame(frame);
            }
            co_return;
        }
        auto bytes = Recent::Find(key);
        if (!bytes) {
            bytes = std::make_shared<std::vector<uint8_t>>(buffer.data(), buffer.data() + buffer.Length());
            Recent::Keep(key, bytes);
        }
        if (owner) owner->Run([&] { ShowPicture(frame, ctx, bytes, picture, name, owner); });
        else ShowPicture(frame, ctx, bytes, picture, name, owner);
    } catch (winrt::hresult_error const& error) {
        Report("image " + url + ": " + Utf8(error.message()));
        if (auto f = weak.get(); f && !OwnerEnded(owner)) {
            if (placeholder) {
                if (owner) owner->Run([&] { MountPlaceholder(f, ctx, placeholder, true); });
                else MountPlaceholder(f, ctx, placeholder, true);
            } else {
                ClearPictureFrame(f);
            }
        }
    } catch (...) {
        ReportCurrent("image download");
    }
}

/// A picture from a declared resource, or from a `MediaSource` the engine
/// gives. With one side given, the other follows the picture's aspect
/// ratio. Without a label it is decorative. HDR pictures are drawn in HDR
/// where the display shows it.
inline void Image(Parent const& p, Ctx const& ctx, ImageProps props, Build placeholder = nullptr) {
    if (placeholder && !props.placeholder) props.placeholder = std::move(placeholder);
    PictureProps picture;
    picture.source = props.source ? props.source : "";
    picture.label = props.label;
    picture.fit = props.fit;
    picture.blur = props.blur;
    picture.blurDownsample = props.blurDownsample;
    if (props.width.Given()) picture.width = Reactive::Untrack([&] { return props.width.Now(ctx); });
    if (props.height.Given()) picture.height = Reactive::Untrack([&] { return props.height.Now(ctx); });
    // A proportion of its own sets the side not given.
    Len width = props.width, height = props.height;
    if (props.covers) picture.fills = true;
    if (props.aspect && *props.aspect > 0) {
        double aspect = *props.aspect;
        if (picture.width && !picture.height) {
            picture.height = *picture.width / aspect;
            height = Len(*picture.height);
        } else if (picture.height && !picture.width) {
            picture.width = *picture.height * aspect;
            width = Len(*picture.width);
        } else if (!picture.width && !picture.height) {
            picture.fills = true;
        }
    }
    props.width = width;
    props.height = height;
    // A picture that sets width or height without animating them decodes on a
    // background thread at 1:1 physical display pixels and shares `DecodedCache`,
    // including shared-element (`hero:`) pictures (Hero animates Composition
    // transforms on the live element and works identically with
    // `SoftwareBitmapSource`). Only unsized hero pictures fall back to a
    // bounded `decodeMax`.
    picture.fixed = !props.animate && !picture.fills && (picture.width || picture.height);
    picture.cacheableCover = !props.animate && picture.fills && props.fit && std::string_view(props.fit) == "cover";
    picture.animate = props.animate != nullptr;
    picture.covers = props.covers;
    if (props.decodeMax) {
        picture.decodeMax = props.decodeMax;
    } else if (props.flies && !picture.width && !picture.height) {
        picture.decodeMax = 384.0;
    }
    picture.scale = ctx.win ? ctx.win->Scale() : 1.0;
    picture.fallbackMaxDip = 960.0;
    picture.highPriority = props.flies || props.covers || (picture.width && *picture.width >= 180.0);
    if (props.saturation.Given()) {
        if (props.saturation.fixed && !props.saturation.bound) {
            double s = (std::clamp)(*props.saturation.fixed, 0.0, 1.0);
            if (s < 0.999) picture.staticSaturation = s;
        } else {
            auto sat = std::make_shared<Cell<double>>(1.0);
            picture.saturation = sat;
            BindLen(ctx, props.saturation, props.animate, [sat](double v) { sat->Set((std::clamp)(v, 0.0, 1.0)); });
        }
    }
    // A template: the alpha of a declared picture in the text's color.
    if (props.templated && props.source) {
        controls::BitmapIcon icon;
        icon.ShowAsMonochrome(true);
        icon.UriSource(winrt::Windows::Foundation::Uri(winrt::hstring(L"file:///" + ResourcePath(props.source))));
        BindLen(ctx, props.width, props.animate, [icon](double v) { icon.Width((std::max)(0.0, v)); });
        BindLen(ctx, props.height, props.animate, [icon](double v) { icon.Height((std::max)(0.0, v)); });
        icon.HorizontalAlignment(xaml::HorizontalAlignment::Left);
        icon.VerticalAlignment(xaml::VerticalAlignment::Top);
        if (auto name = props.label ? Bound(ctx, props.label) : nullptr) BindName(icon, name);
        else xaml::Automation::AutomationProperties::SetAccessibilityView(icon, xaml::Automation::Peers::AccessibilityView::Raw);
        Place(p, icon);
        return;
    }
    // The declared frame. With both sides, the picture fits inside it and
    // is centered when it keeps its aspect ratio; with one, the picture
    // sets the other.
    controls::Grid frame;
    frame.HorizontalAlignment(xaml::HorizontalAlignment::Left);
    frame.VerticalAlignment(xaml::VerticalAlignment::Top);
    Reactive::OnCleanup([weak = winrt::make_weak(frame)] {
        auto f = weak.get();
        if (!f) return;
        // Release native bitmap sources once detached from the live visual
        // tree; live Hero ghosts and `disappear:` elements keep their XamlRoot
        // until their transition completes, so hook a one-shot `Unloaded`
        // callback to release their bitmap source as soon as they detach.
        if (!f.XamlRoot()) {
            ClearPictureFrame(f);
            return;
        }
        auto token = std::make_shared<winrt::event_token>();
        *token = f.Unloaded([weak, token](auto&&, auto&&) {
            if (auto unloaded = weak.get()) {
                if (token->value) {
                    unloaded.Unloaded(*token);
                    token->value = 0;
                }
                ClearPictureFrame(unloaded);
            }
        });
    });
    if (picture.width && picture.height) {
        BindLen(ctx, props.width, props.animate, [frame](double v) { frame.Width((std::max)(0.0, v)); });
        BindLen(ctx, props.height, props.animate, [frame](double v) { frame.Height((std::max)(0.0, v)); });
    }
    if (picture.fills) {
        frame.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        frame.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    }
    // Rounded corners clip the picture, following state.
    if (props.corner.Given()) {
        auto radius = std::make_shared<float>(0.0f);
        auto geometry = RoundedClip(frame, [radius](float, float) { return *radius; });
        BindLen(ctx, props.corner, props.animate, [geometry, radius](double r) {
            *radius = static_cast<float>((std::max)(0.0, r));
            geometry.CornerRadius(float2{*radius, *radius});
        });
    }
    TextFn name = props.label ? Bound(ctx, props.label) : nullptr;
    bool const tinyIcon = !props.covers && !picture.fills && picture.width && picture.height
        && *picture.width <= 48.0 && *picture.height <= 48.0;
    bool const isPrimaryWindow = !ctx.win || !app || ctx.win->Def().id == app->catalog.primary;
    bool const skipSurfaceTrim = tinyIcon && isPrimaryWindow;
    struct ImageSurfaceState {
        bool trimmed = false;
        bool disposed = false;
        std::shared_ptr<Scope> owner;
        std::shared_ptr<Scope> activeLoad;
        std::function<void()> reload;

        std::shared_ptr<Scope> NextLoadScope() {
            if (activeLoad) activeLoad->Dispose();
            activeLoad = std::make_shared<Scope>();
            if (disposed) activeLoad->Silence();
            return activeLoad;
        }

        void CancelLoad() {
            if (activeLoad) {
                activeLoad->Dispose();
                activeLoad.reset();
            }
        }
    };
    auto surfaceState = std::make_shared<ImageSurfaceState>();
    surfaceState->owner = LaterScope();
    surfaceState->trimmed = !skipSurfaceTrim && ctx.pageSurfaces && ctx.pageSurfaces->trimmed;
    std::shared_ptr<PageSurfaceRegistry> surfaces = (!skipSurfaceTrim && ctx.pageSurfaces) ? ctx.pageSurfaces : nullptr;
    uint64_t surfaceToken = 0;
    if (surfaces) {
        auto weakFrame = winrt::make_weak(frame);
        surfaceToken = surfaces->Register(
            frame,
            [weakFrame, surfaceState] {
                if (surfaceState->disposed) return;
                auto f = weakFrame.get();
                if (!f) return;
                for (auto child : f.Children()) {
                    if (child.try_as<controls::SwapChainPanel>()) return;
                }
                surfaceState->trimmed = true;
                surfaceState->CancelLoad();
                BumpFrameDecodeGen(f);
                StopAnimatedWebp(f);
                ReleasePictureSources(f);
            },
            [weakFrame, surfaceState] {
                if (surfaceState->disposed || !surfaceState->trimmed || OwnerEnded(surfaceState->owner)) return;
                surfaceState->trimmed = false;
                auto f = weakFrame.get();
                if (!f || !surfaceState->reload) return;
                surfaceState->owner->Run([&] {
                    if (!surfaceState->disposed && surfaceState->reload) surfaceState->reload();
                });
            });
    }
    Reactive::OnImmediateCleanup([surfaceState, surfaces, surfaceToken] {
        surfaceState->disposed = true;
        surfaceState->reload = nullptr;
        if (surfaceState->activeLoad) surfaceState->activeLoad->Silence();
        if (surfaces && surfaceToken != 0) surfaces->Unregister(surfaceToken);
    });
    Reactive::OnCleanup([surfaceState] {
        surfaceState->reload = nullptr;
        surfaceState->CancelLoad();
    });
    if (props.source && props.darkSource) {
        // The picture of the frame's theme, shown again when that changes;
        // the theme is known once the frame is in the tree (-1 until then).
        Cell<int> dark(-1);
        auto themeToken = frame.ActualThemeChanged([dark, surfaceState](xaml::FrameworkElement const& element, auto&&) mutable {
            if (!surfaceState->disposed) dark.Set(IsDark(element));
        });
        auto loadedToken = frame.Loaded([dark, surfaceState](IInspectable const& sender, auto&&) mutable {
            if (!surfaceState->disposed) dark.Set(IsDark(sender.as<xaml::FrameworkElement>()));
        });
        Reactive::OnImmediateCleanup([weakFrame = winrt::make_weak(frame), themeToken, loadedToken] {
            if (auto f = weakFrame.get()) {
                f.ActualThemeChanged(themeToken);
                f.Loaded(loadedToken);
            }
        });
        char const* light = props.source;
        char const* night = props.darkSource;
        auto ph = props.placeholder;
        auto weakFrame = winrt::make_weak(frame);
        Reactive::Run([weakFrame, ctx, dark, light, night, picture, name, ph, surfaceState] {
            int now = dark.Get();
            if (now < 0) return;
            Reactive::Untrack([&] {
                PictureProps shown = picture;
                shown.source = now ? night : light;
                std::string source = shown.source;
                surfaceState->reload = [weakFrame, ctx, source, shown, name, ph, surfaceState] {
                    auto f = weakFrame.get();
                    if (!f) return;
                    ShowRead(f, ctx, L"resource:" + std::wstring(Wide(source)), [source] { return ResourceBytes(source); }, source, shown, name, ph,
                        surfaceState->NextLoadScope());
                };
                if (!surfaceState->trimmed) surfaceState->reload();
                return 0;
            });
        });
    } else if (props.source) {
        std::string source = props.source;
        auto ph = props.placeholder;
        auto weakFrame = winrt::make_weak(frame);
        surfaceState->reload = [weakFrame, ctx, source, picture, name, ph, surfaceState] {
            auto f = weakFrame.get();
            if (!f) return;
            ShowRead(f, ctx, L"resource:" + std::wstring(Wide(source)), [source] { return ResourceBytes(source); }, source, picture, name, ph,
                surfaceState->NextLoadScope());
        };
        if (!surfaceState->trimmed) surfaceState->reload();
    } else if (props.url) {
        auto url = props.url;
        bool covers = props.covers;
        auto ph = props.placeholder;
        bern::pictures::Priority priority = (props.flies || props.covers || (picture.width && *picture.width >= 180.0))
            ? bern::pictures::Priority::High
            : bern::pictures::Priority::Normal;
        auto initialized = std::make_shared<bool>(false);
        auto shown = std::make_shared<std::optional<std::string>>();
        auto weakFrame = winrt::make_weak(frame);
        Reactive::Run([weakFrame, url, ctx, picture, name, initialized, shown, covers, ph, priority, surfaceState] {
            auto next = R::Url(url(ctx));
            if (*initialized && *shown == next) return;
            *initialized = true;
            *shown = next;
            Reactive::Untrack([&] {
                auto f = weakFrame.get();
                if (!f) return 0;
                f.Visibility(next ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
                if (!next) {
                    surfaceState->reload = nullptr;
                    surfaceState->CancelLoad();
                    ClearPictureFrame(f);
                    return 0;
                }
                std::string nextUrl = *next;
                auto loadUrl = [weakFrame, ctx, nextUrl, picture, name, covers, ph, priority, surfaceState](bool allowPlaceholderFade) {
                    auto f = weakFrame.get();
                    if (!f) return;
                    if (auto path = Host::FilePath(nextUrl)) {
                        std::wstring file = *path;
                        ShowRead(f, ctx, file, [file] { return FileBytes(file); }, nextUrl, picture, name, ph, surfaceState->NextLoadScope());
                    } else if (Host::Serves(nextUrl)) {
                        std::string served = nextUrl;
                        ShowRead(f, ctx, L"served:" + std::wstring(Wide(served)), [served] { return Host::ServedBytes(served); }, served, picture, name, ph,
                            surfaceState->NextLoadScope());
                    } else {
                        if (app && !app->catalog.bundleId.empty()) bern::pictures::SetBundleId(app->catalog.bundleId);
                        std::wstring key = L"url:" + std::wstring(Wide(nextUrl));
                        PictureProps keyed = picture;
                        keyed.cacheKey = key;
                        ApplyWindowDecodeBounds(ctx, keyed, f);
                        if (auto cached = DecodedCache::Find(keyed)) {
                            BumpFrameDecodeGen(f);
                            keyed.fadeIn = false;
                            PresentImageSource(f, cached, keyed, name, false, surfaceState->owner);
                        } else if (auto bytes = Recent::Find(key)) {
                            keyed.fadeIn = false;
                            ShowPicture(f, ctx, bytes, keyed, name, surfaceState->NextLoadScope());
                        } else {
                            bool hadPicture = HasPresentedPicture(f);
                            if (allowPlaceholderFade && !hadPicture) MountPlaceholder(f, ctx, ph, covers);
                            ShowDownloaded(weakFrame, ctx, std::move(key), nextUrl, keyed, name, surfaceState->NextLoadScope(), priority,
                                allowPlaceholderFade && !hadPicture, ph);
                        }
                    }
                };
                surfaceState->reload = [loadUrl] { loadUrl(false); };
                if (surfaceState->trimmed) {
                    surfaceState->CancelLoad();
                    ReleasePictureSources(f);
                } else {
                    loadUrl(true);
                }
                return 0;
            });
        });
    }
    // A picture that covers takes all the room its container gives, the
    // rest of it cut off.
    if (props.covers) {
        if (!props.corner.Given()) RoundedClip(frame, [](float, float) { return 0.0f; });
        SetRole(frame, L"bern-fill-width");
        Place(p, frame);
        return;
    }
    // A picture with only a proportion takes its container's width.
    if (picture.fills) {
        auto impl = winrt::make_self<AspectPanel>();
        impl->aspect = *props.aspect;
        controls::Panel panel = impl.as<controls::Panel>();
        SetRole(panel, L"bern-fill-width");
        panel.Children().Append(frame);
        Place(p, panel);
        return;
    }
    // Where a column would stretch the picture, it keeps its size at the
    // leading edge.
    controls::Grid holder;
    holder.HorizontalAlignment(xaml::HorizontalAlignment::Left);
    holder.Children().Append(frame);
    Place(p, holder);
}

struct ProgressProps {
    Get value;
    std::optional<double> total;
    Str label;
    /// `style: ring`, `width` across and `strokeWidth` thick.
    bool ring = false;
    std::optional<double> width;
    std::optional<double> strokeWidth;
};

/// `Progress(style: ring)`: an arc in the accent from the top, clockwise,
/// with round ends; at nothing yet, a dot at the top. It lies over what it
/// rings and takes no input. An arc segment cannot close on itself, so a
/// whole ring stops just short of its start, under its round end.
inline void ProgressRingOf(Parent const& p, Ctx const& ctx, ProgressProps const& props, TextFn const& label) {
    double size = props.width.value_or(24), stroke = props.strokeWidth.value_or(3), total = props.total.value_or(1);
    double radius = (size - stroke) / 2, center = size / 2;
    xaml::Shapes::Path path;
    path.Width(size);
    path.Height(size);
    path.StrokeThickness(stroke);
    path.StrokeStartLineCap(media::PenLineCap::Round);
    path.StrokeEndLineCap(media::PenLineCap::Round);
    path.IsHitTestVisible(false);
    path.HorizontalAlignment(xaml::HorizontalAlignment::Center);
    path.VerticalAlignment(xaml::VerticalAlignment::Center);
    if (auto style = Styles::Themed(L"Path", {{L"Stroke", RoleKey("accent")}})) path.Style(style);
    media::ArcSegment arc;
    arc.Size(winrt::Windows::Foundation::Size{static_cast<float>(radius), static_cast<float>(radius)});
    arc.SweepDirection(media::SweepDirection::Clockwise);
    media::PathFigure figure;
    figure.IsClosed(false);
    figure.IsFilled(false);
    figure.StartPoint(winrt::Windows::Foundation::Point{static_cast<float>(center), static_cast<float>(center - radius)});
    figure.Segments().Append(arc);
    media::PathGeometry geometry;
    geometry.Figures().Append(figure);
    path.Data(geometry);
    Reactive::Run([arc, ctx, value = props.value, total, radius, center] {
        double fraction = total > 0 ? (std::clamp)(R::AsDouble(value(ctx)) / total, 0.0, 1.0) : 0;
        double shown = (std::clamp)(fraction, 0.0001, 0.9999);
        double angle = shown * 2 * 3.14159265358979323846;
        arc.Point(winrt::Windows::Foundation::Point{
            static_cast<float>(center + radius * std::sin(angle)), static_cast<float>(center - radius * std::cos(angle))});
        arc.IsLargeArc(shown > 0.5);
    });
    BindName(path, label);
    Place(p, path);
}

/// A progress bar of `value` out of `total` under its label, or without a
/// value a progress ring beside it.
inline void Progress(Parent const& p, Ctx const& ctx, ProgressProps props) {
    auto label = Bound(ctx, props.label);
    if (props.ring && props.value) {
        ProgressRingOf(p, ctx, props, label);
        return;
    }
    if (props.value) {
        double total = props.total.value_or(1);
        controls::ProgressBar bar;
        bar.Minimum(0);
        bar.Maximum(total);
        Reactive::Run([bar, ctx, value = props.value, total] {
            double current = R::AsDouble(value(ctx));
            bar.Value(current > 0 ? (std::min)(current, total) : 0);
        });
        BindName(bar, label);
        // A bar spans what holds it, as a field does.
        auto panel = Stacked(label, bar);
        SetRole(panel, L"bern-fill-width");
        Place(p, panel);
        return;
    }
    controls::ProgressRing ring;
    ring.IsActive(true);
    ring.Width(20);
    ring.Height(20);
    BindName(ring, label);
    controls::StackPanel row;
    row.Orientation(controls::Orientation::Horizontal);
    row.Spacing(8);
    row.Children().Append(ring);
    if (label) {
        auto text = TextOf(label);
        Secondary(text);
        text.VerticalAlignment(xaml::VerticalAlignment::Center);
        row.Children().Append(text);
    }
    Place(p, row);
}

inline void Spacer(Parent const& p) { p.Add(MakeSpacer()); }

inline void Divider(Parent const& p, Ctx const& ctx) {
    controls::Border line;
    if (ctx.toolbar) {
        // Between groups of toolbar items.
        line.Width(1);
        line.Height(20);
        line.Margin(xaml::Thickness{6, 0, 6, 0});
        line.VerticalAlignment(xaml::VerticalAlignment::Center);
        if (auto style = Styles::Themed(L"Border", {{L"Background", Keys::Divider}})) line.Style(style);
        p.Add(line);
        return;
    }
    if (p.IsHorizontal()) {
        // A vertical separator stretches to its row's height without forcing
        // the row itself to fill a parent column.
        line.Width(1);
        line.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        SetRole(line, L"bern-row-divider");
    } else {
        // A line across what holds it, in a column or a stack alike.
        line.Height(1);
        SetRole(line, L"bern-fill-width");
        line.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    }
    if (auto style = Styles::Themed(L"Border", {{L"Background", Keys::Divider}})) line.Style(style);
    Place(p, line);
}

/// The layout of a form's sections: the room between them, and the least
/// height and insets of their rows.
struct FormProps {
    std::optional<double> gap;
    std::optional<double> rowHeight;
    std::optional<double> paddingX;
    std::optional<double> paddingY;
};

/// What rows of the sections in a form take from it.
inline std::shared_ptr<FormProps> currentForm;

/// The name a plain section's rows carry, for the form to find.
inline constexpr wchar_t kPlainSection[] = L"bern-plain-section";

/// A grouped form: sections of card rows in a scrolling page with a
/// readable maximum width, as Windows Settings pages lay them out. One
/// opening with a plain section starts at the top of the page, also when
/// a slot, a component or a condition gives that section, or takes it away.
inline void Form(Parent const& p, Ctx const& ctx, Str const& title, FormProps form, Build const& children) {
    if (title && ctx.page) ctx.page->PushTitle(Bound(ctx, title), ctx.shown);
    controls::StackPanel content;
    content.Spacing(form.gap.value_or(24));
    content.MaxWidth(1000);
    content.VerticalAlignment(xaml::VerticalAlignment::Top);
    auto saved = currentForm;
    currentForm = std::make_shared<FormProps>(form);
    // Keep the width-clamped panel out of ScrollContentPresenter's direct
    // child slot: XAML's ScrollContentPresenter refuses to use ActualWidth as
    // the scroll extent when its direct child sets MaxWidth, so
    // DirectManipulation centers a narrower DesiredSize while arranging the
    // panel at 1000 DIP, pushing it past the viewport's right edge. Wrapping
    // it in a full-width Grid keeps extent == viewport and lets XAML layout
    // center the clamped panel cleanly.
    controls::Grid host;
    host.Children().Append(content);
    controls::ScrollViewer scroller;
    scroller.Content(host);
    scroller.HorizontalScrollBarVisibility(controls::ScrollBarVisibility::Disabled);
    scroller.VerticalScrollBarVisibility(controls::ScrollBarVisibility::Auto);
    MarkFill(scroller);
    children(Parent::Of(content), ctx);
    currentForm = saved;
    auto top = [weak = winrt::make_weak(content)] {
        auto panel = weak.get();
        if (!panel) return;
        bool heading = false;
        if (panel.Children().Size() > 0)
            if (auto first = Unwrapped(panel.Children().GetAt(0)).try_as<xaml::FrameworkElement>())
                heading = first.Name() == kPlainSection;
        xaml::Thickness padding{24, heading ? 0.0 : 8.0, 24, 24};
        if (panel.Padding() != padding) panel.Padding(padding);
    };
    top();
    content.SizeChanged([top](auto&&, auto&&) { top(); });
    p.Add(scroller);
}

struct SectionProps {
    /// Rows on the page itself, without cards: a heading that scrolls with
    /// its form.
    bool plain = false;
    std::optional<double> paddingX;
    std::optional<double> paddingY;
};

/// A titled group of card rows with an optional footnote; the rows take
/// the section's (else the form's) insets and the form's least height. A
/// plain section's rows keep the page's layout, whatever the form gives
/// its groups: only its own insets apply.
inline void Section(Parent const& p, Ctx const& ctx, Str const& title, Str const& footer, SectionProps section, Build const& children) {
    if (section.plain) {
        auto x = section.paddingX.value_or(0), y = section.paddingY.value_or(0);
        auto rows = MakeFlex(false, 0, xaml::Thickness{x, y, x, y});
        rows.Name(kPlainSection);
        rows.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        MarkFullWidth(rows);
        children(Parent::Aligned(rows, xaml::HorizontalAlignment::Stretch, std::nullopt), ctx);
        p.Add(rows);
        return;
    }
    auto form = currentForm;
    auto x = section.paddingX ? section.paddingX : form ? form->paddingX : std::nullopt;
    auto y = section.paddingY ? section.paddingY : form ? form->paddingY : std::nullopt;
    auto least = form ? form->rowHeight : std::nullopt;
    controls::StackPanel group;
    group.Spacing(4);
    group.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    SetRole(group, L"bern-fill-width");
    if (title) {
        auto heading = TextOf(Bound(ctx, title));
        heading.Margin(xaml::Thickness{1, 0, 0, 4});
        if (auto style = Styles::TextStyle("strong")) heading.Style(style);
        group.Children().Append(heading);
    }
    controls::StackPanel rows;
    rows.Spacing(kWinUI ? 4 : 2);
    group.Children().Append(rows);
    if (footer) {
        auto note = TextOf(Bound(ctx, footer));
        note.Margin(xaml::Thickness{1, 4, 0, 0});
        if (auto style = Styles::TextStyle("caption")) note.Style(style);
        Secondary(note);
        group.Children().Append(note);
    }
    children(Parent::OfList(rows), ctx);
    // The rows' insets and least height, from the section or its form,
    // also for rows that come later.
    if (x || y || least) {
        auto apply = [weak = winrt::make_weak(rows), x, y, least] {
            auto panel = weak.get();
            if (!panel) return;
            for (auto child : panel.Children())
                if (auto card = child.try_as<controls::Border>()) {
                    xaml::Thickness padding{x.value_or(16), y.value_or(12), x.value_or(16), y.value_or(12)};
                    if (card.Padding() != padding) card.Padding(padding);
                    double minimum = least ? *least : y ? 0.0 : 56.0;
                    if (card.MinHeight() != minimum) card.MinHeight(minimum);
                }
        };
        apply();
        rows.SizeChanged([apply](auto&&, auto&&) { apply(); });
    }
    p.Add(group);
}

/// A parent for a toolbar holder that bumps `page->version` whenever items
/// are inserted or removed, including through conditional branches.
inline Parent ToolsParent(controls::Panel const& holder, std::weak_ptr<Page> weakPage) {
    auto items = Children::Of(holder);
    auto origInsert = items->insert;
    auto origRemove = items->remove;
    items->insert = [origInsert, weakPage](uint32_t at, xaml::UIElement const& element) {
        // Items stand in the middle of the bar's height; a text after other
        // items stands apart from them, as a title beside the way back.
        if (auto framework = element.try_as<xaml::FrameworkElement>()) {
            framework.VerticalAlignment(xaml::VerticalAlignment::Center);
            if (at > 0 && Unwrapped(element).try_as<controls::TextBlock>()) {
                auto margin = framework.Margin();
                margin.Left = (std::max)(margin.Left, 8.0);
                framework.Margin(margin);
            }
        }
        origInsert(at, element);
        if (auto page = weakPage.lock()) page->version.Bump();
    };
    items->remove = [origRemove, weakPage](uint32_t at) {
        origRemove(at);
        if (auto page = weakPage.lock()) page->version.Bump();
    };
    Parent parent = Parent::Of(holder);
    parent.list = std::move(items);
    return parent;
}

/// Toolbar items for the enclosing page's header.
inline void Toolbar(Parent const&, Ctx const& ctx, Build const& children) {
    if (!ctx.page) return;
    auto holder = ctx.page->AddTools();
    std::weak_ptr<Page> weak = ctx.page;
    Reactive::Run([holder, ctx, weak] {
        auto next = ctx.Shown() ? xaml::Visibility::Visible : xaml::Visibility::Collapsed;
        if (holder.Visibility() != next) {
            holder.Visibility(next);
            if (auto page = weak.lock()) page->version.Bump();
        }
    });
    auto tbCtx = ctx.Toolbar();
    if (ctx.page && ctx.page->inTitleBar) tbCtx.inTitleBar = true;
    children(ToolsParent(holder, weak), tbCtx);
}

/// Toolbar items before a `Spacer`: at the leading end of the header,
/// after its way back. Buttons there go back or up, as the window's own
/// back does: no background until pointed at.
inline void LeadingToolbar(Parent const&, Ctx const& ctx, Build const& children) {
    if (!ctx.page) return;
    auto holder = ctx.page->AddTools(true);
    if (auto framework = holder.try_as<xaml::FrameworkElement>()) Styles::MakeSubtle(framework);
    std::weak_ptr<Page> weak = ctx.page;
    Reactive::Run([holder, ctx, weak] {
        auto next = ctx.Shown() ? xaml::Visibility::Visible : xaml::Visibility::Collapsed;
        if (holder.Visibility() != next) {
            holder.Visibility(next);
            if (auto page = weak.lock()) page->version.Bump();
        }
    });
    auto tbCtx = ctx.Toolbar();
    if (ctx.page && ctx.page->inTitleBar) tbCtx.inTitleBar = true;
    children(ToolsParent(holder, weak), tbCtx);
}

inline void LanguagePicker(Parent const& p, Ctx const& ctx, char const* id, Str const& label, bool labelHidden = false) {
    auto const& supported = bern::Text::Supported();
    // First "use the system setting", then each language by its own name.
    controls::ComboBox combo;
    combo.MinWidth(p.IsHorizontal() ? 96 : 160);
    FitNarrowCombo(combo);
    combo.Items().Append(winrt::box_value(bern::Text::Tr("bern.language.system")));
    for (auto const& tag : supported) combo.Items().Append(winrt::box_value(bern::Text::Autonym(tag)));
    auto text = Bound(ctx, label);
    auto updating = std::make_shared<bool>(false);
    Reactive::Run([combo, updating] {
        auto const& all = bern::Text::Supported();
        auto found = std::find(all.begin(), all.end(), bern::Text::Language());
        int index = bern::Text::FollowsSystem() ? 0 : found == all.end() ? -1 : static_cast<int>(found - all.begin()) + 1;
        auto systemLabel = bern::Text::Tr("bern.language.system");
        UpdatingGuard guard(*updating);
        // The first item names the system setting in the language shown; only
        // replace it when its localized text actually changed.
        bool replaced = false;
        if (combo.Items().Size() > 0) {
            auto existing = combo.Items().GetAt(0).try_as<winrt::hstring>();
            if (!existing || *existing != systemLabel) {
                combo.Items().SetAt(0, winrt::box_value(systemLabel));
                replaced = true;
            }
        }
        if (replaced && index == 0 && combo.SelectedIndex() == 0) combo.SelectedIndex(-1);
        if (replaced || combo.SelectedIndex() != index) combo.SelectedIndex(index);
    });
    combo.SelectionChanged([weak = winrt::make_weak(combo), updating](auto&&, auto&&) {
        auto combo = weak.get();
        if (!combo || *updating || combo.SelectedIndex() < 0) return;
        int index = combo.SelectedIndex();
        // Text bindings update after the selection change finishes.
        if (index == 0) {
            Host::Post([] { bern::Text::FollowSystem(); });
            return;
        }
        auto const& all = bern::Text::Supported();
        if (static_cast<size_t>(index - 1) >= all.size()) return;
        auto tag = all[index - 1];
        Host::Post([tag] { bern::Text::SetLanguage(tag); });
    });
    BindName(combo, text);
    if (labelHidden) p.Add(combo);
    else if (p.isList) p.Add(LabeledCard(text, combo));
    else p.Add(Stacked(text, combo));
    Controls::Register(ctx, id, "picker", text, nullptr,
        Actions{.select = [](std::string const& tag) {
                    if (tag == "system") {
                        bern::Text::FollowSystem();
                        return true;
                    }
                    return bern::Text::SetLanguage(tag);
                },
            .value = [] { return std::optional<std::string>(bern::Text::PeekLanguage()); }});
}

/// An item of a menu; empty entries are dividers.

/// A shortcut as Windows writes it: `cmd+shift+k` is Ctrl+Shift+K.
inline winrt::hstring ShortcutText(char const* keys) {
    std::string text, part;
    std::string all = keys ? keys : "";
    std::vector<std::string> parts;
    for (char c : all + "+") {
        if (c == '+') {
            if (!part.empty()) parts.push_back(part);
            part.clear();
        } else {
            part += c;
        }
    }
    // Windows names some keys in words of its own, and the space bar in the
    // interface's language.
    static std::map<std::string, std::string> const words{
        {"escape", "Esc"}, {"return", "Enter"}, {"tab", "Tab"}, {"delete", "Backspace"}, {"up", "↑"}, {"down", "↓"},
        {"left", "←"}, {"right", "→"}, {"home", "Home"}, {"end", "End"}, {"pageup", "PgUp"}, {"pagedown", "PgDn"},
    };
    for (size_t i = 0; i < parts.size(); ++i) {
        auto const& word = parts[i];
        bool last = i + 1 == parts.size();
        std::string name = !last && (word == "cmd" || word == "ctrl") ? "Ctrl" : !last && word == "alt" ? "Alt" : !last && word == "shift" ? "Shift"
            : word == "space" ? Utf8(bern::Text::Tr("bern.shortcut.space"))
            : words.contains(word) ? words.at(word)
            : word.size() == 1 ? std::string(1, static_cast<char>(std::toupper(static_cast<unsigned char>(word[0]))))
            : std::string(1, static_cast<char>(std::toupper(static_cast<unsigned char>(word[0])))) + word.substr(1);
        if (word == "ctrl" && !last && std::find(parts.begin(), parts.end(), "cmd") != parts.end()) continue;
        text += (text.empty() ? "" : "+") + name;
    }
    return Wide(text);
}

/// How a menu's button looks: its icon alone, and its height.
struct MenuLook {
    bool iconOnly = false;
    std::optional<ControlShape> shape;
    bool hideDisabled = false;
    /// `placement`: `above` or `below` the button; else where Windows puts it.
    char const* placement = nullptr;
    /// `bold`: the label in bold.
    bool bold = false;
};

/// Opens `flyout` above or below what shows it, as `placement` says; it
/// stays where Windows puts it otherwise.
inline void PlaceFlyout(controls::Primitives::FlyoutBase const& flyout, char const* placement) {
    std::string_view where = placement ? placement : "";
    if (where == "above") flyout.Placement(controls::Primitives::FlyoutPlacementMode::Top);
    else if (where == "below") flyout.Placement(controls::Primitives::FlyoutPlacementMode::Bottom);
}

/// An item of a menu, ready before the menu exists: what it shows and
/// what it does.
struct MenuEntry {
    MenuItemDef def;
    Ctx ctx;
    TextFn label;
    std::function<bool()> enabled;
    std::function<bool()> checked;
    ButtonRun run;
};

/// The entries of a menu, `nullopt` for a divider. Each item is registered
/// on its own, so external entries reach it while the menu is closed, and
/// before it was ever made.
inline std::vector<std::optional<MenuEntry>> MenuPlan(Ctx const& ctx, std::vector<std::optional<MenuItemDef>> const& items) {
    std::vector<std::optional<MenuEntry>> plan;
    for (auto const& item : items) {
        if (!item) {
            plan.emplace_back(std::nullopt);
            continue;
        }
        auto const& itemCtx = item->ctx ? *item->ctx : ctx;
        auto label = item->label ? Bound(itemCtx, item->label) : TextFn([] { return winrt::hstring(); });
        auto enabled = Enabled(itemCtx, item->enabled);
        std::function<bool()> checked;
        if (item->checked) checked = [itemCtx, get = item->checked] { return R::Truthy(get(itemCtx)); };
        auto run = RunOf(itemCtx, item->pick, item->files, item->action, item->paste, item->save, item->suggestedName);
        Actions actions{.activate = run.activate, .setFile = run.give, .files = item->files};
        if (checked) actions.value = [checked] { return std::optional<std::string>(checked() ? "checked" : "unchecked"); };
        Controls::Register(itemCtx, item->id, "button", label, enabled, std::move(actions));
        plan.emplace_back(MenuEntry{*item, itemCtx, std::move(label), std::move(enabled), std::move(checked), std::move(run)});
    }
    return plan;
}

/// The items of `plan` in `flyout`, each following what it shows.
inline void MenuItems(controls::MenuFlyout const& flyout, std::vector<std::optional<MenuEntry>> const& plan, bool hideDisabled = false) {
    for (auto const& planned : plan) {
        if (!planned) {
            flyout.Items().Append(controls::MenuFlyoutSeparator());
            continue;
        }
        auto const& item = *planned;
        auto wire = [&](auto const& entry) {
            entry.Language(Wide(bern::Text::PeekLanguage()));
            if (item.def.icon) entry.Icon(Icons::Icon(item.def.icon));
            Reactive::Run([entry, label = item.label] {
                auto lang = Wide(bern::Text::Language());
                if (entry.Language() != lang) entry.Language(lang);
                entry.Text(label());
            });
            if (item.enabled) Reactive::Run([entry, isEnabled = item.enabled, hideDisabled] {
                bool enabled = isEnabled();
                entry.IsEnabled(enabled);
                if (hideDisabled) entry.Visibility(enabled ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
            });
            if (item.def.shortcut) entry.KeyboardAcceleratorTextOverride(ShortcutText(item.def.shortcut));
            if (item.def.boundShortcut)
                Reactive::Run([entry, ctx = item.ctx, keys = item.def.boundShortcut] {
                    entry.KeyboardAcceleratorTextOverride(ShortcutText(Utf8(keys(ctx)).c_str()));
                });
        };
        if (item.checked) {
            controls::ToggleMenuFlyoutItem entry;
            wire(entry);
            Reactive::Run([entry, isChecked = item.checked] { entry.IsChecked(isChecked()); });
            entry.Click([activate = item.run.activate, isChecked = item.checked, weak = winrt::make_weak(entry)](auto&&, auto&&) {
                if (activate) activate();
                // WinUI toggles `IsChecked` on click even when a radio-like action keeps the state unchanged; resync to the source of truth.
                if (auto toggle = weak.get()) toggle.IsChecked(Reactive::Untrack([&] { return isChecked(); }));
            });
            flyout.Items().Append(entry);
        } else {
            controls::MenuFlyoutItem entry;
            wire(entry);
            if (item.run.activate) entry.Click([activate = item.run.activate](auto&&, auto&&) { activate(); });
            flyout.Items().Append(entry);
        }
    }
}

/// The items of a menu in `flyout`, dividers where an item is missing.
inline void MenuEntries(Ctx const& ctx, controls::MenuFlyout const& flyout, std::vector<std::optional<MenuItemDef>> const& items, bool hideDisabled = false) {
    MenuItems(flyout, MenuPlan(ctx, items), hideDisabled);
}

/// Deferred materialization state for a `MenuFlyout`: items and their
/// reactive bindings are built only in `Opening` and released after `Closed`,
/// so rows and buttons with menus allocate zero XAML flyout items while idle.
struct LazyMenuState {
    std::vector<std::optional<MenuEntry>> plan;
    bool hideDisabled = false;
    std::string appearance;
    Win* win = nullptr;
    std::weak_ptr<bool> winAlive;
    std::unique_ptr<Scope> menuScope;
    uint64_t generation = 0;
    bool open = false;
    bool themed = false;
    bool disposed = false;

    void Populate(controls::MenuFlyout const& flyout) {
        if (disposed || !flyout) return;
        ++generation;
        open = true;
#if BERN_WINUI
        if (!themed) {
            ThemeMenu(flyout, appearance, false);
            themed = true;
        }
#else
        Win* liveWin = (win && !winAlive.expired() && !win->closed) ? win : nullptr;
        ThemeMenu(flyout, appearance, false, liveWin);
        themed = true;
#endif
        Clear(flyout);
        menuScope = std::make_unique<Scope>();
        menuScope->Run([&] { MenuItems(flyout, plan, hideDisabled); });
        ApplyMenuItemsLanguage(flyout.Items(), Wide(bern::Text::PeekLanguage()));
    }

    void Clear(controls::MenuFlyout const& flyout) {
        if (menuScope) {
            menuScope->Dispose();
            menuScope.reset();
        }
        if (flyout) flyout.Items().Clear();
    }
};

inline void AttachLazyMenu(controls::MenuFlyout const& flyout, std::shared_ptr<LazyMenuState> const& state,
    std::shared_ptr<bool> const& openOut = nullptr) {
    auto weakFlyout = winrt::make_weak(flyout);
    flyout.Opening([state, weakFlyout](auto&&, auto&&) {
        if (auto menu = weakFlyout.get()) state->Populate(menu);
    });
    if (openOut) {
        flyout.Opened([openOut](auto&&, auto&&) { *openOut = true; });
    }
    flyout.Closed([state, weakFlyout, openOut](auto&&, auto&&) {
        state->open = false;
        if (openOut) *openOut = false;
        uint64_t gen = state->generation;
        // Release items after the closing animation and any item Click handler run.
        Host::Post([state, weakFlyout, gen] {
            if (!state->open && state->generation == gen) state->Clear(weakFlyout.get());
        });
    });
}

/// A context menu: Windows asks for it on a secondary click, on the menu
/// key (Shift+F10) and on pressing and holding with touch or a pen. Neither
/// the `MenuFlyout` nor its items exist until asked for, and its items and
/// reactive scopes are released once the menu closes.
inline void ContextMenuOn(Ctx const& ctx, xaml::UIElement const& element, std::vector<std::optional<MenuItemDef>> const& items) {
    auto state = std::make_shared<LazyMenuState>();
    state->plan = MenuPlan(ctx, items);
    state->appearance = ctx.appearance;
    state->win = ctx.win;
    if (ctx.win) state->winAlive = ctx.win->life;
    auto flyout = std::make_shared<controls::MenuFlyout>(nullptr);
    Reactive::OnImmediateCleanup([state, flyout] {
        state->disposed = true;
        if (*flyout) flyout->Hide();
    });
    Reactive::OnCleanup([state, flyout] {
        if (*flyout) {
            state->Clear(*flyout);
            *flyout = nullptr;
        }
    });
    element.ContextRequested([state, flyout](xaml::UIElement const& sender, xaml::Input::ContextRequestedEventArgs const& args) {
        if (state->disposed) return;
        if (!*flyout) {
            *flyout = controls::MenuFlyout();
            Win* liveWin = (state->win && !state->winAlive.expired() && !state->win->closed) ? state->win : nullptr;
            ThemeMenu(*flyout, state->appearance, false, liveWin);
            state->themed = true;
            AttachLazyMenu(*flyout, state);
        }
        controls::Primitives::FlyoutShowOptions options;
        winrt::Windows::Foundation::Point point{};
        if (args.TryGetPosition(sender, point)) options.Position(point);
        flyout->ShowAt(sender, options);
        args.Handled(true);
    });
}

/// Trailing caption-button room in a top bar that sits under the title bar.
/// Carries invisible glyph masks aligned to the native caption buttons so an
/// enclosing shadowed `Stack` casts matching shadows underneath them while
/// leaving the system buttons untouched.
inline void WindowButtons(Parent const& p, Ctx const& ctx) {
    controls::Grid room;
    room.IsHitTestVisible(false);
    xaml::Automation::AutomationProperties::SetAccessibilityView(room, xaml::Automation::Peers::AccessibilityView::Raw);
    if (Win* win = ctx.win) {
        controls::Grid glyphs;
        glyphs.IsHitTestVisible(false);
        // Sub-LSB opacity keeps XAML text surface realization active for
        // `GetAlphaMask()` while quantizing to zero visible foreground pixels.
        glyphs.Opacity(0.0001);
        SetRole(glyphs, L"bern-shadow-mask");
        media::FontFamily font(bern::OnWindows11() ? L"Segoe Fluent Icons" : L"Segoe MDL2 Assets");
        auto white = media::SolidColorBrush(winrt::Windows::UI::Color{255, 255, 255, 255});
        auto makeGlyph = [&](wchar_t const* text, int col) {
            glyphs.ColumnDefinitions().Append(Column(Star()));
            controls::TextBlock glyph;
            glyph.Text(text);
            glyph.FontFamily(font);
            glyph.FontSize(10.0);
            glyph.Foreground(white);
            glyph.HorizontalAlignment(xaml::HorizontalAlignment::Center);
            glyph.VerticalAlignment(xaml::VerticalAlignment::Center);
            glyph.IsHitTestVisible(false);
            xaml::Automation::AutomationProperties::SetAccessibilityView(glyph, xaml::Automation::Peers::AccessibilityView::Raw);
            controls::Grid::SetColumn(glyph, col);
            glyphs.Children().Append(glyph);
            return glyph;
        };
        auto minGlyph = makeGlyph(L"\uE921", 0);
        auto zoomGlyph = makeGlyph(L"\uE922", 1);
        makeGlyph(L"\uE8BB", 2);
        room.Children().Append(glyphs);
        Reactive::Run([room, glyphs, minGlyph, zoomGlyph, win] {
            bool shown = !win->fullscreen.Get() && !win->owner;
            double inset = shown ? win->rightInset.Get() : 0.0;
#if !BERN_WINUI
            if (shown && inset <= 0) inset = 138.0;
#endif
            double h = shown ? CaptionHeight(win) : 0.0;
            room.Width((std::max)(0.0, inset));
            room.Height((std::max)(0.0, h));
            room.Visibility(inset > 0 ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
            zoomGlyph.Text(win->maximized.Get() ? L"\uE923" : L"\uE922");
            if (win->hwnd) {
                LONG_PTR style = GetWindowLongPtrW(win->hwnd, GWL_STYLE);
                bool hasMin = (style & WS_MINIMIZEBOX) != 0;
                bool hasMax = (style & WS_MAXIMIZEBOX) != 0;
                auto cols = glyphs.ColumnDefinitions();
                cols.GetAt(0).Width(hasMin ? Star() : xaml::GridLength{0, xaml::GridUnitType::Pixel});
                cols.GetAt(1).Width(hasMax ? Star() : xaml::GridLength{0, xaml::GridUnitType::Pixel});
                minGlyph.Visibility(hasMin ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
                zoomGlyph.Visibility(hasMax ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
            }
        });
    } else {
        room.Height(1);
        room.Visibility(xaml::Visibility::Collapsed);
    }
    p.Add(room);
}

/// Shared realization of a menu button backed by a prepared `LazyMenuState`.
inline void MenuWithState(Parent const& p, Ctx const& ctx, char const* id, Str const& label, char const* icon, MenuLook look, std::shared_ptr<LazyMenuState> state) {
    controls::Button button{nullptr};
    auto text = Bound(ctx, label);
    if (look.iconOnly) {
        // An app bar button: no background until pointed at, and no arrow;
        // without an icon it shows the label itself.
        controls::Button plain;
        if (icon) plain.Content(Icons::Icon(icon));
        else if (text) {
            auto label = TextOf(text);
            if (look.bold) label.FontWeight(WeightNamed("bold"));
            plain.Content(label);
        }
        Styles::MakeSubtle(plain);
        if (look.shape && look.shape->height.Given())
            BindLen(ctx, look.shape->height, nullptr, [plain, square = icon != nullptr, capsule = look.shape->capsule](double d) {
                double size = (std::max)(0.0, d);
                // A label keeps its own width.
                if (square) plain.Width(size);
                plain.Height(size);
                plain.MinWidth(0);
                plain.MinHeight(0);
                plain.Padding(square ? xaml::Thickness{0, 0, 0, 0} : xaml::Thickness{10, 0, 10, 0});
                if (capsule) plain.CornerRadius(xaml::CornerRadius{size / 2.0, size / 2.0, size / 2.0, size / 2.0});
            });
        else if (look.shape && look.shape->capsule)
            plain.SizeChanged([](IInspectable const& sender, xaml::SizeChangedEventArgs const& args) {
                auto btn = sender.as<controls::Button>();
                auto s = args.NewSize();
                double r = (std::min)(s.Width, s.Height) * 0.5;
                if (r > 0.0 && std::abs(btn.CornerRadius().TopLeft - r) > 0.25)
                    btn.CornerRadius(xaml::CornerRadius{r, r, r, r});
            });
        if (text && icon && !ctx.hasTooltip) Reactive::Run([plain, text] { SetToolTip(plain, winrt::box_value(text())); });
        button = plain;
    } else {
        controls::DropDownButton drop;
        controls::StackPanel content;
        content.Orientation(controls::Orientation::Horizontal);
        content.Spacing(8);
        if (icon) content.Children().Append(Icons::Icon(icon));
        if (text) {
            auto label = TextOf(text);
            if (look.bold) label.FontWeight(WeightNamed("bold"));
            content.Children().Append(label);
        }
        drop.Content(content);
        ShapeControl(ctx, drop, look.shape);
        button = drop;
    }
    BindName(button, text);
    controls::MenuFlyout flyout;
    PlaceFlyout(flyout, look.placement);
    if (!state->win && ctx.win) {
        state->win = ctx.win;
        state->winAlive = ctx.win->life;
    }
    ThemeMenu(flyout, ctx.appearance, false, ctx.win);
    state->themed = true;
    button.Flyout(flyout);
    auto open = std::make_shared<bool>(false);
    AttachLazyMenu(flyout, state, open);
    Reactive::OnImmediateCleanup([state, flyout] {
        state->disposed = true;
        flyout.Hide();
    });
    Reactive::OnCleanup([state, flyout] {
        state->Clear(flyout);
        state->plan.clear();
    });
    Controls::Register(ctx, id, "menu", text, nullptr,
        Actions{.activate = [weak = winrt::make_weak(button)] {
                    if (auto button = weak.get()) button.Flyout().ShowAt(button);
                },
            .value = [open] { return std::optional<std::string>(*open ? "open" : "closed"); }});
    KeepWidth(button);
    if (p.isList && !ctx.toolbar) p.Add(Card(button));
    else p.Add(button);
}

/// A menu button. Each item is registered on its own, so external entries
/// reach the items while the menu is closed. With `iconOnly` it is an icon
/// button without a background until pointed at, as an app bar button.
inline void Menu(Parent const& p, Ctx const& ctx, char const* id, Str const& label, char const* icon, MenuLook look, std::vector<std::optional<MenuItemDef>> items) {
    auto state = std::make_shared<LazyMenuState>();
    state->plan = MenuPlan(ctx, items);
    state->hideDisabled = look.hideDisabled;
    state->appearance = ctx.appearance;
    MenuWithState(p, ctx, id, label, icon, look, std::move(state));
}

// ---------------------------------------------------------------------------
// DatePicker, TimePicker, EmptyState, Badge, Avatar
// ---------------------------------------------------------------------------

struct BernYMD {
    int64_t year = 2026;
    int64_t month = 1;
    int64_t day = 1;
    bool operator==(BernYMD const& other) const {
        return year == other.year && month == other.month && day == other.day;
    }
    bool operator<(BernYMD const& other) const {
        if (year != other.year) return year < other.year;
        if (month != other.month) return month < other.month;
        return day < other.day;
    }
};

inline BernYMD NormalizeYMD(BernYMD v) {
    if (v.year < 1601 || v.year > 9999) v.year = 2026;
    v.month = (std::clamp)(v.month, int64_t{1}, int64_t{12});
    v.day = (std::clamp)(v.day, int64_t{1}, int64_t{31});
    return v;
}

inline BernYMD YMDFromValue(Value const& v) {
    if (v.kind == Value::Kind::Record && v.Items().size() >= 3) {
        return NormalizeYMD(BernYMD{v.Items()[0].i, v.Items()[1].i, v.Items()[2].i});
    }
    return BernYMD{2026, 1, 1};
}

inline Value ValueFromYMD(BernYMD d) {
    d = NormalizeYMD(d);
    return Value::Record({Value::Int(d.year), Value::Int(d.month), Value::Int(d.day)});
}

inline winrt::Windows::Foundation::DateTime WinRTDateFromYMD(BernYMD d) {
    d = NormalizeYMD(d);
    SYSTEMTIME local{};
    local.wYear = static_cast<WORD>(d.year);
    local.wMonth = static_cast<WORD>(d.month);
    local.wDay = static_cast<WORD>(d.day);
    local.wHour = 12;
    SYSTEMTIME utc{};
    if (!TzSpecificLocalTimeToSystemTime(nullptr, &local, &utc)) utc = local;
    FILETIME ft{};
    SystemTimeToFileTime(&utc, &ft);
    uint64_t ticks = (static_cast<uint64_t>(ft.dwHighDateTime) << 32) | static_cast<uint64_t>(ft.dwLowDateTime);
    return winrt::clock::from_file_time(winrt::file_time{ticks});
}

inline BernYMD YMDFromWinRTDate(winrt::Windows::Foundation::DateTime dt) {
    auto wft = winrt::clock::to_file_time(dt);
    FILETIME ft{};
    ft.dwLowDateTime = static_cast<DWORD>(wft.value & 0xFFFFFFFFu);
    ft.dwHighDateTime = static_cast<DWORD>(wft.value >> 32);
    SYSTEMTIME utc{}, local{};
    FileTimeToSystemTime(&ft, &utc);
    if (!SystemTimeToTzSpecificLocalTime(nullptr, &utc, &local)) local = utc;
    return NormalizeYMD(BernYMD{local.wYear, local.wMonth, local.wDay});
}

inline std::string FormatISODate(BernYMD d) {
    d = NormalizeYMD(d);
    char buf[32];
    snprintf(buf, sizeof(buf), "%04lld-%02lld-%02lld",
        static_cast<long long>(d.year),
        static_cast<long long>(d.month),
        static_cast<long long>(d.day));
    return std::string(buf);
}

inline std::optional<BernYMD> ParseISODate(std::string const& raw) {
    long long y = 0, m = 0, d = 0;
    if (sscanf_s(raw.c_str(), "%lld-%lld-%lld", &y, &m, &d) != 3) return std::nullopt;
    if (y < 1601 || y > 9999 || m < 1 || m > 12 || d < 1 || d > 31) return std::nullopt;
    return YMDFromWinRTDate(WinRTDateFromYMD(BernYMD{y, m, d}));
}

struct DatePickerProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    Act then;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    Get min;
    Get max;
    Get enabled;
    bool labelHidden = false;
};

inline void DatePicker(Parent const& p, Ctx const& ctx, DatePickerProps props) {
    auto model = ModelOf(ctx, props.field, props.then, props.current, props.change);
    if (!model.read) return;
    auto text = Bound(ctx, props.label);
    auto minGetter = props.min;
    auto maxGetter = props.max;
    auto enabledGetter = props.enabled;
    auto clampDate = [ctx, minGetter, maxGetter](BernYMD d) {
        d = NormalizeYMD(d);
        if (minGetter) {
            auto lo = YMDFromValue(minGetter(ctx));
            if (d < lo) d = lo;
        }
        if (maxGetter) {
            auto hi = YMDFromValue(maxGetter(ctx));
            if (hi < d) d = hi;
        }
        return d;
    };
    auto commitDate = [model, clampDate](BernYMD next) {
        next = clampDate(next);
        auto cur = YMDFromValue(model.peek());
        if (!(cur == next)) model.write(ValueFromYMD(next));
    };
    controls::CalendarDatePicker picker;
    picker.MinWidth(160);
    auto updating = std::make_shared<bool>(false);
    Reactive::Run([picker, model, updating] {
        auto d = YMDFromValue(model.read());
        UpdatingGuard guard(*updating);
        picker.Date(WinRTDateFromYMD(d));
    });
    if (minGetter) {
        Reactive::Run([picker, ctx, minGetter] { picker.MinDate(WinRTDateFromYMD(YMDFromValue(minGetter(ctx)))); });
    }
    if (maxGetter) {
        Reactive::Run([picker, ctx, maxGetter] { picker.MaxDate(WinRTDateFromYMD(YMDFromValue(maxGetter(ctx)))); });
    }
    if (enabledGetter) {
        Reactive::Run([picker, ctx, enabledGetter] { picker.IsEnabled(R::Truthy(enabledGetter(ctx))); });
    }
    picker.DateChanged([updating, commitDate](controls::CalendarDatePicker const&, controls::CalendarDatePickerDateChangedEventArgs const& args) {
        if (*updating) return;
        if (auto dt = args.NewDate()) commitDate(YMDFromWinRTDate(dt.Value()));
    });
    BindName(picker, text);
    KeepWidth(picker);
    if (ctx.toolbar || props.labelHidden) p.isList && !ctx.toolbar ? p.Add(Card(picker)) : p.Add(picker);
    else if (p.isList) p.Add(LabeledCard(text, picker));
    else p.Add(Stacked(text, picker));
    Controls::Register(ctx, props.id, "date_picker", text,
        enabledGetter ? std::function<bool()>([ctx, enabledGetter] { return R::Truthy(enabledGetter(ctx)); }) : nullptr,
        Actions{
            .edit = [commitDate](std::string const& s) {
                if (auto parsed = ParseISODate(s)) commitDate(*parsed);
            },
            .value = [model]() -> std::optional<std::string> { return FormatISODate(YMDFromValue(model.peek())); },
        });
}

inline double ClampTimeMinutes(double raw, double minVal, double maxVal, double stepVal) {
    if (!std::isfinite(raw)) return minVal;
    double step = (std::max)(1.0, std::round(stepVal));
    double clamped = (std::clamp)(raw, minVal, maxVal);
    double snapped = minVal + std::round((clamped - minVal) / step) * step;
    return (std::clamp)(std::round(snapped), minVal, maxVal);
}

inline std::string FormatTimeMinutes(double mins) {
    int total = static_cast<int>((std::clamp)(std::isfinite(mins) ? std::round(mins) : 0.0, 0.0, 1439.0));
    char buf[16];
    snprintf(buf, sizeof(buf), "%02d:%02d", total / 60, total % 60);
    return std::string(buf);
}

inline std::optional<double> ParseTimeMinutes(std::string const& raw) {
    int h = 0, m = 0;
    if (sscanf_s(raw.c_str(), "%d:%d", &h, &m) == 2 && h >= 0 && h <= 23 && m >= 0 && m <= 59) {
        return static_cast<double>(h * 60 + m);
    }
    try {
        double v = std::stod(raw);
        if (std::isfinite(v)) return v;
    } catch (...) {}
    return std::nullopt;
}

struct TimePickerProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    Act then;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    double min = 0.0;
    double max = 1439.0;
    double step = 1.0;
    Get enabled;
    bool labelHidden = false;
};

inline void TimePicker(Parent const& p, Ctx const& ctx, TimePickerProps props) {
    auto model = ModelOf(ctx, props.field, props.then, props.current, props.change);
    if (!model.read) return;
    auto text = Bound(ctx, props.label);
    double minVal = (std::clamp)(props.min, 0.0, 1439.0);
    double maxVal = (std::clamp)(props.max, minVal, 1439.0);
    double stepVal = (std::clamp)(std::round(props.step), 1.0, 60.0);
    auto enabledGetter = props.enabled;
    auto commitMinutes = [model, minVal, maxVal, stepVal](double raw) {
        if (!std::isfinite(raw)) return;
        double next = ClampTimeMinutes(raw, minVal, maxVal, stepVal);
        double cur = R::AsDouble(model.peek());
        if (std::abs(cur - next) > 1e-6) model.write(Value::Float(next));
    };
    controls::TimePicker picker;
    picker.MinuteIncrement(static_cast<int32_t>(stepVal));
    auto updating = std::make_shared<bool>(false);
    Reactive::Run([picker, model, updating, minVal, maxVal, stepVal] {
        int mins = static_cast<int>(ClampTimeMinutes(R::AsDouble(model.read()), minVal, maxVal, stepVal));
        UpdatingGuard guard(*updating);
        picker.Time(winrt::Windows::Foundation::TimeSpan{std::chrono::minutes(mins)});
    });
    if (enabledGetter) {
        Reactive::Run([picker, ctx, enabledGetter] { picker.IsEnabled(R::Truthy(enabledGetter(ctx))); });
    }
    picker.TimeChanged([updating, commitMinutes](IInspectable const&, controls::TimePickerValueChangedEventArgs const& args) {
        if (*updating) return;
        auto mins = std::chrono::duration_cast<std::chrono::minutes>(args.NewTime()).count();
        commitMinutes(static_cast<double>(mins));
    });
    BindName(picker, text);
    KeepWidth(picker);
    if (ctx.toolbar || props.labelHidden) p.isList && !ctx.toolbar ? p.Add(Card(picker)) : p.Add(picker);
    else if (p.isList) p.Add(LabeledCard(text, picker));
    else p.Add(Stacked(text, picker));
    Controls::Register(ctx, props.id, "time_picker", text,
        enabledGetter ? std::function<bool()>([ctx, enabledGetter] { return R::Truthy(enabledGetter(ctx)); }) : nullptr,
        Actions{
            .edit = [commitMinutes](std::string const& s) {
                if (auto parsed = ParseTimeMinutes(s)) commitMinutes(*parsed);
            },
            .setNumber = [commitMinutes](double v) { commitMinutes(v); },
            .value = [model]() -> std::optional<std::string> { return FormatTimeMinutes(R::AsDouble(model.peek())); },
        });
}

struct EmptyStateProps {
    Str title;
    Str message;
    char const* icon = nullptr;
};

inline void EmptyState(Parent const& p, Ctx const& ctx, EmptyStateProps props, Build const& actions) {
    controls::StackPanel box;
    box.Spacing(10);
    box.Padding(xaml::Thickness{24, 24, 24, 24});
    box.HorizontalAlignment(xaml::HorizontalAlignment::Center);
    box.VerticalAlignment(xaml::VerticalAlignment::Center);
    if (props.icon && *props.icon) {
        controls::Viewbox iconBox;
        iconBox.Width(40);
        iconBox.Height(40);
        iconBox.HorizontalAlignment(xaml::HorizontalAlignment::Center);
        auto icon = Icons::Icon(props.icon, 36);
        icon.Opacity(0.55);
        iconBox.Child(icon);
        box.Children().Append(iconBox);
    }
    auto title = Bound(ctx, props.title);
    if (title) {
        auto tb = TextOf(title);
        ApplyTextStyle(tb, "title3");
        tb.FontWeight(WeightNamed("semibold"));
        tb.TextAlignment(xaml::TextAlignment::Center);
        tb.TextWrapping(xaml::TextWrapping::Wrap);
        tb.HorizontalAlignment(xaml::HorizontalAlignment::Center);
        box.Children().Append(tb);
    }
    if (props.message) {
        auto message = Bound(ctx, props.message);
        if (message) {
            auto mb = TextOf(message);
            ApplyTextStyle(mb, "body");
            Secondary(mb);
            mb.TextAlignment(xaml::TextAlignment::Center);
            mb.TextWrapping(xaml::TextWrapping::Wrap);
            mb.HorizontalAlignment(xaml::HorizontalAlignment::Center);
            mb.MaxWidth(360);
            box.Children().Append(mb);
        }
    }
    if (actions) {
        controls::StackPanel row;
        row.Orientation(controls::Orientation::Horizontal);
        row.Spacing(8);
        row.Margin(xaml::Thickness{0, 6, 0, 0});
        row.HorizontalAlignment(xaml::HorizontalAlignment::Center);
        actions(Parent::Of(row), ctx);
        if (row.Children().Size() > 0) box.Children().Append(row);
    }
    controls::Grid wrapper;
    wrapper.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    wrapper.Children().Append(box);
    SetRole(wrapper, L"bern-fill-width");
    p.Add(wrapper);
}

struct BadgeProps {
    Str content;
    char const* tone = "neutral";
    char const* icon = nullptr;
};

inline void Badge(Parent const& p, Ctx const& ctx, BadgeProps props) {
    std::string tone = props.tone ? props.tone : "neutral";
    std::string role = tone == "accent" ? "accent"
        : tone == "success" ? "status.success"
        : tone == "warning" ? "status.warning"
        : tone == "error" ? "status.error"
        : "text.secondary";
    controls::Border pill;
    pill.CornerRadius(xaml::CornerRadius{4, 4, 4, 4});
    pill.Padding(xaml::Thickness{8, 2, 8, 2});
    pill.BorderThickness(xaml::Thickness{1, 1, 1, 1});
    pill.HorizontalAlignment(xaml::HorizontalAlignment::Left);
    pill.VerticalAlignment(xaml::VerticalAlignment::Center);
    controls::StackPanel row;
    row.Orientation(controls::Orientation::Horizontal);
    row.Spacing(4);
    row.VerticalAlignment(xaml::VerticalAlignment::Center);
    controls::IconElement iconEl{nullptr};
    if (props.icon && *props.icon) {
        controls::Viewbox iconBox;
        iconBox.Width(12);
        iconBox.Height(12);
        iconEl = Icons::Icon(props.icon, 11);
        iconBox.Child(iconEl);
        row.Children().Append(iconBox);
    }
    auto text = Bound(ctx, props.content);
    auto tb = TextOf(text);
    tb.FontSize(12);
    tb.FontWeight(WeightNamed("semibold"));
    tb.MaxLines(1);
    row.Children().Append(tb);
    pill.Child(row);
    auto win = ctx.win;
    bool neutral = tone == "neutral";
    auto paintBadge = [pill, tb, iconEl, role, neutral, win] {
        bool dark = IsDark(pill);
        auto fg = ColorOf(win, dark, Paint(role.c_str()), 1.0);
        auto bg = ColorOf(win, dark, Paint(neutral ? "text.primary" : role.c_str()), neutral ? 0.08 : 0.14);
        auto br = ColorOf(win, dark, Paint(neutral ? "text.primary" : role.c_str()), neutral ? 0.14 : 0.28);
        pill.Background(media::SolidColorBrush(bg));
        pill.BorderBrush(media::SolidColorBrush(br));
        tb.Foreground(media::SolidColorBrush(fg));
        if (iconEl) iconEl.Foreground(media::SolidColorBrush(fg));
    };
    paintBadge();
    pill.ActualThemeChanged([paintBadge](auto&&, auto&&) { paintBadge(); });
    KeepWidth(pill);
    p.Add(pill);
}

inline winrt::hstring AvatarInitials(std::wstring_view raw) {
    while (!raw.empty() && iswspace(raw.front())) raw.remove_prefix(1);
    while (!raw.empty() && iswspace(raw.back())) raw.remove_suffix(1);
    if (raw.empty()) return L"?";
    std::vector<std::wstring_view> words;
    size_t i = 0;
    while (i < raw.size()) {
        while (i < raw.size() && iswspace(raw[i])) ++i;
        size_t start = i;
        while (i < raw.size() && !iswspace(raw[i])) ++i;
        if (i > start) words.push_back(raw.substr(start, i - start));
    }
    std::wstring out;
    if (words.size() >= 2) {
        out.push_back(towupper(words[0][0]));
        out.push_back(towupper(words[1][0]));
    } else if (raw.size() >= 2 && raw[0] < 128 && raw[1] < 128) {
        out.push_back(towupper(raw[0]));
        out.push_back(towupper(raw[1]));
    } else {
        out.push_back(towupper(raw[0]));
    }
    return winrt::hstring(out);
}

struct AvatarProps {
    Str label;
    char const* source = nullptr;
    Get url;
    Len size;
    char const* shape = "circle";
};

inline void Avatar(Parent const& p, Ctx const& ctx, AvatarProps props) {
    bool rounded = props.shape && std::string_view(props.shape) == "rounded";
    auto label = Bound(ctx, props.label);
    controls::Grid root;
    root.HorizontalAlignment(xaml::HorizontalAlignment::Left);
    root.VerticalAlignment(xaml::VerticalAlignment::Center);
    controls::Border bg;
    bg.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    bg.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    controls::TextBlock initials;
    initials.HorizontalAlignment(xaml::HorizontalAlignment::Center);
    initials.VerticalAlignment(xaml::VerticalAlignment::Center);
    initials.FontWeight(WeightNamed("semibold"));
    bg.Child(initials);
    root.Children().Append(bg);

    static constexpr std::array<std::array<uint8_t, 3>, 6> kPalette = {{
        {59, 130, 246},
        {16, 185, 129},
        {245, 158, 11},
        {139, 92, 246},
        {236, 72, 153},
        {20, 184, 166},
    }};
    auto updateLabel = [label, bg, initials] {
        auto text = label ? label() : winrt::hstring();
        auto utf8 = Utf8(text);
        uint64_t hash = 14695981039346656037ULL;
        for (unsigned char b : utf8) {
            hash ^= b;
            hash *= 1099511628211ULL;
        }
        auto const& rgb = kPalette[hash % kPalette.size()];
        bg.Background(media::SolidColorBrush(winrt::Windows::UI::ColorHelper::FromArgb(56, rgb[0], rgb[1], rgb[2])));
        initials.Foreground(media::SolidColorBrush(winrt::Windows::UI::ColorHelper::FromArgb(255, rgb[0], rgb[1], rgb[2])));
        initials.Text(AvatarInitials(text));
    };
    Reactive::Run(updateLabel);

    Len sideLen = props.size.Given() ? props.size : Len(40.0);
    if (props.source || props.url) {
        controls::Grid imgLayer;
        imgLayer.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        imgLayer.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        Image(Parent::Of(imgLayer), ctx, ImageProps{
            .source = props.source,
            .url = props.url,
            .width = sideLen,
            .height = sideLen,
            .fit = "cover",
        });
        root.Children().Append(imgLayer);
    }

    auto clipRadius = std::make_shared<float>(20.0f);
    auto geometry = RoundedClip(root, [clipRadius](float, float) { return *clipRadius; });
    BindLen(ctx, sideLen, nullptr, [root, bg, initials, geometry, clipRadius, rounded](double d) {
        double s = (std::max)(8.0, d);
        root.Width(s);
        root.Height(s);
        double r = rounded ? (std::max)(4.0, s * 0.22) : s * 0.5;
        *clipRadius = static_cast<float>(r);
        geometry.CornerRadius(float2{*clipRadius, *clipRadius});
        bg.CornerRadius(xaml::CornerRadius{r, r, r, r});
        initials.FontSize((std::max)(10.0, s * 0.38));
    });
    BindName(root, label);
    KeepWidth(root);
    p.Add(root);
}

// ---------------------------------------------------------------------------
// TreeView, SplitPane, Reorderable, BottomSheet, Refreshable
// ---------------------------------------------------------------------------

struct TreeViewProps {
    char const* id = "";
    Str label;
    Get items;
    int key = 0;
    int parent = 0;
    char const* variable = "";
    std::optional<Field> selection;
    std::optional<Field> expanded;
    Act action;
};

inline void TreeView(Parent const& p, Ctx const& ctx, TreeViewProps props, Build row) {
    auto label = Bound(ctx, props.label);
    auto activate = Run(ctx, props.action);
    auto localExpanded = std::make_shared<Cell<std::vector<std::string>>>(std::vector<std::string>{});
    auto lastItems = std::make_shared<std::vector<Value>>();
    auto readExpanded = [ctx, ext = props.expanded, localExpanded]() -> std::vector<std::string> {
        if (ext) {
            std::vector<std::string> out;
            auto list = R::AsList(ctx.Session(ext->session, ext->field));
            out.reserve(list.size());
            for (auto const& v : list) out.push_back(R::KeyText(v));
            return out;
        }
        return localExpanded->Get();
    };
    auto setExpanded = [ctx, ext = props.expanded, localExpanded, lastItems, keyIdx = props.key](std::string const& targetKey, bool open) {
        if (ext && ctx.win) {
            auto current = R::AsList(ctx.win->CellOf(*ext).Peek());
            Values next;
            bool present = false;
            for (auto const& v : current) {
                if (R::KeyText(v) == targetKey) {
                    present = true;
                    if (open) next.push_back(v);
                } else {
                    next.push_back(v);
                }
            }
            if (open && !present) {
                for (auto const& item : *lastItems) {
                    auto kv = R::At(item, {keyIdx});
                    if (R::KeyText(kv) == targetKey) {
                        next.push_back(kv);
                        break;
                    }
                }
            }
            ctx.win->Write(*ext, Value::List(std::move(next)));
        } else {
            auto cur = localExpanded->Peek();
            auto it = std::find(cur.begin(), cur.end(), targetKey);
            if (open && it == cur.end()) cur.push_back(targetKey);
            else if (!open && it != cur.end()) cur.erase(it);
            localExpanded->Set(std::move(cur));
        }
    };
    auto selectKey = [ctx, sel = props.selection, lastItems, keyIdx = props.key](std::string const& wanted) -> bool {
        for (auto const& item : *lastItems) {
            auto kv = R::At(item, {keyIdx});
            if (R::KeyText(kv) == wanted) {
                if (sel && ctx.win) ctx.win->Write(*sel, kv);
                return true;
            }
        }
        return false;
    };

    controls::StackPanel host;
    host.Orientation(controls::Orientation::Vertical);
    host.Spacing(2);
    host.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    auto rowScopes = std::make_shared<std::vector<std::unique_ptr<Scope>>>();
    Reactive::OnCleanup([rowScopes] {
        for (auto& s : *rowScopes) s->Dispose();
        rowScopes->clear();
    });
    std::string varName = props.variable ? props.variable : "";
    auto win = ctx.win;
    Reactive::Run([host, rowScopes, ctx, itemsFn = props.items, keyIdx = props.key, parentIdx = props.parent, varName, sel = props.selection, readExpanded, setExpanded, activate, row, lastItems, win] {
        auto list = R::AsList(itemsFn(ctx));
        auto expanded = readExpanded();
        std::string selectedKey = sel ? R::KeyText(ctx.Session(sel->session, sel->field)) : "";
        Reactive::Untrack([&] {
            *lastItems = list;
            for (auto& s : *rowScopes) s->Dispose();
            rowScopes->clear();
            host.Children().Clear();

            std::unordered_set<std::string> known;
            std::vector<std::string> keys;
            keys.reserve(list.size());
            for (auto const& item : list) {
                auto k = R::KeyText(R::At(item, {keyIdx}));
                known.insert(k);
                keys.push_back(std::move(k));
            }
            std::unordered_map<std::string, std::vector<size_t>> childrenMap;
            std::vector<size_t> roots;
            for (size_t i = 0; i < list.size(); ++i) {
                auto pv = R::At(list[i], {parentIdx});
                if (pv.IsSome()) {
                    auto pk = R::KeyText(pv.Items()[0]);
                    if (known.count(pk) && pk != keys[i]) {
                        childrenMap[pk].push_back(i);
                        continue;
                    }
                }
                roots.push_back(i);
            }
            std::unordered_set<std::string> expSet(expanded.begin(), expanded.end());
            std::unordered_set<std::string> visited;
            std::function<void(std::vector<size_t> const&, int)> visit = [&](std::vector<size_t> const& indices, int depth) {
                for (size_t idx : indices) {
                    auto const& k = keys[idx];
                    if (!visited.insert(k).second) continue;
                    auto itKids = childrenMap.find(k);
                    bool hasKids = itKids != childrenMap.end() && !itKids->second.empty();
                    bool isOpen = expSet.count(k) > 0;
                    bool isSel = sel && selectedKey == k;

                    controls::Border line;
                    line.CornerRadius(xaml::CornerRadius{6, 6, 6, 6});
                    line.Padding(xaml::Thickness{static_cast<double>(8 + depth * 18), 4, 8, 4});
                    line.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
                    if (isSel) {
                        line.Background(media::SolidColorBrush(ColorOf(win, IsDark(host), Paint("accent"), 0.16)));
                    } else {
                        line.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
                    }
                    controls::Grid grid;
                    controls::ColumnDefinition c0, c1;
                    c0.Width(xaml::GridLength{24, xaml::GridUnitType::Pixel});
                    c1.Width(xaml::GridLength{1, xaml::GridUnitType::Star});
                    grid.ColumnDefinitions().Append(c0);
                    grid.ColumnDefinitions().Append(c1);

                    if (hasKids) {
                        controls::Button chev;
                        Styles::MakeSubtle(chev);
                        chev.Width(22);
                        chev.Height(22);
                        chev.Padding(xaml::Thickness{0, 0, 0, 0});
                        chev.Content(Icons::Icon(isOpen ? "chevron.down" : "chevron.right", 11));
                        chev.Click([setExpanded, k, isOpen](auto&&, auto&&) { setExpanded(k, !isOpen); });
                        controls::Grid::SetColumn(chev, 0);
                        grid.Children().Append(chev);
                    }
                    controls::StackPanel contentBox;
                    contentBox.Orientation(controls::Orientation::Horizontal);
                    contentBox.VerticalAlignment(xaml::VerticalAlignment::Center);
                    contentBox.Spacing(6);
                    controls::Grid::SetColumn(contentBox, 1);
                    auto scope = std::make_unique<Scope>();
                    Value itemVal = list[idx];
                    auto rowCtx = ctx.WithKey([k] { return k; }).WithLocal(varName, [itemVal] { return itemVal; });
                    scope->Run([&] { row(Parent::Of(contentBox), rowCtx); });
                    rowScopes->push_back(std::move(scope));
                    grid.Children().Append(contentBox);
                    line.Child(grid);

                    Value keyVal = R::At(list[idx], {keyIdx});
                    line.Tapped([ctx, sel, keyVal](auto&&, auto&&) {
                        if (sel && ctx.win) ctx.win->Write(*sel, keyVal);
                    });
                    if (activate) {
                        line.DoubleTapped([ctx, sel, keyVal, activate](auto&&, auto&&) {
                            if (sel && ctx.win) ctx.win->Write(*sel, keyVal);
                            activate();
                        });
                    }
                    host.Children().Append(line);
                    if (hasKids && isOpen) visit(itKids->second, depth + 1);
                }
            };
            visit(roots, 0);
            return 0;
        });
    });

    BindName(host, label);
    SetRole(host, L"bern-fill-width");
    p.Add(host);
    Controls::Register(ctx, props.id, "tree_view", label, nullptr,
        Actions{
            .activate = activate,
            .edit = [setExpanded, readExpanded](std::string const& cmd) {
                auto colon = cmd.find(':');
                if (colon == std::string::npos) {
                    auto cur = readExpanded();
                    bool open = std::find(cur.begin(), cur.end(), cmd) != cur.end();
                    setExpanded(cmd, !open);
                    return;
                }
                std::string op = cmd.substr(0, colon);
                std::string k = cmd.substr(colon + 1);
                if (op == "expand") setExpanded(k, true);
                else if (op == "collapse") setExpanded(k, false);
                else if (op == "toggle") {
                    auto cur = readExpanded();
                    bool open = std::find(cur.begin(), cur.end(), k) != cur.end();
                    setExpanded(k, !open);
                }
            },
            .select = selectKey,
            .value = [ctx, sel = props.selection]() -> std::optional<std::string> {
                if (!sel || !ctx.win) return std::nullopt;
                return R::KeyText(ctx.win->CellOf(*sel).Peek());
            },
        });
}

struct SplitPaneProps {
    char const* id = nullptr;
    bool vertical = false;
    std::optional<Field> ratio;
    Len minFirst;
    Len minSecond;
};

inline void SplitPane(Parent const& p, Ctx const& ctx, SplitPaneProps props, Build first, Build second) {
    bool vertical = props.vertical;
    auto localRatio = std::make_shared<Cell<double>>(0.5);
    auto minFirstCell = std::make_shared<double>(120.0);
    auto minSecondCell = std::make_shared<double>(120.0);
    auto readRatio = [ctx, ext = props.ratio, localRatio]() -> double {
        double v = ext ? R::AsDouble(ctx.Session(ext->session, ext->field)) : localRatio->Get();
        return std::isfinite(v) ? (std::clamp)(v, 0.05, 0.95) : 0.5;
    };
    auto peekRatio = [ctx, ext = props.ratio, localRatio]() -> double {
        double v = (ext && ctx.win) ? R::AsDouble(ctx.win->CellOf(*ext).Peek()) : localRatio->Peek();
        return std::isfinite(v) ? (std::clamp)(v, 0.05, 0.95) : 0.5;
    };
    auto writeRatio = [ctx, ext = props.ratio, localRatio](double next) {
        double v = std::isfinite(next) ? (std::clamp)(next, 0.05, 0.95) : 0.5;
        if (ext && ctx.win) ctx.win->Write(*ext, Value::Float(v));
        else localRatio->Set(v);
    };

    controls::Grid grid;
    grid.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    grid.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    grid.MinHeight(vertical ? 248.0 : 120.0);

    controls::Grid pane1, pane2;
    SetRole(pane1, L"bern-frame");
    SetRole(pane2, L"bern-frame");
    pane1.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    pane1.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    pane2.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    pane2.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    auto attachPaneClip = [](controls::Grid const& pane) {
        media::RectangleGeometry clip;
        auto lastW = std::make_shared<float>(-1.0f);
        auto lastH = std::make_shared<float>(-1.0f);
        pane.SizeChanged([clip, lastW, lastH](auto const& sender, auto const&) {
            auto fe = sender.template as<xaml::FrameworkElement>();
            float w = static_cast<float>(fe.ActualWidth());
            float h = static_cast<float>(fe.ActualHeight());
            if (!(w > 0.0f && h > 0.0f)) return;
            if (std::abs(w - *lastW) <= 0.5f && std::abs(h - *lastH) <= 0.5f && fe.Clip()) return;
            *lastW = w;
            *lastH = h;
            clip.Rect({0.0f, 0.0f, w, h});
            if (!fe.Clip()) fe.Clip(clip);
        });
    };
    attachPaneClip(pane1);
    attachPaneClip(pane2);
#if BERN_WINUI && BERN_FIRST_FRAME
    // Claim before descending so nested splits are always built normally.
    bool const stage = ctx.win && ctx.win->initialChromePending && ctx.win->unifiedMenuBar
        && ctx.win->menuBar && Reactive::current && !std::exchange(ctx.win->initialSplitClaimed, true);
#endif
    first(Parent::Aligned(pane1, xaml::HorizontalAlignment::Stretch, xaml::VerticalAlignment::Stretch), ctx);
    second(Parent::Aligned(pane2, xaml::HorizontalAlignment::Stretch, xaml::VerticalAlignment::Stretch), ctx);

    controls::Border splitter;
    splitter.Background(media::SolidColorBrush(winrt::Windows::UI::Colors::Transparent()));
    splitter.ManipulationMode(xaml::Input::ManipulationModes::None);
#if BERN_WINUI
    splitter.as<xaml::IUIElementProtected>().ProtectedCursor(
        winrt::Microsoft::UI::Input::InputSystemCursor::Create(
            vertical
                ? winrt::Microsoft::UI::Input::InputSystemCursorShape::SizeNorthSouth
                : winrt::Microsoft::UI::Input::InputSystemCursorShape::SizeWestEast));
#endif
    controls::Border bar;
    bar.Background(media::SolidColorBrush(ColorOf(ctx.win, IsDark(grid), Paint("text.primary"), 0.14)));
    if (vertical) {
        splitter.Height(8);
        splitter.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        bar.Height(1);
        bar.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        bar.VerticalAlignment(xaml::VerticalAlignment::Center);
    } else {
        splitter.Width(8);
        splitter.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        bar.Width(1);
        bar.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        bar.HorizontalAlignment(xaml::HorizontalAlignment::Center);
    }
    splitter.Child(bar);

    if (vertical) {
        controls::RowDefinition r0, r1, r2;
        r0.Height(xaml::GridLength{0.5, xaml::GridUnitType::Star});
        r1.Height(xaml::GridLength{8, xaml::GridUnitType::Pixel});
        r2.Height(xaml::GridLength{0.5, xaml::GridUnitType::Star});
        grid.RowDefinitions().Append(r0);
        grid.RowDefinitions().Append(r1);
        grid.RowDefinitions().Append(r2);
        controls::Grid::SetRow(pane1, 0);
        controls::Grid::SetRow(splitter, 1);
        controls::Grid::SetRow(pane2, 2);
    } else {
        controls::ColumnDefinition c0, c1, c2;
        c0.Width(xaml::GridLength{0.5, xaml::GridUnitType::Star});
        c1.Width(xaml::GridLength{8, xaml::GridUnitType::Pixel});
        c2.Width(xaml::GridLength{0.5, xaml::GridUnitType::Star});
        grid.ColumnDefinitions().Append(c0);
        grid.ColumnDefinitions().Append(c1);
        grid.ColumnDefinitions().Append(c2);
        controls::Grid::SetColumn(pane1, 0);
        controls::Grid::SetColumn(splitter, 1);
        controls::Grid::SetColumn(pane2, 2);
    }
    auto weakGrid = winrt::make_weak(grid);
#if BERN_WINUI && BERN_FIRST_FRAME
    // Build the native title bar with the splitter in place. Insert the
    // panels during Loading. A synchronous window action in either builder
    // consumes initialChromePending and requires the whole tree now.
    if (stage && ctx.win->initialChromePending && !ctx.win->closed) {
        grid.Children().Append(splitter);
        ctx.win->attachInitialPanes = [weakGrid, pane1, pane2] {
            if (auto target = weakGrid.get()) {
                target.Children().Append(pane2);
                target.Children().InsertAt(0, pane1);
            }
        };
        Reactive::OnImmediateCleanup([win = ctx.win, alive = std::weak_ptr<bool>(ctx.win->life)] {
            if (!alive.expired()) win->attachInitialPanes = nullptr;
        });
    } else
#endif
    {
        grid.Children().Append(pane1);
        grid.Children().Append(splitter);
        grid.Children().Append(pane2);
    }

    auto lastAppliedEff = std::make_shared<double>(-1.0);
    auto applySplit = [weakGrid, vertical, minFirstCell, minSecondCell, lastAppliedEff](double r) {
        auto g = weakGrid.get();
        if (!g) return;
        double clamped = (std::clamp)(r, 0.05, 0.95);
        double total = vertical ? g.ActualHeight() : g.ActualWidth();
        double eff = clamped;
        if (std::isfinite(total) && total > 8.0) {
            double usable = (std::max)(1.0, total - 8.0);
            double minSum = *minFirstCell + *minSecondCell;
            if (usable <= minSum && minSum > 0.0) {
                eff = (std::clamp)(*minFirstCell / minSum, 0.05, 0.95);
            } else {
                double lo = (std::min)(0.9, (std::max)(0.05, *minFirstCell / usable));
                double hi = (std::max)(lo, (std::min)(0.95, 1.0 - (*minSecondCell / usable)));
                eff = (std::clamp)(clamped, lo, hi);
            }
        }
        if (*lastAppliedEff >= 0.0 && std::abs(eff - *lastAppliedEff) <= 1e-4) return;
        *lastAppliedEff = eff;
        if (vertical) {
            g.RowDefinitions().GetAt(0).Height(xaml::GridLength{eff, xaml::GridUnitType::Star});
            g.RowDefinitions().GetAt(2).Height(xaml::GridLength{1.0 - eff, xaml::GridUnitType::Star});
        } else {
            g.ColumnDefinitions().GetAt(0).Width(xaml::GridLength{eff, xaml::GridUnitType::Star});
            g.ColumnDefinitions().GetAt(2).Width(xaml::GridLength{1.0 - eff, xaml::GridUnitType::Star});
        }
    };
    if (props.minFirst.Given()) {
        BindLen(ctx, props.minFirst, nullptr, [minFirstCell, applySplit, peekRatio](double d) {
            *minFirstCell = (std::max)(24.0, d);
            applySplit(peekRatio());
        });
    }
    if (props.minSecond.Given()) {
        BindLen(ctx, props.minSecond, nullptr, [minSecondCell, applySplit, peekRatio](double d) {
            *minSecondCell = (std::max)(24.0, d);
            applySplit(peekRatio());
        });
    }
    grid.SizeChanged([applySplit, peekRatio](auto&&, auto&&) {
        applySplit(peekRatio());
    });
    Reactive::Run([readRatio, applySplit] { applySplit(readRatio()); });

    struct Drag {
        bool dragging = false;
        bool hovering = false;
        std::optional<uint32_t> pointerId;
    };
    auto drag = std::make_shared<Drag>();
    auto weakSplitter = winrt::make_weak(splitter);
    auto weakBar = winrt::make_weak(bar);
    auto updateBar = [win = ctx.win, weakGrid, weakBar, drag]() {
        auto g = weakGrid.get();
        auto b = weakBar.get();
        if (!g || !b) return;
        double alpha = drag->dragging ? 0.55 : (drag->hovering ? 0.32 : 0.14);
        b.Background(media::SolidColorBrush(ColorOf(win, IsDark(g), Paint("text.primary"), alpha)));
    };
    grid.Loaded([updateBar](auto&&, auto&&) { updateBar(); });
    grid.ActualThemeChanged([updateBar](auto&&, auto&&) { updateBar(); });
    auto finishDrag = [drag, updateBar]() {
        if (!drag->dragging) return;
        drag->dragging = false;
        drag->pointerId.reset();
        updateBar();
    };
    splitter.PointerEntered([drag, updateBar, vertical](IInspectable const&, xaml::Input::PointerRoutedEventArgs const&) {
        drag->hovering = true;
        updateBar();
#if !BERN_WINUI
        SetCursor(LoadCursorW(nullptr, vertical ? IDC_SIZENS : IDC_SIZEWE));
#else
        (void)vertical;
#endif
    });
    splitter.PointerExited([drag, updateBar](IInspectable const&, xaml::Input::PointerRoutedEventArgs const&) {
        drag->hovering = false;
        updateBar();
    });
    splitter.PointerPressed([drag, weakSplitter, updateBar](IInspectable const&, xaml::Input::PointerRoutedEventArgs const& args) {
        if (drag->dragging) return;
        if (args.Pointer().PointerDeviceType() == PointerKind::Mouse
            && !args.GetCurrentPoint(nullptr).Properties().IsLeftButtonPressed()) {
            return;
        }
        auto sp = weakSplitter.get();
        if (!sp || !sp.CapturePointer(args.Pointer())) return;
        drag->dragging = true;
        drag->pointerId = args.Pointer().PointerId();
        updateBar();
        args.Handled(true);
    });
    splitter.PointerMoved([drag, weakGrid, vertical, minFirstCell, minSecondCell, writeRatio](IInspectable const&, xaml::Input::PointerRoutedEventArgs const& args) {
#if !BERN_WINUI
        if (drag->hovering || drag->dragging) {
            SetCursor(LoadCursorW(nullptr, vertical ? IDC_SIZENS : IDC_SIZEWE));
        }
#endif
        if (!drag->dragging || !drag->pointerId || args.Pointer().PointerId() != *drag->pointerId) return;
        auto g = weakGrid.get();
        if (!g) return;
        auto pt = args.GetCurrentPoint(g).Position();
        double total = vertical ? g.ActualHeight() : g.ActualWidth();
        double usable = (std::max)(1.0, total - 8.0);
        double pos = (vertical ? pt.Y : pt.X) - 4.0;
        double minSum = *minFirstCell + *minSecondCell;
        if (usable <= minSum && minSum > 0.0) {
            writeRatio((std::clamp)(*minFirstCell / minSum, 0.05, 0.95));
        } else {
            double lo = (std::min)(0.9, (std::max)(0.05, *minFirstCell / usable));
            double hi = (std::max)(lo, (std::min)(0.95, 1.0 - (*minSecondCell / usable)));
            writeRatio((std::clamp)(pos / usable, lo, hi));
        }
        args.Handled(true);
    });
    splitter.PointerReleased([drag, weakSplitter, finishDrag](IInspectable const&, xaml::Input::PointerRoutedEventArgs const& args) {
        if (!drag->dragging || !drag->pointerId || args.Pointer().PointerId() != *drag->pointerId) return;
        args.Handled(true);
        // End drag state before releasing capture: ReleasePointerCapture may raise
        // PointerCaptureLost synchronously, which must see drag->dragging == false.
        finishDrag();
        if (auto sp = weakSplitter.get()) sp.ReleasePointerCapture(args.Pointer());
    });
    splitter.PointerCanceled([drag, weakSplitter, finishDrag, updateBar](IInspectable const&, xaml::Input::PointerRoutedEventArgs const& args) {
        drag->hovering = false;
        if (drag->dragging && (!drag->pointerId || args.Pointer().PointerId() == *drag->pointerId)) {
            finishDrag();
            if (auto sp = weakSplitter.get()) sp.ReleasePointerCapture(args.Pointer());
        } else {
            updateBar();
        }
    });
    splitter.PointerCaptureLost([drag, finishDrag](IInspectable const&, xaml::Input::PointerRoutedEventArgs const& args) {
        if (!drag->dragging) return;
        if (drag->pointerId && args.Pointer().PointerId() != *drag->pointerId) return;
        finishDrag();
    });

    MarkFill(grid);
    p.Add(grid);
    if (props.id && *props.id) {
        std::string idName = props.id;
        Controls::Register(ctx, props.id, "split_pane", [idName] { return Wide(idName); }, nullptr,
            Actions{
                .setNumber = [writeRatio](double v) { writeRatio(v); },
                .value = [peekRatio]() -> std::optional<std::string> {
                    char buf[32];
                    snprintf(buf, sizeof(buf), "%.3f", peekRatio());
                    return std::string(buf);
                },
            });
    }
}

struct ReorderableProps {
    char const* id = "";
    Str label;
    Get items;
    int key = 0;
    char const* variable = "";
    Field from;
    Field to;
    Act action;
};

inline void Reorderable(Parent const& p, Ctx const& ctx, ReorderableProps props, Build row) {
    auto label = Bound(ctx, props.label);
    auto runAction = Run(ctx, props.action);
    auto countCell = std::make_shared<size_t>(0);
    auto commitMove = [ctx, from = props.from, to = props.to, runAction, countCell](int64_t src, int64_t dst) {
        int64_t n = static_cast<int64_t>(*countCell);
        if (src < 0 || src >= n || dst < 0 || dst >= n || src == dst) return;
        if (ctx.win) {
            ctx.win->Write(from, Value::Int(src));
            ctx.win->Write(to, Value::Int(dst));
        }
        if (runAction) runAction();
    };

    // The rows one under another, parted by lines; a row is dragged by the
    // grip at its leading end to its new place, the rows it passes making
    // way, as a Fluent list is reordered. Rows are reconciled by key so
    // reactive item updates do not tear down and rebuild child controls.
    controls::StackPanel host;
    host.Orientation(controls::Orientation::Vertical);
    host.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);

    struct Row {
        std::string key;
        Cell<Value> value;
        std::unique_ptr<Scope> owner;
        controls::Grid item;
        controls::Border divider;
        std::shared_ptr<int64_t> index;
        std::function<void()> cancelDrag;
    };
    struct Drag {
        bool alive = true;
        bool on = false;
        bool pending = false;
        uint64_t pendingGen = 0;
        std::optional<uint32_t> pointerId;
        std::weak_ptr<Row> activeRow;
        double start = 0;
        int64_t target = 0;
    };
    auto rowsByKey = std::make_shared<std::unordered_map<std::string, std::shared_ptr<Row>>>();
    auto orderedRows = std::make_shared<std::vector<std::shared_ptr<Row>>>();
    auto drag = std::make_shared<Drag>();
    auto setRowOffset = [](controls::Grid const& item, double targetY) {
        auto move = item.RenderTransform().as<media::TranslateTransform>();
        if (std::abs(move.Y() - targetY) > 0.1) move.Y(targetY);
    };
    auto resetRowVisuals = [](std::vector<std::shared_ptr<Row>> const& rows) {
        for (auto const& r : rows) {
            if (!r) continue;
            auto move = r->item.RenderTransform().as<media::TranslateTransform>();
            if (move.Y() != 0.0) move.Y(0.0);
            if (controls::Canvas::GetZIndex(r->item) != 0) controls::Canvas::SetZIndex(r->item, 0);
        }
    };
    auto clearPending = [drag, resetRowVisuals](std::vector<std::shared_ptr<Row>> const& rows) {
        if (!drag->pending) return;
        drag->pending = false;
        ++drag->pendingGen;
        resetRowVisuals(rows);
    };
    Reactive::OnCleanup([rowsByKey, orderedRows, drag] {
        drag->alive = false;
        drag->on = false;
        drag->pending = false;
        ++drag->pendingGen;
        drag->pointerId.reset();
        drag->activeRow.reset();
        for (auto& [_, existing] : *rowsByKey) {
            if (existing && existing->owner) existing->owner->Dispose();
        }
        rowsByKey->clear();
        orderedRows->clear();
    });
    std::string varName = props.variable ? props.variable : "";
    Reactive::Run([host, rowsByKey, orderedRows, drag, setRowOffset, resetRowVisuals, clearPending, ctx, itemsFn = props.items, keyIdx = props.key, varName, row, commitMove, countCell] {
        auto list = R::AsList(itemsFn(ctx));
        Reactive::Untrack([&] {
            *countCell = list.size();
            std::unordered_map<std::string, size_t> seenKeys;
            std::unordered_set<std::string> usedKeys;
            std::unordered_map<std::string, std::shared_ptr<Row>> nextByKey;
            nextByKey.reserve(list.size());
            std::vector<std::shared_ptr<Row>> nextRows;
            nextRows.reserve(list.size());

            for (size_t i = 0; i < list.size(); ++i) {
                auto rawKey = R::KeyText(R::At(list[i], {keyIdx}));
                size_t occurrence = seenKeys[rawKey]++;
                std::string uniqueKey = occurrence == 0 ? rawKey : (rawKey + "#" + std::to_string(occurrence));
                while (usedKeys.find(uniqueKey) != usedKeys.end()) {
                    uniqueKey = rawKey + "#" + std::to_string(++occurrence);
                }
                usedKeys.insert(uniqueKey);

                if (auto found = rowsByKey->find(uniqueKey); found != rowsByKey->end()) {
                    auto existing = found->second;
                    existing->value.Set(list[i]);
                    *existing->index = static_cast<int64_t>(i);
                    existing->divider.Visibility(i > 0 ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
                    nextByKey.emplace(uniqueKey, existing);
                    nextRows.push_back(std::move(existing));
                    rowsByKey->erase(found);
                    continue;
                }

                auto created = std::make_shared<Row>(Row{
                    uniqueKey,
                    Cell<Value>(list[i]),
                    std::make_unique<Scope>(),
                    controls::Grid{},
                    controls::Border{},
                    std::make_shared<int64_t>(static_cast<int64_t>(i)),
                    nullptr,
                });
                auto& item = created->item;
                item.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
                item.RenderTransform(media::TranslateTransform{});
                controls::RowDefinition lineRow, bodyRow;
                lineRow.Height(xaml::GridLength{1, xaml::GridUnitType::Auto});
                bodyRow.Height(xaml::GridLength{1, xaml::GridUnitType::Auto});
                item.RowDefinitions().Append(lineRow);
                item.RowDefinitions().Append(bodyRow);

                auto& divider = created->divider;
                divider.Height(1);
                divider.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
                if (auto style = Styles::Themed(L"Border", {{L"Background", Keys::Divider}})) divider.Style(style);
                divider.Visibility(i > 0 ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
                controls::Grid::SetRow(divider, 0);
                item.Children().Append(divider);

                controls::Grid grid;
                controls::Grid::SetRow(grid, 1);
                controls::ColumnDefinition c0, c1;
                c0.Width(xaml::GridLength{1, xaml::GridUnitType::Auto});
                c1.Width(xaml::GridLength{1, xaml::GridUnitType::Star});
                grid.ColumnDefinitions().Append(c0);
                grid.ColumnDefinitions().Append(c1);

                // The grip: focusable ContentControl for keyboard reordering
                // (Up/Down) and pointer-capturing for drag reordering. Using
                // ContentControl instead of Button avoids
                // ButtonBase::OnPointerReleased releasing capture before the
                // drag release handler commits the move.
                controls::ContentControl grip;
                grip.IsTabStop(true);
                grip.MinWidth(0);
                grip.MinHeight(0);
                grip.VerticalAlignment(xaml::VerticalAlignment::Stretch);
                grip.HorizontalContentAlignment(xaml::HorizontalAlignment::Stretch);
                grip.VerticalContentAlignment(xaml::VerticalAlignment::Stretch);
                grip.ManipulationMode(xaml::Input::ManipulationModes::None);
#if BERN_WINUI
                grip.as<xaml::IUIElementProtected>().ProtectedCursor(
                    winrt::Microsoft::UI::Input::InputSystemCursor::Create(winrt::Microsoft::UI::Input::InputSystemCursorShape::SizeNorthSouth));
#else
                auto resizeCursor = [](auto&&, auto&&) { SetCursor(LoadCursorW(nullptr, IDC_SIZENS)); };
                grip.PointerEntered(resizeCursor);
                grip.PointerMoved(resizeCursor);
#endif
                auto glyph = Icons::Icon("line.2.horizontal", 14);
                glyph.VerticalAlignment(xaml::VerticalAlignment::Center);
                if (auto style = Styles::Themed(L"IconElement", {{L"Foreground", Keys::SecondaryText}})) glyph.Style(style);
                controls::Border gripBox;
                gripBox.Background(media::SolidColorBrush(winrt::Windows::UI::Color{0, 0, 0, 0}));
                gripBox.Padding(xaml::Thickness{12, 4, 8, 4});
                gripBox.VerticalAlignment(xaml::VerticalAlignment::Stretch);
                gripBox.Child(glyph);
                grip.Content(gripBox);
                xaml::Automation::AutomationProperties::SetName(grip, L"Reorder");
                controls::Grid::SetColumn(grip, 0);
                grid.Children().Append(grip);

                // A flex row, so a `Spacer` in the row pushes what follows it to
                // the far end of the row, as in any other `Row`.
                auto contentBox = MakeFlex(true, 6);
                contentBox.VerticalAlignment(xaml::VerticalAlignment::Center);
                contentBox.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
                controls::Grid::SetColumn(contentBox, 1);
                auto cell = created->value;
                auto rowCtx = ctx.WithKey([uniqueKey] { return uniqueKey; }).WithLocal(varName, [cell] { return cell.Get(); });
                created->owner->Run([&] { row(Parent::Of(contentBox), rowCtx); });
                grid.Children().Append(contentBox);
                item.Children().Append(grid);

                auto indexCell = created->index;
                auto weakRow = std::weak_ptr<Row>(created);
                auto weakRows = std::weak_ptr<std::vector<std::shared_ptr<Row>>>(orderedRows);
                auto weakHost = winrt::make_weak(host);
                auto weakItem = winrt::make_weak(item);
                // Keyboard reordering when the grip has focus.
                grip.KeyDown([commitMove, indexCell, weakRows](auto&&, xaml::Input::KeyRoutedEventArgs const& args) {
                    auto rows = weakRows.lock();
                    if (!rows) return;
                    int64_t idx = *indexCell;
                    int64_t total = static_cast<int64_t>(rows->size());
                    if (idx < 0 || idx >= total) return;
                    if (args.Key() == winrt::Windows::System::VirtualKey::Up && idx > 0) {
                        args.Handled(true);
                        Host::Post([commitMove, idx] { commitMove(idx, idx - 1); });
                    } else if (args.Key() == winrt::Windows::System::VirtualKey::Down && idx + 1 < total) {
                        args.Handled(true);
                        Host::Post([commitMove, idx] { commitMove(idx, idx + 1); });
                    }
                });
                // Where the dragged row lands for the pointer at `y`; handles
                // rows of varying height by summing real row heights, with
                // midline hysteresis to suppress boundary oscillation.
                auto follow = [weakRows, indexCell, drag, setRowOffset](double y) {
                    auto rows = weakRows.lock();
                    if (!rows) return;
                    int64_t idx = *indexCell;
                    int64_t count = static_cast<int64_t>(rows->size());
                    if (idx < 0 || idx >= count) return;
                    double draggedH = (std::max)(1.0, (*rows)[idx]->item.ActualHeight());
                    double dy = y - drag->start;
                    double minDy = 0, maxDy = 0;
                    for (int64_t j = 0; j < idx; ++j) minDy -= (std::max)(1.0, (*rows)[j]->item.ActualHeight());
                    for (int64_t j = idx + 1; j < count; ++j) maxDy += (std::max)(1.0, (*rows)[j]->item.ActualHeight());
                    double clampedDy = std::clamp(dy, minDy, maxDy);
                    int64_t prevTarget = std::clamp(drag->target, int64_t{0}, count - 1);
                    int64_t target = idx;
                    if (clampedDy > 0) {
                        double acc = 0;
                        for (int64_t j = idx + 1; j < count; ++j) {
                            double h = (std::max)(1.0, (*rows)[j]->item.ActualHeight());
                            double hyst = (std::min)(4.0, h * 0.25);
                            double threshold = acc + h / 2.0 + (prevTarget >= j ? -hyst : hyst);
                            if (clampedDy >= threshold) target = j;
                            acc += h;
                        }
                    } else if (clampedDy < 0) {
                        double acc = 0;
                        for (int64_t j = idx - 1; j >= 0; --j) {
                            double h = (std::max)(1.0, (*rows)[j]->item.ActualHeight());
                            double hyst = (std::min)(4.0, h * 0.25);
                            double threshold = acc + h / 2.0 + (prevTarget <= j ? -hyst : hyst);
                            if (-clampedDy >= threshold) target = j;
                            acc += h;
                        }
                    }
                    drag->target = target;
                    for (int64_t j = 0; j < count; ++j) {
                        double wantY = 0.0;
                        if (j == idx) wantY = clampedDy;
                        else if (idx < j && j <= target) wantY = -draggedH;
                        else if (target <= j && j < idx) wantY = draggedH;
                        setRowOffset((*rows)[j]->item, wantY);
                    }
                };
                auto settle = [weakHost, weakRows, weakRow, indexCell, drag, commitMove, setRowOffset, resetRowVisuals](bool commit) {
                    auto self = weakRow.lock();
                    if (!drag->on || !self || drag->activeRow.lock().get() != self.get()) return;
                    drag->on = false;
                    drag->pointerId.reset();
                    drag->activeRow.reset();
                    int64_t idx = *indexCell;
                    auto target = drag->target;
                    drag->target = idx;
                    auto rows = weakRows.lock();
                    if (commit && target != idx && rows && idx >= 0 && idx < static_cast<int64_t>(rows->size()) && target >= 0
                        && target < static_cast<int64_t>(rows->size())) {
                        // Hold visual landing transforms until the reactive list update
                        // reorders host.Children() in place, then reset in the same frame.
                        int64_t count = static_cast<int64_t>(rows->size());
                        double draggedH = (std::max)(1.0, (*rows)[idx]->item.ActualHeight());
                        double landingDy = 0.0;
                        if (target > idx) {
                            for (int64_t k = idx + 1; k <= target; ++k) {
                                landingDy += (std::max)(1.0, (*rows)[k]->item.ActualHeight());
                            }
                        } else {
                            for (int64_t k = target; k < idx; ++k) {
                                landingDy -= (std::max)(1.0, (*rows)[k]->item.ActualHeight());
                            }
                        }
                        for (int64_t j = 0; j < count; ++j) {
                            double wantY = 0.0;
                            if (j == idx) wantY = landingDy;
                            else if (idx < j && j <= target) wantY = -draggedH;
                            else if (target <= j && j < idx) wantY = draggedH;
                            setRowOffset((*rows)[j]->item, wantY);
                        }
                        drag->pending = true;
                        uint64_t gen = ++drag->pendingGen;
                        Host::After(std::chrono::milliseconds(400), [drag, weakHost, weakRows, resetRowVisuals, gen] {
                            if (!drag->alive || drag->on || !drag->pending || drag->pendingGen != gen) return;
                            drag->pending = false;
                            if (weakHost.get()) {
                                if (auto currentRows = weakRows.lock()) resetRowVisuals(*currentRows);
                            }
                        });
                        // Defer committing outside the grip's own pointer event.
                        Host::Post([commitMove, idx, target] { commitMove(idx, target); });
                        return;
                    }
                    drag->pending = false;
                    ++drag->pendingGen;
                    if (rows) resetRowVisuals(*rows);
                };
                grip.PointerPressed([drag, weakRow, weakRows, clearPending, indexCell, weakItem, weakHost](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const& args) {
                    auto host = weakHost.get();
                    auto item = weakItem.get();
                    auto self = weakRow.lock();
                    if (!host || !item || !self || drag->on) return;
                    auto point = args.GetCurrentPoint(host);
                    if (args.Pointer().PointerDeviceType() == PointerKind::Mouse && !point.Properties().IsLeftButtonPressed()) return;
                    auto grip = sender.as<xaml::UIElement>();
                    if (!grip.CapturePointer(args.Pointer())) return;
                    if (drag->pending) {
                        if (auto rows = weakRows.lock()) clearPending(*rows);
                        else {
                            drag->pending = false;
                            ++drag->pendingGen;
                        }
                    }
                    drag->on = true;
                    drag->activeRow = weakRow;
                    drag->pointerId = args.Pointer().PointerId();
                    drag->start = point.Position().Y;
                    drag->target = *indexCell;
                    controls::Canvas::SetZIndex(item, 1);
                    args.Handled(true);
                });
                grip.PointerMoved([drag, weakRow, follow, weakHost](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
                    auto self = weakRow.lock();
                    if (!drag->on || !self || drag->activeRow.lock().get() != self.get() || !drag->pointerId
                        || args.Pointer().PointerId() != *drag->pointerId) return;
                    if (auto host = weakHost.get()) follow(args.GetCurrentPoint(host).Position().Y);
                    args.Handled(true);
                });
                grip.PointerReleased([drag, weakRow, settle](IInspectable const& sender, xaml::Input::PointerRoutedEventArgs const& args) {
                    auto self = weakRow.lock();
                    if (!drag->on || !self || drag->activeRow.lock().get() != self.get() || !drag->pointerId
                        || args.Pointer().PointerId() != *drag->pointerId) return;
                    args.Handled(true);
                    // Commit before releasing capture: ReleasePointerCapture raises
                    // PointerCaptureLost synchronously, which must see drag->on == false.
                    settle(true);
                    sender.as<xaml::UIElement>().ReleasePointerCapture(args.Pointer());
                });
                auto weakGrip = winrt::make_weak(grip);
                created->cancelDrag = [weakGrip, settle] {
                    settle(false);
                    if (auto g = weakGrip.get()) g.ReleasePointerCaptures();
                };
                grip.PointerCaptureLost([drag, weakRow, settle](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
                    auto self = weakRow.lock();
                    if (!drag->on || !self || drag->activeRow.lock().get() != self.get() || !drag->pointerId
                        || args.Pointer().PointerId() != *drag->pointerId) return;
                    settle(false);
                });
                grip.PointerCanceled([drag, weakRow, settle](auto&&, xaml::Input::PointerRoutedEventArgs const& args) {
                    auto self = weakRow.lock();
                    if (!drag->on || !self || drag->activeRow.lock().get() != self.get() || !drag->pointerId
                        || args.Pointer().PointerId() != *drag->pointerId) return;
                    settle(false);
                });

                nextByKey.emplace(uniqueKey, created);
                nextRows.push_back(std::move(created));
            }

            // Dispose and detach rows whose keys are no longer in the list.
            for (auto& [_, stale] : *rowsByKey) {
                if (stale && stale->cancelDrag) stale->cancelDrag();
                if (stale && stale->owner) stale->owner->Dispose();
                if (stale) {
                    uint32_t at = 0;
                    if (host.Children().IndexOf(stale->item, at)) host.Children().RemoveAt(at);
                }
            }

            bool orderChanged = orderedRows->size() != nextRows.size();
            if (!orderChanged) {
                for (size_t i = 0; i < nextRows.size(); ++i) {
                    if ((*orderedRows)[i].get() != nextRows[i].get()) {
                        orderChanged = true;
                        break;
                    }
                }
            }
            if (orderChanged) {
                for (auto const& r : nextRows) {
                    if (r && r->cancelDrag) r->cancelDrag();
                }
                auto children = host.Children();
                uint32_t nextCount = static_cast<uint32_t>(nextRows.size());
                bool handledSingleMove = false;
                if (children.Size() == nextCount && nextCount >= 2) {
                    std::vector<xaml::UIElement> cur;
                    cur.reserve(nextCount);
                    for (uint32_t i = 0; i < nextCount; ++i) cur.push_back(children.GetAt(i));
                    auto wantAt = [&](uint32_t i) -> xaml::UIElement { return nextRows[i]->item; };
                    uint32_t first = nextCount;
                    uint32_t last = 0;
                    for (uint32_t i = 0; i < nextCount; ++i) {
                        if (cur[i] != wantAt(i)) {
                            if (first == nextCount) first = i;
                            last = i;
                        }
                    }
                    if (first == nextCount) {
                        handledSingleMove = true;
                    } else if (first < last) {
                        bool movedDown = (cur[first] == wantAt(last));
                        for (uint32_t k = first; movedDown && k < last; ++k) {
                            if (cur[k + 1] != wantAt(k)) movedDown = false;
                        }
                        if (movedDown) {
                            children.Move(first, last);
                            handledSingleMove = true;
                        } else {
                            bool movedUp = (cur[last] == wantAt(first));
                            for (uint32_t k = first; movedUp && k < last; ++k) {
                                if (cur[k] != wantAt(k + 1)) movedUp = false;
                            }
                            if (movedUp) {
                                children.Move(last, first);
                                handledSingleMove = true;
                            }
                        }
                    }
                }
                if (!handledSingleMove) {
                    for (uint32_t i = 0; i < nextCount; ++i) {
                        xaml::UIElement want = nextRows[i]->item;
                        if (i < children.Size() && children.GetAt(i) == want) continue;
                        uint32_t at = 0;
                        if (children.IndexOf(want, at)) {
                            if (at != i) children.Move(at, i);
                        } else {
                            children.InsertAt(i, want);
                        }
                    }
                    while (children.Size() > nextRows.size()) {
                        children.RemoveAt(children.Size() - 1);
                    }
                }
            }
            if (drag->pending && !drag->on) {
                drag->pending = false;
                ++drag->pendingGen;
                resetRowVisuals(nextRows);
            } else if (orderChanged) {
                resetRowVisuals(nextRows);
            }

            *rowsByKey = std::move(nextByKey);
            *orderedRows = std::move(nextRows);
            return 0;
        });
    });

    BindName(host, label);
    SetRole(host, L"bern-fill-width");
    p.Add(host);
    Controls::Register(ctx, props.id, "reorderable", label, nullptr,
        Actions{
            .edit = [commitMove](std::string const& s) {
                long long a = -1, b = -1;
                if (sscanf_s(s.c_str(), "%lld:%lld", &a, &b) == 2 || sscanf_s(s.c_str(), "%lld->%lld", &a, &b) == 2) {
                    commitMove(static_cast<int64_t>(a), static_cast<int64_t>(b));
                }
            },
            .value = [countCell]() -> std::optional<std::string> { return std::to_string(*countCell); },
        });
}

struct BottomSheetProps {
    char const* detents = "medium";
    bool dragIndicator = true;
    Act dismiss;
};

inline void BottomSheet(Parent const&, Ctx const& ctx, BottomSheetProps props, Build children) {
    if (!ctx.win || !ctx.win->root) return;
    auto root = ctx.win->root;
    auto dismiss = Run(ctx, props.dismiss);
    std::string detents = props.detents ? props.detents : "medium";
    double heightFrac = detents == "large" ? 0.84 : 0.52;

    controls::Grid overlay;
    overlay.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    overlay.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    overlay.Background(media::SolidColorBrush(winrt::Windows::UI::ColorHelper::FromArgb(110, 0, 0, 0)));

    controls::Border sheet;
    sheet.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    sheet.VerticalAlignment(xaml::VerticalAlignment::Bottom);
    sheet.CornerRadius(xaml::CornerRadius{14, 14, 0, 0});
    sheet.Padding(xaml::Thickness{20, 12, 20, 20});
    sheet.Background(media::SolidColorBrush(ColorOf(ctx.win, IsDark(root), Paint("surface.raised"), 1.0)));
    sheet.BorderBrush(media::SolidColorBrush(ColorOf(ctx.win, IsDark(root), Paint("control.border"), 1.0)));
    sheet.BorderThickness(xaml::Thickness{1, 1, 1, 0});

    controls::StackPanel body;
    body.Orientation(controls::Orientation::Vertical);
    body.Spacing(10);
    if (props.dragIndicator) {
        controls::Border pill;
        pill.Width(36);
        pill.Height(4);
        pill.CornerRadius(xaml::CornerRadius{2, 2, 2, 2});
        pill.HorizontalAlignment(xaml::HorizontalAlignment::Center);
        pill.Margin(xaml::Thickness{0, 0, 0, 6});
        pill.Background(media::SolidColorBrush(ColorOf(ctx.win, IsDark(root), Paint("text.primary"), 0.25)));
        body.Children().Append(pill);
    }
    children(Parent::Of(body), ctx.WithShell());
    controls::ScrollViewer scroller;
    scroller.Content(body);
    sheet.Child(scroller);
    auto updateHeight = [sheet, root, heightFrac] {
        double h = root.ActualHeight();
        if (h > 0) sheet.MaxHeight((std::max)(220.0, h * heightFrac));
    };
    updateHeight();
    auto sizeToken = root.SizeChanged([updateHeight](auto&&, auto&&) { updateHeight(); });

    overlay.Children().Append(sheet);
    overlay.Tapped([overlay, dismiss](IInspectable const&, xaml::Input::TappedRoutedEventArgs const& args) {
        if (args.OriginalSource() == overlay && dismiss) dismiss();
    });
    root.Children().Append(overlay);
    Reactive::OnCleanup([root, overlay, sizeToken] {
        root.SizeChanged(sizeToken);
        uint32_t idx = 0;
        if (root.Children().IndexOf(overlay, idx)) root.Children().RemoveAt(idx);
    });
}

struct RefreshableProps {
    char const* id = "";
    Get refreshing;
    Act action;
};

inline void Refreshable(Parent const& p, Ctx const& ctx, RefreshableProps props, Build children) {
    auto onRefresh = Run(ctx, props.action);
    auto box = MakeFlex(false, 4);

    controls::ProgressBar bar;
    bar.IsIndeterminate(true);
    bar.Height(3);
    bar.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    bar.Visibility(xaml::Visibility::Collapsed);
    if (props.refreshing) {
        Reactive::Run([bar, ctx, refreshing = props.refreshing] {
            bool active = R::Truthy(refreshing(ctx));
            bar.Visibility(active ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);
        });
    }
    box.Children().Append(bar);
    children(Parent::Of(box), ctx);
    p.Add(box);

    std::string idName = props.id ? props.id : "";
    Controls::Register(ctx, props.id, "refreshable", [idName] { return Wide(idName); }, nullptr,
        Actions{
            .activate = onRefresh,
            .value = [ctx, refreshing = props.refreshing]() -> std::optional<std::string> {
                if (!refreshing) return std::string("idle");
                return R::Truthy(refreshing(ctx)) ? std::string("refreshing") : std::string("idle");
            },
        });
}

}
