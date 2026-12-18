// Picture fetching, caching, HDR/SVG/WebP decoding, scaling, and template
// tinting for Bern on Linux / Qt 6. Thread-safe across UI and worker threads.
// Generated build input; do not edit.

#pragma once

#include "bern_base.h"

#include <algorithm>
#include <atomic>
#include <cctype>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <deque>
#include <filesystem>
#include <functional>
#include <list>
#include <memory>
#include <mutex>
#include <optional>
#include <random>
#include <string>
#include <string_view>
#include <thread>
#include <unordered_map>
#include <vector>

#include <QBuffer>
#include <QByteArray>
#include <QColor>
#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QImage>
#include <QImageReader>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QNetworkRequest>
#include <QPainter>
#include <QPointer>
#include <QSize>
#include <QStandardPaths>
#include <QString>
#include <QThreadPool>
#include <QTimer>
#include <QUrl>

#ifdef QT_SVG_LIB
#include <QSvgRenderer>
#endif

#ifndef BERN_PICTURE_WAITS
#define BERN_PICTURE_WAITS 1, 2, 4, 8, 16, 32
#endif
#ifndef BERN_PICTURE_SILENCE
#define BERN_PICTURE_SILENCE 15
#endif

namespace bern::pictures {

inline constexpr double kWaits[] = {BERN_PICTURE_WAITS};
inline constexpr int kSilenceMs = BERN_PICTURE_SILENCE * 1000;
inline constexpr size_t kMaxConcurrentRequests = 4;
inline constexpr size_t kMaxMemoryCacheBytes = 512u << 10;
inline constexpr size_t kIdleMemoryCacheBytes = 0;
inline constexpr size_t kMaxDecodedCacheBytes = 4u << 20;
inline constexpr size_t kIdleDecodedCacheBytes = 1u << 20;
inline constexpr int kMaxDecodeSidePx = 1920;
inline constexpr size_t kMaxRefusedUrls = 512;
inline constexpr size_t kMaxCacheFileBytes = 16u << 20;
inline constexpr uint64_t kMaxDiskCacheBytes = 256ull << 20;
inline constexpr uint64_t kDiskEvictTargetBytes = 192ull << 20;
inline constexpr uint64_t kDiskEvictInterval = 16;

enum class Priority : uint8_t {
    Low = 0,
    Normal = 1,
    High = 2,
};

struct AnimatedFrames {
    uint32_t width = 0;
    uint32_t height = 0;
    std::vector<QImage> frames;
    std::vector<uint32_t> delaysMs;
};

/// Cancellation and visibility handle owned by a picture view.
class Waiter {
public:
    bool Ended() const { return ended_.load(std::memory_order_acquire); }
    bool Shown() const { return shown_.load(std::memory_order_acquire); }
    uint64_t Appearances() const { return appearances_.load(std::memory_order_acquire); }

    void End() {
        ended_.store(true, std::memory_order_release);
        FireCallbacks();
    }

    void Left() {
        shown_.store(false, std::memory_order_release);
    }

    void Appeared() {
        if (!shown_.exchange(true, std::memory_order_acq_rel)) {
            appearances_.fetch_add(1, std::memory_order_acq_rel);
            FireCallbacks();
        }
    }

    void Wake() {
        FireCallbacks();
    }

    void OnStateChange(std::function<void()> callback) {
        std::lock_guard held(lock_);
        callbacks_.push_back(std::move(callback));
    }

private:
    void FireCallbacks() {
        std::vector<std::function<void()>> copy;
        {
            std::lock_guard held(lock_);
            copy = callbacks_;
        }
        for (auto const& cb : copy) {
            if (cb) cb();
        }
    }

