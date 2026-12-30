// Bern runtime for Linux / Qt 6: all content, interactive, overlay, menu,
// data-display, gesture, shortcut, and system controls.
// All standard controls instantiate native Qt Quick Controls 2 (`qrc:/Bern/Bern*.qml`)
// or native Qt Widgets (`QMenu`, `QFileDialog`, `QColorDialog`).
// Generated build input; do not edit.

#include "bern_qt.h"

#include <QDragEnterEvent>
#include <QDragLeaveEvent>
#include <QDropEvent>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QPropertyAnimation>
#include <QWheelEvent>

#include <algorithm>
#include <cmath>
#include <sstream>
#include <unordered_set>

namespace bern::qt::B {

// ---------------------------------------------------------------------------
// Internal helpers

namespace {

int FontWeightFromName(std::string_view w) {
    if (w == "ultralight" || w == "thin") return QFont::Thin;
    if (w == "extralight") return QFont::ExtraLight;
    if (w == "light") return QFont::Light;
    if (w == "medium") return QFont::Medium;
    if (w == "semibold" || w == "demibold") return QFont::DemiBold;
    if (w == "bold") return QFont::Bold;
    if (w == "extrabold" || w == "heavy") return QFont::ExtraBold;
    if (w == "black") return QFont::Black;
    return QFont::Normal;
}

struct Typography {
    double pixelSize = 14.0;
    int weight = QFont::Normal;
    bool mono = false;
};

Typography TypographyFor(char const* style) {
    Typography t;
    std::string_view s = style ? style : "body";
    if (s == "large_title") { t.pixelSize = 28.0; t.weight = QFont::Bold; }
    else if (s == "title") { t.pixelSize = 22.0; t.weight = QFont::DemiBold; }
    else if (s == "title2") { t.pixelSize = 18.0; t.weight = QFont::DemiBold; }
    else if (s == "title3") { t.pixelSize = 16.0; t.weight = QFont::DemiBold; }
    else if (s == "headline") { t.pixelSize = 14.0; t.weight = QFont::DemiBold; }
    else if (s == "subheadline") { t.pixelSize = 13.0; t.weight = QFont::Medium; }
    else if (s == "callout") { t.pixelSize = 13.0; t.weight = QFont::Normal; }
    else if (s == "footnote") { t.pixelSize = 12.0; t.weight = QFont::Normal; }
    else if (s == "caption") { t.pixelSize = 11.5; t.weight = QFont::Normal; }
    else if (s == "caption2") { t.pixelSize = 10.5; t.weight = QFont::Normal; }
    else if (s == "control") { t.pixelSize = 13.0; t.weight = QFont::Medium; }
    else if (s == "strong") { t.pixelSize = 14.0; t.weight = QFont::DemiBold; }
    else if (s == "code" || s == "mono") { t.pixelSize = 13.0; t.weight = QFont::Normal; t.mono = true; }
    else { t.pixelSize = 14.0; t.weight = QFont::Normal; }

    if (app) {
        for (auto const& [st, wt, sz] : app->catalog.textStyles) {
            if (st == s) {
                if (!wt.empty()) t.weight = FontWeightFromName(wt);
                if (sz) t.pixelSize = *sz;
                break;
            }
        }
    }
    return t;
}

QString FileFilterFor(char const* kind) {
    if (!kind || !*kind || std::string_view(kind) == "any" || !app) {
        return QStringLiteral("All Files (*)");
    }
    for (auto const& [k, exts] : app->catalog.fileKinds) {
        if (k == kind && !exts.empty()) {
            QStringList globs;
            for (auto const& ext : exts) globs.push_back(QStringLiteral("*.") + Wide(ext));
            return QStringLiteral("%1 (%2);;All Files (*)").arg(Wide(k), globs.join(QStringLiteral(" ")));
        }
    }
    return QStringLiteral("All Files (*)");
}

QString FormatKeyEvent(QKeyEvent* ev) {
    int key = ev->key();
    if (key == Qt::Key_Control || key == Qt::Key_Shift || key == Qt::Key_Alt || key == Qt::Key_Meta || key == 0) {
        return {};
    }
    QKeyCombination combo(ev->modifiers() & (Qt::ControlModifier | Qt::ShiftModifier | Qt::AltModifier | Qt::MetaModifier),
        static_cast<Qt::Key>(key));
    return QKeySequence(combo).toString(QKeySequence::PortableText);
}

void ApplyControlShape(QQuickItem* item, std::optional<ControlShape> const& shape, Ctx const& c) {
    if (!item || !shape) return;
    if (shape->capsule) item->setProperty("capsule", true);
    if (shape->height.Given()) {
        double h = shape->height.Now(c);
        item->setProperty("bernFixedH", h);
        item->setImplicitHeight(h);
    }
}

void PositionPopupRelativeTo(QObject* popup, QQuickItem* anchor, char const* placement) {
    if (!popup || !anchor) return;
    auto* win = anchor->window();
    if (!win) return;
    constexpr double kEdgeMargin = 8.0;
    QPointF topLeft = anchor->mapToScene(QPointF(0, 0));
    double popH = std::max(popup->property("height").toDouble(), popup->property("implicitHeight").toDouble());
    if (popH <= 0.0) popH = 180.0;
    double popW = std::max(popup->property("width").toDouble(), popup->property("implicitWidth").toDouble());
    if (popW <= 0.0) popW = 200.0;
    double maxX = std::max(kEdgeMargin, static_cast<double>(win->width()) - popW - kEdgeMargin);
    double x = std::clamp(topLeft.x(), kEdgeMargin, maxX);
    bool above = placement && std::string_view(placement) == "above";
    double y = above ? (topLeft.y() - popH - 4.0) : (topLeft.y() + anchor->height() + 4.0);
    if (!above && y + popH > win->height() - kEdgeMargin && topLeft.y() - popH - 4.0 >= kEdgeMargin) {
        y = topLeft.y() - popH - 4.0;
    }
    double maxY = std::max(kEdgeMargin, static_cast<double>(win->height()) - popH - kEdgeMargin);
    y = std::clamp(y, kEdgeMargin, maxY);
    popup->setProperty("x", x);
    popup->setProperty("y", y);
}

}  // namespace

QKeySequence ParseShortcut(QString const& raw) {
    QString s = raw.trimmed();
    if (s.isEmpty()) return {};
    s.replace(QStringLiteral("cmd"), QStringLiteral("Ctrl"), Qt::CaseInsensitive);
    s.replace(QStringLiteral("primary"), QStringLiteral("Ctrl"), Qt::CaseInsensitive);
    s.replace(QStringLiteral("meta"), QStringLiteral("Ctrl"), Qt::CaseInsensitive);
    s.replace(QStringLiteral("option"), QStringLiteral("Alt"), Qt::CaseInsensitive);
    return QKeySequence::fromString(s, QKeySequence::PortableText);
}

void PickFileForField(Ctx const& ctx, std::optional<Field> pick, std::optional<Field> save,
    Str const& suggestedName, char const* files, Act const& after) {
    QString filter = FileFilterFor(files);
    QString chosen;
    if (pick) {
        chosen = QFileDialog::getOpenFileName(nullptr, QString(), QString(), filter);
        if (chosen.isEmpty()) return;
        ctx.Write(*pick, Value::Text(Host::FileUrl(chosen)));
    } else if (save) {
        QString initial = suggestedName ? suggestedName(ctx) : QString();
        chosen = QFileDialog::getSaveFileName(nullptr, QString(), initial, filter);
        if (chosen.isEmpty()) return;
        ctx.Write(*save, Value::Text(Host::FileUrl(chosen)));
    }
    if (after) after(ctx);
}

// ---------------------------------------------------------------------------
// Content controls: Text, Label, Image, Skeleton, Progress, Toast

void Text(Parent const& p, Ctx const& c, TextProps props) {
    static constexpr char const* kLabelQml = R"QML(
import QtQuick
import QtQuick.Controls
Label {
    property int bernPixelSize: 14
    property int bernWeight: Font.Normal
    property string bernFontFamily: ""
    property color bernColor: "#888888"
    color: bernColor
    wrapMode: Text.Wrap
    elide: Text.ElideRight
    font.pixelSize: bernPixelSize
    font.weight: bernWeight
    onBernFontFamilyChanged: if (bernFontFamily.length > 0) font.family = bernFontFamily
}
)QML";

    static constexpr char const* kSelectableQml = R"QML(
import QtQuick
TextEdit {
    property int bernPixelSize: 14
    property int bernWeight: Font.Normal
    property string bernFontFamily: ""
    property color bernColor: "#888888"
    color: bernColor
    readOnly: true
    selectByMouse: true
    wrapMode: TextEdit.Wrap
    font.pixelSize: bernPixelSize
    font.weight: bernWeight
    onBernFontFamilyChanged: if (bernFontFamily.length > 0) font.family = bernFontFamily
}
)QML";

    QQuickItem* item = CreateQmlItem(nullptr, props.selectable ? kSelectableQml : kLabelQml);
    if (!item) return;
    item->setProperty("bernYields", true);

    QQuickItem* host = item;
    if (props.mark && *props.mark) {
        auto* bg = CreateQmlItem(nullptr, "import QtQuick; Rectangle { radius: 4; }");
        if (bg) {
            auto* box = new BernBoxItem(BoxMode::Layers, bg);
            box->padLeft = box->padRight = 4.0;
            box->padTop = box->padBottom = 1.0;
            Parent::Of(box).Add(item);
            QPointer<QQuickItem> weakBg(bg);
            QPointer<BernBoxItem> weakBox(box);
            auto sync = [weakBg, weakBox] {
                if (!weakBg || !weakBox) return;
                weakBg->setImplicitWidth(weakBox->implicitWidth());
                weakBg->setImplicitHeight(weakBox->implicitHeight());
                weakBox->setWidth(weakBg->width());
                weakBox->setHeight(weakBg->height());
            };
            QObject::connect(bg, &QQuickItem::widthChanged, bg, sync);
            QObject::connect(box, &QQuickItem::implicitWidthChanged, bg, sync);
            QObject::connect(box, &QQuickItem::implicitHeightChanged, bg, sync);
            Reactive::Run([weakBg, c, mark = props.mark] {
                if (!weakBg) return;
                QColor col = ColorOf(c.win, IsDark(c), Paint(mark));
                col.setAlphaF(0.22);
                weakBg->setProperty("color", col);
            });
            host = bg;
        }
    }

    QPointer<QQuickItem> weak(item);
    Typography typo = TypographyFor(props.style);

    Reactive::Run([weak, c, props, typo] {
        if (!weak) return;
        QString txt = props.content ? props.content(c) : QString();
        weak->setProperty("text", txt);

        if (props.markdown && !props.selectable) {
            weak->setProperty("textFormat", 4);  // Text.MarkdownText
        }
        if (props.lines && *props.lines > 0.0 && !props.selectable) {
            int maxLines = std::max(1, static_cast<int>(std::lround(*props.lines)));
            weak->setProperty("maximumLineCount", maxLines);
            weak->setProperty("wrapMode", maxLines <= 1 ? 0 : 3);  // Text.NoWrap vs Text.Wrap
        }
        if (props.align) {
            std::string_view al(props.align);
            int hAlign = Qt::AlignLeft;
            if (al == "center") hAlign = Qt::AlignHCenter;
            else if (al == "trailing" || al == "right") hAlign = Qt::AlignRight;
            weak->setProperty("horizontalAlignment", hAlign);
        }

        QString fam;
        if (props.fontFamily) fam = props.fontFamily(c).trimmed();
        if (fam.isEmpty() && hasGlobalFontFamily) fam = globalFontFamily.Get().trimmed();
        if (!fam.isEmpty()) {
            weak->setProperty("bernFontFamily", ResolveFontSource(fam));
        } else if (typo.mono) {
            weak->setProperty("bernFontFamily", QFontDatabase::systemFont(QFontDatabase::FixedFont).family());
        }

        double px = props.fontSize.Given() ? props.fontSize.Now(c) : typo.pixelSize;
        if (px > 0.0) weak->setProperty("bernPixelSize", static_cast<int>(std::lround(px)));
        bool isBold = props.bold ? R::Truthy(props.bold(c)) : false;
        weak->setProperty("bernWeight", static_cast<int>(isBold ? QFont::Bold : typo.weight));

        if (props.lineHeight.Given()) {
            double lh = props.lineHeight.Now(c);
            if (lh > 0.0) {
                weak->setProperty("lineHeightMode", 1);  // Text.FixedHeight
                weak->setProperty("lineHeight", lh);
            }
        }

        bool dark = IsDark(c);
        char const* role = "text.primary";
        if (props.color && *props.color) {
            std::string_view col(props.color);
            if (col == "accent") role = "accent";
            else if (col == "success") role = "status.success";
            else if (col == "warning") role = "status.warning";
            else if (col == "error" || col == "critical" || col == "destructive") role = "status.error";
            else if (col == "secondary") role = "text.secondary";
            else role = props.color;
        } else if (props.emphasis) {
            std::string_view emp(props.emphasis);
            if (emp == "secondary" || emp == "muted") role = "text.secondary";
            else if (emp == "tertiary" || emp == "placeholder") role = "text.placeholder";
        }
        weak->setProperty("bernColor", ColorOf(c.win, dark, Paint(role)));
    });

    p.Add(host);
}

void Label(Parent const& p, Ctx const& c, LabelProps props) {
    auto* row = new BernBoxItem(BoxMode::Row);
    row->gap = 6.0;
    row->crossV = Align::Center;

    if (props.icon && *props.icon) {
        int sz = static_cast<int>(std::lround(props.fontSize.value_or(16.0)));
        QQuickItem* img = CreateQmlItem(nullptr,
            "import QtQuick; Image { asynchronous: true; mipmap: true; fillMode: Image.PreserveAspectFit; }");
        if (img) {
            img->setProperty("bernFixedW", static_cast<double>(sz));
            img->setProperty("bernFixedH", static_cast<double>(sz));
            img->setImplicitWidth(sz);
            img->setImplicitHeight(sz);
            QPointer<QQuickItem> weakImg(img);
            Reactive::Run([weakImg, c, icon = props.icon, color = props.color, sz] {
                if (!weakImg) return;
                char const* role = (color && *color) ? color : "icon.primary";
                QColor fg = ColorOf(c.win, IsDark(c), Paint(role));
                weakImg->setProperty("source", IconUrl(icon, fg, sz));
            });
            Parent::Of(row).Add(img);
        }
    }

    if (!props.iconOnly && props.title) {
        TextProps tp;
        tp.content = props.title;
        tp.style = props.style;
        tp.color = props.color;
        if (props.fontSize) tp.fontSize = Len(*props.fontSize);
        Text(Parent::Of(row), c, std::move(tp));
    }

    p.Add(row);
}

void Image(Parent const& p, Ctx const& c, ImageProps props, Build placeholder) {
    auto* host = new BernBoxItem(BoxMode::Layers);
    host->clipChildren = true;
    if (props.covers) {
        host->fillWidth = true;
        host->fillHeight = true;
    }

    static constexpr char const* kImgQml = R"QML(
import QtQuick
Image {
    asynchronous: true
    mipmap: true
    smooth: true
    cache: true
    fillMode: Image.PreserveAspectFit
}
)QML";

    QQuickItem* img = CreateQmlItem(nullptr, kImgQml);
    if (!img) return;
    img->setProperty("bernFillW", true);
    img->setProperty("bernFillH", true);

    std::string_view fit = props.fit ? props.fit : (props.covers ? "cover" : "contain");
    int fillMode = 1;  // PreserveAspectFit
    if (fit == "cover") fillMode = 2;       // PreserveAspectCrop
    else if (fit == "fill") fillMode = 0;   // Stretch
    else if (fit == "none") fillMode = 6;   // Pad
    img->setProperty("fillMode", fillMode);

    QQuickItem* placeholderWrap = nullptr;
    if (placeholder) {
        auto* ph = new BernBoxItem(BoxMode::Layers);
        ph->fillWidth = true;
        ph->fillHeight = true;
        placeholder(Parent::Of(ph), c);
        Parent::Of(host).Add(ph);
        placeholderWrap = ph;
        QPointer<QQuickItem> weakPh(ph);
        QPointer<QQuickItem> weakImg(img);
        ConnectQml(img, SIGNAL(statusChanged()), img, [weakPh, weakImg] {
            int status = weakImg ? weakImg->property("status").toInt() : 0;
            if (weakPh) weakPh->setVisible(status != 1);  // Image.Ready == 1
            if (weakImg) weakImg->setVisible(status == 1);
        });
    }

    struct ImageState {
        QString activeUrl;
        QSize lastSourceSize;
        bool pageShown = true;
        bool trimmed = false;
        double decodeMax = 0.0;
        QPointer<QTimer> trimTimer;
    };
    auto imgState = std::make_shared<ImageState>();
    imgState->decodeMax = props.decodeMax.value_or(0.0);

    QPointer<BernBoxItem> weakHost(host);
    QPointer<QQuickItem> weakImg(img);
    QPointer<QQuickItem> weakPh(placeholderWrap);

    auto syncSourceSize = [weakHost, weakImg, imgState, win = c.win] {
        if (!weakHost || !weakImg) return;
        double dpr = (weakHost->window() ? weakHost->window()->effectiveDevicePixelRatio() : (win ? win->Scale() : 1.0));
        if (!std::isfinite(dpr) || dpr <= 0.0) dpr = 1.0;
        int cap = imgState->decodeMax > 0.0
                      ? std::min<int>(static_cast<int>(std::lround(imgState->decodeMax)), bern::pictures::kMaxDecodeSidePx)
                      : bern::pictures::kMaxDecodeSidePx;
        double lw = weakHost->width() > 0.5 ? weakHost->width() : weakHost->fixedWidth.value_or(0.0);
        double lh = weakHost->height() > 0.5 ? weakHost->height() : weakHost->fixedHeight.value_or(0.0);
        QSize nextSize;
        if (lw > 0.5 && lh > 0.5) {
            int pw = std::clamp(static_cast<int>(std::lround(lw * dpr)), 1, cap);
            int ph = std::clamp(static_cast<int>(std::lround(lh * dpr)), 1, cap);
            nextSize = QSize(pw, ph);
        } else {
            nextSize = QSize(cap, cap);
        }
        bool changed = !imgState->lastSourceSize.isValid() ||
                       std::abs(imgState->lastSourceSize.width() - nextSize.width()) >= 8 ||
                       std::abs(imgState->lastSourceSize.height() - nextSize.height()) >= 8;
        if (changed) {
            imgState->lastSourceSize = nextSize;
            weakImg->setProperty("sourceSize", nextSize);
        }
    };

    if (props.aspect && *props.aspect > 0.0 && !props.height.Given()) {
        double aspect = *props.aspect;
        host->fillWidth = true;
        host->fixedHeight = 120.0;
        host->onGeometry = [weakHost, aspect, syncSourceSize](QRectF const& geo) {
            if (!weakHost || geo.width() <= 0.0) return;
            double targetH = geo.width() / aspect;
            if (!weakHost->fixedHeight || std::abs(*weakHost->fixedHeight - targetH) >= 0.5) {
                weakHost->fixedHeight = targetH;
                weakHost->MarkDirty();
            }
            syncSourceSize();
        };
    } else {
        host->onGeometry = [syncSourceSize](QRectF const&) { syncSourceSize(); };
    }

    Parent::Of(host).Add(img);

    Reactive::Run([weakHost, weakImg, weakPh, imgState, syncSourceSize, c, props] {
        if (!weakHost || !weakImg) return;
        bool dark = IsDark(c);
        if (props.width.Given()) {
            weakHost->fixedWidth = props.width.Now(c);
            weakHost->fillWidth = false;
        }
        if (props.height.Given()) {
            weakHost->fixedHeight = props.height.Now(c);
            weakHost->fillHeight = false;
        }
        if (props.aspect && weakHost->fixedWidth && !weakHost->fixedHeight && *props.aspect > 0.0) {
            weakHost->fixedHeight = *weakHost->fixedWidth / *props.aspect;
        }

        std::string raw;
        if (props.url) {
            if (auto u = R::Url(props.url(c))) raw = *u;
        } else if (dark && props.darkSource && *props.darkSource) {
            raw = props.darkSource;
        } else if (props.source && *props.source) {
            raw = props.source;
        }

        QColor tint = props.templated ? ColorOf(c.win, dark, Paint("text.primary")) : QColor();
        double maxSide = props.decodeMax.value_or(0.0);
        imgState->decodeMax = maxSide;
        syncSourceSize();

        QString resolved = ResolveImageUrl(raw, dark, props.templated, tint, maxSide);
        imgState->activeUrl = resolved;

        bool shown = c.Shown();
        imgState->pageShown = shown;
        if (!shown) {
            if (!imgState->trimTimer && weakHost) {
                imgState->trimTimer = new QTimer(weakHost);
                imgState->trimTimer->setSingleShot(true);
                QObject::connect(imgState->trimTimer, &QTimer::timeout, weakHost, [weakImg, weakPh, imgState] {
                    if (!weakImg || imgState->pageShown) return;
                    imgState->trimmed = true;
                    weakImg->setProperty("source", QString());
                    if (weakPh) weakPh->setVisible(true);
                });
            }
            if (imgState->trimTimer && !imgState->trimmed) {
                imgState->trimTimer->start(180);
            }
        } else {
            if (imgState->trimTimer) imgState->trimTimer->stop();
            bool needApply = imgState->trimmed || weakImg->property("source").toString() != resolved;
            imgState->trimmed = false;
            if (needApply) {
                weakImg->setProperty("source", resolved);
            }
            if (weakPh && resolved.isEmpty()) weakPh->setVisible(true);
        }
        weakHost->MarkDirty();
    });

    Reactive::OnCleanup([weakImg, imgState] {
        if (imgState->trimTimer) imgState->trimTimer->stop();
        if (weakImg) weakImg->setProperty("source", QString());
    });

    p.Add(host);
}

