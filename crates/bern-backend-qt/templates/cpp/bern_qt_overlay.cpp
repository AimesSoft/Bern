// Bern runtime for Linux / Qt 6: native desktop overlay host (`bern::overlay`).
// Renders a frameless, transparent, always-on-top floating text overlay with
// optional hover plate, vector control buttons, ruby annotations, text effects
// (none / shadow / outline), and 60fps karaoke progress (`lit` / `route`).
// Generated build input; do not edit.

#include "bern_qt.h"

#include <QEnterEvent>
#include <QFontMetricsF>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMetaObject>
#include <QMouseEvent>
#include <QMoveEvent>
#include <QPainter>
#include <QPainterPath>
#include <QPaintEvent>
#include <QPointer>
#include <QRegion>
#include <QResizeEvent>
#include <QScreen>
#include <QShowEvent>
#include <QTimer>
#include <QWidget>
#include <QWindow>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <memory>
#include <optional>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>

namespace bern::qt {

namespace {

constexpr double kMargin = 12.0;
constexpr double kPlateRadius = 12.0;
constexpr double kButtonSize = 28.0;
constexpr double kButtonGap = 8.0;
constexpr double kBarGap = 8.0;
constexpr double kLineGap = 2.0;
constexpr double kStrokePad = 4.0;
constexpr double kFadedAlpha = 0.4;
constexpr double kDefaultBottomInset = 48.0;

enum class OverlayPlace : uint8_t { Free, Taskbar };
enum class OverlayEffect : uint8_t { None, Shadow, Outline };

struct OverlayStyle {
    OverlayEffect effect = OverlayEffect::Shadow;
    double opacity = 1.0;
    QString fontFamily;
};

struct OverlayButton {
    std::string id;
    std::string symbol;
    bool whileLocked = false;
};

struct OverlayRubySpan {
    int start = 0;  // Unicode scalar index (inclusive)
    int end = 0;    // Unicode scalar index (exclusive)
    QString reading;
};

struct OverlayRoute {
    std::vector<std::pair<double, double>> points;
    double clock = 0.0;
    double since = 0.0;

    bool Moving() const {
        return since > 0.0 && !points.empty();
    }

    double CurrentSecond() const {
        if (since <= 0.0) return clock;
        using namespace std::chrono;
        double now = duration<double>(system_clock::now().time_since_epoch()).count();
        return clock + (now - since);
    }

    double PlaceAt(double second) const {
        if (points.empty()) return 0.0;
        if (second <= points.front().first) return points.front().second;
        for (size_t i = 0; i + 1 < points.size(); ++i) {
            auto [from, start] = points[i];
            auto [to, end] = points[i + 1];
            if (second < to) {
                if (to > from) {
                    return start + (end - start) * (second - from) / (to - from);
                }
                return end;
            }
        }
        return points.back().second;
    }

    double PlaceNow() const {
        return PlaceAt(CurrentSecond());
    }
};

struct OverlayLine {
    QString text;
    QString rawRuby;
    std::vector<OverlayRubySpan> rubySpans;
    std::vector<int> scalarOffsets;
    double size = 20.0;
    bool bold = false;
    QColor color = Qt::white;
    std::optional<double> lit;
    std::optional<OverlayRoute> route;

