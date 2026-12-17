// Bern runtime for Linux / Qt 6: BernBoxItem layout engine, all layout,
// container, navigation, control-flow, modifier, and NativeView mounting
// primitives.
// Generated build input; do not edit.

#include "bern_qt.h"

#include <QFile>
#include <QFileInfo>
#include <QPropertyAnimation>
#include <QUrl>

#include <algorithm>
#include <cmath>
#include <limits>
#include <unordered_set>

namespace bern::qt {

// ---------------------------------------------------------------------------
// Helpers for inspecting Bern layout metadata on QQuickItem

namespace {

bool PropBool(QQuickItem const* item, char const* key, bool fallback = false) {
    if (!item) return fallback;
    QVariant v = item->property(key);
    return v.isValid() ? v.toBool() : fallback;
}

double PropDouble(QQuickItem const* item, char const* key, double fallback = 0.0) {
    if (!item) return fallback;
    QVariant v = item->property(key);
    return v.isValid() ? v.toDouble() : fallback;
}

bool HasProp(QQuickItem const* item, char const* key) {
    return item && item->property(key).isValid();
}

bool IsSpacerItem(QQuickItem const* item) {
    if (auto const* box = qobject_cast<BernBoxItem const*>(item)) return box->isSpacer;
    return PropBool(item, "bernSpacer");
}

bool ItemFillsWidth(QQuickItem const* item) {
    if (!item) return false;
    if (HasProp(item, "bernFixedW")) return false;
    if (auto const* box = qobject_cast<BernBoxItem const*>(item)) {
        if (box->fixedWidth) return false;
        if (box->fillWidth || box->isSpacer) return true;
        if (box->mode == BoxMode::Grid || box->mode == BoxMode::Rail ||
            box->mode == BoxMode::ScaleBox) {
            return true;
        }
        for (auto const& ch : box->orderedChildren) {
            if (!ch || !ch->isVisible()) continue;
            if (box->mode == BoxMode::Column && IsSpacerItem(ch)) continue;
            if (ItemFillsWidth(ch)) return true;
        }
        return false;
    }
    return PropBool(item, "bernFillW") || PropBool(item, "bernSpacer");
}

bool ItemFillsHeight(QQuickItem const* item) {
    if (!item) return false;
    if (HasProp(item, "bernFixedH")) return false;
    if (auto const* box = qobject_cast<BernBoxItem const*>(item)) {
        if (box->fixedHeight) return false;
        if (box->fillHeight || box->isSpacer) return true;
        if (box->mode == BoxMode::ScaleBox) return true;
        for (auto const& ch : box->orderedChildren) {
            if (!ch || !ch->isVisible()) continue;
            if (box->mode == BoxMode::Row && IsSpacerItem(ch)) continue;
            if (ItemFillsHeight(ch)) return true;
        }
        return false;
    }
    return PropBool(item, "bernFillH") || PropBool(item, "bernSpacer");
}

bool ItemYieldsWidth(QQuickItem const* item) {
    if (!item || HasProp(item, "bernFixedW")) return false;
    if (auto const* box = qobject_cast<BernBoxItem const*>(item)) {
        if (box->fixedWidth) return false;
        if (box->yieldsWidth) return true;
        for (auto const& ch : box->orderedChildren) {
            if (ch && ch->isVisible() && ItemYieldsWidth(ch)) return true;
        }
        return false;
    }
    return PropBool(item, "bernYields");
}

double DesiredWidth(QQuickItem const* item) {
    if (!item) return 0.0;
    if (auto const* box = qobject_cast<BernBoxItem const*>(item)) {
        if (box->fixedWidth) return *box->fixedWidth;
        double w = box->implicitWidth();
        if (box->minWidth) w = std::max(w, *box->minWidth);
        if (box->maxWidth) w = std::min(w, *box->maxWidth);
        return std::max(0.0, w);
    }
    if (HasProp(item, "bernFixedW")) return std::max(0.0, PropDouble(item, "bernFixedW"));
    double w = item->implicitWidth();
    if (w <= 0.0 && item->width() > 0.0 && !PropBool(item, "bernFillW")) w = item->width();
    if (HasProp(item, "bernMinW")) w = std::max(w, PropDouble(item, "bernMinW"));
    if (HasProp(item, "bernMaxW")) w = std::min(w, PropDouble(item, "bernMaxW"));
    return std::max(0.0, w);
}

double DesiredHeight(QQuickItem const* item) {
    if (!item) return 0.0;
    if (auto const* box = qobject_cast<BernBoxItem const*>(item)) {
        if (box->fixedHeight) return *box->fixedHeight;
        double h = box->implicitHeight();
        if (box->minHeight) h = std::max(h, *box->minHeight);
        return std::max(0.0, h);
    }
    if (HasProp(item, "bernFixedH")) return std::max(0.0, PropDouble(item, "bernFixedH"));
    double h = item->implicitHeight();
    if (h <= 0.0 && item->height() > 0.0 && !PropBool(item, "bernFillH")) h = item->height();
    if (HasProp(item, "bernMinH")) h = std::max(h, PropDouble(item, "bernMinH"));
    return std::max(0.0, h);
}

Align ParseAlign(char const* name, Align fallback) {
    if (!name) return fallback;
    std::string_view s(name);
    if (s == "leading" || s == "top" || s == "start" || s == "top_leading" || s == "bottom_leading") return Align::Leading;
    if (s == "center") return Align::Center;
    if (s == "trailing" || s == "bottom" || s == "end" || s == "top_trailing" || s == "bottom_trailing") return Align::Trailing;
    return fallback;
}

std::pair<Align, Align> ParseLayersAlign(char const* name) {
    if (!name || !*name) return {Align::Stretch, Align::Stretch};
    std::string_view s(name);
    if (s == "top_leading") return {Align::Leading, Align::Leading};
    if (s == "top") return {Align::Center, Align::Leading};
    if (s == "top_trailing") return {Align::Trailing, Align::Leading};
    if (s == "leading") return {Align::Leading, Align::Center};
    if (s == "trailing") return {Align::Trailing, Align::Center};
    if (s == "bottom_leading") return {Align::Leading, Align::Trailing};
    if (s == "bottom") return {Align::Center, Align::Trailing};
    if (s == "bottom_trailing") return {Align::Trailing, Align::Trailing};
    return {Align::Center, Align::Center};
}

void SetGeomEpsilon(QQuickItem* item, double x, double y, double w, double h) {
    if (!item) return;
    w = std::max(0.0, w);
    h = std::max(0.0, h);
    if (std::abs(item->x() - x) >= 0.5) item->setX(x);
    if (std::abs(item->y() - y) >= 0.5) item->setY(y);
    if (std::abs(item->width() - w) >= 0.5) item->setWidth(w);
    if (std::abs(item->height() - h) >= 0.5) item->setHeight(h);
}

void SetImplicitEpsilon(QQuickItem* item, double iw, double ih) {
    if (!item) return;
    iw = std::max(0.0, iw);
    ih = std::max(0.0, ih);
    if (std::abs(item->implicitWidth() - iw) >= 0.5) item->setImplicitWidth(iw);
    if (std::abs(item->implicitHeight() - ih) >= 0.5) item->setImplicitHeight(ih);
}

}  // namespace

// ---------------------------------------------------------------------------
// BernBoxItem implementation

BernBoxItem::BernBoxItem(BoxMode m, QQuickItem* parent) : QQuickItem(parent), mode(m) {
    setFlag(ItemHasContents, false);
}

void BernBoxItem::MarkDirty() {
    setProperty("bernDirty", true);
    polish();
    for (QQuickItem* p = parentItem(); p; p = p->parentItem()) {
        if (auto* parentBox = qobject_cast<BernBoxItem*>(p)) {
            parentBox->setProperty("bernDirty", true);
            parentBox->polish();
        }
    }
    if (auto* w = window()) {
        w->update();
    }
}

void BernBoxItem::ConnectChildSignals(QQuickItem* child) {
    if (!child) return;
    QPointer<BernBoxItem> self(this);
    QObject::connect(child, &QQuickItem::implicitWidthChanged, this, [self] {
        if (self && !self->m_layouting) self->MarkDirty();
    });
    QObject::connect(child, &QQuickItem::implicitHeightChanged, this, [self] {
        if (self && !self->m_layouting) self->MarkDirty();
    });
    QObject::connect(child, &QQuickItem::visibleChanged, this, [self] {
        if (self && !self->m_layouting) self->MarkDirty();
    });
}

void BernBoxItem::InsertOrdered(int index, QQuickItem* child) {
    if (!child) return;
    child->setParentItem(this);
    std::erase_if(orderedChildren, [child](QPointer<QQuickItem> const& p) { return !p || p.data() == child; });
    int clamped = std::clamp(index, 0, static_cast<int>(orderedChildren.size()));
    orderedChildren.insert(orderedChildren.begin() + clamped, QPointer<QQuickItem>(child));
    // Keep z-order consistent with insertion order for Layers.
    if (mode == BoxMode::Layers) {
        for (size_t i = 0; i < orderedChildren.size(); ++i) {
            if (orderedChildren[i]) orderedChildren[i]->setZ(static_cast<qreal>(i));
        }
    }
    ConnectChildSignals(child);
    MarkDirty();
}

void BernBoxItem::RemoveOrdered(QQuickItem* child) {
    std::erase_if(orderedChildren, [child](QPointer<QQuickItem> const& p) { return !p || p.data() == child; });
    if (child && child->parentItem() == this) {
        child->setParentItem(nullptr);
    }
    MarkDirty();
}

void BernBoxItem::geometryChange(QRectF const& newGeometry, QRectF const& oldGeometry) {
    QQuickItem::geometryChange(newGeometry, oldGeometry);
    if (onGeometry && newGeometry != oldGeometry) {
        onGeometry(newGeometry);
    }
    if (!m_layouting && (std::abs(newGeometry.width() - oldGeometry.width()) >= 0.5 ||
                         std::abs(newGeometry.height() - oldGeometry.height()) >= 0.5)) {
        polish();
    }
}

void BernBoxItem::itemChange(ItemChange change, ItemChangeData const& value) {
    QQuickItem::itemChange(change, value);
    if (change == ItemChildAddedChange && value.item) {
        if (PropBool(value.item, "bernBackground")) return;
        bool known = false;
        for (auto const& p : orderedChildren) {
            if (p.data() == value.item) { known = true; break; }
        }
        if (!known) {
            orderedChildren.push_back(QPointer<QQuickItem>(value.item));
            ConnectChildSignals(value.item);
        }
        if (!m_layouting) MarkDirty();
    } else if (change == ItemChildRemovedChange && value.item) {
        std::erase_if(orderedChildren, [&](QPointer<QQuickItem> const& p) { return !p || p.data() == value.item; });
        if (!m_layouting) MarkDirty();
    }
}

void BernBoxItem::updatePolish() {
    if (m_layouting) return;
    m_layouting = true;
    setProperty("bernDirty", false);
    struct Guard {
        bool& flag;
        ~Guard() { flag = false; }
    } guard{m_layouting};

    std::erase_if(orderedChildren, [](QPointer<QQuickItem> const& p) { return !p; });
    setClip(clipChildren);

    // Ensure dirty visible child containers update their implicit size bottom-up
    // within a single polish pass so dynamic text/conditional changes never stall.
    for (auto const& ch : orderedChildren) {
        if (!ch || !ch->isVisible()) continue;
        if (auto* childBox = qobject_cast<BernBoxItem*>(ch.data())) {
            if (!childBox->m_layouting && childBox->property("bernDirty").toBool()) {
                childBox->updatePolish();
            }
        }
    }

    switch (mode) {
    case BoxMode::Column:
    case BoxMode::Row:
        LayoutStack();
        break;
    case BoxMode::Layers:
        LayoutLayers();
        break;
    case BoxMode::Grid:
        LayoutGrid();
        break;
    case BoxMode::Flow:
        LayoutFlow();
        break;
    case BoxMode::Rail:
        LayoutRail();
        break;
    case BoxMode::ScaleBox:
        LayoutScaleBox();
        break;
    case BoxMode::Free:
        break;
    }
}

void BernBoxItem::LayoutStack() {
    bool horiz = (mode == BoxMode::Row);
    std::vector<QQuickItem*> visible;
    visible.reserve(orderedChildren.size());
    for (auto const& ch : orderedChildren) {
        if (ch && ch->isVisible()) visible.push_back(ch.data());
    }

    double availW = width() > 0.0 ? width() : (fixedWidth ? *fixedWidth : 0.0);
    double availH = height() > 0.0 ? height() : (fixedHeight ? *fixedHeight : 0.0);
    if (maxWidth && availW > *maxWidth) availW = *maxWidth;
    double innerW = std::max(0.0, availW - padLeft - padRight);
    double innerH = std::max(0.0, availH - padTop - padBottom);
    double mainAvail = horiz ? innerW : innerH;
    double crossAvail = horiz ? innerH : innerW;

    double fixedSum = 0.0;
    double fillBaseSum = 0.0;
    double maxCross = 0.0;
    int fillCount = 0;
    double totalYield = 0.0;

    for (QQuickItem* ch : visible) {
        bool spacer = IsSpacerItem(ch);
        bool fillsMain = horiz ? ItemFillsWidth(ch) : ItemFillsHeight(ch);
        double dw = DesiredWidth(ch);
        double dh = DesiredHeight(ch);
        double mainLen = spacer ? 0.0 : (horiz ? dw : dh);
        double crossLen = spacer ? 0.0 : (horiz ? dh : dw);
        if (fillsMain) {
            ++fillCount;
            if (!spacer) fillBaseSum += mainLen;
        } else {
            fixedSum += mainLen;
            if (horiz && ItemYieldsWidth(ch)) totalYield += mainLen;
        }
        maxCross = std::max(maxCross, crossLen);
    }

    double gaps = visible.size() > 1 ? gap * static_cast<double>(visible.size() - 1) : 0.0;
    double impMain = fixedSum + fillBaseSum + gaps;
    double impCross = maxCross;
    double impW = (horiz ? impMain : impCross) + padLeft + padRight;
    double impH = (horiz ? impCross : impMain) + padTop + padBottom;
    if (fixedWidth) impW = *fixedWidth;
    if (fixedHeight) impH = *fixedHeight;
    if (minWidth) impW = std::max(impW, *minWidth);
    if (minHeight) impH = std::max(impH, *minHeight);
    if (maxWidth) impW = std::min(impW, *maxWidth);
    SetImplicitEpsilon(this, impW, impH);

    // Compute shrink factor when a row overflows and contains yielding text.
    double shrinkRatio = 1.0;
    if (horiz && mainAvail > 0.0 && fixedSum + fillBaseSum + gaps > mainAvail && totalYield > 0.0) {
        double overflow = (fixedSum + fillBaseSum + gaps) - mainAvail;
        double cut = std::min(overflow, totalYield);
        shrinkRatio = std::max(0.0, (totalYield - cut) / totalYield);
    }

    double effectiveFixed = 0.0;
    for (QQuickItem* ch : visible) {
        bool fillsMain = horiz ? ItemFillsWidth(ch) : ItemFillsHeight(ch);
        if (!fillsMain) {
            double len = horiz ? DesiredWidth(ch) : DesiredHeight(ch);
            if (horiz && ItemYieldsWidth(ch)) len *= shrinkRatio;
            effectiveFixed += len;
        }
    }

    double freeMain = std::max(0.0, mainAvail - effectiveFixed - gaps);
    double extraMain = std::max(0.0, freeMain - fillBaseSum);
    double extraShare = fillCount > 0 ? (extraMain / static_cast<double>(fillCount)) : 0.0;
    bool constrainedFill = mainAvail > 0.0 && fillBaseSum > freeMain;
    double constrainedScale = (constrainedFill && fillBaseSum > 0.0) ? (freeMain / fillBaseSum) : 1.0;
    double cursor = 0.0;

    for (QQuickItem* ch : visible) {
        bool spacer = IsSpacerItem(ch);
        bool fillsMain = horiz ? ItemFillsWidth(ch) : ItemFillsHeight(ch);
        bool fillsCross = horiz ? ItemFillsHeight(ch) : ItemFillsWidth(ch);
        double dw = DesiredWidth(ch);
        double dh = DesiredHeight(ch);

        double naturalMain = spacer ? 0.0 : (horiz ? dw : dh);
        double mainLen = 0.0;
        if (fillsMain) {
            if (mainAvail <= 0.0) {
                mainLen = naturalMain;
            } else if (constrainedFill) {
                mainLen = spacer ? 0.0 : (naturalMain * constrainedScale);
            } else {
                mainLen = naturalMain + extraShare;
            }
        } else {
            mainLen = naturalMain;
            if (horiz && ItemYieldsWidth(ch)) mainLen *= shrinkRatio;
        }

        Align align = horiz ? crossV : crossH;
        if (HasProp(ch, horiz ? "bernAlignV" : "bernAlignH")) {
            align = static_cast<Align>(ch->property(horiz ? "bernAlignV" : "bernAlignH").toInt());
        }
        double crossTarget = horiz ? dh : dw;
        double crossLen = (fillsCross || align == Align::Stretch)
                              ? (crossAvail > 0.0 ? crossAvail : crossTarget)
                              : std::min(crossTarget, crossAvail > 0.0 ? crossAvail : crossTarget);
        if (!fillsCross && align == Align::Stretch && PropBool(ch, "bernOwnWidth") && !horiz) {
            crossLen = std::min(crossTarget, crossAvail > 0.0 ? crossAvail : crossTarget);
            align = Align::Leading;
        }

        double crossOffset = 0.0;
        if (crossAvail > crossLen) {
            if (align == Align::Center) crossOffset = (crossAvail - crossLen) * 0.5;
            else if (align == Align::Trailing) crossOffset = (crossAvail - crossLen);
        }

        if (horiz) {
            SetGeomEpsilon(ch, padLeft + cursor, padTop + crossOffset, mainLen, crossLen);
        } else {
            SetGeomEpsilon(ch, padLeft + crossOffset, padTop + cursor, crossLen, mainLen);
        }
        cursor += mainLen + gap;
    }
}

void BernBoxItem::LayoutLayers() {
    double maxW = 0.0, maxH = 0.0;
    for (auto const& ch : orderedChildren) {
        if (!ch || !ch->isVisible()) continue;
        if (PropBool(ch, "bernPositioned")) {
            double px = HasProp(ch, "bernPosX") ? PropDouble(ch, "bernPosX") : ch->x();
            double py = HasProp(ch, "bernPosY") ? PropDouble(ch, "bernPosY") : ch->y();
            maxW = std::max(maxW, px + DesiredWidth(ch));
            maxH = std::max(maxH, py + DesiredHeight(ch));
            continue;
        }
        maxW = std::max(maxW, DesiredWidth(ch));
        maxH = std::max(maxH, DesiredHeight(ch));
    }
    double impW = fixedWidth.value_or(maxW + padLeft + padRight);
    double impH = fixedHeight.value_or(maxH + padTop + padBottom);
    if (minWidth) impW = std::max(impW, *minWidth);
    if (minHeight) impH = std::max(impH, *minHeight);
    SetImplicitEpsilon(this, impW, impH);

    double availW = std::max(0.0, (width() > 0.0 ? width() : impW) - padLeft - padRight);
    double availH = std::max(0.0, (height() > 0.0 ? height() : impH) - padTop - padBottom);

    for (auto const& ch : orderedChildren) {
        if (!ch || !ch->isVisible()) continue;
        if (PropBool(ch, "bernPositioned")) {
            double cw = DesiredWidth(ch);
            double chh = DesiredHeight(ch);
            if (HasProp(ch, "bernFixedW")) cw = std::max(0.0, PropDouble(ch, "bernFixedW"));
            if (HasProp(ch, "bernFixedH")) chh = std::max(0.0, PropDouble(ch, "bernFixedH"));
            double cx = padLeft + (HasProp(ch, "bernPosX") ? PropDouble(ch, "bernPosX") : 0.0);
            double cy = padTop + (HasProp(ch, "bernPosY") ? PropDouble(ch, "bernPosY") : 0.0);
            SetGeomEpsilon(ch, cx, cy, cw, chh);
            continue;
        }
        bool fw = ItemFillsWidth(ch) || crossH == Align::Stretch;
        bool fh = ItemFillsHeight(ch) || crossV == Align::Stretch;
        double cw = fw ? availW : std::min(DesiredWidth(ch), availW > 0.0 ? availW : DesiredWidth(ch));
        double chh = fh ? availH : std::min(DesiredHeight(ch), availH > 0.0 ? availH : DesiredHeight(ch));
        if (HasProp(ch, "bernFixedW")) cw = PropDouble(ch, "bernFixedW");
        if (HasProp(ch, "bernFixedH")) chh = PropDouble(ch, "bernFixedH");

        double cx = padLeft;
        double cy = padTop;
        if (availW > cw) {
            if (crossH == Align::Center) cx += (availW - cw) * 0.5;
            else if (crossH == Align::Trailing) cx += (availW - cw);
        }
        if (availH > chh) {
            if (crossV == Align::Center) cy += (availH - chh) * 0.5;
            else if (crossV == Align::Trailing) cy += (availH - chh);
        }
        SetGeomEpsilon(ch, cx, cy, cw, chh);
    }
}

void BernBoxItem::LayoutGrid() {
    std::vector<QQuickItem*> visible;
    for (auto const& ch : orderedChildren) {
        if (ch && ch->isVisible()) visible.push_back(ch.data());
    }
    double rGap = rowGap >= 0.0 ? rowGap : gap;
    double availW = std::max(0.0, (width() > 0.0 ? width() : 640.0) - padLeft - padRight);
    double minW = std::max(24.0, minCellWidth);
    int cols = std::max(1, static_cast<int>(std::floor((availW + gap) / (minW + gap))));
    double cellW = cols > 0 ? std::max(0.0, (availW - gap * (cols - 1)) / cols) : availW;

    double y = padTop;
    size_t idx = 0;
    while (idx < visible.size()) {
        double rowH = 0.0;
        size_t end = std::min(visible.size(), idx + static_cast<size_t>(cols));
        if (cellRatio > 0.0) {
            rowH = cellW / cellRatio + cellExtra;
        } else {
            for (size_t i = idx; i < end; ++i) {
                rowH = std::max(rowH, DesiredHeight(visible[i]));
            }
        }
        for (size_t i = idx; i < end; ++i) {
            double x = padLeft + static_cast<double>(i - idx) * (cellW + gap);
            SetGeomEpsilon(visible[i], x, y, cellW, rowH);
        }
        y += rowH + rGap;
        idx = end;
    }
    if (!visible.empty()) y -= rGap;
    double impH = y + padBottom;
    SetImplicitEpsilon(this, fixedWidth.value_or(availW + padLeft + padRight), fixedHeight.value_or(impH));
}

void BernBoxItem::LayoutFlow() {
    double availW = std::max(0.0, (width() > 0.0 ? width() : 400.0) - padLeft - padRight);
    double x = 0.0, y = 0.0, lineH = 0.0;
    struct RowItem { QQuickItem* item; double w; double h; };
    std::vector<RowItem> line;

    auto flushLine = [&] {
        if (line.empty()) return;
        double used = 0.0;
        for (size_t i = 0; i < line.size(); ++i) {
            if (i > 0) used += gap;
            used += line[i].w;
        }
        double startX = padLeft + std::max(0.0, (availW - used) * static_cast<double>(flowAlign));
        double cur = startX;
        for (auto const& it : line) {
            double offY = (lineH - it.h) * 0.5;
            SetGeomEpsilon(it.item, cur, padTop + y + offY, it.w, it.h);
            cur += it.w + gap;
        }
        y += lineH + gap;
        line.clear();
        lineH = 0.0;
        x = 0.0;
    };

    for (auto const& ch : orderedChildren) {
        if (!ch || !ch->isVisible()) continue;
        double cw = DesiredWidth(ch);
        double chh = DesiredHeight(ch);
        if (!line.empty() && x + cw > availW) {
            flushLine();
        }
        line.push_back(RowItem{ch.data(), cw, chh});
        x += cw + gap;
        lineH = std::max(lineH, chh);
    }
    flushLine();
    double totalH = y > 0.0 ? (y - gap + padTop + padBottom) : (padTop + padBottom);
    SetImplicitEpsilon(this, fixedWidth.value_or(availW + padLeft + padRight), fixedHeight.value_or(totalH));
}

void BernBoxItem::LayoutRail() {
    double availW = width();
    double availH = height();
    double maxCross = 0.0;
    for (auto const& ch : orderedChildren) {
        if (!ch || !ch->isVisible()) continue;
        maxCross = std::max(maxCross, railVertical ? DesiredWidth(ch) : DesiredHeight(ch));
    }
    if (!railVertical) SetImplicitEpsilon(this, fixedWidth.value_or(availW), fixedHeight.value_or(maxCross));
    else SetImplicitEpsilon(this, fixedWidth.value_or(maxCross), fixedHeight.value_or(availH));

    double mainLen = railVertical ? std::max(0.0, availH) : std::max(0.0, availW);
    double crossLen = railVertical ? std::max(0.0, availW) : std::max(0.0, availH);

    for (auto const& ch : orderedChildren) {
        if (!ch || !ch->isVisible()) continue;
        double cw = DesiredWidth(ch);
        double chh = DesiredHeight(ch);
        bool hasFrom = HasProp(ch, "bernRailFrom");
        bool hasTo = HasProp(ch, "bernRailTo");
        bool hasAt = HasProp(ch, "bernRailAt");

        if (hasFrom && hasTo) {
            double f = std::clamp(PropDouble(ch, "bernRailFrom"), 0.0, 1.0);
            double t = std::clamp(PropDouble(ch, "bernRailTo"), 0.0, 1.0);
            double start = std::min(f, t) * mainLen;
            double span = std::max(0.0, std::abs(t - f) * mainLen);
            if (!railVertical) SetGeomEpsilon(ch, start, (crossLen - chh) * 0.5, span, chh > 0 ? chh : crossLen);
            else SetGeomEpsilon(ch, (crossLen - cw) * 0.5, start, cw > 0 ? cw : crossLen, span);
        } else if (hasAt) {
            double frac = std::clamp(PropDouble(ch, "bernRailAt"), 0.0, 1.0);
            double itemMain = railVertical ? chh : cw;
            double pos = frac * mainLen;
            if (railAnchor == "center") pos -= itemMain * 0.5;
            else if (railAnchor == "trailing" || railAnchor == "end") pos -= itemMain;
            if (!railVertical) SetGeomEpsilon(ch, pos, (crossLen - chh) * 0.5, cw, chh);
            else SetGeomEpsilon(ch, (crossLen - cw) * 0.5, pos, cw, chh);
        } else {
            SetGeomEpsilon(ch, 0.0, 0.0, availW, availH);
        }
    }
}

void BernBoxItem::LayoutScaleBox() {
    double dw = designWidth > 0.0 ? designWidth : 1280.0;
    double dh = designHeight > 0.0 ? designHeight : 720.0;
    SetImplicitEpsilon(this, dw, dh);
    double availW = width() > 0.0 ? width() : dw;
    double availH = height() > 0.0 ? height() : dh;
    double scale = std::min(availW / dw, availH / dh);
    if (!std::isfinite(scale) || scale <= 0.0) scale = 1.0;

    for (auto const& ch : orderedChildren) {
        if (!ch || !ch->isVisible()) continue;
        ch->setTransformOrigin(QQuickItem::TopLeft);
        ch->setScale(scale);
        double x = (availW - dw * scale) * 0.5;
        double y = (availH - dh * scale) * 0.5;
        SetGeomEpsilon(ch, x, y, dw, dh);
    }
}

// ---------------------------------------------------------------------------
// Namespace B: Layout, Container, Navigation, Control-Flow & Modifier builders

namespace B {

struct StaggerClock {
    double step = 0.03;
    int index = 0;
};

struct SidebarEntry {
    int64_t id = 0;
    Value value;
    std::string name;
    QString label;
    std::string icon;
    int badge = 0;
    QPointer<QQuickItem> item;
};

struct SidebarRegistry {
    Field selection;
    std::vector<SidebarEntry> entries;
    int64_t nextId = 1;
    Version version;
    Win* win = nullptr;
};

struct TabEntry {
    int64_t id = 0;
    TabSpec spec;
    QString label;
    std::string name;
    Value value;
};

struct TabsRegistry {
    Field selection;
    std::vector<TabEntry> entries;
    int64_t nextId = 1;
    Version version;
};

struct ScrollInfo {
    QPointer<QQuickItem> flickable;
    bool horizontal = false;
    std::unordered_map<std::string, QPointer<QQuickItem>> keyedItems;
};

struct SceneRoom {
    double width = 0.0;
    double height = 0.0;
};

static std::string ResolveVariantName(
    std::variant<char const*, std::function<std::string(Ctx const&)>> const& name, Ctx const& c) {
    if (auto const* lit = std::get_if<char const*>(&name)) {
        return *lit ? std::string(*lit) : std::string();
    }
    auto const& fn = std::get<std::function<std::string(Ctx const&)>>(name);
    return fn ? fn(c) : std::string();
}

void Stack(Parent const& p, Ctx const& c, StackProps props, Build children) {
    bool isRow = props.axis && std::string_view(props.axis) == "row";
    auto* box = new BernBoxItem(isRow ? BoxMode::Row : BoxMode::Column);
    box->gap = 8.0;
    if (props.align) {
        if (std::string_view(props.align) == "baseline") {
            box->baseline = true;
            box->crossV = Align::Leading;
        } else {
            Align a = ParseAlign(props.align, Align::Stretch);
            if (isRow) box->crossV = a;
            else box->crossH = a;
        }
    }

    QPointer<BernBoxItem> weak(box);
    Reactive::Run([weak, c, props] {
        if (!weak) return;
        if (props.gap.Given()) weak->gap = props.gap.Now(c);
        double pad = props.padding.Given() ? props.padding.Now(c) : 0.0;
        double px = props.paddingX.Given() ? props.paddingX.Now(c) : pad;
        double py = props.paddingY.Given() ? props.paddingY.Now(c) : pad;
        weak->padLeft = weak->padRight = px;
        weak->padTop = weak->padBottom = py;
        if (props.width.Given()) weak->fixedWidth = props.width.Now(c);
        if (props.maxWidth.Given()) weak->maxWidth = props.maxWidth.Now(c);
        if (props.height.Given()) weak->fixedHeight = props.height.Now(c);
        weak->MarkDirty();
    });

    p.Add(box);
    Ctx childCtx = props.titleBar ? c.TitleBar() : c;
    Parent childParent = Parent::Of(box);
    if (isRow) childParent.crossV = box->crossV;
    else childParent.crossH = box->crossH;
    if (children) children(childParent, childCtx);
}

void LazyRow(Parent const& p, Ctx const& c, StackProps props, EachProps each, Build item) {
    props.axis = "row";
    Stack(p, c, std::move(props), [each = std::move(each), item = std::move(item)](Parent const& rowP, Ctx const& rowC) {
        Each(rowP, rowC, each, item);
    });
}

void Grid(Parent const& p, Ctx const& c, GridProps props, Build children) {
    auto* box = new BernBoxItem(BoxMode::Grid);
    box->fillWidth = true;
    QPointer<BernBoxItem> weak(box);
    Reactive::Run([weak, c, props] {
        if (!weak) return;
        weak->minCellWidth = props.minWidth.Given() ? props.minWidth.Now(c) : 180.0;
        weak->gap = props.gap.Given() ? props.gap.Now(c) : 12.0;
        weak->rowGap = props.rowGap.Given() ? props.rowGap.Now(c) : -1.0;
        double pad = props.padding.Given() ? props.padding.Now(c) : 0.0;
        weak->padLeft = weak->padRight = props.paddingX.Given() ? props.paddingX.Now(c) : pad;
        weak->padTop = weak->padBottom = props.paddingY.Given() ? props.paddingY.Now(c) : pad;
        weak->cellRatio = props.cellRatio.value_or(0.0);
        weak->cellExtra = props.cellExtra.Given() ? props.cellExtra.Now(c) : 0.0;
        weak->MarkDirty();
    });
    p.Add(box);
    if (children) children(Parent::Of(box), c);
}

void LazyGrid(Parent const& p, Ctx const& c, GridProps props, EachProps each, Build item) {
    Grid(p, c, std::move(props), [each = std::move(each), item = std::move(item)](Parent const& gridP, Ctx const& gridC) {
        Each(gridP, gridC, each, item);
    });
}

void Layers(Parent const& p, Ctx const& c, LayersProps props, Build children) {
    auto* box = new BernBoxItem(BoxMode::Layers);
    auto [ah, av] = ParseLayersAlign(props.align);
    box->crossH = ah;
    box->crossV = av;
    bool const fills = props.underBars || props.covers ||
                       (p.window && !props.width.Given() && !props.height.Given());
    box->fillWidth = fills && !props.width.Given();
    box->fillHeight = fills && !props.height.Given();

    QQuickItem* bgRect = nullptr;
    if (props.style && props.style->draws) {
        bgRect = CreateQmlItem(nullptr,
            "import QtQuick; Rectangle { property bool bernBackground: true; anchors.fill: parent; color: 'transparent'; border.width: 0; border.color: 'transparent'; }");
        if (bgRect) {
            bgRect->setZ(-100);
            bgRect->setParentItem(box);
            box->clipChildren = props.style->corner.has_value();
        }
    }

    QPointer<BernBoxItem> weak(box);
    QPointer<QQuickItem> weakBg(bgRect);
    Reactive::Run([weak, weakBg, c, props] {
        if (!weak) return;
        if (props.width.Given()) {
            weak->fixedWidth = props.width.Now(c);
            weak->fillWidth = false;
        }
        if (props.height.Given()) {
            weak->fixedHeight = props.height.Now(c);
            weak->fillHeight = false;
        }
        if (props.enabled) {
            weak->setEnabled(R::Truthy(props.enabled(c)));
        }
        if (props.style && weakBg) {
            ApplyStyle(weakBg, c.win, props.style);
        }
        weak->MarkDirty();
    });

    if (props.underBars && c.win) {
        Win* w = c.win;
        w->underBars.Set(w->underBars.Peek() + 1);
        Reactive::OnCleanup([w] {
            if (w && !w->closed) w->underBars.Set(std::max(0, w->underBars.Peek() - 1));
        });
    }
    if (props.covers && c.win) {
        Win* w = c.win;
        w->covering.Set(w->covering.Peek() + 1);
        Reactive::OnCleanup([w] {
            if (w && !w->closed) w->covering.Set(std::max(0, w->covering.Peek() - 1));
        });
    }

    p.Add(box);
    Ctx inner = c;
    if (props.underBars || props.covers) inner.inUnderBars = true;
    if (children) children(Parent::Of(box), inner);
}

void ScaleBox(Parent const& p, Ctx const& c, ScaleBoxProps props, Build children) {
    auto* box = new BernBoxItem(BoxMode::ScaleBox);
    box->fillWidth = true;
    box->fillHeight = true;
    auto room = std::make_shared<SceneRoom>();
    QPointer<BernBoxItem> weak(box);
    Reactive::Run([weak, room, c, props] {
        if (!weak) return;
        weak->designWidth = props.width.Given() ? props.width.Now(c) : 1280.0;
        weak->designHeight = props.height.Given() ? props.height.Now(c) : 720.0;
        room->width = weak->designWidth;
        room->height = weak->designHeight;
        weak->MarkDirty();
    });
    p.Add(box);
    Ctx inner = c;
    inner.scene = room;
    if (children) children(Parent::Of(box), inner);
}

void Positioned(Parent const& p, Ctx const& c, PositionedProps props, Build children) {
    auto* box = new BernBoxItem(BoxMode::Layers);
    box->setProperty("bernPositioned", true);
    box->crossH = Align::Stretch;
    box->crossV = Align::Stretch;
    QPointer<BernBoxItem> weak(box);
    Reactive::Run([weak, c, props] {
        if (!weak) return;
        if (props.x.Given()) {
            double vx = props.x.Now(c);
            weak->setProperty("bernPosX", vx);
            weak->setX(vx);
        }
        if (props.y.Given()) {
            double vy = props.y.Now(c);
            weak->setProperty("bernPosY", vy);
            weak->setY(vy);
        }
        if (props.width.Given()) {
            double vw = std::max(0.0, props.width.Now(c));
            weak->fixedWidth = vw;
            weak->setProperty("bernFixedW", vw);
            weak->setWidth(vw);
        }
        if (props.height.Given()) {
            double vh = std::max(0.0, props.height.Now(c));
            weak->fixedHeight = vh;
            weak->setProperty("bernFixedH", vh);
            weak->setHeight(vh);
        }
        weak->MarkDirty();
    });
    p.Add(box);
    if (children) children(Parent::Of(box), c);
}

void Marquee(Parent const& p, Ctx const& c, MarqueeProps props, Build children) {
    auto* clip = new BernBoxItem(BoxMode::Free);
    clip->clipChildren = true;
    clip->fillWidth = true;
    auto* track = new BernBoxItem(BoxMode::Row, clip);
    track->gap = 24.0;
    p.Add(clip);
    if (children) children(Parent::Of(track), c);

    auto* timer = new QTimer(clip);
    timer->setInterval(16);
    auto offset = std::make_shared<double>(props.phase.value_or(0.0));
    auto durationSec = std::make_shared<double>(12.0);
    auto paused = std::make_shared<bool>(false);
    QPointer<BernBoxItem> weakClip(clip);
    QPointer<BernBoxItem> weakTrack(track);

    Reactive::Run([weakClip, durationSec, paused, c, props] {
        if (!weakClip) return;
        *durationSec = std::max(0.5, props.duration.Given() ? props.duration.Now(c) : 12.0);
        *paused = props.paused ? R::Truthy(props.paused(c)) : false;
        if (props.opacity.Given()) weakClip->setOpacity(std::clamp(props.opacity.Now(c), 0.0, 1.0));
    });

    QObject::connect(timer, &QTimer::timeout, clip, [weakClip, weakTrack, offset, durationSec, paused] {
        if (!weakClip || !weakTrack) return;
        double tw = weakTrack->implicitWidth();
        double th = weakTrack->implicitHeight();
        weakClip->setImplicitHeight(th);
        weakTrack->setWidth(tw);
        weakTrack->setHeight(th);
        if (*paused || tw <= weakClip->width() || tw <= 1.0) {
            weakTrack->setX(0.0);
            return;
        }
        double speed = tw / (*durationSec);
        *offset += speed * 0.016;
        if (*offset > tw + 24.0) *offset = -weakClip->width();
        weakTrack->setX(-(*offset));
    });
    timer->start();
}

void Accordion(Parent const& p, Ctx const& c, AccordionProps props, Build children) {
    auto* row = new BernBoxItem(BoxMode::Row);
    row->fillWidth = true;
    p.Add(row);
    if (children) children(Parent::Of(row), c);

    QPointer<BernBoxItem> weak(row);
    Reactive::Run([weak, c, props] {
        if (!weak) return;
        weak->gap = props.gap.Given() ? props.gap.Now(c) : 8.0;
        if (props.height.Given()) weak->fixedHeight = props.height.Now(c);
        int selected = props.selected.Given() ? static_cast<int>(std::lround(props.selected.Now(c))) : 0;
        double collapsed = props.collapsedWidth.Given() ? props.collapsedWidth.Now(c) : 64.0;
        for (size_t i = 0; i < weak->orderedChildren.size(); ++i) {
            auto* ch = weak->orderedChildren[i].data();
            if (!ch) continue;
            bool isSel = static_cast<int>(i) == selected;
            if (isSel) {
                ch->setProperty("bernFixedW", QVariant());
                ch->setProperty("bernFillW", true);
            } else {
                ch->setProperty("bernFillW", false);
                ch->setProperty("bernFixedW", collapsed);
            }
        }
        weak->MarkDirty();
    });
}

void Flow(Parent const& p, Ctx const& c, FlowProps props, Build children) {
    auto* box = new BernBoxItem(BoxMode::Flow);
    box->fillWidth = true;
    box->flowAlign = props.align;
    QPointer<BernBoxItem> weak(box);
    Reactive::Run([weak, c, props] {
        if (!weak) return;
        weak->gap = props.gap.Given() ? props.gap.Now(c) : 8.0;
        weak->MarkDirty();
    });
    p.Add(box);
    Parent childP = Parent::Of(box);
    childP.flow = true;
    if (children) children(childP, c);
}

void ControlGroup(Parent const& p, Ctx const& c, ControlGroupProps props, Build children) {
    auto* row = new BernBoxItem(BoxMode::Row);
    row->gap = 2.0;
    row->crossV = Align::Center;
    QPointer<BernBoxItem> weak(row);
    Reactive::Run([weak, c, props] {
        if (!weak) return;
        if (props.height.Given()) weak->fixedHeight = props.height.Now(c);
        weak->MarkDirty();
    });
    p.Add(row);
    if (children) children(Parent::Of(row), c);
}

void Rail(Parent const& p, Ctx const& c, RailProps props, Build children) {
    auto* box = new BernBoxItem(BoxMode::Rail);
    box->railVertical = props.axis && std::string_view(props.axis) == "vertical";
    box->railAnchor = props.anchor ? std::string(props.anchor) : std::string("center");
    box->fillWidth = !box->railVertical;
    box->fillHeight = box->railVertical;
    QPointer<BernBoxItem> weak(box);
    Reactive::Run([weak, c, props] {
        if (!weak) return;
        weak->railOverhang = props.overhang.Given() ? props.overhang.Now(c) : 0.0;
        weak->MarkDirty();
    });
    p.Add(box);
    auto info = std::make_shared<RailInfo>();
    info->vertical = box->railVertical;
    info->anchor = box->railAnchor;
    info->panel = box;
    Ctx inner = c;
    inner.rail = info;
    if (children) children(Parent::Of(box), inner);
}

void ScrollView(Parent const& p, Ctx const& c, ScrollProps props, Build children) {
    bool horizontal = props.axis && std::string_view(props.axis) == "horizontal";
    bool both = props.axis && std::string_view(props.axis) == "both";

    static constexpr char const* kFallbackScrollQml = R"QML(
import QtQuick
import QtQuick.Controls
Flickable {
    id: root
    clip: true
    interactive: false
    boundsBehavior: Flickable.StopAtBounds
    ScrollBar.vertical: ScrollBar { policy: root.bernHideBars ? ScrollBar.AlwaysOff : (root.bernVertical ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff) }
    ScrollBar.horizontal: ScrollBar { policy: root.bernHideBars ? ScrollBar.AlwaysOff : (root.bernHorizontal ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff) }
    property bool bernVertical: true
    property bool bernHorizontal: false
    property bool bernHideBars: false
    property bool bernCrossWheel: false
    WheelHandler {
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: function(event) {
            var dx = (event.pixelDelta.x !== 0 || event.pixelDelta.y !== 0) ? -event.pixelDelta.x : -(event.angleDelta.x / 120.0) * 48.0
            var dy = (event.pixelDelta.x !== 0 || event.pixelDelta.y !== 0) ? -event.pixelDelta.y : -(event.angleDelta.y / 120.0) * 48.0
            var maxX = Math.max(0, root.contentWidth - root.width)
            var maxY = Math.max(0, root.contentHeight - root.height)
            var nextX = maxX > 0 ? Math.max(0, Math.min(maxX, root.contentX + dx)) : root.contentX
            var nextY = maxY > 0 ? Math.max(0, Math.min(maxY, root.contentY + dy)) : root.contentY
            var movedX = Math.abs(nextX - root.contentX) > 0.01
            var movedY = Math.abs(nextY - root.contentY) > 0.01
            if (movedX) root.contentX = nextX
            if (movedY) root.contentY = nextY
            event.accepted = movedX || movedY
        }
    }
}
)QML";