void Skeleton(Parent const& p, Ctx const& c, SkeletonProps props) {
    auto* rect = new BernSurfaceItem();
    rect->setImplicitWidth(120.0);
    rect->setImplicitHeight(16.0);
    rect->setRadius(6.0);
    if (!props.width.Given() && !props.fraction) rect->setProperty("bernFillW", true);

    QPointer<QPropertyAnimation> weakAnim;
    if (props.pulse) {
        auto* anim = new QPropertyAnimation(rect, "opacity", rect);
        anim->setDuration(900);
        anim->setStartValue(0.55);
        anim->setKeyValueAt(0.5, 1.0);
        anim->setEndValue(0.55);
        anim->setLoopCount(-1);
        anim->start();
        weakAnim = anim;
    }

    QPointer<BernSurfaceItem> weak(rect);
    Reactive::Run([weak, weakAnim, c, props] {
        if (!weak) return;
        bool dark = IsDark(c);
        QColor base = ColorOf(c.win, dark, Paint("text.primary"));
        base.setAlphaF(std::clamp(props.baseOpacity, 0.03, 0.4));
        weak->setColor(base);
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
        if (props.corner.Given()) weak->setRadius(props.corner.Now(c));
        if (props.shape && (std::string_view(props.shape) == "circle" || std::string_view(props.shape) == "capsule")) {
            weak->setRadius(weak->implicitHeight() * 0.5);
        }
        if (weakAnim) {
            bool shown = c.Shown();
            if (shown && weakAnim->state() != QAbstractAnimation::Running) {
                weakAnim->start();
            } else if (!shown && weakAnim->state() == QAbstractAnimation::Running) {
                weakAnim->pause();
            }
        }
    });

    p.Add(rect);
}

void Progress(Parent const& p, Ctx const& c, ProgressProps props) {
    static constexpr char const* kFallbackProgQml = R"QML(
import QtQuick
import QtQuick.Controls
ProgressBar {
    indeterminate: true
}
)QML";

    auto* col = new BernBoxItem(BoxMode::Column);
    col->gap = 4.0;
    if (!props.ring && !props.width) col->fillWidth = true;

    QQuickItem* prog = CreateQmlItem("qrc:/Bern/BernProgress.qml", kFallbackProgQml);
    if (prog) {
        prog->setProperty("circular", props.ring);
        if (props.width) {
            prog->setProperty("bernFixedW", *props.width);
            prog->setImplicitWidth(*props.width);
            if (props.ring) {
                prog->setProperty("bernFixedH", *props.width);
                prog->setImplicitHeight(*props.width);
            }
        } else if (!props.ring) {
            prog->setProperty("bernFillW", true);
        }

        QPointer<QQuickItem> weak(prog);
        Reactive::Run([weak, c, props] {
            if (!weak) return;
            bool indeterminate = !props.value;
            weak->setProperty("indeterminate", indeterminate);
            if (props.value) {
                double val = R::AsDouble(props.value(c));
                double tot = props.total.value_or(1.0);
                weak->setProperty("from", 0.0);
                weak->setProperty("to", tot > 0.0 ? tot : 1.0);
                weak->setProperty("value", std::clamp(val, 0.0, tot > 0.0 ? tot : 1.0));
            }
            weak->setProperty("hasAccentColor", true);
            weak->setProperty("accentColor", ColorOf(c.win, IsDark(c.win), Paint("accent")));
        });
        Parent::Of(col).Add(prog);
    }

    if (props.label) {
        TextProps tp;
        tp.content = props.label;
        tp.style = "caption";
        tp.emphasis = "secondary";
        Text(Parent::Of(col), c, std::move(tp));
    }

    p.Add(col);
}

void Toast(Parent const& /*p*/, Ctx const& c, ToastProps props) {
    if (!c.win) return;
    auto lastKey = std::make_shared<Value>(Value::Unit());
    auto first = std::make_shared<bool>(true);
    Win* win = c.win;

    Reactive::Run([win, c, props, lastKey, first] {
        Value k = props.key ? props.key(c) : Value::Unit();
        if (*first) {
            *first = false;
            *lastKey = k;
            return;
        }
        if (*lastKey == k) return;
        *lastKey = k;
        QString msg = props.content ? props.content(c) : QString();
        if (msg.isEmpty() || !win || !win->window) return;

        QQuickItem* layer = win->toastLayer ? win->toastLayer.data()
                                            : (win->overlay ? win->overlay.data() : win->window->contentItem());
        if (!layer) return;

        QQuickItem* pill = CreateQmlItem(nullptr,
            "import QtQuick; Rectangle { radius: 18; border.width: 1; z: 999; }", layer);
        if (!pill) return;
        bool dark = IsDark(win);
        pill->setProperty("color", ColorOf(win, dark, Paint("surface.raised")));
        SetQmlProp(pill, "border.color", ColorOf(win, dark, Paint("control.border")));

        auto* row = new BernBoxItem(BoxMode::Row, pill);
        row->gap = 8.0;
        row->padLeft = row->padRight = 16.0;
        row->padTop = row->padBottom = 8.0;
        row->crossV = Align::Center;
        if (props.icon && *props.icon) {
            LabelProps lp;
            lp.icon = props.icon;
            lp.iconOnly = true;
            Label(Parent::Of(row), c, std::move(lp));
        }
        TextProps tp;
        tp.content = [msg](Ctx const&) { return msg; };
        tp.style = "callout";
        Text(Parent::Of(row), c, std::move(tp));

        double pw = std::max(120.0, row->implicitWidth() + 32.0);
        double ph = std::max(34.0, row->implicitHeight() + 16.0);
        pill->setWidth(pw);
        pill->setHeight(ph);
        row->setWidth(pw);
        row->setHeight(ph);
        pill->setX((layer->width() - pw) * 0.5);
        pill->setY(std::max(16.0, layer->height() - ph - 28.0));

        QPointer<QQuickItem> weakPill(pill);
        int durMs = static_cast<int>(std::lround(props.duration.value_or(2.6) * 1000.0));
        QTimer::singleShot(std::max(600, durMs), pill, [weakPill] {
            if (weakPill) weakPill->deleteLater();
        });
    });
}

// ---------------------------------------------------------------------------
// Interactive controls: Button, ContentButton, IconButton, TextInput, NumberInput

static int RepeatDurationMs(double seconds, double fallback) {
    double resolved = (std::isfinite(seconds) && seconds > 0.0) ? seconds : fallback;
    return std::max(1, static_cast<int>(std::lround(resolved * 1000.0)));
}

static void BuildButtonCommon(Parent const& p, Ctx const& c, ButtonProps const& props, Build children) {
    static constexpr char const* kFallbackBtnQml = R"QML(
import QtQuick
import QtQuick.Controls
Button { }
)QML";

    QQuickItem* btn = CreateQmlItem("qrc:/Bern/BernButton.qml", kFallbackBtnQml);
    if (!btn) return;
    if (props.fill) btn->setProperty("bernFillW", true);
    else btn->setProperty("bernOwnWidth", true);

    if (props.role && std::string_view(props.role) == "destructive") {
        btn->setProperty("prominence", QStringLiteral("destructive"));
    } else if (props.prominence) {
        std::string_view pr(props.prominence);
        if (pr == "primary" || pr == "prominent" || pr == "accent") btn->setProperty("prominence", QStringLiteral("primary"));
        else if (pr == "plain" || pr == "quiet" || pr == "subtle") btn->setProperty("prominence", QStringLiteral("quiet"));
    }

    if (children) {
        btn->setProperty("hasCustomContent", true);
        QQuickItem* contentHost = qobject_cast<QQuickItem*>(btn->property("contentHost").value<QObject*>());
        QQuickItem* hostParent = contentHost ? contentHost : btn;
        auto* box = new BernBoxItem(BoxMode::Layers, hostParent);
        box->fillWidth = true;
        box->fillHeight = true;
        children(Parent::Of(box), c);
        QPointer<QQuickItem> weakHost(hostParent);
        QPointer<BernBoxItem> weakBox(box);
        auto syncBoxSize = [weakHost, weakBox] {
            if (!weakHost || !weakBox) return;
            if (weakHost->width() > 0.0 && std::abs(weakBox->width() - weakHost->width()) >= 0.5) {
                weakBox->setWidth(weakHost->width());
            }
            if (weakHost->height() > 0.0 && std::abs(weakBox->height() - weakHost->height()) >= 0.5) {
                weakBox->setHeight(weakHost->height());
            }
        };
        auto syncImplicit = [weakHost, weakBox] {
            if (!weakHost || !weakBox) return;
            if (std::abs(weakHost->implicitWidth() - weakBox->implicitWidth()) >= 0.5) {
                weakHost->setImplicitWidth(weakBox->implicitWidth());
            }
            if (std::abs(weakHost->implicitHeight() - weakBox->implicitHeight()) >= 0.5) {
                weakHost->setImplicitHeight(weakBox->implicitHeight());
            }
        };
        QObject::connect(hostParent, &QQuickItem::widthChanged, hostParent, syncBoxSize);
        QObject::connect(hostParent, &QQuickItem::heightChanged, hostParent, syncBoxSize);
        QObject::connect(box, &QQuickItem::implicitWidthChanged, hostParent, syncImplicit);
        QObject::connect(box, &QQuickItem::implicitHeightChanged, hostParent, syncImplicit);
        box->LayoutNow();
        syncImplicit();
        syncBoxSize();
    }

    QPointer<QQuickItem> weak(btn);
    Reactive::Run([weak, c, props, hasChildren = static_cast<bool>(children)] {
        if (!weak) return;
        if (!hasChildren && props.label) {
            weak->setProperty("text", props.label(c));
        }
        bool en = props.enabled ? R::Truthy(props.enabled(c)) : true;
        weak->setEnabled(en);
        if (props.icon && *props.icon) {
            bool dark = IsDark(c);
            QColor fg;
            if (!en && props.style && props.style->disabled && props.style->disabled->foreground) {
                fg = ColorOf(c.win, dark, *props.style->disabled->foreground);
            } else if (props.style && props.style->base.foreground) {
                fg = ColorOf(c.win, dark, *props.style->base.foreground);
            } else {
                char const* role = (props.color && *props.color) ? props.color : "icon.primary";
                if ((props.role && std::string_view(props.role) == "destructive") ||
                    (props.prominence && (std::string_view(props.prominence) == "primary" ||
                                          std::string_view(props.prominence) == "prominent" ||
                                          std::string_view(props.prominence) == "accent"))) {
                    role = "text.on_accent";
                }
                fg = ColorOf(c.win, dark, Paint(role));
            }
            if (!en && !(props.style && props.style->disabled && props.style->disabled->foreground)) {
                fg.setAlphaF(fg.alphaF() * 0.45);
            }
            int sz = static_cast<int>(std::lround(props.iconSize.value_or(16.0)));
            weak->setProperty("iconPx", std::max(8, sz));
            weak->setProperty("iconSource", IconUrl(props.icon, fg, sz));
        }
        ApplyControlShape(weak, props.shape, c);
        if (props.style) {
            ApplyStyle(weak, c, props.style, false, false, false, false, !en);
        } else if (!c.appearance.empty()) {
            bool dark = IsDark(c);
            bool differs = dark != IsDark(c.win);
            bool isQuiet = props.prominence &&
                (std::string_view(props.prominence) == "plain" ||
                 std::string_view(props.prominence) == "quiet" ||
                 std::string_view(props.prominence) == "subtle");
            bool isAccent = (props.role && std::string_view(props.role) == "destructive") ||
                (props.prominence && (std::string_view(props.prominence) == "primary" ||
                                      std::string_view(props.prominence) == "prominent" ||
                                      std::string_view(props.prominence) == "accent"));
            if (differs && !isAccent && !hasChildren) {
                weak->setProperty("hasCustomFg", true);
                weak->setProperty("fgColor", ColorOf(c.win, dark, Paint("text.primary")));
            } else {
                weak->setProperty("hasCustomFg", false);
            }
            if (differs && !isQuiet && !isAccent && !hasChildren) {
                QColor bg = ColorOf(c.win, dark, Paint("surface.raised"));
                bg.setAlphaF(dark ? 0.78 : 0.92);
                weak->setProperty("hasCustomBg", true);
                weak->setProperty("bgColor", bg);
                weak->setProperty("borderColor", ColorOf(c.win, dark, Paint("control.border")));
                weak->setProperty("borderWidth", 1.0);
            } else {
                weak->setProperty("hasCustomBg", false);
                weak->setProperty("borderWidth", 0.0);
            }
        }
    });

    auto invoke = [c, props] {
        if (props.paste) {
            QString clip = QGuiApplication::clipboard() ? QGuiApplication::clipboard()->text() : QString();
            c.Write(*props.paste, Value::Text(Utf8(clip)));
            if (props.action) props.action(c);
            return;
        }
        if (props.pick || props.save) {
            PickFileForField(c, props.pick, props.save, props.suggestedName, props.files, props.action);
            return;
        }
        if (props.action) props.action(c);
    };

    struct DragState {
        bool armed = false;
        bool suppressed = false;
        uint64_t suppressedGen = 0;
        QPointF origin;
    };
    struct RepeatState {
        bool live = true;
        bool active = false;
        bool repeated = false;
        bool suppressed = false;
        bool isTouch = false;
        int touchPointId = -1;
        uint64_t gen = 0;
        uint64_t suppressedGen = 0;
        QPointF origin;
        QPointer<QTimer> timer;
    };
    auto dragState = props.windowDrag ? std::make_shared<DragState>() : nullptr;
    auto repeatState = props.repeat ? std::make_shared<RepeatState>() : nullptr;
    std::weak_ptr<bool> winAlive = c.win ? std::weak_ptr<bool>(c.win->life) : std::weak_ptr<bool>();

    std::function<void(bool)> stopRepeat;
    std::function<void()> clearRepeatSuppressed;
    std::function<void(bool, int, QPointF const&)> armRepeat;

    if (repeatState) {
        int delayMs = RepeatDurationMs(props.repeatDelay, 0.35);
        int intervalMs = RepeatDurationMs(props.repeatInterval, 0.1);
        auto* timer = new QTimer(btn);
        repeatState->timer = timer;

        stopRepeat = [repeatState, weak](bool scheduleUnsuppress) {
            ++repeatState->gen;
            repeatState->active = false;
            repeatState->repeated = false;
            if (repeatState->timer) repeatState->timer->stop();
            if (scheduleUnsuppress && repeatState->suppressed) {
                uint64_t gen = repeatState->suppressedGen;
                if (weak) {
                    QTimer::singleShot(0, weak.data(), [repeatState, gen] {
                        if (repeatState->suppressedGen == gen) repeatState->suppressed = false;
                    });
                } else {
                    QTimer::singleShot(0, [repeatState, gen] {
                        if (repeatState->suppressedGen == gen) repeatState->suppressed = false;
                    });
                }
            }
        };
        clearRepeatSuppressed = [repeatState, stopRepeat] {
            stopRepeat(false);
            ++repeatState->suppressedGen;
            repeatState->suppressed = false;
        };
        auto canRepeatNow = [repeatState, weak, c, winAlive, repeatGetter = props.repeat]() -> bool {
            if (!repeatState->live || !weak || !weak->isEnabled() || !weak->isVisible()) return false;
            if (c.win && (winAlive.expired() || c.win->closed || (c.win->window && !c.win->window->isActive()))) return false;
            return Reactive::Untrack([&] { return R::Truthy(repeatGetter(c)); });
        };
        armRepeat = [repeatState, clearRepeatSuppressed, canRepeatNow, delayMs](bool isTouch, int touchPointId, QPointF const& origin) {
            clearRepeatSuppressed();
            if (!canRepeatNow() || !repeatState->timer) return;
            repeatState->active = true;
            repeatState->repeated = false;
            repeatState->isTouch = isTouch;
            repeatState->touchPointId = touchPointId;
            repeatState->origin = origin;
            ++repeatState->gen;
            repeatState->timer->setSingleShot(true);
            repeatState->timer->start(delayMs);
        };

        QObject::connect(timer, &QTimer::timeout, btn, [repeatState, dragState, weak, canRepeatNow, stopRepeat, invoke, intervalMs] {
            if (!repeatState->live || !repeatState->active || !canRepeatNow() || !weak->property("pressed").toBool()) {
                stopRepeat(true);
                return;
            }
            uint64_t myGen = repeatState->gen;
            bool first = !repeatState->repeated;
            repeatState->repeated = true;
            ++repeatState->suppressedGen;
            repeatState->suppressed = true;
            if (dragState) dragState->armed = false;
            invoke();
            if (!repeatState->live || !repeatState->active || repeatState->gen != myGen
                || !canRepeatNow() || !weak->property("pressed").toBool()) {
                stopRepeat(false);
                return;
            }
            if (first && repeatState->timer) {
                repeatState->timer->setSingleShot(false);
                repeatState->timer->start(intervalMs);
            }
        });

        ConnectQml(btn, SIGNAL(canceled()), btn, [stopRepeat] { stopRepeat(true); });
        ConnectQml(btn, SIGNAL(pressedChanged()), btn, [weak, stopRepeat] {
            if (!weak || !weak->property("pressed").toBool()) stopRepeat(false);
        });
        QObject::connect(btn, &QQuickItem::enabledChanged, btn, [weak, stopRepeat] {
            if (!weak || !weak->isEnabled()) stopRepeat(true);
        });
        QObject::connect(btn, &QQuickItem::visibleChanged, btn, [weak, stopRepeat] {
            if (!weak || !weak->isVisible()) stopRepeat(true);
        });
        Reactive::Run([c, repeatGetter = props.repeat, stopRepeat] {
            if (!R::Truthy(repeatGetter(c))) {
                Reactive::Untrack([&] {
                    stopRepeat(false);
                    return 0;
                });
            }
        });

        std::shared_ptr<std::function<void()>> deactivateCb;
        if (c.win && !winAlive.expired()) {
            deactivateCb = std::make_shared<std::function<void()>>([stopRepeat] { stopRepeat(true); });
            c.win->onDeactivate.push_back(deactivateCb);
        }
        Reactive::OnCleanup([repeatState, clearRepeatSuppressed, win = c.win, winAlive, deactivateCb] {
            repeatState->live = false;
            clearRepeatSuppressed();
            if (deactivateCb && win && !winAlive.expired()) {
                std::erase(win->onDeactivate, deactivateCb);
            }
        });
    }

    if (dragState || repeatState) {
        ConnectQml(btn, SIGNAL(clicked()), btn, [invoke, dragState, repeatState, stopRepeat] {
            if (stopRepeat) stopRepeat(false);
            if (dragState && dragState->suppressed) {
                ++dragState->suppressedGen;
                dragState->suppressed = false;
                return;
            }
            if (repeatState && repeatState->suppressed) {
                ++repeatState->suppressedGen;
                repeatState->suppressed = false;
                return;
            }
            invoke();
        });
    } else {
        ConnectQml(btn, SIGNAL(clicked()), btn, invoke);
    }

    if (!props.menu.empty() || props.doubleTap || props.windowDrag || repeatState) {
        Qt::MouseButtons btns = Qt::LeftButton;
        if (!props.menu.empty()) btns |= Qt::RightButton;
        btn->setAcceptedMouseButtons(btns);
        auto* filter = new BernInteractionFilter(btn);
        auto canStartWindowDrag = [c, winAlive, wd = props.windowDrag]() -> bool {
            if (!wd || winAlive.expired() || !c.win || c.win->closed || !c.win->window) return false;
            if (c.win->window->windowStates() & Qt::WindowFullScreen) return false;
            return R::Truthy(wd(c));
        };
        auto outOfBounds = [weak](QPointF const& localPos) -> bool {
            if (!weak) return true;
            double bw = weak->width();
            double bh = weak->height();
            return bw > 0.0 && bh > 0.0 && (localPos.x() < 0.0 || localPos.y() < 0.0 || localPos.x() > bw || localPos.y() > bh);
        };
        filter->handler = [c, winAlive, weak, menuItems = props.menu, dt = props.doubleTap, dragState, repeatState, canStartWindowDrag, stopRepeat, clearRepeatSuppressed, armRepeat, outOfBounds](QObject*, QEvent* ev) -> bool {
            if (ev->type() == QEvent::MouseButtonDblClick && dt) {
                if ((dragState && dragState->suppressed) || (repeatState && repeatState->suppressed)) return true;
                if (stopRepeat) stopRepeat(false);
                dt(c);
                return true;
            }
            if (ev->type() == QEvent::TouchBegin && repeatState) {
                auto* te = static_cast<QTouchEvent*>(ev);
                if (!repeatState->active && !te->points().isEmpty()) {
                    QEventPoint const* chosen = nullptr;
                    for (auto const& pt : te->points()) {
                        if (pt.state() == QEventPoint::Pressed) {
                            chosen = &pt;
                            break;
                        }
                    }
                    if (!chosen) chosen = &te->points().first();
                    armRepeat(true, chosen->id(), chosen->globalPosition());
                }
                return false;
            }
            if (ev->type() == QEvent::TouchUpdate && repeatState && repeatState->active && repeatState->isTouch) {
                auto* te = static_cast<QTouchEvent*>(ev);
                QEventPoint const* matched = nullptr;
                for (auto const& pt : te->points()) {
                    if (pt.id() == repeatState->touchPointId) {
                        matched = &pt;
                        break;
                    }
                }
                if (!matched || matched->state() == QEventPoint::Released) {
                    stopRepeat(true);
                    return false;
                }
                double baseDrag = QGuiApplication::styleHints() ? static_cast<double>(QGuiApplication::styleHints()->startDragDistance()) : 10.0;
                double threshold = std::max(16.0, baseDrag);
                QPointF delta = matched->globalPosition() - repeatState->origin;
                if (outOfBounds(matched->position()) || std::hypot(delta.x(), delta.y()) > threshold) {
                    stopRepeat(false);
                }
                return false;
            }
            if (ev->type() == QEvent::TouchEnd && repeatState && repeatState->isTouch) {
                stopRepeat(true);
                return false;
            }
            if (ev->type() == QEvent::MouseButtonPress) {
                auto* me = static_cast<QMouseEvent*>(ev);
                if (!menuItems.empty() && me->button() == Qt::RightButton) {
                    QMenu nativeMenu;
                    PopulateMenu(&nativeMenu, c, menuItems);
                    nativeMenu.exec(QCursor::pos());
                    return true;
                }
                if (me->button() == Qt::LeftButton) {
                    if (dragState) {
                        ++dragState->suppressedGen;
                        dragState->suppressed = false;
                        dragState->armed = false;
                        if (me->source() == Qt::MouseEventNotSynthesized && canStartWindowDrag()) {
                            dragState->armed = true;
                            dragState->origin = me->globalPosition();
                        }
                    }
                    if (repeatState && !(repeatState->active && repeatState->isTouch)) {
                        bool synthTouch = (me->source() != Qt::MouseEventNotSynthesized);
                        armRepeat(synthTouch, -1, me->globalPosition());
                    }
                }
            }
            if (ev->type() == QEvent::MouseMove) {
                auto* me = static_cast<QMouseEvent*>(ev);
                if (dragState && dragState->armed) {
                    if (!(me->buttons() & Qt::LeftButton)) {
                        dragState->armed = false;
                    } else {
                        QPointF delta = me->globalPosition() - dragState->origin;
                        if (std::hypot(delta.x(), delta.y()) >= 4.0) {
                            dragState->armed = false;
                            if (canStartWindowDrag()) {
                                if (stopRepeat) stopRepeat(false);
                                dragState->suppressed = true;
                                uint64_t gen = ++dragState->suppressedGen;
                                if (weak) {
                                    QTimer::singleShot(0, weak.data(), [dragState, gen] {
                                        if (dragState->suppressedGen == gen) dragState->suppressed = false;
                                    });
                                    weak->ungrabMouse();
                                } else {
                                    QTimer::singleShot(0, [dragState, gen] {
                                        if (dragState->suppressedGen == gen) dragState->suppressed = false;
                                    });
                                }
                                if (!winAlive.expired() && c.win && !c.win->closed && c.win->window) {
                                    c.win->window->startSystemMove();
                                }
                                me->accept();
                                return true;
                            }
                        }
                    }
                }
                if (repeatState && repeatState->active && !(repeatState->isTouch && repeatState->touchPointId >= 0)) {
                    if (!(me->buttons() & Qt::LeftButton)) {
                        stopRepeat(true);
                    } else {
                        double baseDrag = QGuiApplication::styleHints() ? static_cast<double>(QGuiApplication::styleHints()->startDragDistance()) : 10.0;
                        double threshold = repeatState->isTouch ? std::max(16.0, baseDrag) : std::max(8.0, baseDrag);
                        QPointF delta = me->globalPosition() - repeatState->origin;
                        if (outOfBounds(me->position()) || std::hypot(delta.x(), delta.y()) > threshold) {
                            stopRepeat(false);
                        }
                    }
                }
            }
            if (ev->type() == QEvent::MouseButtonRelease) {
                auto* me = static_cast<QMouseEvent*>(ev);
                if (repeatState && me->button() == Qt::LeftButton) {
                    stopRepeat(true);
                }
                if (dragState) {
                    dragState->armed = false;
                    if (dragState->suppressed) {
                        uint64_t gen = dragState->suppressedGen;
                        if (weak) {
                            QTimer::singleShot(0, weak.data(), [dragState, gen] {
                                if (dragState->suppressedGen == gen) dragState->suppressed = false;
                            });
                        }
                    }
                }
            }
            if (ev->type() == QEvent::UngrabMouse || ev->type() == QEvent::TouchCancel || ev->type() == QEvent::FocusOut) {
                if (dragState) dragState->armed = false;
                if (stopRepeat) stopRepeat(true);
            }
            if (ev->type() == QEvent::KeyPress) {
                if (dragState) {
                    dragState->armed = false;
                    ++dragState->suppressedGen;
                    dragState->suppressed = false;
                }
                if (clearRepeatSuppressed) clearRepeatSuppressed();
            }
            return false;
        };
        btn->installEventFilter(filter);
    }

    p.Add(btn);

    if (props.id && *props.id) {
        Actions act;
        act.activate = invoke;
        act.focus = FocusOf(btn);
        if (props.pick) {
            Field pickField = *props.pick;
            act.setFile = [c, pickField, action = props.action](std::string const& url) {
                c.Write(pickField, Value::Text(url));
                if (action) action(c);
            };
            act.files = props.files;
        }
        Controls::Register(c, props.id, "button",
            [c, lbl = props.label] { return lbl ? lbl(c) : QString(); },
            [c, en = props.enabled] { return en ? R::Truthy(en(c)) : true; },
            std::move(act));
    }
}