    std::atomic<bool> ended_{false};
    std::atomic<bool> shown_{true};
    std::atomic<uint64_t> appearances_{0};
    std::mutex lock_;
    std::vector<std::function<void()>> callbacks_;
};

// ---------------------------------------------------------------------------
// Image decoding, HDR tone-mapping, SVG rasterization, WebP animation, tinting

inline bool IsSvgBytes(QByteArray const& bytes) {
    if (bytes.isEmpty()) return false;
    qsizetype limit = std::min<qsizetype>(bytes.size(), 512);
    QByteArray head = bytes.left(limit).trimmed();
    if (head.startsWith('\xEF') && head.size() >= 3 &&
        static_cast<unsigned char>(head[1]) == 0xBB &&
        static_cast<unsigned char>(head[2]) == 0xBF) {
        head = head.mid(3).trimmed();
    }
    return head.contains("<svg") || head.contains("<SVG");
}

inline QImage TintTemplate(QImage const& source, QColor const& tint) {
    if (source.isNull() || !tint.isValid()) return source;
    QImage tinted(source.size(), QImage::Format_ARGB32_Premultiplied);
    tinted.setDevicePixelRatio(source.devicePixelRatio());
    tinted.fill(Qt::transparent);
    QPainter painter(&tinted);
    painter.setCompositionMode(QPainter::CompositionMode_Source);
    painter.drawImage(0, 0, source);
    painter.setCompositionMode(QPainter::CompositionMode_SourceIn);
    painter.fillRect(tinted.rect(), tint);
    painter.end();
    return tinted;
}

inline QImage ScaleImage(QImage const& source, QSize maxSize) {
    if (source.isNull() || maxSize.width() <= 0 || maxSize.height() <= 0) return source;
    if (source.width() <= maxSize.width() && source.height() <= maxSize.height()) return source;
    QImage scaled = source.scaled(maxSize, Qt::KeepAspectRatio, Qt::SmoothTransformation);
    scaled.setDevicePixelRatio(source.devicePixelRatio());
    return scaled;
}

inline uint8_t LinearToSrgbByte(float linear) {
    if (!std::isfinite(linear) || linear <= 0.0f) return 0;
    // Soft roll-off above 1.0 so HDR highlights compress smoothly on SDR displays.
    float mapped = linear <= 1.0f ? linear : (1.0f - 0.15f / (linear + 0.15f - 1.0f));
    mapped = std::clamp(mapped, 0.0f, 1.0f);
    float srgb = mapped <= 0.0031308f
        ? (12.92f * mapped)
        : (1.055f * std::pow(mapped, 1.0f / 2.4f) - 0.055f);
    return static_cast<uint8_t>(std::clamp(static_cast<int>(std::lround(srgb * 255.0f)), 0, 255));
}

inline QImage DecodeHdrPicture(QByteArray const& bytes, float headroom = 1.0f) {
    if (bytes.isEmpty()) return {};
    auto const* raw = reinterpret_cast<uint8_t const*>(bytes.constData());
    auto len = static_cast<size_t>(bytes.size());
    if (bern_picture_kind(raw, len) == 0) return {};
    BernPicture pic{};
    if (!bern_picture_decode(raw, len, headroom, &pic)) return {};
    if (!pic.pixels || pic.width == 0 || pic.height == 0 ||
        pic.len < static_cast<size_t>(pic.width) * static_cast<size_t>(pic.height) * 4u) {
        bern_picture_free(pic);
        return {};
    }
    QImage out(static_cast<int>(pic.width), static_cast<int>(pic.height), QImage::Format_ARGB32_Premultiplied);
    if (!out.isNull()) {
        for (uint32_t y = 0; y < pic.height; ++y) {
            auto* dst = reinterpret_cast<uint32_t*>(out.scanLine(static_cast<int>(y)));
            float const* src = pic.pixels + static_cast<size_t>(y) * pic.width * 4u;
            for (uint32_t x = 0; x < pic.width; ++x) {
                float a = std::clamp(src[x * 4u + 3u], 0.0f, 1.0f);
                uint8_t ab = static_cast<uint8_t>(std::lround(a * 255.0f));
                uint8_t rb = static_cast<uint8_t>((LinearToSrgbByte(src[x * 4u + 0u]) * ab + 127) / 255);
                uint8_t gb = static_cast<uint8_t>((LinearToSrgbByte(src[x * 4u + 1u]) * ab + 127) / 255);
                uint8_t bb = static_cast<uint8_t>((LinearToSrgbByte(src[x * 4u + 2u]) * ab + 127) / 255);
                dst[x] = (static_cast<uint32_t>(ab) << 24) |
                         (static_cast<uint32_t>(rb) << 16) |
                         (static_cast<uint32_t>(gb) << 8) |
                         static_cast<uint32_t>(bb);
            }
        }
    }
    bern_picture_free(pic);
    return out;
}

inline QImage RasterizeSvg(QByteArray const& bytes, QSize targetSize, double dpr = 1.0, std::optional<QColor> tint = std::nullopt) {
    if (bytes.isEmpty()) return {};
    double scale = (std::isfinite(dpr) && dpr > 0.0) ? dpr : 1.0;
#ifdef QT_SVG_LIB
    QSvgRenderer renderer(bytes);
    if (renderer.isValid()) {
        QSize logical = targetSize.isValid() && !targetSize.isEmpty() ? targetSize : renderer.defaultSize();
        if (logical.isEmpty()) logical = QSize(64, 64);
        int pw = std::max(1, static_cast<int>(std::lround(logical.width() * scale)));
        int ph = std::max(1, static_cast<int>(std::lround(logical.height() * scale)));
        QImage image(pw, ph, QImage::Format_ARGB32_Premultiplied);
        image.setDevicePixelRatio(scale);
        image.fill(Qt::transparent);
        QPainter painter(&image);
        painter.setRenderHint(QPainter::Antialiasing, true);
        painter.setRenderHint(QPainter::SmoothPixmapTransform, true);
        renderer.render(&painter, QRectF(0, 0, logical.width(), logical.height()));
        painter.end();
        if (tint && tint->isValid()) image = TintTemplate(image, *tint);
        return image;
    }
#endif
    // Fallback to Rust `bern_svg_*` rasterizer when Qt6::Svg is absent.
    std::string key = "svg_" + std::to_string(std::hash<std::string_view>{}(
        std::string_view(bytes.constData(), static_cast<size_t>(bytes.size()))));
    BernSvgPlayer* player = bern_svg_open(
        reinterpret_cast<uint8_t const*>(key.data()), key.size(),
        reinterpret_cast<uint8_t const*>(bytes.constData()), static_cast<size_t>(bytes.size()));
    if (!player) return {};
    int pw = std::max(1, static_cast<int>(std::lround((targetSize.width() > 0 ? targetSize.width() : 64) * scale)));
    int ph = std::max(1, static_cast<int>(std::lround((targetSize.height() > 0 ? targetSize.height() : 64) * scale)));
    uint32_t textRgba = 0xFFFFFFFFu;
    if (tint && tint->isValid()) {
        textRgba = (static_cast<uint32_t>(tint->red()) << 24) |
                   (static_cast<uint32_t>(tint->green()) << 16) |
                   (static_cast<uint32_t>(tint->blue()) << 8) |
                   static_cast<uint32_t>(tint->alpha());
    }
    bern_svg_configure(player, 0, 1.0, 0.0, 0, 0, 0, 1, textRgba);
    QImage out;
    if (bern_svg_render(player, 0.0, static_cast<uint32_t>(pw), static_cast<uint32_t>(ph), 0)) {
        uint8_t const* px = bern_svg_pixels_ptr(player);
        size_t len = bern_svg_pixels_len(player);
        size_t expected = static_cast<size_t>(pw) * static_cast<size_t>(ph) * 4u;
        if (px && len >= expected) {
            out = QImage(px, pw, ph, pw * 4, QImage::Format_RGBA8888_Premultiplied).copy();
            out.setDevicePixelRatio(scale);
            if (tint && tint->isValid()) out = TintTemplate(out, *tint);
        }
    }
    bern_svg_free(player);
    return out;
}

inline std::optional<AnimatedFrames> DecodeAnimatedWebp(QByteArray const& bytes, uint32_t maxSide = 0) {
    if (bytes.isEmpty()) return std::nullopt;
    auto const* raw = reinterpret_cast<uint8_t const*>(bytes.constData());
    auto len = static_cast<size_t>(bytes.size());
    if (!bern_animated_webp_is(raw, len)) return std::nullopt;
    BernAnimatedPicture anim{};
    if (!bern_animated_webp_decode(raw, len, maxSide, &anim)) return std::nullopt;
    AnimatedFrames result;
    result.width = anim.width;
    result.height = anim.height;
    size_t frameStride = static_cast<size_t>(anim.width) * static_cast<size_t>(anim.height) * 4u;
    if (anim.pixels && anim.frame_count > 0 && frameStride > 0 &&
        anim.pixels_len >= frameStride * anim.frame_count) {
        result.frames.reserve(anim.frame_count);
        result.delaysMs.reserve(anim.frame_count);
        for (uint32_t i = 0; i < anim.frame_count; ++i) {
            uint8_t const* framePtr = anim.pixels + frameStride * i;
            QImage img(framePtr, static_cast<int>(anim.width), static_cast<int>(anim.height),
                       static_cast<int>(anim.width * 4u), QImage::Format_ARGB32_Premultiplied);
            result.frames.push_back(img.copy());
            uint32_t delay = (anim.delays_ms && i < anim.delays_len) ? anim.delays_ms[i] : 100u;
            result.delaysMs.push_back(std::max<uint32_t>(16u, delay));
        }
    }
    bern_animated_webp_free(anim);
    if (result.frames.empty()) return std::nullopt;
    return result;
}

inline QImage DecodeImage(
    QByteArray const& bytes,
    QSize targetSize = {},
    double dpr = 1.0,
    std::optional<QColor> tint = std::nullopt,
    int maxSide = 0
) {
    if (bytes.isEmpty()) return {};
    int const cap = (maxSide > 0) ? std::min(maxSide, kMaxDecodeSidePx) : kMaxDecodeSidePx;
    double const scale = (std::isfinite(dpr) && dpr > 0.0) ? dpr : 1.0;

    QSize physicalLimit(cap, cap);
    if (targetSize.isValid() && !targetSize.isEmpty()) {
        int desiredW = std::max(1, static_cast<int>(std::lround(targetSize.width() * scale)));
        int desiredH = std::max(1, static_cast<int>(std::lround(targetSize.height() * scale)));
        physicalLimit = QSize(std::min(desiredW, cap), std::min(desiredH, cap));
    }

    if (IsSvgBytes(bytes)) {
        QSize svgTarget = targetSize;
        if (svgTarget.isValid() && !svgTarget.isEmpty()) {
            double maxLogical = static_cast<double>(cap) / scale;
            if (svgTarget.width() > maxLogical || svgTarget.height() > maxLogical) {
                svgTarget = svgTarget.scaled(
                    std::max(1, static_cast<int>(std::lround(maxLogical))),
                    std::max(1, static_cast<int>(std::lround(maxLogical))),
                    Qt::KeepAspectRatio);
            }
        }
        return RasterizeSvg(bytes, svgTarget, scale, tint);
    }

    if (QImage hdr = DecodeHdrPicture(bytes); !hdr.isNull()) {
        hdr = ScaleImage(hdr, physicalLimit);
        if (tint && tint->isValid()) hdr = TintTemplate(hdr, *tint);
        return hdr;
    }

    if (auto anim = DecodeAnimatedWebp(bytes, static_cast<uint32_t>(cap)); anim && !anim->frames.empty()) {
        QImage frame = ScaleImage(anim->frames.front(), physicalLimit);
        if (tint && tint->isValid()) frame = TintTemplate(frame, *tint);
        return frame;
    }

    QBuffer buffer;
    buffer.setData(bytes);
    buffer.open(QIODevice::ReadOnly);
    QImageReader reader(&buffer);
    reader.setAutoTransform(true);
    QSize original = reader.size();
    if (original.isValid() && !original.isEmpty()) {
        if (original.width() > physicalLimit.width() || original.height() > physicalLimit.height()) {
            QSize scaled = original.scaled(physicalLimit, Qt::KeepAspectRatio);
            scaled.setWidth(std::max(1, scaled.width()));
            scaled.setHeight(std::max(1, scaled.height()));
            reader.setScaledSize(scaled);
        }
    }
    QImage image = reader.read();
    if (image.isNull()) return {};
    if (image.width() > physicalLimit.width() || image.height() > physicalLimit.height()) {
        image = ScaleImage(image, physicalLimit);
    }
    if (tint && tint->isValid()) image = TintTemplate(image, *tint);
    return image;
}

// ---------------------------------------------------------------------------
// Memory + disk caching and HTTP fetching with retry/backoff

namespace detail {

inline std::string SanitizeFolderSegment(std::string_view id) {
    std::string out;
    out.reserve(id.size());
    for (unsigned char ch : id) {
        if (ch < 0x20 || ch == '<' || ch == '>' || ch == ':' || ch == '"' ||
            ch == '/' || ch == '\\' || ch == '|' || ch == '?' || ch == '*') {
            out.push_back('_');
        } else {
            out.push_back(static_cast<char>(ch));
        }
    }
    while (!out.empty() && (out.back() == ' ' || out.back() == '.')) out.pop_back();
    return out.empty() ? std::string("Bern") : out;
}

inline std::string LowerAscii(std::string_view text) {
    std::string out;
    out.reserve(text.size());
    for (unsigned char ch : text) out.push_back(static_cast<char>(std::tolower(ch)));
    return out;
}

inline bool StartsWithIgnoreCase(std::string_view text, std::string_view prefix) {
    if (text.size() < prefix.size()) return false;
    for (size_t i = 0; i < prefix.size(); ++i) {
        if (std::tolower(static_cast<unsigned char>(text[i])) != std::tolower(static_cast<unsigned char>(prefix[i])))
            return false;
    }
    return true;
}

inline bool IsLoopbackIPv4(std::string_view host) {
    if (!host.starts_with("127.")) return false;
    int parts = 0;
    size_t pos = 0;
    while (pos < host.size()) {
        size_t dot = host.find('.', pos);
        if (dot == std::string_view::npos) dot = host.size();
        if (dot == pos || dot - pos > 3) return false;
        int val = 0;
        for (size_t i = pos; i < dot; ++i) {
            if (host[i] < '0' || host[i] > '9') return false;
            val = val * 10 + (host[i] - '0');
        }
        if (val > 255) return false;
        ++parts;
        pos = dot + 1;
    }
    return parts == 4;
}

inline bool IsCacheableUrl(std::string_view url) {
    size_t scheme_len = 0;
    if (StartsWithIgnoreCase(url, "http://")) scheme_len = 7;
    else if (StartsWithIgnoreCase(url, "https://")) scheme_len = 8;
    else return false;
    std::string_view rest = url.substr(scheme_len);
    size_t auth_end = rest.find_first_of("/?#");
    std::string_view authority = auth_end == std::string_view::npos ? rest : rest.substr(0, auth_end);
    size_t at_pos = authority.rfind('@');
    if (at_pos != std::string_view::npos) authority = authority.substr(at_pos + 1);
    if (authority.empty()) return false;
    if (authority.front() == '[') {
        size_t close = authority.find(']');
        if (close == std::string_view::npos) return false;
        std::string host = LowerAscii(authority.substr(1, close - 1));
        return !(host.empty() || host == "::1" || host == "0:0:0:0:0:0:0:1");
    }
    size_t colon = authority.find(':');
    std::string host = LowerAscii(colon == std::string_view::npos ? authority : authority.substr(0, colon));
    return !(host.empty() || host == "localhost" || host == "127.0.0.1" || IsLoopbackIPv4(host));
}

inline std::string CacheFileName(std::string_view url) {
    constexpr uint64_t kPrime = 1099511628211ULL;
    uint64_t h1 = 14695981039346656037ULL;
    for (unsigned char ch : url) {
        h1 ^= ch;
        h1 *= kPrime;
    }
    uint64_t h2 = 14695981039346656037ULL;
    static constexpr char const kSalt[] = "\x01" "bern-pictures-v1";
    for (char ch : std::string_view(kSalt, sizeof(kSalt) - 1)) {
        h2 ^= static_cast<unsigned char>(ch);
        h2 *= kPrime;
    }
    for (auto it = url.rbegin(); it != url.rend(); ++it) {
        h2 ^= static_cast<unsigned char>(*it);
        h2 *= kPrime;
    }
    char hex[33] = {};
    std::snprintf(hex, sizeof(hex), "%016llx%016llx",
                  static_cast<unsigned long long>(h1),
                  static_cast<unsigned long long>(h2));
    return std::string(hex, 32);
}

struct Inflight;

struct Shared {
    std::mutex lock;
    std::list<std::string> refused_lru;
    std::unordered_map<std::string, std::list<std::string>::iterator> refused;
    std::vector<std::weak_ptr<Waiter>> waiters;
    size_t active_requests = 0;
    std::deque<std::shared_ptr<Inflight>> queued_requests;
    std::unordered_map<std::string, std::shared_ptr<Inflight>> inflight;
    std::string bundle_id = "Bern";
    bool cache_dir_resolved = false;
    std::filesystem::path cache_dir;
    std::atomic<uint64_t> tmp_seq{0};
    std::atomic<uint64_t> disk_writes{0};
    std::atomic<bool> evicting{false};
};

inline Shared& State() {
    static Shared shared;
    return shared;
}

struct MemoryCache {
    using Entry = std::pair<std::string, QByteArray>;
    std::mutex lock;
    std::list<Entry> lru;
    std::unordered_map<std::string, std::list<Entry>::iterator> index;
    size_t size = 0;
};

inline MemoryCache& RecentBytes() {
    static MemoryCache cache;
    return cache;
}

inline std::optional<QByteArray> MemoryFind(std::string const& key) {
    if (key.empty()) return std::nullopt;
    auto& cache = RecentBytes();
    std::lock_guard held(cache.lock);
    auto found = cache.index.find(key);
    if (found == cache.index.end()) return std::nullopt;
    cache.lru.splice(cache.lru.end(), cache.lru, found->second);
    return found->second->second;
}

inline void MemoryKeep(std::string const& key, QByteArray const& bytes) {
    if (key.empty() || bytes.isEmpty() || static_cast<size_t>(bytes.size()) > kMaxMemoryCacheBytes) return;
    auto& cache = RecentBytes();
    std::lock_guard held(cache.lock);
    if (auto found = cache.index.find(key); found != cache.index.end()) {
        cache.lru.splice(cache.lru.end(), cache.lru, found->second);
        return;
    }
    cache.lru.emplace_back(key, bytes);
    auto inserted = std::prev(cache.lru.end());
    cache.index.emplace(key, inserted);
    cache.size += static_cast<size_t>(bytes.size());
    while (cache.size > kMaxMemoryCacheBytes && !cache.lru.empty()) {
        auto oldest = cache.lru.begin();
        cache.size -= static_cast<size_t>(oldest->second.size());
        cache.index.erase(oldest->first);
        cache.lru.pop_front();
    }
}

inline void MemoryTrim(size_t maxBytes) {
    auto& cache = RecentBytes();
    std::lock_guard held(cache.lock);
    while (cache.size > maxBytes && !cache.lru.empty()) {
        auto oldest = cache.lru.begin();
        size_t entryBytes = static_cast<size_t>(oldest->second.size());
        cache.size = cache.size > entryBytes ? cache.size - entryBytes : 0;
        cache.index.erase(oldest->first);
        cache.lru.pop_front();
    }
}

struct DecodedImageCache {
    using Entry = std::pair<std::string, QImage>;
    std::mutex lock;
    std::list<Entry> lru;
    std::unordered_map<std::string, std::list<Entry>::iterator> index;
    size_t size = 0;
};

inline DecodedImageCache& DecodedImages() {
    static DecodedImageCache cache;
    return cache;
}

inline std::optional<QImage> DecodedFind(std::string const& key) {
    if (key.empty()) return std::nullopt;
    auto& cache = DecodedImages();
    std::lock_guard held(cache.lock);
    auto found = cache.index.find(key);
    if (found == cache.index.end()) return std::nullopt;
    cache.lru.splice(cache.lru.end(), cache.lru, found->second);
    return found->second->second;
}

inline void DecodedKeep(std::string const& key, QImage const& image) {
    if (key.empty() || image.isNull()) return;
    size_t imgBytes = static_cast<size_t>(image.sizeInBytes());
    if (imgBytes == 0 || imgBytes > kMaxDecodedCacheBytes) return;
    auto& cache = DecodedImages();
    std::lock_guard held(cache.lock);
    if (auto found = cache.index.find(key); found != cache.index.end()) {
        size_t oldBytes = static_cast<size_t>(found->second->second.sizeInBytes());
        cache.size = cache.size > oldBytes ? cache.size - oldBytes : 0;
        found->second->second = image;
        cache.size += imgBytes;
        cache.lru.splice(cache.lru.end(), cache.lru, found->second);
    } else {
        cache.lru.emplace_back(key, image);
        auto inserted = std::prev(cache.lru.end());
        cache.index.emplace(key, inserted);
        cache.size += imgBytes;
    }
    while (cache.size > kMaxDecodedCacheBytes && !cache.lru.empty()) {
        auto oldest = cache.lru.begin();
        size_t entryBytes = static_cast<size_t>(oldest->second.sizeInBytes());
        cache.size = cache.size > entryBytes ? cache.size - entryBytes : 0;
        cache.index.erase(oldest->first);
        cache.lru.pop_front();
    }
}

inline void DecodedTrim(size_t maxBytes) {
    auto& cache = DecodedImages();
    std::lock_guard held(cache.lock);
    while (cache.size > maxBytes && !cache.lru.empty()) {
        auto oldest = cache.lru.begin();
        size_t entryBytes = static_cast<size_t>(oldest->second.sizeInBytes());
        cache.size = cache.size > entryBytes ? cache.size - entryBytes : 0;
        cache.index.erase(oldest->first);
        cache.lru.pop_front();
    }
}

inline std::filesystem::path ResolveCacheDir() {
    auto& shared = State();
    std::string bundle;
    {
        std::lock_guard held(shared.lock);
        if (shared.cache_dir_resolved) return shared.cache_dir;
        bundle = shared.bundle_id;
    }
    QString base = QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation);
    if (base.isEmpty()) base = QDir::tempPath();
    std::filesystem::path resolved = std::filesystem::path(Utf8(base)) / bundle / "pictures";
    std::error_code ec;
    std::filesystem::create_directories(resolved, ec);
    if (ec || !std::filesystem::exists(resolved, ec)) resolved.clear();
    std::lock_guard held(shared.lock);
    if (!shared.cache_dir_resolved && shared.bundle_id == bundle) {
        shared.cache_dir = resolved;
        shared.cache_dir_resolved = true;
    }
    return shared.cache_dir_resolved ? shared.cache_dir : resolved;
}

inline std::optional<QByteArray> DiskFind(std::string_view url) {
    if (!IsCacheableUrl(url)) return std::nullopt;
    auto dir = ResolveCacheDir();
    if (dir.empty()) return std::nullopt;
    auto path = dir / CacheFileName(url);
    QFile file(Wide(path.string()));
    if (!file.open(QIODevice::ReadOnly)) return std::nullopt;
    qint64 sz = file.size();
    if (sz <= 0 || static_cast<uint64_t>(sz) > kMaxCacheFileBytes) return std::nullopt;
    QByteArray data = file.readAll();
    if (data.isEmpty()) return std::nullopt;
    return data;
}

inline void EvictDiskCache(std::filesystem::path dir) {
    auto& shared = State();
    struct Guard {
        std::atomic<bool>& flag;
        ~Guard() { flag.store(false, std::memory_order_release); }
    } reset{shared.evicting};

    std::error_code ec;
    if (dir.empty() || !std::filesystem::exists(dir, ec)) return;
    struct Item {
        std::filesystem::path path;
        uint64_t size = 0;
        std::filesystem::file_time_type mtime{};
    };
    std::vector<Item> items;
    uint64_t total = 0;
    for (auto const& entry : std::filesystem::directory_iterator(dir, std::filesystem::directory_options::skip_permission_denied, ec)) {
        if (ec) break;
        std::error_code item_ec;
        if (!entry.is_regular_file(item_ec) || item_ec) continue;
        std::string name = entry.path().filename().string();
        if (name.ends_with(".tmp") || name.size() != 32) continue;
        uint64_t sz = entry.file_size(item_ec);
        if (item_ec) continue;
        auto mt = entry.last_write_time(item_ec);
        if (item_ec) continue;
        total += sz;
        items.push_back({entry.path(), sz, mt});
    }
    if (total <= kMaxDiskCacheBytes) return;
    std::sort(items.begin(), items.end(), [](Item const& a, Item const& b) { return a.mtime < b.mtime; });
    for (auto const& item : items) {
        if (total <= kDiskEvictTargetBytes) break;
        std::filesystem::remove(item.path, ec);
        if (!ec) total = total > item.size ? total - item.size : 0;
    }
}

inline void DiskKeep(std::string_view url, QByteArray const& bytes) {
    if (!IsCacheableUrl(url) || bytes.isEmpty() || static_cast<size_t>(bytes.size()) > kMaxCacheFileBytes) return;
    auto dir = ResolveCacheDir();
    if (dir.empty()) return;
    auto& shared = State();
    std::string name = CacheFileName(url);
    auto finalPath = dir / name;
    uint64_t seq = shared.tmp_seq.fetch_add(1) + 1;
    auto tmpPath = dir / (name + "." + std::to_string(seq) + ".tmp");

    QFile file(Wide(tmpPath.string()));
    if (!file.open(QIODevice::WriteOnly | QIODevice::Truncate)) return;
    bool ok = file.write(bytes) == bytes.size() && file.flush();
    file.close();
    std::error_code ec;
    if (!ok) {
        std::filesystem::remove(tmpPath, ec);
        return;
    }
    std::filesystem::rename(tmpPath, finalPath, ec);
    if (ec) {
        std::filesystem::remove(tmpPath, ec);
        return;
    }
    uint64_t writes = shared.disk_writes.fetch_add(1) + 1;
    if (writes % kDiskEvictInterval == 0 && !shared.evicting.exchange(true)) {
        std::thread([dir] { EvictDiskCache(dir); }).detach();
    }
}

inline bool Refused(std::string const& url) {
    auto& shared = State();
    std::lock_guard held(shared.lock);
    auto found = shared.refused.find(url);
    if (found == shared.refused.end()) return false;
    shared.refused_lru.splice(shared.refused_lru.end(), shared.refused_lru, found->second);
    return true;
}

inline void Refuse(std::string const& url) {
    auto& shared = State();
    std::lock_guard held(shared.lock);
    if (auto found = shared.refused.find(url); found != shared.refused.end()) {
        shared.refused_lru.splice(shared.refused_lru.end(), shared.refused_lru, found->second);
        return;
    }
    shared.refused_lru.push_back(url);
    auto inserted = std::prev(shared.refused_lru.end());
    shared.refused.emplace(*inserted, inserted);
    while (shared.refused_lru.size() > kMaxRefusedUrls) {
        auto oldest = shared.refused_lru.begin();
        shared.refused.erase(*oldest);
        shared.refused_lru.pop_front();
    }
}

inline double Jitter() {
    thread_local std::mt19937 rng{std::random_device{}()};
    return std::uniform_real_distribution<double>(0.75, 1.25)(rng);
}

inline QNetworkAccessManager* NetworkManager() {
    static QNetworkAccessManager* manager = [] {
        auto* nam = new QNetworkAccessManager(QCoreApplication::instance());
        nam->setAutoDeleteReplies(false);
        return nam;
    }();
    return manager;
}

struct Inflight : std::enable_shared_from_this<Inflight> {
    struct Caller {
        std::weak_ptr<Waiter> waiter;
        std::function<void(QByteArray const&)> onBytes;
    };

