// Bern runtime for Linux / Qt 6: BernCanvasItem (QPainter vector canvas),
// BernSvgItem (animated interactive SVG via bern_svg_*), BernVideoItem
// (Media::Show / custom media kernel FrameSink / optional QMediaPlayer),
// and B::WebPage (optional QtWebEngineQuick).
// Generated build input; do not edit.

#include "bern_qt.h"

#include <QFile>
#include <QFileInfo>
#include <QLinearGradient>
#include <QPainter>
#include <QPainterPath>
#include <QPen>

#ifdef BERN_WITH_MULTIMEDIA
#include <QAudioOutput>
#include <QMediaPlayer>
#include <QVideoFrame>
#include <QVideoSink>
#endif

#include <algorithm>
#include <cmath>
#include <unordered_map>

namespace bern::qt {

// ---------------------------------------------------------------------------
// Average image color helper for `ShapeOp::fillFrom`

namespace {

std::optional<QColor> AverageImageColor(std::string const& url) {
    static std::unordered_map<std::string, QColor> cache;
    if (auto it = cache.find(url); it != cache.end()) {
        return it->second.isValid() ? std::optional<QColor>(it->second) : std::nullopt;
    }
    QImage img;
    if (Host::Serves(url)) {
        auto bytes = Host::ServedBytes(url);
        if (!bytes.empty()) {
            img.loadFromData(bytes.data(), static_cast<int>(bytes.size()));
        }
    } else if (auto fp = Host::FilePath(url)) {
        img.load(*fp);
    } else if (QFileInfo::exists(Wide(url))) {
        img.load(Wide(url));
    }
    if (img.isNull()) return std::nullopt;
    QImage small = img.scaled(32, 32, Qt::IgnoreAspectRatio, Qt::SmoothTransformation)
                       .convertToFormat(QImage::Format_RGBA8888);
    uint64_t r = 0, g = 0, b = 0;
    int total = small.width() * small.height();
    for (int y = 0; y < small.height(); ++y) {
        uint8_t const* row = small.constScanLine(y);
        for (int x = 0; x < small.width(); ++x) {
            r += row[x * 4 + 0];
            g += row[x * 4 + 1];
            b += row[x * 4 + 2];
        }
    }
    if (total <= 0) return std::nullopt;
    QColor avg(static_cast<int>(r / total), static_cast<int>(g / total), static_cast<int>(b / total), 255);
    cache[url] = avg;
    return avg;
}

QPainterPath ShapePathFor(B::ShapeOp const& op, QRectF const& rect) {
    QPainterPath path;
    std::string_view kind = op.kind ? op.kind : "rect";
    if (kind == "ellipse" || kind == "circle") {
        path.addEllipse(rect);
    } else if (kind == "capsule") {
        double r = std::min(rect.width(), rect.height()) * 0.5;
        path.addRoundedRect(rect, r, r);
    } else if (kind == "rounded") {
        double r = std::clamp(op.corner.value_or(8.0), 0.0, std::min(rect.width(), rect.height()) * 0.5);
        path.addRoundedRect(rect, r, r);
    } else {
        path.addRect(rect);
    }
    return path;
}

}  // namespace

// ---------------------------------------------------------------------------
// BernCanvasItem

BernCanvasItem::BernCanvasItem(Win* win, QQuickItem* parent)
    : QQuickPaintedItem(parent), m_win(win) {
    setAntialiasing(true);
    setOpaquePainting(false);
}

void BernCanvasItem::SetOps(std::vector<B::DrawOp> ops, bool dark) {
    m_ops = std::move(ops);
    m_dark = dark;
    update();
}

void BernCanvasItem::paint(QPainter* painter) {
    if (!painter) return;
    double const w = width();
    double const h = height();
    if (w <= 0.0 || h <= 0.0) return;

    painter->setRenderHint(QPainter::Antialiasing, true);
    painter->setRenderHint(QPainter::SmoothPixmapTransform, true);

    auto resolve = [&](B::Paint const& paint, double opacity) -> QColor {
        QColor c = B::ColorOf(m_win, m_dark, paint);
        c.setAlphaF(std::clamp(c.alphaF() * std::clamp(opacity, 0.0, 1.0), 0.0, 1.0));
        return c;
    };

    for (auto const& opVar : m_ops) {
        if (auto const* shape = std::get_if<B::ShapeOp>(&opVar)) {
            double x = shape->x.value_or(0.0);
            double y = shape->y.value_or(0.0);
            double sw = shape->width.value_or(std::max(0.0, w - x));
            double sh = shape->height.value_or(std::max(0.0, h - y));
            QRectF rect(x, y, sw, sh);
            double op = shape->opacity.value_or(1.0);

            std::optional<QColor> fillCol;
            if (shape->fillFrom) {
                if (auto avg = AverageImageColor(*shape->fillFrom)) {
                    avg->setAlphaF(std::clamp(op, 0.0, 1.0));
                    fillCol = *avg;
                }
            }
            if (!fillCol && (shape->fill || !shape->stroke)) {
                fillCol = resolve(shape->fill.value_or(B::Paint("fill.strong")), op);
            }

            if (fillCol) {
                QPainterPath path = ShapePathFor(*shape, rect);
                if (shape->fade && *shape->fade) {
                    std::string_view fade(shape->fade);
                    QPointF p0(x, y), p1(x, y + sh);
                    if (fade == "up") { p0 = {x, y + sh}; p1 = {x, y}; }
                    else if (fade == "left") { p0 = {x + sw, y}; p1 = {x, y}; }
                    else if (fade == "right") { p0 = {x, y}; p1 = {x + sw, y}; }
                    QLinearGradient grad(p0, p1);
                    QColor clear = *fillCol;
                    clear.setAlpha(0);
                    grad.setColorAt(0.0, *fillCol);
                    grad.setColorAt(1.0, clear);
                    painter->fillPath(path, grad);
                } else {
                    painter->fillPath(path, *fillCol);
                }
            }

            if (shape->stroke) {
                double lw = shape->strokeWidth.value_or(1.0);
                if (lw > 0.0) {
                    QPen pen(resolve(*shape->stroke, op), lw);
                    if (shape->dash && *shape->dash > 0.0) {
                        double gap = shape->dashGap.value_or(*shape->dash);
                        pen.setDashPattern({*shape->dash / lw, gap / lw});
                    }
                    QRectF inset = rect.adjusted(lw * 0.5, lw * 0.5, -lw * 0.5, -lw * 0.5);
                    painter->setPen(pen);
                    painter->setBrush(Qt::NoBrush);
                    painter->drawPath(ShapePathFor(*shape, inset));
                }
            }
        } else if (auto const* series = std::get_if<B::SeriesOp>(&opVar)) {
            if (series->values.empty()) continue;
            double peak = series->max.value_or(*std::max_element(series->values.begin(), series->values.end()));
            double scale = peak > 0.0 ? peak : 1.0;
            size_t count = series->values.size();
            double step = count > 1 ? w / static_cast<double>(count - 1) : 0.0;

            QPainterPath linePath;
            for (size_t i = 0; i < count; ++i) {
                double px = count > 1 ? static_cast<double>(i) * step : w * 0.5;
                double py = h - h * std::clamp(series->values[i] / scale, 0.0, 1.0);
                if (i == 0) linePath.moveTo(px, py);
                else linePath.lineTo(px, py);
            }
            double op = series->opacity.value_or(1.0);
            double lw = series->strokeWidth.value_or(2.0);
            if (series->area) {
                QPainterPath areaPath = linePath;
                double lastX = count > 1 ? static_cast<double>(count - 1) * step : w * 0.5;
                double firstX = count > 1 ? 0.0 : w * 0.5;
                areaPath.lineTo(lastX, h);
                areaPath.lineTo(firstX, h);
                areaPath.closeSubpath();
                painter->fillPath(areaPath, resolve(series->fill.value_or(B::Paint("accent")), op));
                if (series->stroke) {
                    QPen pen(resolve(*series->stroke, op), lw, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
                    painter->setPen(pen);
                    painter->drawPath(linePath);
                }
            } else {
                QPen pen(resolve(series->stroke.value_or(B::Paint("accent")), op), lw, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
                painter->setPen(pen);
                painter->drawPath(linePath);
            }
        } else if (auto const* pat = std::get_if<B::PatternOp>(&opVar)) {
            if (!pat->pattern) continue;
            double sett = 0.0;
            for (auto const& b : pat->pattern->bands) sett += std::max(0.0, b.width);
            if (sett <= 0.0) continue;
            double alpha = pat->opacity.value_or(1.0);
            for (bool across : {true, false}) {
                double extent = across ? w : h;
                double offset = 0.0;
                while (offset < extent) {
                    for (auto const& band : pat->pattern->bands) {
                        if (band.width <= 0.0) continue;
                        if (band.color.Given()) {
                            QColor col = resolve(band.color, alpha * band.opacity);
                            QRectF strip = across ? QRectF(offset, 0.0, band.width, h)
                                                  : QRectF(0.0, offset, w, band.width);
                            painter->fillRect(strip, col);
                        }
                        offset += band.width;
                        if (offset >= extent) break;
                    }
                }
            }
            if (pat->pattern->twill) {
                QPen twillPen(resolve(B::Paint("text.primary"), alpha * 0.05), 0.5);
                painter->setPen(twillPen);
                for (double start = -h; start < w; start += 3.0) {
                    painter->drawLine(QPointF(start, h), QPointF(start + h, 0.0));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// BernSvgItem

BernSvgItem::BernSvgItem(QQuickItem* parent) : QQuickPaintedItem(parent) {
    setAcceptHoverEvents(true);
    setAcceptedMouseButtons(Qt::LeftButton);
    m_timer = new QTimer(this);
    m_timer->setInterval(16);
    QObject::connect(m_timer, &QTimer::timeout, this, &BernSvgItem::Tick);
}

BernSvgItem::~BernSvgItem() {
    if (m_timer) m_timer->stop();
    if (m_player) {
        bern_svg_free(m_player);
        m_player = nullptr;
    }
}

void BernSvgItem::Load(std::string const& key, QByteArray const& data) {
    if (m_key == key && m_player) return;
    if (m_player) {
        bern_svg_free(m_player);
        m_player = nullptr;
    }
    m_key = key;
    if (data.isEmpty()) return;
    m_player = bern_svg_open(
        reinterpret_cast<uint8_t const*>(key.data()), key.size(),
        reinterpret_cast<uint8_t const*>(data.constData()), static_cast<size_t>(data.size()));
    Tick();
}

void BernSvgItem::Configure(bool playing, double speed, double restart, uint8_t fit,
    bool interactive, bool dark, bool reducedMotion, QColor const& textColor) {
    m_playing = playing;
    m_speed = speed;
    m_restart = restart;
    m_fit = fit;
    m_interactive = interactive;
    m_dark = dark;
    m_reducedMotion = reducedMotion;
    m_textColor = textColor;

    if (m_player) {
        uint32_t rgba = (static_cast<uint32_t>(textColor.red()) << 24) |
                        (static_cast<uint32_t>(textColor.green()) << 16) |
                        (static_cast<uint32_t>(textColor.blue()) << 8) |
                        static_cast<uint32_t>(textColor.alpha());
        bern_svg_configure(m_player, playing ? 1 : 0, speed, restart, fit,
            interactive ? 1 : 0, dark ? 1 : 0, reducedMotion ? 1 : 0, rgba);
    }
    if (m_playing && !m_reducedMotion) {
        if (!m_timer->isActive()) m_timer->start();
    } else {
        m_timer->stop();
    }
    Tick();
}

void BernSvgItem::Tick() {
    if (!m_player) return;
    double scale = window() ? window()->effectiveDevicePixelRatio() : 1.0;
    uint32_t wPx = static_cast<uint32_t>(std::max<long>(1L, std::lround(width() * scale)));
    uint32_t hPx = static_cast<uint32_t>(std::max<long>(1L, std::lround(height() * scale)));
    if (wPx == 0 || hPx == 0) return;

    double nowSecs = MonotonicMillis() / 1000.0;
    uint8_t changed = bern_svg_render(m_player, nowSecs, wPx, hPx, 0 /* RGBA8 */);
    uint8_t const* ptr = bern_svg_pixels_ptr(m_player);
    size_t len = bern_svg_pixels_len(m_player);
    if (ptr && len >= static_cast<size_t>(wPx) * hPx * 4 && (changed || m_image.isNull())) {
        QImage view(ptr, static_cast<int>(wPx), static_cast<int>(hPx),
            static_cast<int>(wPx * 4), QImage::Format_RGBA8888_Premultiplied);
        m_image = view.copy();
        update();
    }
}

void BernSvgItem::paint(QPainter* painter) {
    if (!painter || m_image.isNull()) return;
    painter->setRenderHint(QPainter::SmoothPixmapTransform, true);
    painter->drawImage(QRectF(0.0, 0.0, width(), height()), m_image);
}

void BernSvgItem::hoverMoveEvent(QHoverEvent* event) {
    if (m_player && m_interactive) {
        auto pt = event->position();
        if (bern_svg_pointer(m_player, 0, static_cast<float>(pt.x()), static_cast<float>(pt.y()))) Tick();
    }
}

void BernSvgItem::hoverLeaveEvent(QHoverEvent*) {
    if (m_player && m_interactive) {
        if (bern_svg_pointer(m_player, 3, -1.0f, -1.0f)) Tick();
    }
}

void BernSvgItem::mousePressEvent(QMouseEvent* event) {
    if (m_player && m_interactive) {
        auto pt = event->position();
        if (bern_svg_pointer(m_player, 1, static_cast<float>(pt.x()), static_cast<float>(pt.y()))) Tick();
    }
}

void BernSvgItem::mouseReleaseEvent(QMouseEvent* event) {
    if (m_player && m_interactive) {
        auto pt = event->position();
        if (bern_svg_pointer(m_player, 2, static_cast<float>(pt.x()), static_cast<float>(pt.y()))) Tick();
    }
}

void BernSvgItem::mouseMoveEvent(QMouseEvent* event) {
    if (m_player && m_interactive) {
        auto pt = event->position();
        if (bern_svg_pointer(m_player, 0, static_cast<float>(pt.x()), static_cast<float>(pt.y()))) Tick();
    }
}

// ---------------------------------------------------------------------------
// BernVideoItem

BernVideoItem::BernVideoItem(QQuickItem* parent) : QQuickPaintedItem(parent) {
    setAntialiasing(true);
    setOpaquePainting(false);
}

BernVideoItem::~BernVideoItem() {
    Detach();
}

void BernVideoItem::SetFit(std::string const& fit) {
    m_fit = fit.empty() ? "contain" : fit;
    update();
}

void BernVideoItem::SetCorner(double radius) {
    m_corner = std::max(0.0, radius);
    update();
}

void BernVideoItem::SetFrame(QImage const& img) {
    m_frame = img;
    update();
}

void BernVideoItem::AttachPlayer(std::string const& playerId, std::string const& windowId) {
    Detach();
    m_player = playerId;
    m_windowId = windowId;
    if (m_player.empty()) return;

    QPointer<BernVideoItem> weak(this);
    m_screenToken = Media::Show(m_player, [weak](Media::Frames const& frames) {
        if (!weak) return;
        if (!frames.frame.isNull()) {
            weak->SetFrame(frames.frame);
        }
    });

    if (Media::Kernel()) {
        double scale = window() ? window()->effectiveDevicePixelRatio() : 1.0;
        Media::SurfaceSize sz{
            static_cast<uint32_t>(std::max<long>(1L, std::lround(width() * scale))),
            static_cast<uint32_t>(std::max<long>(1L, std::lround(height() * scale))),
            scale,
        };
        uint32_t fitCode = (m_fit == "cover") ? 1u : (m_fit == "fill" ? 2u : 0u);
        if (Media::KernelSurfaceKind() == 2) {
            m_kernelToken = Media::AttachFrameSink(reinterpret_cast<uint64_t>(this), sz, fitCode, m_player, m_windowId);
        } else if (window()) {
            m_kernelToken = Media::AttachNativeWindow(static_cast<uint64_t>(window()->winId()), sz, fitCode, m_player, m_windowId);
        }
    }
}

void BernVideoItem::SetDirectSource(QString const& url) {
#ifdef BERN_WITH_MULTIMEDIA
    if (url.isEmpty()) return;
    if (!m_directPlayer) {
        auto* player = new QMediaPlayer(this);
        auto* audio = new QAudioOutput(player);
        auto* sink = new QVideoSink(player);
        player->setAudioOutput(audio);
        player->setVideoSink(sink);
        QPointer<BernVideoItem> weak(this);
        QObject::connect(sink, &QVideoSink::videoFrameChanged, this, [weak](QVideoFrame const& frame) {
            if (!weak || !frame.isValid()) return;
            QImage img = frame.toImage();
            if (!img.isNull()) weak->SetFrame(img);
        });
        m_directPlayer = player;
    }
    auto* player = qobject_cast<QMediaPlayer*>(m_directPlayer);
    if (player) {
        QUrl target = url.contains(QStringLiteral("://")) ? QUrl(url) : QUrl::fromLocalFile(url);
        if (player->source() != target) {
            player->setSource(target);
            player->play();
        }
    }
#else
    (void)url;
#endif
}

void BernVideoItem::Detach() {
    if (m_screenToken != 0) {
        Media::Hide(m_screenToken);
        m_screenToken = 0;
    }
    if (!m_kernelToken.empty()) {
        Media::Detach(m_kernelToken);
        m_kernelToken.clear();
    }
#ifdef BERN_WITH_MULTIMEDIA
    if (auto* player = qobject_cast<QMediaPlayer*>(m_directPlayer)) {
        player->stop();
        player->deleteLater();
        m_directPlayer = nullptr;
    }
#endif
}

void BernVideoItem::SyncSurfaceSize() {
    double scale = window() ? window()->effectiveDevicePixelRatio() : 1.0;
    uint32_t wPx = static_cast<uint32_t>(std::max<long>(1L, std::lround(width() * scale)));
    uint32_t hPx = static_cast<uint32_t>(std::max<long>(1L, std::lround(height() * scale)));
    if (m_screenToken != 0) {
        Media::Resize(m_screenToken, wPx, hPx);
    }
    if (!m_kernelToken.empty()) {
        Media::Resize(m_kernelToken, Media::SurfaceSize{wPx, hPx, scale});
    }
}

void BernVideoItem::geometryChange(QRectF const& newGeometry, QRectF const& oldGeometry) {
    QQuickPaintedItem::geometryChange(newGeometry, oldGeometry);
    if (std::abs(newGeometry.width() - oldGeometry.width()) >= 0.5 ||
        std::abs(newGeometry.height() - oldGeometry.height()) >= 0.5) {
        SyncSurfaceSize();
    }
}

void BernVideoItem::paint(QPainter* painter) {
    if (!painter) return;
    QRectF bounds(0.0, 0.0, width(), height());
    if (bounds.isEmpty()) return;

    painter->setRenderHint(QPainter::Antialiasing, true);
    painter->setRenderHint(QPainter::SmoothPixmapTransform, true);

    if (m_corner > 0.0) {
        QPainterPath clip;
        clip.addRoundedRect(bounds, m_corner, m_corner);
        painter->setClipPath(clip);
    }

    painter->fillRect(bounds, QColor(0, 0, 0));
    if (m_frame.isNull()) return;

    QSizeF srcSize(m_frame.size());
    if (srcSize.width() <= 0.0 || srcSize.height() <= 0.0) return;

    if (m_fit == "fill") {
        painter->drawImage(bounds, m_frame);
    } else if (m_fit == "cover") {
        double scale = std::max(bounds.width() / srcSize.width(), bounds.height() / srcSize.height());
        double drawW = srcSize.width() * scale;
        double drawH = srcSize.height() * scale;
        QRectF dst((bounds.width() - drawW) * 0.5, (bounds.height() - drawH) * 0.5, drawW, drawH);
        painter->drawImage(dst, m_frame);
    } else {
        // contain
        double scale = std::min(bounds.width() / srcSize.width(), bounds.height() / srcSize.height());
        double drawW = srcSize.width() * scale;
        double drawH = srcSize.height() * scale;
        QRectF dst((bounds.width() - drawW) * 0.5, (bounds.height() - drawH) * 0.5, drawW, drawH);
        painter->drawImage(dst, m_frame);
    }
}

// ---------------------------------------------------------------------------
// Namespace B: Canvas, Svg, Video, WebPage builders

namespace B {

void Canvas(Parent const& p, Ctx const& c, CanvasProps props, std::function<std::vector<DrawOp>(Ctx const&)> ops) {
    auto* item = new BernCanvasItem(c.win);
    if (!props.width.Given()) item->setProperty("bernFillW", true);
    if (!props.height.Given()) item->setProperty("bernFillH", true);

    QPointer<BernCanvasItem> weak(item);
    Reactive::Run([weak, c, props, ops] {
        if (!weak) return;
        themeTick.Get();
        if (props.width.Given()) {
            double w = props.width.Now(c);
            weak->setProperty("bernFixedW", w);
            weak->setImplicitWidth(w);
        }
        if (props.height.Given()) {
            double h = props.height.Now(c);
            weak->setProperty("bernFixedH", h);
            weak->setImplicitHeight(h);
        }
        bool dark = IsDark(c.win);
        weak->SetOps(ops ? ops(c) : std::vector<DrawOp>{}, dark);
    });

    p.Add(item);
}

void Svg(Parent const& p, Ctx const& c, SvgProps props) {
    auto* item = new BernSvgItem();
    if (!props.width.Given()) item->setProperty("bernFillW", true);
    if (!props.height.Given()) item->setProperty("bernFillH", true);

    QPointer<BernSvgItem> weak(item);
    Reactive::Run([weak, c, props] {
        if (!weak) return;
        themeTick.Get();
        if (props.width.Given()) {
            double w = props.width.Now(c);
            weak->setProperty("bernFixedW", w);
            weak->setImplicitWidth(w);
        }
        if (props.height.Given()) {
            double h = props.height.Now(c);
            weak->setProperty("bernFixedH", h);
            weak->setImplicitHeight(h);
        }

        if (props.data) {
            QByteArray raw = props.data(c).toUtf8();
            weak->Load("inline:" + std::to_string(qHash(raw)), raw);
        } else if (props.source && *props.source) {
            if (auto url = ResourceUrl(props.source)) {
                if (auto path = Host::FilePath(*url)) {
                    QFile f(*path);
                    if (f.open(QIODevice::ReadOnly)) {
                        weak->Load(props.source, f.readAll());
                    }
                }
            }
        }

        bool playing = props.playing ? R::Truthy(props.playing(c)) : true;
        double speed = props.speed ? R::AsDouble(props.speed(c)) : 1.0;
        double restart = props.restart ? R::AsDouble(props.restart(c)) : 0.0;
        uint8_t fit = 0;
        if (props.fit) {
            std::string_view f(props.fit);
            if (f == "cover") fit = 1;
            else if (f == "fill") fit = 2;
        }
        bool dark = IsDark(c.win);
        QColor textCol = ColorOf(c.win, dark, Paint("text.primary"));
        weak->Configure(playing, speed, restart, fit, props.interactive, dark, false, textCol);
    });

    p.Add(item);
}

void Video(Parent const& p, Ctx const& c, VideoProps props) {
    auto* layer = new BernBoxItem(BoxMode::Layers);
    layer->fillWidth = true;
    layer->fillHeight = true;

    auto* video = new BernVideoItem();
    video->setProperty("bernFillW", true);
    video->setProperty("bernFillH", true);
    video->SetFit(props.fit ? std::string(props.fit) : std::string("contain"));

    if (props.player && *props.player) {
        video->AttachPlayer(props.player, c.win ? c.win->id : std::string());
    }

    QPointer<BernVideoItem> weakVideo(video);
    Reactive::Run([weakVideo, c, props] {
        if (!weakVideo) return;
        if (props.corner.Given()) weakVideo->SetCorner(props.corner.Now(c));
        if (props.source && !props.player) {
            if (auto url = R::Url(props.source(c))) {
                weakVideo->SetDirectSource(Wide(*url));
            }
        }
    });

    Parent::Of(layer).Add(video);

    // Optional built-in transport bar when `controls: true` and bound to a named player.
    if (props.controls && props.player && *props.player) {
        std::string playerId(props.player);
        auto* barWrap = new BernBoxItem(BoxMode::Column);
        barWrap->fillWidth = true;
        barWrap->padLeft = barWrap->padRight = 12.0;
        barWrap->padBottom = 10.0;
        barWrap->setProperty("bernAlignV", static_cast<int>(Align::Trailing));

        auto* bar = new BernBoxItem(BoxMode::Row);
        bar->fillWidth = true;
        bar->gap = 8.0;
        bar->crossV = Align::Center;

        ButtonProps playBtn;
        playBtn.icon = "play.fill";
        playBtn.prominence = "quiet";
        playBtn.action = [playerId](Ctx const& ctx) {
            auto st = Media::Peek(playerId);
            if (st && st->Playing()) MediaOps::Send(ctx, MediaOp::Pause, playerId);
            else MediaOps::Send(ctx, MediaOp::Play, playerId);
        };
        Button(Parent::Of(bar), c, std::move(playBtn));

        SliderProps seek;
        seek.current = [playerId](Ctx const&) {
            auto st = Media::State(playerId).value_or(PlayerState{});
            double dur = st.durationMs ? static_cast<double>(*st.durationMs) : 0.0;
            return Value::Float(dur > 0.0 ? std::clamp(static_cast<double>(st.positionMs) / dur, 0.0, 1.0) : 0.0);
        };
        seek.change = [playerId](Ctx const& ctx, Value const& v) {
            auto st = Media::Peek(playerId);
            if (!st || !st->durationMs) return;
            int64_t targetMs = static_cast<int64_t>(std::llround(R::AsDouble(v) * static_cast<double>(*st->durationMs)));
            MediaOps::Send(ctx, MediaOp::Seek, playerId, {Value::Int(targetMs)});
        };
        seek.labelHidden = true;
        Slider(Parent::Of(bar), c, std::move(seek));

        Parent::Of(barWrap).Add(bar);
        Parent::Of(layer).Add(barWrap);
    }

    p.Add(layer);

    if (props.id && *props.id) {
        Actions act;
        act.focus = FocusOf(video);
        Controls::Register(c, props.id, "video",
            [c, lbl = props.label] { return lbl ? lbl(c) : QStringLiteral("Video"); },
            [] { return true; }, std::move(act));
    }
}

void WebPage(Parent const& p, Ctx const& c, WebPageProps props) {
#ifdef BERN_WITH_WEBENGINE
    QQuickItem* web = CreateQmlItem("qrc:/Bern/BernWebPage.qml", nullptr);
    if (web) {
        web->setProperty("bernFillW", true);
        web->setProperty("bernFillH", true);
        QPointer<QQuickItem> weakWeb(web);
        Reactive::Run([weakWeb, c, url = props.url] {
            if (!weakWeb || !url) return;
            QString target = url(c);
            if (!target.isEmpty()) {
                QMetaObject::invokeMethod(weakWeb, "loadUrl", Q_ARG(QVariant, QVariant(target)));
            }
        });
        if (props.closeOn && props.action && web->metaObject()->indexOfSignal("urlUpdated(QString)") >= 0) {
            ConnectQml(web, SIGNAL(urlUpdated(QString)), web, [c, props](QString const& currentUrl) {
                QString needle = props.closeOn(c);
                if (!needle.isEmpty() && currentUrl.contains(needle)) {
                    props.action(c);
                }
            });
        }
        p.Add(web);
        return;
    }
#endif
    // Graceful placeholder when QtWebEngineQuick is not enabled in the build.
    EmptyStateProps ep;
    ep.title = props.label ? props.label : [](Ctx const&) { return QStringLiteral("Web View"); };
    ep.message = [c, url = props.url](Ctx const&) {
        QString u = url ? url(c) : QString();
        return u.isEmpty()
                   ? QStringLiteral("QtWebEngineQuick is not enabled in this build.")
                   : QStringLiteral("QtWebEngineQuick is not enabled in this build.\n%1").arg(u);
    };
    ep.icon = "globe";
    EmptyState(p, c, std::move(ep), [url = props.url](Parent const& ap, Ctx const& ac) {
        if (!url) return;
        ButtonProps bp;
        bp.label = [](Ctx const&) { return QStringLiteral("Open in Browser"); };
        bp.action = [url](Ctx const& ctx) {
            QString u = url(ctx);
            if (!u.isEmpty()) QDesktopServices::openUrl(QUrl(u));
        };
        Button(ap, ac, std::move(bp));
    });
}

}  // namespace B

}  // namespace bern::qt