    std::optional<double> LitNow() const {
        if (route) return route->PlaceNow();
        if (lit && *lit >= 0.0) return *lit;
        return std::nullopt;
    }
};

struct OverlayPayload {
    std::string kind = "show";
    OverlayPlace place = OverlayPlace::Free;
    bool locked = false;
    OverlayStyle style;
    std::vector<OverlayButton> buttons;
    std::vector<OverlayLine> lines;
};

bool IsWaylandSession() {
    return QGuiApplication::platformName().contains(QStringLiteral("wayland"), Qt::CaseInsensitive);
}

std::vector<int> BuildScalarOffsets(QString const& text) {
    std::vector<int> offsets;
    offsets.reserve(static_cast<size_t>(text.size()) + 1);
    qsizetype i = 0;
    qsizetype n = text.size();
    while (i < n) {
        offsets.push_back(static_cast<int>(i));
        if (text[i].isHighSurrogate() && i + 1 < n && text[i + 1].isLowSurrogate()) {
            i += 2;
        } else {
            i += 1;
        }
    }
    offsets.push_back(static_cast<int>(n));
    return offsets;
}

std::vector<OverlayRubySpan> ParseRubySpans(QString const& rawRuby, int scalarCount) {
    std::vector<OverlayRubySpan> spans;
    if (rawRuby.isEmpty() || scalarCount <= 0) return spans;
    QJsonParseError err{};
    QJsonDocument doc = QJsonDocument::fromJson(rawRuby.toUtf8(), &err);
    if (err.error != QJsonParseError::NoError || !doc.isArray()) return spans;
    QJsonArray arr = doc.array();
    for (QJsonValue const& v : arr) {
        if (!v.isArray()) continue;
        QJsonArray row = v.toArray();
        if (row.size() != 3) continue;
        if (!row[0].isDouble() || !row[1].isDouble() || !row[2].isString()) continue;
        double sRaw = row[0].toDouble(-1.0);
        double eRaw = row[1].toDouble(-1.0);
        if (sRaw < 0.0 || eRaw < 0.0) continue;
        int start = static_cast<int>(std::llround(sRaw));
        int end = static_cast<int>(std::llround(eRaw));
        QString reading = row[2].toString();
        if (start >= 0 && start < end && end <= scalarCount && !reading.isEmpty()) {
            spans.push_back(OverlayRubySpan{start, end, std::move(reading)});
        }
    }
    std::sort(spans.begin(), spans.end(), [](OverlayRubySpan const& a, OverlayRubySpan const& b) {
        if (a.start != b.start) return a.start < b.start;
        return a.end < b.end;
    });
    std::vector<OverlayRubySpan> clean;
    int lastEnd = 0;
    for (auto& span : spans) {
        if (span.start < lastEnd) continue;
        lastEnd = span.end;
        clean.push_back(std::move(span));
    }
    return clean;
}

std::optional<OverlayPayload> ParseOverlayJson(QByteArray const& bytes) {
    QJsonParseError err{};
    QJsonDocument doc = QJsonDocument::fromJson(bytes, &err);
    if (err.error != QJsonParseError::NoError || !doc.isObject()) return std::nullopt;
    QJsonObject root = doc.object();

    OverlayPayload out;
    out.kind = Utf8(root.value(QStringLiteral("kind")).toString(QStringLiteral("show")));
    QString placeStr = root.value(QStringLiteral("place")).toString(QStringLiteral("free"));
    out.place = (placeStr == QLatin1String("taskbar")) ? OverlayPlace::Taskbar : OverlayPlace::Free;
    out.locked = root.value(QStringLiteral("locked")).toBool(false);

    if (root.value(QStringLiteral("style")).isObject()) {
        QJsonObject st = root.value(QStringLiteral("style")).toObject();
        QString eff = st.value(QStringLiteral("effect")).toString(QStringLiteral("shadow"));
        if (eff == QLatin1String("none")) out.style.effect = OverlayEffect::None;
        else if (eff == QLatin1String("outline")) out.style.effect = OverlayEffect::Outline;
        else out.style.effect = OverlayEffect::Shadow;
        double op = st.value(QStringLiteral("opacity")).toDouble(1.0);
        out.style.opacity = std::isfinite(op) ? std::clamp(op, 0.0, 1.0) : 1.0;
        out.style.fontFamily = st.value(QStringLiteral("font_family")).toString().trimmed();
    }

    if (root.value(QStringLiteral("buttons")).isArray()) {
        for (QJsonValue const& v : root.value(QStringLiteral("buttons")).toArray()) {
            if (!v.isObject()) continue;
            QJsonObject b = v.toObject();
            OverlayButton btn;
            btn.id = Utf8(b.value(QStringLiteral("id")).toString());
            btn.symbol = Utf8(b.value(QStringLiteral("symbol")).toString());
            btn.whileLocked = b.value(QStringLiteral("while_locked")).toBool(false);
            if (!btn.id.empty()) out.buttons.push_back(std::move(btn));
        }
    }

    if (root.value(QStringLiteral("lines")).isArray()) {
        for (QJsonValue const& v : root.value(QStringLiteral("lines")).toArray()) {
            if (!v.isObject()) continue;
            QJsonObject l = v.toObject();
            QString text = l.value(QStringLiteral("text")).toString();
            if (text.isEmpty()) continue;

            OverlayLine line;
            line.text = std::move(text);
            line.scalarOffsets = BuildScalarOffsets(line.text);
            int scalarCount = static_cast<int>(line.scalarOffsets.size()) - 1;
            line.rawRuby = l.value(QStringLiteral("ruby")).toString();
            line.rubySpans = ParseRubySpans(line.rawRuby, scalarCount);
            double sz = l.value(QStringLiteral("size")).toDouble(20.0);
            line.size = (std::isfinite(sz) && sz > 1.0) ? sz : 20.0;
            line.bold = l.value(QStringLiteral("bold")).toBool(false);

            if (l.value(QStringLiteral("color")).isArray()) {
                QJsonArray col = l.value(QStringLiteral("color")).toArray();
                if (col.size() == 4) {
                    line.color = QColor(
                        std::clamp(col[0].toInt(255), 0, 255),
                        std::clamp(col[1].toInt(255), 0, 255),
                        std::clamp(col[2].toInt(255), 0, 255),
                        std::clamp(col[3].toInt(255), 0, 255));
                }
            }

            QJsonValue litVal = l.value(QStringLiteral("lit"));
            if (litVal.isDouble()) {
                double lv = litVal.toDouble();
                if (std::isfinite(lv)) line.lit = lv;
            }

            QJsonValue routeVal = l.value(QStringLiteral("route"));
            if (routeVal.isObject()) {
                QJsonObject rObj = routeVal.toObject();
                OverlayRoute route;
                route.clock = rObj.value(QStringLiteral("clock")).toDouble(0.0);
                route.since = rObj.value(QStringLiteral("since")).toDouble(0.0);
                if (rObj.value(QStringLiteral("points")).isArray()) {
                    for (QJsonValue const& pv : rObj.value(QStringLiteral("points")).toArray()) {
                        if (!pv.isArray()) continue;
                        QJsonArray pair = pv.toArray();
                        if (pair.size() != 2) continue;
                        double s = pair[0].toDouble(0.0);
                        double p = pair[1].toDouble(0.0);
                        if (std::isfinite(s) && std::isfinite(p)) {
                            route.points.emplace_back(s, p);
                        }
                    }
                }
                line.route = std::move(route);
            }
            out.lines.push_back(std::move(line));
        }
    }

    return out;
}

void DrawOverlaySymbol(QPainter& p, std::string_view symbol, QRectF const& rect, QColor const& fg) {
    p.save();
    p.setRenderHint(QPainter::Antialiasing, true);
    QPointF c = rect.center();
    double s = std::min(rect.width(), rect.height()) * 0.44;

    if (symbol == "play.fill") {
        QPainterPath tri;
        tri.moveTo(c.x() - s * 0.65, c.y() - s * 0.85);
        tri.lineTo(c.x() + s * 0.90, c.y());
        tri.lineTo(c.x() - s * 0.65, c.y() + s * 0.85);
        tri.closeSubpath();
        p.fillPath(tri, fg);
    } else if (symbol == "pause.fill") {
        double bw = s * 0.48;
        double bh = s * 1.55;
        double gap = s * 0.34;
        p.setPen(Qt::NoPen);
        p.setBrush(fg);
        p.drawRoundedRect(QRectF(c.x() - gap * 0.5 - bw, c.y() - bh * 0.5, bw, bh), 1.4, 1.4);
        p.drawRoundedRect(QRectF(c.x() + gap * 0.5, c.y() - bh * 0.5, bw, bh), 1.4, 1.4);
    } else if (symbol == "backward.fill") {
        QPainterPath path;
        double h = s * 0.72;
        double w = s * 0.82;
        path.moveTo(c.x() - s * 0.05, c.y() - h);
        path.lineTo(c.x() - s * 0.05 - w, c.y());
        path.lineTo(c.x() - s * 0.05, c.y() + h);
        path.closeSubpath();
        path.moveTo(c.x() + s * 0.85, c.y() - h);
        path.lineTo(c.x() + s * 0.85 - w, c.y());
        path.lineTo(c.x() + s * 0.85, c.y() + h);
        path.closeSubpath();
        p.fillPath(path, fg);
    } else if (symbol == "forward.fill") {
        QPainterPath path;
        double h = s * 0.72;
        double w = s * 0.82;
        path.moveTo(c.x() - s * 0.85, c.y() - h);
        path.lineTo(c.x() - s * 0.85 + w, c.y());
        path.lineTo(c.x() - s * 0.85, c.y() + h);
        path.closeSubpath();
        path.moveTo(c.x() + s * 0.05, c.y() - h);
        path.lineTo(c.x() + s * 0.05 + w, c.y());
        path.lineTo(c.x() + s * 0.05, c.y() + h);
        path.closeSubpath();
        p.fillPath(path, fg);
    } else if (symbol == "lock.fill" || symbol == "lock.open.fill") {
        double bodyW = s * 1.45;
        double bodyH = s * 1.05;
        QRectF body(c.x() - bodyW * 0.5, c.y() - bodyH * 0.15, bodyW, bodyH);
        p.setPen(Qt::NoPen);
        p.setBrush(fg);
        p.drawRoundedRect(body, 2.0, 2.0);

        double shackleR = bodyW * 0.30;
        double shackleCx = (symbol == "lock.open.fill") ? (c.x() + bodyW * 0.28) : c.x();
        double shackleBottom = body.top() + 0.8;
        double shackleTop = shackleBottom - shackleR * 1.65;
        QPainterPath shackle;
        shackle.moveTo(shackleCx - shackleR, shackleBottom);
        shackle.lineTo(shackleCx - shackleR, shackleTop + shackleR);
        shackle.arcTo(QRectF(shackleCx - shackleR, shackleTop, shackleR * 2.0, shackleR * 2.0), 180.0, -180.0);
        if (symbol == "lock.fill") {
            shackle.lineTo(shackleCx + shackleR, shackleBottom);
        } else {
            shackle.lineTo(shackleCx + shackleR, shackleTop + shackleR * 1.35);
        }
        QPen pen(fg, std::max(1.5, s * 0.28), Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
        p.setPen(pen);
        p.setBrush(Qt::NoBrush);
        p.drawPath(shackle);
    } else if (symbol == "xmark") {
        double r = s * 0.68;
        QPen pen(fg, std::max(1.8, s * 0.30), Qt::SolidLine, Qt::RoundCap);
        p.setPen(pen);
        p.drawLine(QPointF(c.x() - r, c.y() - r), QPointF(c.x() + r, c.y() + r));
        p.drawLine(QPointF(c.x() + r, c.y() - r), QPointF(c.x() - r, c.y() + r));
    } else if (symbol == "gearshape" || symbol == "gearshape.fill") {
        constexpr int kTeeth = 8;
        constexpr double kPi = 3.14159265358979323846;
        double outerR = s * 0.92;
        double innerR = s * 0.66;
        double holeR = s * 0.30;
        QPainterPath gear;
        gear.setFillRule(Qt::OddEvenFill);
        for (int i = 0; i < kTeeth * 2; ++i) {
            double ang = (kPi * i) / static_cast<double>(kTeeth);
            double r = (i % 2 == 0) ? outerR : innerR;
            QPointF pt(c.x() + std::cos(ang) * r, c.y() + std::sin(ang) * r);
            if (i == 0) gear.moveTo(pt);
            else gear.lineTo(pt);
        }
        gear.closeSubpath();
        gear.addEllipse(c, holeR, holeR);
        p.fillPath(gear, fg);
    } else {
        char const* themeName = bern::IconThemeName(symbol);
        if (themeName && *themeName) {
            QIcon icon = QIcon::fromTheme(QString::fromLatin1(themeName));
            if (!icon.isNull()) {
                QRect target(
                    static_cast<int>(std::lround(c.x() - s * 0.85)),
                    static_cast<int>(std::lround(c.y() - s * 0.85)),
                    static_cast<int>(std::lround(s * 1.7)),
                    static_cast<int>(std::lround(s * 1.7)));
                icon.paint(&p, target);
                p.restore();
                return;
            }
        }
        p.setPen(Qt::NoPen);
        p.setBrush(fg);
        p.drawEllipse(c, s * 0.45, s * 0.45);
    }
    p.restore();
}

void DrawButtonPill(QPainter& p, QRectF const& rect, std::string_view symbol, bool hovered, bool pressed) {
    p.save();
    p.setRenderHint(QPainter::Antialiasing, true);
    QColor bg = pressed ? QColor(0, 0, 0, 175)
                        : (hovered ? QColor(0, 0, 0, 140) : QColor(0, 0, 0, 76));
    p.setPen(Qt::NoPen);
    p.setBrush(bg);
    p.drawEllipse(rect);
    DrawOverlaySymbol(p, symbol, rect, hovered ? QColor(255, 255, 255, 255) : QColor(255, 255, 255, 235));
    p.restore();
}

// Companion window used on X11 when an overlay is locked with `while_locked`
// buttons: keeps the main overlay 100% visible & click-through via
// `Qt::WindowTransparentForInput`, while only the `while_locked` button circles
// accept hover and click events via `setMask(QRegion)`.
class LockedControlsWindow final : public QWidget {
public:
    struct Slot {
        std::string id;
        std::string symbol;
        QRectF localRect;
    };

    explicit LockedControlsWindow(std::string overlayId)
        : QWidget(nullptr,
              Qt::FramelessWindowHint | Qt::WindowDoesNotAcceptFocus | Qt::Tool | Qt::WindowStaysOnTopHint),
          m_overlayId(std::move(overlayId)) {
        setAttribute(Qt::WA_TranslucentBackground, true);
        setAttribute(Qt::WA_ShowWithoutActivating, true);
        setAttribute(Qt::WA_QuitOnClose, false);
        setMouseTracking(true);
    }

    void UpdateSlots(QPoint const& globalTopLeft, QSize const& size, std::vector<Slot> slotItems) {
        m_slots = std::move(slotItems);
        if (m_hoveredIdx >= static_cast<int>(m_slots.size())) m_hoveredIdx = -1;
        if (m_pressedIdx >= static_cast<int>(m_slots.size())) m_pressedIdx = -1;

        setFixedSize(size);
        move(globalTopLeft);

        QRegion region;
        for (auto const& slot : m_slots) {
            region += QRegion(slot.localRect.toAlignedRect(), QRegion::Ellipse);
        }
        setMask(region);
        update();
    }

protected:
    void paintEvent(QPaintEvent*) override {
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing, true);
        p.setCompositionMode(QPainter::CompositionMode_Source);
        p.fillRect(rect(), Qt::transparent);
        p.setCompositionMode(QPainter::CompositionMode_SourceOver);
        if (!m_hovered && m_pressedIdx < 0) return;

        for (size_t i = 0; i < m_slots.size(); ++i) {
            bool isHov = static_cast<int>(i) == m_hoveredIdx;
            bool isPrs = static_cast<int>(i) == m_pressedIdx;
            DrawButtonPill(p, m_slots[i].localRect, m_slots[i].symbol, isHov, isPrs);
        }
    }

    void enterEvent(QEnterEvent* event) override {
        m_hovered = true;
        m_hoveredIdx = HitTest(event->position());
        update();
    }

    void leaveEvent(QEvent*) override {
        m_hovered = false;
        m_hoveredIdx = -1;
        m_pressedIdx = -1;
        update();
    }

    void mouseMoveEvent(QMouseEvent* event) override {
        int next = HitTest(event->position());
        if (next != m_hoveredIdx) {
            m_hoveredIdx = next;
            update();
        }
    }

    void mousePressEvent(QMouseEvent* event) override {
        if (event->button() != Qt::LeftButton) return;
        int hit = HitTest(event->position());
        if (hit >= 0) {
            m_pressedIdx = hit;
            update();
        }
    }

    void mouseReleaseEvent(QMouseEvent* event) override {
        if (event->button() != Qt::LeftButton) return;
        int pressed = m_pressedIdx;
        m_pressedIdx = -1;
        int hit = HitTest(event->position());
        update();
        if (pressed >= 0 && pressed == hit && pressed < static_cast<int>(m_slots.size())) {
            auto const& btnId = m_slots[static_cast<size_t>(pressed)].id;
            bern_overlay_press(
                reinterpret_cast<uint8_t const*>(m_overlayId.data()), m_overlayId.size(),
                reinterpret_cast<uint8_t const*>(btnId.data()), btnId.size());
        }
    }

private:
    int HitTest(QPointF const& pt) const {
        for (size_t i = 0; i < m_slots.size(); ++i) {
            if (m_slots[i].localRect.contains(pt)) return static_cast<int>(i);
        }
        return -1;
    }

    std::string m_overlayId;
    std::vector<Slot> m_slots;
    bool m_hovered = false;
    int m_hoveredIdx = -1;
    int m_pressedIdx = -1;
};

class OverlayWindow final : public QWidget {
public:
    explicit OverlayWindow(std::string id)
        : QWidget(nullptr, BuildFlags()),
          m_id(std::move(id)),
          m_isWayland(IsWaylandSession()) {
        setAttribute(Qt::WA_TranslucentBackground, true);
        setAttribute(Qt::WA_ShowWithoutActivating, true);
        setAttribute(Qt::WA_QuitOnClose, false);
        setMouseTracking(true);

        m_animTimer = new QTimer(this);
        m_animTimer->setInterval(16);
        QObject::connect(m_animTimer, &QTimer::timeout, this, [this] {
            if (!isVisible() || !HasMovingRoute()) {
                m_animTimer->stop();
                return;
            }
            update();
        });
    }