    QQuickItem* sv = CreateQmlItem("qrc:/Bern/BernScrollView.qml", kFallbackScrollQml);
    if (!sv) return;
    sv->setProperty("bernFillW", true);
    sv->setProperty("bernFillH", true);
    // `ScrollBar.AsNeeded` == `Qt::ScrollBarAsNeeded` (0), `ScrollBar.AlwaysOff` == `Qt::ScrollBarAlwaysOff` (1).
    int offPolicy = static_cast<int>(Qt::ScrollBarAlwaysOff);
    int asNeeded = static_cast<int>(Qt::ScrollBarAsNeeded);
    sv->setProperty("verticalBarPolicy", props.hideIndicators ? offPolicy : ((!horizontal || both) ? asNeeded : offPolicy));
    sv->setProperty("horizontalBarPolicy", props.hideIndicators ? offPolicy : ((horizontal || both) ? asNeeded : offPolicy));
    if (props.dragScroll) {
        QPointer<QQuickItem> weakSv(sv);
        Reactive::Run([weakSv, c, dg = props.dragScroll] {
            if (weakSv) weakSv->setProperty("dragScroll", R::Truthy(dg(c)));
        });
    }

    QQuickItem* flick = qobject_cast<QQuickItem*>(sv->property("flickable").value<QObject*>());
    if (!flick) flick = sv;
    QQuickItem* contentHost = qobject_cast<QQuickItem*>(sv->property("contentHost").value<QObject*>());
    if (!contentHost) contentHost = qobject_cast<QQuickItem*>(flick->property("contentItem").value<QObject*>());
    auto* inner = new BernBoxItem(horizontal ? BoxMode::Row : BoxMode::Column, contentHost ? contentHost : flick);
    inner->gap = 0.0;
    if (!horizontal) inner->fillWidth = true;
    else inner->fillHeight = true;