void Button(Parent const& p, Ctx const& c, ButtonProps props) {
    BuildButtonCommon(p, c, props, nullptr);
}

void ContentButton(Parent const& p, Ctx const& c, ButtonProps props, Build children) {
    BuildButtonCommon(p, c, props, std::move(children));
}

void IconButton(Parent const& p, Ctx const& c, IconButtonProps props) {
    ButtonProps bp;
    bp.id = props.id;
    bp.label = nullptr;  // Icon only visually; label kept for tooltip/CLI
    bp.icon = props.icon;
    bp.role = props.role;
    bp.prominence = props.prominence ? props.prominence : "plain";
    bp.cursor = props.cursor;
    bp.enabled = props.enabled;
    bp.action = props.action;
    bp.style = props.style;
    bp.pick = props.pick;
    bp.save = props.save;
    bp.suggestedName = props.suggestedName;
    bp.files = props.files;
    bp.paste = props.paste;
    bp.shape = props.shape;
    bp.fill = props.fill;
    bp.iconSize = props.iconSize;
    bp.color = props.color;
    bp.menu = props.menu;
    bp.doubleTap = props.doubleTap;
    bp.repeat = props.repeat;
    bp.repeatDelay = props.repeatDelay;
    bp.repeatInterval = props.repeatInterval;
    BuildButtonCommon(p, c, bp, nullptr);
}

void TextInput(Parent const& p, Ctx const& c, TextInputProps props) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->fillWidth = true;
    col->gap = 4.0;

    if (!props.labelHidden && props.label) {
        TextProps tp;
        tp.content = props.label;
        tp.style = "caption";
        tp.emphasis = "secondary";
        Text(Parent::Of(col), c, std::move(tp));
    }

    static constexpr char const* kFallbackTfQml = R"QML(
import QtQuick
import QtQuick.Controls
TextField { }
)QML";

    QQuickItem* field = CreateQmlItem("qrc:/Bern/BernTextField.qml", kFallbackTfQml);
    if (!field) return;
    field->setProperty("bernFillW", true);
    bool multiline = props.kind && std::string_view(props.kind) == "multiline";
    bool password = props.kind && std::string_view(props.kind) == "password";
    field->setProperty("multiline", multiline);
    if (password) field->setProperty("echoMode", 2);  // TextInput.Password

    auto syncing = std::make_shared<bool>(false);
    QPointer<QQuickItem> weak(field);

    Reactive::Run([weak, syncing, c, props] {
        if (!weak) return;
        if (props.prompt) weak->setProperty("placeholderText", props.prompt(c));
        QString val = props.current ? R::Plain(props.current(c))
                                    : (props.field ? R::Plain(c.Read(*props.field)) : QString());
        if (!weak->property("editorActiveFocus").toBool() && weak->property("text").toString() != val) {
            *syncing = true;
            weak->setProperty("text", val);
            *syncing = false;
        }
    });

    auto onEdited = [syncing, c, props](QString const& next) {
        if (*syncing) return;
        if (props.change) {
            props.change(c, Value::Text(Utf8(next)));
        } else if (props.field) {
            c.Write(*props.field, Value::Text(Utf8(next)));
        }
    };

    if (field->metaObject()->indexOfSignal("textEditedByUser(QString)") >= 0) {
        ConnectQml(field, SIGNAL(textEditedByUser(QString)), field, onEdited);
    }
    if (props.submit && field->metaObject()->indexOfSignal("accepted()") >= 0) {
        ConnectQml(field, SIGNAL(accepted()), field, [c, sub = props.submit] { sub(c); });
    }

    Parent::Of(col).Add(field);
    p.Add(col);

    if (props.id && *props.id) {
        Actions act;
        act.edit = [weak, onEdited](std::string const& s) {
            QString qs = Wide(s);
            if (weak) weak->setProperty("text", qs);
            onEdited(qs);
        };
        if (props.submit) act.submit = [c, sub = props.submit] { sub(c); };
        act.value = [c, props]() -> std::optional<std::string> {
            QString v = props.current ? R::Plain(props.current(c))
                                      : (props.field ? R::Plain(c.Peek(*props.field)) : QString());
            return Utf8(v);
        };
        act.focus = [weak] {
            if (weak) {
                if (!QMetaObject::invokeMethod(weak, "focusEditor")) weak->forceActiveFocus();
            }
        };
        Controls::Register(c, props.id, "text_input",
            [c, lbl = props.label] { return lbl ? lbl(c) : QString(); },
            [] { return true; }, std::move(act));
    }
}

void NumberInput(Parent const& p, Ctx const& c, NumberInputProps props) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->gap = 4.0;
    if (!props.labelHidden && props.label) {
        TextProps tp;
        tp.content = props.label;
        tp.style = "caption";
        tp.emphasis = "secondary";
        Text(Parent::Of(col), c, std::move(tp));
    }

    auto* row = new BernBoxItem(BoxMode::Row);
    row->gap = 4.0;
    row->crossV = Align::Center;

    double stepVal = props.step.value_or(1.0);
    auto applyValue = [c, props](double raw) {
        if (props.min) raw = std::max(*props.min, raw);
        if (props.max) raw = std::min(*props.max, raw);
        Value v = props.precision == 0 ? Value::Int(std::llround(raw)) : Value::Float(raw);
        if (props.change) {
            props.change(c, v);
        } else if (props.field) {
            c.Write(*props.field, v);
            if (props.then) props.then(c);
        }
    };
    auto readValue = [c, props]() -> double {
        return props.current ? R::AsDouble(props.current(c))
                             : (props.field ? R::AsDouble(c.Read(*props.field)) : 0.0);
    };

    QQuickItem* decBtn = CreateQmlItem("qrc:/Bern/BernButton.qml", "import QtQuick; import QtQuick.Controls; Button { text: '-'; }");
    QQuickItem* edit = CreateQmlItem("qrc:/Bern/BernTextField.qml", "import QtQuick; import QtQuick.Controls; TextField { }");
    QQuickItem* incBtn = CreateQmlItem("qrc:/Bern/BernButton.qml", "import QtQuick; import QtQuick.Controls; Button { text: '+'; }");

    if (decBtn) {
        decBtn->setProperty("text", QStringLiteral("-"));
        decBtn->setProperty("bernFixedW", 30.0);
        ConnectQml(decBtn, SIGNAL(clicked()), decBtn, [readValue, applyValue, stepVal] {
            applyValue(readValue() - stepVal);
        });
        Parent::Of(row).Add(decBtn);
    }
    if (edit) {
        edit->setProperty("bernFixedW", 96.0);
        QPointer<QQuickItem> weakEdit(edit);
        Reactive::Run([weakEdit, c, props, readValue] {
            if (!weakEdit) return;
            double v = readValue();
            QString formatted = QString::number(v, 'f', props.precision);
            if (!weakEdit->property("editorActiveFocus").toBool()) {
                weakEdit->setProperty("text", formatted);
            }
            bool en = props.enabled ? R::Truthy(props.enabled(c)) : true;
            weakEdit->setEnabled(en);
        });
        ConnectQml(edit, SIGNAL(accepted()), edit, [weakEdit, applyValue] {
            if (!weakEdit) return;
            bool ok = false;
            double parsed = weakEdit->property("text").toString().toDouble(&ok);
            if (ok) applyValue(parsed);
        });
        Parent::Of(row).Add(edit);
    }
    if (incBtn) {
        incBtn->setProperty("text", QStringLiteral("+"));
        incBtn->setProperty("bernFixedW", 30.0);
        ConnectQml(incBtn, SIGNAL(clicked()), incBtn, [readValue, applyValue, stepVal] {
            applyValue(readValue() + stepVal);
        });
        Parent::Of(row).Add(incBtn);
    }

    Parent::Of(col).Add(row);
    p.Add(col);

    if (props.id && *props.id) {
        Actions act;
        act.setNumber = applyValue;
        act.value = [readValue, prec = props.precision]() -> std::optional<std::string> {
            return Utf8(QString::number(readValue(), 'f', prec));
        };
        act.focus = FocusOf(edit);
        Controls::Register(c, props.id, "number_input",
            [c, lbl = props.label] { return lbl ? lbl(c) : QString(); },
            [c, en = props.enabled] { return en ? R::Truthy(en(c)) : true; },
            std::move(act));
    }
}

// ---------------------------------------------------------------------------
// Search, SearchPalette, SearchItem

void Search(Parent const& p, Ctx const& c, SearchProps props, Build results) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->fillWidth = !props.width.has_value();
    if (props.width) col->fixedWidth = *props.width;
    col->gap = 4.0;

    QQuickItem* field = CreateQmlItem("qrc:/Bern/BernTextField.qml",
        "import QtQuick; import QtQuick.Controls; TextField { }");
    if (!field) return;
    field->setProperty("bernFillW", true);
    if (props.height) {
        field->setProperty("bernFixedH", *props.height);
        field->setImplicitHeight(*props.height);
    }

    auto syncing = std::make_shared<bool>(false);
    QPointer<QQuickItem> weakField(field);
    Reactive::Run([weakField, syncing, c, props] {
        if (!weakField) return;
        if (props.prompt) weakField->setProperty("placeholderText", props.prompt(c));
        if (props.field) {
            QString val = R::Plain(c.Read(*props.field));
            if (!weakField->property("editorActiveFocus").toBool() && weakField->property("text").toString() != val) {
                *syncing = true;
                weakField->setProperty("text", val);
                *syncing = false;
            }
        }
    });

    QObject* popup = nullptr;
    if (results) {
        popup = CreateQmlObject("qrc:/Bern/BernPopup.qml", nullptr, field);
        if (popup) {
            // Preserve default native popup surface (`hasCustomBg: false`) for crisp contrast.
            popup->setProperty("closeOnEscape", true);
            popup->setProperty("closeOnOutsideClick", true);
            QQuickItem* contentHost = qobject_cast<QQuickItem*>(popup->property("contentHost").value<QObject*>());
            if (contentHost) {
                auto* resCol = new BernBoxItem(BoxMode::Column, contentHost);
                resCol->gap = 2.0;
                resCol->padLeft = resCol->padRight = 6.0;
                resCol->padTop = resCol->padBottom = 6.0;
                resCol->fixedWidth = props.width.value_or(320.0);
                Parent rp = Parent::Of(resCol);
                rp.fillRows = true;
                results(rp, c.WithShell());
            }
        }
    }

    QPointer<QObject> weakPopup(popup);
    ConnectQml(field, SIGNAL(textEditedByUser(QString)), field, [syncing, c, props, weakField, weakPopup](QString const& next) {
        if (*syncing) return;
        if (props.field) c.Write(*props.field, Value::Text(Utf8(next)));
        if (weakPopup && weakField) {
            bool shouldOpen = !next.isEmpty() || props.suggest;
            if (shouldOpen) {
                PositionPopupRelativeTo(weakPopup, weakField, "below");
                QMetaObject::invokeMethod(weakPopup, "open");
            } else {
                QMetaObject::invokeMethod(weakPopup, "dismissProgrammatically");
            }
        }
    });
    if (props.submit) {
        ConnectQml(field, SIGNAL(accepted()), field, [c, sub = props.submit] { sub(c); });
    }

    Parent::Of(col).Add(field);
    p.Add(col);

    if (props.id && *props.id) {
        Actions act;
        act.edit = [weakField, c, props](std::string const& s) {
            if (weakField) weakField->setProperty("text", Wide(s));
            if (props.field) c.Write(*props.field, Value::Text(s));
        };
        if (props.submit) act.submit = [c, sub = props.submit] { sub(c); };
        act.focus = [weakField] {
            if (weakField && !QMetaObject::invokeMethod(weakField, "focusEditor")) weakField->forceActiveFocus();
        };
        Controls::Register(c, props.id, "search",
            [c, pr = props.prompt] { return pr ? pr(c) : QStringLiteral("Search"); },
            [] { return true; }, std::move(act));
    }
}

void SearchPalette(Parent const& p, Ctx const& c, SearchProps props, Build results) {
    QQuickItem* trigger = CreateQmlItem("qrc:/Bern/BernButton.qml",
        "import QtQuick; import QtQuick.Controls; Button { }");
    if (!trigger) return;
    trigger->setProperty("bernOwnWidth", true);

    QPointer<QQuickItem> weakTrig(trigger);
    Reactive::Run([weakTrig, c, props] {
        if (!weakTrig) return;
        if (!props.iconOnly && props.prompt) weakTrig->setProperty("text", props.prompt(c));
        QColor fg = ColorOf(c.win, IsDark(c.win), Paint("icon.primary"));
        weakTrig->setProperty("iconSource", IconUrl("magnifyingglass", fg, 16));
    });

    QObject* dlg = CreateQmlObject("qrc:/Bern/BernDialog.qml", nullptr, trigger);
    QPointer<QObject> weakDlg(dlg);
    QPointer<QQuickItem> paletteInput;
    if (dlg) {
        if (QQuickItem* overlayParent = (c.win && c.win->window) ? c.win->window->contentItem() : trigger) {
            dlg->setProperty("parent", QVariant::fromValue(static_cast<QObject*>(overlayParent)));
        }
        dlg->setProperty("closeOnEscape", true);
        dlg->setProperty("closeOnOutsideClick", true);
        dlg->setProperty("preferredWidth", props.width.value_or(520.0));
        dlg->setProperty("preferredHeight", props.height.value_or(380.0));
        QQuickItem* contentHost = qobject_cast<QQuickItem*>(dlg->property("contentHost").value<QObject*>());
        if (contentHost) {
            auto* col = new BernBoxItem(BoxMode::Column, contentHost);
            col->fillWidth = true;
            col->fillHeight = true;
            col->gap = 8.0;
            QPointer<QQuickItem> wh(contentHost);
            QPointer<BernBoxItem> wc(col);
            auto syncPalette = [wh, wc] {
                if (wh && wc) {
                    wc->setWidth(wh->width());
                    wc->setHeight(wh->height());
                }
            };
            auto syncPaletteImplicit = [wh, wc] {
                if (wh && wc) {
                    wh->setImplicitWidth(wc->implicitWidth());
                    wh->setImplicitHeight(wc->implicitHeight());
                }
            };
            QObject::connect(contentHost, &QQuickItem::widthChanged, contentHost, syncPalette);
            QObject::connect(contentHost, &QQuickItem::heightChanged, contentHost, syncPalette);
            QObject::connect(col, &QQuickItem::implicitWidthChanged, contentHost, syncPaletteImplicit);
            QObject::connect(col, &QQuickItem::implicitHeightChanged, contentHost, syncPaletteImplicit);
            QQuickItem* input = CreateQmlItem("qrc:/Bern/BernTextField.qml",
                "import QtQuick; import QtQuick.Controls; TextField { }");
            if (input) {
                input->setProperty("bernFillW", true);
                paletteInput = input;
                QPointer<QQuickItem> wi(input);
                Reactive::Run([wi, c, props] {
                    if (!wi) return;
                    if (props.panelPrompt) wi->setProperty("placeholderText", props.panelPrompt(c));
                    else if (props.prompt) wi->setProperty("placeholderText", props.prompt(c));
                });
                ConnectQml(input, SIGNAL(textEditedByUser(QString)), input, [c, props](QString const& s) {
                    if (props.field) c.Write(*props.field, Value::Text(Utf8(s)));
                });
                if (props.submit) {
                    ConnectQml(input, SIGNAL(accepted()), input, [c, sub = props.submit, weakDlg] {
                        sub(c);
                        if (weakDlg) QMetaObject::invokeMethod(weakDlg, "dismissProgrammatically");
                    });
                }
                Parent::Of(col).Add(input);
            }
            if (results) {
                ScrollView(Parent::Of(col), c.WithShell(), ScrollProps{}, [results](Parent const& sp, Ctx const& sc) {
                    auto* list = new BernBoxItem(BoxMode::Column);
                    list->fillWidth = true;
                    list->gap = 2.0;
                    sp.Add(list);
                    Parent rp = Parent::Of(list);
                    rp.fillRows = true;
                    results(rp, sc);
                });
            }
            syncPaletteImplicit();
            syncPalette();
        }
    }

    auto openPalette = [weakDlg, paletteInput] {
        if (weakDlg) {
            QMetaObject::invokeMethod(weakDlg, "open");
            if (paletteInput) QMetaObject::invokeMethod(paletteInput, "focusEditor");
        }
    };
    ConnectQml(trigger, SIGNAL(clicked()), trigger, openPalette);
    p.Add(trigger);

    if (props.id && *props.id) {
        Actions act;
        act.activate = openPalette;
        act.focus = openPalette;
        Controls::Register(c, props.id, "search_palette",
            [c, pr = props.prompt] { return pr ? pr(c) : QStringLiteral("Search"); },
            [] { return true; }, std::move(act));
    }
}

void SearchItem(Parent const& p, Ctx const& c, SearchItemProps props, Build children) {
    ButtonProps bp;
    bp.id = props.id;
    bp.label = props.label;
    bp.icon = props.icon;
    bp.prominence = "plain";
    bp.fill = true;
    bp.action = props.action;
    bp.pick = props.pick;
    bp.files = props.files;
    if (children) {
        ContentButton(p, c, std::move(bp), std::move(children));
    } else {
        ContentButton(p, c, std::move(bp), [props](Parent const& rp, Ctx const& rc) {
            auto* row = new BernBoxItem(BoxMode::Row);
            row->fillWidth = true;
            row->gap = 8.0;
            row->crossV = Align::Center;
            if (props.icon && *props.icon) {
                LabelProps lp;
                lp.icon = props.icon;
                lp.iconOnly = true;
                Label(Parent::Of(row), rc, std::move(lp));
            }
            auto* txtCol = new BernBoxItem(BoxMode::Column);
            txtCol->gap = 2.0;
            if (props.label) {
                TextProps tp;
                tp.content = props.label;
                Text(Parent::Of(txtCol), rc, std::move(tp));
            }
            if (props.detail) {
                TextProps dp;
                dp.content = props.detail;
                dp.style = "caption";
                dp.emphasis = "secondary";
                Text(Parent::Of(txtCol), rc, std::move(dp));
            }
            Parent::Of(row).Add(txtCol);
            Spacer(Parent::Of(row));
            if (props.hint) {
                TextProps hp;
                hp.content = props.hint;
                hp.style = "caption";
                hp.emphasis = "secondary";
                Text(Parent::Of(row), rc, std::move(hp));
            }
            rp.Add(row);
        });
    }
}

// ---------------------------------------------------------------------------
// Switch, Slider, ColorPicker, DatePicker, TimePicker, Picker, DynamicPicker, LanguagePicker