    ~OverlayWindow() override {
        if (m_animTimer) m_animTimer->stop();
        if (m_lockedControls) {
            m_lockedControls->hide();
            delete m_lockedControls;
            m_lockedControls = nullptr;
        }
    }

    void ApplyPayload(OverlayPayload payload) {
        if (payload.kind == "lit") {
            ApplyLitOnly(std::move(payload));
            return;
        }
        if (payload.kind == "color") {
            ApplyColorOnly(std::move(payload));
            return;
        }

        m_place = payload.place;
        m_locked = payload.locked;
        m_style = std::move(payload.style);
        m_buttons = std::move(payload.buttons);
        m_lines = std::move(payload.lines);

        if (m_lines.empty()) {
            HideOverlay();
            return;
        }

        if (isVisible() && !m_isWayland) {
            UpdateAnchorFromGeometry();
        } else if (!m_hasAnchor) {
            LoadSavedOrDefaultAnchor();
        }

        RecomputeLayout();
        ApplyGeometry();
        ApplyInteractivity();

        if (!isVisible()) {
            show();
        }
        SyncInputMask();
        SyncLockedControls();
        SyncAnimationTimer();
        SyncOverlayRect();
        update();
    }

    void HideOverlay() {
        if (m_animTimer) m_animTimer->stop();
        if (isVisible() && !m_isWayland) {
            UpdateAnchorFromGeometry();
            SavePlace();
        }
        m_hovered = false;
        m_hoveredButton = -1;
        m_pressedButton = -1;
        m_dragging = false;
        if (m_lockedControls) m_lockedControls->hide();
        hide();
        ClearOverlayRect();
    }

protected:
    void paintEvent(QPaintEvent*) override {
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing, true);
        p.setRenderHint(QPainter::TextAntialiasing, true);
        p.setCompositionMode(QPainter::CompositionMode_Source);
        p.fillRect(rect(), Qt::transparent);
        p.setCompositionMode(QPainter::CompositionMode_SourceOver);