    QPointer<QQuickItem> weakSv(sv);
    QPointer<QQuickItem> weakFlick(flick);
    QPointer<BernBoxItem> weakInner(inner);

    // Sync contentWidth/contentHeight and cross-axis size with re-entrancy epsilon guard.
    auto syncing = std::make_shared<bool>(false);
    auto syncBounds = [weakSv, weakFlick, weakInner, horizontal, both, syncing] {
        if (!weakSv || !weakFlick || !weakInner || *syncing) return;
        *syncing = true;
        double fw = weakFlick->width();
        double fh = weakFlick->height();
        if (!horizontal && !both) {
            if (fw > 0.0 && std::abs(weakInner->width() - fw) >= 0.5) {
                weakInner->setWidth(fw);
            }
            double targetH = std::max(fh, weakInner->implicitHeight());
            if (targetH > 0.0 && std::abs(weakInner->height() - targetH) >= 0.5) {
                weakInner->setHeight(targetH);
            }
        }
        if (horizontal && !both) {
            if (fh > 0.0 && std::abs(weakInner->height() - fh) >= 0.5) {
                weakInner->setHeight(fh);
            }
            double targetW = std::max(fw, weakInner->implicitWidth());
            if (targetW > 0.0 && std::abs(weakInner->width() - targetW) >= 0.5) {
                weakInner->setWidth(targetW);
            }
        }
        double cw = (!horizontal && !both) ? std::max(fw, 0.0) : std::max(weakInner->implicitWidth(), fw);
        double ch = (horizontal && !both) ? std::max(fh, 0.0) : std::max(weakInner->implicitHeight(), fh);
        if (weakSv->property("contentWidthOverride").isValid()) {
            if (std::abs(weakSv->property("contentWidthOverride").toDouble() - cw) >= 0.5) {
                weakSv->setProperty("contentWidthOverride", cw);
            }
            if (std::abs(weakSv->property("contentHeightOverride").toDouble() - ch) >= 0.5) {
                weakSv->setProperty("contentHeightOverride", ch);
            }
        } else {
            if (std::abs(weakFlick->property("contentWidth").toDouble() - cw) >= 0.5) {
                weakFlick->setProperty("contentWidth", cw);
            }
            if (std::abs(weakFlick->property("contentHeight").toDouble() - ch) >= 0.5) {
                weakFlick->setProperty("contentHeight", ch);
            }
        }
        *syncing = false;
    };

