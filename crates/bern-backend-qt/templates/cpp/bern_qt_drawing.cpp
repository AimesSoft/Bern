// Bern runtime for Linux / Qt 6: Scene Graph (QQuickItem::updatePaintNode)
// RHI implementations of BernSurfaceItem, BernCanvasItem, BernSvgItem
// (animated interactive SVG via bern_svg_* with visibility-linked timer),
// BernVideoItem (Media::Show / custom media kernel FrameSink / optional
// QMediaPlayer with direct-map fast path), and B::WebPage (optional
// QtWebEngineQuick).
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
#include <QVideoFrameFormat>
#include <QVideoSink>
#endif

#ifdef BERN_WITH_WEBENGINE
#include <QNetworkCookie>
#include <QQuickWebEngineProfile>
#include <QTimer>
#include <QWebEngineCookieStore>
#endif

#include <algorithm>
#include <cmath>
#include <list>
#include <mutex>
#include <unordered_map>

namespace bern::qt {

// ---------------------------------------------------------------------------
// Bounded LRU average image color cache (max 256 entries) for `ShapeOp::fillFrom`

namespace {

constexpr size_t kMaxAverageImageColorEntries = 256;
constexpr int kMaxOffscreenCanvasSidePx = 2048;
constexpr int kMaxOffscreenSurfaceSidePx = 1024;

struct AverageColorLru {
    using Entry = std::pair<std::string, QColor>;
    std::mutex lock;
    std::list<Entry> lru;
    std::unordered_map<std::string, std::list<Entry>::iterator> index;
};

AverageColorLru& AvgColorCache() {
    static AverageColorLru cache;
    return cache;
}

std::optional<QColor> AverageImageColor(std::string const& url) {
    if (url.empty()) return std::nullopt;
    {
        auto& cache = AvgColorCache();
        std::lock_guard held(cache.lock);
        if (auto it = cache.index.find(url); it != cache.index.end()) {
            cache.lru.splice(cache.lru.end(), cache.lru, it->second);
            return it->second->second.isValid() ? std::optional<QColor>(it->second->second) : std::nullopt;
        }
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

    {
        auto& cache = AvgColorCache();
        std::lock_guard held(cache.lock);
        if (auto it = cache.index.find(url); it != cache.index.end()) {
            it->second->second = avg;
            cache.lru.splice(cache.lru.end(), cache.lru, it->second);
        } else {
            cache.lru.emplace_back(url, avg);
            auto inserted = std::prev(cache.lru.end());
            cache.index.emplace(inserted->first, inserted);
            while (cache.lru.size() > kMaxAverageImageColorEntries) {
                auto oldest = cache.lru.begin();
                cache.index.erase(oldest->first);
                cache.lru.pop_front();
            }
        }
    }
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

void AppendRectBorderNodes(QSGNode* parent, QRectF const& rect, double lw, QColor const& color) {
    if (!parent || lw <= 0.0 || color.alpha() == 0 || rect.width() <= 0.0 || rect.height() <= 0.0) return;
    double t = std::min(lw, std::min(rect.width(), rect.height()) * 0.5);
    parent->appendChildNode(new QSGSimpleRectNode(QRectF(rect.x(), rect.y(), rect.width(), t), color));
    parent->appendChildNode(new QSGSimpleRectNode(QRectF(rect.x(), rect.bottom() - t, rect.width(), t), color));
    double midH = std::max(0.0, rect.height() - t * 2.0);
    if (midH > 0.0) {
        parent->appendChildNode(new QSGSimpleRectNode(QRectF(rect.x(), rect.y() + t, t, midH), color));
        parent->appendChildNode(new QSGSimpleRectNode(QRectF(rect.right() - t, rect.y() + t, t, midH), color));
    }
}

QSGGeometryNode* MakeFadeRectNode(QRectF const& rect, QColor const& col, std::string_view fade) {
    auto* geom = new QSGGeometry(QSGGeometry::defaultAttributes_ColoredPoint2D(), 4);
    geom->setDrawingMode(QSGGeometry::DrawTriangleStrip);
    auto* v = geom->vertexDataAsColoredPoint2D();

    // QSGVertexColorMaterial consumes premultiplied RGBA bytes.
    uint8_t a = static_cast<uint8_t>(std::clamp(col.alpha(), 0, 255));
    uint8_t r = static_cast<uint8_t>((col.red() * a + 127) / 255);
    uint8_t g = static_cast<uint8_t>((col.green() * a + 127) / 255);
    uint8_t b = static_cast<uint8_t>((col.blue() * a + 127) / 255);

    auto setVert = [&](int idx, double px, double py, bool solid) {
        if (solid) v[idx].set(static_cast<float>(px), static_cast<float>(py), r, g, b, a);
        else v[idx].set(static_cast<float>(px), static_cast<float>(py), 0, 0, 0, 0);
    };

    bool tlSolid = true, trSolid = true, blSolid = false, brSolid = false;
    if (fade == "up") {
        tlSolid = false; trSolid = false; blSolid = true; brSolid = true;
    } else if (fade == "left") {
        tlSolid = false; trSolid = true; blSolid = false; brSolid = true;
    } else if (fade == "right") {
        tlSolid = true; trSolid = false; blSolid = true; brSolid = false;
    }

    setVert(0, rect.left(), rect.top(), tlSolid);
    setVert(1, rect.left(), rect.bottom(), blSolid);
    setVert(2, rect.right(), rect.top(), trSolid);
    setVert(3, rect.right(), rect.bottom(), brSolid);

    auto* node = new QSGGeometryNode();
    node->setGeometry(geom);
    node->setFlag(QSGNode::OwnsGeometry);
    node->setMaterial(new QSGVertexColorMaterial());
    node->setFlag(QSGNode::OwnsMaterial);
    return node;
}

QSGGeometry* BuildRoundedRectClipGeometry(QRectF const& rect, double radius) {
    constexpr int kArcSegs = 6;
    double r = std::clamp(radius, 0.0, std::min(rect.width(), rect.height()) * 0.5);
    int totalVerts = 1 + 4 * (kArcSegs + 1) + 1;
    auto* geom = new QSGGeometry(QSGGeometry::defaultAttributes_Point2D(), totalVerts);
    geom->setDrawingMode(QSGGeometry::DrawTriangleFan);
    auto* pts = geom->vertexDataAsPoint2D();

    float cx = static_cast<float>(rect.center().x());
    float cy = static_cast<float>(rect.center().y());
    int k = 0;
    pts[k++].set(cx, cy);

    struct Corner { double x, y, a0; };
    double const pi = 3.14159265358979323846;
    Corner const corners[4] = {
        {rect.right() - r, rect.top() + r, -pi * 0.5},
        {rect.right() - r, rect.bottom() - r, 0.0},
        {rect.left() + r, rect.bottom() - r, pi * 0.5},
        {rect.left() + r, rect.top() + r, pi},
    };
    for (int c = 0; c < 4; ++c) {
        for (int s = 0; s <= kArcSegs; ++s) {
            double ang = corners[c].a0 + (pi * 0.5) * (static_cast<double>(s) / static_cast<double>(kArcSegs));
            pts[k++].set(
                static_cast<float>(corners[c].x + std::cos(ang) * r),
                static_cast<float>(corners[c].y + std::sin(ang) * r));
        }
    }
    pts[k] = pts[1];
    return geom;
}

bool CanRenderCanvasDirectlyInSceneGraph(std::vector<B::DrawOp> const& ops) {
    for (auto const& opVar : ops) {
        auto const* shape = std::get_if<B::ShapeOp>(&opVar);
        if (!shape) return false;
        std::string_view kind = shape->kind ? shape->kind : "rect";
        if (kind != "rect") return false;
        if (shape->dash && *shape->dash > 0.0) return false;
    }
    return true;
}

}  // namespace

void TrimAverageImageColorCache(size_t maxEntries) {
    auto& cache = AvgColorCache();
    std::lock_guard held(cache.lock);
    while (cache.lru.size() > maxEntries) {
        auto oldest = cache.lru.begin();
        cache.index.erase(oldest->first);
        cache.lru.pop_front();
    }
}

// ---------------------------------------------------------------------------
// BernSurfaceItem (pure C++ Scene Graph surface primitive)

BernSurfaceItem::BernSurfaceItem(QQuickItem* parent) : QQuickItem(parent) {
    setFlag(ItemHasContents, true);
}

void BernSurfaceItem::setColor(QColor const& c) {
    if (m_color == c) return;
    m_color = c;
    m_dirty = true;
    update();
}

void BernSurfaceItem::setRadius(qreal r) {
    qreal clamped = std::max<qreal>(0.0, r);
    if (std::abs(m_radius - clamped) < 0.01) return;
    m_radius = clamped;
    m_dirty = true;
    update();
}

void BernSurfaceItem::setBorderColor(QColor const& c) {
    if (m_borderColor == c) return;
    m_borderColor = c;
    m_dirty = true;
    update();
}

void BernSurfaceItem::setBorderWidth(qreal w) {
    qreal clamped = std::max<qreal>(0.0, w);
    if (std::abs(m_borderWidth - clamped) < 0.01) return;
    m_borderWidth = clamped;
    m_dirty = true;
    update();
}

void BernSurfaceItem::geometryChange(QRectF const& newGeometry, QRectF const& oldGeometry) {
    QQuickItem::geometryChange(newGeometry, oldGeometry);
    if (std::abs(newGeometry.width() - oldGeometry.width()) >= 0.5 ||
        std::abs(newGeometry.height() - oldGeometry.height()) >= 0.5) {
        m_dirty = true;
        update();
    }
}

QSGNode* BernSurfaceItem::updatePaintNode(QSGNode* oldNode, UpdatePaintNodeData*) {
    double const w = width();
    double const h = height();
    if (w <= 0.0 || h <= 0.0 || (m_color.alpha() == 0 && (m_borderWidth <= 0.0 || m_borderColor.alpha() == 0))) {
        delete oldNode;
        return nullptr;
    }

    double const dpr = window() ? window()->effectiveDevicePixelRatio() : 1.0;
    if (!m_dirty && oldNode &&
        std::abs(m_cachedSize.width() - w) < 0.5 &&
        std::abs(m_cachedSize.height() - h) < 0.5 &&
        std::abs(m_cachedDpr - dpr) < 0.01) {
        return oldNode;
    }

    delete oldNode;
    m_cachedSize = QSizeF(w, h);
    m_cachedDpr = dpr;
    m_dirty = false;

    // Fast path: sharp rectangle -> direct GPU QSGSimpleRectNode(s), zero offscreen image.
    if (m_radius <= 0.25) {
        auto* root = new QSGNode();
        if (m_color.alpha() > 0) {
            root->appendChildNode(new QSGSimpleRectNode(QRectF(0.0, 0.0, w, h), m_color));
        }
        if (m_borderWidth > 0.0 && m_borderColor.alpha() > 0) {
            AppendRectBorderNodes(root, QRectF(0.0, 0.0, w, h), m_borderWidth, m_borderColor);
        }
        return root;
    }

    if (!window()) return nullptr;
    double scale = dpr;
    int pw = std::max(1, static_cast<int>(std::lround(w * scale)));
    int ph = std::max(1, static_cast<int>(std::lround(h * scale)));
    if (pw > kMaxOffscreenSurfaceSidePx || ph > kMaxOffscreenSurfaceSidePx) {
        double down = std::min(
            static_cast<double>(kMaxOffscreenSurfaceSidePx) / static_cast<double>(pw),
            static_cast<double>(kMaxOffscreenSurfaceSidePx) / static_cast<double>(ph));
        pw = std::max(1, static_cast<int>(std::lround(pw * down)));
        ph = std::max(1, static_cast<int>(std::lround(ph * down)));
        scale *= down;
    }

    QImage img(pw, ph, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    QPainter painter(&img);
    painter.setRenderHint(QPainter::Antialiasing, true);
    painter.scale(scale, scale);
    double r = std::clamp(static_cast<double>(m_radius), 0.0, std::min(w, h) * 0.5);
    if (m_color.alpha() > 0) {
        painter.setPen(Qt::NoPen);
        painter.setBrush(m_color);
        painter.drawRoundedRect(QRectF(0.0, 0.0, w, h), r, r);
    }
    if (m_borderWidth > 0.0 && m_borderColor.alpha() > 0) {
        double half = m_borderWidth * 0.5;
        painter.setPen(QPen(m_borderColor, m_borderWidth));
        painter.setBrush(Qt::NoBrush);
        painter.drawRoundedRect(QRectF(half, half, std::max(0.0, w - m_borderWidth), std::max(0.0, h - m_borderWidth)),
            std::max(0.0, r - half), std::max(0.0, r - half));
    }
    painter.end();

    auto* texNode = new QSGSimpleTextureNode();
    texNode->setOwnsTexture(true);
    texNode->setFiltering(QSGTexture::Linear);
    texNode->setTexture(window()->createTextureFromImage(img, QQuickWindow::TextureHasAlphaChannel));
    texNode->setRect(0.0, 0.0, w, h);
    return texNode;
}

// ---------------------------------------------------------------------------
// BernCanvasItem (Scene Graph RHI: direct QSG nodes + dirty-cached texture)

BernCanvasItem::BernCanvasItem(Win* win, QQuickItem* parent)
    : QQuickItem(parent), m_win(win) {
    setFlag(ItemHasContents, true);
    setAntialiasing(true);
}

void BernCanvasItem::SetOps(std::vector<B::DrawOp> ops, bool dark) {
    m_ops = std::move(ops);
    m_dark = dark;
    m_dirty = true;
    update();
}

void BernCanvasItem::geometryChange(QRectF const& newGeometry, QRectF const& oldGeometry) {
    QQuickItem::geometryChange(newGeometry, oldGeometry);
    if (std::abs(newGeometry.width() - oldGeometry.width()) >= 0.5 ||
        std::abs(newGeometry.height() - oldGeometry.height()) >= 0.5) {
        m_dirty = true;
        update();
    }
}

void BernCanvasItem::releaseResources() {
    m_dirty = true;
}

QSGNode* BernCanvasItem::updatePaintNode(QSGNode* oldNode, UpdatePaintNodeData*) {
    double const w = width();
    double const h = height();
    if (w <= 0.0 || h <= 0.0 || m_ops.empty()) {
        delete oldNode;
        return nullptr;
    }

    double const dpr = window() ? window()->effectiveDevicePixelRatio() : 1.0;
    if (!m_dirty && oldNode &&
        std::abs(m_cachedSize.width() - w) < 0.5 &&
        std::abs(m_cachedSize.height() - h) < 0.5 &&
        std::abs(m_cachedDpr - dpr) < 0.01) {
        return oldNode;
    }

    delete oldNode;
    m_cachedSize = QSizeF(w, h);
    m_cachedDpr = dpr;
    m_dirty = false;

    auto resolve = [&](B::Paint const& paint, double opacity) -> QColor {
        QColor c = B::ColorOf(m_win, m_dark, paint);
        c.setAlphaF(std::clamp(c.alphaF() * std::clamp(opacity, 0.0, 1.0), 0.0, 1.0));
        return c;
    };

    // Direct GPU RHI path for axis-aligned rect & fade shapes (zero offscreen CPU rasterization).
    if (CanRenderCanvasDirectlyInSceneGraph(m_ops)) {
        auto* root = new QSGNode();
        for (auto const& opVar : m_ops) {
            auto const& shape = std::get<B::ShapeOp>(opVar);
            double x = shape.x.value_or(0.0);
            double y = shape.y.value_or(0.0);
            double sw = shape.width.value_or(std::max(0.0, w - x));
            double sh = shape.height.value_or(std::max(0.0, h - y));
            if (sw <= 0.0 || sh <= 0.0) continue;
            QRectF rect(x, y, sw, sh);
            double op = shape.opacity.value_or(1.0);

            std::optional<QColor> fillCol;
            if (shape.fillFrom) {
                if (auto avg = AverageImageColor(*shape.fillFrom)) {
                    avg->setAlphaF(std::clamp(op, 0.0, 1.0));
                    fillCol = *avg;
                }
            }
            if (!fillCol && (shape.fill || !shape.stroke)) {
                fillCol = resolve(shape.fill.value_or(B::Paint("fill.strong")), op);
            }
            if (fillCol && fillCol->alpha() > 0) {
                if (shape.fade && *shape.fade) {
                    root->appendChildNode(MakeFadeRectNode(rect, *fillCol, shape.fade));
                } else {
                    root->appendChildNode(new QSGSimpleRectNode(rect, *fillCol));
                }
            }
            if (shape.stroke) {
                double lw = shape.strokeWidth.value_or(1.0);
                if (lw > 0.0) {
                    AppendRectBorderNodes(root, rect, lw, resolve(*shape.stroke, op));
                }
            }
        }
        return root;
    }

    // Complex path (rounded shapes, ellipses, series, patterns): render once when dirty
    // into a bounded offscreen image and mount as a QSGSimpleTextureNode.
    if (!window()) return nullptr;
    double scale = dpr;
    int pw = std::max(1, static_cast<int>(std::lround(w * scale)));
    int ph = std::max(1, static_cast<int>(std::lround(h * scale)));
    if (pw > kMaxOffscreenCanvasSidePx || ph > kMaxOffscreenCanvasSidePx) {
        double down = std::min(
            static_cast<double>(kMaxOffscreenCanvasSidePx) / static_cast<double>(pw),
            static_cast<double>(kMaxOffscreenCanvasSidePx) / static_cast<double>(ph));
        pw = std::max(1, static_cast<int>(std::lround(pw * down)));
        ph = std::max(1, static_cast<int>(std::lround(ph * down)));
        scale *= down;
    }

    QImage surface(pw, ph, QImage::Format_ARGB32_Premultiplied);
    surface.fill(Qt::transparent);
    QPainter painter(&surface);
    painter.setRenderHint(QPainter::Antialiasing, true);
    painter.setRenderHint(QPainter::SmoothPixmapTransform, true);
    painter.scale(scale, scale);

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
                    painter.fillPath(path, grad);
                } else {
                    painter.fillPath(path, *fillCol);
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
                    painter.setPen(pen);
                    painter.setBrush(Qt::NoBrush);
                    painter.drawPath(ShapePathFor(*shape, inset));
                }
            }
        } else if (auto const* series = std::get_if<B::SeriesOp>(&opVar)) {
            if (series->values.empty()) continue;
            double peak = series->max.value_or(*std::max_element(series->values.begin(), series->values.end()));
            double scaleY = peak > 0.0 ? peak : 1.0;
            size_t count = series->values.size();
            double step = count > 1 ? w / static_cast<double>(count - 1) : 0.0;

            QPainterPath linePath;
            for (size_t i = 0; i < count; ++i) {
                double px = count > 1 ? static_cast<double>(i) * step : w * 0.5;
                double py = h - h * std::clamp(series->values[i] / scaleY, 0.0, 1.0);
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
                painter.fillPath(areaPath, resolve(series->fill.value_or(B::Paint("accent")), op));
                if (series->stroke) {
                    QPen pen(resolve(*series->stroke, op), lw, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
                    painter.setPen(pen);
                    painter.drawPath(linePath);
                }
            } else {
                QPen pen(resolve(series->stroke.value_or(B::Paint("accent")), op), lw, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
                painter.setPen(pen);
                painter.drawPath(linePath);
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
                            painter.fillRect(strip, col);
                        }
                        offset += band.width;
                        if (offset >= extent) break;
                    }
                }
            }
            if (pat->pattern->twill) {
                QPen twillPen(resolve(B::Paint("text.primary"), alpha * 0.05), 0.5);
                painter.setPen(twillPen);
                for (double start = -h; start < w; start += 3.0) {
                    painter.drawLine(QPointF(start, h), QPointF(start + h, 0.0));
                }
            }
        }
    }
    painter.end();

    auto* texNode = new QSGSimpleTextureNode();
    texNode->setOwnsTexture(true);
    texNode->setFiltering(QSGTexture::Linear);
    texNode->setTexture(window()->createTextureFromImage(surface, QQuickWindow::TextureHasAlphaChannel));
    texNode->setRect(0.0, 0.0, w, h);
    return texNode;
}