void Switch(Parent const& p, Ctx const& c, SwitchProps props) {
    bool isCheckbox = props.style && std::string_view(props.style) == "checkbox";
    char const* qrc = isCheckbox ? nullptr : "qrc:/Bern/BernSwitch.qml";
    char const* fb = isCheckbox ? "import QtQuick; import QtQuick.Controls; CheckBox { }"
                                : "import QtQuick; import QtQuick.Controls; Switch { }";

    QQuickItem* sw = CreateQmlItem(qrc, fb);
    if (!sw) return;

    auto readChecked = [c, props]() -> bool {
        return props.current ? R::Truthy(props.current(c))
                             : (props.field ? R::Truthy(c.Read(*props.field)) : false);
    };
    auto setChecked = [c, props](bool next) {
        if (props.change) {
            props.change(c, Value::Bool(next));
        } else if (props.field) {
            c.Write(*props.field, Value::Bool(next));
            if (props.then) props.then(c);
        }
    };

    auto syncing = std::make_shared<bool>(false);
    QPointer<QQuickItem> weak(sw);
    Reactive::Run([weak, syncing, c, props, readChecked] {
        if (!weak) return;
        if (!props.labelHidden && props.label) weak->setProperty("text", props.label(c));
        bool checked = readChecked();
        if (weak->property("checked").toBool() != checked) {
            *syncing = true;
            weak->setProperty("checked", checked);
            *syncing = false;
        }
        bool dark = IsDark(c);
        weak->setProperty("hasAccentColor", true);
        weak->setProperty("accentColor", ColorOf(c.win, dark, Paint("accent")));
        if (props.look && props.look->base.foreground) {
            weak->setProperty("hasKnobColor", true);
            weak->setProperty("knobColor", ColorOf(c.win, dark, *props.look->base.foreground));
        }
    });

    ConnectQml(sw, SIGNAL(toggled()), sw, [weak, syncing, setChecked] {
        if (!weak || *syncing) return;
        setChecked(weak->property("checked").toBool());
    });

    p.Add(sw);

    if (props.id && *props.id) {
        Actions act;
        act.setBool = setChecked;
        act.activate = [readChecked, setChecked] { setChecked(!readChecked()); };
        act.value = [readChecked]() -> std::optional<std::string> {
            return readChecked() ? std::string("true") : std::string("false");
        };
        act.focus = FocusOf(sw);
        Controls::Register(c, props.id, "switch",
            [c, lbl = props.label] { return lbl ? lbl(c) : QString(); },
            [] { return true; }, std::move(act));
    }
}

void Slider(Parent const& p, Ctx const& c, SliderProps props) {
    auto* wrap = new BernBoxItem(props.vertical ? BoxMode::Column : BoxMode::Column);
    if (!props.vertical) wrap->fillWidth = true;
    else wrap->fillHeight = true;
    wrap->gap = 4.0;

    if (!props.labelHidden && props.label) {
        TextProps tp;
        tp.content = props.label;
        tp.style = "caption";
        tp.emphasis = "secondary";
        Text(Parent::Of(wrap), c, std::move(tp));
    }

    auto* trackRow = new BernBoxItem(props.vertical ? BoxMode::Column : BoxMode::Row);
    trackRow->gap = 6.0;
    trackRow->crossV = Align::Center;
    trackRow->crossH = Align::Center;
    if (!props.vertical) trackRow->fillWidth = true;
    else trackRow->fillHeight = true;

    if (props.minIcon && *props.minIcon) {
        LabelProps lp;
        lp.icon = props.minIcon;
        lp.iconOnly = true;
        Label(Parent::Of(trackRow), c, std::move(lp));
    }

    QQuickItem* sl = CreateQmlItem("qrc:/Bern/BernSlider.qml",
        "import QtQuick; import QtQuick.Controls; Slider { }");
    if (!sl) return;
    sl->setProperty("orientation", props.vertical ? Qt::Vertical : Qt::Horizontal);
    sl->setProperty(props.vertical ? "bernFillH" : "bernFillW", true);
    sl->setProperty("from", props.min.value_or(0.0));
    sl->setProperty("to", props.max.value_or(1.0));
    if (props.step) sl->setProperty("stepSize", *props.step);
    sl->setProperty("live", props.continuous);

    auto readVal = [c, props]() -> double {
        return props.current ? R::AsDouble(props.current(c))
                             : (props.field ? R::AsDouble(c.Read(*props.field)) : 0.0);
    };
    auto commitVal = [c, props](double val, bool isFinal) {
        if (props.change) {
            if (props.continuous || isFinal) props.change(c, Value::Float(val));
        } else if (props.field) {
            c.Write(*props.field, Value::Float(val));
            if (isFinal && props.commit) props.commit(c);
        }
    };

    auto syncing = std::make_shared<bool>(false);
    QPointer<QQuickItem> weak(sl);
    Reactive::Run([weak, syncing, readVal, c] {
        if (!weak) return;
        bool dark = IsDark(c);
        weak->setProperty("hasAccentColor", true);
        weak->setProperty("accentColor", ColorOf(c.win, dark, Paint("accent")));
        if (weak->property("pressed").toBool()) return;
        double v = readVal();
        if (std::abs(weak->property("value").toDouble() - v) > 1e-6) {
            *syncing = true;
            weak->setProperty("value", v);
            *syncing = false;
        }
    });

    ConnectQml(sl, SIGNAL(moved()), sl, [weak, syncing, commitVal] {
        if (!weak || *syncing) return;
        commitVal(weak->property("value").toDouble(), false);
    });
    ConnectQml(sl, SIGNAL(pressedChanged()), sl, [weak, syncing, commitVal] {
        if (!weak || *syncing) return;
        if (!weak->property("pressed").toBool()) {
            commitVal(weak->property("value").toDouble(), true);
        }
    });

    if (props.hover && sl->metaObject()->indexOfSignal("hoveredValue(double,bool)") >= 0) {
        Field hf = *props.hover;
        ConnectQml(sl, SIGNAL(hoveredValue(double,bool)), sl, [c, hf](double v, bool h) {
            c.Write(hf, h ? Value::Some(Value::Float(v)) : Value::None());
        });
    }

    Parent::Of(trackRow).Add(sl);
    if (props.maxIcon && *props.maxIcon) {
        LabelProps lp;
        lp.icon = props.maxIcon;
        lp.iconOnly = true;
        Label(Parent::Of(trackRow), c, std::move(lp));
    }
    Parent::Of(wrap).Add(trackRow);
    p.Add(wrap);

    if (props.id && *props.id) {
        Actions act;
        act.setNumber = [commitVal](double v) { commitVal(v, true); };
        act.value = [readVal]() -> std::optional<std::string> {
            return R::Number(readVal());
        };
        act.focus = FocusOf(sl);
        Controls::Register(c, props.id, "slider",
            [c, lbl = props.label] { return lbl ? lbl(c) : QString(); },
            [] { return true; }, std::move(act));
    }
}

void ColorPicker(Parent const& p, Ctx const& c, ColorPickerProps props) {
    bool showLabel = !props.labelHidden && static_cast<bool>(props.label);
    BernBoxItem* row = nullptr;
    if (showLabel) {
        row = new BernBoxItem(BoxMode::Row);
        row->gap = 8.0;
        row->crossV = Align::Center;
        TextProps tp;
        tp.content = props.label;
        Text(Parent::Of(row), c, std::move(tp));
    }

    auto readValue = [c, props]() -> Value {
        if (props.current) return props.current(c);
        if (props.field) return c.Read(*props.field);
        return Value::Int(0x2F6FE4);
    };
    auto decodeColor = [](Value const& v) -> QColor {
        if (v.kind == Value::Kind::Int) {
            uint32_t rgb = static_cast<uint32_t>(v.i) & 0xFFFFFFu;
            return QColor((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF, 255);
        }
        if (v.kind == Value::Kind::Float) {
            uint32_t rgb = static_cast<uint32_t>(std::llround(v.f)) & 0xFFFFFFu;
            return QColor((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF, 255);
        }
        QString raw = R::Plain(v);
        QColor col(raw);
        if (col.isValid()) return col;
        bool ok = false;
        uint64_t num = raw.toULongLong(&ok);
        if (ok) {
            uint32_t rgb = static_cast<uint32_t>(num) & 0xFFFFFFu;
            return QColor((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF, 255);
        }
        return QColor(0x2F, 0x6F, 0xE4);
    };
    auto readColor = [readValue, decodeColor]() -> QColor {
        return decodeColor(readValue());
    };
    auto writeColor = [c, props, readValue](QColor const& col) {
        if (!col.isValid()) return;
        uint32_t rgb = (static_cast<uint32_t>(col.red()) << 16) |
                       (static_cast<uint32_t>(col.green()) << 8) |
                       static_cast<uint32_t>(col.blue());
        Value cur = readValue();
        Value out = (cur.kind == Value::Kind::Int)
                        ? Value::Int(static_cast<int64_t>(rgb))
                        : (cur.kind == Value::Kind::Float
                               ? Value::Float(static_cast<double>(rgb))
                               : Value::Text(Utf8(col.name(QColor::HexRgb))));
        if (props.change) props.change(c, out);
        else if (props.field) {
            c.Write(*props.field, out);
            if (props.commit) props.commit(c);
        }
    };

    QQuickItem* btn = CreateQmlItem("qrc:/Bern/BernButton.qml", "import QtQuick; import QtQuick.Controls; Button { }");
    if (!btn) return;
    double w = props.width > 0 ? props.width : 36.0;
    double h = props.height > 0 ? props.height : 26.0;
    btn->setProperty("bernFixedW", w);
    btn->setProperty("bernFixedH", h);
    btn->setImplicitWidth(w);
    btn->setImplicitHeight(h);
    btn->setProperty("padding", 0.0);
    btn->setProperty("leftPadding", 0.0);
    btn->setProperty("rightPadding", 0.0);
    btn->setProperty("topPadding", 0.0);
    btn->setProperty("bottomPadding", 0.0);
    btn->setProperty("hasCustomBg", true);
    btn->setProperty("borderWidth", 1.0);
    if (props.corner >= 0) btn->setProperty("cornerRadius", props.corner);

    QPointer<QQuickItem> weak(btn);
    Reactive::Run([weak, c, readColor] {
        if (!weak) return;
        weak->setProperty("bgColor", readColor());
        weak->setProperty("borderColor", ColorOf(c.win, IsDark(c.win), Paint("control.border")));
    });

    auto openDialog = [readColor, writeColor] {
        QColor chosen = QColorDialog::getColor(readColor(), nullptr);
        if (chosen.isValid()) writeColor(chosen);
    };
    ConnectQml(btn, SIGNAL(clicked()), btn, openDialog);

    if (row) {
        Parent::Of(row).Add(btn);
        p.Add(row);
    } else {
        p.Add(btn);
    }

    if (props.id && *props.id) {
        Actions act;
        act.activate = openDialog;
        act.edit = [writeColor](std::string const& s) { writeColor(QColor(Wide(s))); };
        act.value = [readColor]() -> std::optional<std::string> { return Utf8(readColor().name(QColor::HexRgb)); };
        Controls::Register(c, props.id, "color_picker",
            [c, lbl = props.label] { return lbl ? lbl(c) : QString(); },
            [] { return true; }, std::move(act));
    }
}

void DatePicker(Parent const& p, Ctx const& c, DatePickerProps props) {
    auto readDate = [c, props]() -> QDate {
        Value v = props.current ? props.current(c) : (props.field ? c.Read(*props.field) : Value::Unit());
        if (v.kind == Value::Kind::Record && v.Items().size() >= 3) {
            int y = static_cast<int>(R::AsDouble(v.Items()[0]));
            int m = static_cast<int>(R::AsDouble(v.Items()[1]));
            int d = static_cast<int>(R::AsDouble(v.Items()[2]));
            QDate qd(y, m, d);
            if (qd.isValid()) return qd;
        }
        QDate parsed = QDate::fromString(R::Plain(v), Qt::ISODate);
        return parsed.isValid() ? parsed : QDate::currentDate();
    };
    auto writeDate = [c, props](QDate const& qd) {
        if (!qd.isValid()) return;
        Value rec = Value::Record({Value::Int(qd.year()), Value::Int(qd.month()), Value::Int(qd.day())});
        if (props.change) props.change(c, rec);
        else if (props.field) {
            c.Write(*props.field, rec);
            if (props.then) props.then(c);
        }
    };

    TextInputProps tip;
    tip.id = props.id;
    tip.label = props.label;
    tip.labelHidden = props.labelHidden;
    tip.current = [readDate](Ctx const&) { return Value::Text(Utf8(readDate().toString(Qt::ISODate))); };
    tip.change = [writeDate](Ctx const&, Value const& v) {
        QDate parsed = QDate::fromString(Wide(v.Str()), Qt::ISODate);
        if (parsed.isValid()) writeDate(parsed);
    };
    tip.prompt = [](Ctx const&) { return QStringLiteral("YYYY-MM-DD"); };
    TextInput(p, c, std::move(tip));
}

void TimePicker(Parent const& p, Ctx const& c, TimePickerProps props) {
    auto readMinutes = [c, props]() -> int {
        Value v = props.current ? props.current(c) : (props.field ? c.Read(*props.field) : Value::Int(0));
        return std::clamp(static_cast<int>(std::lround(R::AsDouble(v))),
            static_cast<int>(props.min), static_cast<int>(props.max));
    };
    auto writeMinutes = [c, props](int mins) {
        mins = std::clamp(mins, static_cast<int>(props.min), static_cast<int>(props.max));
        Value v = Value::Int(mins);
        if (props.change) props.change(c, v);
        else if (props.field) {
            c.Write(*props.field, v);
            if (props.then) props.then(c);
        }
    };

    TextInputProps tip;
    tip.id = props.id;
    tip.label = props.label;
    tip.labelHidden = props.labelHidden;
    tip.current = [readMinutes](Ctx const&) {
        int m = readMinutes();
        return Value::Text(Utf8(QStringLiteral("%1:%2").arg(m / 60, 2, 10, QLatin1Char('0')).arg(m % 60, 2, 10, QLatin1Char('0'))));
    };
    tip.change = [writeMinutes](Ctx const&, Value const& v) {
        QStringList parts = Wide(v.Str()).split(QLatin1Char(':'));
        if (parts.size() == 2) {
            bool okH = false, okM = false;
            int hh = parts[0].toInt(&okH);
            int mm = parts[1].toInt(&okM);
            if (okH && okM && hh >= 0 && hh < 24 && mm >= 0 && mm < 60) {
                writeMinutes(hh * 60 + mm);
            }
        }
    };
    tip.prompt = [](Ctx const&) { return QStringLiteral("HH:MM"); };
    TextInput(p, c, std::move(tip));
}

void Picker(Parent const& p, Ctx const& c, PickerProps props) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->gap = 4.0;
    if (!props.labelHidden && props.label) {
        TextProps tp;
        tp.content = props.label;
        tp.style = "caption";
        tp.emphasis = "secondary";
        Text(Parent::Of(col), c, std::move(tp));
    }

    auto readTag = [c, props]() -> std::optional<uint32_t> {
        Value v = props.current ? props.current(c) : (props.field ? c.Read(*props.field) : Value::Unit());
        return R::Tag(v);
    };
    auto selectVariant = [c, props](uint32_t variant) {
        Value v = Value::Enum(variant);
        if (props.change) props.change(c, v);
        else if (props.field) {
            c.Write(*props.field, v);
            if (props.then) props.then(c);
        }
    };

    std::string_view style = props.style ? props.style : "dropdown";
    if (style == "segmented" || style == "chips") {
        bool isChips = (style == "chips");
        auto* host = new BernBoxItem(isChips ? BoxMode::Flow : BoxMode::Row);
        host->gap = isChips ? 6.0 : 2.0;
        if (isChips) {
            host->fillWidth = true;
            col->fillWidth = true;
        } else {
            // Segmented pickers size to their options' natural width (matching
            // GTK `linked` boxes and WinUI 3 segment groups) so placing one in
            // a horizontal toolbar row does not stretch it across the whole bar.
            col->setProperty("bernOwnWidth", true);
        }
        for (auto const& opt : props.options) {
            QQuickItem* btn = CreateQmlItem("qrc:/Bern/BernButton.qml",
                "import QtQuick; import QtQuick.Controls; Button { }");
            if (!btn) continue;
            if (isChips) {
                btn->setProperty("capsule", true);
            } else {
                btn->setProperty("cornerRadius", 5.0);
                btn->setProperty("leftPadding", 10.0);
                btn->setProperty("rightPadding", 10.0);
            }
            QPointer<QQuickItem> weakBtn(btn);
            Reactive::Run([weakBtn, c, opt, readTag, shape = props.shape, isSeg = !isChips] {
                if (!weakBtn) return;
                if (opt.label) weakBtn->setProperty("text", opt.label(c));
                bool isSel = readTag() == opt.value;
                weakBtn->setProperty("prominence", isSel ? QStringLiteral("primary") : (isSeg ? QStringLiteral("quiet") : QStringLiteral("standard")));
                ApplyControlShape(weakBtn, shape, c);
                if (!c.appearance.empty()) {
                    bool dark = IsDark(c);
                    bool differs = dark != IsDark(c.win);
                    if (differs && !isSel) {
                        weakBtn->setProperty("hasCustomFg", true);
                        weakBtn->setProperty("fgColor", ColorOf(c.win, dark, Paint("text.primary")));
                        if (!isSeg) {
                            weakBtn->setProperty("hasCustomBg", true);
                            weakBtn->setProperty("bgColor", ColorOf(c.win, dark, Paint("surface.raised")));
                            weakBtn->setProperty("borderColor", ColorOf(c.win, dark, Paint("control.border")));
                            weakBtn->setProperty("borderWidth", 1.0);
                        } else {
                            weakBtn->setProperty("hasCustomBg", false);
                            weakBtn->setProperty("borderWidth", 0.0);
                        }
                    } else {
                        weakBtn->setProperty("hasCustomFg", false);
                        weakBtn->setProperty("hasCustomBg", false);
                        weakBtn->setProperty("borderWidth", 0.0);
                    }
                }
            });
            ConnectQml(btn, SIGNAL(clicked()), btn, [selectVariant, v = opt.value] { selectVariant(v); });
            Parent::Of(host).Add(btn);
        }
        Parent::Of(col).Add(host);
    } else {
        QQuickItem* combo = CreateQmlItem("qrc:/Bern/BernComboBox.qml",
            "import QtQuick; import QtQuick.Controls; ComboBox { }");
        if (combo) {
            QPointer<QQuickItem> weak(combo);
            Reactive::Run([weak, c, props, readTag] {
                if (!weak) return;
                QStringList labels;
                int selIdx = -1;
                auto tag = readTag();
                for (size_t i = 0; i < props.options.size(); ++i) {
                    labels.push_back(props.options[i].label ? props.options[i].label(c) : Wide(props.options[i].name));
                    if (tag && *tag == props.options[i].value) selIdx = static_cast<int>(i);
                }
                weak->setProperty("model", labels);
                if (props.prompt) weak->setProperty("placeholderText", props.prompt(c));
                if (selIdx >= 0) weak->setProperty("currentIndex", selIdx);
                ApplyControlShape(weak, props.shape, c);
            });
            auto onAct = [selectVariant, options = props.options](int idx) {
                if (idx >= 0 && static_cast<size_t>(idx) < options.size()) {
                    selectVariant(options[static_cast<size_t>(idx)].value);
                }
            };
            if (combo->metaObject()->indexOfSignal("activatedIndex(int)") >= 0) {
                ConnectQml(combo, SIGNAL(activatedIndex(int)), combo, onAct);
            } else {
                ConnectQml(combo, SIGNAL(activated(int)), combo, onAct);
            }
            Parent::Of(col).Add(combo);
        }
    }

    p.Add(col);

    if (props.id && *props.id) {
        Actions act;
        act.select = [selectVariant, options = props.options, c](std::string const& opt) -> bool {
            for (auto const& o : options) {
                if (o.name == opt || (o.label && Utf8(o.label(c)) == opt)) {
                    selectVariant(o.value);
                    return true;
                }
            }
            return false;
        };
        act.value = [readTag, options = props.options]() -> std::optional<std::string> {
            auto tag = readTag();
            if (!tag) return std::nullopt;
            for (auto const& o : options) if (o.value == *tag) return std::string(o.name);
            return std::nullopt;
        };
        Controls::Register(c, props.id, "picker",
            [c, lbl = props.label] { return lbl ? lbl(c) : QString(); },
            [] { return true; }, std::move(act));
    }
}

void DynamicPicker(Parent const& p, Ctx const& c, DynamicPickerProps props) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->gap = 4.0;
    if (!props.labelHidden && props.label) {
        TextProps tp;
        tp.content = props.label;
        tp.style = "caption";
        tp.emphasis = "secondary";
        Text(Parent::Of(col), c, std::move(tp));
    }

    QQuickItem* combo = CreateQmlItem("qrc:/Bern/BernComboBox.qml",
        "import QtQuick; import QtQuick.Controls; ComboBox { }");
    if (!combo) return;

    auto cachedKeys = std::make_shared<std::vector<Value>>();
    auto cachedLabels = std::make_shared<std::vector<std::string>>();
    QPointer<QQuickItem> weak(combo);

    Reactive::Run([weak, cachedKeys, cachedLabels, c, props] {
        if (!weak) return;
        auto const& rows = R::AsList(props.items ? props.items(c) : Value::List({}));
        Value cur = props.current ? props.current(c) : (props.field ? c.Read(*props.field) : Value::Unit());
        QStringList labels;
        cachedKeys->clear();
        cachedLabels->clear();
        int selIdx = -1;
        for (size_t i = 0; i < rows.size(); ++i) {
            Value keyVal = R::At(rows[i], {props.keyField});
            Value lblVal = R::At(rows[i], {props.labelField});
            QString lbl = (props.labelEnum && *props.labelEnum)
                              ? Text::Display(lblVal, props.labelEnum)
                              : R::Plain(lblVal);
            cachedKeys->push_back(keyVal);
            cachedLabels->push_back(Utf8(lbl));
            labels.push_back(lbl);
            if (keyVal == cur) selIdx = static_cast<int>(i);
        }
        weak->setProperty("model", labels);
        if (props.prompt) weak->setProperty("placeholderText", props.prompt(c));
        if (selIdx >= 0) weak->setProperty("currentIndex", selIdx);
        ApplyControlShape(weak, props.shape, c);
    });

    auto choose = [cachedKeys, c, props](int idx) {
        if (idx < 0 || static_cast<size_t>(idx) >= cachedKeys->size()) return;
        Value v = (*cachedKeys)[static_cast<size_t>(idx)];
        if (props.change) props.change(c, v);
        else if (props.field) {
            c.Write(*props.field, v);
            if (props.then) props.then(c);
        }
    };
    if (combo->metaObject()->indexOfSignal("activatedIndex(int)") >= 0) {
        ConnectQml(combo, SIGNAL(activatedIndex(int)), combo, choose);
    } else {
        ConnectQml(combo, SIGNAL(activated(int)), combo, choose);
    }

    Parent::Of(col).Add(combo);
    p.Add(col);

    if (props.id && *props.id) {
        Actions act;
        act.select = [cachedKeys, cachedLabels, choose](std::string const& opt) -> bool {
            for (size_t i = 0; i < cachedKeys->size(); ++i) {
                if (R::KeyText((*cachedKeys)[i]) == opt || (*cachedLabels)[i] == opt) {
                    choose(static_cast<int>(i));
                    return true;
                }
            }
            return false;
        };
        Controls::Register(c, props.id, "picker",
            [c, lbl = props.label] { return lbl ? lbl(c) : QString(); },
            [] { return true; }, std::move(act));
    }
}

void LanguagePicker(Parent const& p, Ctx const& c, char const* id, Str label, bool labelHidden) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->gap = 4.0;
    if (!labelHidden && label) {
        TextProps tp;
        tp.content = label;
        tp.style = "caption";
        tp.emphasis = "secondary";
        Text(Parent::Of(col), c, std::move(tp));
    }

    QQuickItem* combo = CreateQmlItem("qrc:/Bern/BernComboBox.qml",
        "import QtQuick; import QtQuick.Controls; ComboBox { }");
    if (!combo) return;

    QPointer<QQuickItem> weak(combo);
    Reactive::Run([weak] {
        if (!weak) return;
        auto const& supported = Text::Supported();
        std::string cur = Text::Language();
        bool follow = Text::FollowsSystem();
        QStringList labels;
        labels.push_back(Text::Tr("bern.language.system"));
        int sel = follow ? 0 : -1;
        for (size_t i = 0; i < supported.size(); ++i) {
            labels.push_back(Text::Autonym(supported[i]));
            if (!follow && supported[i] == cur) sel = static_cast<int>(i + 1);
        }
        weak->setProperty("model", labels);
        if (sel >= 0) weak->setProperty("currentIndex", sel);
    });

    auto onPick = [](int idx) {
        auto const& supported = Text::Supported();
        if (idx == 0) Text::FollowSystem();
        else if (idx > 0 && static_cast<size_t>(idx - 1) < supported.size()) {
            Text::SetLanguage(supported[static_cast<size_t>(idx - 1)]);
        }
    };
    if (combo->metaObject()->indexOfSignal("activatedIndex(int)") >= 0) {
        ConnectQml(combo, SIGNAL(activatedIndex(int)), combo, onPick);
    } else {
        ConnectQml(combo, SIGNAL(activated(int)), combo, onPick);
    }

    Parent::Of(col).Add(combo);
    p.Add(col);

    if (id && *id) {
        Actions act;
        act.select = [](std::string const& tag) -> bool {
            if (tag == "system") { Text::FollowSystem(); return true; }
            return Text::SetLanguage(tag);
        };
        act.value = []() -> std::optional<std::string> { return Text::PeekLanguage(); };
        Controls::Register(c, id, "language_picker",
            [c, label] { return label ? label(c) : QStringLiteral("Language"); },
            [] { return true; }, std::move(act));
    }
}

