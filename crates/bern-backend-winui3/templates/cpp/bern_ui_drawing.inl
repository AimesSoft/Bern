// Bern runtime for Windows, XAML part 3 of 7: drawing. A `Canvas` draws
// its shapes, series and patterns with Direct2D into a bitmap at the
// display's scale, shown by an `Image`: the same code in both front ends,
// redrawn when the state it shows, its size, its theme or the accent
// changes. Text marks are shapes behind the lines of a text block, and
// the shadows of styled buttons are blurred shapes behind them.
// Generated build input; do not edit.

namespace B {

namespace Draw {

inline winrt::com_ptr<ID2D1Factory1> const& Factory() {
    static winrt::com_ptr<ID2D1Factory1> factory = [] {
        winrt::com_ptr<ID2D1Factory1> made;
        D2D1_FACTORY_OPTIONS options{};
        D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, __uuidof(ID2D1Factory1), &options, made.put_void());
        return made;
    }();
    return factory;
}

inline winrt::com_ptr<IDWriteFactory> const& TextFactory() {
    static winrt::com_ptr<IDWriteFactory> factory = [] {
        winrt::com_ptr<IDWriteFactory> made;
        DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory), reinterpret_cast<IUnknown**>(made.put()));
        return made;
    }();
    return factory;
}

inline wchar_t const* IconFontFamily() {
    static wchar_t const* family = []() -> wchar_t const* {
        auto dwrite = TextFactory();
        winrt::com_ptr<IDWriteFontCollection> fonts;
        if (dwrite && SUCCEEDED(dwrite->GetSystemFontCollection(fonts.put()))) {
            UINT32 index = 0;
            BOOL exists = FALSE;
            if (SUCCEEDED(fonts->FindFamilyName(L"Segoe Fluent Icons", &index, &exists)) && exists)
                return L"Segoe Fluent Icons";
        }
        return L"Segoe MDL2 Assets";
    }();
    return family;
}

inline winrt::com_ptr<ID2D1PathGeometry> BuildSvgPathGeometry(wchar_t const* d, double scale, double offsetX, double offsetY) {
    if (!d || !*d || !Factory()) return nullptr;
    winrt::com_ptr<ID2D1PathGeometry> geometry;
    if (FAILED(Factory()->CreatePathGeometry(geometry.put()))) return nullptr;
    winrt::com_ptr<ID2D1GeometrySink> sink;
    if (FAILED(geometry->Open(sink.put()))) return nullptr;
    sink->SetFillMode(D2D1_FILL_MODE_ALTERNATE);

    auto pt = [scale, offsetX, offsetY](double x, double y) -> D2D1_POINT_2F {
        return D2D1::Point2F(static_cast<float>(offsetX + x * scale), static_cast<float>(offsetY + y * scale));
    };
    auto skipWsComma = [](wchar_t const*& p) {
        while (*p == L' ' || *p == L'\t' || *p == L'\n' || *p == L'\r' || *p == L',') ++p;
    };
    auto hasNumber = [&](wchar_t const* p) {
        skipWsComma(p);
        return *p == L'+' || *p == L'-' || *p == L'.' || (*p >= L'0' && *p <= L'9');
    };
    auto nextNumber = [&](wchar_t const*& p, double& out) -> bool {
        skipWsComma(p);
        wchar_t const* s = p;
        double sign = 1.0;
        if (*s == L'-') { sign = -1.0; ++s; }
        else if (*s == L'+') { ++s; }
        double val = 0.0;
        bool anyDigit = false;
        while (*s >= L'0' && *s <= L'9') {
            val = val * 10.0 + (*s - L'0');
            ++s;
            anyDigit = true;
        }
        if (*s == L'.') {
            ++s;
            double frac = 0.1;
            while (*s >= L'0' && *s <= L'9') {
                val += (*s - L'0') * frac;
                frac *= 0.1;
                ++s;
                anyDigit = true;
            }
        }
        if (!anyDigit) return false;
        if (*s == L'e' || *s == L'E') {
            wchar_t const* e = s + 1;
            int expSign = 1;
            if (*e == L'-') { expSign = -1; ++e; }
            else if (*e == L'+') { ++e; }
            int expVal = 0;
            bool expDigits = false;
            while (*e >= L'0' && *e <= L'9') {
                expVal = expVal * 10 + (*e - L'0');
                ++e;
                expDigits = true;
            }
            if (expDigits) {
                val *= std::pow(10.0, expSign * expVal);
                s = e;
            }
        }
        out = sign * val;
        p = s;
        return true;
    };

    wchar_t const* p = d;
    wchar_t cmd = 0;
    double curX = 0, curY = 0, subX = 0, subY = 0;
    double lastCtrlX = 0, lastCtrlY = 0, lastQuadX = 0, lastQuadY = 0;
    bool inFigure = false, hasCubic = false, hasQuad = false;

    while (*p) {
        skipWsComma(p);
        if (!*p) break;
        if ((*p >= L'A' && *p <= L'Z') || (*p >= L'a' && *p <= L'z')) {
            cmd = *p++;
        } else if (!cmd || !hasNumber(p)) {
            break;
        }
        bool rel = (cmd >= L'a' && cmd <= L'z');
        wchar_t op = rel ? static_cast<wchar_t>(cmd - L'a' + L'A') : cmd;
        if (op == L'Z') {
            if (inFigure) {
                sink->EndFigure(D2D1_FIGURE_END_CLOSED);
                inFigure = false;
            }
            curX = subX;
            curY = subY;
            hasCubic = false;
            hasQuad = false;
            cmd = 0;
            continue;
        }
        double a = 0, b = 0, c = 0, e = 0, f = 0, g = 0;
        if (op == L'M') {
            if (!nextNumber(p, a) || !nextNumber(p, b)) break;
            if (rel) { a += curX; b += curY; }
            if (inFigure) sink->EndFigure(D2D1_FIGURE_END_OPEN);
            sink->BeginFigure(pt(a, b), D2D1_FIGURE_BEGIN_FILLED);
            inFigure = true;
            curX = subX = a;
            curY = subY = b;
            hasCubic = false;
            hasQuad = false;
            cmd = rel ? L'l' : L'L';
        } else if (op == L'L') {
            if (!nextNumber(p, a) || !nextNumber(p, b)) break;
            if (rel) { a += curX; b += curY; }
            if (inFigure) sink->AddLine(pt(a, b));
            curX = a;
            curY = b;
            hasCubic = false;
            hasQuad = false;
        } else if (op == L'H') {
            if (!nextNumber(p, a)) break;
            if (rel) a += curX;
            if (inFigure) sink->AddLine(pt(a, curY));
            curX = a;
            hasCubic = false;
            hasQuad = false;
        } else if (op == L'V') {
            if (!nextNumber(p, b)) break;
            if (rel) b += curY;
            if (inFigure) sink->AddLine(pt(curX, b));
            curY = b;
            hasCubic = false;
            hasQuad = false;
        } else if (op == L'C') {
            if (!nextNumber(p, a) || !nextNumber(p, b) || !nextNumber(p, c) || !nextNumber(p, e) || !nextNumber(p, f) || !nextNumber(p, g)) break;
            if (rel) { a += curX; b += curY; c += curX; e += curY; f += curX; g += curY; }
            if (inFigure) sink->AddBezier(D2D1::BezierSegment(pt(a, b), pt(c, e), pt(f, g)));
            lastCtrlX = c;
            lastCtrlY = e;
            curX = f;
            curY = g;
            hasCubic = true;
            hasQuad = false;
        } else if (op == L'S') {
            if (!nextNumber(p, c) || !nextNumber(p, e) || !nextNumber(p, f) || !nextNumber(p, g)) break;
            if (rel) { c += curX; e += curY; f += curX; g += curY; }
            double x1 = hasCubic ? (2.0 * curX - lastCtrlX) : curX;
            double y1 = hasCubic ? (2.0 * curY - lastCtrlY) : curY;
            if (inFigure) sink->AddBezier(D2D1::BezierSegment(pt(x1, y1), pt(c, e), pt(f, g)));
            lastCtrlX = c;
            lastCtrlY = e;
            curX = f;
            curY = g;
            hasCubic = true;
            hasQuad = false;
        } else if (op == L'Q') {
            if (!nextNumber(p, a) || !nextNumber(p, b) || !nextNumber(p, c) || !nextNumber(p, e)) break;
            if (rel) { a += curX; b += curY; c += curX; e += curY; }
            if (inFigure) sink->AddQuadraticBezier(D2D1::QuadraticBezierSegment(pt(a, b), pt(c, e)));
            lastQuadX = a;
            lastQuadY = b;
            curX = c;
            curY = e;
            hasQuad = true;
            hasCubic = false;
        } else if (op == L'T') {
            if (!nextNumber(p, c) || !nextNumber(p, e)) break;
            if (rel) { c += curX; e += curY; }
            double x1 = hasQuad ? (2.0 * curX - lastQuadX) : curX;
            double y1 = hasQuad ? (2.0 * curY - lastQuadY) : curY;
            if (inFigure) sink->AddQuadraticBezier(D2D1::QuadraticBezierSegment(pt(x1, y1), pt(c, e)));
            lastQuadX = x1;
            lastQuadY = y1;
            curX = c;
            curY = e;
            hasQuad = true;
            hasCubic = false;
        } else {
            return nullptr;
        }
    }
    if (inFigure) sink->EndFigure(D2D1_FIGURE_END_OPEN);
    if (FAILED(sink->Close())) return nullptr;
    return geometry;
}