    QObject::connect(flick, &QQuickItem::widthChanged, sv, syncBounds);
    QObject::connect(flick, &QQuickItem::heightChanged, sv, syncBounds);
    QObject::connect(inner, &QQuickItem::implicitWidthChanged, sv, syncBounds);
    QObject::connect(inner, &QQuickItem::implicitHeightChanged, sv, syncBounds);

    // Cross-wheel translation (vertical wheel -> horizontal scroll).
    if (horizontal && props.crossWheel) {
        auto* filter = new BernInteractionFilter(flick);
        filter->handler = [weakFlick](QObject*, QEvent* ev) -> bool {
            if (ev->type() != QEvent::Wheel || !weakFlick) return false;
            auto* we = static_cast<QWheelEvent*>(ev);
            QPoint delta = we->angleDelta();
            if (delta.y() != 0 && delta.x() == 0) {
                double cur = weakFlick->property("contentX").toDouble();
                double maxX = std::max(0.0, weakFlick->property("contentWidth").toDouble() - weakFlick->width());
                double next = std::clamp(cur - static_cast<double>(delta.y()) * 0.5, 0.0, maxX);
                if (std::abs(next - cur) >= 0.5) {
                    weakFlick->setProperty("contentX", next);
                    we->accept();
                    return true;
                }
            }
            return false;
        };
        flick->installEventFilter(filter);
    }

    // Restore / save scroll offset by restoreKey.
    if (props.restoreKey && c.win) {
        auto lastKey = std::make_shared<std::string>();
        Win* win = c.win;
        Reactive::Run([weakFlick, lastKey, win, c, props, horizontal] {
            if (!weakFlick || !win) return;
            std::string key = R::KeyText(props.restoreKey(c));
            if (*lastKey == key) return;
            if (!lastKey->empty()) {
                double cur = weakFlick->property(horizontal ? "contentX" : "contentY").toDouble();
                win->scrollOffsets.Save(*lastKey, cur);
            }
            *lastKey = key;
            if (auto saved = win->scrollOffsets.Find(key)) {
                weakFlick->setProperty(horizontal ? "contentX" : "contentY", *saved);
            }
        });
        Reactive::OnCleanup([weakFlick, lastKey, win, horizontal] {
            if (weakFlick && win && !lastKey->empty()) {
                double cur = weakFlick->property(horizontal ? "contentX" : "contentY").toDouble();
                win->scrollOffsets.Save(*lastKey, cur);
            }
        });
    }

    auto info = std::make_shared<ScrollInfo>();
    info->flickable = flick;
    info->horizontal = horizontal;

    if (props.scrollKey && props.scrollTo) {
        auto mounted = std::make_shared<bool>(false);
        Reactive::Run([weakFlick, info, mounted, c, props, horizontal] {
            (void)props.scrollKey(c);
            if (!*mounted) {
                *mounted = true;
                return;
            }
            std::string key = R::KeyText(props.scrollTo(c));
            auto it = info->keyedItems.find(key);
            if (it != info->keyedItems.end() && it->second && weakFlick) {
                double target = horizontal ? it->second->x() : it->second->y();
                weakFlick->setProperty(horizontal ? "contentX" : "contentY", std::max(0.0, target));
            }
        });
    }

    p.Add(sv);
    Ctx innerCtx = c;
    innerCtx.scroll = info;
    if (children) children(Parent::Of(inner), innerCtx);
    syncBounds();
}

void Form(Parent const& p, Ctx const& c, Str title, FormProps props, Build children) {
    if (title && c.page) {
        c.page->PushTitle([c, title] { return title(c); }, c.shown);
    }
    auto buildFormBody = [props, children = std::move(children)](Parent const& bodyP, Ctx const& bodyC) {
        auto* col = new BernBoxItem(BoxMode::Column);
        col->fillWidth = true;
        col->gap = props.gap.value_or(16.0);
        col->padLeft = col->padRight = props.paddingX.value_or(20.0);
        col->padTop = col->padBottom = props.paddingY.value_or(16.0);
        bodyP.Add(col);
        if (children) children(Parent::Of(col), bodyC);
    };
    if (c.scroll && !c.scroll->horizontal) {
        buildFormBody(p, c);
        return;
    }
    ScrollProps sp;
    ScrollView(p, c, sp, std::move(buildFormBody));
}

void Section(Parent const& p, Ctx const& c, Str title, Str footer, SectionProps props, Build children) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->fillWidth = true;
    col->gap = 8.0;

    if (title) {
        TextProps tp;
        tp.content = title;
        tp.style = "headline";
        Text(Parent::Of(col), c, std::move(tp));
    }

    if (props.plain) {
        auto* body = new BernBoxItem(BoxMode::Column);
        body->fillWidth = true;
        body->gap = 8.0;
        body->padLeft = body->padRight = props.paddingX.value_or(0.0);
        body->padTop = body->padBottom = props.paddingY.value_or(0.0);
        Parent::Of(col).Add(body);
        if (children) children(Parent::OfList(body), c);
    } else {
        auto* card = CreateQmlItem("qrc:/Bern/BernCard.qml",
            "import QtQuick; Rectangle { radius: 8; border.width: 1; }");
        auto* body = new BernBoxItem(BoxMode::Column, card);
        body->fillWidth = true;
        body->gap = 8.0;
        body->padLeft = body->padRight = props.paddingX.value_or(16.0);
        body->padTop = body->padBottom = props.paddingY.value_or(12.0);
        if (card) {
            card->setProperty("bernFillW", true);
            QPointer<QQuickItem> weakCard(card);
            QPointer<BernBoxItem> weakBody(body);
            Reactive::Run([weakCard, c] {
                if (!weakCard) return;
                bool dark = IsDark(c.win);
                weakCard->setProperty("color", ColorOf(c.win, dark, Paint("surface.panel")));
                SetQmlProp(weakCard, "border.color", ColorOf(c.win, dark, Paint("control.border")));
            });
            auto syncCard = [weakCard, weakBody] {
                if (!weakCard || !weakBody) return;
                if (weakCard->width() > 0.0 && std::abs(weakBody->width() - weakCard->width()) >= 0.5) {
                    weakBody->setWidth(weakCard->width());
                }
                double bh = weakBody->implicitHeight();
                if (std::abs(weakBody->height() - bh) >= 0.5) weakBody->setHeight(bh);
                if (std::abs(weakCard->implicitWidth() - weakBody->implicitWidth()) >= 0.5) {
                    weakCard->setImplicitWidth(weakBody->implicitWidth());
                }
                if (std::abs(weakCard->implicitHeight() - bh) >= 0.5) {
                    weakCard->setImplicitHeight(bh);
                }
            };
            QObject::connect(card, &QQuickItem::widthChanged, card, syncCard);
            QObject::connect(body, &QQuickItem::implicitWidthChanged, card, syncCard);
            QObject::connect(body, &QQuickItem::implicitHeightChanged, card, syncCard);
            Parent::Of(col).Add(card);
            if (children) children(Parent::OfList(body), c);
            syncCard();
        } else {
            Parent::Of(col).Add(body);
            if (children) children(Parent::OfList(body), c);
        }
    }

    if (footer) {
        TextProps fp;
        fp.content = footer;
        fp.style = "footnote";
        fp.emphasis = "secondary";
        Text(Parent::Of(col), c, std::move(fp));
    }
    p.Add(col);
}

void SidebarSection(Parent const& p, Ctx const& c, Str title, Build children) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->fillWidth = true;
    col->gap = 2.0;
    col->padTop = 8.0;
    if (title) {
        TextProps tp;
        tp.content = title;
        tp.style = "caption";
        tp.emphasis = "secondary";
        Text(Parent::Of(col), c, std::move(tp));
    }
    p.Add(col);
    if (children) children(Parent::Of(col), c);
}

void List(Parent const& p, Ctx const& c, Build children) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->fillWidth = true;
    col->gap = 4.0;
    p.Add(col);
    if (children) children(Parent::OfList(col), c);
}

void PreviewList(Parent const& p, Ctx const& c, Get items, int key, char const* variable,
    double itemHeight, double gap, double moreHeight, Build item) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->fillWidth = true;
    col->fillHeight = true;
    col->gap = gap;
    p.Add(col);

    auto capCell = std::make_shared<Cell<int>>(10);
    QPointer<BernBoxItem> weak(col);
    col->onGeometry = [capCell, itemHeight, gap, moreHeight](QRectF const& r) {
        double h = r.height();
        if (h <= 0.0) return;
        double stride = std::max(1.0, itemHeight + gap);
        int maxFit = std::max(1, static_cast<int>(std::floor((h - moreHeight + gap) / stride)));
        capCell->Set(maxFit);
    };

    Parent region = Parent::Of(col).Sub();
    auto innerScope = std::make_shared<std::unique_ptr<Scope>>();
    Reactive::Run([region, innerScope, capCell, c, items, key, variable, item] {
        if (*innerScope) (*innerScope)->Dispose();
        region.Clear(true);
        *innerScope = std::make_unique<Scope>();
        int limit = capCell->Get();
        auto const& list = R::AsList(items(c));
        int count = static_cast<int>(list.size());
        int show = count <= limit ? count : std::max(0, limit);
        (*innerScope)->Run([&] {
            for (int i = 0; i < show; ++i) {
                Value row = list[static_cast<size_t>(i)];
                std::string k = R::KeyText(R::At(row, {key}));
                Ctx rowCtx = c.WithLocal(variable, [row] { return row; }).WithKey([k] { return k; });
                if (item) item(region, rowCtx);
            }
            if (count > show) {
                int remaining = count - show;
                TextProps tp;
                tp.content = [remaining](Ctx const&) {
                    return QStringLiteral("+%1").arg(remaining);
                };
                tp.style = "caption";
                tp.emphasis = "secondary";
                Text(region, c, std::move(tp));
            }
        });
    });
    Reactive::OnCleanup([innerScope] {
        if (*innerScope) (*innerScope)->Dispose();
    });
}

void Each(Parent const& p, Ctx const& c, EachProps props, Build item) {
    Parent region = p.Sub();
    struct RowSlot {
        std::string key;
        Cell<Value> value;
        Parent sub;
        std::unique_ptr<Scope> scope;
    };
    auto rowSlots = std::make_shared<std::unordered_map<std::string, std::shared_ptr<RowSlot>>>();
    auto order = std::make_shared<std::vector<std::string>>();

    Reactive::Run([region, rowSlots, order, c, props, item] {
        auto const& list = R::AsList(props.items(c));
        std::vector<std::string> nextOrder;
        nextOrder.reserve(list.size());
        std::unordered_set<std::string> seen;

        for (auto const& row : list) {
            std::string k = R::KeyText(R::At(row, {props.key}));
            if (!seen.insert(k).second) continue;
            nextOrder.push_back(k);

            if (auto it = rowSlots->find(k); it != rowSlots->end()) {
                it->second->value.Set(row);
            } else {
                auto slot = std::make_shared<RowSlot>();
                slot->key = k;
                slot->value = Cell<Value>(row);
                slot->sub = region.Sub();
                slot->scope = std::make_unique<Scope>();
                auto valCell = slot->value;
                Ctx rowCtx = c.WithLocal(props.variable ? props.variable : "item",
                                  [valCell] { return valCell.Get(); })
                                 .WithKey([k] { return k; });
                slot->scope->Run([&] {
                    if (item) item(slot->sub, rowCtx);
                });
                (*rowSlots)[k] = slot;
            }
        }

        // Remove deleted keys.
        for (auto it = rowSlots->begin(); it != rowSlots->end();) {
            if (!seen.contains(it->first)) {
                if (it->second->scope) it->second->scope->Dispose();
                region.Remove(it->second->sub);
                it = rowSlots->erase(it);
            } else {
                ++it;
            }
        }

        if (*order != nextOrder) {
            std::vector<Parent> orderedParents;
            orderedParents.reserve(nextOrder.size());
            for (auto const& k : nextOrder) {
                orderedParents.push_back((*rowSlots)[k]->sub);
            }
            region.Reorder(orderedParents);
            *order = std::move(nextOrder);
        }
    });

    Reactive::OnCleanup([rowSlots, region] {
        for (auto& [_, slot] : *rowSlots) {
            if (slot->scope) slot->scope->Dispose();
        }
        rowSlots->clear();
        region.Clear(true);
    });
}