// ---------------------------------------------------------------------------
// BernSvgItem (Scene Graph QSGSimpleTextureNode + visibility-linked timer)

BernSvgItem::BernSvgItem(QQuickItem* parent) : QQuickItem(parent) {
    setFlag(ItemHasContents, true);
    setAcceptHoverEvents(true);
    setAcceptedMouseButtons(Qt::LeftButton);
    m_timer = new QTimer(this);
    m_timer->setInterval(16);
    QObject::connect(m_timer, &QTimer::timeout, this, &BernSvgItem::Tick);
}

BernSvgItem::~BernSvgItem() {
    if (m_windowVisibleConn) QObject::disconnect(m_windowVisibleConn);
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
    if (data.isEmpty()) {
        UpdateTimerState();
        return;
    }
    m_player = bern_svg_open(
        reinterpret_cast<uint8_t const*>(key.data()), key.size(),
        reinterpret_cast<uint8_t const*>(data.constData()), static_cast<size_t>(data.size()));
    UpdateTimerState();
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
    UpdateTimerState();
    Tick();
}

void BernSvgItem::SetPageShown(bool shown) {
    if (m_pageShown == shown) return;
    m_pageShown = shown;
    UpdateTimerState();
    if (m_pageShown && isVisible()) {
        Tick();
    }
}