inline winrt::com_ptr<IWICImagingFactory> const& Imaging() {
    static winrt::com_ptr<IWICImagingFactory> factory = [] {
        winrt::com_ptr<IWICImagingFactory> made;
        CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(made.put()));
        return made;
    }();
    return factory;
}

inline D2D1_COLOR_F ColorF(winrt::Windows::UI::Color color, double opacity = 1) {
    return D2D1::ColorF(color.R / 255.0f, color.G / 255.0f, color.B / 255.0f, static_cast<float>(color.A / 255.0 * (std::clamp)(opacity, 0.0, 1.0)));
}

/// A surface to draw on: a WIC bitmap with a Direct2D render target, at
/// `scale` pixels per unit, copied into a XAML bitmap when done.
struct Surface {
    UINT width = 0, height = 0;
    winrt::com_ptr<IWICBitmap> bitmap;
    winrt::com_ptr<ID2D1RenderTarget> target;
    winrt::com_ptr<ID2D1DeviceContext> context;

    bool Begin(double w, double h, double scale) {
        width = static_cast<UINT>((std::max)(1L, std::lround(w * scale)));
        height = static_cast<UINT>((std::max)(1L, std::lround(h * scale)));
        if (!Imaging() || !Factory()) return false;
        if (FAILED(Imaging()->CreateBitmap(width, height, GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad, bitmap.put()))) return false;
        auto properties = D2D1::RenderTargetProperties(D2D1_RENDER_TARGET_TYPE_DEFAULT,
            D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED), static_cast<float>(96 * scale), static_cast<float>(96 * scale));
        if (FAILED(Factory()->CreateWicBitmapRenderTarget(bitmap.get(), properties, target.put()))) return false;
        context = target.try_as<ID2D1DeviceContext>();
        target->BeginDraw();
        target->Clear(D2D1::ColorF(0, 0, 0, 0));
        return true;
    }

    /// Finish drawing and copy the pixels into `into`, made anew when its
    /// size differs.
    bool End(media::Imaging::WriteableBitmap& into) {
        if (FAILED(target->EndDraw())) return false;
        if (!into || static_cast<UINT>(into.PixelWidth()) != width || static_cast<UINT>(into.PixelHeight()) != height)
            into = media::Imaging::WriteableBitmap(static_cast<int32_t>(width), static_cast<int32_t>(height));
        WICRect rect{0, 0, static_cast<INT>(width), static_cast<INT>(height)};
        winrt::com_ptr<IWICBitmapLock> lock;
        if (FAILED(bitmap->Lock(&rect, WICBitmapLockRead, lock.put()))) return false;
        UINT stride = 0, size = 0;
        BYTE* data = nullptr;
        lock->GetStride(&stride);
        lock->GetDataPointer(&size, &data);
        auto buffer = into.PixelBuffer();
        uint8_t* pixels = buffer.data();
        for (UINT row = 0; row < height; ++row) std::memcpy(pixels + row * width * 4, data + row * stride, width * 4);
        into.Invalidate();
        return true;
    }
};

}

// ---------------------------------------------------------------------------
// The average color of pictures, for shapes filled from a picture

namespace Pictures {

/// The mean color of encoded picture bytes, over a 32 × 32 copy.
inline std::optional<winrt::Windows::UI::Color> Average(uint8_t const* bytes, size_t size) {
    auto wic = Draw::Imaging();
    if (!wic || !bytes || !size) return std::nullopt;
    winrt::com_ptr<IStream> stream;
    stream.attach(SHCreateMemStream(bytes, static_cast<UINT>(size)));
    if (!stream) return std::nullopt;
    winrt::com_ptr<IWICBitmapDecoder> decoder;
    if (FAILED(wic->CreateDecoderFromStream(stream.get(), nullptr, WICDecodeMetadataCacheOnDemand, decoder.put()))) return std::nullopt;
    winrt::com_ptr<IWICBitmapFrameDecode> frame;
    if (FAILED(decoder->GetFrame(0, frame.put()))) return std::nullopt;
    winrt::com_ptr<IWICBitmapScaler> scaler;
    if (FAILED(wic->CreateBitmapScaler(scaler.put())) || FAILED(scaler->Initialize(frame.get(), 32, 32, WICBitmapInterpolationModeFant))) return std::nullopt;
    winrt::com_ptr<IWICFormatConverter> converter;
    if (FAILED(wic->CreateFormatConverter(converter.put())) ||
        FAILED(converter->Initialize(scaler.get(), GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, nullptr, 0, WICBitmapPaletteTypeCustom)))
        return std::nullopt;
    std::vector<uint8_t> pixels(32 * 32 * 4);
    if (FAILED(converter->CopyPixels(nullptr, 32 * 4, static_cast<UINT>(pixels.size()), pixels.data()))) return std::nullopt;
    uint64_t red = 0, green = 0, blue = 0;
    for (size_t at = 0; at < pixels.size(); at += 4) {
        blue += pixels[at];
        green += pixels[at + 1];
        red += pixels[at + 2];
    }
    uint64_t count = pixels.size() / 4;
    return winrt::Windows::UI::Color{255, static_cast<uint8_t>(red / count), static_cast<uint8_t>(green / count), static_cast<uint8_t>(blue / count)};
}

/// Whether encoded bytes are a picture this system can decode.
inline bool Decodable(uint8_t const* bytes, size_t size) {
    if (!bytes || !size) return false;
    if (bern_animated_webp_is(bytes, size)) return true;
    auto wic = Draw::Imaging();
    if (!wic) return false;
    winrt::com_ptr<IStream> stream;
    stream.attach(SHCreateMemStream(bytes, static_cast<UINT>(size)));
    winrt::com_ptr<IWICBitmapDecoder> decoder;
    return stream && SUCCEEDED(wic->CreateDecoderFromStream(stream.get(), nullptr, WICDecodeMetadataCacheOnDemand, decoder.put()));
}

/// The bytes at an http(s) address once they come, for as long as `waiter`
/// waits; nothing after that.
inline winrt::Windows::Foundation::IAsyncOperation<winrt::Windows::Storage::Streams::IBuffer> Download(
    std::string url, std::shared_ptr<bern::pictures::Waiter> waiter,
    bern::pictures::Priority priority = bern::pictures::Priority::Normal) {
    if (app && !app->catalog.bundleId.empty()) bern::pictures::SetBundleId(app->catalog.bundleId);
    co_return co_await bern::pictures::Until(
        std::move(url), std::move(waiter),
        [](auto const& bytes) { return Decodable(bytes.data(), bytes.Length()); },
        priority);
}

/// Read a picture's bytes: a `file:` URL from disk, an http(s) one over
/// the network, as long as that takes.
inline winrt::Windows::Foundation::IAsyncOperation<winrt::Windows::Storage::Streams::IBuffer> Read(std::string url) {
    if (auto path = Host::FilePath(url)) {
        auto file = co_await winrt::Windows::Storage::StorageFile::GetFileFromPathAsync(*path);
        co_return co_await winrt::Windows::Storage::FileIO::ReadBufferAsync(file);
    }
    co_return co_await Download(std::move(url), std::make_shared<bern::pictures::Waiter>());
}

struct Entry {
    Cell<std::optional<winrt::Windows::UI::Color>> average;
    bool started = false;
};

inline constexpr size_t kMaxAverageColorEntries = 512;

struct EntryCache {
    using Item = std::pair<std::string, std::shared_ptr<Entry>>;
    std::list<Item> lru;
    std::unordered_map<std::string, std::list<Item>::iterator> index;