// --- Query & OwnQuery ---

/// Wire phases: 0 idle, 1 loading, 2 ready, 3 refreshing, 4 failed.
struct QueryState {
    uint64_t version = 0;
    uint8_t phase = 0;
    std::optional<Value> data;
    std::optional<Failure> error;
    bool operator==(QueryState const& other) const {
        return version == other.version && phase == other.phase && data == other.data &&
               (error.has_value() == other.error.has_value()) &&
               (!error || error->message == other.error->message);
    }
};

static std::optional<QueryState> DecodeQueryState(Bytes const& bytes, BType const& resultType) {
    try {
        Reader qr(bytes);
        QueryState next;
        next.version = qr.U64();
        next.phase = qr.U8();
        auto const& types = app->catalog.types;
        if (next.phase == 2 || next.phase == 3) {
            next.data = Codec::Decode(resultType, types, qr);
        } else if (next.phase == 4) {
            if (qr.U8() == 1) next.data = Codec::Decode(resultType, types, qr);
            std::string code = qr.Text();
            std::string msg = qr.Text();
            next.error = Failure{std::move(code), std::move(msg)};
        }
        return next;
    } catch (DecodeError const&) {
        return std::nullopt;
    }
}

Build OwnQuery(Ctx const& c, QueryProps props, Build body) {
    auto stateCell = std::make_shared<Cell<QueryState>>(QueryState{});
    auto subId = std::make_shared<uint64_t>(0);

    if (!app || props.query < 0 || static_cast<size_t>(props.query) >= app->catalog.commands.size()) {
        return [](Parent const&, Ctx const&) {};
    }
    BType resultType = app->catalog.commands[static_cast<size_t>(props.query)].result;

    auto receive = [stateCell, resultType](Bytes const& bytes) {
        if (auto next = DecodeQueryState(bytes, resultType)) {
            if (next->version >= stateCell->Peek().version) {
                Reactive::Batch([&] { stateCell->Set(std::move(*next)); });
            }
        }
    };

    if (Host::handle && c.win) {
        auto reply = Host::Take(bern_query_open(Host::handle, static_cast<uint32_t>(c.win->kind),
            c.win->generation, static_cast<uint32_t>(props.query)));
        Reader r(reply);
        if (auto fail = Host::Status(reply, r)) {
            QueryState next;
            next.phase = 4;
            next.error = *fail;
            stateCell->Set(std::move(next));
        } else {
            uint64_t sub = r.U64();
            *subId = sub;
            Host::queries[sub] = receive;
        }
    }

    Reactive::Run([subId, stateCell, receive, c, props] {
        if (*subId == 0 || !Host::handle || !app) return;
        if (props.query < 0 || static_cast<size_t>(props.query) >= app->catalog.commands.size()) return;
        auto const& cmd = app->catalog.commands[static_cast<size_t>(props.query)];
        Writer w;
        for (size_t i = 0; i < props.params.size() && i < cmd.params.size(); ++i) {
            Codec::Encode(props.params[i](c), cmd.params[i], app->catalog.types, w);
        }
        auto reply = Host::Take(bern_query_request(Host::handle, *subId, w.bytes.data(), w.bytes.size()));
        Reader r(reply);
        if (auto fail = Host::Status(reply, r)) {
            QueryState next;
            next.phase = 4;
            next.error = *fail;
            stateCell->Set(std::move(next));
        } else if (reply.size() > 1) {
            receive(Bytes(reply.begin() + 1, reply.end()));
        }
    });

    Reactive::OnCleanup([subId] {
        if (*subId != 0) {
            Host::queries.erase(*subId);
            if (Host::handle) bern_query_close(Host::handle, *subId);
            *subId = 0;
        }
    });

    return [stateCell, resultType, props = std::move(props), body = std::move(body)](Parent const& p, Ctx const& ctx) {
        Parent region = p.Sub();
        auto innerScope = std::make_shared<std::unique_ptr<Scope>>();
        Reactive::Run([region, innerScope, stateCell, resultType, ctx, props, body] {
            if (*innerScope) (*innerScope)->Dispose();
            region.Clear(true);
            *innerScope = std::make_unique<Scope>();
            auto st = stateCell->Get();
            (*innerScope)->Run([&] {
                if (st.phase == 0 || st.phase == 1) {
                    if (props.statusHeader) props.statusHeader(region, ctx);
                    if (props.skeleton) {
                        props.skeleton(region, ctx);
                    } else {
                        ProgressProps pp;
                        pp.label = props.loading;
                        Progress(region, ctx, std::move(pp));
                    }
                } else if (st.phase == 4 && !st.data) {
                    if (props.statusHeader) props.statusHeader(region, ctx);
                    EmptyStateProps ep;
                    ep.title = props.failed ? props.failed : [](Ctx const&) { return Text::Tr("bern.alert.failed"); };
                    ep.message = [err = st.error ? st.error->message : std::string()](Ctx const&) { return Wide(err); };
                    ep.icon = props.icon;
                    EmptyState(region, ctx, std::move(ep), nullptr);
                } else if (st.data) {
                    Value val = *st.data;
                    bool isEmpty = (val.kind == Value::Kind::List && resultType.kind == BType::Kind::List &&
                                    val.Items().empty());
                    if (val.kind == Value::Kind::Optional) {
                        auto some = R::Some(val);
                        if (!some) isEmpty = true;
                        else val = *some;
                    }
                    if (isEmpty && props.empty) {
                        if (props.statusHeader) props.statusHeader(region, ctx);
                        EmptyStateProps ep;
                        ep.title = props.empty;
                        ep.icon = props.icon;
                        EmptyState(region, ctx, std::move(ep), nullptr);
                    } else {
                        Ctx bound = ctx.WithLocal(props.variable ? props.variable : "item", [val] { return val; });
                        if (body) body(region, bound);
                    }
                }
            });
        });
        Reactive::OnCleanup([innerScope] {
            if (*innerScope) (*innerScope)->Dispose();
        });
    };
}

void Query(Parent const& p, Ctx const& c, QueryProps props, Build body) {
    auto draw = OwnQuery(c, std::move(props), std::move(body));
    draw(p, c);
}

void SplitPane(Parent const& p, Ctx const& c, SplitPaneProps props, Build first, Build second) {
    static constexpr char const* kFallbackSplitQml = R"QML(
import QtQuick
import QtQuick.Controls
SplitView {
    id: root
    orientation: Qt.Horizontal
}
)QML";

    QQuickItem* split = CreateQmlItem("qrc:/Bern/BernSplitPane.qml", kFallbackSplitQml);
    if (!split) {
        // Graceful fallback to Box layout if QML component unavailable.
        auto* row = new BernBoxItem(props.vertical ? BoxMode::Column : BoxMode::Row);
        row->fillWidth = true;
        row->fillHeight = true;
        p.Add(row);
        if (first) first(Parent::Of(row), c);
        if (second) second(Parent::Of(row), c);
        return;
    }

    split->setProperty("bernFillW", true);
    split->setProperty("bernFillH", true);
    split->setProperty("orientation", props.vertical ? Qt::Vertical : Qt::Horizontal);

    QQuickItem* firstHost = qobject_cast<QQuickItem*>(split->property("firstHost").value<QObject*>());
    QQuickItem* secondHost = qobject_cast<QQuickItem*>(split->property("secondHost").value<QObject*>());

    auto* pane1 = new BernBoxItem(BoxMode::Layers, firstHost ? firstHost : split);
    pane1->fillWidth = true;
    pane1->fillHeight = true;
    auto* pane2 = new BernBoxItem(BoxMode::Layers, secondHost ? secondHost : split);
    pane2->fillWidth = true;
    pane2->fillHeight = true;

    auto bindHost = [](QQuickItem* host, BernBoxItem* pane) {
        if (!host || !pane) return;
        QPointer<QQuickItem> wh(host);
        QPointer<BernBoxItem> wp(pane);
        auto sync = [wh, wp] {
            if (wh && wp) {
                wp->setWidth(wh->width());
                wp->setHeight(wh->height());
            }
        };
        QObject::connect(host, &QQuickItem::widthChanged, host, sync);
        QObject::connect(host, &QQuickItem::heightChanged, host, sync);
        sync();
    };
    bindHost(firstHost, pane1);
    bindHost(secondHost, pane2);

    QPointer<QQuickItem> weakSplit(split);
    Reactive::Run([weakSplit, c, props] {
        if (!weakSplit) return;
        if (props.minFirst.Given()) weakSplit->setProperty("firstMinSize", props.minFirst.Now(c));
        if (props.minSecond.Given()) weakSplit->setProperty("secondMinSize", props.minSecond.Now(c));
        if (props.ratio) {
            double r = std::clamp(R::AsDouble(c.Read(*props.ratio)), 0.05, 0.95);
            if (std::abs(weakSplit->property("ratio").toDouble() - r) > 0.002) {
                weakSplit->setProperty("ratio", r);
            }
        }
    });

    if (props.ratio) {
        Field ratioField = *props.ratio;
        ConnectQml(split, SIGNAL(ratioChangedByUser(double)), split, [c, ratioField](double r) {
            c.Write(ratioField, Value::Float(std::clamp(r, 0.05, 0.95)));
        });
    }

    p.Add(split);
    if (first) first(Parent::Of(pane1), c);
    if (second) second(Parent::Of(pane2), c);
}

// ---------------------------------------------------------------------------
// Navigation: SplitView, SidebarItem, Navigation, NavLink, Adaptive, Tabs, Inspector

void SplitView(Parent const& p, Ctx const& c, SplitViewProps props, Build searchResults,
    Build header, Build footer, Build sidebar, Build detail, Build detailFooter) {
    auto* root = new BernBoxItem(BoxMode::Row);
    root->fillWidth = true;
    root->fillHeight = true;
    root->gap = 0.0;

    double sidebarWidth = props.width.value_or(240.0);
    auto* sidebarPanel = CreateQmlItem("qrc:/Bern/BernSurface.qml",
        "import QtQuick; Rectangle { clip: true; }");
    auto* sidebarCol = new BernBoxItem(BoxMode::Column, sidebarPanel);
    sidebarCol->fillWidth = true;
    sidebarCol->fillHeight = true;
    sidebarCol->gap = 4.0;
    sidebarCol->padLeft = sidebarCol->padRight = 8.0;
    sidebarCol->padTop = sidebarCol->padBottom = 8.0;

    if (sidebarPanel) {
        sidebarPanel->setProperty("bernFixedW", sidebarWidth);
        sidebarPanel->setProperty("bernFillH", true);
        QPointer<QQuickItem> weakSp(sidebarPanel);
        QPointer<BernBoxItem> weakSc(sidebarCol);
        QObject::connect(sidebarPanel, &QQuickItem::widthChanged, sidebarPanel, [weakSp, weakSc] {
            if (weakSp && weakSc) weakSc->setWidth(weakSp->width());
        });
        QObject::connect(sidebarPanel, &QQuickItem::heightChanged, sidebarPanel, [weakSp, weakSc] {
            if (weakSp && weakSc) weakSc->setHeight(weakSp->height());
        });
        Reactive::Run([weakSp, c, props] {
            if (!weakSp) return;
            bool dark = IsDark(c.win);
            if (props.sidebarStyle && props.sidebarStyle->draws) {
                ApplyStyle(weakSp, c.win, props.sidebarStyle);
            } else {
                weakSp->setProperty("color", ColorOf(c.win, dark, Paint("surface.panel")));
            }
            if (props.collapsed) {
                bool col = R::Truthy(c.Read(*props.collapsed));
                weakSp->setVisible(!col);
            }
        });
    }

    auto reg = std::make_shared<SidebarRegistry>();
    reg->selection = props.selection;
    reg->win = c.win;

    Ctx sideCtx = c.WithShell();
    sideCtx.sidebar = reg;

    if (header) header(Parent::Of(sidebarCol), sideCtx);
    if (props.search) Search(Parent::Of(sidebarCol), sideCtx, *props.search, searchResults);

    ScrollProps sideScroll;
    ScrollView(Parent::Of(sidebarCol), sideCtx, sideScroll, [sidebar](Parent const& sp, Ctx const& sc) {
        auto* listCol = new BernBoxItem(BoxMode::Column);
        listCol->fillWidth = true;
        listCol->gap = 2.0;
        sp.Add(listCol);
        if (sidebar) sidebar(Parent::Of(listCol), sc);
    });

    if (footer) footer(Parent::Of(sidebarCol), sideCtx);

    // Detail column: optional header + content + optional detailFooter
    auto* detailCol = new BernBoxItem(BoxMode::Column);
    detailCol->fillWidth = true;
    detailCol->fillHeight = true;
    detailCol->gap = 0.0;

    auto detailPage = std::make_shared<Page>();
    detailPage->win = c.win;
    Ctx detailCtx = c.WithShell().WithPage(detailPage);
    detailCtx.sidebar = reg;

    if (props.titled) {
        detailPage->PushTitle([reg, c] {
            reg->version.Track();
            Value sel = c.Read(reg->selection);
            for (auto const& e : reg->entries) {
                if (e.value == sel) return e.label;
            }
            return QString();
        }, c.shown);
    }

    QQuickItem* headerBar = Header(detailPage, nullptr, true, c.win);
    if (headerBar) Parent::Of(detailCol).Add(headerBar);

    auto* detailContent = new BernBoxItem(BoxMode::Layers);
    detailContent->fillWidth = true;
    detailContent->fillHeight = true;
    Parent::Of(detailCol).Add(detailContent);
    if (detail) detail(Parent::Of(detailContent), detailCtx);
    if (detailFooter) detailFooter(Parent::Of(detailCol), detailCtx);

    // Subtle 1px divider between sidebar and detail.
    auto* sep = CreateQmlItem("qrc:/Bern/BernDivider.qml", "import QtQuick; Rectangle { implicitWidth: 1; }");
    if (sep) {
        sep->setProperty("bernFixedW", 1.0);
        sep->setProperty("bernFillH", true);
        QPointer<QQuickItem> weakSep(sep);
        Reactive::Run([weakSep, c, props] {
            if (!weakSep) return;
            weakSep->setProperty("color", ColorOf(c.win, IsDark(c.win), Paint("control.border")));
            if (props.collapsed) weakSep->setVisible(!R::Truthy(c.Read(*props.collapsed)));
        });
    }

    if (sidebarPanel) Parent::Of(root).Add(sidebarPanel);
    else Parent::Of(root).Add(sidebarCol);
    if (sep) Parent::Of(root).Add(sep);
    Parent::Of(root).Add(detailCol);
    p.Add(root);

    // Register sidebar control for CLI `ui.select`.
    if (props.id) {
        Actions act;
        act.select = [reg, c](std::string const& opt) -> bool {
            for (auto const& e : reg->entries) {
                if (e.name == opt || Utf8(e.label) == opt) {
                    c.Write(reg->selection, e.value);
                    return true;
                }
            }
            return false;
        };
        act.value = [reg, c]() -> std::optional<std::string> {
            Value sel = c.Peek(reg->selection);
            for (auto const& e : reg->entries) {
                if (e.value == sel) return e.name;
            }
            return std::nullopt;
        };
        Controls::Register(c, props.id, "sidebar", [] { return QStringLiteral("Sidebar"); },
            [] { return true; }, std::move(act));
    }
}