// ---------------------------------------------------------------------------
// Feedback, Data & Overlay controls

void HideBernTooltip(QObject* tip);

namespace {
bool g_bernTooltipsEnabled = true;
QList<QPointer<QObject>> g_bernTooltips;

void PruneDeadBernTooltips() {
    g_bernTooltips.erase(
        std::remove_if(
            g_bernTooltips.begin(),
            g_bernTooltips.end(),
            [](QPointer<QObject> const& tip) { return tip.isNull(); }),
        g_bernTooltips.end());
}
}

bool BernTooltipsEnabled() {
    return g_bernTooltipsEnabled;
}

void SetBernTooltipsEnabled(bool enabled) {
    if (g_bernTooltipsEnabled == enabled) return;
    g_bernTooltipsEnabled = enabled;
    PruneDeadBernTooltips();
    if (!enabled) {
        for (QPointer<QObject> const& tip : g_bernTooltips) {
            if (tip) HideBernTooltip(tip);
        }
    }
}

QObject* CreateBernTooltip(QQuickItem* anchor) {
    PruneDeadBernTooltips();
    return CreateQmlObject("qrc:/Bern/BernToolTip.qml", nullptr, anchor);
}

void ShowBernTooltip(QObject* tip, QQuickItem* anchor, QString const& label, QString const& detail,
    QString const& keys, char const* placement, double delayMs) {
    if (!tip || !anchor) return;
    if (!g_bernTooltipsEnabled) {
        HideBernTooltip(tip);
        return;
    }
    PruneDeadBernTooltips();
    if (!g_bernTooltips.contains(tip)) g_bernTooltips.append(tip);
    if (label.isEmpty() && detail.isEmpty() && keys.isEmpty()) {
        HideBernTooltip(tip);
        return;
    }
    QQuickWindow* win = anchor->window();
    QQuickItem* parent = win ? win->contentItem() : nullptr;
    if (!parent) return;
    QObject* currentParent = tip->property("parent").value<QObject*>();
    if (currentParent != static_cast<QObject*>(parent)) {
        if (tip->property("opened").toBool()) {
            QMetaObject::invokeMethod(tip, "hideNow");
        }
        tip->setProperty("parent", QVariant::fromValue(static_cast<QObject*>(parent)));
    }
    tip->setProperty("labelText", label);
    tip->setProperty("detailText", detail);
    tip->setProperty("shortcutText", keys);
    tip->setProperty("anchorItem", QVariant::fromValue(anchor));
    tip->setProperty("placement", placement ? QString::fromUtf8(placement) : QStringLiteral("above"));
    tip->setProperty("showDelay", std::max(0.0, delayMs));
    QMetaObject::invokeMethod(tip, "present");
}

void HideBernTooltip(QObject* tip) {
    if (tip) QMetaObject::invokeMethod(tip, "hideNow");
}

void Tooltip(Parent const& p, Ctx const& c, TooltipProps props, Build children) {
    auto* wrap = new BernBoxItem(BoxMode::Layers);
    wrap->setAcceptHoverEvents(true);
    QObject* tip = CreateBernTooltip(wrap);

    QPointer<QObject> weakTip(tip);
    QPointer<BernBoxItem> weakWrap(wrap);
    if (tip) {
        auto* filter = new BernInteractionFilter(wrap);
        filter->handler = [weakTip, weakWrap, c, props](QObject*, QEvent* ev) -> bool {
            if (!weakTip || !weakWrap) return false;
            if (ev->type() == QEvent::HoverEnter) {
                QString text = props.content ? props.content(c) : QString();
                QString detail = props.detail ? props.detail(c) : QString();
                QString keys = props.boundKeys ? props.boundKeys(c) : (props.keys ? Wide(props.keys) : QString());
                double delay = props.detailDelay >= 0.0 ? props.detailDelay : 500.0;
                ShowBernTooltip(weakTip, weakWrap, text, detail, keys, props.placement, delay);
            } else if (ev->type() == QEvent::HoverLeave || ev->type() == QEvent::MouseButtonPress) {
                HideBernTooltip(weakTip);
            }
            return false;
        };
        wrap->installEventFilter(filter);
    }

    p.Add(wrap);
    if (children) children(p.Wrap(wrap), c.WithTooltip());
}

void Banner(Parent const& p, Ctx const& c, BannerProps props, Build actions) {
    QQuickItem* bg = CreateQmlItem(nullptr, "import QtQuick; Rectangle { radius: 8; border.width: 1; }");
    if (!bg) return;
    bg->setProperty("bernFillW", true);

    auto* row = new BernBoxItem(BoxMode::Row, bg);
    row->fillWidth = true;
    row->gap = 10.0;
    row->padLeft = row->padRight = 14.0;
    row->padTop = row->padBottom = 10.0;
    row->crossV = Align::Center;

    char const* role = "accent";
    if (props.severity) {
        std::string_view sv(props.severity);
        if (sv == "success") role = "status.success";
        else if (sv == "warning") role = "status.warning";
        else if (sv == "error" || sv == "critical") role = "status.error";
    }

    QPointer<QQuickItem> weakBg(bg);
    QPointer<BernBoxItem> weakRow(row);
    Reactive::Run([weakBg, c, role] {
        if (!weakBg) return;
        QColor tint = ColorOf(c.win, IsDark(c.win), Paint(role));
        QColor fill = tint;
        fill.setAlphaF(0.14);
        weakBg->setProperty("color", fill);
        QColor border = tint;
        border.setAlphaF(0.45);
        SetQmlProp(weakBg, "border.color", border);
    });

    if (props.icon && *props.icon) {
        LabelProps lp;
        lp.icon = props.icon;
        lp.iconOnly = true;
        lp.color = role;
        Label(Parent::Of(row), c, std::move(lp));
    }

    auto* txtCol = new BernBoxItem(BoxMode::Column);
    txtCol->fillWidth = true;
    txtCol->gap = 2.0;
    if (props.title) {
        TextProps tp;
        tp.content = props.title;
        tp.style = "headline";
        Text(Parent::Of(txtCol), c, std::move(tp));
    }
    if (props.content) {
        TextProps cp;
        cp.content = props.content;
        cp.style = "callout";
        Text(Parent::Of(txtCol), c, std::move(cp));
    }
    Parent::Of(row).Add(txtCol);

    if (actions) actions(Parent::Of(row), c);
    if (props.dismiss) {
        IconButtonProps ib;
        ib.icon = "xmark";
        ib.prominence = "plain";
        ib.action = props.dismiss;
        IconButton(Parent::Of(row), c, std::move(ib));
    }

    auto sync = [weakBg, weakRow] {
        if (!weakBg || !weakRow) return;
        if (weakBg->width() > 0.0) weakRow->setWidth(weakBg->width());
        weakBg->setImplicitHeight(weakRow->implicitHeight());
    };
    QObject::connect(bg, &QQuickItem::widthChanged, bg, sync);
    QObject::connect(row, &QQuickItem::implicitHeightChanged, bg, sync);

    p.Add(bg);
    sync();
}

void Disclosure(Parent const& p, Ctx const& c, DisclosureProps props, Build children) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->fillWidth = true;
    col->gap = 6.0;

    auto localOpen = std::make_shared<Cell<bool>>(false);
    auto isOpen = [c, props, localOpen]() -> bool {
        if (props.current) return R::Truthy(props.current(c));
        if (props.field) return R::Truthy(c.Read(*props.field));
        return localOpen->Get();
    };
    auto toggle = [c, props, localOpen, isOpen] {
        bool next = !isOpen();
        if (props.change) props.change(c, Value::Bool(next));
        else if (props.field) {
            c.Write(*props.field, Value::Bool(next));
            if (props.then) props.then(c);
        } else {
            localOpen->Set(next);
            if (props.then) props.then(c);
        }
    };

    ButtonProps bp;
    bp.id = props.id;
    bp.label = props.label;
    bp.icon = props.icon ? props.icon : "chevron.right";
    bp.prominence = "plain";
    bp.action = [toggle](Ctx const&) { toggle(); };
    Button(Parent::Of(col), c, std::move(bp));

    auto* body = new BernBoxItem(BoxMode::Column);
    body->fillWidth = true;
    body->padLeft = 18.0;
    Parent::Of(col).Add(body);

    PresentWhen(Parent::Of(body), c, [isOpen](Ctx const&) { return Value::Bool(isOpen()); }, std::move(children));
    p.Add(col);
}

void Alert(Parent const& p, Ctx const& c, AlertProps props) {
    auto* anchor = new BernBoxItem(BoxMode::Free);
    p.Add(anchor);

    QObject* dlg = CreateQmlObject("qrc:/Bern/BernDialog.qml", nullptr, anchor);
    if (!dlg) return;
    if (QQuickItem* overlayParent = (c.win && c.win->window) ? c.win->window->contentItem() : static_cast<QQuickItem*>(anchor)) {
        dlg->setProperty("parent", QVariant::fromValue(static_cast<QObject*>(overlayParent)));
    }
    dlg->setProperty("closeOnEscape", true);
    dlg->setProperty("closeOnOutsideClick", false);
    dlg->setProperty("preferredWidth", 420.0);

    QPointer<QObject> weakDlg(dlg);
    QQuickItem* contentHost = qobject_cast<QQuickItem*>(dlg->property("contentHost").value<QObject*>());
    if (contentHost) {
        auto* col = new BernBoxItem(BoxMode::Column, contentHost);
        col->fillWidth = true;
        col->gap = 12.0;
        col->padLeft = col->padRight = 16.0;
        col->padTop = col->padBottom = 14.0;
        QPointer<QQuickItem> wh(contentHost);
        QPointer<BernBoxItem> wc(col);
        auto syncAlert = [wh, wc] {
            if (wh && wc) {
                wc->setWidth(wh->width());
                wc->setHeight(std::max(wh->height(), wc->implicitHeight()));
            }
        };
        auto syncAlertImplicit = [wh, wc] {
            if (wh && wc) {
                wh->setImplicitWidth(wc->implicitWidth());
                wh->setImplicitHeight(wc->implicitHeight());
            }
        };
        QObject::connect(contentHost, &QQuickItem::widthChanged, contentHost, syncAlert);
        QObject::connect(contentHost, &QQuickItem::heightChanged, contentHost, syncAlert);
        QObject::connect(col, &QQuickItem::implicitWidthChanged, contentHost, syncAlertImplicit);
        QObject::connect(col, &QQuickItem::implicitHeightChanged, contentHost, syncAlertImplicit);
        if (props.title) {
            TextProps tp;
            tp.content = props.title;
            tp.style = "title3";
            Text(Parent::Of(col), c, std::move(tp));
        }
        if (props.message) {
            TextProps mp;
            mp.content = props.message;
            mp.style = "body";
            mp.emphasis = "secondary";
            Text(Parent::Of(col), c, std::move(mp));
        }
        auto* btnRow = new BernBoxItem(BoxMode::Row);
        btnRow->fillWidth = true;
        btnRow->gap = 8.0;
        Spacer(Parent::Of(btnRow));
        for (auto const& actDef : props.actions) {
            ButtonProps bp;
            bp.id = actDef.id;
            bp.label = actDef.label;
            bp.role = actDef.role;
            bp.enabled = actDef.enabled;
            bp.action = [actFn = actDef.action, weakDlg](Ctx const& ctx) {
                if (weakDlg) QMetaObject::invokeMethod(weakDlg, "dismissProgrammatically");
                if (actFn) actFn(ctx);
            };
            Button(Parent::Of(btnRow), c, std::move(bp));
        }
        Parent::Of(col).Add(btnRow);
        syncAlertImplicit();
        syncAlert();
    }

    if (props.dismiss && dlg->metaObject()->indexOfSignal("closedByUser()") >= 0) {
        ConnectQml(dlg, SIGNAL(closedByUser()), dlg, [c, dis = props.dismiss] { dis(c); });
    }
    QMetaObject::invokeMethod(dlg, "open", Qt::QueuedConnection);
}

void EmptyState(Parent const& p, Ctx const& c, EmptyStateProps props, Build actions) {
    auto* wrap = new BernBoxItem(BoxMode::Layers);
    wrap->fillWidth = true;
    wrap->fillHeight = true;
    wrap->crossH = Align::Center;
    wrap->crossV = Align::Center;

    auto* col = new BernBoxItem(BoxMode::Column);
    col->crossH = Align::Center;
    col->gap = 10.0;
    col->padLeft = col->padRight = 24.0;
    col->padTop = col->padBottom = 24.0;

    if (props.icon && *props.icon) {
        LabelProps lp;
        lp.icon = props.icon;
        lp.iconOnly = true;
        lp.fontSize = 36.0;
        lp.color = "icon.secondary";
        Label(Parent::Of(col), c, std::move(lp));
    }
    if (props.title) {
        TextProps tp;
        tp.content = props.title;
        tp.style = "title3";
        tp.align = "center";
        Text(Parent::Of(col), c, std::move(tp));
    }
    if (props.message) {
        TextProps mp;
        mp.content = props.message;
        mp.style = "callout";
        mp.emphasis = "secondary";
        mp.align = "center";
        Text(Parent::Of(col), c, std::move(mp));
    }
    if (actions) actions(Parent::Of(col), c);

    Parent::Of(wrap).Add(col);
    p.Add(wrap);
}

void Badge(Parent const& p, Ctx const& c, BadgeProps props) {
    auto* pill = new BernSurfaceItem();
    pill->setRadius(10.0);

    auto* row = new BernBoxItem(BoxMode::Row, pill);
    row->gap = 4.0;
    row->padLeft = row->padRight = 8.0;
    row->padTop = row->padBottom = 2.0;
    row->crossV = Align::Center;

    char const* role = "fill.subtle";
    if (props.tone) {
        std::string_view t(props.tone);
        if (t == "accent") role = "accent";
        else if (t == "success") role = "status.success";
        else if (t == "warning") role = "status.warning";
        else if (t == "error" || t == "destructive") role = "status.error";
    }

    if (props.icon && *props.icon) {
        LabelProps lp;
        lp.icon = props.icon;
        lp.iconOnly = true;
        lp.fontSize = 12.0;
        Label(Parent::Of(row), c, std::move(lp));
    }
    if (props.content) {
        TextProps tp;
        tp.content = props.content;
        tp.style = "caption";
        Text(Parent::Of(row), c, std::move(tp));
    }

    QPointer<BernSurfaceItem> weakPill(pill);
    QPointer<BernBoxItem> weakRow(row);
    Reactive::Run([weakPill, c, role] {
        if (!weakPill) return;
        QColor col = ColorOf(c.win, IsDark(c.win), Paint(role));
        if (std::string_view(role) != "fill.subtle") col.setAlphaF(0.2);
        weakPill->setColor(col);
    });
    auto sync = [weakPill, weakRow] {
        if (!weakPill || !weakRow) return;
        weakPill->setImplicitWidth(weakRow->implicitWidth());
        weakPill->setImplicitHeight(weakRow->implicitHeight());
        weakRow->setWidth(weakPill->width());
        weakRow->setHeight(weakPill->height());
    };
    QObject::connect(row, &QQuickItem::implicitWidthChanged, pill, sync);
    QObject::connect(row, &QQuickItem::implicitHeightChanged, pill, sync);

    p.Add(pill);
    sync();
}

void Avatar(Parent const& p, Ctx const& c, AvatarProps props) {
    QQuickItem* frame = CreateQmlItem(nullptr, "import QtQuick; Rectangle { clip: true; }");
    if (!frame) return;

    auto* host = new BernBoxItem(BoxMode::Layers, frame);
    host->fillWidth = true;
    host->fillHeight = true;
    host->crossH = Align::Center;
    host->crossV = Align::Center;

    if (props.source || props.url) {
        ImageProps ip;
        ip.source = props.source;
        ip.url = props.url;
        ip.fit = "cover";
        ip.covers = true;
        Image(Parent::Of(host), c, std::move(ip));
    } else if (props.label) {
        TextProps tp;
        tp.content = [lbl = props.label](Ctx const& ctx) {
            QString s = lbl(ctx).trimmed();
            return s.isEmpty() ? QStringLiteral("?") : s.left(1).toUpper();
        };
        tp.style = "headline";
        Text(Parent::Of(host), c, std::move(tp));
    }

    QPointer<QQuickItem> weakFrame(frame);
    QPointer<BernBoxItem> weakHost(host);
    Reactive::Run([weakFrame, weakHost, c, props] {
        if (!weakFrame || !weakHost) return;
        double sz = props.size.Given() ? props.size.Now(c) : 36.0;
        weakFrame->setProperty("bernFixedW", sz);
        weakFrame->setProperty("bernFixedH", sz);
        weakFrame->setImplicitWidth(sz);
        weakFrame->setImplicitHeight(sz);
        weakHost->setWidth(sz);
        weakHost->setHeight(sz);
        bool isCircle = !props.shape || std::string_view(props.shape) == "circle";
        weakFrame->setProperty("radius", isCircle ? sz * 0.5 : 8.0);
        weakFrame->setProperty("color", ColorOf(c.win, IsDark(c.win), Paint("fill.strong")));
    });

    p.Add(frame);
}