    std::shared_ptr<Entry> GetOrCreate(std::string const& url) {
        if (auto found = index.find(url); found != index.end()) {
            lru.splice(lru.end(), lru, found->second);
            return found->second->second;
        }
        auto entry = std::make_shared<Entry>();
        lru.emplace_back(url, entry);
        auto inserted = std::prev(lru.end());
        index.emplace(inserted->first, inserted);
        while (lru.size() > kMaxAverageColorEntries) {
            auto oldest = lru.begin();
            index.erase(oldest->first);
            lru.pop_front();
        }
        return entry;
    }
};

inline EntryCache& Entries() {
    static EntryCache entries;
    return entries;
}

inline winrt::fire_and_forget Load(std::string url, std::shared_ptr<Entry> entry) {
    winrt::apartment_context ui;
    try {
        if (app && !app->catalog.bundleId.empty()) bern::pictures::SetBundleId(app->catalog.bundleId);
        if (auto cached = bern::pictures::MemoryFind(bern::pictures::UrlKey(url)); cached && !cached->empty()) {
            co_await winrt::resume_background();
            auto color = Average(cached->data(), cached->size());
            co_await ui;
            if (color) entry->average.Set(color);
            co_return;
        }
        auto buffer = co_await Read(url);
        if (!buffer || buffer.Length() == 0) co_return;
        co_await winrt::resume_background();
        auto color = Average(buffer.data(), buffer.Length());
        co_await ui;
        if (color) entry->average.Set(color);
    } catch (winrt::hresult_error const& error) {
        Report("picture " + url + ": " + Utf8(error.message()));
    }
}

/// The average color of the picture at `url`, once read; nothing before.
/// Each URL is read once while resident in the bounded LRU cache.
inline std::optional<winrt::Windows::UI::Color> AverageColor(std::optional<std::string> const& url) {
    if (!url) return std::nullopt;
    auto entry = Entries().GetOrCreate(*url);
    if (!entry->started) {
        entry->started = true;
        Load(*url, entry);
    }
    return entry->average.Get();
}

}

/// A declared resource as a `file:` URL, next to the executable.
inline std::optional<std::string> ResourceUrl(char const* name) {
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
    auto url = Host::FileUrl(file);
    if (url.empty()) return std::nullopt;
    return url;
}

// ---------------------------------------------------------------------------
// Canvas

/// A shape in canvas units; without a size it fills the canvas.
struct ShapeOp {
    char const* kind = "rect";
    std::optional<double> x, y, width, height, corner;
    std::optional<Paint> fill;
    std::optional<std::string> fillFrom;
    char const* fade = nullptr;
    std::optional<Paint> stroke;
    std::optional<double> strokeWidth;
    /// Dashes of the stroke that long, with gaps of `dashGap`, by default
    /// as long; none draws it whole.
    std::optional<double> dash, dashGap;
    std::optional<double> opacity;
};

/// Numbers across the canvas width as an area or a line.
struct SeriesOp {
    std::vector<double> values;
    std::optional<double> max;
    bool area = false;
    std::optional<Paint> fill, stroke;
    std::optional<double> strokeWidth, opacity;
};

/// A pattern of `style!` tiled over the canvas.
struct PatternOp {
    PatternDef const* pattern = nullptr;
    std::optional<double> opacity;
};

using DrawOp = std::variant<ShapeOp, SeriesOp, PatternOp>;