void BernSvgItem::UpdateTimerState() {
    if (!m_timer) return;
    bool winVisible = window() && window()->isVisible();
    bool shouldRun = m_player && m_playing && !m_reducedMotion && m_pageShown && isVisible() && winVisible;
    if (shouldRun) {
        if (!m_timer->isActive()) m_timer->start();
    } else {
        if (m_timer->isActive()) m_timer->stop();
    }
}

void BernSvgItem::geometryChange(QRectF const& newGeometry, QRectF const& oldGeometry) {
    QQuickItem::geometryChange(newGeometry, oldGeometry);
    if (std::abs(newGeometry.width() - oldGeometry.width()) >= 0.5 ||
        std::abs(newGeometry.height() - oldGeometry.height()) >= 0.5) {
        if (m_pageShown && isVisible()) {
            Tick();
        }
        update();
    }
}

void BernSvgItem::itemChange(ItemChange change, ItemChangeData const& value) {
    QQuickItem::itemChange(change, value);
    if (change == ItemVisibleHasChanged) {
        UpdateTimerState();
        if (value.boolValue && m_pageShown) {
            Tick();
        }
    } else if (change == ItemSceneChange) {
        if (m_windowVisibleConn) {
            QObject::disconnect(m_windowVisibleConn);
            m_windowVisibleConn = {};
        }
        if (value.window) {
            QPointer<BernSvgItem> weak(this);
            m_windowVisibleConn = QObject::connect(value.window, &QWindow::visibleChanged, this, [weak](bool) {
                if (weak) weak->UpdateTimerState();
            });
        }
        UpdateTimerState();
        if (value.window && m_pageShown && isVisible()) {
            Tick();
        }
    }
}