    std::string url;
    Priority priority = Priority::Normal;
    std::vector<Caller> callers;
    size_t tries = 0;
    bool completed = false;
    bool active = false;
    bool queued = false;
    QPointer<QNetworkReply> reply;
    QPointer<QTimer> silenceTimer;

    bool AnyLive() const {
        for (auto const& c : callers) {
            if (auto w = c.waiter.lock(); w && !w->Ended()) return true;
        }
        return false;
    }

    bool AnyShown() const {
        for (auto const& c : callers) {
            if (auto w = c.waiter.lock(); w && !w->Ended() && w->Shown()) return true;
        }
        return false;
    }
};

inline void PumpQueue();

inline void CompleteInflight(std::shared_ptr<Inflight> const& task, QByteArray const& bytes, bool success) {
    auto& shared = State();
    std::vector<Inflight::Caller> notify;
    {
        std::lock_guard held(shared.lock);
        if (task->completed) return;
        task->completed = true;
        if (auto it = shared.inflight.find(task->url); it != shared.inflight.end() && it->second == task) {
            shared.inflight.erase(it);
        }
        notify.swap(task->callers);
    }
    if (success && !bytes.isEmpty()) {
        MemoryKeep("url:" + task->url, bytes);
        QByteArray copy = bytes;
        std::string urlCopy = task->url;
        QThreadPool::globalInstance()->start([urlCopy = std::move(urlCopy), copy = std::move(copy)] {
            DiskKeep(urlCopy, copy);
        });
    }
    for (auto const& c : notify) {
        if (auto w = c.waiter.lock(); w && !w->Ended() && c.onBytes) {
            c.onBytes(success ? bytes : QByteArray());
        }
    }
}

inline void StartHttpTry(std::shared_ptr<Inflight> task) {
    if (task->completed || !task->AnyLive()) {
        {
            auto& shared = State();
            std::lock_guard held(shared.lock);
            if (task->active && shared.active_requests > 0) --shared.active_requests;
            task->active = false;
        }
        CompleteInflight(task, {}, false);
        PumpQueue();
        return;
    }

    QNetworkRequest req{QUrl(Wide(task->url))};
    req.setAttribute(QNetworkRequest::RedirectPolicyAttribute, QNetworkRequest::NoLessSafeRedirectPolicy);
    req.setRawHeader("User-Agent", "Bern");
    QNetworkReply* reply = NetworkManager()->get(req);
    task->reply = reply;

    auto* silence = new QTimer(reply);
    silence->setSingleShot(true);
    silence->setInterval(kSilenceMs);
    task->silenceTimer = silence;

    QObject::connect(reply, &QNetworkReply::downloadProgress, silence, [silence](qint64, qint64) {
        silence->start();
    });
    QObject::connect(silence, &QTimer::timeout, reply, [reply] {
        reply->abort();
    });
    silence->start();

    QObject::connect(reply, &QNetworkReply::finished, reply, [task, reply, silence] {
        silence->stop();
        int httpStatus = reply->attribute(QNetworkRequest::HttpStatusCodeAttribute).toInt();
        auto err = reply->error();
        QByteArray data = (err == QNetworkReply::NoError) ? reply->readAll() : QByteArray();
        reply->deleteLater();
        task->reply = nullptr;
        task->silenceTimer = nullptr;

        {
            auto& shared = State();
            std::lock_guard held(shared.lock);
            if (task->active && shared.active_requests > 0) --shared.active_requests;
            task->active = false;
        }
        PumpQueue();

        if (task->completed || !task->AnyLive()) {
            CompleteInflight(task, {}, false);
            return;
        }
        if (err == QNetworkReply::NoError && httpStatus >= 200 && httpStatus <= 299 && !data.isEmpty()) {
            CompleteInflight(task, data, true);
            return;
        }
        bool permanent = (httpStatus >= 400 && httpStatus < 500 && httpStatus != 408 && httpStatus != 429) ||
                         err == QNetworkReply::ProtocolUnknownError ||
                         err == QNetworkReply::ContentNotFoundError ||
                         err == QNetworkReply::ContentAccessDenied ||
                         err == QNetworkReply::AuthenticationRequiredError;
        if (permanent) {
            Refuse(task->url);
            CompleteInflight(task, {}, false);
            return;
        }
        if (task->tries < std::size(kWaits)) {
            double waitSecs = kWaits[task->tries++] * Jitter();
            auto ms = std::chrono::milliseconds(std::max<int64_t>(100, static_cast<int64_t>(waitSecs * 1000.0)));
            Host::After(ms, [task] {
                if (task->completed || !task->AnyLive()) return;
                {
                    auto& shared = State();
                    std::lock_guard held(shared.lock);
                    if (!task->queued && !task->active) {
                        task->queued = true;
                        shared.queued_requests.push_back(task);
                    }
                }
                PumpQueue();
            });
        } else {
            CompleteInflight(task, {}, false);
        }
    });
}

inline void PumpQueue() {
    std::vector<std::shared_ptr<Inflight>> toStart;
    {
        auto& shared = State();
        std::lock_guard held(shared.lock);
        while (shared.active_requests < kMaxConcurrentRequests && !shared.queued_requests.empty()) {
            auto best = shared.queued_requests.begin();
            for (auto it = shared.queued_requests.begin(); it != shared.queued_requests.end(); ++it) {
                if (static_cast<uint8_t>((*it)->priority) > static_cast<uint8_t>((*best)->priority)) best = it;
            }
            auto task = std::move(*best);
            shared.queued_requests.erase(best);
            task->queued = false;
            if (task->completed || !task->AnyLive()) continue;
            task->active = true;
            ++shared.active_requests;
            toStart.push_back(std::move(task));
        }
    }
    for (auto& task : toStart) {
        Host::Post([task = std::move(task)]() mutable { StartHttpTry(std::move(task)); });
    }
}

}  // namespace detail