namespace Draw {

/// The colors of a drawing: roles in the theme the canvas shows.
struct Colors {
    Win* win = nullptr;
    bool dark = false;
    D2D1_COLOR_F Of(Paint const& paint, double opacity = 1) const { return ColorF(ColorOf(win, dark, paint), opacity); }
};

inline winrt::com_ptr<ID2D1Geometry> ShapeGeometry(ShapeOp const& op, D2D1_RECT_F rect) {
    winrt::com_ptr<ID2D1Geometry> geometry;
    std::string_view kind = op.kind ? op.kind : "rect";
    float width = rect.right - rect.left, height = rect.bottom - rect.top;
    if (kind == "ellipse") {
        winrt::com_ptr<ID2D1EllipseGeometry> ellipse;
        Factory()->CreateEllipseGeometry(D2D1::Ellipse(D2D1::Point2F(rect.left + width / 2, rect.top + height / 2), (std::max)(0.0f, width / 2), (std::max)(0.0f, height / 2)), ellipse.put());
        geometry = ellipse;
    } else {
        float radius = kind == "rounded" ? static_cast<float>(op.corner.value_or(8)) : kind == "capsule" ? (std::min)(width, height) / 2 : 0.0f;
        radius = (std::max)(0.0f, (std::min)({radius, width / 2, height / 2}));
        winrt::com_ptr<ID2D1RoundedRectangleGeometry> rounded;
        Factory()->CreateRoundedRectangleGeometry(D2D1::RoundedRect(rect, radius, radius), rounded.put());
        geometry = rounded;
    }
    return geometry;
}

inline void DrawShape(ID2D1RenderTarget* target, ShapeOp const& op, Colors const& colors, float w, float h) {
    float x = static_cast<float>(op.x.value_or(0)), y = static_cast<float>(op.y.value_or(0));
    float width = static_cast<float>(op.width.value_or(w - x)), height = static_cast<float>(op.height.value_or(h - y));
    auto rect = D2D1::RectF(x, y, x + width, y + height);
    auto geometry = ShapeGeometry(op, rect);
    if (!geometry) return;
    double opacity = op.opacity.value_or(1);
    std::optional<D2D1_COLOR_F> filled;
    if (op.fillFrom) {
        if (auto average = Pictures::AverageColor(op.fillFrom)) filled = ColorF(*average, opacity);
    }
    if (!filled && (op.fill || !op.stroke)) filled = colors.Of(op.fill.value_or(Paint{"fill.strong"}), opacity);
    if (filled) {
        if (op.fade) {
            std::string_view fade = op.fade;
            D2D1_POINT_2F start{x, y}, end{x, y + height};
            if (fade == "up") {
                start = {x, y + height};
                end = {x, y};
            } else if (fade == "left") {
                start = {x + width, y};
                end = {x, y};
            } else if (fade == "right") {
                end = {x + width, y};
            }
            auto clear = *filled;
            clear.a = 0;
            D2D1_GRADIENT_STOP stops[2] = {{0, *filled}, {1, clear}};
            winrt::com_ptr<ID2D1GradientStopCollection> collection;
            target->CreateGradientStopCollection(stops, 2, collection.put());
            winrt::com_ptr<ID2D1LinearGradientBrush> brush;
            target->CreateLinearGradientBrush(D2D1::LinearGradientBrushProperties(start, end), collection.get(), brush.put());
            if (brush) target->FillGeometry(geometry.get(), brush.get());
        } else {
            winrt::com_ptr<ID2D1SolidColorBrush> brush;
            target->CreateSolidColorBrush(*filled, brush.put());
            target->FillGeometry(geometry.get(), brush.get());
        }
    }
    if (op.stroke) {
        winrt::com_ptr<ID2D1SolidColorBrush> brush;
        target->CreateSolidColorBrush(colors.Of(*op.stroke, opacity), brush.put());
        float line = static_cast<float>(op.strokeWidth.value_or(1));
        // Inside the bounds, as the stroke of a frame is.
        auto inset = D2D1::RectF(x + line / 2, y + line / 2, x + width - line / 2, y + height - line / 2);
        auto stroked = ShapeGeometry(op, inset);
        winrt::com_ptr<ID2D1StrokeStyle> style;
        if (op.dash && line > 0) {
            // Direct2D counts dashes in stroke widths.
            float dashes[2] = {static_cast<float>(*op.dash) / line, static_cast<float>(op.dashGap.value_or(*op.dash)) / line};
            static_cast<ID2D1Factory*>(Factory().get())
                ->CreateStrokeStyle(D2D1::StrokeStyleProperties(D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_FLAT, D2D1_LINE_JOIN_MITER, 10.0f, D2D1_DASH_STYLE_CUSTOM, 0.0f), dashes, 2, style.put());
        }
        target->DrawGeometry(stroked.get(), brush.get(), line, style.get());
    }
}

inline void DrawSeries(ID2D1RenderTarget* target, SeriesOp const& op, Colors const& colors, float w, float h) {
    if (op.values.empty()) return;
    double peak = op.max.value_or(*std::max_element(op.values.begin(), op.values.end()));
    double scale = peak > 0 ? peak : 1;
    size_t count = op.values.size();
    float step = count > 1 ? w / static_cast<float>(count - 1) : 0;
    std::vector<D2D1_POINT_2F> points;
    for (size_t i = 0; i < count; ++i)
        points.push_back({count > 1 ? i * step : w / 2, h - h * static_cast<float>((std::clamp)(op.values[i] / scale, 0.0, 1.0))});
    auto path = [&](bool closed) {
        winrt::com_ptr<ID2D1PathGeometry> geometry;
        Factory()->CreatePathGeometry(geometry.put());
        winrt::com_ptr<ID2D1GeometrySink> sink;
        geometry->Open(sink.put());
        sink->BeginFigure(points[0], closed ? D2D1_FIGURE_BEGIN_FILLED : D2D1_FIGURE_BEGIN_HOLLOW);
        for (size_t i = 1; i < points.size(); ++i) sink->AddLine(points[i]);
        if (closed) {
            sink->AddLine({points.back().x, h});
            sink->AddLine({points.front().x, h});
        }
        sink->EndFigure(closed ? D2D1_FIGURE_END_CLOSED : D2D1_FIGURE_END_OPEN);
        sink->Close();
        return geometry;
    };
    double opacity = op.opacity.value_or(1);
    winrt::com_ptr<ID2D1StrokeStyle> round;
    static_cast<ID2D1Factory*>(Factory().get())
        ->CreateStrokeStyle(D2D1::StrokeStyleProperties(D2D1_CAP_STYLE_ROUND, D2D1_CAP_STYLE_ROUND, D2D1_CAP_STYLE_ROUND, D2D1_LINE_JOIN_ROUND), nullptr, 0,
            round.put());
    float line = static_cast<float>(op.strokeWidth.value_or(2));
    if (op.area) {
        winrt::com_ptr<ID2D1SolidColorBrush> brush;
        target->CreateSolidColorBrush(colors.Of(op.fill.value_or(Paint{"accent"}), opacity), brush.put());
        target->FillGeometry(path(true).get(), brush.get());
        if (op.stroke) {
            winrt::com_ptr<ID2D1SolidColorBrush> stroke;
            target->CreateSolidColorBrush(colors.Of(*op.stroke, opacity), stroke.put());
            target->DrawGeometry(path(false).get(), stroke.get(), line, round.get());
        }
    } else {
        winrt::com_ptr<ID2D1SolidColorBrush> brush;
        target->CreateSolidColorBrush(colors.Of(op.stroke.value_or(Paint{"accent"}), opacity), brush.put());
        target->DrawGeometry(path(false).get(), brush.get(), line, round.get());
    }
}

/// A woven check: the bands repeat across and down, and where colored
/// bands cross both show; with `twill`, fine diagonal lines over it.
inline void DrawPattern(ID2D1RenderTarget* target, PatternOp const& op, Colors const& colors, float w, float h) {
    if (!op.pattern) return;
    double sett = 0;
    for (auto const& band : op.pattern->bands) sett += (std::max)(band.width, 0.0);
    if (sett <= 0) return;
    double alpha = op.opacity.value_or(1);
    for (bool across : {true, false}) {
        float extent = across ? w : h;
        float offset = 0;
        while (offset < extent) {
            for (auto const& band : op.pattern->bands) {
                if (band.width <= 0) continue;
                if (band.color.Given()) {
                    winrt::com_ptr<ID2D1SolidColorBrush> brush;
                    target->CreateSolidColorBrush(colors.Of(band.color, alpha * band.opacity), brush.put());
                    float size = static_cast<float>(band.width);
                    target->FillRectangle(across ? D2D1::RectF(offset, 0, offset + size, h) : D2D1::RectF(0, offset, w, offset + size), brush.get());
                }
                offset += static_cast<float>(band.width);
                if (offset >= extent) break;
            }
        }
    }
    if (op.pattern->twill) {
        winrt::com_ptr<ID2D1SolidColorBrush> brush;
        target->CreateSolidColorBrush(colors.Of(Paint{"text.primary"}, alpha * 0.05), brush.put());
        for (float start = -h; start < w; start += 3) target->DrawLine({start, h}, {start + h, 0}, brush.get(), 0.5f);
    }
}

/// Whether `list` consists solely of full-canvas unrounded, unstroked,
/// non-gradient solid rectangles that can be collapsed into a single native
/// `SolidColorBrush` border.
inline bool IsSolidRectFastPath(std::vector<DrawOp> const& list) {
    if (list.empty()) return false;
    for (auto const& op : list) {
        auto shape = std::get_if<ShapeOp>(&op);
        if (!shape) return false;
        std::string_view kind = shape->kind ? shape->kind : "rect";
        if (kind != "rect") return false;
        if (shape->x && *shape->x != 0.0) return false;
        if (shape->y && *shape->y != 0.0) return false;
        if (shape->width.has_value() || shape->height.has_value()) return false;
        if (shape->corner && *shape->corner > 0.0) return false;
        if (shape->fade && shape->fade[0] != '\0') return false;
        if (shape->stroke.has_value()) return false;
    }
    return true;
}

/// Whether `list` consists solely of `rect` / `rounded` shapes without dashed
/// strokes or negative coordinates so every shape can be rendered directly as
/// a GPU-native XAML `controls::Border` (with `SolidColorBrush` or
/// `LinearGradientBrush`) without allocating a WIC/WriteableBitmap surface.
inline bool IsNativeBorderFastPath(std::vector<DrawOp> const& list) {
    if (list.empty()) return false;
    for (auto const& op : list) {
        auto shape = std::get_if<ShapeOp>(&op);
        if (!shape) return false;
        std::string_view kind = shape->kind ? shape->kind : "rect";
        if (kind != "rect" && kind != "rounded") return false;
        if (shape->dash.has_value()) return false;
        if (shape->x && (!std::isfinite(*shape->x) || *shape->x < 0.0)) return false;
        if (shape->y && (!std::isfinite(*shape->y) || *shape->y < 0.0)) return false;
        if (shape->width && (!std::isfinite(*shape->width) || *shape->width < 0.0)) return false;
        if (shape->height && (!std::isfinite(*shape->height) || *shape->height < 0.0)) return false;
    }
    return true;
}

inline winrt::Windows::UI::Color ApplyOpacity(winrt::Windows::UI::Color color, double opacity) {
    double clamped = (std::clamp)(opacity, 0.0, 1.0);
    uint8_t alpha = static_cast<uint8_t>((std::clamp)(std::lround((color.A / 255.0) * clamped * 255.0), 0L, 255L));
    return winrt::Windows::UI::Color{alpha, color.R, color.G, color.B};
}

/// Premultiplied Porter-Duff source-over composition of stacked full-canvas
/// solid rectangles, matching Direct2D's `32bppPBGRA` fill semantics.
inline winrt::Windows::UI::Color ComposeSolidRects(std::vector<DrawOp> const& list, Win* win, bool dark) {
    double dstA = 0.0, dstR = 0.0, dstG = 0.0, dstB = 0.0;
    for (auto const& op : list) {
        auto const& shape = std::get<ShapeOp>(op);
        double opacity = (std::clamp)(shape.opacity.value_or(1.0), 0.0, 1.0);
        std::optional<winrt::Windows::UI::Color> filled;
        if (shape.fillFrom) {
            if (auto average = Pictures::AverageColor(shape.fillFrom)) filled = *average;
        }
        if (!filled && (shape.fill || !shape.stroke)) {
            filled = ColorOf(win, dark, shape.fill.value_or(Paint{"fill.strong"}));
        }
        if (!filled) continue;
        double srcA = (filled->A / 255.0) * opacity;
        if (srcA <= 0.0) continue;
        double inv = 1.0 - srcA;
        dstR = (filled->R / 255.0) * srcA + dstR * inv;
        dstG = (filled->G / 255.0) * srcA + dstG * inv;
        dstB = (filled->B / 255.0) * srcA + dstB * inv;
        dstA = srcA + dstA * inv;
    }
    if (dstA <= 0.0) return winrt::Windows::UI::Color{0, 0, 0, 0};
    auto toByte = [](double v) -> uint8_t {
        return static_cast<uint8_t>((std::clamp)(std::lround(v * 255.0), 0L, 255L));
    };
    return winrt::Windows::UI::Color{toByte(dstA), toByte(dstR / dstA), toByte(dstG / dstA), toByte(dstB / dstA)};
}

inline void SetBorderSolidBackground(controls::Border const& border, winrt::Windows::UI::Color color) {
    if (auto existing = border.Background().try_as<media::SolidColorBrush>()) {
        if (existing.Color() != color) existing.Color(color);
        return;
    }
    media::SolidColorBrush brush(color);
    border.Background(brush);
}

inline void SetBorderGradientBackground(controls::Border const& border, winrt::Windows::UI::Color color, std::string_view fade) {
    winrt::Windows::Foundation::Point start{0.0f, 0.0f}, end{0.0f, 1.0f};
    if (fade == "up") {
        start = {0.0f, 1.0f};
        end = {0.0f, 0.0f};
    } else if (fade == "left") {
        start = {1.0f, 0.0f};
        end = {0.0f, 0.0f};
    } else if (fade == "right") {
        end = {1.0f, 0.0f};
    }
    winrt::Windows::UI::Color clear{0, color.R, color.G, color.B};
    if (auto existing = border.Background().try_as<media::LinearGradientBrush>()) {
        auto stops = existing.GradientStops();
        if (stops.Size() == 2) {
            if (existing.MappingMode() != media::BrushMappingMode::RelativeToBoundingBox)
                existing.MappingMode(media::BrushMappingMode::RelativeToBoundingBox);
            if (existing.StartPoint() != start) existing.StartPoint(start);
            if (existing.EndPoint() != end) existing.EndPoint(end);
            auto s0 = stops.GetAt(0);
            auto s1 = stops.GetAt(1);
            if (s0.Offset() != 0.0) s0.Offset(0.0);
            if (s0.Color() != color) s0.Color(color);
            if (s1.Offset() != 1.0) s1.Offset(1.0);
            if (s1.Color() != clear) s1.Color(clear);
            return;
        }
    }
    media::LinearGradientBrush brush;
    brush.MappingMode(media::BrushMappingMode::RelativeToBoundingBox);
    brush.StartPoint(start);
    brush.EndPoint(end);
    media::GradientStop s0;
    s0.Offset(0.0);
    s0.Color(color);
    media::GradientStop s1;
    s1.Offset(1.0);
    s1.Color(clear);
    brush.GradientStops().Append(s0);
    brush.GradientStops().Append(s1);
    border.Background(brush);
}

inline void ApplyNativeShapeBorder(controls::Border const& border, ShapeOp const& shape, Win* win, bool dark) {
    double x = shape.x.value_or(0.0);
    double y = shape.y.value_or(0.0);
    xaml::Thickness margin{x, y, 0.0, 0.0};
    if (border.Margin() != margin) border.Margin(margin);
    if (shape.width) {
        if (border.HorizontalAlignment() != xaml::HorizontalAlignment::Left)
            border.HorizontalAlignment(xaml::HorizontalAlignment::Left);
        if (border.Width() != *shape.width) border.Width(*shape.width);
    } else {
        if (border.HorizontalAlignment() != xaml::HorizontalAlignment::Stretch)
            border.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        if (!std::isnan(border.Width())) border.Width(std::numeric_limits<double>::quiet_NaN());
    }
    if (shape.height) {
        if (border.VerticalAlignment() != xaml::VerticalAlignment::Top)
            border.VerticalAlignment(xaml::VerticalAlignment::Top);
        if (border.Height() != *shape.height) border.Height(*shape.height);
    } else {
        if (border.VerticalAlignment() != xaml::VerticalAlignment::Stretch)
            border.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        if (!std::isnan(border.Height())) border.Height(std::numeric_limits<double>::quiet_NaN());
    }

    std::string_view kind = shape.kind ? shape.kind : "rect";
    double radius = kind == "rounded" ? (std::max)(0.0, shape.corner.value_or(8.0)) : 0.0;
    xaml::CornerRadius corner{radius, radius, radius, radius};
    if (border.CornerRadius() != corner) border.CornerRadius(corner);

    double opacity = (std::clamp)(shape.opacity.value_or(1.0), 0.0, 1.0);
    std::optional<winrt::Windows::UI::Color> filled;
    if (shape.fillFrom) {
        if (auto average = Pictures::AverageColor(shape.fillFrom)) filled = *average;
    }
    if (!filled && (shape.fill || !shape.stroke)) {
        filled = ColorOf(win, dark, shape.fill.value_or(Paint{"fill.strong"}));
    }
    if (filled) {
        auto color = ApplyOpacity(*filled, opacity);
        if (shape.fade && shape.fade[0] != '\0') {
            SetBorderGradientBackground(border, color, shape.fade);
        } else {
            SetBorderSolidBackground(border, color);
        }
    } else if (border.Background()) {
        border.Background(nullptr);
    }

    if (shape.stroke) {
        double line = (std::max)(0.0, shape.strokeWidth.value_or(1.0));
        if (line > 0.0) {
            auto strokeColor = ApplyOpacity(ColorOf(win, dark, *shape.stroke), opacity);
            if (auto existing = border.BorderBrush().try_as<media::SolidColorBrush>()) {
                if (existing.Color() != strokeColor) existing.Color(strokeColor);
            } else {
                media::SolidColorBrush brush(strokeColor);
                border.BorderBrush(brush);
            }
            xaml::Thickness thickness{line, line, line, line};
            if (border.BorderThickness() != thickness) border.BorderThickness(thickness);
            if (filled && border.BackgroundSizing() != controls::BackgroundSizing::OuterBorderEdge) {
                border.BackgroundSizing(controls::BackgroundSizing::OuterBorderEdge);
            }
        } else {
            if (border.BorderBrush()) border.BorderBrush(nullptr);
            xaml::Thickness zero{0.0, 0.0, 0.0, 0.0};
            if (border.BorderThickness() != zero) border.BorderThickness(zero);
        }
    } else {
        if (border.BorderBrush()) border.BorderBrush(nullptr);
        xaml::Thickness zero{0.0, 0.0, 0.0, 0.0};
        if (border.BorderThickness() != zero) border.BorderThickness(zero);
    }
}

inline void RenderNativeBorders(controls::Grid const& layer, std::vector<DrawOp> const& list, Win* win, bool dark) {
    auto children = layer.Children();
    auto ensureCount = [&](uint32_t target) {
        while (children.Size() > target) children.RemoveAtEnd();
        while (children.Size() < target) {
            controls::Border border;
            border.IsHitTestVisible(false);
            children.Append(border);
        }
    };
    if (IsSolidRectFastPath(list)) {
        ensureCount(1);
        auto border = children.GetAt(0).as<controls::Border>();
        xaml::Thickness zero{0.0, 0.0, 0.0, 0.0};
        if (border.Margin() != zero) border.Margin(zero);
        if (border.HorizontalAlignment() != xaml::HorizontalAlignment::Stretch)
            border.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        if (border.VerticalAlignment() != xaml::VerticalAlignment::Stretch)
            border.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        if (!std::isnan(border.Width())) border.Width(std::numeric_limits<double>::quiet_NaN());
        if (!std::isnan(border.Height())) border.Height(std::numeric_limits<double>::quiet_NaN());
        xaml::CornerRadius flat{0.0, 0.0, 0.0, 0.0};
        if (border.CornerRadius() != flat) border.CornerRadius(flat);
        if (border.BorderBrush()) border.BorderBrush(nullptr);
        if (border.BorderThickness() != zero) border.BorderThickness(zero);
        SetBorderSolidBackground(border, ComposeSolidRects(list, win, dark));
        return;
    }
    ensureCount(static_cast<uint32_t>(list.size()));
    for (uint32_t i = 0; i < list.size(); ++i) {
        ApplyNativeShapeBorder(children.GetAt(i).as<controls::Border>(), std::get<ShapeOp>(list[i]), win, dark);
    }
}

}