void BernSvgItem::Tick() {
    if (!m_player || !m_pageShown || !isVisible()) return;
    if (width() <= 0.0 || height() <= 0.0) return;
    double scale = window() ? window()->effectiveDevicePixelRatio() : 1.0;
    uint32_t wPx = static_cast<uint32_t>(std::clamp<long>(std::lround(width() * scale), 1L, kMaxOffscreenCanvasSidePx));
    uint32_t hPx = static_cast<uint32_t>(std::clamp<long>(std::lround(height() * scale), 1L, kMaxOffscreenCanvasSidePx));

    double nowSecs = MonotonicMillis() / 1000.0;
    uint8_t changed = bern_svg_render(m_player, nowSecs, wPx, hPx, 0 /* RGBA8 */);
    uint8_t const* ptr = bern_svg_pixels_ptr(m_player);
    size_t len = bern_svg_pixels_len(m_player);
    if (ptr && len >= static_cast<size_t>(wPx) * hPx * 4 && (changed || m_image.isNull())) {
        QImage view(ptr, static_cast<int>(wPx), static_cast<int>(hPx),
            static_cast<int>(wPx * 4), QImage::Format_RGBA8888_Premultiplied);
        m_image = view.copy();
        m_frameDirty = true;
        update();
    }
}

QSGNode* BernSvgItem::updatePaintNode(QSGNode* oldNode, UpdatePaintNodeData*) {
    if (m_image.isNull() || width() <= 0.0 || height() <= 0.0 || !window()) {
        delete oldNode;
        return nullptr;
    }
    auto* node = static_cast<QSGSimpleTextureNode*>(oldNode);
    if (!node) {
        node = new QSGSimpleTextureNode();
        node->setOwnsTexture(true);
        node->setFiltering(QSGTexture::Linear);
        m_frameDirty = true;
    }
    if (m_frameDirty || !node->texture()) {
        node->setTexture(window()->createTextureFromImage(m_image, QQuickWindow::TextureHasAlphaChannel));
        m_frameDirty = false;
    }
    node->setRect(0.0, 0.0, width(), height());
    return node;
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
// BernVideoItem (Scene Graph RHI: QSGSimpleTextureNode reuse + visibility gate)

namespace {

struct VideoSceneRoot : QSGNode {
    QSGClipNode* clipNode = nullptr;
    QSGSimpleRectNode* bgNode = nullptr;
    QSGSimpleTextureNode* texNode = nullptr;
    double cachedCorner = -1.0;
    QSizeF cachedSize;
};

#ifdef BERN_WITH_MULTIMEDIA
QImage FastExtractVideoFrame(QVideoFrame const& frame) {
    auto fmt = frame.pixelFormat();
    QImage::Format imgFmt = QImage::Format_Invalid;
    switch (fmt) {
    case QVideoFrameFormat::Format_RGBA8888: imgFmt = QImage::Format_RGBA8888; break;
    case QVideoFrameFormat::Format_RGBX8888: imgFmt = QImage::Format_RGBX8888; break;
#if Q_BYTE_ORDER == Q_LITTLE_ENDIAN
    case QVideoFrameFormat::Format_BGRA8888: imgFmt = QImage::Format_ARGB32; break;
    case QVideoFrameFormat::Format_BGRA8888_Premultiplied: imgFmt = QImage::Format_ARGB32_Premultiplied; break;
    case QVideoFrameFormat::Format_BGRX8888: imgFmt = QImage::Format_RGB32; break;
#endif
    default: break;
    }
    if (imgFmt != QImage::Format_Invalid && frame.handleType() == QVideoFrame::NoHandle) {
        QVideoFrame mapped = frame;
        if (mapped.map(QVideoFrame::ReadOnly)) {
            QImage out;
            if (uchar const* bits = mapped.bits(0)) {
                QImage view(bits, mapped.width(), mapped.height(), mapped.bytesPerLine(0), imgFmt);
                out = view.copy();
            }
            mapped.unmap();
            if (!out.isNull()) return out;
        }
    }
    return frame.toImage();
}
#endif

}  // namespace

BernVideoItem::BernVideoItem(QQuickItem* parent) : QQuickItem(parent) {
    setFlag(ItemHasContents, true);
    setClip(true);
    setAntialiasing(true);
}

BernVideoItem::~BernVideoItem() {
    if (m_windowScreenConn) {
        QObject::disconnect(m_windowScreenConn);
        m_windowScreenConn = {};
    }
    Detach();
}

void BernVideoItem::SetFit(std::string const& fit) {
    std::string next = fit.empty() ? "contain" : fit;
    if (m_fit == next) return;
    m_fit = std::move(next);
    update();
}

void BernVideoItem::SetCorner(double radius) {
    double clamped = std::max(0.0, radius);
    if (std::abs(m_corner - clamped) < 0.01) return;
    m_corner = clamped;
    update();
}

void BernVideoItem::SetFrame(QImage const& img) {
    m_frame = img;
    ++m_frameSerial;
    m_frameDirty = true;
    if (isVisible() && m_pageShown) {
        update();
    }
}

void BernVideoItem::SetPageShown(bool shown) {
    if (m_pageShown == shown) return;
    m_pageShown = shown;
    if (m_pageShown && isVisible() && !m_frame.isNull()) {
        m_frameDirty = true;
        update();
    }
}

struct BernVideoItem::FrameSinkState {
    std::mutex lock;
    QImage pending;
    std::atomic<bool> scheduled{false};
    std::atomic<bool> alive{true};
    QPointer<BernVideoItem> item;
    std::weak_ptr<FrameSinkState> self;
};

void BernVideoItem::OnKernelFrame(void* userdata, uint32_t width, uint32_t height, uint8_t const* pixels, size_t len) {
    auto* state = static_cast<FrameSinkState*>(userdata);
    if (!state || !state->alive.load(std::memory_order_acquire) || !pixels || width == 0 || height == 0) return;
    uint64_t expected = static_cast<uint64_t>(width) * static_cast<uint64_t>(height) * 4ull;
    if (len < expected || width > 16384u || height > 16384u) return;

    // `bern_media::kernel::VideoFrame` is opaque, top-down, tightly packed RGBA8.
    // `QImage::Format_RGBX8888` matches byte-order R, G, B, X (no R/B swap) and
    // marks the texture opaque for Qt Quick's scene graph.
    QImage img(static_cast<int>(width), static_cast<int>(height), QImage::Format_RGBX8888);
    if (img.isNull()) return;
    size_t rowBytes = static_cast<size_t>(width) * 4u;
    if (static_cast<size_t>(img.bytesPerLine()) == rowBytes) {
        std::memcpy(img.bits(), pixels, static_cast<size_t>(expected));
    } else {
        for (uint32_t y = 0; y < height; ++y) {
            std::memcpy(img.scanLine(static_cast<int>(y)), pixels + static_cast<size_t>(y) * rowBytes, rowBytes);
        }
    }

    {
        std::lock_guard guard(state->lock);
        if (!state->alive.load(std::memory_order_relaxed)) return;
        state->pending = std::move(img);
    }

    if (!state->scheduled.exchange(true, std::memory_order_acq_rel)) {
        auto strong = state->self.lock();
        QCoreApplication* appInstance = QCoreApplication::instance();
        if (!strong || !appInstance) {
            state->scheduled.store(false, std::memory_order_release);
            return;
        }
        QMetaObject::invokeMethod(appInstance, [strong = std::move(strong)] {
            strong->scheduled.store(false, std::memory_order_release);
            if (!strong->alive.load(std::memory_order_acquire)) return;
            QImage next;
            {
                std::lock_guard guard(strong->lock);
                next = std::move(strong->pending);
            }
            if (strong->item && !next.isNull()) {
                strong->item->SetFrame(next);
            }
        }, Qt::QueuedConnection);
    }
}

void BernVideoItem::AttachKernelSurfaceIfReady() {
    if (!Media::Kernel() || m_player.empty() || !m_kernelToken.empty()) return;
    QQuickWindow* win = window();
    if (!win) return;
    if (width() < 1.0 || height() < 1.0) return;

    double scale = win->effectiveDevicePixelRatio();
    if (!std::isfinite(scale) || scale <= 0.0) scale = 1.0;
    Media::SurfaceSize sz{
        static_cast<uint32_t>(std::max<long>(1L, std::lround(width() * scale))),
        static_cast<uint32_t>(std::max<long>(1L, std::lround(height() * scale))),
        scale,
    };
    uint32_t fitCode = (m_fit == "cover") ? 1u : (m_fit == "fill" ? 2u : 0u);
    if (Media::KernelSurfaceKind() == 2) {
        if (m_frameSinkId != 0 || m_frameSink) {
            DetachKernelSurface();
        }
        auto state = std::make_shared<FrameSinkState>();
        state->item = this;
        state->self = state;
        uint64_t sinkId = bern_media_frame_sink_register(&BernVideoItem::OnKernelFrame, state.get());
        if (sinkId == 0) return;
        m_frameSink = std::move(state);
        m_frameSinkId = sinkId;
        m_kernelToken = Media::AttachFrameSink(sinkId, sz, fitCode, m_player, m_windowId);
        if (m_kernelToken.empty()) {
            if (m_frameSink) {
                m_frameSink->alive.store(false, std::memory_order_release);
            }
            bern_media_frame_sink_unregister(sinkId);
            m_frameSinkId = 0;
            if (m_frameSink) {
                {
                    std::lock_guard guard(m_frameSink->lock);
                    m_frameSink->pending = QImage();
                }
                m_frameSink.reset();
            }
            return;
        }
        m_lastSurfaceSize = sz;
    } else {
        m_kernelToken = Media::AttachNativeWindow(static_cast<uint64_t>(win->winId()), sz, fitCode, m_player, m_windowId);
        m_lastSurfaceSize = sz;
    }
}

void BernVideoItem::DetachKernelSurface() {
    if (m_frameSink) {
        m_frameSink->alive.store(false, std::memory_order_release);
    }
    if (!m_kernelToken.empty()) {
        Media::Detach(m_kernelToken);
        m_kernelToken.clear();
    }
    if (m_frameSinkId != 0) {
        bern_media_frame_sink_unregister(m_frameSinkId);
        m_frameSinkId = 0;
    }
    if (m_frameSink) {
        {
            std::lock_guard guard(m_frameSink->lock);
            m_frameSink->pending = QImage();
        }
        m_frameSink.reset();
    }
    m_lastSurfaceSize = Media::SurfaceSize{0, 0, 0.0};
}

void BernVideoItem::AttachPlayer(std::string const& playerId, std::string const& windowId) {
    Detach();
    m_player = playerId;
    m_windowId = windowId;
    if (m_player.empty()) return;

    if (Media::Kernel()) {
        AttachKernelSurfaceIfReady();
        return;
    }

    QPointer<BernVideoItem> weak(this);
    m_screenToken = Media::Show(m_player, [weak](Media::Frames const& frames) {
        if (!weak) return;
        if (!frames.frame.isNull()) {
            weak->SetFrame(frames.frame);
        }
    });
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
            if (!weak || !frame.isValid() || !weak->isVisible() || !weak->m_pageShown) return;
            QImage img = FastExtractVideoFrame(frame);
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
    DetachKernelSurface();
#ifdef BERN_WITH_MULTIMEDIA
    if (auto* player = qobject_cast<QMediaPlayer*>(m_directPlayer)) {
        player->stop();
        player->deleteLater();
        m_directPlayer = nullptr;
    }
#endif
    m_player.clear();
    m_windowId.clear();
    m_frame = QImage();
    m_frameDirty = false;
}

void BernVideoItem::SyncSurfaceSize() {
    if (Media::Kernel() && m_kernelToken.empty()) {
        AttachKernelSurfaceIfReady();
        return;
    }
    if (width() < 1.0 || height() < 1.0) return;
    double scale = window() ? window()->effectiveDevicePixelRatio() : 1.0;
    if (!std::isfinite(scale) || scale <= 0.0) scale = 1.0;
    uint32_t wPx = static_cast<uint32_t>(std::max<long>(1L, std::lround(width() * scale)));
    uint32_t hPx = static_cast<uint32_t>(std::max<long>(1L, std::lround(height() * scale)));
    if (m_screenToken != 0) {
        Media::Resize(m_screenToken, wPx, hPx);
    }
    if (!m_kernelToken.empty()) {
        Media::SurfaceSize sz{wPx, hPx, scale};
        if (sz != m_lastSurfaceSize) {
            m_lastSurfaceSize = sz;
            Media::Resize(m_kernelToken, sz);
        }
    }
}

void BernVideoItem::geometryChange(QRectF const& newGeometry, QRectF const& oldGeometry) {
    QQuickItem::geometryChange(newGeometry, oldGeometry);
    if (std::abs(newGeometry.width() - oldGeometry.width()) >= 0.5 ||
        std::abs(newGeometry.height() - oldGeometry.height()) >= 0.5) {
        SyncSurfaceSize();
        update();
    }
}

void BernVideoItem::itemChange(ItemChange change, ItemChangeData const& value) {
    QQuickItem::itemChange(change, value);
    if (change == ItemSceneChange) {
        if (m_windowScreenConn) {
            QObject::disconnect(m_windowScreenConn);
            m_windowScreenConn = {};
        }
        if (value.window) {
            QPointer<BernVideoItem> weak(this);
            m_windowScreenConn = QObject::connect(value.window, &QWindow::screenChanged, this, [weak](QScreen*) {
                if (weak) weak->SyncSurfaceSize();
            });
            SyncSurfaceSize();
        } else {
            DetachKernelSurface();
        }
    } else if (change == ItemVisibleHasChanged && value.boolValue && m_pageShown && !m_frame.isNull()) {
        m_frameDirty = true;
        update();
    }
}

QSGNode* BernVideoItem::updatePaintNode(QSGNode* oldNode, UpdatePaintNodeData*) {
    QRectF bounds(0.0, 0.0, width(), height());
    if (bounds.isEmpty() || !window()) {
        delete oldNode;
        return nullptr;
    }

    auto* root = static_cast<VideoSceneRoot*>(oldNode);
    bool wantClip = m_corner > 0.25;
    if (root && ((root->clipNode != nullptr) != wantClip)) {
        delete root;
        root = nullptr;
    }

    if (!root) {
        root = new VideoSceneRoot();
        QSGNode* container = root;
        if (wantClip) {
            root->clipNode = new QSGClipNode();
            root->clipNode->setIsRectangular(false);
            root->clipNode->setGeometry(BuildRoundedRectClipGeometry(bounds, m_corner));
            root->clipNode->setFlag(QSGNode::OwnsGeometry);
            root->appendChildNode(root->clipNode);
            container = root->clipNode;
        }
        root->bgNode = new QSGSimpleRectNode(bounds, QColor(0, 0, 0));
        container->appendChildNode(root->bgNode);
        root->cachedCorner = m_corner;
        root->cachedSize = bounds.size();
    } else {
        if (root->bgNode) root->bgNode->setRect(bounds);
        if (root->clipNode &&
            (std::abs(root->cachedCorner - m_corner) >= 0.25 ||
             std::abs(root->cachedSize.width() - bounds.width()) >= 0.5 ||
             std::abs(root->cachedSize.height() - bounds.height()) >= 0.5)) {
            root->clipNode->setGeometry(BuildRoundedRectClipGeometry(bounds, m_corner));
            root->cachedCorner = m_corner;
            root->cachedSize = bounds.size();
        }
    }

    QSGNode* container = root->clipNode ? static_cast<QSGNode*>(root->clipNode) : static_cast<QSGNode*>(root);

    if (!isVisible() || !m_pageShown || m_frame.isNull()) {
        if (root->texNode) {
            container->removeChildNode(root->texNode);
            delete root->texNode;
            root->texNode = nullptr;
        }
        return root;
    }

    if (!root->texNode) {
        root->texNode = new QSGSimpleTextureNode();
        root->texNode->setOwnsTexture(true);
        root->texNode->setFiltering(QSGTexture::Linear);
        container->appendChildNode(root->texNode);
        m_frameDirty = true;
    }

    if (m_frameDirty || m_uploadedSerial != m_frameSerial || !root->texNode->texture()) {
        auto opts = m_frame.hasAlphaChannel() ? QQuickWindow::TextureHasAlphaChannel : QQuickWindow::TextureIsOpaque;
        root->texNode->setTexture(window()->createTextureFromImage(m_frame, opts));
        m_uploadedSerial = m_frameSerial;
        m_frameDirty = false;
    }

    QSizeF srcSize(m_frame.size());
    if (srcSize.width() > 0.0 && srcSize.height() > 0.0) {
        QRectF dst = bounds;
        if (m_fit == "cover") {
            double scale = std::max(bounds.width() / srcSize.width(), bounds.height() / srcSize.height());
            double drawW = srcSize.width() * scale;
            double drawH = srcSize.height() * scale;
            dst = QRectF((bounds.width() - drawW) * 0.5, (bounds.height() - drawH) * 0.5, drawW, drawH);
        } else if (m_fit != "fill") {
            double scale = std::min(bounds.width() / srcSize.width(), bounds.height() / srcSize.height());
            double drawW = srcSize.width() * scale;
            double drawH = srcSize.height() * scale;
            dst = QRectF((bounds.width() - drawW) * 0.5, (bounds.height() - drawH) * 0.5, drawW, drawH);
        }
        root->texNode->setRect(dst);
    }

    return root;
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
        bool dark = IsDark(c);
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
        bool pageShown = c.Shown();
        weak->SetPageShown(pageShown);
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
        bool dark = IsDark(c);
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

    QPointer<BernVideoItem> weakVideo(video);
    Reactive::Run([weakVideo, c, props] {
        if (!weakVideo) return;
        weakVideo->SetPageShown(c.Shown());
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

    if (props.player && *props.player) {
        video->AttachPlayer(props.player, c.win ? c.win->id : std::string());
    }
    Reactive::OnCleanup([weakVideo] {
        if (weakVideo) weakVideo->Detach();
    });

    if (props.id && *props.id) {
        Actions act;
        act.focus = FocusOf(video);
        Controls::Register(c, props.id, "video",
            [c, lbl = props.label] { return lbl ? lbl(c) : QStringLiteral("Video"); },
            [] { return true; }, std::move(act));
    }
}

#ifdef BERN_WITH_WEBENGINE
namespace {

std::vector<QNetworkCookie> ParseWebPageCookies(QString const& cookiesFile, QString const& cookieDomain) {
    std::vector<QNetworkCookie> out;
    if (cookiesFile.isEmpty() || cookieDomain.isEmpty()) return out;
    QFile file(cookiesFile);
    if (!file.open(QIODevice::ReadOnly)) return out;
    QString text = QString::fromUtf8(file.readAll());
    for (QString const& rawPart : text.split(QLatin1Char(';'))) {
        QString part = rawPart.trimmed();
        qsizetype eq = part.indexOf(QLatin1Char('='));
        if (eq <= 0) continue;
        QString name = part.left(eq).trimmed();
        if (name.isEmpty()) continue;
        QString lower = name.toLower();
        if (lower == QLatin1String("path") || lower == QLatin1String("domain") ||
            lower == QLatin1String("expires") || lower == QLatin1String("max-age") ||
            lower == QLatin1String("secure") || lower == QLatin1String("httponly") ||
            lower == QLatin1String("samesite")) {
            continue;
        }
        QString value = part.mid(eq + 1).trimmed();
        QNetworkCookie cookie(name.toUtf8(), value.toUtf8());
        cookie.setDomain(cookieDomain);
        cookie.setPath(QStringLiteral("/"));
        cookie.setSecure(true);
        out.push_back(std::move(cookie));
    }
    return out;
}

struct WebPageState {
    QPointer<QQuickItem> web;
    QPointer<QQuickWebEngineProfile> profile;
    QString lastUrl;
    QString lastCookiesFile;
    QString lastCookieDomain;
    QString lastUserAgent;
    QString lastCloseOn;
    QString lastInitScript;
    bool loadedOnce = false;
    uint64_t loadGen = 0;
    QMetaObject::Connection cookieConn;
};

}  // namespace
#endif

void WebPage(Parent const& p, Ctx const& c, WebPageProps props) {
#ifdef BERN_WITH_WEBENGINE
    QQuickItem* web = CreateQmlItem("qrc:/Bern/BernWebPage.qml", nullptr);
    if (web) {
        web->setProperty("bernFillW", true);
        web->setProperty("bernFillH", true);
        web->setProperty("bernWebPage", true);

        auto* profile = new QQuickWebEngineProfile(web);
        profile->setOffTheRecord(true);
        web->setProperty("profile", QVariant::fromValue(profile));

        auto st = std::make_shared<WebPageState>();
        st->web = web;
        st->profile = profile;

        if (props.action && web->metaObject()->indexOfSignal("closeRequested()") >= 0) {
            ConnectQml(web, SIGNAL(closeRequested()), web, [c, action = props.action] {
                action(c);
            });
        }

        Reactive::Run([st, c, props] {
            if (!st->web) return;
            if (props.label) {
                SetQmlProp(st->web, "Accessible.name", props.label(c));
            }
            bool shown = c.Shown();
            st->web->setVisible(shown);
            if (!shown) return;

            QString targetUrl = props.url ? props.url(c) : QString();
            QString cookiesFile = props.cookiesFile ? props.cookiesFile(c) : QString();
            QString cookieDomain = props.cookieDomain ? props.cookieDomain(c) : QString();
            QString userAgent = props.userAgent ? props.userAgent(c) : QString();
            QString closeOn = props.closeOn ? props.closeOn(c) : QString();
            QString initScript = props.initScript ? props.initScript(c) : QString();

            if (st->loadedOnce &&
                targetUrl == st->lastUrl &&
                cookiesFile == st->lastCookiesFile &&
                cookieDomain == st->lastCookieDomain &&
                userAgent == st->lastUserAgent &&
                closeOn == st->lastCloseOn &&
                initScript == st->lastInitScript) {
                return;
            }

            if (st->profile && (!st->loadedOnce || userAgent != st->lastUserAgent)) {
                st->profile->setHttpUserAgent(userAgent);
            }
            if (!st->loadedOnce || closeOn != st->lastCloseOn) {
                QMetaObject::invokeMethod(st->web, "applyCloseSelector",
                    Q_ARG(QVariant, QVariant(closeOn)));
            }
            if (!st->loadedOnce || initScript != st->lastInitScript) {
                QMetaObject::invokeMethod(st->web, "applyInitScript",
                    Q_ARG(QVariant, QVariant(initScript)));
            }

            st->lastUrl = targetUrl;
            st->lastCookiesFile = cookiesFile;
            st->lastCookieDomain = cookieDomain;
            st->lastUserAgent = userAgent;
            st->lastCloseOn = closeOn;
            st->lastInitScript = initScript;
            st->loadedOnce = true;

            uint64_t gen = ++st->loadGen;
            if (st->cookieConn) {
                QObject::disconnect(st->cookieConn);
                st->cookieConn = {};
            }
            if (targetUrl.isEmpty()) return;

            auto loadNow = [st, gen, targetUrl]() {
                if (!st->web || st->loadGen != gen) return;
                if (st->cookieConn) {
                    QObject::disconnect(st->cookieConn);
                    st->cookieConn = {};
                }
                QMetaObject::invokeMethod(st->web, "loadUrl",
                    Q_ARG(QVariant, QVariant(targetUrl)));
            };

            auto cookies = ParseWebPageCookies(cookiesFile, cookieDomain);
            QWebEngineCookieStore* store = st->profile ? st->profile->cookieStore() : nullptr;
            if (store) {
                store->deleteAllCookies();
                if (!cookies.empty()) {
                    auto remaining = std::make_shared<size_t>(cookies.size());
                    auto fired = std::make_shared<bool>(false);
                    st->cookieConn = QObject::connect(store, &QWebEngineCookieStore::cookieAdded, st->web,
                        [st, gen, remaining, fired, loadNow](QNetworkCookie const&) {
                            if (!st->web || st->loadGen != gen || *fired) return;
                            if (*remaining > 0) --(*remaining);
                            if (*remaining == 0) {
                                *fired = true;
                                loadNow();
                            }
                        });
                    for (auto const& ck : cookies) {
                        store->setCookie(ck);
                    }
                    // Safety fallback so loadUrl still proceeds if Chromium deduplicates or skips a cookie.
                    QTimer::singleShot(300, st->web, [st, gen, fired, loadNow] {
                        if (!st->web || st->loadGen != gen || *fired) return;
                        *fired = true;
                        loadNow();
                    });
                    return;
                }
            }
            loadNow();
        });

        Reactive::OnCleanup([st] {
            ++st->loadGen;
            if (st->cookieConn) {
                QObject::disconnect(st->cookieConn);
                st->cookieConn = {};
            }
            if (st->web) {
                QMetaObject::invokeMethod(st->web, "stopLoading");
            }
            if (st->profile) {
                if (auto* store = st->profile->cookieStore()) {
                    store->deleteAllCookies();
                }
            }
        });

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