inline void SetBundleId(std::string const& bundleId) {
    if (bundleId.empty()) return;
    auto sanitized = detail::SanitizeFolderSegment(bundleId);
    auto& shared = detail::State();
    std::lock_guard held(shared.lock);
    if (shared.bundle_id == sanitized) return;
    shared.bundle_id = std::move(sanitized);
    shared.cache_dir_resolved = false;
    shared.cache_dir.clear();
}

inline std::string UrlKey(std::string_view url) {
    return "url:" + std::string(url);
}

inline std::optional<QByteArray> MemoryFind(std::string const& key) {
    return detail::MemoryFind(key);
}

inline void MemoryKeep(std::string const& key, QByteArray const& bytes) {
    detail::MemoryKeep(key, bytes);
}

inline std::optional<QImage> DecodedFind(std::string const& key) {
    return detail::DecodedFind(key);
}

inline void DecodedKeep(std::string const& key, QImage const& image) {
    detail::DecodedKeep(key, image);
}

/// Trim raw-byte and decoded-image memory caches (for idle/background reclamation).
inline void TrimCaches(bool idle = true) {
    detail::DecodedTrim(idle ? kIdleDecodedCacheBytes : 0);
    detail::MemoryTrim(idle ? kIdleMemoryCacheBytes : 0);
}