void SidebarItem(Parent const& p, Ctx const& c, SidebarItemProps props) {
    static constexpr char const* kFallbackItemQml = R"QML(
import QtQuick
import QtQuick.Controls
ItemDelegate {
    id: root
    implicitHeight: 34
    highlighted: bernSelected
    property bool bernSelected: false
}
)QML";

    QQuickItem* item = CreateQmlItem("qrc:/Bern/BernSidebarItem.qml", kFallbackItemQml);
    if (!item) return;
    item->setProperty("bernFillW", true);

    int64_t entryId = 0;
    if (c.sidebar) {
        entryId = c.sidebar->nextId++;
        SidebarEntry entry;
        entry.id = entryId;
        entry.item = item;
        c.sidebar->entries.push_back(std::move(entry));
        c.sidebar->version.Bump();
        auto reg = c.sidebar;
        Reactive::OnCleanup([reg, entryId] {
            std::erase_if(reg->entries, [entryId](SidebarEntry const& e) { return e.id == entryId; });
            reg->version.Bump();
        });
    }

    QPointer<QQuickItem> weak(item);
    Reactive::Run([weak, c, props, entryId] {
        if (!weak) return;
        Value val = props.value ? props.value(c) : Value::Unit();
        QString label = props.label ? props.label(c) : QString();
        std::string name = ResolveVariantName(props.name, c);
        bool selected = c.sidebar && (c.Read(c.sidebar->selection) == val);
        int badge = props.badge ? static_cast<int>(std::lround(R::AsDouble(props.badge(c)))) : 0;

        weak->setProperty("text", badge > 0 ? QStringLiteral("%1 (%2)").arg(label).arg(badge) : label);
        weak->setProperty("bernSelected", selected);
        weak->setProperty("highlighted", selected);
        if (props.icon && *props.icon) {
            QColor fg = ColorOf(c.win, IsDark(c.win), Paint(selected ? "text.on_accent" : "icon.primary"));
            SetQmlProp(weak, "icon.color", QColor(Qt::transparent));
            SetQmlProp(weak, "icon.source", QUrl(IconUrl(props.icon, fg, 16)));
        }
        if (props.style) ApplyStyle(weak, c.win, props.style, false, false, selected);

        if (c.sidebar) {
            for (auto& e : c.sidebar->entries) {
                if (e.id == entryId) {
                    e.value = val;
                    e.name = name;
                    e.label = label;
                    e.badge = badge;
                    break;
                }
            }
            c.sidebar->version.Bump();
        }
    });

    ConnectQml(item, SIGNAL(clicked()), item, [c, props] {
        if (c.sidebar && props.value) {
            c.Write(c.sidebar->selection, props.value(c));
        }
    });

    p.Add(item);
}

void Navigation(Parent const& p, Ctx const& c, char const* id, Field path, Build rootBuild,
    char const* var, Build destination) {
    auto* host = new BernBoxItem(BoxMode::Layers);
    host->fillWidth = true;
    host->fillHeight = true;
    p.Add(host);

    auto rootShown = Cell<bool>(true);
    Parent rootRegion = Parent::Of(host).Sub();
    Ctx rootCtx = c.WithNav(path).WithShown(rootShown);
    if (rootBuild) rootBuild(rootRegion, rootCtx);

    Parent destRegion = Parent::Of(host).Sub();
    auto destScope = std::make_shared<std::unique_ptr<Scope>>();

    Reactive::Run([host, rootRegion, rootShown, destRegion, destScope, c, path, var, destination]() mutable {
        auto const& stack = R::AsList(c.Read(path));
        bool hasDest = !stack.empty();
        rootShown.Set(!hasDest);
        std::vector<QQuickItem*> rootEls;
        if (rootRegion.region) rootRegion.region->Elements(rootEls);
        for (QQuickItem* el : rootEls) {
            if (el) el->setVisible(!hasDest);
        }

        if (*destScope) (*destScope)->Dispose();
        destRegion.Clear(true);
        if (!hasDest) return;

        *destScope = std::make_unique<Scope>();
        Value top = stack.back();
        (*destScope)->Run([&] {
            auto destPage = c.page ? c.page : std::make_shared<Page>();
            destPage->PushBack([c, path] {
                auto const& cur = R::AsList(c.Peek(path));
                if (cur.empty()) return;
                Values trimmed(cur.begin(), cur.end() - 1);
                c.Write(path, Value::List(std::move(trimmed)));
            }, c.shown);
            Ctx dCtx = c.WithNav(path).WithPage(destPage).WithLocal(var ? var : "route", [top] { return top; });
            if (destination) destination(destRegion, dCtx);
        });
    });

    Reactive::OnCleanup([destScope] {
        if (*destScope) (*destScope)->Dispose();
    });

    if (id && *id) {
        Actions act;
        act.back = [c, path]() -> bool {
            auto const& cur = R::AsList(c.Peek(path));
            if (cur.empty()) return false;
            Values trimmed(cur.begin(), cur.end() - 1);
            c.Write(path, Value::List(std::move(trimmed)));
            return true;
        };
        Controls::Register(c, id, "navigation", [] { return QStringLiteral("Navigation"); },
            [] { return true; }, std::move(act));
    }
}

void NavLink(Parent const& p, Ctx const& c, char const* id, Get route, Str label, Build children) {
    ButtonProps bp;
    bp.id = id ? id : "";
    bp.label = label;
    bp.prominence = "plain";
    bp.action = [route](Ctx const& ctx) {
        if (!ctx.nav || !route) return;
        Values next = R::AsList(ctx.Peek(*ctx.nav));
        next.push_back(route(ctx));
        ctx.Write(*ctx.nav, Value::List(std::move(next)));
    };
    ContentButton(p, c, std::move(bp), std::move(children));
}

void Adaptive(Parent const& p, Ctx const& c, char const* /*id*/, std::array<Build, 4> layouts) {
    Parent region = p.Sub();
    auto activeIdx = std::make_shared<int>(-1);
    auto innerScope = std::make_shared<std::unique_ptr<Scope>>();

    Reactive::Run([region, activeIdx, innerScope, c, layouts] {
        std::string sz = c.win ? c.win->size.Get() : std::string("expanded");
        int wanted = 2;
        if (sz == "compact") wanted = 0;
        else if (sz == "medium") wanted = 1;
        else if (sz == "expanded") wanted = 2;
        else if (sz == "large") wanted = 3;

        int chosen = -1;
        for (int i = wanted; i < 4; ++i) {
            if (layouts[static_cast<size_t>(i)]) { chosen = i; break; }
        }
        if (chosen < 0) {
            for (int i = wanted - 1; i >= 0; --i) {
                if (layouts[static_cast<size_t>(i)]) { chosen = i; break; }
            }
        }
        if (chosen == *activeIdx) return;
        *activeIdx = chosen;
        if (*innerScope) (*innerScope)->Dispose();
        region.Clear(true);
        if (chosen >= 0 && layouts[static_cast<size_t>(chosen)]) {
            *innerScope = std::make_unique<Scope>();
            (*innerScope)->Run([&] { layouts[static_cast<size_t>(chosen)](region, c); });
        }
    });

    Reactive::OnCleanup([innerScope] {
        if (*innerScope) (*innerScope)->Dispose();
    });
}

void Tabs(Parent const& p, Ctx const& c, TabsProps props, Build tabsBuild, std::optional<TabAccessory> accessory) {
    auto* col = new BernBoxItem(BoxMode::Column);
    col->fillWidth = true;
    col->fillHeight = true;
    col->gap = 0.0;

    static constexpr char const* kFallbackTabBarQml = R"QML(
import QtQuick
import QtQuick.Controls
TabBar {
    id: root
    implicitHeight: 38
}
)QML";

    auto* topRow = new BernBoxItem(BoxMode::Row);
    topRow->fillWidth = true;
    topRow->crossV = Align::Center;
    topRow->gap = 8.0;

    QQuickItem* tabBar = CreateQmlItem("qrc:/Bern/BernTabBar.qml", kFallbackTabBarQml);
    if (tabBar) {
        tabBar->setProperty("bernFillW", true);
        Parent::Of(topRow).Add(tabBar);
    }

    if (accessory && accessory->build) {
        QQuickItem* accContainer = tabBar ? qobject_cast<QQuickItem*>(tabBar->property("accessoryHost").value<QObject*>()) : nullptr;
        auto* accHost = new BernBoxItem(BoxMode::Row, accContainer);
        accHost->crossV = Align::Center;
        if (!accContainer) Parent::Of(topRow).Add(accHost);
        if (accessory->shown) {
            PresentWhen(Parent::Of(accHost), c, accessory->shown, accessory->build);
        } else {
            accessory->build(Parent::Of(accHost), c);
        }
    }

    Parent::Of(col).Add(topRow);

    auto* contentHost = new BernBoxItem(BoxMode::Layers);
    contentHost->fillWidth = true;
    contentHost->fillHeight = true;
    Parent::Of(col).Add(contentHost);
    p.Add(col);

    auto reg = std::make_shared<TabsRegistry>();
    reg->selection = props.selection;

    Ctx tabsCtx = c.WithShell();
    tabsCtx.tabs = reg;
    auto* dummy = new BernBoxItem(BoxMode::Free, col);
    dummy->setVisible(false);
    if (tabsBuild) tabsBuild(Parent::Of(dummy), tabsCtx);

    if (tabBar && tabBar->metaObject()->indexOfSignal("tabSelected(int)") >= 0) {
        ConnectQml(tabBar, SIGNAL(tabSelected(int)), tabBar, [reg, tabsCtx, props](int index) {
            if (index >= 0 && static_cast<size_t>(index) < reg->entries.size()) {
                tabsCtx.Write(props.selection, reg->entries[static_cast<size_t>(index)].value);
            }
        });
    }

    QPointer<QQuickItem> weakBar(tabBar);
    Parent contentRegion = Parent::Of(contentHost).Sub();
    auto contentScope = std::make_shared<std::unique_ptr<Scope>>();
    auto currentTabId = std::make_shared<int64_t>(-1);

    Reactive::Run([weakBar, reg, contentRegion, contentScope, currentTabId, tabsCtx, props] {
        reg->version.Track();
        Value sel = tabsCtx.Read(props.selection);

        QVariantList model;
        int activeIndex = -1;
        int64_t matchedId = -1;
        TabEntry const* matchedEntry = nullptr;

        for (size_t i = 0; i < reg->entries.size(); ++i) {
            auto const& entry = reg->entries[i];
            bool isSel = (entry.value == sel);
            if (isSel) {
                activeIndex = static_cast<int>(i);
                matchedId = entry.id;
                matchedEntry = &entry;
            }
            QVariantMap row;
            row.insert(QStringLiteral("title"), entry.spec.iconOnly ? QString() : entry.label);
            if (entry.spec.icon && *entry.spec.icon) {
                QColor fg = ColorOf(tabsCtx.win, IsDark(tabsCtx.win), Paint(isSel ? "accent" : "icon.primary"));
                row.insert(QStringLiteral("iconSource"), IconUrl(entry.spec.icon, fg, 16));
            }
            row.insert(QStringLiteral("enabled"), true);
            model.push_back(row);
        }

        if (weakBar && weakBar->property("tabs").isValid()) {
            weakBar->setProperty("tabs", model);
            if (activeIndex >= 0) weakBar->setProperty("currentIndex", activeIndex);
        }

        if (matchedId != *currentTabId) {
            *currentTabId = matchedId;
            if (*contentScope) (*contentScope)->Dispose();
            contentRegion.Clear(true);
            if (matchedEntry && matchedEntry->spec.build) {
                *contentScope = std::make_unique<Scope>();
                (*contentScope)->Run([&] { matchedEntry->spec.build(contentRegion, tabsCtx); });
            }
        }
    });

    Reactive::OnCleanup([contentScope] {
        if (*contentScope) (*contentScope)->Dispose();
    });

    if (props.id) {
        Actions act;
        act.select = [reg, c, props](std::string const& opt) -> bool {
            for (auto const& e : reg->entries) {
                if (e.name == opt || Utf8(e.label) == opt) {
                    c.Write(props.selection, e.value);
                    return true;
                }
            }
            return false;
        };
        Controls::Register(c, props.id, "tabs", [] { return QStringLiteral("Tabs"); },
            [] { return true; }, std::move(act));
    }
}

void Tab(Parent const& /*p*/, Ctx const& c, TabSpec spec) {
    if (!c.tabs) return;
    auto reg = c.tabs;
    int64_t id = reg->nextId++;
    TabEntry entry;
    entry.id = id;
    entry.spec = spec;
    reg->entries.push_back(std::move(entry));
    reg->version.Bump();

    Reactive::Run([reg, id, c, spec] {
        Value val = spec.value ? spec.value(c) : Value::Unit();
        QString label = spec.label ? spec.label(c) : QString();
        std::string name = ResolveVariantName(spec.name, c);
        for (auto& e : reg->entries) {
            if (e.id == id) {
                e.value = val;
                e.label = label;
                e.name = name;
                break;
            }
        }
        reg->version.Bump();
    });

    Reactive::OnCleanup([reg, id] {
        std::erase_if(reg->entries, [id](TabEntry const& e) { return e.id == id; });
        reg->version.Bump();
    });
}

void Inspector(Parent const& p, Ctx const& c, InspectorProps props, Build content, Build inspector) {
    auto* row = new BernBoxItem(BoxMode::Row);
    row->fillWidth = true;
    row->fillHeight = true;
    row->gap = 0.0;

    auto* mainPane = new BernBoxItem(BoxMode::Layers);
    mainPane->fillWidth = true;
    mainPane->fillHeight = true;
    Parent::Of(row).Add(mainPane);
    if (content) content(Parent::Of(mainPane), c);

    auto* sidePane = new BernBoxItem(BoxMode::Column);
    sidePane->fixedWidth = props.width.value_or(300.0);
    sidePane->fillHeight = true;
    Parent::Of(row).Add(sidePane);
    if (inspector) inspector(Parent::Of(sidePane), c);

    QPointer<BernBoxItem> weakSide(sidePane);
    Reactive::Run([weakSide, c, props] {
        if (!weakSide) return;
        bool shown = props.presented ? R::Truthy(c.Read(*props.presented)) : true;
        weakSide->setVisible(shown);
    });

    p.Add(row);
}

// ---------------------------------------------------------------------------
// Structural & chrome helpers: Spacer, Divider, WindowDragArea, WindowButtons,
// FocusRegion, Toolbar, LeadingToolbar, Header