        // Unlocked + hovered: translucent rounded plate behind content.
        if (!m_locked && m_hovered) {
            p.setPen(Qt::NoPen);
            p.setBrush(QColor(0, 0, 0, 76));
            p.drawRoundedRect(QRectF(rect()), kPlateRadius, kPlateRadius);
        }

        // Control buttons: shown while hovered (on X11 when locked, rendered by
        // LockedControlsWindow so the main window stays fully click-through).
        bool drawButtonsHere = m_hovered && (!m_locked || m_isWayland);
        if (drawButtonsHere && m_place == OverlayPlace::Free) {
            for (size_t i = 0; i < m_buttons.size() && i < m_buttonRects.size(); ++i) {
                if (m_locked && !m_buttons[i].whileLocked) continue;
                bool isHov = static_cast<int>(i) == m_hoveredButton;
                bool isPrs = static_cast<int>(i) == m_pressedButton;
                DrawButtonPill(p, m_buttonRects[i], m_buttons[i].symbol, isHov, isPrs);
            }
        }

        // Text lines (+ optional ruby + karaoke lit/route clipping).
        for (size_t i = 0; i < m_lines.size() && i < m_lineLayouts.size(); ++i) {
            DrawLine(p, m_lines[i], m_lineLayouts[i]);
        }
    }