/// Cancel a waiter and immediately drop queued or orphaned active HTTP requests.
inline void Cancel(std::shared_ptr<Waiter> const& waiter) {
    if (!waiter) return;
    waiter->End();
    std::vector<std::shared_ptr<detail::Inflight>> toAbort;
    {
        auto& shared = detail::State();
        std::lock_guard held(shared.lock);
        std::erase_if(shared.waiters, [](auto const& w) {
            auto locked = w.lock();
            return !locked || locked->Ended();
        });
        for (auto it = shared.queued_requests.begin(); it != shared.queued_requests.end();) {
            auto& task = *it;
            if (!task || task->completed || !task->AnyLive()) {
                if (task) {
                    task->queued = false;
                    task->completed = true;
                    if (auto inf = shared.inflight.find(task->url); inf != shared.inflight.end() && inf->second == task) {
                        shared.inflight.erase(inf);
                    }
                }
                it = shared.queued_requests.erase(it);
            } else {
                ++it;
            }
        }
        for (auto it = shared.inflight.begin(); it != shared.inflight.end();) {
            auto& task = it->second;
            if (!task || task->completed) {
                it = shared.inflight.erase(it);
                continue;
            }
            if (!task->AnyLive()) {
                if (task->active) toAbort.push_back(task);
                task->completed = true;
                it = shared.inflight.erase(it);
            } else {
                ++it;
            }
        }
    }
    for (auto& task : toAbort) {
        Host::Post([task = std::move(task)] {
            if (task->silenceTimer) task->silenceTimer->stop();
            if (task->reply) task->reply->abort();
        });
    }
}