struct CanvasProps {
    Len width, height;
    Str label;
    Motion const* animate = nullptr;
};

/// The scale of pixels to units where `element` is shown.
inline double ScaleOf(xaml::UIElement const& element) {
    if (auto root = element.XamlRoot()) return root.RasterizationScale();
    return 1;
}

/// `Canvas`: shapes, series and patterns drawn in order, in units. `ops`
/// reads the state the drawing shows, so it redraws when that changes, as
/// it does when the canvas resizes or its colors change.
inline void Canvas(Parent const& p, Ctx const& ctx, CanvasProps props, std::function<std::vector<DrawOp>(Ctx const&)> ops) {
    // The drawing has no size of its own: the image sits in a XAML canvas,
    // which asks for none, and takes the frame's size. Rectangles and rounded
    // rectangles (including linear `fade` gradients and solid strokes) bypass
    // the CPU/GPU bitmap pipeline entirely via native GPU-rendered `Border`
    // layers inside `nativeLayer`.
    controls::Grid frame;
    controls::Grid nativeLayer;
    nativeLayer.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    nativeLayer.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    nativeLayer.IsHitTestVisible(false);
    nativeLayer.Visibility(xaml::Visibility::Collapsed);
    frame.Children().Append(nativeLayer);
    controls::Canvas surface;
    controls::Image image;
    image.Stretch(media::Stretch::Fill);
    image.IsHitTestVisible(false);
    surface.IsHitTestVisible(false);
    surface.Children().Append(image);
    frame.Children().Append(surface);
    bool sizedWidth = props.width.Given(), sizedHeight = props.height.Given();
    // Without a size it fills where it stands; among a stack's layers it
    // takes the size of the others, as their backdrop.
    if (!sizedWidth && !sizedHeight) SetRole(frame, L"bern-canvas");
    else if (!sizedWidth) SetRole(frame, L"bern-fill-width");
    else if (!sizedHeight) SetRole(frame, L"bern-fill-height");
    if (!sizedWidth) frame.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
    if (!sizedHeight) frame.VerticalAlignment(xaml::VerticalAlignment::Stretch);
    BindLen(ctx, props.width, props.animate, [frame](double v) { frame.Width((std::max)(0.0, v)); });
    BindLen(ctx, props.height, props.animate, [frame](double v) { frame.Height((std::max)(0.0, v)); });
    if (props.label) {
        auto label = props.label;
        Reactive::Run([frame, label, ctx] { xaml::Automation::AutomationProperties::SetName(frame, label(ctx)); });
    } else {
        xaml::Automation::AutomationProperties::SetAccessibilityView(frame, xaml::Automation::Peers::AccessibilityView::Raw);
    }
    // What the drawing depends on besides the state it shows.
    Cell<std::array<double, 3>> size(std::array<double, 3>{0, 0, 1});
    bool initialDark = ctx.appearance == "dark"
        ? true
        : (ctx.appearance == "light"
            ? false
            : (ctx.win && ctx.win->appearanceMode == "dark"
                ? true
                : (ctx.win && ctx.win->appearanceMode == "light"
                    ? false
                    : (ctx.win && ctx.win->root ? IsDark(ctx.win->root) : false))));
    Cell<bool> dark(initialDark);
    frame.SizeChanged([size, image, weak = winrt::make_weak(frame)](auto&&, xaml::SizeChangedEventArgs const& args) mutable {
        auto element = weak.get();
        image.Width(args.NewSize().Width);
        image.Height(args.NewSize().Height);
        size.Set({args.NewSize().Width, args.NewSize().Height, element ? ScaleOf(element) : 1.0});
    });
    frame.ActualThemeChanged([dark](xaml::FrameworkElement const& element, auto&&) mutable { dark.Set(IsDark(element)); });
    frame.Loaded([dark, size](IInspectable const& sender, auto&&) mutable {
        auto element = sender.as<xaml::FrameworkElement>();
        dark.Set(IsDark(element));
        auto current = size.Peek();
        current[2] = ScaleOf(element);
        size.Set(current);
    });
    auto bitmap = std::make_shared<media::Imaging::WriteableBitmap>(nullptr);
    Reactive::Run([ctx, ops, size, dark, surface, image, nativeLayer, bitmap] {
        auto list = ops(ctx);
        // Nothing to draw, nothing drawn: a canvas that only holds a place
        // (a spacer, a button's backdrop) makes no bitmap when it appears
        // or resizes, which a resizing column does every frame.
        if (list.empty()) {
            if (nativeLayer.Visibility() != xaml::Visibility::Collapsed)
                nativeLayer.Visibility(xaml::Visibility::Collapsed);
            if (nativeLayer.Children().Size() > 0) nativeLayer.Children().Clear();
            if (*bitmap) {
                *bitmap = nullptr;
                image.Source(nullptr);
            }
            return;
        }
        themeTick.Get();
        bool night = ctx.appearance == "dark"
            ? true
            : (ctx.appearance == "light"
                ? false
                : (ctx.win && ctx.win->appearanceMode == "dark"
                    ? true
                    : (ctx.win && ctx.win->appearanceMode == "light"
                        ? false
                        : dark.Get())));
        if (Draw::IsNativeBorderFastPath(list)) {
            Draw::RenderNativeBorders(nativeLayer, list, ctx.win, night);
            if (nativeLayer.Visibility() != xaml::Visibility::Visible)
                nativeLayer.Visibility(xaml::Visibility::Visible);
            if (surface.Visibility() != xaml::Visibility::Collapsed)
                surface.Visibility(xaml::Visibility::Collapsed);
            if (image.Visibility() != xaml::Visibility::Collapsed)
                image.Visibility(xaml::Visibility::Collapsed);
            if (*bitmap) {
                *bitmap = nullptr;
                image.Source(nullptr);
            }
            return;
        }
        if (nativeLayer.Visibility() != xaml::Visibility::Collapsed)
            nativeLayer.Visibility(xaml::Visibility::Collapsed);
        if (nativeLayer.Children().Size() > 0) nativeLayer.Children().Clear();
        if (surface.Visibility() != xaml::Visibility::Visible)
            surface.Visibility(xaml::Visibility::Visible);
        if (image.Visibility() != xaml::Visibility::Visible)
            image.Visibility(xaml::Visibility::Visible);
        auto [w, h, scale] = size.Get();
        if (w <= 0 || h <= 0) return;
        Draw::Surface d2dSurface;
        if (!d2dSurface.Begin(w, h, scale)) return;
        Draw::Colors colors{ctx.win, night};
        auto* target = d2dSurface.target.get();
        for (auto const& op : list) {
            if (auto shape = std::get_if<ShapeOp>(&op)) Draw::DrawShape(target, *shape, colors, static_cast<float>(w), static_cast<float>(h));
            else if (auto series = std::get_if<SeriesOp>(&op)) Draw::DrawSeries(target, *series, colors, static_cast<float>(w), static_cast<float>(h));
            else if (auto pattern = std::get_if<PatternOp>(&op)) Draw::DrawPattern(target, *pattern, colors, static_cast<float>(w), static_cast<float>(h));
        }
        auto previous = *bitmap;
        if (d2dSurface.End(*bitmap) && *bitmap != previous) image.Source(*bitmap);
    });
    p.Add(frame);
}