    void enterEvent(QEnterEvent* event) override {
        m_hovered = true;
        m_hoveredButton = HitTestButton(event->position());
        update();
    }

    void leaveEvent(QEvent*) override {
        m_hovered = false;
        m_hoveredButton = -1;
        if (!m_dragging) m_pressedButton = -1;
        update();
    }

    void mousePressEvent(QMouseEvent* event) override {
        if (event->button() != Qt::LeftButton) return;
        int hit = HitTestButton(event->position());
        if (hit >= 0) {
            m_pressedButton = hit;
            update();
            return;
        }
        if (m_locked || m_place != OverlayPlace::Free) return;
        if (m_isWayland) {
            if (auto* wh = windowHandle()) {
                wh->startSystemMove();
            }
        } else {
            m_dragging = true;
            m_dragOffset = event->globalPosition() - QPointF(pos());
        }
    }

    void mouseMoveEvent(QMouseEvent* event) override {
        if (m_dragging && !m_isWayland) {
            QPoint nextPos = (event->globalPosition() - m_dragOffset).toPoint();
            move(nextPos);
            UpdateAnchorFromGeometry();
            SyncOverlayRect();
            return;
        }
        int next = HitTestButton(event->position());
        if (next != m_hoveredButton) {
            m_hoveredButton = next;
            update();
        }
    }

    void mouseReleaseEvent(QMouseEvent* event) override {
        if (event->button() != Qt::LeftButton) return;
        if (m_dragging) {
            m_dragging = false;
            UpdateAnchorFromGeometry();
            SavePlace();
            SyncOverlayRect();
            return;
        }
        int pressed = m_pressedButton;
        m_pressedButton = -1;
        int hit = HitTestButton(event->position());
        update();
        if (pressed >= 0 && pressed == hit && pressed < static_cast<int>(m_buttons.size())) {
            auto const& btnId = m_buttons[static_cast<size_t>(pressed)].id;
            bern_overlay_press(
                reinterpret_cast<uint8_t const*>(m_id.data()), m_id.size(),
                reinterpret_cast<uint8_t const*>(btnId.data()), btnId.size());
        }
    }

    void showEvent(QShowEvent* event) override {
        QWidget::showEvent(event);
        SyncInputMask();
        SyncLockedControls();
        SyncOverlayRect();
    }

    void moveEvent(QMoveEvent* event) override {
        QWidget::moveEvent(event);
        if (isVisible()) {
            SyncLockedControls();
            SyncOverlayRect();
        }
    }

    void resizeEvent(QResizeEvent* event) override {
        QWidget::resizeEvent(event);
        if (isVisible()) {
            SyncInputMask();
            SyncLockedControls();
            SyncOverlayRect();
        }
    }

private:
    struct LineLayout {
        QFont font;
        double top = 0.0;
        double rubyBand = 0.0;
        double textAscent = 0.0;
        double textHeight = 0.0;
        double textWidth = 0.0;
        double blockHeight = 0.0;
        double left = 0.0;
    };

    static Qt::WindowFlags BuildFlags() {
        Qt::WindowFlags flags = Qt::FramelessWindowHint
                              | Qt::WindowDoesNotAcceptFocus
                              | Qt::WindowStaysOnTopHint;
        if (!IsWaylandSession()) {
            flags |= Qt::Tool;
        }
        return flags;
    }

    QFont MakeLineFont(OverlayLine const& line, double sizeOverride = -1.0) const {
        QFont font;
        if (!m_style.fontFamily.isEmpty()) {
            QString resolved = bern::ResolveFontSource(m_style.fontFamily);
            font.setFamily(resolved.isEmpty() ? m_style.fontFamily : resolved);
        }
        double px = (sizeOverride > 0.0) ? sizeOverride : line.size;
        font.setPixelSize(std::max(1, static_cast<int>(std::lround(px))));
        font.setBold(line.bold);
        return font;
    }

    void ApplyLitOnly(OverlayPayload payload) {
        if (m_lines.empty() && !payload.lines.empty()) {
            // Keep existing style while accepting initial lines if lit arrived first.
            m_lines = std::move(payload.lines);
            RecomputeLayout();
            ApplyGeometry();
        } else if (payload.lines.size() == m_lines.size()) {
            for (size_t i = 0; i < m_lines.size(); ++i) {
                m_lines[i].lit = payload.lines[i].lit;
                m_lines[i].route = std::move(payload.lines[i].route);
            }
        } else if (!payload.lines.empty()) {
            m_lines = std::move(payload.lines);
            RecomputeLayout();
            ApplyGeometry();
        }
        SyncAnimationTimer();
        if (isVisible()) update();
    }

    void ApplyColorOnly(OverlayPayload payload) {
        bool styleChanged = (m_style.fontFamily != payload.style.fontFamily ||
                             m_style.effect != payload.style.effect);
        m_style = std::move(payload.style);
        if (payload.lines.size() == m_lines.size()) {
            for (size_t i = 0; i < m_lines.size(); ++i) {
                m_lines[i].color = payload.lines[i].color;
                m_lines[i].lit = payload.lines[i].lit;
                m_lines[i].route = std::move(payload.lines[i].route);
            }
        } else if (!payload.lines.empty()) {
            m_lines = std::move(payload.lines);
            styleChanged = true;
        }
        if (styleChanged && !m_lines.empty()) {
            if (isVisible() && !m_isWayland) UpdateAnchorFromGeometry();
            RecomputeLayout();
            ApplyGeometry();
            SyncInputMask();
            SyncLockedControls();
            SyncOverlayRect();
        }
        SyncAnimationTimer();
        if (isVisible()) update();
    }

    bool HasMovingRoute() const {
        for (auto const& line : m_lines) {
            if (line.route && line.route->Moving()) return true;
        }
        return false;
    }

    bool HasWhileLockedButtons() const {
        if (m_place != OverlayPlace::Free) return false;
        for (auto const& btn : m_buttons) {
            if (btn.whileLocked) return true;
        }
        return false;
    }