void Table(Parent const& p, Ctx const& c, TableProps props, std::vector<TableColumnDef> columns,
    std::vector<std::optional<MenuItemDef>> menu) {
    auto* root = new BernBoxItem(BoxMode::Column);
    root->fillWidth = true;
    root->fillHeight = true;
    root->gap = 0.0;

    // Header row
    auto* hdr = new BernBoxItem(BoxMode::Row);
    hdr->fillWidth = true;
    hdr->gap = 8.0;
    hdr->padLeft = hdr->padRight = 12.0;
    hdr->padTop = hdr->padBottom = 8.0;
    for (auto const& col : columns) {
        auto* cell = new BernBoxItem(BoxMode::Row);
        if (col.width) cell->fixedWidth = *col.width;
        else cell->fillWidth = true;
        if (col.sort) {
            ButtonProps bp;
            bp.prominence = "plain";
            bp.label = [col](Ctx const& ctx) {
                QString t = col.title ? col.title(ctx) : QString();
                if (col.sorted && R::Truthy(col.sorted(ctx))) {
                    bool desc = col.descending && R::Truthy(col.descending(ctx));
                    t += desc ? QStringLiteral(" ▼") : QStringLiteral(" ▲");
                }
                return t;
            };
            bp.action = col.sort;
            Button(Parent::Of(cell), c, std::move(bp));
        } else if (col.title) {
            TextProps tp;
            tp.content = col.title;
            tp.style = "caption";
            tp.emphasis = "secondary";
            Text(Parent::Of(cell), c, std::move(tp));
        }
        Parent::Of(hdr).Add(cell);
    }
    Parent::Of(root).Add(hdr);
    Divider(Parent::Of(root), c);

    // Scrollable viewport-virtualized rows with delegate pooling & frame-sliced creation.
    ScrollView(Parent::Of(root), c, ScrollProps{}, [props, columns, menu](Parent const& sp, Ctx const& sc) {
        auto* host = new BernBoxItem(BoxMode::Free);
        host->fillWidth = true;
        sp.Add(host);

        struct RowDelegate {
            int boundIndex = -1;
            std::string key;
            Cell<Value> value;
            QPointer<BernSurfaceItem> rowBg;
            QPointer<BernBoxItem> rowBox;
            std::unique_ptr<Scope> scope;
        };

        struct TableVirtState {
            QPointer<BernBoxItem> host;
            std::shared_ptr<ScrollInfo> scroll;
            std::vector<Value> items;
            std::vector<std::string> keys;
            std::unordered_map<int, std::shared_ptr<RowDelegate>> activeByIndex;
            std::vector<std::shared_ptr<RowDelegate>> freePool;
            std::deque<int> buildQueue;
            std::unordered_set<int> queuedSet;
            QPointer<QTimer> sliceTimer;
            QPointer<QTimer> hideTrimTimer;
            double rowHeight = 36.0;
            bool measuredRowH = false;
            int rangeStart = 0;
            int rangeEnd = -1;
            bool pageShown = true;
            bool firstBuildDone = false;
            bool disposed = false;
            TableProps props;
            std::vector<TableColumnDef> columns;
            std::vector<std::optional<MenuItemDef>> menu;
            Ctx ctx;
        };

        auto st = std::make_shared<TableVirtState>();
        st->host = host;
        st->scroll = sc.scroll;
        st->props = props;
        st->columns = columns;
        st->menu = menu;
        st->ctx = sc;

        auto destroyDelegate = [](std::shared_ptr<RowDelegate> const& d) {
            if (!d) return;
            std::vector<QPointer<QQuickItem>> items;
            if (d->rowBg) items.push_back(d->rowBg.data());
            DeferredDispose::Enqueue(std::move(d->scope), std::move(items));
        };

        auto positionDelegate = [st](RowDelegate& d, int idx) {
            if (!d.rowBg || !st->host) return;
            double w = st->host->width() > 0.0 ? st->host->width() : 640.0;
            double y = static_cast<double>(idx) * st->rowHeight;
            if (std::abs(d.rowBg->x()) >= 0.5) d.rowBg->setX(0.0);
            if (std::abs(d.rowBg->y() - y) >= 0.5) d.rowBg->setY(y);
            if (std::abs(d.rowBg->width() - w) >= 0.5) d.rowBg->setWidth(w);
            if (std::abs(d.rowBg->height() - st->rowHeight) >= 0.5) d.rowBg->setHeight(st->rowHeight);
            if (d.rowBox) {
                if (std::abs(d.rowBox->width() - w) >= 0.5) d.rowBox->setWidth(w);
                if (std::abs(d.rowBox->height() - st->rowHeight) >= 0.5) d.rowBox->setHeight(st->rowHeight);
            }
        };

        auto createDelegate = [st](int idx) -> std::shared_ptr<RowDelegate> {
            auto d = std::make_shared<RowDelegate>();
            d->boundIndex = idx;
            d->key = st->keys[static_cast<size_t>(idx)];
            d->value = Cell<Value>(st->items[static_cast<size_t>(idx)]);

            auto* rowBg = new BernSurfaceItem(st->host);
            rowBg->setColor(Qt::transparent);
            rowBg->setAcceptedMouseButtons(Qt::LeftButton | Qt::RightButton);
            d->rowBg = rowBg;

            auto* row = new BernBoxItem(BoxMode::Row, rowBg);
            row->fillWidth = true;
            row->gap = 8.0;
            row->padLeft = row->padRight = 12.0;
            row->padTop = row->padBottom = 6.0;
            row->crossV = Align::Center;
            d->rowBox = row;

            d->scope = std::make_unique<Scope>();
            auto valCell = d->value;
            std::weak_ptr<RowDelegate> weakDel(d);
            Ctx rc = st->ctx.WithLocal(st->props.variable ? st->props.variable : "item",
                                [valCell] { return valCell.Get(); })
                           .WithKey([weakDel] {
                               auto locked = weakDel.lock();
                               return locked ? locked->key : std::string();
                           });

            d->scope->Run([&] {
                for (auto const& col : st->columns) {
                    auto* cell = new BernBoxItem(BoxMode::Layers);
                    if (col.width) cell->fixedWidth = *col.width;
                    else cell->fillWidth = true;
                    if (col.cell) col.cell(Parent::Of(cell), rc);
                    Parent::Of(row).Add(cell);
                }

                QPointer<BernSurfaceItem> weakBg(rowBg);
                Reactive::Run([weakBg, rc, props = st->props] {
                    if (!weakBg || !props.selection) return;
                    Value rowVal = rc.Local(props.variable ? props.variable : "item");
                    Value rowKey = R::At(rowVal, {props.key});
                    auto const& selList = R::AsList(rc.Read(*props.selection));
                    bool isSel = std::any_of(selList.begin(), selList.end(), [&](Value const& v) { return v == rowKey; });
                    QColor col = isSel ? ColorOf(rc.win, IsDark(rc.win), Paint("selection.background")) : QColor(Qt::transparent);
                    if (isSel) col.setAlphaF(0.22);
                    weakBg->setColor(col);
                });
            });

            auto* filter = new BernInteractionFilter(rowBg);
            filter->handler = [rc, props = st->props, menu = st->menu](QObject*, QEvent* ev) -> bool {
                if (ev->type() == QEvent::MouseButtonPress) {
                    auto* me = static_cast<QMouseEvent*>(ev);
                    if (props.selection) {
                        Value rowVal = rc.Local(props.variable ? props.variable : "item");
                        Value rowKey = R::At(rowVal, {props.key});
                        rc.Write(*props.selection, Value::List({rowKey}));
                    }
                    if (me->button() == Qt::RightButton && !menu.empty()) {
                        QMenu nativeMenu;
                        PopulateMenu(&nativeMenu, rc, menu);
                        nativeMenu.exec(QCursor::pos());
                        return true;
                    }
                } else if (ev->type() == QEvent::MouseButtonDblClick && props.primary) {
                    props.primary(rc);
                    return true;
                }
                return false;
            };
            rowBg->installEventFilter(filter);
            return d;
        };

        auto updateExtent = [st] {
            if (!st->host || st->disposed) return;
            double totalH = static_cast<double>(st->items.size()) * st->rowHeight;
            double w = st->host->width() > 0.0 ? st->host->width() : 640.0;
            if (std::abs(st->host->implicitHeight() - totalH) >= 0.5) {
                st->host->setImplicitHeight(totalH);
            }
            if (std::abs(st->host->implicitWidth() - w) >= 0.5) {
                st->host->setImplicitWidth(w);
            }
            st->host->fixedHeight = totalH;
        };

        auto computeRange = [st]() -> std::pair<int, int> {
            int count = static_cast<int>(st->items.size());
            if (count <= 0 || !st->host) return {0, -1};
            double viewY = 0.0;
            double viewH = 600.0;
            if (QQuickItem* flick = ScrollFlickableOf(st->scroll)) {
                double cy = flick->property("contentY").toDouble();
                double fh = flick->height();
                if (fh > 0.0) viewH = fh;
                QQuickItem* contentItem = qobject_cast<QQuickItem*>(flick->property("contentItem").value<QObject*>());
                double originY = contentItem ? st->host->mapToItem(contentItem, QPointF(0.0, 0.0)).y() : st->host->y();
                viewY = cy - originY;
            }
            double bufTop = viewY - 0.15 * viewH;
            double bufBottom = viewY + 1.10 * viewH;
            int first = std::clamp(static_cast<int>(std::floor(bufTop / st->rowHeight)), 0, count - 1);
            int last = std::clamp(static_cast<int>(std::ceil(bufBottom / st->rowHeight)), first, count - 1);
            return {first, last};
        };

        auto pumpBuild = std::make_shared<std::function<void(bool)>>();
        auto syncViewport = std::make_shared<std::function<void()>>();

        *pumpBuild = [st, pumpBuild, createDelegate, positionDelegate, updateExtent](bool firstPass) {
            if (st->disposed || !st->host || !st->pageShown) return;
            double const startMs = MonotonicMillis();
            size_t const maxRows = firstPass ? static_cast<size_t>(8) : static_cast<size_t>(16);
            size_t built = 0;
            bool rowHChanged = false;

            while (!st->buildQueue.empty() && built < maxRows) {
                if (built > 0 && (MonotonicMillis() - startMs) >= 1.2) break;
                int idx = st->buildQueue.front();
                st->buildQueue.pop_front();
                st->queuedSet.erase(idx);
                if (idx < st->rangeStart || idx > st->rangeEnd || idx < 0 || static_cast<size_t>(idx) >= st->items.size()) {
                    continue;
                }
                if (st->activeByIndex.contains(idx)) continue;

                std::shared_ptr<RowDelegate> d;
                if (!st->freePool.empty()) {
                    d = std::move(st->freePool.back());
                    st->freePool.pop_back();
                    d->boundIndex = idx;
                    d->key = st->keys[static_cast<size_t>(idx)];
                    d->value.Set(st->items[static_cast<size_t>(idx)]);
                    if (d->rowBg) d->rowBg->setVisible(true);
                } else {
                    d = createDelegate(idx);
                    if (!st->measuredRowH && d->rowBox) {
                        d->rowBox->setWidth(st->host->width() > 0.0 ? st->host->width() : 640.0);
                        d->rowBox->LayoutNow();
                        double mh = std::max(28.0, d->rowBox->implicitHeight());
                        if (std::abs(mh - st->rowHeight) >= 1.0) {
                            st->rowHeight = mh;
                            rowHChanged = true;
                        }
                        st->measuredRowH = true;
                    }
                    ++built;
                }
                positionDelegate(*d, idx);
                st->activeByIndex.emplace(idx, std::move(d));
            }
            st->firstBuildDone = true;

            if (rowHChanged) {
                updateExtent();
                for (auto& [idx, d] : st->activeByIndex) {
                    if (d) positionDelegate(*d, idx);
                }
            }

            if (!st->buildQueue.empty() && st->host) {
                if (!st->sliceTimer) {
                    st->sliceTimer = new QTimer(st->host);
                    st->sliceTimer->setSingleShot(true);
                    QObject::connect(st->sliceTimer, &QTimer::timeout, st->host, [pumpBuild] { (*pumpBuild)(false); });
                }
                if (!st->sliceTimer->isActive()) st->sliceTimer->start(16);
            }
        };

        *syncViewport = [st, updateExtent, computeRange, positionDelegate, pumpBuild, destroyDelegate] {
            if (st->disposed || !st->host || !st->pageShown) return;
            updateExtent();
            auto [first, last] = computeRange();
            st->rangeStart = first;
            st->rangeEnd = last;

            // Recycle off-screen row delegates into freePool.
            for (auto it = st->activeByIndex.begin(); it != st->activeByIndex.end();) {
                if (it->first < first || it->first > last) {
                    auto d = std::move(it->second);
                    if (d && d->rowBg) d->rowBg->setVisible(false);
                    if (d) {
                        d->boundIndex = -1;
                        st->freePool.push_back(std::move(d));
                    }
                    it = st->activeByIndex.erase(it);
                } else {
                    ++it;
                }
            }

            st->buildQueue.clear();
            st->queuedSet.clear();
            if (last >= first) {
                for (int i = first; i <= last; ++i) {
                    if (auto it = st->activeByIndex.find(i); it != st->activeByIndex.end()) {
                        auto& d = it->second;
                        d->key = st->keys[static_cast<size_t>(i)];
                        d->value.Set(st->items[static_cast<size_t>(i)]);
                        if (d->rowBg) d->rowBg->setVisible(true);
                        positionDelegate(*d, i);
                    } else if (!st->freePool.empty()) {
                        // Reuse pooled delegate immediately with zero allocation.
                        auto d = std::move(st->freePool.back());
                        st->freePool.pop_back();
                        d->boundIndex = i;
                        d->key = st->keys[static_cast<size_t>(i)];
                        d->value.Set(st->items[static_cast<size_t>(i)]);
                        if (d->rowBg) d->rowBg->setVisible(true);
                        positionDelegate(*d, i);
                        st->activeByIndex.emplace(i, std::move(d));
                    } else if (st->queuedSet.insert(i).second) {
                        st->buildQueue.push_back(i);
                    }
                }
            }

            // Cap freePool to 12 recycled rows, deferring excess teardown.
            constexpr size_t kMaxFreeTableRows = 12;
            while (st->freePool.size() > kMaxFreeTableRows) {
                auto excess = std::move(st->freePool.back());
                st->freePool.pop_back();
                destroyDelegate(excess);
            }

            if (!st->buildQueue.empty()) {
                (*pumpBuild)(!st->firstBuildDone);
            }
        };

        host->onGeometry = [syncViewport](QRectF const&) { (*syncViewport)(); };
        WatchScrollViewport(sc.scroll, [syncViewport] { (*syncViewport)(); });

        Reactive::Run([st, syncViewport, destroyDelegate] {
            if (st->disposed || !st->host) return;
            bool shown = st->ctx.Shown();
            if (!shown) {
                st->pageShown = false;
                if (st->sliceTimer) st->sliceTimer->stop();
                if (!st->hideTrimTimer && st->host) {
                    st->hideTrimTimer = new QTimer(st->host);
                    st->hideTrimTimer->setSingleShot(true);
                    QObject::connect(st->hideTrimTimer, &QTimer::timeout, st->host, [st, destroyDelegate] {
                        if (st->disposed || st->pageShown) return;
                        for (auto& [_, d] : st->activeByIndex) destroyDelegate(d);
                        st->activeByIndex.clear();
                        for (auto& d : st->freePool) destroyDelegate(d);
                        st->freePool.clear();
                        st->buildQueue.clear();
                        st->queuedSet.clear();
                    });
                }
                if (st->hideTrimTimer) st->hideTrimTimer->start(180);
                return;
            }
            st->pageShown = true;
            if (st->hideTrimTimer) st->hideTrimTimer->stop();

            auto const& list = R::AsList(st->props.items ? st->props.items(st->ctx) : Value::List({}));
            st->items.clear();
            st->keys.clear();
            st->items.reserve(list.size());
            st->keys.reserve(list.size());
            for (auto const& row : list) {
                st->items.push_back(row);
                st->keys.push_back(R::KeyText(R::At(row, {st->props.key})));
            }
            (*syncViewport)();
        });

        Reactive::OnCleanup([st, destroyDelegate] {
            st->disposed = true;
            if (st->sliceTimer) st->sliceTimer->stop();
            if (st->hideTrimTimer) st->hideTrimTimer->stop();
            for (auto& [_, d] : st->activeByIndex) destroyDelegate(d);
            st->activeByIndex.clear();
            for (auto& d : st->freePool) destroyDelegate(d);
            st->freePool.clear();
            st->buildQueue.clear();
            st->queuedSet.clear();
        });
    });

    p.Add(root);
}

void TreeView(Parent const& p, Ctx const& c, TreeViewProps props, Build item) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->fillWidth = true;
    col->gap = 2.0;
    p.Add(col);

    Parent region = Parent::Of(col).Sub();
    auto innerScope = std::make_shared<std::unique_ptr<Scope>>();

    Reactive::Run([region, innerScope, c, props, item] {
        if (*innerScope) (*innerScope)->Dispose();
        region.Clear(true);
        *innerScope = std::make_unique<Scope>();
        auto const& rows = R::AsList(props.items ? props.items(c) : Value::List({}));

        std::unordered_set<std::string> expandedKeys;
        if (props.expanded) {
            for (auto const& ek : R::AsList(c.Read(*props.expanded))) {
                expandedKeys.insert(R::KeyText(ek));
            }
        }

        std::unordered_map<std::string, std::vector<Value>> byParent;
        std::vector<Value> roots;
        for (auto const& row : rows) {
            Value pVal = R::At(row, {props.parent});
            if (auto some = R::Some(pVal)) {
                byParent[R::KeyText(*some)].push_back(row);
            } else {
                roots.push_back(row);
            }
        }

        std::function<void(std::vector<Value> const&, int)> renderLevel = [&](std::vector<Value> const& list, int depth) {
            for (auto const& row : list) {
                Value kVal = R::At(row, {props.key});
                std::string k = R::KeyText(kVal);
                auto childIt = byParent.find(k);
                bool hasChildren = childIt != byParent.end() && !childIt->second.empty();
                bool isExpanded = expandedKeys.contains(k);

                auto* rowBox = new BernBoxItem(BoxMode::Row);
                rowBox->fillWidth = true;
                rowBox->padLeft = static_cast<double>(depth) * 18.0;
                rowBox->gap = 4.0;
                rowBox->crossV = Align::Center;

                if (hasChildren && props.expanded) {
                    IconButtonProps ib;
                    ib.icon = isExpanded ? "chevron.down" : "chevron.right";
                    ib.prominence = "plain";
                    Field expField = *props.expanded;
                    ib.action = [expField, kVal, k](Ctx const& ctx) {
                        Values cur = R::AsList(ctx.Peek(expField));
                        auto it = std::find_if(cur.begin(), cur.end(), [&](Value const& v) { return R::KeyText(v) == k; });
                        if (it != cur.end()) cur.erase(it);
                        else cur.push_back(kVal);
                        ctx.Write(expField, Value::List(std::move(cur)));
                    };
                    IconButton(Parent::Of(rowBox), c, std::move(ib));
                }

                Ctx rowCtx = c.WithLocal(props.variable ? props.variable : "item", [row] { return row; })
                                 .WithKey([k] { return k; });
                if (item) item(Parent::Of(rowBox), rowCtx);
                region.Add(rowBox);

                if (hasChildren && isExpanded) {
                    renderLevel(childIt->second, depth + 1);
                }
            }
        };

        (*innerScope)->Run([&] { renderLevel(roots, 0); });
    });

    Reactive::OnCleanup([innerScope] {
        if (*innerScope) (*innerScope)->Dispose();
    });
}

void Reorderable(Parent const& p, Ctx const& c, ReorderableProps props, Build item) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->fillWidth = true;
    col->gap = 4.0;
    p.Add(col);

    EachProps ep;
    ep.items = props.items;
    ep.key = props.key;
    ep.variable = props.variable;
    Each(Parent::Of(col), c, ep, [props, item](Parent const& rp, Ctx const& rc) {
        auto* row = new BernBoxItem(BoxMode::Row);
        row->fillWidth = true;
        row->gap = 6.0;
        row->crossV = Align::Center;

        // Focusable leading grip supporting Up/Down keyboard reordering.
        QQuickItem* grip = CreateQmlItem("qrc:/Bern/BernButton.qml",
            "import QtQuick; import QtQuick.Controls; Button { flat: true; }");
        if (grip) {
            grip->setProperty("prominence", QStringLiteral("quiet"));
            grip->setProperty("iconSource", IconUrl("line.3.horizontal", ColorOf(rc.win, IsDark(rc.win), Paint("icon.secondary")), 14));
            auto* filter = new BernInteractionFilter(grip);
            filter->handler = [rc, props](QObject*, QEvent* ev) -> bool {
                if (ev->type() != QEvent::KeyPress) return false;
                auto* ke = static_cast<QKeyEvent*>(ev);
                int delta = (ke->key() == Qt::Key_Up) ? -1 : (ke->key() == Qt::Key_Down ? 1 : 0);
                if (delta == 0) return false;
                auto const& rows = R::AsList(props.items ? props.items(rc) : Value::List({}));
                Value cur = rc.Local(props.variable ? props.variable : "item");
                std::string curKey = R::KeyText(R::At(cur, {props.key}));
                int idx = -1;
                for (size_t i = 0; i < rows.size(); ++i) {
                    if (R::KeyText(R::At(rows[i], {props.key})) == curKey) { idx = static_cast<int>(i); break; }
                }
                int target = idx + delta;
                if (idx >= 0 && target >= 0 && static_cast<size_t>(target) < rows.size()) {
                    rc.Write(props.from, Value::Int(idx));
                    rc.Write(props.to, Value::Int(target));
                    if (props.action) props.action(rc);
                    return true;
                }
                return false;
            };
            grip->installEventFilter(filter);
            Parent::Of(row).Add(grip);
        }

        if (item) item(Parent::Of(row), rc);
        rp.Add(row);
    });
}

void BottomSheet(Parent const& p, Ctx const& c, BottomSheetProps props, Build children) {
    auto* anchor = new BernBoxItem(BoxMode::Free);
    p.Add(anchor);

    QPointer<QQuickItem> prevFocus = (c.win && c.win->window) ? c.win->window->activeFocusItem() : nullptr;

    QObject* drawer = CreateQmlObject("qrc:/Bern/BernDrawer.qml", nullptr, anchor);
    if (!drawer) return;
    if (QQuickItem* overlayParent = (c.win && c.win->window) ? c.win->window->contentItem() : static_cast<QQuickItem*>(anchor)) {
        drawer->setProperty("parent", QVariant::fromValue(static_cast<QObject*>(overlayParent)));
    }
    drawer->setProperty("edge", Qt::BottomEdge);
    drawer->setProperty("dragIndicator", props.dragIndicator);
    if (props.detents) {
        std::string_view d(props.detents);
        QVariantList dets;
        if (d == "large") dets << 0.9;
        else if (d == "medium_large") dets << 0.5 << 0.9;
        else dets << 0.5;
        drawer->setProperty("detents", dets);
    }

    QQuickItem* contentHost = qobject_cast<QQuickItem*>(drawer->property("contentHost").value<QObject*>());
    if (contentHost) {
        auto* box = new BernBoxItem(BoxMode::Column, contentHost);
        box->fillWidth = true;
        box->fillHeight = true;
        box->padLeft = box->padRight = 16.0;
        box->padTop = box->padBottom = 12.0;
        if (children) children(Parent::Of(box), c.WithShell());
    }

    QPointer<QObject> weakDrawer(drawer);
    auto restoreFocus = [prevFocus] {
        if (prevFocus && prevFocus->isVisible() && prevFocus->isEnabled()) {
            prevFocus->forceActiveFocus();
        }
    };
    if (drawer->metaObject()->indexOfSignal("closedByUser()") >= 0) {
        ConnectQml(drawer, SIGNAL(closedByUser()), drawer, [c, dis = props.dismiss, restoreFocus] {
            if (dis) dis(c);
            restoreFocus();
        });
    }
    Reactive::OnCleanup([weakDrawer, restoreFocus] {
        if (weakDrawer) {
            if (weakDrawer->metaObject()->indexOfMethod("dismissProgrammatically()") >= 0) {
                QMetaObject::invokeMethod(weakDrawer, "dismissProgrammatically");
            } else {
                QMetaObject::invokeMethod(weakDrawer, "close");
            }
        }
        restoreFocus();
    });
    QMetaObject::invokeMethod(drawer, "open", Qt::QueuedConnection);
}