// ---------------------------------------------------------------------------
// Text marks

/// A capsule of the mark color under each line of `block`, from 74 % to
/// 98 % of the line's height and 0.4 em longer than the line, behind the
/// text without taking space.
inline void DrawMarks(controls::TextBlock const& block, controls::Canvas const& layer, Paint const& paint) {
    layer.Children().Clear();
    auto start = block.ContentStart(), end = block.ContentEnd();
    if (!start || !end) return;
    struct Line {
        float top, height, left, right;
    };
    std::vector<Line> lines;
    auto add = [&](Rect rect) {
        if (rect.Height <= 0) return;
        for (auto& line : lines)
            if (std::abs(line.top - rect.Y) < 1) {
                line.left = (std::min)(line.left, rect.X);
                line.right = (std::max)(line.right, rect.X + rect.Width);
                line.height = (std::max)(line.height, rect.Height);
                return;
            }
        lines.push_back({rect.Y, rect.Height, rect.X, rect.X + rect.Width});
    };
    using Direction = xaml::Documents::LogicalDirection;
    for (int offset = 0; offset < 100000; ++offset) {
        auto pointer = start.GetPositionAtOffset(offset, Direction::Forward);
        if (!pointer || pointer.Offset() > end.Offset()) break;
        add(pointer.GetCharacterRect(Direction::Forward));
        add(pointer.GetCharacterRect(Direction::Backward));
        if (pointer.Offset() >= end.Offset()) break;
    }
    float em = static_cast<float>(block.FontSize());
    for (auto const& line : lines) {
        if (line.right - line.left <= 0) continue;
        float band = line.height * 0.24f;
        xaml::Shapes::Rectangle mark;
        mark.Width(line.right - line.left + em * 0.4f);
        mark.Height(band);
        mark.RadiusX(band / 2);
        mark.RadiusY(band / 2);
        FillShape(mark, paint);
        controls::Canvas::SetLeft(mark, line.left);
        controls::Canvas::SetTop(mark, line.top + line.height * 0.74f);
        layer.Children().Append(mark);
    }
}

// ---------------------------------------------------------------------------
// Shadows of styled controls

/// A shadow below a control, as if lifted off the page: `radius` of blur,
/// `y` down, black at `opacity`; drawn only outside the control's shape.
/// Hosted inside an unclipped `Canvas` with explicit logical dimensions so a
/// high-DPI `WriteableBitmap` never inflates its parent `Grid` during layout.
struct ShadowImage {
    controls::Canvas host;
    controls::Image image;
    double radius = 0, y = 0, opacity = 0, corner = 4;
    double width = 0, height = 0, scale = 1;
    media::Imaging::WriteableBitmap bitmap{nullptr};

    ShadowImage() {
        host.IsHitTestVisible(false);
        image.IsHitTestVisible(false);
        image.Stretch(media::Stretch::Fill);
        host.Children().Append(image);
    }

    double Pad() const { return radius * 2 + std::abs(y); }

    void Draw() {
        if (width <= 0 || height <= 0 || radius < 0) return;
        double pad = Pad();
        double totalWidth = width + pad * 2;
        double totalHeight = height + pad * 2;
        Draw::Surface surface;
        if (!surface.Begin(totalWidth, totalHeight, scale)) return;
        auto rect = D2D1::RectF(static_cast<float>(pad), static_cast<float>(pad + y), static_cast<float>(pad + width), static_cast<float>(pad + y + height));
        float r = static_cast<float>((std::min)({corner, width / 2, height / 2}));
        if (surface.context) {
            // The shape on a layer of its own, blurred by the shadow effect.
            winrt::com_ptr<ID2D1Bitmap1> shape;
            auto properties = D2D1::BitmapProperties1(D2D1_BITMAP_OPTIONS_TARGET,
                D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED), static_cast<float>(96 * scale), static_cast<float>(96 * scale));
            if (SUCCEEDED(surface.context->CreateBitmap(D2D1::SizeU(surface.width, surface.height), nullptr, 0, properties, shape.put()))) {
                winrt::com_ptr<ID2D1Image> previous;
                surface.context->GetTarget(previous.put());
                surface.context->SetTarget(shape.get());
                surface.context->Clear(D2D1::ColorF(0, 0, 0, 0));
                winrt::com_ptr<ID2D1SolidColorBrush> black;
                surface.context->CreateSolidColorBrush(D2D1::ColorF(0, 0, 0, 1), black.put());
                surface.context->FillRoundedRectangle(D2D1::RoundedRect(rect, r, r), black.get());
                surface.context->SetTarget(previous.get());
                winrt::com_ptr<ID2D1Effect> shadow;
                if (SUCCEEDED(surface.context->CreateEffect(CLSID_D2D1Shadow, shadow.put()))) {
                    shadow->SetInput(0, shape.get());
                    shadow->SetValue(D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION, static_cast<float>(radius / 2));
                    shadow->SetValue(D2D1_SHADOW_PROP_COLOR, D2D1::Vector4F(0, 0, 0, static_cast<float>(opacity)));
                    surface.context->DrawImage(shadow.get());
                }
                // Only outside the control: clear its shape.
                winrt::com_ptr<ID2D1SolidColorBrush> clear;
                surface.context->CreateSolidColorBrush(D2D1::ColorF(0, 0, 0, 0), clear.put());
                auto hole = D2D1::RectF(static_cast<float>(pad), static_cast<float>(pad), static_cast<float>(pad + width), static_cast<float>(pad + height));
                surface.context->SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
                surface.context->FillRoundedRectangle(D2D1::RoundedRect(hole, r, r), clear.get());
                surface.context->SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
            }
        }
        auto previous = bitmap;
        if (surface.End(bitmap) && bitmap != previous) image.Source(bitmap);
        image.Margin(xaml::Thickness{0, 0, 0, 0});
        image.Width(totalWidth);
        image.Height(totalHeight);
        controls::Canvas::SetLeft(image, -pad);
        controls::Canvas::SetTop(image, -pad);
    }
};