    void SyncAnimationTimer() {
        if (!m_animTimer) return;
        if (isVisible() && HasMovingRoute()) {
            if (!m_animTimer->isActive()) m_animTimer->start();
        } else {
            if (m_animTimer->isActive()) m_animTimer->stop();
        }
    }

    void RecomputeLayout() {
        m_lineLayouts.clear();
        m_buttonRects.clear();

        bool hasBar = (m_place == OverlayPlace::Free && !m_buttons.empty());
        double barW = hasBar
                          ? (static_cast<double>(m_buttons.size()) * kButtonSize +
                             static_cast<double>(m_buttons.size() - 1) * kButtonGap)
                          : 0.0;
        double maxLineW = 0.0;
        double y = kMargin;
        if (hasBar) {
            y += kButtonSize + kBarGap;
        }

        for (size_t i = 0; i < m_lines.size(); ++i) {
            auto const& line = m_lines[i];
            LineLayout lay;
            lay.font = MakeLineFont(line);
            QFontMetricsF fm(lay.font);
            lay.top = y;
            lay.rubyBand = line.rubySpans.empty() ? 0.0 : std::ceil(line.size * 0.7);
            lay.textAscent = fm.ascent();
            lay.textHeight = fm.height();
            lay.textWidth = fm.horizontalAdvance(line.text);
            lay.blockHeight = lay.rubyBand + lay.textHeight + kStrokePad * 2.0;
            maxLineW = std::max(maxLineW, lay.textWidth + kStrokePad * 2.0);
            y += lay.blockHeight;
            if (i + 1 < m_lines.size()) y += kLineGap;
            m_lineLayouts.push_back(std::move(lay));
        }

        double totalW = std::ceil(std::max(barW, maxLineW) + kMargin * 2.0);
        double totalH = std::ceil(y + kMargin);
        m_contentSize = QSize(std::max(32, static_cast<int>(totalW)), std::max(32, static_cast<int>(totalH)));

        if (hasBar) {
            double bx = (m_contentSize.width() - barW) * 0.5;
            for (size_t i = 0; i < m_buttons.size(); ++i) {
                m_buttonRects.emplace_back(bx, kMargin, kButtonSize, kButtonSize);
                bx += kButtonSize + kButtonGap;
            }
        }
        for (auto& lay : m_lineLayouts) {
            lay.left = (m_contentSize.width() - lay.textWidth) * 0.5;
        }
    }

    void LoadSavedOrDefaultAnchor() {
        QScreen* screen = QGuiApplication::primaryScreen();
        QRect avail = screen ? screen->availableGeometry() : QRect(0, 0, 1920, 1080);
        QRect full = screen ? screen->geometry() : avail;
        double sx = 0.0, sy = 0.0;
        if (bern_overlay_saved_place(
                reinterpret_cast<uint8_t const*>(m_id.data()), m_id.size(), &sx, &sy) != 0 &&
            std::isfinite(sx) && std::isfinite(sy)) {
            // `saved_place` stores `y` as upward offset from the primary screen bottom.
            double bottomY = static_cast<double>(full.bottom() + 1) - sy;
            m_anchor = QPointF(sx, bottomY);
            m_hasAnchor = true;
            return;
        }
        m_anchor = QPointF(avail.left() + avail.width() * 0.5, avail.bottom() - kDefaultBottomInset);
        m_hasAnchor = true;
    }

    void UpdateAnchorFromGeometry() {
        m_anchor = QPointF(static_cast<double>(x()) + static_cast<double>(width()) * 0.5,
            static_cast<double>(y()) + static_cast<double>(height()));
        m_hasAnchor = true;
    }

    void SavePlace() {
        if (!m_hasAnchor || m_isWayland) return;
        QScreen* screen = QGuiApplication::primaryScreen();
        QRect full = screen ? screen->geometry() : QRect(0, 0, 1920, 1080);
        double fromBottom = static_cast<double>(full.bottom() + 1) - m_anchor.y();
        bern_overlay_save_place(
            reinterpret_cast<uint8_t const*>(m_id.data()), m_id.size(),
            m_anchor.x(), fromBottom);
    }

    void ApplyGeometry() {
        setFixedSize(m_contentSize);
        if (m_isWayland || !m_hasAnchor) return;

        QPoint probe(static_cast<int>(std::lround(m_anchor.x())),
            static_cast<int>(std::lround(m_anchor.y() - m_contentSize.height() * 0.5)));
        QScreen* screen = QGuiApplication::screenAt(probe);
        if (!screen) screen = QGuiApplication::primaryScreen();
        QRect avail = screen ? screen->availableGeometry() : QRect(0, 0, 1920, 1080);

        int rawX = static_cast<int>(std::lround(m_anchor.x() - m_contentSize.width() * 0.5));
        int rawY = static_cast<int>(std::lround(m_anchor.y() - m_contentSize.height()));
        int maxX = std::max(avail.left(), avail.right() - m_contentSize.width() + 1);
        int maxY = std::max(avail.top(), avail.bottom() - m_contentSize.height() + 1);
        int clampedX = std::clamp(rawX, avail.left(), maxX);
        int clampedY = std::clamp(rawY, avail.top(), maxY);
        move(clampedX, clampedY);
    }

    void ApplyInteractivity() {
        bool hasLockedBtns = HasWhileLockedButtons();
        // On Wayland, `windowHandle()->setMask(region)` sets wl_surface input
        // region only (without clipping painting), so we only need
        // WindowTransparentForInput when locked with no while_locked buttons.
        // On X11, QWidget/QXcbWindow::setMask clips visual bounding shape too,
        // so whenever locked we make the main window transparent for input and
        // delegate while_locked button clicks to LockedControlsWindow.
        bool wantPassThrough = m_locked && (!m_isWayland || !hasLockedBtns);
        bool currentPassThrough = (windowFlags() & Qt::WindowTransparentForInput) != 0;
        setAttribute(Qt::WA_TransparentForMouseEvents, wantPassThrough);
        if (currentPassThrough != wantPassThrough) {
            bool wasVisible = isVisible();
            QPoint savedPos = pos();
            setWindowFlag(Qt::WindowTransparentForInput, wantPassThrough);
            if (wasVisible) {
                if (!m_isWayland) move(savedPos);
                show();
            }
        }
        if (!m_locked) {
            clearMask();
        }
    }