void Modal(Parent const& p, Ctx const& c, ModalProps props, Build children) {
    auto* anchor = new BernBoxItem(BoxMode::Free);
    p.Add(anchor);

    // Capture previously focused item to restore focus on close (`bern-regression-guard`).
    QPointer<QQuickItem> prevFocus = (c.win && c.win->window) ? c.win->window->activeFocusItem() : nullptr;

    QObject* dlg = CreateQmlObject("qrc:/Bern/BernDialog.qml", nullptr, anchor);
    if (!dlg) return;
    if (QQuickItem* overlayParent = (c.win && c.win->window) ? c.win->window->contentItem() : static_cast<QQuickItem*>(anchor)) {
        dlg->setProperty("parent", QVariant::fromValue(static_cast<QObject*>(overlayParent)));
    }
    dlg->setProperty("closeOnEscape", true);
    dlg->setProperty("closeOnOutsideClick", static_cast<bool>(props.dismiss));
    // `Modal` content manages its own surface and padding; outer dialog chrome
    // must not subtract 24px from declared `width`/`height` and cause overflow.
    dlg->setProperty("contentPadding", 0.0);

    QPointer<QObject> weakDlg(dlg);
    Reactive::Run([weakDlg, c, props] {
        if (!weakDlg) return;
        bool isCompact = c.win && c.win->size.Get() == "compact";
        weakDlg->setProperty("cover", props.cover && isCompact);
        if (props.width.Given()) weakDlg->setProperty("preferredWidth", props.width.Now(c));
        if (props.height.Given()) weakDlg->setProperty("preferredHeight", props.height.Now(c));
    });

    QQuickItem* contentHost = qobject_cast<QQuickItem*>(dlg->property("contentHost").value<QObject*>());
    if (contentHost) {
        auto* box = new BernBoxItem(BoxMode::Column, contentHost);
        box->fillWidth = true;
        box->fillHeight = true;
        QPointer<QQuickItem> wh(contentHost);
        QPointer<BernBoxItem> wb(box);
        auto sync = [wh, wb] {
            if (wh && wb) {
                wb->setWidth(wh->width());
                wb->setHeight(wh->height());
            }
        };
        auto syncImplicit = [wh, wb] {
            if (wh && wb) {
                wh->setImplicitWidth(wb->implicitWidth());
                wh->setImplicitHeight(wb->implicitHeight());
            }
        };
        QObject::connect(contentHost, &QQuickItem::widthChanged, contentHost, sync);
        QObject::connect(contentHost, &QQuickItem::heightChanged, contentHost, sync);
        QObject::connect(box, &QQuickItem::implicitWidthChanged, contentHost, syncImplicit);
        QObject::connect(box, &QQuickItem::implicitHeightChanged, contentHost, syncImplicit);
        if (children) children(Parent::Of(box), c.WithShell());
        syncImplicit();
        sync();
    }

    if (dlg->metaObject()->indexOfSignal("closedByUser()") >= 0) {
        ConnectQml(dlg, SIGNAL(closedByUser()), dlg, [c, dis = props.dismiss, prevFocus] {
            if (prevFocus) prevFocus->forceActiveFocus();
            if (dis) dis(c);
        });
    }
    Reactive::OnCleanup([weakDlg, prevFocus] {
        if (weakDlg) QMetaObject::invokeMethod(weakDlg, "dismissProgrammatically");
        if (prevFocus) prevFocus->forceActiveFocus();
    });
    QMetaObject::invokeMethod(dlg, "open", Qt::QueuedConnection);
}

void Refreshable(Parent const& p, Ctx const& c, RefreshableProps props, Build children) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->fillWidth = true;
    col->fillHeight = true;
    col->gap = 4.0;

    if (props.refreshing) {
        PresentWhen(Parent::Of(col), c, props.refreshing, [](Parent const& pp, Ctx const& pc) {
            Progress(pp, pc, ProgressProps{});
        });
    }
    if (children) children(Parent::Of(col), c);
    p.Add(col);

    if (props.id && *props.id && props.action) {
        Actions act;
        act.activate = [c, a = props.action] { a(c); };
        Controls::Register(c, props.id, "refreshable", [] { return QStringLiteral("Refresh"); },
            [] { return true; }, std::move(act));
    }
}

void PopoverButton(Parent const& p, Ctx const& c, PopoverButtonProps props, Build content) {
    QQuickItem* btn = CreateQmlItem("qrc:/Bern/BernButton.qml",
        "import QtQuick; import QtQuick.Controls; Button { }");
    if (!btn) return;
    btn->setProperty("bernOwnWidth", true);
    if (props.plain) btn->setProperty("prominence", QStringLiteral("quiet"));

    QObject* popup = CreateQmlObject("qrc:/Bern/BernPopup.qml", nullptr, btn);
    if (popup) {
        if (QQuickItem* overlayParent = (c.win && c.win->window) ? c.win->window->contentItem() : btn) {
            popup->setProperty("parent", QVariant::fromValue(static_cast<QObject*>(overlayParent)));
        }
    }
    // Keep default native Breeze/Fusion popup background (`hasCustomBg: false`)
    // so non-target popovers always preserve crisp text legibility (`bern-regression-guard`).

    auto localOpen = std::make_shared<Cell<bool>>(false);
    auto isOpen = [c, props, localOpen]() -> bool {
        if (props.current) return R::Truthy(props.current(c));
        if (props.presented) return R::Truthy(c.Read(*props.presented));
        return localOpen->Get();
    };
    auto setOpen = [c, props, localOpen](bool open) {
        if (props.change) props.change(c, Value::Bool(open));
        else if (props.presented) c.Write(*props.presented, Value::Bool(open));
        else localOpen->Set(open);
    };

    QPointer<QQuickItem> weakBtn(btn);
    QPointer<QObject> weakPopup(popup);
    auto contentScope = std::make_shared<std::unique_ptr<Scope>>();

    Reactive::Run([weakBtn, weakPopup, contentScope, c, props, isOpen, content] {
        if (!weakBtn) return;
        bool hasIcon = props.icon && *props.icon;
        if (!hasIcon && props.label) {
            weakBtn->setProperty("text", props.label(c));
        } else if (hasIcon) {
            weakBtn->setProperty("text", QString());
        }
        if (hasIcon) {
            bool dark = IsDark(c);
            QColor fg = (props.style && props.style->base.foreground)
                            ? ColorOf(c.win, dark, *props.style->base.foreground)
                            : ColorOf(c.win, dark, Paint("icon.primary"));
            int sz = static_cast<int>(std::lround(props.iconSize.value_or(16.0)));
            weakBtn->setProperty("iconPx", std::max(8, sz));
            weakBtn->setProperty("iconSource", IconUrl(props.icon, fg, sz));
        }
        ApplyControlShape(weakBtn, props.shape, c);
        if (props.style) {
            ApplyStyle(weakBtn, c, props.style);
        } else if (!c.appearance.empty()) {
            bool dark = IsDark(c);
            bool differs = dark != IsDark(c.win);
            if (differs) {
                weakBtn->setProperty("hasCustomFg", true);
                weakBtn->setProperty("fgColor", ColorOf(c.win, dark, Paint("text.primary")));
            } else {
                weakBtn->setProperty("hasCustomFg", false);
            }
            if (differs && !props.plain) {
                QColor bg = ColorOf(c.win, dark, Paint("surface.raised"));
                bg.setAlphaF(dark ? 0.78 : 0.92);
                weakBtn->setProperty("hasCustomBg", true);
                weakBtn->setProperty("bgColor", bg);
                weakBtn->setProperty("borderColor", ColorOf(c.win, dark, Paint("control.border")));
                weakBtn->setProperty("borderWidth", 1.0);
            } else {
                weakBtn->setProperty("hasCustomBg", false);
                weakBtn->setProperty("borderWidth", 0.0);
            }
        }

        bool open = isOpen();
        if (!weakPopup) return;
        if (open) {
            if (!c.appearance.empty() && IsDark(c) != IsDark(c.win)) {
                bool dark = IsDark(c);
                weakPopup->setProperty("hasCustomBg", true);
                weakPopup->setProperty("bgColor", ColorOf(c.win, dark, Paint("surface.raised")));
                weakPopup->setProperty("borderColor", ColorOf(c.win, dark, Paint("control.border")));
            } else if (!c.appearance.empty()) {
                weakPopup->setProperty("hasCustomBg", false);
            }
            QQuickItem* host = qobject_cast<QQuickItem*>(weakPopup->property("contentHost").value<QObject*>());
            if (host && !*contentScope && content) {
                *contentScope = std::make_unique<Scope>();
                auto* box = new BernBoxItem(BoxMode::Column, host);
                box->padLeft = box->padRight = 10.0;
                box->padTop = box->padBottom = 10.0;
                QPointer<QQuickItem> wh(host);
                QPointer<BernBoxItem> wb(box);
                auto syncPopupBox = [wh, wb, weakPopup, weakBtn, placement = props.placement] {
                    if (!wh || !wb) return;
                    double iw = wb->implicitWidth();
                    double ih = wb->implicitHeight();
                    if (weakBtn && weakBtn->window()) {
                        double maxW = std::max(120.0, static_cast<double>(weakBtn->window()->width()) - 16.0);
                        double maxH = std::max(80.0, static_cast<double>(weakBtn->window()->height()) - 16.0);
                        iw = std::min(iw, maxW);
                        ih = std::min(ih, maxH);
                    }
                    if (iw > 0.0 && std::abs(wb->width() - iw) >= 0.5) wb->setWidth(iw);
                    if (ih > 0.0 && std::abs(wb->height() - ih) >= 0.5) wb->setHeight(ih);
                    if (std::abs(wh->implicitWidth() - iw) >= 0.5) wh->setImplicitWidth(iw);
                    if (std::abs(wh->implicitHeight() - ih) >= 0.5) wh->setImplicitHeight(ih);
                    if (weakPopup && weakBtn) {
                        PositionPopupRelativeTo(weakPopup, weakBtn, placement);
                    }
                };
                (*contentScope)->Run([&] { content(Parent::Of(box), c.WithShell()); });
                QObject::connect(box, &QQuickItem::implicitWidthChanged, box, syncPopupBox);
                QObject::connect(box, &QQuickItem::implicitHeightChanged, box, syncPopupBox);
                box->LayoutNow();
                syncPopupBox();
            }
            PositionPopupRelativeTo(weakPopup, weakBtn, props.placement);
            QMetaObject::invokeMethod(weakPopup, "open");
        } else {
            QMetaObject::invokeMethod(weakPopup, "dismissProgrammatically");
            if (*contentScope) {
                (*contentScope)->Dispose();
                contentScope->reset();
            }
            if (QQuickItem* host = qobject_cast<QQuickItem*>(weakPopup->property("contentHost").value<QObject*>())) {
                for (QQuickItem* ch : host->childItems()) {
                    ch->setParentItem(nullptr);
                    ch->deleteLater();
                }
            }
        }
    });

    if (popup && popup->metaObject()->indexOfSignal("closedByUser()") >= 0) {
        ConnectQml(popup, SIGNAL(closedByUser()), popup, [setOpen, weakBtn] {
            setOpen(false);
            if (weakBtn) weakBtn->forceActiveFocus();
        });
    }
    ConnectQml(btn, SIGNAL(clicked()), btn, [isOpen, setOpen] { setOpen(!isOpen()); });

    Reactive::OnCleanup([contentScope] {
        if (*contentScope) (*contentScope)->Dispose();
    });

    p.Add(btn);

    if (props.id && *props.id) {
        Actions act;
        act.activate = [isOpen, setOpen] { setOpen(!isOpen()); };
        act.focus = FocusOf(btn);
        Controls::Register(c, props.id, "popover_button",
            [c, lbl = props.label] { return lbl ? lbl(c) : QString(); },
            [] { return true; }, std::move(act));
    }
}

void SplitButton(Parent const& p, Ctx const& c, SplitButtonProps props, Build content) {
    auto* row = new BernBoxItem(BoxMode::Row);
    row->gap = 2.0;
    row->crossV = Align::Center;

    SwitchProps sp;
    sp.id = props.id;
    sp.label = props.label;
    sp.field = props.field;
    sp.then = props.then;
    sp.current = props.current;
    sp.change = props.change;
    sp.icon = props.icon;
    sp.shape = props.shape;
    Switch(Parent::Of(row), c, std::move(sp));

    PopoverButtonProps pb;
    pb.label = props.more;
    pb.icon = "chevron.down";
    pb.shape = props.shape;
    PopoverButton(Parent::Of(row), c, std::move(pb), std::move(content));

    p.Add(row);
}

void PopulateMenu(QMenu* menu, Ctx const& ctx, std::vector<std::optional<MenuItemDef>> const& items,
    bool hideDisabled) {
    if (!menu) return;
    for (auto const& opt : items) {
        if (!opt) {
            menu->addSeparator();
            continue;
        }
        auto const& def = *opt;
        Ctx const& itemCtx = def.ctx ? *def.ctx : ctx;
        bool enabled = def.enabled ? R::Truthy(def.enabled(itemCtx)) : true;
        if (hideDisabled && !enabled) continue;
        QString label = def.label ? def.label(itemCtx) : QString();
        QAction* act = menu->addAction(label);
        act->setEnabled(enabled);
        if (def.checked) {
            act->setCheckable(true);
            act->setChecked(R::Truthy(def.checked(itemCtx)));
        }
        if (def.icon && *def.icon) {
            QColor fg = ColorOf(itemCtx.win, IsDark(itemCtx.win), Paint("icon.primary"));
            QImage img = RenderIconImage(def.icon, fg, 16);
            if (!img.isNull()) act->setIcon(QIcon(QPixmap::fromImage(img)));
        }
        if (def.boundShortcut) {
            act->setShortcut(ParseShortcut(def.boundShortcut(itemCtx)));
        } else if (def.shortcut && *def.shortcut) {
            act->setShortcut(ParseShortcut(Wide(def.shortcut)));
        }
        QObject::connect(act, &QAction::triggered, menu, [itemCtx, def] {
            if (def.paste) {
                QString clip = QGuiApplication::clipboard() ? QGuiApplication::clipboard()->text() : QString();
                itemCtx.Write(*def.paste, Value::Text(Utf8(clip)));
                if (def.action) def.action(itemCtx);
                return;
            }
            if (def.pick || def.save) {
                PickFileForField(itemCtx, def.pick, def.save, def.suggestedName, def.files, def.action);
                return;
            }
            if (def.action) def.action(itemCtx);
        });
    }
}

static bool MountMenuButton(Parent const& p, Ctx const& c, char const* id, Str const& label,
    char const* icon, MenuLook const& look, std::function<void(QPointer<QQuickItem>)> openWithBtn) {
    QQuickItem* btn = CreateQmlItem("qrc:/Bern/BernButton.qml",
        "import QtQuick; import QtQuick.Controls; Button { }");
    if (!btn) return false;
    btn->setProperty("bernOwnWidth", true);

    QPointer<QQuickItem> weakBtn(btn);
    Reactive::Run([weakBtn, c, label, icon, look] {
        if (!weakBtn) return;
        if (!look.iconOnly && label) weakBtn->setProperty("text", label(c));
        if (icon && *icon) {
            QColor fg = ColorOf(c.win, IsDark(c), Paint("icon.primary"));
            weakBtn->setProperty("iconSource", IconUrl(icon, fg, 16));
        }
        ApplyControlShape(weakBtn, look.shape, c);
        if (!c.appearance.empty() && IsDark(c) != IsDark(c.win)) {
            bool dark = IsDark(c);
            QColor bg = ColorOf(c.win, dark, Paint("surface.raised"));
            bg.setAlphaF(dark ? 0.78 : 0.92);
            weakBtn->setProperty("hasCustomBg", true);
            weakBtn->setProperty("bgColor", bg);
            weakBtn->setProperty("hasCustomFg", true);
            weakBtn->setProperty("fgColor", ColorOf(c.win, dark, Paint("text.primary")));
            weakBtn->setProperty("borderColor", ColorOf(c.win, dark, Paint("control.border")));
            weakBtn->setProperty("borderWidth", 1.0);
        } else if (!c.appearance.empty()) {
            weakBtn->setProperty("hasCustomBg", false);
            weakBtn->setProperty("hasCustomFg", false);
            weakBtn->setProperty("borderWidth", 0.0);
        }
    });

    auto openMenu = [weakBtn, openWithBtn = std::move(openWithBtn)] {
        if (openWithBtn) openWithBtn(weakBtn);
    };
    ConnectQml(btn, SIGNAL(clicked()), btn, openMenu);
    p.Add(btn);

    if (id && *id) {
        Actions act;
        act.activate = openMenu;
        act.focus = FocusOf(btn);
        Controls::Register(c, id, "menu", [c, label] { return label ? label(c) : QString(); },
            [] { return true; }, std::move(act));
    }
    return true;
}

void Menu(Parent const& p, Ctx const& c, char const* id, Str label, char const* icon,
    MenuLook look, std::vector<std::optional<MenuItemDef>> items) {
    bool mounted = MountMenuButton(p, c, id, label, icon, look,
        [c, items, hideDisabled = look.hideDisabled](QPointer<QQuickItem> weakBtn) {
            QMenu nativeMenu;
            PopulateMenu(&nativeMenu, c, items, hideDisabled);
            QPoint pos = QCursor::pos();
            if (weakBtn && weakBtn->window()) {
                QPointF scenePt = weakBtn->mapToScene(QPointF(0, weakBtn->height()));
                pos = weakBtn->window()->mapToGlobal(scenePt.toPoint());
            }
            nativeMenu.exec(pos);
            if (weakBtn) weakBtn->forceActiveFocus();
        });
    if (!mounted) return;

    // Register individual menu items for CLI `ui.activate`.
    for (auto const& opt : items) {
        if (!opt || !opt->id || !*opt->id) continue;
        auto def = *opt;
        Actions iact;
        iact.activate = [c, def] {
            if (def.action) def.action(c);
        };
        Controls::Register(c, def.id, "menu_item",
            [c, lbl = def.label] { return lbl ? lbl(c) : QString(); },
            [c, en = def.enabled] { return en ? R::Truthy(en(c)) : true; },
            std::move(iact));
    }
}

void Menu(Parent const& p, Ctx const& c, char const* id, Str label, char const* icon,
    MenuLook look, std::function<std::vector<std::optional<MenuItemDef>>(Ctx const&)> buildItems) {
    auto latestItems = std::make_shared<std::vector<std::optional<MenuItemDef>>>();
    bool mounted = MountMenuButton(p, c, id, label, icon, look,
        [c, latestItems, hideDisabled = look.hideDisabled](QPointer<QQuickItem> weakBtn) {
            QMenu nativeMenu;
            PopulateMenu(&nativeMenu, c, *latestItems, hideDisabled);
            QPoint pos = QCursor::pos();
            if (weakBtn && weakBtn->window()) {
                QPointF scenePt = weakBtn->mapToScene(QPointF(0, weakBtn->height()));
                pos = weakBtn->window()->mapToGlobal(scenePt.toPoint());
            }
            nativeMenu.exec(pos);
            if (weakBtn) weakBtn->forceActiveFocus();
        });
    if (!mounted) return;

    Reactive::OnCleanup([latestItems] { latestItems->clear(); });
    Reactive::Run([c, latestItems, buildItems = std::move(buildItems)] {
        auto items = buildItems ? buildItems(c) : std::vector<std::optional<MenuItemDef>>{};
        *latestItems = items;
        Reactive::Untrack([&] {
            for (auto const& opt : items) {
                if (!opt || !opt->id || !*opt->id) continue;
                auto def = *opt;
                Ctx itemCtx = def.ctx ? *def.ctx : c;
                Actions iact;
                iact.activate = [itemCtx, def] {
                    if (def.paste) {
                        QString clip = QGuiApplication::clipboard() ? QGuiApplication::clipboard()->text() : QString();
                        itemCtx.Write(*def.paste, Value::Text(Utf8(clip)));
                        if (def.action) def.action(itemCtx);
                        return;
                    }
                    if (def.pick || def.save) {
                        PickFileForField(itemCtx, def.pick, def.save, def.suggestedName, def.files, def.action);
                        return;
                    }
                    if (def.action) def.action(itemCtx);
                };
                Controls::Register(itemCtx, def.id, "menu_item",
                    [itemCtx, lbl = def.label] { return lbl ? lbl(itemCtx) : QString(); },
                    [itemCtx, en = def.enabled] { return en ? R::Truthy(en(itemCtx)) : true; },
                    std::move(iact));
                if (def.boundShortcut) {
                    Shortcut(itemCtx, def.boundShortcut, def.id, "activate");
                } else if (def.shortcut && *def.shortcut) {
                    Shortcut(itemCtx, def.shortcut, def.id, "activate");
                }
            }
        });
    });
}

// ---------------------------------------------------------------------------
// Events & System controls: Drop, Pinch, Swipe, ShortcutInput, PointerEvents,
// KeyShortcut, Timer, Watch, Shortcut, DefaultFocus, ScreenBrightness

void Drop(Parent const& p, Ctx const& c, DropProps props, Build children) {
    auto* area = new BernBoxItem(BoxMode::Layers);
    area->setFlag(QQuickItem::ItemAcceptsDrops, true);

    auto* filter = new BernInteractionFilter(area);
    filter->handler = [c, props](QObject*, QEvent* ev) -> bool {
        if (ev->type() == QEvent::DragEnter) {
            auto* de = static_cast<QDragEnterEvent*>(ev);
            if (de->mimeData() && de->mimeData()->hasUrls()) {
                for (QUrl const& u : de->mimeData()->urls()) {
                    std::string s = Utf8(u.toString());
                    if (Accepts(s, props.files)) {
                        de->acceptProposedAction();
                        if (props.over) c.Write(*props.over, Value::Bool(true));
                        return true;
                    }
                }
            }
        } else if (ev->type() == QEvent::DragLeave) {
            if (props.over) c.Write(*props.over, Value::Bool(false));
        } else if (ev->type() == QEvent::Drop) {
            auto* de = static_cast<QDropEvent*>(ev);
            if (props.over) c.Write(*props.over, Value::Bool(false));
            if (de->mimeData() && de->mimeData()->hasUrls()) {
                for (QUrl const& u : de->mimeData()->urls()) {
                    std::string s = Utf8(u.toString());
                    if (Accepts(s, props.files)) {
                        if (props.field) c.Write(*props.field, Value::Text(s));
                        if (props.opens) bern_files_opened(reinterpret_cast<uint8_t const*>(s.data()), s.size());
                        if (props.action) props.action(c);
                        de->acceptProposedAction();
                        return true;
                    }
                }
            }
        }
        return false;
    };
    area->installEventFilter(filter);
    p.Add(area);
    if (children) children(p.Wrap(area), c);

    if (props.id && *props.id) {
        Actions act;
        act.setFile = [c, props](std::string const& url) {
            if (props.field) c.Write(*props.field, Value::Text(url));
            if (props.opens) bern_files_opened(reinterpret_cast<uint8_t const*>(url.data()), url.size());
            if (props.action) props.action(c);
        };
        act.files = props.files;
        Controls::Register(c, props.id, "drop",
            [c, lbl = props.label] { return lbl ? lbl(c) : QStringLiteral("Drop"); },
            [] { return true; }, std::move(act));
    }
}