void Spacer(Parent const& p) {
    auto* sp = new BernBoxItem(BoxMode::Free);
    sp->isSpacer = true;
    sp->setProperty("bernSpacer", true);
    p.Add(sp);
}

void Divider(Parent const& p, Ctx const& c) {
    bool inRow = p.IsHorizontal();
    QQuickItem* line = CreateQmlItem("qrc:/Bern/BernDivider.qml",
        "import QtQuick; Rectangle { implicitWidth: 1; implicitHeight: 1; }");
    if (!line) return;
    if (inRow) {
        line->setProperty("bernFixedW", 1.0);
        line->setProperty("bernFillH", true);
    } else {
        line->setProperty("bernFillW", true);
        line->setProperty("bernFixedH", 1.0);
    }
    QPointer<QQuickItem> weak(line);
    Reactive::Run([weak, c] {
        if (!weak) return;
        weak->setProperty("color", ColorOf(c.win, IsDark(c.win), Paint("control.border")));
    });
    p.Add(line);
}

void WindowDragArea(Parent const& p, Ctx const& c, Build children) {
    auto* area = new BernBoxItem(BoxMode::Layers);
    area->fillWidth = true;
    area->setAcceptedMouseButtons(Qt::LeftButton);

    auto* filter = new BernInteractionFilter(area);
    Win* win = c.win;
    filter->handler = [win](QObject*, QEvent* ev) -> bool {
        if (!win || !win->window) return false;
        if (ev->type() == QEvent::MouseButtonPress) {
            auto* me = static_cast<QMouseEvent*>(ev);
            if (me->button() == Qt::LeftButton) {
                me->accept();
                if (!(win->window->windowStates() & Qt::WindowFullScreen)) {
                    win->window->startSystemMove();
                }
                return true;
            }
        } else if (ev->type() == QEvent::MouseButtonDblClick) {
            auto* me = static_cast<QMouseEvent*>(ev);
            if (me->button() == Qt::LeftButton) {
                auto const& def = win->Def();
                // Utility palettes, modal dialogs, fixed-size windows, and fullscreen
                // windows must not toggle maximize when double-clicking their drag handle.
                if (def.utility || def.dialog || def.resizable != 0 ||
                    (win->window->windowStates() & Qt::WindowFullScreen)) {
                    me->accept();
                    return true;
                }
                me->accept();
                if (win->window->windowStates() & Qt::WindowMaximized) {
                    win->window->showNormal();
                } else {
                    win->window->showMaximized();
                }
                return true;
            }
        }
        return false;
    };
    area->installEventFilter(filter);
    p.Add(area);
    if (children) children(Parent::Of(area), c);
}

void WindowButtons(Parent const& p, Ctx const& c) {
    auto* row = new BernBoxItem(BoxMode::Row);
    row->gap = 2.0;
    row->crossV = Align::Center;
    Win* win = c.win;
    bool canMaximize = !win || (!win->Def().utility && !win->Def().dialog && win->Def().resizable == 0);
    bool canMinimize = !win || !win->Def().dialog;

    auto makeCapBtn = [&](std::function<char const*()> iconFn, std::function<void()> onClick) {
        static constexpr char const* kCapQml = R"QML(
import QtQuick
import QtQuick.Controls
ToolButton {
    implicitWidth: 32
    implicitHeight: 26
}
)QML";
        QQuickItem* btn = CreateQmlItem("qrc:/Bern/BernButton.qml", kCapQml);
        if (!btn) return;
        btn->setProperty("bernFixedW", 32.0);
        btn->setProperty("bernFixedH", 26.0);
        btn->setProperty("prominence", QStringLiteral("quiet"));
        btn->setProperty("cornerRadius", 4.0);
        btn->setProperty("iconPx", 14);
        QPointer<QQuickItem> weak(btn);
        Reactive::Run([weak, c, iconFn = std::move(iconFn)] {
            if (!weak) return;
            B::themeTick.Get();
            QColor fg = ColorOf(c.win, IsDark(c.win), Paint("icon.primary"));
            char const* iconName = iconFn ? iconFn() : "window.close";
            weak->setProperty("iconSource", QUrl(IconUrl(iconName, fg, 14)));
        });
        ConnectQml(btn, SIGNAL(clicked()), btn, [onClick = std::move(onClick)] { onClick(); });
        Parent::Of(row).Add(btn);
    };

    if (canMinimize) {
        makeCapBtn([] { return "window.minimize"; }, [win] {
            if (win && win->window) win->window->showMinimized();
        });
    }
    if (canMaximize) {
        makeCapBtn([win] {
            bool maxOrFull = win && (win->maximized.Get() || win->fullscreen.Get());
            return maxOrFull ? "window.restore" : "window.maximize";
        }, [win] {
            if (!win || !win->window) return;
            Qt::WindowStates st = win->window->windowStates();
            if (st & (Qt::WindowMaximized | Qt::WindowFullScreen)) {
                win->window->showNormal();
            } else {
                win->window->showMaximized();
            }
        });
    }
    makeCapBtn([] { return "window.close"; }, [win] {
        if (win && win->window) win->window->close();
    });

    p.Add(row);
}

void FocusRegion(Parent const& p, Ctx const& c, Build children) {
    auto* box = new BernBoxItem(BoxMode::Layers);
    box->setFlag(QQuickItem::ItemIsFocusScope, true);
    p.Add(box);
    if (children) children(Parent::Of(box), c);
}

void Toolbar(Parent const& p, Ctx const& c, Build children) {
    if (c.page) {
        if (auto* holder = c.page->AddTools(false)) {
            if (children) children(Parent::Of(holder), c.Toolbar());
            return;
        }
    }
    auto* row = new BernBoxItem(BoxMode::Row);
    row->gap = 4.0;
    row->crossV = Align::Center;
    p.Add(row);
    if (children) children(Parent::Of(row), c.Toolbar());
}

void LeadingToolbar(Parent const& p, Ctx const& c, Build children) {
    if (c.page) {
        if (auto* holder = c.page->AddTools(true)) {
            if (children) children(Parent::Of(holder), c.Toolbar());
            return;
        }
    }
    auto* row = new BernBoxItem(BoxMode::Row);
    row->gap = 4.0;
    row->crossV = Align::Center;
    p.Add(row);
    if (children) children(Parent::Of(row), c.Toolbar());
}

/// Standard page header preserving horizontal breathing room (16px) and tool group
/// spacing (4px) per `bern-regression-guard`. When `unifiedChrome` is true (a
/// `chrome: unified` window without a separate `MenuBar`), the header also hosts
/// the window drag region and system caption buttons.
QQuickItem* Header(std::shared_ptr<Page> page, TextFn fallback, bool showTitle, Win* win, bool unifiedChrome) {
    auto* bar = new BernBoxItem(BoxMode::Row);
    bar->fillWidth = true;
    bar->gap = 8.0;
    bar->padLeft = unifiedChrome ? 12.0 : 16.0;
    bar->padRight = unifiedChrome ? 6.0 : 16.0;
    bar->padTop = unifiedChrome ? 2.0 : 8.0;
    bar->padBottom = unifiedChrome ? 2.0 : 8.0;
    if (unifiedChrome) bar->fixedHeight = 36.0;
    bar->crossV = Align::Center;

    QQuickItem* backBtn = CreateQmlItem("qrc:/Bern/BernButton.qml",
        "import QtQuick; import QtQuick.Controls; ToolButton { implicitWidth: 30; implicitHeight: 30; }");
    if (backBtn) {
        backBtn->setProperty("bernFixedW", 30.0);
        backBtn->setProperty("bernFixedH", 30.0);
        backBtn->setProperty("prominence", QStringLiteral("quiet"));
        backBtn->setProperty("cornerRadius", 4.0);
        backBtn->setProperty("iconPx", 16);
        backBtn->setVisible(false);
        Parent::Of(bar).Add(backBtn);
        ConnectQml(backBtn, SIGNAL(clicked()), backBtn, [page] {
            if (auto fn = page->Back()) fn();
        });
    }

    if (page->leadingTools) Parent::Of(bar).Add(page->leadingTools);

    QQuickItem* titleLabel = CreateQmlItem("qrc:/Bern/BernText.qml",
        "import QtQuick; import QtQuick.Controls; Label { font.pixelSize: 16; font.weight: Font.DemiBold; elide: Text.ElideRight; }");
    if (titleLabel) {
        titleLabel->setProperty("bernYields", true);
        if (unifiedChrome) SetQmlProp(titleLabel, "font.pixelSize", 13);
        Parent::Of(bar).Add(titleLabel);
    }

    if (unifiedChrome && win) {
        Ctx dragCtx;
        dragCtx.win = win;
        WindowDragArea(Parent::Of(bar), dragCtx, [](Parent const& dp, Ctx const&) {
            auto* fill = new BernBoxItem(BoxMode::Free);
            fill->fillWidth = true;
            fill->fixedHeight = 32.0;
            dp.Add(fill);
        });
    } else {
        Spacer(Parent::Of(bar));
    }
    if (page->tools) Parent::Of(bar).Add(page->tools);
    if (unifiedChrome && win) {
        Ctx btnCtx;
        btnCtx.win = win;
        WindowButtons(Parent::Of(bar), btnCtx);
    }

    QPointer<BernBoxItem> weakBar(bar);
    QPointer<QQuickItem> weakBack(backBtn);
    QPointer<QQuickItem> weakTitle(titleLabel);

    Reactive::Run([weakBar, weakBack, weakTitle, page, fallback, showTitle, win, unifiedChrome] {
        if (!weakBar) return;
        page->version.Track();
        bool immersive = win && win->immersive.Get();
        bool hidden = unifiedChrome ? immersive : (immersive || page->HeaderHidden() || page->HeaderEmpty());
        weakBar->setVisible(!hidden);
        if (weakBack) {
            bool hasBack = static_cast<bool>(page->Back());
            weakBack->setVisible(hasBack);
            if (hasBack) {
                QColor fg = ColorOf(win, IsDark(win), Paint("icon.primary"));
                weakBack->setProperty("iconSource", QUrl(IconUrl("chevron.left", fg, 16)));
            }
        }
        if (weakTitle) {
            QString text = showTitle ? page->Title().value_or(fallback ? fallback() : QString()) : QString();
            weakTitle->setProperty("text", text);
            weakTitle->setVisible(!text.isEmpty());
            weakTitle->setProperty("color", ColorOf(win, IsDark(win), Paint("text.primary")));
        }
        weakBar->MarkDirty();
    });

    return bar;
}

// ---------------------------------------------------------------------------
// Modifiers, Control Flow & NativeView mounting

void Place(Parent const& p, Ctx const& c, PlaceProps props, Build build) {
    auto* wrap = new BernBoxItem(BoxMode::Layers);
    QPointer<BernBoxItem> weak(wrap);
    Reactive::Run([weak, c, props] {
        if (!weak) return;
        if (props.at.Given()) weak->setProperty("bernRailAt", props.at.Now(c));
        if (props.from.Given()) weak->setProperty("bernRailFrom", props.from.Now(c));
        if (props.to.Given()) weak->setProperty("bernRailTo", props.to.Now(c));
        weak->MarkDirty();
    });
    p.Add(wrap);
    if (build) build(Parent::Of(wrap), c);
}

void Decorate(Parent const& p, Ctx const& c, DecorateProps props, Build build) {
    auto* wrap = new BernBoxItem(BoxMode::Layers);
    if (props.appearance && *props.appearance) {
        wrap->setProperty("bernAppearance", QString::fromUtf8(props.appearance));
    }

    QPointer<BernBoxItem> weak(wrap);
    Ctx innerCtx = c;
    if (props.appearance && *props.appearance) innerCtx.appearance = props.appearance;

    Reactive::Run([weak, innerCtx, props] {
        if (!weak) return;
        if (props.opacity.Given()) {
            weak->setOpacity(std::clamp(props.opacity.Now(innerCtx), 0.0, 1.0));
        }
    });

    // Hover reveal (`reveal: hover`).
    if (props.reveal) {
        wrap->setAcceptHoverEvents(true);
        wrap->setOpacity(0.0);
        auto* filter = new BernInteractionFilter(wrap);
        filter->handler = [weak](QObject*, QEvent* ev) -> bool {
            if (!weak) return false;
            if (ev->type() == QEvent::HoverEnter) weak->setOpacity(1.0);
            else if (ev->type() == QEvent::HoverLeave) weak->setOpacity(0.0);
            return false;
        };
        wrap->installEventFilter(filter);
    }

    // Continuous spin (`spin:` / `spin_period:`).
    if (props.spin) {
        auto* spinTimer = new QTimer(wrap);
        spinTimer->setInterval(16);
        double period = std::max(0.1, props.spinPeriod.value_or(2.0));
        QObject::connect(spinTimer, &QTimer::timeout, wrap, [weak, period] {
            if (!weak) return;
            weak->setTransformOrigin(QQuickItem::Center);
            weak->setRotation(std::fmod(weak->rotation() + (360.0 / period) * 0.016, 360.0));
        });
        QPointer<QTimer> weakTimer(spinTimer);
        Reactive::Run([weakTimer, innerCtx, spin = props.spin] {
            if (!weakTimer) return;
            if (R::Truthy(spin(innerCtx))) {
                if (!weakTimer->isActive()) weakTimer->start();
            } else {
                weakTimer->stop();
            }
        });
    }

    // Nudge scale pulse (`nudge:` / `nudge_key:`).
    if (props.nudge || props.nudgeKey) {
        auto lastKey = std::make_shared<Value>(Value::Unit());
        auto firstRun = std::make_shared<bool>(true);
        double scaleTarget = props.nudgeScale.value_or(1.12);
        Reactive::Run([weak, innerCtx, props, lastKey, firstRun, scaleTarget] {
            if (!weak) return;
            bool trigger = false;
            if (props.nudge && R::Truthy(props.nudge(innerCtx))) trigger = true;
            if (props.nudgeKey) {
                Value now = props.nudgeKey(innerCtx);
                if (!*firstRun && !(*lastKey == now)) trigger = true;
                *lastKey = now;
            }
            *firstRun = false;
            if (trigger) {
                weak->setTransformOrigin(QQuickItem::Center);
                weak->setScale(scaleTarget);
                QTimer::singleShot(140, weak.data(), [weak] {
                    if (weak) weak->setScale(1.0);
                });
            }
        });
    }

    // Register `idle_area` with window idle manager.
    if (props.idleArea && c.win) {
        Win* w = c.win;
        w->idleAreas.emplace_back(QPointer<QQuickItem>(wrap), *props.idleArea);
        Reactive::OnCleanup([w, weak] {
            if (!w || w->closed) return;
            std::erase_if(w->idleAreas, [weak](auto const& pair) {
                return !pair.first || pair.first.data() == weak.data();
            });
        });
    }

    // Hide pointer cursor over the decorated element while `cursor_hidden` is true.
    if (props.cursorHidden) {
        auto hidden = props.cursorHidden;
        Reactive::Run([weak, innerCtx, hidden] {
            if (!weak) return;
            if (R::Truthy(hidden(innerCtx))) {
                weak->setCursor(Qt::BlankCursor);
            } else {
                weak->unsetCursor();
            }
        });
        Reactive::OnCleanup([weak] {
            if (weak) weak->unsetCursor();
        });
    }

    // Entrance fade/pop when `appear` is specified.
    if (props.appear) {
        double delayMs = props.appearDelay.value_or(0.0) * 1000.0;
        if (innerCtx.clock) {
            delayMs += innerCtx.clock->step * 1000.0 * static_cast<double>(innerCtx.clock->index++);
        }
        wrap->setOpacity(0.0);
        int durMs = std::clamp(static_cast<int>(std::lround((props.appear->motion ? props.appear->motion->period : 0.25) * 1000.0)), 80, 600);
        auto startAnim = [weak, durMs] {
            if (!weak) return;
            auto* anim = new QPropertyAnimation(weak.data(), "opacity", weak.data());
            anim->setDuration(durMs);
            anim->setStartValue(0.0);
            anim->setEndValue(1.0);
            anim->start(QAbstractAnimation::DeleteWhenStopped);
        };
        if (delayMs >= 1.0) QTimer::singleShot(static_cast<int>(std::lround(delayMs)), wrap, startAnim);
        else QMetaObject::invokeMethod(wrap, startAnim, Qt::QueuedConnection);
    }

    p.Add(wrap);
    if (build) build(Parent::Of(wrap), innerCtx);
}