inline void TryAgain() {
    auto& shared = detail::State();
    std::vector<std::shared_ptr<Waiter>> waiting;
    {
        std::lock_guard held(shared.lock);
        std::erase_if(shared.waiters, [](auto const& w) { return w.expired(); });
        for (auto const& w : shared.waiters)
            if (auto locked = w.lock()) waiting.push_back(std::move(locked));
    }
    for (auto const& w : waiting) w->Wake();
}

inline void NetworkChanged(bool online) {
    if (!online) return;
    {
        auto& shared = detail::State();
        std::lock_guard held(shared.lock);
        shared.refused.clear();
        shared.refused_lru.clear();
    }
    TryAgain();
}

/// Fetch raw picture bytes asynchronously from `file://`, `:/`, engine-served
/// streams (`bern_files_read`), or `http(s)://`. `onBytes` always runs on the
/// Qt UI thread (with empty `QByteArray` if unavailable).
inline void FetchAsync(
    std::string const& url,
    std::shared_ptr<Waiter> waiter,
    std::function<void(QByteArray const&)> onBytes,
    Priority priority = Priority::Normal
) {
    if (!waiter || waiter->Ended() || url.empty()) return;

    if (auto cached = detail::MemoryFind(UrlKey(url)); cached && !cached->isEmpty()) {
        Host::Post([waiter, onBytes = std::move(onBytes), data = *cached] {
            if (!waiter->Ended() && onBytes) onBytes(data);
        });
        return;
    }

    // Qt resource or local file path / file:// URL.
    if (url.starts_with(":/") || url.starts_with("qrc:/") || url.starts_with("/") || url.starts_with("file:")) {
        QString path;
        if (url.starts_with("qrc:/")) path = Wide(":" + url.substr(3));
        else if (url.starts_with("file:")) {
            if (auto local = Host::FilePath(url)) path = *local;
        } else {
            path = Wide(url);
        }
        QThreadPool::globalInstance()->start([url, path, waiter, onBytes = std::move(onBytes)]() mutable {
            if (waiter->Ended()) return;
            QByteArray data;
            if (!path.isEmpty()) {
                QFile file(path);
                if (file.open(QIODevice::ReadOnly)) data = file.readAll();
            }
            if (!data.isEmpty()) detail::MemoryKeep(UrlKey(url), data);
            Host::Post([waiter, onBytes = std::move(onBytes), data = std::move(data)] {
                if (!waiter->Ended() && onBytes) onBytes(data);
            });
        });
        return;
    }

    // Engine-served URL (`bern::files::serve`).
    if (Host::Serves(url)) {
        QThreadPool::globalInstance()->start([url, waiter, onBytes = std::move(onBytes)]() mutable {
            if (waiter->Ended()) return;
            auto raw = Host::ServedBytes(url);
            QByteArray data(reinterpret_cast<char const*>(raw.data()), static_cast<qsizetype>(raw.size()));
            if (!data.isEmpty()) detail::MemoryKeep(UrlKey(url), data);
            Host::Post([waiter, onBytes = std::move(onBytes), data = std::move(data)] {
                if (!waiter->Ended() && onBytes) onBytes(data);
            });
        });
        return;
    }

    // HTTP / HTTPS URL with disk cache + deduplicated in-flight fetch.
    if (!detail::StartsWithIgnoreCase(url, "http://") && !detail::StartsWithIgnoreCase(url, "https://")) {
        Host::Post([waiter, onBytes = std::move(onBytes)] {
            if (!waiter->Ended() && onBytes) onBytes(QByteArray());
        });
        return;
    }
    if (detail::Refused(url)) {
        Host::Post([waiter, onBytes = std::move(onBytes)] {
            if (!waiter->Ended() && onBytes) onBytes(QByteArray());
        });
        return;
    }

    std::shared_ptr<detail::Inflight> task;
    bool isLeader = false;
    {
        auto& shared = detail::State();
        std::lock_guard held(shared.lock);
        shared.waiters.push_back(waiter);
        if (auto it = shared.inflight.find(url); it != shared.inflight.end() && !it->second->completed) {
            task = it->second;
            if (static_cast<uint8_t>(priority) > static_cast<uint8_t>(task->priority)) {
                task->priority = priority;
            }
        } else {
            task = std::make_shared<detail::Inflight>();
            task->url = url;
            task->priority = priority;
            shared.inflight[url] = task;
            isLeader = true;
        }
        task->callers.push_back({waiter, std::move(onBytes)});
    }

    if (isLeader) {
        QThreadPool::globalInstance()->start([task] {
            if (!task->AnyLive()) {
                Host::Post([task] { detail::CompleteInflight(task, {}, false); });
                return;
            }
            if (auto cached = detail::DiskFind(task->url); cached && !cached->isEmpty()) {
                Host::Post([task, data = *cached] { detail::CompleteInflight(task, data, true); });
                return;
            }
            {
                auto& shared = detail::State();
                std::lock_guard held(shared.lock);
                task->queued = true;
                shared.queued_requests.push_back(task);
            }
            detail::PumpQueue();
        });
    }
}

/// Fetch and decode an image asynchronously, delivering the decoded `QImage`
/// on the Qt UI thread.
inline void LoadImageAsync(
    std::string const& url,
    std::shared_ptr<Waiter> waiter,
    QSize targetSize,
    double dpr,
    std::optional<QColor> tint,
    std::function<void(QImage const&)> onImage,
    Priority priority = Priority::Normal
) {
    FetchAsync(url, waiter, [waiter, targetSize, dpr, tint, onImage = std::move(onImage)](QByteArray const& bytes) mutable {
        if (waiter->Ended()) return;
        if (bytes.isEmpty()) {
            if (onImage) onImage(QImage());
            return;
        }
        QThreadPool::globalInstance()->start([bytes, waiter, targetSize, dpr, tint, onImage = std::move(onImage)]() mutable {
            if (waiter->Ended()) return;
            QImage decoded = DecodeImage(bytes, targetSize, dpr, tint);
            Host::Post([waiter, onImage = std::move(onImage), decoded = std::move(decoded)] {
                if (!waiter->Ended() && onImage) onImage(decoded);
            });
        });
    }, priority);
}

}  // namespace bern::pictures