/// A shadow under what a styled control or stack shows without a surface
/// of its own, as a glyph over a picture: each text, icon, picture and
/// shape in it casts the shadow from its own shape (a Composition drop
/// shadow from its alpha mask) onto `host`, a canvas behind the content,
/// following the content's layout.
/// A glyph or Fluent path with all inherited and button shadows baked into
/// one DPI-aware bitmap so icon and shadow share the exact same frame and
/// transform without asynchronous mask lag or flicker.
struct ShadowedIconState : std::enable_shared_from_this<ShadowedIconState> {
    controls::Canvas root;
    controls::Image image;
    media::Imaging::WriteableBitmap bitmap{nullptr};
    Win* win = nullptr;
    std::string appearance;
    std::string name;
    double size = 16;
    double pad = 0;
    std::vector<std::array<double, 3>> shadows;
    Paint foreground{"icon.primary"};
    uint32_t lastArgb = 0;
    int32_t lastScale100 = 0;
    bool drawn = false;
    winrt::weak_ref<xaml::XamlRoot> subscribedRoot;
    winrt::event_token rootChangedToken{};

    struct Holder : winrt::implements<Holder, IInspectable> {
        std::shared_ptr<ShadowedIconState> state;
    };

    struct CachedPixels {
        UINT width = 0;
        UINT height = 0;
        std::vector<uint8_t> bytes;
    };

    static constexpr size_t kMaxCacheEntries = 64;

    static std::unordered_map<std::string, CachedPixels>& Cache() {
        static auto* cache = new std::unordered_map<std::string, CachedPixels>();
        return *cache;
    }

    static std::shared_ptr<ShadowedIconState> Create(Ctx const& ctx, char const* iconName, double iconSize,
        std::vector<std::array<double, 3>> shadowLayers, std::optional<Paint> fg = std::nullopt) {
        if (!iconName || (!bern::IconPath(iconName) && !bern::IconGlyph(iconName))) return nullptr;
        auto state = std::make_shared<ShadowedIconState>();
        state->win = ctx.win;
        state->appearance = ctx.appearance;
        state->name = iconName;
        state->size = (std::max)(1.0, iconSize);
        state->shadows = std::move(shadowLayers);
        if (fg && fg->Given()) state->foreground = *fg;
        else if (ctx.foreground && ctx.foreground->Given()) state->foreground = *ctx.foreground;
        for (auto const& [radius, y, opacity] : state->shadows) {
            if (opacity <= 0) continue;
            double reach = std::ceil((std::max)(0.0, radius) * 2.0 + std::abs(y)) + 2.0;
            state->pad = (std::max)(state->pad, reach);
        }
        double total = state->size + state->pad * 2.0;
        state->root.Width(state->size);
        state->root.Height(state->size);
        state->root.IsHitTestVisible(false);
        SetRole(state->root, L"bern-self-shadowed");
        state->image.Width(total);
        state->image.Height(total);
        state->image.Stretch(media::Stretch::Fill);
        state->image.IsHitTestVisible(false);
        controls::Canvas::SetLeft(state->image, -state->pad);
        controls::Canvas::SetTop(state->image, -state->pad);
        state->root.Children().Append(state->image);

        if (!state->Redraw()) return nullptr;

        auto holder = winrt::make_self<Holder>();
        holder->state = state;
        state->root.Resources().Insert(winrt::box_value(L"bern.shadowed_icon"), holder.as<IInspectable>());

        std::weak_ptr<ShadowedIconState> weak = state;
        state->root.Loaded([weak](auto&&, auto&&) {
            if (auto self = weak.lock()) {
                self->AttachRootObserver();
                self->Redraw();
            }
        });
        state->root.Unloaded([weak](auto&&, auto&&) {
            if (auto self = weak.lock()) self->DetachRootObserver();
        });
        state->root.ActualThemeChanged([weak](auto&&, auto&&) {
            if (auto self = weak.lock()) self->Redraw();
        });
        Reactive::Run([weak] {
            themeTick.Get();
            if (auto self = weak.lock()) self->Redraw();
        });
        return state;
    }

    void SetForeground(Paint const& next) {
        if (!next.Given()) return;
        bool sameRole = (!next.role && !foreground.role) || (next.role && foreground.role && std::string_view(next.role) == foreground.role);
        if (sameRole && next.fixed == foreground.fixed && next.light == foreground.light && next.dark == foreground.dark) return;
        foreground = next;
        Redraw();
    }

    bool Redraw() {
        bool dark = root.IsLoaded()
            ? IsDark(root)
            : (!appearance.empty() ? appearance == "dark" : (win && win->root && IsDark(win->root)));
        double scale = root.IsLoaded()
            ? ScaleOf(root)
            : (win && win->root ? ScaleOf(win->root) : 1.0);
        scale = (std::max)(0.5, scale);
        auto color = ColorOf(win, dark, foreground);
        uint32_t argb = (static_cast<uint32_t>(color.A) << 24) | (static_cast<uint32_t>(color.R) << 16)
            | (static_cast<uint32_t>(color.G) << 8) | static_cast<uint32_t>(color.B);
        int32_t scale100 = static_cast<int32_t>(std::lround(scale * 100.0));
        if (drawn && argb == lastArgb && scale100 == lastScale100) return true;

        std::string key = name + "|" + std::to_string(std::lround(size * 100.0)) + "|" + std::to_string(scale100) + "|" + std::to_string(argb);
        for (auto const& [radius, y, opacity] : shadows) {
            key += "|" + std::to_string(std::lround(radius * 100.0)) + "," + std::to_string(std::lround(y * 100.0))
                + "," + std::to_string(std::lround(opacity * 1000.0));
        }

        auto& cache = Cache();
        if (auto found = cache.find(key); found != cache.end()) {
            auto const& cached = found->second;
            if (!bitmap || static_cast<UINT>(bitmap.PixelWidth()) != cached.width || static_cast<UINT>(bitmap.PixelHeight()) != cached.height)
                bitmap = media::Imaging::WriteableBitmap(static_cast<int32_t>(cached.width), static_cast<int32_t>(cached.height));
            auto buffer = bitmap.PixelBuffer();
            if (cached.bytes.size() == buffer.Length()) {
                std::memcpy(buffer.data(), cached.bytes.data(), cached.bytes.size());
                bitmap.Invalidate();
                image.Source(bitmap);
                lastArgb = argb;
                lastScale100 = scale100;
                drawn = true;
                return true;
            }
        }

        double total = size + pad * 2.0;
        Draw::Surface surface;
        if (!surface.Begin(total, total, scale) || !surface.context) return false;
        winrt::com_ptr<ID2D1Bitmap1> glyph;
        auto props = D2D1::BitmapProperties1(D2D1_BITMAP_OPTIONS_TARGET,
            D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED),
            static_cast<float>(96 * scale), static_cast<float>(96 * scale));
        if (FAILED(surface.context->CreateBitmap(D2D1::SizeU(surface.width, surface.height), nullptr, 0, props, glyph.put()))) return false;
        winrt::com_ptr<ID2D1Image> target;
        surface.context->GetTarget(target.put());
        surface.context->SetTarget(glyph.get());
        surface.context->Clear(D2D1::ColorF(0, 0, 0, 0));
        winrt::com_ptr<ID2D1SolidColorBrush> brush;
        if (FAILED(surface.context->CreateSolidColorBrush(Draw::ColorF(color), brush.put()))) return false;
        if (auto path = bern::IconPath(name.c_str())) {
            auto geom = Draw::BuildSvgPathGeometry(path, size / 20.0, pad, pad);
            if (!geom) return false;
            surface.context->FillGeometry(geom.get(), brush.get());
        } else {
            auto glyphText = bern::IconGlyph(name.c_str());
            auto dwrite = Draw::TextFactory();
            if (!glyphText || !*glyphText || !dwrite) return false;
            winrt::com_ptr<IDWriteTextFormat> format;
            if (FAILED(dwrite->CreateTextFormat(Draw::IconFontFamily(), nullptr, DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, static_cast<float>(size), L"", format.put())))
                return false;
            format->SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            format->SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            format->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            surface.context->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            auto box = D2D1::RectF(static_cast<float>(pad), static_cast<float>(pad),
                static_cast<float>(pad + size), static_cast<float>(pad + size));
            surface.context->DrawText(glyphText, static_cast<UINT32>(std::wcslen(glyphText)),
                format.get(), box, brush.get(), D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
        surface.context->SetTarget(target.get());
        for (auto const& [radius, y, opacity] : shadows) {
            if (opacity <= 0) continue;
            if (radius <= 0) {
                surface.context->DrawImage(glyph.get(), D2D1::Point2F(0.0f, static_cast<float>(y)));
                continue;
            }
            winrt::com_ptr<ID2D1Effect> shadow;
            if (SUCCEEDED(surface.context->CreateEffect(CLSID_D2D1Shadow, shadow.put()))) {
                shadow->SetInput(0, glyph.get());
                shadow->SetValue(D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION, static_cast<float>(radius / 3.0));
                shadow->SetValue(D2D1_SHADOW_PROP_COLOR, D2D1::Vector4F(0, 0, 0, static_cast<float>((std::clamp)(opacity, 0.0, 1.0))));
                surface.context->DrawImage(shadow.get(), D2D1::Point2F(0.0f, static_cast<float>(y)));
            }
        }
        surface.context->DrawImage(glyph.get());
        auto previous = bitmap;
        if (!surface.End(bitmap)) return false;
        if (bitmap != previous) image.Source(bitmap);
        if (cache.size() >= kMaxCacheEntries) cache.clear();
        auto buffer = bitmap.PixelBuffer();
        CachedPixels entry;
        entry.width = surface.width;
        entry.height = surface.height;
        entry.bytes.assign(buffer.data(), buffer.data() + buffer.Length());
        cache.emplace(std::move(key), std::move(entry));
        lastArgb = argb;
        lastScale100 = scale100;
        drawn = true;
        return true;
    }

private:
    void AttachRootObserver() {
        auto current = root.XamlRoot();
        if (!current) return;
        if (auto prev = subscribedRoot.get(); prev == current && rootChangedToken.value) return;
        DetachRootObserver();
        subscribedRoot = winrt::make_weak(current);
        std::weak_ptr<ShadowedIconState> weak = shared_from_this();
        rootChangedToken = current.Changed([weak](auto&&, auto&&) {
            if (auto self = weak.lock()) self->Redraw();
        });
    }

    void DetachRootObserver() {
        if (rootChangedToken.value) {
            if (auto prev = subscribedRoot.get()) prev.Changed(rootChangedToken);
            rootChangedToken = {};
        }
        subscribedRoot = nullptr;
    }
};

struct ContentShadow : std::enable_shared_from_this<ContentShadow> {
    controls::Canvas host;
    double radius = 0, y = 0, opacity = 0;