    void SyncInputMask() {
        if (!m_isWayland) {
            clearMask();
            return;
        }
        auto* wh = windowHandle();
        if (!wh) return;
        if (m_locked) {
            if (!HasWhileLockedButtons()) {
                // Keep full click-through established by Qt::WindowTransparentForInput.
                return;
            }
            QRegion region;
            for (size_t i = 0; i < m_buttons.size() && i < m_buttonRects.size(); ++i) {
                if (!m_buttons[i].whileLocked) continue;
                region += QRegion(m_buttonRects[i].toAlignedRect(), QRegion::Ellipse);
            }
            wh->setMask(region);
        } else {
            wh->setMask(QRegion());
        }
    }

    void SyncLockedControls() {
        if (m_isWayland || !m_locked || !isVisible() || !HasWhileLockedButtons()) {
            if (m_lockedControls) m_lockedControls->hide();
            return;
        }
        QRectF bounds;
        std::vector<std::pair<size_t, QRectF>> active;
        for (size_t i = 0; i < m_buttons.size() && i < m_buttonRects.size(); ++i) {
            if (!m_buttons[i].whileLocked) continue;
            bounds = bounds.isNull() ? m_buttonRects[i] : bounds.united(m_buttonRects[i]);
            active.emplace_back(i, m_buttonRects[i]);
        }
        if (active.empty()) {
            if (m_lockedControls) m_lockedControls->hide();
            return;
        }
        QRect aligned = bounds.toAlignedRect();
        std::vector<LockedControlsWindow::Slot> slotItems;
        slotItems.reserve(active.size());
        for (auto const& [idx, r] : active) {
            slotItems.push_back(LockedControlsWindow::Slot{
                m_buttons[idx].id,
                m_buttons[idx].symbol,
                r.translated(-aligned.left(), -aligned.top()),
            });
        }
        if (!m_lockedControls) {
            m_lockedControls = new LockedControlsWindow(m_id);
        }
        m_lockedControls->UpdateSlots(pos() + aligned.topLeft(), aligned.size(), std::move(slotItems));
        if (!m_lockedControls->isVisible()) {
            m_lockedControls->show();
        }
        m_lockedControls->raise();
    }

    void SyncOverlayRect() {
        if (isVisible() && !m_locked && m_place == OverlayPlace::Free && width() > 0 && height() > 0) {
            QRect g = geometry();
            bern_overlay_set_rect(
                reinterpret_cast<uint8_t const*>(m_id.data()), m_id.size(),
                1, static_cast<double>(g.x()), static_cast<double>(g.y()),
                static_cast<double>(g.width()), static_cast<double>(g.height()));
        } else {
            ClearOverlayRect();
        }
    }

    void ClearOverlayRect() {
        bern_overlay_set_rect(
            reinterpret_cast<uint8_t const*>(m_id.data()), m_id.size(),
            0, 0.0, 0.0, 0.0, 0.0);
    }

    int HitTestButton(QPointF const& pt) const {
        if (m_place != OverlayPlace::Free) return -1;
        for (size_t i = 0; i < m_buttons.size() && i < m_buttonRects.size(); ++i) {
            if (m_locked && !m_buttons[i].whileLocked) continue;
            if (m_buttonRects[i].contains(pt)) return static_cast<int>(i);
        }
        return -1;
    }