void SkeletonHost(Parent const& p, Ctx const& c, Get active, Build skeleton, Build content) {
    When(p, c,
        [active](Ctx const& ctx) -> std::optional<int> {
            return (active && R::Truthy(active(ctx))) ? 0 : 1;
        },
        std::vector<Build>{std::move(skeleton), std::move(content)});
}

void PresentWhen(Parent const& p, Ctx const& c, Get condition, Build build) {
    When(p, c,
        [condition](Ctx const& ctx) -> std::optional<int> {
            return (condition && R::Truthy(condition(ctx))) ? std::optional<int>(0) : std::nullopt;
        },
        std::vector<Build>{std::move(build)});
}

void When(Parent const& p, Ctx const& c, Branch branch, std::vector<Build> builds) {
    Parent region = p.Sub();
    auto active = std::make_shared<std::optional<int>>(std::nullopt);
    auto innerScope = std::make_shared<std::unique_ptr<Scope>>();

    Reactive::Run([region, active, innerScope, c, branch, builds] {
        auto next = branch ? branch(c) : std::nullopt;
        if (next == *active) return;
        *active = next;
        if (*innerScope) (*innerScope)->Dispose();
        region.Clear(true);
        if (next && *next >= 0 && static_cast<size_t>(*next) < builds.size() &&
            builds[static_cast<size_t>(*next)]) {
            *innerScope = std::make_unique<Scope>();
            (*innerScope)->Run([&] { builds[static_cast<size_t>(*next)](region, c); });
        }
    });

    Reactive::OnCleanup([innerScope] {
        if (*innerScope) (*innerScope)->Dispose();
    });
}

void IfLet(Parent const& p, Ctx const& c, char const* var, Get value, Build thenBuild, Build otherwise) {
    Parent region = p.Sub();
    auto wasSome = std::make_shared<std::optional<bool>>(std::nullopt);
    auto payload = std::make_shared<Cell<Value>>(Value::Unit());
    auto innerScope = std::make_shared<std::unique_ptr<Scope>>();

    Reactive::Run([region, wasSome, payload, innerScope, c, var, value, thenBuild, otherwise] {
        Value cur = value ? value(c) : Value::None();
        auto some = R::Some(cur);
        bool isSome = some.has_value();
        if (isSome) payload->Set(*some);
        if (*wasSome && **wasSome == isSome) return;
        *wasSome = isSome;
        if (*innerScope) (*innerScope)->Dispose();
        region.Clear(true);
        *innerScope = std::make_unique<Scope>();
        (*innerScope)->Run([&] {
            if (isSome && thenBuild) {
                Ctx inner = c.WithLocal(var ? var : "value", [payload] { return payload->Get(); });
                thenBuild(region, inner);
            } else if (!isSome && otherwise) {
                otherwise(region, c);
            }
        });
    });

    Reactive::OnCleanup([innerScope] {
        if (*innerScope) (*innerScope)->Dispose();
    });
}

MatchArm Arm(std::optional<uint32_t> variant, Build build, std::vector<std::pair<char const*, int>> bindings) {
    return MatchArm{variant, std::move(build), std::move(bindings)};
}

void Match(Parent const& p, Ctx const& c, Get value, std::vector<MatchArm> arms, bool keepAlive) {
    Parent region = p.Sub();

    if (keepAlive) {
        // LRU kept-alive pages for top-level SplitView detail routing.
        struct KeptArm {
            int index = -1;
            Cell<Value> val;
            Cell<bool> shown{false};
            Parent sub;
            std::unique_ptr<Scope> scope;
        };
        auto kept = std::make_shared<std::unordered_map<int, std::shared_ptr<KeptArm>>>();
        auto activeIdx = std::make_shared<int>(-1);

        Reactive::Run([region, kept, activeIdx, c, value, arms] {
            Value cur = value ? value(c) : Value::Unit();
            auto tag = R::Tag(cur);
            int matched = -1;
            for (size_t i = 0; i < arms.size(); ++i) {
                if (arms[i].variant && tag && *arms[i].variant == *tag) {
                    matched = static_cast<int>(i);
                    break;
                }
            }
            if (matched < 0) {
                for (size_t i = 0; i < arms.size(); ++i) {
                    if (!arms[i].variant) { matched = static_cast<int>(i); break; }
                }
            }

            if (*activeIdx == matched && matched >= 0) {
                if (auto it = kept->find(matched); it != kept->end()) it->second->val.Set(cur);
                return;
            }
            if (*activeIdx >= 0) {
                if (auto it = kept->find(*activeIdx); it != kept->end()) {
                    it->second->shown.Set(false);
                    std::vector<QQuickItem*> els;
                    if (it->second->sub.region) it->second->sub.region->Elements(els);
                    for (QQuickItem* el : els) if (el) el->setVisible(false);
                }
            }
            *activeIdx = matched;
            if (matched < 0) return;

            if (auto it = kept->find(matched); it != kept->end()) {
                it->second->val.Set(cur);
                it->second->shown.Set(true);
                std::vector<QQuickItem*> els;
                if (it->second->sub.region) it->second->sub.region->Elements(els);
                for (QQuickItem* el : els) if (el) el->setVisible(true);
            } else {
                auto entry = std::make_shared<KeptArm>();
                entry->index = matched;
                entry->val = Cell<Value>(cur);
                entry->shown = Cell<bool>(true);
                entry->sub = region.Sub();
                entry->scope = std::make_unique<Scope>();
                Ctx armCtx = c.WithShown(entry->shown);
                auto valCell = entry->val;
                for (auto const& [name, fieldIdx] : arms[static_cast<size_t>(matched)].bindings) {
                    armCtx = armCtx.WithLocal(name, [valCell, fieldIdx] {
                        return R::Payload(valCell.Get(), fieldIdx);
                    });
                }
                entry->scope->Run([&] {
                    if (arms[static_cast<size_t>(matched)].build) {
                        arms[static_cast<size_t>(matched)].build(entry->sub, armCtx);
                    }
                });
                (*kept)[matched] = entry;
            }
        });

        Reactive::OnCleanup([kept, region] {
            for (auto& [_, e] : *kept) {
                if (e->scope) e->scope->Dispose();
            }
            kept->clear();
            region.Clear(true);
        });
        return;
    }

    auto activeIdx = std::make_shared<int>(-1);
    auto valCell = std::make_shared<Cell<Value>>(Value::Unit());
    auto innerScope = std::make_shared<std::unique_ptr<Scope>>();

    Reactive::Run([region, activeIdx, valCell, innerScope, c, value, arms] {
        Value cur = value ? value(c) : Value::Unit();
        auto tag = R::Tag(cur);
        int matched = -1;
        for (size_t i = 0; i < arms.size(); ++i) {
            if (arms[i].variant && tag && *arms[i].variant == *tag) {
                matched = static_cast<int>(i);
                break;
            }
        }
        if (matched < 0) {
            for (size_t i = 0; i < arms.size(); ++i) {
                if (!arms[i].variant) { matched = static_cast<int>(i); break; }
            }
        }
        valCell->Set(cur);
        if (matched == *activeIdx) return;
        *activeIdx = matched;
        if (*innerScope) (*innerScope)->Dispose();
        region.Clear(true);
        if (matched >= 0 && arms[static_cast<size_t>(matched)].build) {
            *innerScope = std::make_unique<Scope>();
            Ctx armCtx = c;
            for (auto const& [name, fieldIdx] : arms[static_cast<size_t>(matched)].bindings) {
                armCtx = armCtx.WithLocal(name, [valCell, fieldIdx] {
                    return R::Payload(valCell->Get(), fieldIdx);
                });
            }
            (*innerScope)->Run([&] { arms[static_cast<size_t>(matched)].build(region, armCtx); });
        }
    });

    Reactive::OnCleanup([innerScope] {
        if (*innerScope) (*innerScope)->Dispose();
    });
}

Ctx Staggered(Ctx const& outer, double step) {
    Ctx next = outer;
    auto clk = std::make_shared<StaggerClock>();
    clk->step = step;
    next.clock = clk;
    return next;
}

void MountNativeView(Parent const& p, Ctx const& c, QQuickItem* item, char const* id,
    bool fillWidth, bool fillHeight) {
    if (!item) return;
    QQmlEngine::setObjectOwnership(item, QQmlEngine::CppOwnership);
    if (fillWidth) item->setProperty("bernFillW", true);
    if (fillHeight) item->setProperty("bernFillH", true);
    p.Add(item);
    if (id && *id) {
        Actions act;
        act.focus = FocusOf(item);
        Controls::Register(c, id, "native_view", [id = std::string(id)] { return Wide(id); },
            [] { return true; }, std::move(act));
    }
}

static QVariant ValueToVariant(Value const& v) {
    switch (v.kind) {
    case Value::Kind::Bool: return QVariant(v.b);
    case Value::Kind::Int: return QVariant::fromValue(static_cast<qlonglong>(v.i));
    case Value::Kind::Float: return QVariant(v.f);
    case Value::Kind::Text: return QVariant(Wide(v.Str()));
    case Value::Kind::Optional:
        if (auto s = R::Some(v)) return ValueToVariant(*s);
        return QVariant();
    case Value::Kind::List: {
        QVariantList out;
        for (auto const& it : v.Items()) out.push_back(ValueToVariant(it));
        return out;
    }
    default: return QVariant();
    }
}

static Value VariantToValue(QVariant const& qv) {
    if (!qv.isValid() || qv.isNull()) return Value::None();
    switch (qv.typeId()) {
    case QMetaType::Bool: return Value::Bool(qv.toBool());
    case QMetaType::Int:
    case QMetaType::LongLong: return Value::Int(qv.toLongLong());
    case QMetaType::Float:
    case QMetaType::Double: return Value::Float(qv.toDouble());
    case QMetaType::QString: return Value::Text(Utf8(qv.toString()));
    default: return Value::Text(Utf8(qv.toString()));
    }
}

void MountQmlNativeView(Parent const& p, Ctx const& c, QmlNativeHost host) {
    auto* eng = Engine();
    auto* qmlCtx = new QQmlContext(eng->rootContext());
    auto* bridge = new QmlNativeBridge(c.win, qmlCtx);
    qmlCtx->setContextProperty(QStringLiteral("bern"), bridge);

    auto sharedHost = std::make_shared<QmlNativeHost>(std::move(host));
    for (auto const& draft : sharedHost->drafts) {
        bridge->RegisterAction(QStringLiteral("set_") + Wide(draft.name),
            [set = draft.set](QVariant const& arg) {
                if (set) set(VariantToValue(arg));
            });
    }
    for (auto const& act : sharedHost->actions) {
        bridge->RegisterAction(Wide(act.id), [run = act.run](QVariant const&) {
            if (run) run();
        });
    }
    for (auto const& num : sharedHost->numbers) {
        bridge->RegisterAction(QStringLiteral("set_") + Wide(num.id),
            [set = num.set](QVariant const& arg) {
                if (set) set(arg.toDouble());
            });
    }
    for (auto const& b : sharedHost->bools) {
        bridge->RegisterAction(QStringLiteral("set_") + Wide(b.id),
            [set = b.set](QVariant const& arg) {
                if (set) set(arg.toBool());
            });
    }
    for (auto const& inp : sharedHost->inputs) {
        bridge->RegisterAction(QStringLiteral("set_") + Wide(inp.id),
            [set = inp.set](QVariant const& arg) {
                if (set) set(arg.toString());
            });
    }

    QPointer<QmlNativeBridge> weakBridge(bridge);
    Reactive::Run([weakBridge, sharedHost] {
        if (!weakBridge) return;
        B::themeTick.Get();
        weakBridge->NotifyTheme();
        for (auto const& v : sharedHost->values) {
            if (v.get) weakBridge->SetProp(Wide(v.name), ValueToVariant(v.get()));
        }
        for (auto const& t : sharedHost->texts) {
            if (t.get) weakBridge->SetProp(Wide(t.name), t.get());
        }
        for (auto const& d : sharedHost->drafts) {
            if (d.get) weakBridge->SetProp(Wide(d.name), ValueToVariant(d.get()));
        }
        for (auto const& n : sharedHost->numbers) {
            if (n.get) weakBridge->SetProp(Wide(n.id), n.get());
        }
        for (auto const& b : sharedHost->bools) {
            if (b.get) weakBridge->SetProp(Wide(b.id), b.get());
        }
        for (auto const& inp : sharedHost->inputs) {
            if (inp.get) weakBridge->SetProp(Wide(inp.id), inp.get());
        }
    });

    auto* comp = new QQmlComponent(eng);
    QString const& src = sharedHost->url;
    if (src.startsWith(QStringLiteral("qrc:")) || src.startsWith(QStringLiteral("file:")) || QFileInfo::exists(src)) {
        QUrl url = (src.startsWith(QStringLiteral("qrc:")) || src.startsWith(QStringLiteral("file:")))
                       ? QUrl(src)
                       : QUrl::fromLocalFile(src);
        comp->loadUrl(url, QQmlComponent::PreferSynchronous);
    } else {
        comp->setData(src.toUtf8(), QUrl(QStringLiteral("qrc:/Bern/native_view.qml")));
    }

    QQuickItem* item = nullptr;
    if (!comp->isError() && comp->status() == QQmlComponent::Ready) {
        QObject* obj = comp->create(qmlCtx);
        item = qobject_cast<QQuickItem*>(obj);
        if (!item && obj) delete obj;
    } else {
        Report("native qml error: " + Utf8(comp->errorString()));
    }
    delete comp;

    if (item) {
        qmlCtx->setParent(item);
        MountNativeView(p, c, item, sharedHost->id.c_str(), true, true);
    } else {
        delete qmlCtx;
    }
}

}  // namespace B

}  // namespace bern::qt