    /// Cast what `content` shows, from now on. Stays dormant (no window-wide
    /// `LayoutUpdated` listener and no alpha-mask allocations) until a
    /// non-zero shadow is actually active.
    void Follow(xaml::FrameworkElement const& content) {
        shown = winrt::make_weak(content);
        host.IsHitTestVisible(false);
        Sync();
    }

    void Set(double blur, double down, double alpha) {
        if (blur == radius && down == y && alpha == opacity) return;
        radius = blur;
        y = down;
        opacity = alpha;
        if (Active()) {
            Sync();
            for (auto& cast : casts) Shade(cast.shadow);
        } else {
            Clear();
        }
    }

    /// Pause layout tracking while the shadow host is faded out (e.g. an
    /// unhovered card), keeping existing sprites only while visible.
    void SetActive(bool on) {
        if (enabled == on) return;
        enabled = on;
        if (Active()) {
            Sync();
        } else {
            Unsubscribe();
            ClearCasts();
        }
    }

    void Detach() {
        Unsubscribe();
        ClearCasts();
        shown = nullptr;
    }

private:
    struct Cast {
        winrt::weak_ref<xaml::FrameworkElement> element;
        composition::SpriteVisual sprite{nullptr};
        composition::DropShadow shadow{nullptr};
        /// What the mask was taken of: a text's characters, or a size.
        winrt::hstring text;
        float2 size{};
        float2 offset{std::numeric_limits<float>::quiet_NaN(), std::numeric_limits<float>::quiet_NaN()};
    };
    winrt::weak_ref<xaml::FrameworkElement> shown;
    composition::ContainerVisual layer{nullptr};
    std::vector<Cast> casts;
    winrt::event_token layoutToken{};
    bool enabled = true;

    bool Active() const { return enabled && radius > 0 && opacity > 0; }

    void Unsubscribe() {
        if (layoutToken.value) {
            if (auto content = shown.get()) content.LayoutUpdated(layoutToken);
            layoutToken = {};
        }
    }

    void ClearCasts() {
        if (layer) {
            for (auto& cast : casts) layer.Children().Remove(cast.sprite);
        }
        casts.clear();
    }

    void Clear() {
        Unsubscribe();
        ClearCasts();
    }

    void Sync() {
        if (!Active()) return;
        auto content = shown.get();
        if (!content) return;
        if (!layer) {
            auto visual = xaml::Hosting::ElementCompositionPreview::GetElementVisual(host);
            layer = visual.Compositor().CreateContainerVisual();
            xaml::Hosting::ElementCompositionPreview::SetElementChildVisual(host, layer);
        }
        if (!layoutToken.value) {
            std::weak_ptr<ContentShadow> weak = shared_from_this();
            layoutToken = content.LayoutUpdated([weak](auto&&, auto&&) {
                if (auto self = weak.lock()) self->Refresh();
            });
        }
        Refresh();
    }

    void Shade(composition::DropShadow const& shadow) const {
        shadow.Color(winrt::Windows::UI::Color{255, 0, 0, 0});
        shadow.BlurRadius(static_cast<float>(radius));
        shadow.Offset(float3{0, static_cast<float>(y), 0});
        shadow.Opacity(static_cast<float>(opacity));
    }

    /// A cast for each element that shows, where it stands now.
    void Refresh() {
        if (!Active()) return;
        auto content = shown.get();
        if (!content || !layer || !content.IsLoaded() || content.Visibility() != xaml::Visibility::Visible || host.Visibility() != xaml::Visibility::Visible) return;
        auto compositor = layer.Compositor();
        size_t used = 0;
        std::function<void(xaml::DependencyObject const&)> visit = [&](xaml::DependencyObject const& node) {
            auto element = node.try_as<xaml::FrameworkElement>();
            if (element && RoleOf(element) == L"bern-self-shadowed") return;
            bool maskOnly = element && RoleOf(element) == L"bern-shadow-mask";
            if (!element || element.Visibility() != xaml::Visibility::Visible || (!maskOnly && element.Opacity() <= 0)) return;
            auto block = element.try_as<controls::TextBlock>();
            auto image = block ? nullptr : element.try_as<controls::Image>();
            auto shape = block || image ? nullptr : element.try_as<xaml::Shapes::Shape>();
            if (!block && !image && !shape) {
                int32_t count = media::VisualTreeHelper::GetChildrenCount(node);
                for (int32_t i = 0; i < count; ++i) visit(media::VisualTreeHelper::GetChild(node, i));
                return;
            }
            float2 size{static_cast<float>(element.ActualWidth()), static_cast<float>(element.ActualHeight())};
            if (size.x <= 0 || size.y <= 0) return;
            winrt::Windows::Foundation::Point at{};
            try {
                at = element.TransformToVisual(host).TransformPoint({0, 0});
            } catch (winrt::hresult_error const&) {
                return;
            }
            if (used == casts.size()) {
                Cast cast;
                cast.shadow = compositor.CreateDropShadow();
                Shade(cast.shadow);
                cast.sprite = compositor.CreateSpriteVisual();
#if BERN_WINUI
                cast.sprite.IsHitTestVisible(false);
#endif
                cast.sprite.Shadow(cast.shadow);
                layer.Children().InsertAtTop(cast.sprite);
                casts.push_back(cast);
            }
            auto& cast = casts[used++];
            auto text = block ? block.Text() : winrt::hstring();
            // A new element, new characters or a new size: a new mask.
            if (cast.element.get() != element || cast.text != text || cast.size.x != size.x || cast.size.y != size.y) {
                cast.element = winrt::make_weak(element);
                cast.text = text;
                cast.size = size;
                try {
                    cast.shadow.Mask(block ? block.GetAlphaMask() : image ? image.GetAlphaMask() : shape.GetAlphaMask());
                } catch (winrt::hresult_error const&) {
                }
                cast.sprite.Size(size);
            }
            if (cast.offset.x != at.X || cast.offset.y != at.Y) {
                cast.offset = float2{at.X, at.Y};
                cast.sprite.Offset(float3{at.X, at.Y, 0});
            }
        };
        visit(content);
        while (casts.size() > used) {
            layer.Children().Remove(casts.back().sprite);
            casts.pop_back();
        }
    }
};

}

namespace Icons {
inline xaml::FrameworkElement Shadowed(Ctx const& ctx, char const* name, double size,
    std::vector<std::array<double, 3>> shadows, std::optional<B::Paint> foreground = std::nullopt) {
    if (auto made = B::ShadowedIconState::Create(ctx, name, size, std::move(shadows), std::move(foreground)))
        return made->root;
    return Icon(name, size);
}
}