    void DrawStyledText(QPainter& p, QFont const& font, QPointF const& baseline, QString const& text,
        QColor baseColor, double alphaScale, double outlineWidth) const {
        double effAlpha = std::clamp(baseColor.alphaF() * m_style.opacity * alphaScale, 0.0, 1.0);
        if (effAlpha <= 0.001) return;
        QColor fg = baseColor;
        fg.setAlphaF(effAlpha);

        if (m_style.effect == OverlayEffect::Outline) {
            QPainterPath path;
            path.addText(baseline, font, text);
            QColor strokeCol(0, 0, 0, static_cast<int>(std::lround(230.0 * m_style.opacity * alphaScale)));
            QPen pen(strokeCol, outlineWidth, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
            p.save();
            p.setRenderHint(QPainter::Antialiasing, true);
            p.strokePath(path, pen);
            p.fillPath(path, fg);
            p.restore();
            return;
        }

        p.save();
        p.setFont(font);
        if (m_style.effect == OverlayEffect::Shadow) {
            QColor shadowCol(0, 0, 0, static_cast<int>(std::lround(217.0 * m_style.opacity * alphaScale)));
            p.setPen(shadowCol);
            p.drawText(QPointF(baseline.x(), baseline.y() + 1.5), text);
        }
        p.setPen(fg);
        p.drawText(baseline, text);
        p.restore();
    }

    void DrawLinePass(QPainter& p, OverlayLine const& line, LineLayout const& lay, double alphaScale) const {
        double baselineY = lay.top + kStrokePad + lay.rubyBand + lay.textAscent;
        double outlineW = std::clamp(line.size * 0.12, 2.0, 4.5);
        DrawStyledText(p, lay.font, QPointF(lay.left, baselineY), line.text, line.color, alphaScale, outlineW);

        if (line.rubySpans.empty()) return;
        QFontMetricsF mainFm(lay.font);
        for (auto const& span : line.rubySpans) {
            if (span.start < 0 || span.end >= static_cast<int>(line.scalarOffsets.size())) continue;
            int uStart = line.scalarOffsets[static_cast<size_t>(span.start)];
            int uEnd = line.scalarOffsets[static_cast<size_t>(span.end)];
            double spanLeft = mainFm.horizontalAdvance(line.text.left(uStart));
            double spanRight = mainFm.horizontalAdvance(line.text.left(uEnd));
            double available = std::max(1.0, std::abs(spanRight - spanLeft));

            double rubySize = std::max(6.0, line.size * 0.45);
            QFont rubyFont = MakeLineFont(line, rubySize);
            QFontMetricsF rubyFm(rubyFont);
            double measured = std::max(1.0, rubyFm.horizontalAdvance(span.reading));
            if (measured > available) {
                rubySize = std::max(6.0, rubySize * (available / measured));
                rubyFont = MakeLineFont(line, rubySize);
                rubyFm = QFontMetricsF(rubyFont);
                measured = rubyFm.horizontalAdvance(span.reading);
            }

            double rx = lay.left + std::min(spanLeft, spanRight) + (available - measured) * 0.5;
            double rBaselineY = lay.top + kStrokePad + std::max(0.0, lay.rubyBand - rubyFm.height()) + rubyFm.ascent();
            double rubyOutlineW = std::clamp(rubySize * 0.14, 1.4, 2.5);
            DrawStyledText(p, rubyFont, QPointF(rx, rBaselineY), span.reading, line.color, alphaScale, rubyOutlineW);
        }
    }

    void DrawLine(QPainter& p, OverlayLine const& line, LineLayout const& lay) const {
        auto litPlace = line.LitNow();
        if (!litPlace) {
            DrawLinePass(p, line, lay, 1.0);
            return;
        }

        double place = *litPlace;
        int scalarCount = static_cast<int>(line.scalarOffsets.size()) - 1;
        double edgeX = lay.left;
        if (place <= 0.0) {
            edgeX = lay.left;
        } else if (place >= static_cast<double>(scalarCount)) {
            edgeX = lay.left + lay.textWidth + kStrokePad;
        } else {
            int idx = std::clamp(static_cast<int>(std::floor(place)), 0, std::max(0, scalarCount - 1));
            double frac = place - static_cast<double>(idx);
            QFontMetricsF fm(lay.font);
            double x0 = fm.horizontalAdvance(line.text.left(line.scalarOffsets[static_cast<size_t>(idx)]));
            double x1 = fm.horizontalAdvance(line.text.left(line.scalarOffsets[static_cast<size_t>(idx + 1)]));
            edgeX = lay.left + x0 + (x1 - x0) * frac;
        }
        edgeX = std::clamp(edgeX, 0.0, static_cast<double>(width()));

        QRectF litRect(0.0, lay.top, edgeX, lay.blockHeight);
        QRectF fadedRect(edgeX, lay.top, std::max(0.0, static_cast<double>(width()) - edgeX), lay.blockHeight);

        if (litRect.width() > 0.0) {
            p.save();
            p.setClipRect(litRect);
            DrawLinePass(p, line, lay, 1.0);
            p.restore();
        }
        if (fadedRect.width() > 0.0) {
            p.save();
            p.setClipRect(fadedRect);
            DrawLinePass(p, line, lay, kFadedAlpha);
            p.restore();
        }
    }

    std::string m_id;
    bool m_isWayland = false;
    OverlayPlace m_place = OverlayPlace::Free;
    bool m_locked = false;
    OverlayStyle m_style;
    std::vector<OverlayButton> m_buttons;
    std::vector<OverlayLine> m_lines;
    std::vector<QRectF> m_buttonRects;
    std::vector<LineLayout> m_lineLayouts;
    QSize m_contentSize{120, 48};

    bool m_hasAnchor = false;
    QPointF m_anchor;
    bool m_hovered = false;
    int m_hoveredButton = -1;
    int m_pressedButton = -1;
    bool m_dragging = false;
    QPointF m_dragOffset;

    QTimer* m_animTimer = nullptr;
    LockedControlsWindow* m_lockedControls = nullptr;
};

struct OverlayHostRegistry {
    std::unordered_map<std::string, QPointer<OverlayWindow>> windows;
    std::atomic<bool> installed{false};
    std::atomic<bool> shuttingDown{false};
};

OverlayHostRegistry& Registry() {
    static OverlayHostRegistry reg;
    return reg;
}

void HandleShowOnUiThread(std::string const& id, QByteArray const& jsonBytes) {
    auto& reg = Registry();
    if (reg.shuttingDown.load()) return;
    auto parsed = ParseOverlayJson(jsonBytes);
    if (!parsed) return;
    auto it = reg.windows.find(id);
    OverlayWindow* win = (it != reg.windows.end()) ? it->second.data() : nullptr;
    if (!win) {
        if (parsed->kind == "lit" || parsed->lines.empty()) {
            bern_overlay_set_rect(
                reinterpret_cast<uint8_t const*>(id.data()), id.size(),
                0, 0.0, 0.0, 0.0, 0.0);
            return;
        }
        win = new OverlayWindow(id);
        reg.windows[id] = win;
    }
    win->ApplyPayload(std::move(*parsed));
}

void HandleHideOnUiThread(std::string const& id) {
    auto& reg = Registry();
    if (reg.shuttingDown.load()) return;
    auto it = reg.windows.find(id);
    if (it != reg.windows.end() && it->second) {
        it->second->HideOverlay();
    } else {
        bern_overlay_set_rect(
            reinterpret_cast<uint8_t const*>(id.data()), id.size(),
            0, 0.0, 0.0, 0.0, 0.0);
    }
}

void OnOverlayShow(uint8_t const* id, size_t idLen, uint8_t const* json, size_t jsonLen, void*) {
    if (!id || idLen == 0 || !json || jsonLen == 0 || !qApp) return;
    if (Registry().shuttingDown.load()) return;
    std::string idStr(reinterpret_cast<char const*>(id), idLen);
    QByteArray jsonBytes(reinterpret_cast<char const*>(json), static_cast<qsizetype>(jsonLen));
    QMetaObject::invokeMethod(qApp, [idStr = std::move(idStr), jsonBytes = std::move(jsonBytes)] {
        HandleShowOnUiThread(idStr, jsonBytes);
    }, Qt::QueuedConnection);
}

void OnOverlayHide(uint8_t const* id, size_t idLen, void*) {
    if (!id || idLen == 0 || !qApp) return;
    if (Registry().shuttingDown.load()) return;
    std::string idStr(reinterpret_cast<char const*>(id), idLen);
    QMetaObject::invokeMethod(qApp, [idStr = std::move(idStr)] {
        HandleHideOnUiThread(idStr);
    }, Qt::QueuedConnection);
}

}  // namespace

void InstallOverlayHost() {
    auto& reg = Registry();
    reg.shuttingDown.store(false);
    bool expected = false;
    if (!reg.installed.compare_exchange_strong(expected, true)) return;
    bern_overlay_install_host(&OnOverlayShow, &OnOverlayHide, nullptr);
}

void UninstallOverlayHost() {
    auto& reg = Registry();
    reg.shuttingDown.store(true);
    auto windows = std::move(reg.windows);
    reg.windows.clear();
    for (auto& [id, ptr] : windows) {
        if (ptr) {
            ptr->HideOverlay();
            delete ptr.data();
        }
    }
}

}  // namespace bern::qt