void Pinch(Parent const& p, Ctx const& c, GestureProps props, Build children) {
    auto* wrap = new BernBoxItem(BoxMode::Layers);
    auto* filter = new BernInteractionFilter(wrap);
    filter->handler = [c, props](QObject*, QEvent* ev) -> bool {
        if (ev->type() == QEvent::Wheel) {
            auto* we = static_cast<QWheelEvent*>(ev);
            if (we->modifiers() & Qt::ControlModifier) {
                double cur = props.field ? R::AsDouble(c.Peek(*props.field)) : 1.0;
                double next = std::clamp(cur * (we->angleDelta().y() > 0 ? 1.1 : 0.9), props.min, props.max);
                if (props.field) c.Write(*props.field, Value::Float(next));
                if (props.action) props.action(c);
                we->accept();
                return true;
            }
        }
        return false;
    };
    wrap->installEventFilter(filter);
    p.Add(wrap);
    if (children) children(p.Wrap(wrap), c);
}

void Swipe(Parent const& p, Ctx const& c, GestureProps props, Build children) {
    auto* wrap = new BernBoxItem(BoxMode::Layers);
    wrap->setAcceptedMouseButtons(Qt::LeftButton);

    double low = props.min;
    double high = props.max;
    bool vert = !props.axis || std::string_view(props.axis) == "vertical";
    double reach = std::max(1.0, props.distance.value_or(300.0));
    bool track = props.track;

    struct SwipeState {
        bool down = false;
        bool moving = false;
        bool denied = false;
        QPointF startPos;
        double startVal = 0.0;
        double lastVal = 0.0;
    };
    auto state = std::make_shared<SwipeState>();
    auto live = std::make_shared<bool>(true);
    QPointer<BernBoxItem> weakWrap(wrap);

    auto setActive = [c, field = props.active](bool on) {
        if (field) c.Write(*field, Value::Bool(on));
    };
    auto setVal = [c, field = props.field, low, high](double v) {
        if (field) c.Write(*field, Value::Float(std::clamp(v, low, high)));
    };
    auto trackValue = [vert, low, high](double px, double py, double w, double h) -> double {
        double span = vert ? h : w;
        double frac = 0.0;
        if (span > 0.0) {
            frac = vert ? (1.0 - py / span) : (px / span);
            frac = std::clamp(frac, 0.0, 1.0);
        }
        return std::clamp(low + frac * (high - low), low, high);
    };

    auto cancel = [state, setActive, weakWrap] {
        bool wasActive = state->moving;
        state->down = false;
        state->moving = false;
        state->denied = false;
        if (weakWrap) weakWrap->setKeepMouseGrab(false);
        if (wasActive) setActive(false);
    };

    // Keep `active = false` cleanly initialized and reset if disposed mid-drag.
    setActive(false);
    Reactive::OnCleanup([live, cancel] {
        *live = false;
        cancel();
    });

    auto finish = [c, props, state, live, setActive, weakWrap](bool commitMove) {
        // End recognition before running callbacks so re-entrant ungrab/focus
        // events cannot fire a duplicate commit; keep `active = false` in the
        // destructor so synchronous Watches do not overwrite the draft first.
        state->down = false;
        state->moving = false;
        state->denied = false;
        if (weakWrap) weakWrap->setKeepMouseGrab(false);
        struct Cleanup {
            std::function<void(bool)> active;
            ~Cleanup() noexcept(false) { active(false); }
        } cleanup{setActive};

        if (commitMove && *live) {
            if (!props.continuous && props.action) props.action(c);
            if (*live && props.onCommit) props.onCommit(c);
        }
    };

    auto* filter = new BernInteractionFilter(wrap);
    filter->handler = [c, props, state, live, weakWrap, vert, reach, track, low, high,
                          setActive, setVal, trackValue, cancel, finish](QObject*, QEvent* ev) -> bool {
        if (!*live || !weakWrap) return false;
        if (ev->type() == QEvent::MouseButtonPress) {
            auto* me = static_cast<QMouseEvent*>(ev);
            if (me->button() != Qt::LeftButton) return false;
            QPointF pos = me->position();
            if (track) {
                double v = trackValue(pos.x(), pos.y(), weakWrap->width(), weakWrap->height());
                state->down = true;
                state->moving = true;
                state->denied = false;
                state->startPos = pos;
                state->startVal = v;
                state->lastVal = v;
                weakWrap->setKeepMouseGrab(true);
                me->accept();
                setActive(true);
                if (*live) {
                    setVal(v);
                    if (props.continuous && *live && props.action) props.action(c);
                }
                return true;
            }
            state->down = true;
            state->moving = false;
            state->denied = false;
            state->startPos = pos;
            state->startVal = props.field ? R::AsDouble(c.Peek(*props.field)) : low;
            state->lastVal = state->startVal;
            me->accept();
            return true;
        }
        if (ev->type() == QEvent::MouseMove && state->down) {
            auto* me = static_cast<QMouseEvent*>(ev);
            QPointF pos = me->position();
            if (track) {
                double v = trackValue(pos.x(), pos.y(), weakWrap->width(), weakWrap->height());
                me->accept();
                if (v != state->lastVal && *live) {
                    state->lastVal = v;
                    setVal(v);
                    if (props.continuous && *live && props.action) props.action(c);
                }
                return true;
            }
            if (state->denied) return false;
            double along = vert ? (state->startPos.y() - pos.y()) : (pos.x() - state->startPos.x());
            double across = vert ? (pos.x() - state->startPos.x()) : (pos.y() - state->startPos.y());
            constexpr double kThreshold = 4.0;
            if (!state->moving) {
                if (std::abs(across) > kThreshold && std::abs(across) > std::abs(along)) {
                    state->denied = true;
                    return false;
                }
                if (std::abs(along) <= kThreshold || std::abs(along) <= std::abs(across)) {
                    return true;
                }
                state->moving = true;
                weakWrap->setKeepMouseGrab(true);
                setActive(true);
            }
            double v = std::clamp(state->startVal + (along / reach) * (high - low), low, high);
            me->accept();
            if (v != state->lastVal && *live) {
                state->lastVal = v;
                setVal(v);
                if (props.continuous && *live && props.action) props.action(c);
            }
            return true;
        }
        if (ev->type() == QEvent::MouseButtonRelease && state->down) {
            auto* me = static_cast<QMouseEvent*>(ev);
            if (me->button() != Qt::LeftButton) return false;
            QPointF pos = me->position();
            if (state->moving) {
                double v = state->lastVal;
                if (track) {
                    v = trackValue(pos.x(), pos.y(), weakWrap->width(), weakWrap->height());
                } else {
                    double along = vert ? (state->startPos.y() - pos.y()) : (pos.x() - state->startPos.x());
                    v = std::clamp(state->startVal + (along / reach) * (high - low), low, high);
                }
                if (v != state->lastVal && *live) {
                    state->lastVal = v;
                    setVal(v);
                    if (props.continuous && *live && props.action) props.action(c);
                }
            }
            bool moved = state->moving;
            me->accept();
            finish(moved);
            return true;
        }
        if (ev->type() == QEvent::UngrabMouse && state->down) {
            cancel();
            return false;
        }
        return false;
    };
    wrap->installEventFilter(filter);
    p.Add(wrap);
    if (children) children(p.Wrap(wrap), c);

    if (props.id && *props.id && props.field) {
        Field field = *props.field;
        Actions act;
        act.setNumber = [c, props, low, high, setActive, setVal](double v) {
            struct Cleanup {
                std::function<void(bool)> active;
                ~Cleanup() noexcept(false) { active(false); }
            } cleanup{setActive};
            setActive(true);
            setVal(std::clamp(v, low, high));
            if (props.action) props.action(c);
            if (props.onCommit) props.onCommit(c);
        };
        act.value = [c, field]() -> std::optional<std::string> {
            return R::Number(R::AsDouble(c.Peek(field)));
        };
        Controls::Register(c, props.id, "swipe",
            [c, lbl = props.label] { return lbl ? lbl(c) : QString(); },
            [] { return true; }, std::move(act));
    }
}

void ShortcutInput(Parent const& p, Ctx const& c, ShortcutInputProps props) {
    auto* row = new BernBoxItem(BoxMode::Row);
    row->gap = 8.0;
    row->crossV = Align::Center;
    if (!props.labelHidden && props.label) {
        TextProps tp;
        tp.content = props.label;
        Text(Parent::Of(row), c, std::move(tp));
    }

    QQuickItem* btn = CreateQmlItem("qrc:/Bern/BernButton.qml",
        "import QtQuick; import QtQuick.Controls; Button { }");
    if (!btn) return;
    auto recording = std::make_shared<Cell<bool>>(false);
    QPointer<QQuickItem> weakBtn(btn);

    static int g_shortcutRecordingCount = 0;
    Win* ownerWin = c.win;
    auto activeFlag = std::make_shared<bool>(false);
    auto setRecording = [recording, ownerWin, activeFlag](bool active) {
        recording->Set(active);
        if (*activeFlag != active) {
            *activeFlag = active;
            if (active) {
                if (++g_shortcutRecordingCount == 1) {
                    bern_global_shortcut_set_suspended(1);
                }
            } else if (g_shortcutRecordingCount > 0 && --g_shortcutRecordingCount == 0) {
                bern_global_shortcut_set_suspended(0);
            }
        }
        if (ownerWin && !ownerWin->closed) ownerWin->recordingShortcut = (g_shortcutRecordingCount > 0);
    };

    Reactive::Run([weakBtn, recording, c, props, setRecording] {
        if (!weakBtn) return;
        bool rec = recording->Get();
        QString cur = props.current ? R::Plain(props.current(c)) : QString();
        if (rec) {
            weakBtn->setProperty("text", props.prompt ? props.prompt(c) : QStringLiteral("Press shortcut..."));
            weakBtn->setProperty("prominence", QStringLiteral("primary"));
        } else {
            weakBtn->setProperty("text", !cur.isEmpty() ? cur : (props.empty ? props.empty(c) : QStringLiteral("None")));
            weakBtn->setProperty("prominence", QStringLiteral("standard"));
        }
        bool en = props.enabled ? R::Truthy(props.enabled(c)) : true;
        weakBtn->setEnabled(en);
        if (!en && rec) setRecording(false);
    });

    Reactive::OnCleanup([ownerWin, activeFlag] {
        if (*activeFlag) {
            *activeFlag = false;
            if (g_shortcutRecordingCount > 0 && --g_shortcutRecordingCount == 0) {
                bern_global_shortcut_set_suspended(0);
            }
            if (ownerWin && !ownerWin->closed) {
                ownerWin->recordingShortcut = (g_shortcutRecordingCount > 0);
            }
        }
    });

    ConnectQml(btn, SIGNAL(clicked()), btn, [weakBtn, recording, setRecording] {
        bool next = !recording->Peek();
        setRecording(next);
        if (weakBtn && next) weakBtn->forceActiveFocus();
    });

    auto* filter = new BernInteractionFilter(btn);
    filter->handler = [recording, setRecording, c, props](QObject*, QEvent* ev) -> bool {
        if (!recording->Peek()) return false;
        if (ev->type() == QEvent::FocusOut) {
            setRecording(false);
            return false;
        }
        if (ev->type() != QEvent::KeyPress) return false;
        auto* ke = static_cast<QKeyEvent*>(ev);
        if (ke->key() == Qt::Key_Escape) {
            setRecording(false);
            return true;
        }
        if (ke->key() == Qt::Key_Backspace || ke->key() == Qt::Key_Delete) {
            setRecording(false);
            if (props.change) props.change(c, Value::Text(std::string()));
            return true;
        }
        QString seq = FormatKeyEvent(ke);
        if (!seq.isEmpty()) {
            setRecording(false);
            if (props.change) props.change(c, Value::Text(Utf8(seq)));
            return true;
        }
        return false;
    };
    btn->installEventFilter(filter);

    Parent::Of(row).Add(btn);
    p.Add(row);

    if (props.id && *props.id) {
        Actions act;
        act.edit = [c, ch = props.change](std::string const& s) {
            if (ch) ch(c, Value::Text(s));
        };
        act.value = [c, cur = props.current]() -> std::optional<std::string> {
            return cur ? std::optional<std::string>(Utf8(R::Plain(cur(c)))) : std::nullopt;
        };
        Controls::Register(c, props.id, "shortcut_input",
            [c, lbl = props.label] { return lbl ? lbl(c) : QString(); },
            [c, en = props.enabled] { return en ? R::Truthy(en(c)) : true; },
            std::move(act));
    }
}

void PointerEvents(Parent const& p, Ctx const& c, PointerEventsProps props, Build children) {
    auto* wrap = new BernBoxItem(BoxMode::Layers);
    Qt::MouseButtons btns = Qt::NoButton;
    if (props.doubleTap) btns |= Qt::LeftButton;
    if (!props.menu.empty()) btns |= Qt::RightButton;
    if (btns != Qt::NoButton) wrap->setAcceptedMouseButtons(btns);
    if (props.hover || props.hoverState) wrap->setAcceptHoverEvents(true);

    QPointer<QTimer> hoverTimer = nullptr;
    if (props.hover && props.hoverDelay > 0.0) {
        hoverTimer = new QTimer(wrap);
        hoverTimer->setSingleShot(true);
        hoverTimer->setInterval(static_cast<int>(std::lround(props.hoverDelay * 1000.0)));
        QObject::connect(hoverTimer, &QTimer::timeout, wrap, [c, h = props.hover] { h(c); });
    }

    auto inside = std::make_shared<bool>(false);
    std::weak_ptr<bool> winAlive = c.win ? std::weak_ptr<bool>(c.win->life) : std::weak_ptr<bool>();
    auto setHovered = [c, winAlive, field = props.hoverState, inside](bool next) {
        if (*inside == next) return;
        *inside = next;
        if (winAlive.expired() || !c.win || c.win->closed) return;
        if (field && R::Truthy(c.Peek(*field)) != next) {
            c.Write(*field, Value::Bool(next));
        }
    };
    if (props.hoverState) {
        Reactive::OnCleanup([hoverTimer, setHovered] {
            if (hoverTimer) hoverTimer->stop();
            setHovered(false);
        });
        QObject::connect(wrap, &QObject::destroyed, [setHovered] { setHovered(false); });
    }

    auto* filter = new BernInteractionFilter(wrap);
    filter->handler = [c, props, hoverTimer, setHovered](QObject* obj, QEvent* ev) -> bool {
        if (ev->type() == QEvent::MouseButtonDblClick && props.doubleTap) {
            auto* me = static_cast<QMouseEvent*>(ev);
            props.doubleTap(c);
            if (!props.own) {
                me->accept();
                return true;
            }
            return false;
        }
        if (ev->type() == QEvent::MouseButtonPress && !props.menu.empty()) {
            auto* me = static_cast<QMouseEvent*>(ev);
            if (me->button() == Qt::RightButton) {
                me->accept();
                QMenu nativeMenu;
                PopulateMenu(&nativeMenu, c, props.menu);
                nativeMenu.exec(QCursor::pos());
                return true;
            }
        }
        if (ev->type() == QEvent::Wheel && (props.wheelUp || props.wheelDown)) {
            auto* we = static_cast<QWheelEvent*>(ev);
            if (we->angleDelta().y() > 0 && props.wheelUp) {
                props.wheelUp(c);
                if (!props.own) {
                    we->accept();
                    return true;
                }
                return false;
            }
            if (we->angleDelta().y() < 0 && props.wheelDown) {
                props.wheelDown(c);
                if (!props.own) {
                    we->accept();
                    return true;
                }
                return false;
            }
        }
        if (ev->type() == QEvent::HoverEnter && (props.hover || props.hoverState)) {
            if (auto* item = qobject_cast<QQuickItem*>(obj); item && !item->isEnabled()) {
                return false;
            }
            setHovered(true);
            if (props.hover) {
                if (hoverTimer) hoverTimer->start();
                else props.hover(c);
            }
        } else if (ev->type() == QEvent::HoverLeave && (props.hover || props.hoverState)) {
            if (hoverTimer) hoverTimer->stop();
            setHovered(false);
        } else if (ev->type() == QEvent::EnabledChange && (props.hover || props.hoverState)) {
            if (auto* item = qobject_cast<QQuickItem*>(obj); item && !item->isEnabled()) {
                if (hoverTimer) hoverTimer->stop();
                setHovered(false);
            }
        }
        return false;
    };
    wrap->installEventFilter(filter);
    p.Add(wrap);
    if (children) children(p.Wrap(wrap), c);
}

void KeyShortcut(Parent const& /*p*/, Ctx const& c, KeyShortcutProps props) {
    if (!c.win) return;
    Win* win = c.win;
    auto reg = std::make_shared<Win::ShortcutReg>();
    reg->id = win->nextShortcutId++;
    reg->quiet = props.quiet;
    reg->hold = props.hold;
    reg->holdAfter = props.holdAfter.value_or(0.35);
    reg->enabled = [c, en = props.enabled] { return c.PeekShown() && (!en || R::Truthy(en(c))); };
    reg->trigger = [c, act = props.action] { if (act) act(c); };

    if (props.bound) {
        Reactive::Run([reg, c, b = props.bound] { reg->seq = ParseShortcut(b(c)); });
    } else if (props.keys && *props.keys) {
        reg->seq = ParseShortcut(Wide(props.keys));
    }

    win->shortcuts.push_back(reg);
    int64_t id = reg->id;
    Reactive::OnCleanup([win, id] {
        if (!win || win->closed) return;
        std::erase_if(win->shortcuts, [id](auto const& r) { return r && r->id == id; });
    });
}

void Timer(Parent const& /*p*/, Ctx const& c, TimerProps props) {
    auto* timer = new QTimer(qApp);
    int ms = std::max(16, static_cast<int>(std::lround(props.interval.value_or(1.0) * 1000.0)));
    timer->setInterval(ms);
    QObject::connect(timer, &QTimer::timeout, timer, [c, act = props.action] {
        if (act && c.PeekShown()) act(c);
    });
    QPointer<QTimer> weak(timer);
    Reactive::Run([weak, c, en = props.enabled] {
        if (!weak) return;
        bool on = c.Shown() && (!en || R::Truthy(en(c)));
        if (on && !weak->isActive()) weak->start();
        else if (!on && weak->isActive()) weak->stop();
    });
    Reactive::OnCleanup([weak] {
        if (weak) {
            weak->stop();
            weak->deleteLater();
        }
    });
}

void Watch(Parent const& /*p*/, Ctx const& c, WatchProps props) {
    auto last = std::make_shared<Value>(Value::Unit());
    auto first = std::make_shared<bool>(true);
    Reactive::Run([last, first, c, props] {
        Value cur = props.value ? props.value(c) : Value::Unit();
        if (*first) {
            *first = false;
            *last = cur;
            return;
        }
        if (*last == cur) return;
        *last = cur;
        if (props.action) props.action(c);
    });
}

static void RegisterControlShortcut(Ctx const& c, std::function<QKeySequence()> seqFn,
    char const* id, char const* actionName) {
    if (!c.win || !id) return;
    Win* win = c.win;
    std::string target = c.Target(id);
    std::string actName = actionName ? actionName : "activate";
    auto reg = std::make_shared<Win::ShortcutReg>();
    reg->id = win->nextShortcutId++;
    reg->enabled = [c] { return c.PeekShown(); };
    reg->trigger = [target, actName] {
        for (auto const& [_, entry] : Controls::entries) {
            if (entry.target == target && entry.IsShown()) {
                if (entry.enabled && !Reactive::Untrack([&] { return entry.enabled(); })) return;
                if (actName == "focus" && entry.actions.focus) entry.actions.focus();
                else if (entry.actions.activate) entry.actions.activate();
                return;
            }
        }
    };
    Reactive::Run([reg, seqFn] { reg->seq = seqFn(); });
    win->shortcuts.push_back(reg);
    int64_t regId = reg->id;
    Reactive::OnCleanup([win, regId] {
        if (!win || win->closed) return;
        std::erase_if(win->shortcuts, [regId](auto const& r) { return r && r->id == regId; });
    });
}

void Shortcut(Ctx const& c, char const* keys, char const* id, char const* action) {
    if (!keys || !*keys) return;
    QKeySequence seq = ParseShortcut(Wide(keys));
    RegisterControlShortcut(c, [seq] { return seq; }, id, action);
}

void Shortcut(Ctx const& c, Str boundKeys, char const* id, char const* action) {
    if (!boundKeys) return;
    RegisterControlShortcut(c, [c, boundKeys] { return ParseShortcut(boundKeys(c)); }, id, action);
}

void DefaultFocus(Ctx const& c, char const* id) {
    if (!id || !*id) return;
    std::string target = c.Target(id);
    Host::Post([target] {
        for (auto const& [_, entry] : Controls::entries) {
            if (entry.target == target && entry.IsShown() && entry.actions.focus) {
                entry.actions.focus();
                return;
            }
        }
    });
}

void AutoFocus(Ctx const& c, char const* id) {
    if (!id || !*id) return;
    std::string target = c.Target(id);
    Host::Post([target] {
        for (auto const& [_, entry] : Controls::entries) {
            if (entry.target == target && entry.IsShown() && entry.actions.focus) {
                entry.actions.focus();
                return;
            }
        }
    });
}

void ScreenBrightness(Ctx const& c, Field available) {
    // Linux desktop backlight control is managed by the desktop environment / power daemon.
    c.Write(available, Value::Bool(false));
}

}  // namespace bern::qt::B
