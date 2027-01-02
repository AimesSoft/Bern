// Bern runtime for Linux / Qt 6: core runtime implementation.
// Generated build input; do not edit.

#include "bern_base.h"

#include <atomic>
#include <cctype>
#include <climits>
#include <condition_variable>
#include <cstdlib>
#include <filesystem>
#include <thread>

#include <fcntl.h>
#include <sys/file.h>
#include <unistd.h>

#include <QApplication>
#include <QBuffer>
#include <QClipboard>
#include <QCoreApplication>
#include <QDesktopServices>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QFontDatabase>
#include <QGuiApplication>
#include <QLocalServer>
#include <QLocalSocket>
#include <QLocale>
#include <QMetaObject>
#include <QMimeData>
#include <QProcess>
#include <QScreen>
#include <QStandardPaths>
#include <QThread>
#include <QTimer>
#include <QUrl>

#ifdef QT_DBUS_LIB
#include <QDBusInterface>
#include <QDBusReply>
#endif

#ifdef BERN_WITH_MULTIMEDIA
#include <QAudioOutput>
#include <QMediaPlayer>
#include <QVideoFrame>
#include <QVideoSink>
#endif

namespace bern {

void Report(std::string_view message) {
    std::fprintf(stderr, "bern: %.*s\n", static_cast<int>(message.size()), message.data());
    std::fflush(stderr);
    constexpr std::string_view kTarget = "bern.qt";
    bern_log(
        3,
        reinterpret_cast<uint8_t const*>(kTarget.data()),
        kTarget.size(),
        reinterpret_cast<uint8_t const*>(message.data()),
        message.size());
}

static void ReportCurrent(char const* where) {
    try {
        throw;
    } catch (std::exception const& error) {
        Report(std::string(where) + ": " + error.what());
    } catch (...) {
        Report(std::string(where) + ": unknown error");
    }
}

// ---------------------------------------------------------------------------
// Values

static Values const kNoValues;
static std::string const kNoText;

Values const& Value::Items() const {
    return (box && kind != Kind::Text) ? *static_cast<Values const*>(box.get()) : kNoValues;
}

std::string const& Value::Str() const {
    return (box && kind == Kind::Text) ? *static_cast<std::string const*>(box.get()) : kNoText;
}

bool Value::operator==(Value const& other) const {
    if (kind != other.kind) return false;
    switch (kind) {
    case Kind::Unit: return true;
    case Kind::Bool: return b == other.b;
    case Kind::Int: return i == other.i;
    case Kind::Float: return f == other.f;
    case Kind::Text: return box == other.box || Str() == other.Str();
    case Kind::Enum:
        if (variant != other.variant) return false;
        [[fallthrough]];
    default:
        return box == other.box || Items() == other.Items();
    }
}

namespace Codec {

void Encode(Value const& value, BType const& type, TypeTable const& types, Writer& w) {
    switch (type.kind) {
    case BType::Kind::Unit: return;
    case BType::Kind::Bool: w.U8(value.b ? 1 : 0); return;
    case BType::Kind::Int: w.I64(value.kind == Value::Kind::Float ? static_cast<int64_t>(value.f) : value.i); return;
    case BType::Kind::Float: w.F64(value.kind == Value::Kind::Int ? static_cast<double>(value.i) : value.f); return;
    case BType::Kind::Text: w.Text(value.Str()); return;
    case BType::Kind::Enum: {
        w.U32(value.variant);
        auto found = types.enums.find(type.name);
        if (found == types.enums.end() || value.variant >= found->second.size()) return;
        auto const& fields = found->second[value.variant].fields;
        auto const& items = value.Items();
        for (size_t i = 0; i < fields.size() && i < items.size(); ++i) Encode(items[i], fields[i], types, w);
        return;
    }
    case BType::Kind::Optional:
        if (!value.IsSome()) { w.U8(0); return; }
        w.U8(1);
        Encode(value.Items()[0], *type.inner, types, w);
        return;
    case BType::Kind::Record: {
        auto found = types.records.find(type.name);
        if (found == types.records.end()) return;
        auto const& items = value.Items();
        for (size_t i = 0; i < found->second.size() && i < items.size(); ++i) Encode(items[i], found->second[i], types, w);
        return;
    }
    case BType::Kind::List: {
        auto const& items = value.Items();
        w.U32(static_cast<uint32_t>(items.size()));
        for (auto const& item : items) Encode(item, *type.inner, types, w);
        return;
    }
    }
}

Value Decode(BType const& type, TypeTable const& types, Reader& r) {
    switch (type.kind) {
    case BType::Kind::Unit: return Value::Unit();
    case BType::Kind::Bool: {
        auto byte = r.U8();
        if (byte > 1) throw DecodeError("invalid bool byte");
        return Value::Bool(byte == 1);
    }
    case BType::Kind::Int: return Value::Int(r.I64());
    case BType::Kind::Float: return Value::Float(r.F64());
    case BType::Kind::Text: return Value::Text(r.Text());
    case BType::Kind::Enum: {
        auto found = types.enums.find(type.name);
        if (found == types.enums.end()) throw DecodeError("unknown enum `" + type.name + "`");
        auto index = r.U32();
        if (index >= found->second.size()) throw DecodeError("`" + type.name + "` has no such variant");
        Values fields;
        for (auto const& field : found->second[index].fields) fields.push_back(Decode(field, types, r));
        return Value::Enum(index, std::move(fields));
    }
    case BType::Kind::Optional: {
        auto flag = r.U8();
        if (flag == 0) return Value::None();
        if (flag != 1) throw DecodeError("invalid optional flag");
        return Value::Some(Decode(*type.inner, types, r));
    }
    case BType::Kind::Record: {
        auto found = types.records.find(type.name);
        if (found == types.records.end()) throw DecodeError("unknown record `" + type.name + "`");
        Values fields;
        for (auto const& field : found->second) fields.push_back(Decode(field, types, r));
        return Value::Record(std::move(fields));
    }
    case BType::Kind::List: {
        auto count = r.U32();
        Values items;
        items.reserve(count);
        for (uint32_t i = 0; i < count; ++i) items.push_back(Decode(*type.inner, types, r));
        return Value::List(std::move(items));
    }
    }
    throw DecodeError("unknown type");
}

Value DecodeStateField(BType const& type, bool keyed, Value const& current, TypeTable const& types, Reader& r) {
    if (!keyed) return Decode(type, types, r);
    auto mode = r.U8();
    if (mode == 0) return Decode(type, types, r);
    if (mode != 1 || type.kind != BType::Kind::List || current.kind != Value::Kind::List)
        throw DecodeError("invalid keyed list patch");
    auto total = r.U32();
    auto segments = r.U32();
    auto const& prev = current.Items();
    Values out;
    out.reserve(std::min<uint32_t>(total, 4096));
    for (uint32_t s = 0; s < segments; ++s) {
        auto tag = r.U8();
        if (tag == 0) {
            auto start = static_cast<size_t>(r.U32());
            auto len = static_cast<size_t>(r.U32());
            if (start > prev.size() || len > prev.size() - start)
                throw DecodeError("keyed list copy out of bounds");
            out.insert(out.end(), prev.begin() + start, prev.begin() + start + len);
        } else if (tag == 1) {
            auto len = r.U32();
            for (uint32_t i = 0; i < len; ++i) out.push_back(Decode(*type.inner, types, r));
        } else {
            throw DecodeError("invalid keyed list segment");
        }
    }
    if (out.size() != total) throw DecodeError("keyed list length mismatch");
    return Value::List(std::move(out));
}

Bytes ToBytes(Value const& value, BType const& type, TypeTable const& types) {
    Writer w;
    Encode(value, type, types, w);
    return std::move(w.bytes);
}

}  // namespace Codec

namespace R {

Value At(Value const& value, std::initializer_list<int> path) {
    Value current = value;
    for (int index : path) {
        if (current.kind != Value::Kind::Record || index < 0 || index >= static_cast<int>(current.Items().size()))
            return Value::Unit();
        Value next = current.Items()[static_cast<size_t>(index)];
        current = std::move(next);
    }
    return current;
}

Value Neg(Value const& value) {
    if (value.kind == Value::Kind::Int) return Value::Int(-value.i);
    if (value.kind == Value::Kind::Float) return Value::Float(-value.f);
    return value;
}

static std::optional<int> Order(Value const& a, Value const& b) {
    auto compare = [](auto x, auto y) { return x < y ? -1 : x > y ? 1 : 0; };
    using K = Value::Kind;
    if (a.kind == K::Int && b.kind == K::Int) return compare(a.i, b.i);
    if (a.kind == K::Float && b.kind == K::Float) return compare(a.f, b.f);
    if (a.kind == K::Int && b.kind == K::Float) return compare(static_cast<double>(a.i), b.f);
    if (a.kind == K::Float && b.kind == K::Int) return compare(a.f, static_cast<double>(b.i));
    if (a.kind == K::Text && b.kind == K::Text) return a.Str().compare(b.Str()) < 0 ? -1 : a.Str() == b.Str() ? 0 : 1;
    return std::nullopt;
}

Value Lt(Value const& a, Value const& b) { auto o = Order(a, b); return Value::Bool(o && *o < 0); }
Value Le(Value const& a, Value const& b) { auto o = Order(a, b); return Value::Bool(o && *o <= 0); }
Value Gt(Value const& a, Value const& b) { auto o = Order(a, b); return Value::Bool(o && *o > 0); }
Value Ge(Value const& a, Value const& b) { auto o = Order(a, b); return Value::Bool(o && *o >= 0); }

std::optional<Value> Some(Value const& value) {
    if (value.IsSome()) return value.Items()[0];
    return std::nullopt;
}

std::string Number(double value) {
    if (value == std::floor(value) && std::abs(value) < 1e15) return std::to_string(static_cast<int64_t>(value));
    char buffer[64];
    auto result = std::to_chars(buffer, buffer + sizeof buffer, value);
    return std::string(buffer, result.ptr);
}

QString Plain(Value const& value) {
    switch (value.kind) {
    case Value::Kind::Text: return Wide(value.Str());
    case Value::Kind::Int: return QString::number(static_cast<qlonglong>(value.i));
    case Value::Kind::Float: return Wide(Number(value.f));
    case Value::Kind::Bool: return value.b ? QStringLiteral("true") : QStringLiteral("false");
    default: return QString();
    }
}

double AsDouble(Value const& value) {
    if (value.kind == Value::Kind::Float) return value.f;
    if (value.kind == Value::Kind::Int) return static_cast<double>(value.i);
    return 0;
}

std::vector<double> Numbers(Value const& value) {
    std::vector<double> numbers;
    if (value.kind != Value::Kind::List) return numbers;
    for (auto const& item : value.Items()) numbers.push_back(AsDouble(item));
    return numbers;
}

std::optional<std::string> Url(Value const& value) {
    Value inner = value;
    if (inner.kind == Value::Kind::Optional) {
        if (!inner.IsSome()) return std::nullopt;
        Value some = inner.Items()[0];
        inner = std::move(some);
    }
    if (inner.kind == Value::Kind::Record && !inner.Items().empty() &&
        inner.Items()[0].kind == Value::Kind::Text && !inner.Items()[0].Str().empty()) {
        return inner.Items()[0].Str();
    }
    return std::nullopt;
}

std::string VariantName(Value const& value, char const* enumName) {
    if (value.kind != Value::Kind::Enum || !Host::catalog || !enumName) return {};
    auto found = Host::catalog->types.enums.find(enumName);
    if (found == Host::catalog->types.enums.end() || value.variant >= found->second.size()) return {};
    return found->second[value.variant].name;
}

std::string AsText(Value const& value) { return value.kind == Value::Kind::Text ? value.Str() : std::string(); }
Values const& AsList(Value const& value) { return value.kind == Value::Kind::List ? value.Items() : kNoValues; }

std::optional<uint32_t> Tag(Value const& value) {
    if (value.kind == Value::Kind::Enum) return value.variant;
    return std::nullopt;
}

Value Payload(Value const& value, int field) {
    if (value.kind == Value::Kind::Enum && field >= 0 && field < static_cast<int>(value.Items().size()))
        return value.Items()[static_cast<size_t>(field)];
    return Value::Unit();
}

std::string KeyText(Value const& value) {
    switch (value.kind) {
    case Value::Kind::Int: return std::to_string(value.i);
    case Value::Kind::Text: return value.Str();
    case Value::Kind::Float: return Number(value.f);
    case Value::Kind::Bool: return value.b ? "true" : "false";
    case Value::Kind::Enum: return std::to_string(value.variant);
    default: return {};
    }
}

}  // namespace R

// ---------------------------------------------------------------------------
// Reactive

void Scope::OnDispose(std::function<void()> cleanup) {
    if (disposed || silenced) cleanup();
    else cleanups.push_back(std::move(cleanup));
}

void Scope::OnImmediateDispose(std::function<void()> cleanup) {
    if (disposed || silenced) cleanup();
    else immediateCleanups.push_back(std::move(cleanup));
}

std::shared_ptr<bool> Scope::LiveToken() {
    if (!live) live = std::make_shared<bool>(!silenced && !disposed);
    return live;
}

void Scope::Silence() {
    if (silenced) return;
    silenced = true;
    if (live) *live = false;
    auto immediate = std::move(immediateCleanups);
    immediateCleanups.clear();
    for (auto it = immediate.rbegin(); it != immediate.rend(); ++it) {
        try { (*it)(); } catch (...) { ReportCurrent("cleanup"); }
    }
    auto pendingEffects = std::move(effects);
    effects.clear();
    for (auto const& weak : pendingEffects) {
        if (auto effect = weak.lock()) effect->Silence();
    }
}

bool Scope::DisposeSome(size_t batch) {
    if (disposed) return true;
    Silence();
    size_t ran = 0;
    while (!cleanups.empty() && ran < batch) {
        auto fn = std::move(cleanups.back());
        cleanups.pop_back();
        try { fn(); } catch (...) { ReportCurrent("cleanup"); }
        ++ran;
    }
    if (cleanups.empty()) {
        disposed = true;
        return true;
    }
    return false;
}

void Scope::Dispose() {
    if (disposed) return;
    Silence();
    disposed = true;
    auto pending = std::move(cleanups);
    cleanups.clear();
    for (auto it = pending.rbegin(); it != pending.rend(); ++it) {
        try { (*it)(); } catch (...) { ReportCurrent("cleanup"); }
    }
}

void Effect::Schedule() {
    if (disposed || silenced) return;
    if (Reactive::depth > 0) {
        if (!queued) {
            queued = true;
            Reactive::queue.push_back(shared_from_this());
        }
    } else {
        Run();
    }
}

static void ClearSources(Effect* effect) {
    auto sources = std::move(effect->sources);
    effect->sources.clear();
    for (auto const& source : sources)
        if (auto locked = source.lock()) locked->Forget(effect);
}

void Effect::Run() {
    queued = false;
    if (disposed || silenced) return;
    auto self = shared_from_this();
    ClearSources(this);
    auto previous = std::move(inner);
    if (previous) previous->Dispose();
    inner = std::make_unique<Scope>();
    auto scope = inner.get();
    auto saved = Reactive::observer;
    Reactive::observer = this;
    try {
        scope->Run(body);
    } catch (...) {
        ReportCurrent("effect");
    }
    Reactive::observer = saved;
    previous.reset();
}

void Effect::Silence() {
    if (silenced || disposed) return;
    silenced = true;
    if (inner) inner->Silence();
}

void Effect::Dispose() {
    if (disposed) return;
    silenced = true;
    disposed = true;
    ClearSources(this);
    if (inner) inner->Dispose();
}

namespace Reactive {

static std::vector<std::shared_ptr<Effect>> unowned;

void Run(std::function<void()> body) {
    auto effect = std::make_shared<Effect>();
    effect->body = std::move(body);
    if (current) {
        current->effects.push_back(effect);
        current->OnDispose([effect] { effect->Dispose(); });
    } else {
        unowned.push_back(effect);
    }
    effect->Run();
}

void OnCleanup(std::function<void()> cleanup) {
    if (current) current->OnDispose(std::move(cleanup));
}

void OnImmediateCleanup(std::function<void()> cleanup) {
    if (current) current->OnImmediateDispose(std::move(cleanup));
}

void Drain() {
    if (drainDepth == 0) ++drainEpoch;
    ++drainDepth;
    struct Guard {
        ~Guard() { --drainDepth; }
    } guard;
    while (!queue.empty()) {
        auto next = std::move(queue);
        queue.clear();
        for (auto const& effect : next) effect->Run();
    }
}

}  // namespace Reactive

// ---------------------------------------------------------------------------
// Text

namespace Text {

using Table = std::unordered_map<std::string, QString>;

static Strings const* all = nullptr;
static std::vector<std::string> supported;
static Cell<std::string> language{std::string("en")};
static std::string defaultLanguage;
static std::string catalogBundleId;
static Cell<bool> followsSystem{true};
static Cell<Table const*> strings{nullptr};

static Table const* TableFor(std::string const& tag) {
    if (!all) return nullptr;
    auto found = all->find(tag);
    return found == all->end() ? nullptr : &found->second;
}

static std::string Lower(std::string text) {
    std::transform(text.begin(), text.end(), text.begin(),
        [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return text;
}

static std::string NormalizeLocaleTag(std::string tag) {
    auto dot = tag.find('.');
    if (dot != std::string::npos) tag.resize(dot);
    auto at = tag.find('@');
    if (at != std::string::npos) tag.resize(at);
    std::replace(tag.begin(), tag.end(), '_', '-');
    return tag;
}

/// The supported language that best matches the user's system languages.
static std::string Choose(std::string const& fallback) {
    std::vector<std::string> wanted;
    QLocale const sys = QLocale::system();
    for (QString const& lang : sys.uiLanguages()) {
        auto normalized = NormalizeLocaleTag(Utf8(lang));
        if (!normalized.empty()) wanted.push_back(std::move(normalized));
    }
    if (auto bcp = NormalizeLocaleTag(Utf8(sys.bcp47Name())); !bcp.empty()) {
        wanted.push_back(std::move(bcp));
    }
    for (char const* envName : {"LC_ALL", "LC_MESSAGES", "LANG"}) {
        if (char const* val = std::getenv(envName); val && *val) {
            auto normalized = NormalizeLocaleTag(val);
            if (!normalized.empty() && normalized != "C" && normalized != "POSIX") {
                wanted.push_back(std::move(normalized));
            }
        }
    }
    for (auto const& tag : wanted)
        for (auto const& candidate : supported)
            if (Lower(candidate) == Lower(tag)) return candidate;
    for (auto const& tag : wanted) {
        auto lower = Lower(tag);
        auto starts = [&](char const* prefix) { return lower.rfind(prefix, 0) == 0; };
        std::string script = starts("zh-tw") || starts("zh-hk") || starts("zh-mo") || starts("zh-hant") ? "zh-hant"
            : starts("zh") ? "zh-hans"
            : lower.substr(0, lower.find('-'));
        for (auto const& candidate : supported)
            if (Lower(candidate) == script) return candidate;
        for (auto const& candidate : supported)
            if (Lower(candidate).substr(0, Lower(candidate).find('-')) == script) return candidate;
    }
    return fallback;
}

static QString SanitizeSegment(std::string_view text) {
    QString out;
    out.reserve(static_cast<qsizetype>(text.size()));
    for (unsigned char c : text) {
        if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '.' || c == '-' || c == '_') {
            out.append(QChar(c));
        } else {
            out.append(QChar('_'));
        }
    }
    return out.isEmpty() ? QStringLiteral("default") : out;
}

static QString KeptLanguageFilePath() {
    QString base = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
    if (base.isEmpty()) base = QDir::homePath() + QStringLiteral("/.config");
    QString key = !catalogBundleId.empty()
        ? SanitizeSegment(catalogBundleId)
        : (QCoreApplication::instance() ? SanitizeSegment(Utf8(QCoreApplication::applicationName())) : QStringLiteral("default"));
    return base + QStringLiteral("/bern/language/") + key + QStringLiteral(".txt");
}

static std::string KeptLanguage() {
    QFile file(KeptLanguageFilePath());
    if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) return {};
    QString text = QString::fromUtf8(file.read(64)).trimmed();
    return Utf8(text);
}

static void KeepLanguage(std::string const& tag) {
    QString path = KeptLanguageFilePath();
    QDir().mkpath(QFileInfo(path).absolutePath());
    QFile file(path);
    if (file.open(QIODevice::WriteOnly | QIODevice::Truncate | QIODevice::Text)) {
        file.write(tag.data(), static_cast<qint64>(tag.size()));
        file.flush();
    }
}

static void ForgetLanguage() {
    QFile::remove(KeptLanguageFilePath());
}

void Install(Catalog const& catalog) {
    all = &catalog.strings;
    supported = catalog.languages;
    defaultLanguage = catalog.defaultLanguage;
    catalogBundleId = catalog.bundleId.empty() ? catalog.id : catalog.bundleId;
    auto kept = KeptLanguage();
    bool known = std::find(supported.begin(), supported.end(), kept) != supported.end();
    auto chosen = known ? kept : Choose(catalog.defaultLanguage);
    followsSystem.Set(!known);
    language.Set(chosen);
    bern_platform_language(reinterpret_cast<uint8_t const*>(chosen.data()), chosen.size());
    strings.Set(TableFor(chosen));
}

std::string const& Language() { return language.Get(); }
std::string const& PeekLanguage() { return language.Peek(); }
std::vector<std::string> const& Supported() { return supported; }

bool SetLanguage(std::string const& tag) {
    if (std::find(supported.begin(), supported.end(), tag) == supported.end()) return false;
    KeepLanguage(tag);
    Reactive::Batch([&] {
        followsSystem.Set(false);
        language.Set(tag);
        strings.Set(TableFor(tag));
    });
    bern_platform_language(reinterpret_cast<uint8_t const*>(tag.data()), tag.size());
    return true;
}

bool FollowsSystem() { return followsSystem.Get(); }

void FollowSystem() {
    ForgetLanguage();
    auto chosen = Choose(defaultLanguage);
    Reactive::Batch([&] {
        followsSystem.Set(true);
        language.Set(chosen);
        strings.Set(TableFor(chosen));
    });
    bern_platform_language(reinterpret_cast<uint8_t const*>(chosen.data()), chosen.size());
}

QString Tr(std::string_view key) {
    if (auto table = strings.Get()) {
        auto found = table->find(std::string(key));
        if (found != table->end()) return found->second;
    }
    return Wide(key);
}

using Args = std::vector<std::pair<std::string, Arg>>;

struct Piece {
    enum class Kind : uint8_t { Text, Value, Hash, Plural, Date, Duration };
    Kind kind = Kind::Text;
    QString text;
    QString pattern;
    std::vector<std::pair<QString, std::vector<Piece>>> branches;
};

struct Parser {
    QStringView chars;
    qsizetype at = 0;

    static QString Trim(QStringView text) {
        return text.trimmed().toString();
    }

    QString Word(QStringView stops) {
        qsizetype start = at;
        while (at < chars.size() && !stops.contains(chars[at])) ++at;
        return Trim(chars.mid(start, at - start));
    }

    std::vector<Piece> Message(bool branch) {
        std::vector<Piece> pieces;
        auto push = [&](QChar c) {
            if (!pieces.empty() && pieces.back().kind == Piece::Kind::Text) pieces.back().text.append(c);
            else pieces.push_back({Piece::Kind::Text, QString(1, c), {}, {}});
        };
        while (at < chars.size()) {
            QChar c = chars[at];
            QChar next = (at + 1 < chars.size()) ? chars[at + 1] : QChar();
            if (c == u'{' && next == u'{') { push(u'{'); at += 2; }
            else if (c == u'}' && branch) return pieces;
            else if (c == u'}' && next == u'}') { push(u'}'); at += 2; }
            else if (c == u'#' && branch) { pieces.push_back({Piece::Kind::Hash, {}, {}, {}}); ++at; }
            else if (c == u'{') { ++at; pieces.push_back(Placeholder()); }
            else { push(c); ++at; }
        }
        return pieces;
    }

    Piece Placeholder() {
        QString name = Word(u",{}");
        if (at >= chars.size() || chars[at] != u',') {
            if (at < chars.size()) ++at;
            return {Piece::Kind::Value, name, {}, {}};
        }
        ++at;
        QString kind = Word(u",{}");
        if (at < chars.size()) ++at;
        if (kind != QStringLiteral("plural")) {
            QString pattern = Word(u"{}");
            if (at < chars.size()) ++at;
            return {kind == QStringLiteral("date") ? Piece::Kind::Date : Piece::Kind::Duration, name, pattern, {}};
        }
        Piece plural{Piece::Kind::Plural, name, {}, {}};
        while (true) {
            while (at < chars.size() && chars[at].isSpace()) ++at;
            if (at >= chars.size() || chars[at] == u'}') {
                if (at < chars.size()) ++at;
                return plural;
            }
            QString selector = Word(u"{}");
            if (at < chars.size()) ++at;
            auto branch = Message(true);
            plural.branches.emplace_back(std::move(selector), std::move(branch));
            if (at < chars.size()) ++at;
        }
    }
};

static Arg const* Find(Args const& args, QString const& name) {
    auto key = Utf8(name);
    for (auto const& [argName, value] : args)
        if (argName == key) return &value;
    return nullptr;
}

static QString Pad2(int64_t value) {
    QString text = QString::number(static_cast<qlonglong>(value));
    return (value >= 0 && value < 10) ? (QStringLiteral("0") + text) : text;
}

static int64_t FloorDiv(int64_t a, int64_t b) {
    auto quotient = a / b;
    return a % b != 0 && (a < 0) != (b < 0) ? quotient - 1 : quotient;
}

static int64_t Weekday(int64_t year, int64_t month, int64_t day) {
    static constexpr int64_t offsets[] = {0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4};
    auto m = std::clamp<int64_t>(month, 1, 12);
    auto y = m < 3 ? year - 1 : year;
    auto sundayFirst = ((y + FloorDiv(y, 4) - FloorDiv(y, 100) + FloorDiv(y, 400) + offsets[m - 1] + day) % 7 + 7) % 7;
    return (sundayFirst + 6) % 7;
}

static std::vector<std::pair<QChar, int>> Runs(QStringView pattern) {
    std::vector<std::pair<QChar, int>> out;
    for (QChar c : pattern) {
        bool letter = (c >= u'a' && c <= u'z') || (c >= u'A' && c <= u'Z');
        if (!out.empty() && out.back().first == c && letter) ++out.back().second;
        else out.emplace_back(c, 1);
    }
    return out;
}

static QString FormatDate(QStringView pattern, int64_t year, int64_t month, int64_t day) {
    QString out;
    for (auto [c, count] : Runs(pattern)) {
        if (c == u'y') out += count == 2 ? Pad2((year % 100 + 100) % 100) : QString::number(static_cast<qlonglong>(year));
        else if (c == u'M' && count == 1) out += QString::number(static_cast<qlonglong>(month));
        else if (c == u'M' && count == 2) out += Pad2(month);
        else if (c == u'M' && count == 3) out += Tr("bern.date.month." + std::to_string(month));
        else if (c == u'M') out += Tr("bern.date.month_long." + std::to_string(month));
        else if (c == u'd') out += count == 1 ? QString::number(static_cast<qlonglong>(day)) : Pad2(day);
        else if (c == u'E' && count == 3) out += Tr("bern.date.weekday." + std::to_string(Weekday(year, month, day) + 1));
        else if (c == u'E') out += Tr("bern.date.weekday_long." + std::to_string(Weekday(year, month, day) + 1));
        else out += QString(count, c);
    }
    return out;
}

static QString FormatDuration(QStringView pattern, double seconds) {
    int64_t total = std::isfinite(seconds) ? static_cast<int64_t>(std::floor(std::max(0.0, seconds))) : 0;
    bool hours = pattern.contains(u'h');
    bool minutes = pattern.contains(u'm');
    QString out;
    for (auto [c, count] : Runs(pattern)) {
        std::optional<int64_t> value;
        if (c == u'h') value = total / 3600;
        else if (c == u'm') value = hours ? total % 3600 / 60 : total / 60;
        else if (c == u's') value = hours || minutes ? total % 60 : total;
        if (value) out += count == 2 ? Pad2(*value) : QString::number(static_cast<qlonglong>(*value));
        else out += QString(count, c);
    }
    return out;
}

static std::pair<double, QString> NumberOf(Arg const* arg) {
    if (!arg) return {0, QString()};
    if (arg->kind == Arg::Kind::Number) return {arg->number, arg->text};
    if (arg->kind == Arg::Kind::Text) {
        auto text = Utf8(arg->text);
        double value = 0;
        auto result = std::from_chars(text.data(), text.data() + text.size(), value);
        if (result.ec != std::errc() || result.ptr != text.data() + text.size()) value = 0;
        return {value, arg->text};
    }
    return {0, QString()};
}

static char const* PluralCategory(std::string const& lang, double number) {
    auto base = lang.substr(0, lang.find_first_of("-_"));
    static constexpr char const* oneForm[] = {"zh", "ja", "ko", "vi", "th", "id", "ms"};
    bool single = std::any_of(std::begin(oneForm), std::end(oneForm), [&](char const* tag) { return base == tag; });
    return !single && number == 1 ? "one" : "other";
}

static void Write(QString& out, std::vector<Piece> const& pieces, std::string const& lang, Args const& args, QString const* hash) {
    for (auto const& piece : pieces) {
        switch (piece.kind) {
        case Piece::Kind::Text: out += piece.text; break;
        case Piece::Kind::Hash: if (hash) out += *hash; break;
        case Piece::Kind::Value:
            if (auto arg = Find(args, piece.text)) {
                if (arg->kind == Arg::Kind::Date)
                    out += QString::number(static_cast<qlonglong>(arg->year)) + u'-' + Pad2(arg->month) + u'-' + Pad2(arg->day);
                else
                    out += arg->text;
            }
            break;
        case Piece::Kind::Plural: {
            auto [value, shown] = NumberOf(Find(args, piece.text));
            QString exact = QStringLiteral("=") + Wide(R::Number(value));
            QString category = Wide(PluralCategory(lang, value));
            QString other = QStringLiteral("other");
            std::vector<Piece> const* chosen = nullptr;
            for (QString const* wanted : {&exact, &category, &other})
                for (auto const& [selector, branch] : piece.branches)
                    if (!chosen && selector == *wanted) chosen = &branch;
            if (chosen) Write(out, *chosen, lang, args, &shown);
            break;
        }
        case Piece::Kind::Date:
            if (auto arg = Find(args, piece.text); arg && arg->kind == Arg::Kind::Date)
                out += FormatDate(piece.pattern, arg->year, arg->month, arg->day);
            break;
        case Piece::Kind::Duration:
            out += FormatDuration(piece.pattern, NumberOf(Find(args, piece.text)).first);
            break;
        }
    }
}

static QString Format(QString const& source, Args const& args) {
    Parser parser{QStringView(source)};
    auto pieces = parser.Message(false);
    QString out;
    Write(out, pieces, Language(), args, nullptr);
    return out;
}

Arg ArgOf(Value const& value) {
    Arg arg(R::Plain(value));
    if (value.kind == Value::Kind::Int || value.kind == Value::Kind::Float) {
        arg.kind = Arg::Kind::Number;
        arg.number = R::AsDouble(value);
    }
    return arg;
}

Arg DateArg(Value const& value) {
    Arg arg;
    arg.kind = Arg::Kind::Date;
    if (value.kind == Value::Kind::Record && value.Items().size() >= 3) {
        arg.year = value.Items()[0].i;
        arg.month = value.Items()[1].i;
        arg.day = value.Items()[2].i;
    }
    return arg;
}

static Arg FieldArg(Value const& value, BType const& type) {
    if (type.kind == BType::Kind::Enum) return Arg(Display(value, type.name.c_str()));
    if (type.kind == BType::Kind::Record && type.name == "CalendarDate") return DateArg(value);
    return ArgOf(value);
}

QString Fmt(std::string_view key, std::initializer_list<std::pair<std::string_view, Arg>> args) {
    Args named;
    named.reserve(args.size());
    for (auto const& [name, value] : args) named.emplace_back(std::string(name), value);
    return Format(Tr(key), named);
}

QString Autonym(std::string const& tag) {
    if (tag == "zh-Hans") return QString::fromUtf8("\xe7\xae\x80\xe4\xbd\x93\xe4\xb8\xad\xe6\x96\x87");
    if (tag == "zh-Hant") return QString::fromUtf8("\xe7\xb9\x81\xe9\xab\x94\xe4\xb8\xad\xe6\x96\x87");
    QLocale locale(Wide(tag));
    QString native = locale.nativeLanguageName();
    if (!native.isEmpty()) return native;
    return Wide(tag);
}

QString Label(char const* enumName, uint32_t variant) {
    if (!Host::catalog || !enumName) return {};
    auto found = Host::catalog->types.enums.find(enumName);
    if (found == Host::catalog->types.enums.end() || variant >= found->second.size()) return {};
    auto const& def = found->second[variant];
    auto text = Tr(std::string(enumName) + "." + def.name);
    return def.shown.empty() ? text : Format(text, {});
}

QString Display(Value const& value, char const* enumName) {
    if (value.kind != Value::Kind::Enum || !enumName) return R::Plain(value);
    if (!Host::catalog) return {};
    auto found = Host::catalog->types.enums.find(enumName);
    if (found == Host::catalog->types.enums.end() || value.variant >= found->second.size()) return {};
    auto const& def = found->second[value.variant];
    auto text = Tr(std::string(enumName) + "." + def.name);
    if (def.shown.empty()) return text;
    Args args;
    auto const& fields = value.Items();
    for (auto const& [name, index] : def.shown)
        if (index < fields.size() && index < def.fields.size())
            args.emplace_back(name, FieldArg(fields[index], def.fields[index]));
    return Format(text, args);
}

}  // namespace Text

// ---------------------------------------------------------------------------
// Host

namespace Host {

static std::mutex lock;
static std::vector<std::function<void()>> pending;
static std::atomic<bool> drainScheduled{false};
static std::vector<Cell<Value>> engine;
static uint64_t revision = 0;
static uint64_t nextToken = 1;
struct Reply {
    Done done;
    std::function<void(Failure const&)> failed;
};
static std::unordered_map<uint64_t, Reply> replies;

static std::vector<std::string> rawArgs;
static QString claimedServerName;
static int lockFileFd = -1;
static std::unique_ptr<QLocalServer> localServer;

static void DrainPending() {
    drainScheduled.store(false, std::memory_order_release);
    std::vector<std::function<void()>> work;
    {
        std::lock_guard guard(lock);
        work.swap(pending);
    }
    if (work.empty()) return;
    auto began = std::chrono::steady_clock::now();
    for (auto& item : work) {
        try { item(); } catch (...) { ReportCurrent("posted work"); }
    }
    working += std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - began).count();
}

void Post(std::function<void()> work) {
    {
        std::lock_guard guard(lock);
        pending.push_back(std::move(work));
    }
    if (auto* app = QCoreApplication::instance()) {
        if (!drainScheduled.exchange(true, std::memory_order_acq_rel)) {
            QMetaObject::invokeMethod(app, [] { DrainPending(); }, Qt::QueuedConnection);
        }
    }
}

void After(std::chrono::milliseconds delay, std::function<void()> work) {
    int ms = static_cast<int>(std::clamp<int64_t>(delay.count(), 0, INT_MAX));
    auto schedule = [ms, work = std::move(work)]() mutable {
        auto* app = QCoreApplication::instance();
        if (!app) return;
        QTimer::singleShot(ms, app, [fn = std::move(work)] {
            try { fn(); } catch (...) { ReportCurrent("timer"); }
        });
    };
    auto* app = QCoreApplication::instance();
    if (app && QThread::currentThread() == app->thread()) {
        schedule();
    } else {
        Post(std::move(schedule));
    }
}

static std::string SanitizeSocketId(std::string_view id) {
    std::string out;
    out.reserve(id.size());
    for (unsigned char c : id) {
        if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '.' || c == '-' || c == '_') {
            out.push_back(static_cast<char>(c));
        } else {
            out.push_back('_');
        }
    }
    return out.empty() ? std::string("app") : out;
}

std::string FileUrl(QString const& path) {
    if (path.isEmpty()) return {};
    QString abs = QFileInfo(path).absoluteFilePath();
    return Utf8(QUrl::fromLocalFile(abs).toString(QUrl::FullyEncoded));
}

std::optional<QString> FilePath(std::string const& url) {
    QUrl parsed = QUrl::fromEncoded(QByteArray(url.data(), static_cast<qsizetype>(url.size())), QUrl::StrictMode);
    if (!parsed.isValid() || !parsed.isLocalFile()) return std::nullopt;
    QString local = parsed.toLocalFile();
    if (local.isEmpty()) return std::nullopt;
    return local;
}

void SetCommandLine(int argc, char** argv) {
    rawArgs.clear();
    openedFiles.clear();
    atLogin = false;
    if (!argv || argc <= 1) return;
    for (int i = 1; i < argc; ++i) {
        if (!argv[i]) continue;
        std::string arg(argv[i]);
        rawArgs.push_back(arg);
        if (arg == "--at-login") {
            atLogin = true;
            continue;
        }
        if (arg.empty() || arg[0] == '-') continue;
        if (arg.starts_with("file://")) {
            if (auto local = FilePath(arg); local && QFileInfo::exists(*local)) {
                openedFiles.push_back(arg);
            }
            continue;
        }
        QFileInfo info(Wide(arg));
        if (info.exists()) {
            if (auto url = FileUrl(info.absoluteFilePath()); !url.empty()) {
                openedFiles.push_back(std::move(url));
            }
        }
    }
}

static void HandleIncomingPeerMessage(QByteArray const& payload) {
    QList<QByteArray> lines = payload.split('\n');
    std::vector<std::string> urls;
    bool activate = false;
    for (QByteArray const& rawLine : lines) {
        QByteArray line = rawLine.trimmed();
        if (line.isEmpty()) continue;
        if (line.startsWith("OPEN ")) {
            QByteArray url = line.mid(5).trimmed();
            if (!url.isEmpty()) urls.emplace_back(url.constData(), static_cast<size_t>(url.size()));
        } else if (line == "ACTIVATE") {
            activate = true;
        }
    }
    if (!urls.empty()) {
        Post([urls = std::move(urls)] {
            for (auto const& url : urls) openedFiles.push_back(url);
            if (onOpen) onOpen(urls);
        });
    }
    if (activate) {
        Post([] {
            if (onActivate) onActivate();
        });
    }
}

void EnsureSingleInstanceServer() {
    if (claimedServerName.isEmpty() || localServer || !QCoreApplication::instance()) return;
    QLocalServer::removeServer(claimedServerName);
    auto server = std::make_unique<QLocalServer>();
    server->setSocketOptions(QLocalServer::UserAccessOption);
    if (!server->listen(claimedServerName)) {
        Report("single-instance listen failed: " + Utf8(server->errorString()));
        return;
    }
    QLocalServer* rawServer = server.get();
    QObject::connect(rawServer, &QLocalServer::newConnection, rawServer, [rawServer] {
        while (auto* client = rawServer->nextPendingConnection()) {
            auto buffer = std::make_shared<QByteArray>();
            QObject::connect(client, &QLocalSocket::readyRead, client, [client, buffer] {
                buffer->append(client->readAll());
            });
            QObject::connect(client, &QLocalSocket::disconnected, client, [client, buffer] {
                buffer->append(client->readAll());
                HandleIncomingPeerMessage(*buffer);
                client->deleteLater();
            });
        }
    });
    localServer = std::move(server);
}

static std::string LockFilePath(std::string const& sanitizedId) {
    char const* runtimeDir = std::getenv("XDG_RUNTIME_DIR");
    std::string base = (runtimeDir && *runtimeDir) ? std::string(runtimeDir) : std::string("/tmp");
    return base + "/bern-" + sanitizedId + "-" + std::to_string(static_cast<unsigned long>(::getuid())) + ".lock";
}

bool Claim(std::string const& bundleId) {
    if (rawArgs.empty() && QCoreApplication::instance()) {
        QStringList args = QCoreApplication::arguments();
        openedFiles.clear();
        atLogin = false;
        for (qsizetype i = 1; i < args.size(); ++i) {
            QString const& arg = args[i];
            if (arg == QStringLiteral("--at-login")) {
                atLogin = true;
                continue;
            }
            if (arg.isEmpty() || arg.startsWith(u'-')) continue;
            if (arg.startsWith(QStringLiteral("file://"))) {
                std::string u = Utf8(arg);
                if (auto local = FilePath(u); local && QFileInfo::exists(*local)) openedFiles.push_back(std::move(u));
                continue;
            }
            QFileInfo info(arg);
            if (info.exists()) {
                if (auto url = FileUrl(info.absoluteFilePath()); !url.empty()) openedFiles.push_back(std::move(url));
            }
        }
    }

    std::string sanitized = SanitizeSocketId(bundleId);
    QString serverName = Wide("bern." + sanitized + "." + std::to_string(static_cast<unsigned long>(::getuid())));

    auto tryForward = [&]() -> bool {
        QLocalSocket probe;
        probe.connectToServer(serverName, QIODevice::WriteOnly);
        if (!probe.waitForConnected(250)) return false;
        if (!atLogin) {
            QByteArray msg;
            for (auto const& url : openedFiles) {
                msg.append("OPEN ");
                msg.append(url.data(), static_cast<qsizetype>(url.size()));
                msg.append('\n');
            }
            msg.append("ACTIVATE\n");
            probe.write(msg);
            probe.flush();
            probe.waitForBytesWritten(1000);
        }
        probe.disconnectFromServer();
        return true;
    };

    if (tryForward()) return false;

    // Acquire an exclusive advisory lock so two simultaneous launches do not race.
    std::string lockPath = LockFilePath(sanitized);
    int fd = ::open(lockPath.c_str(), O_CREAT | O_RDWR | O_CLOEXEC, 0600);
    if (fd >= 0) {
        if (::flock(fd, LOCK_EX | LOCK_NB) != 0) {
            ::close(fd);
            if (atLogin) return false;
            // The primary instance is still starting up; retry forwarding briefly.
            for (int attempt = 0; attempt < 30; ++attempt) {
                std::this_thread::sleep_for(std::chrono::milliseconds(100));
                if (tryForward()) return false;
            }
            return false;
        }
        if (lockFileFd >= 0) ::close(lockFileFd);
        lockFileFd = fd;
    }

    claimedServerName = serverName;
    if (QCoreApplication::instance()) {
        EnsureSingleInstanceServer();
    }
    return true;
}

Bytes Take(BernBuffer buffer) {
    Bytes bytes;
    if (buffer.ptr && buffer.len) bytes.assign(buffer.ptr, buffer.ptr + buffer.len);
    if (buffer.ptr) bern_buffer_free(buffer);
    return bytes;
}

std::optional<Failure> Status(Bytes const& bytes, Reader& reader) {
    if (bytes.empty()) return Failure{"invalid_reply", "empty reply"};
    if (reader.U8() == 0) return std::nullopt;
    Failure failure;
    failure.code = reader.Text();
    failure.message = reader.Text();
    return failure;
}

static Bytes Copy(uint8_t const* bytes, size_t len) {
    return bytes && len ? Bytes(bytes, bytes + len) : Bytes();
}

static void ReceiveState(Bytes const& bytes) {
    uint64_t traceStart = bern::Trace::Enabled() ? bern::Trace::Now() : 0;
    uint32_t fieldCount = 0;
    try {
        Reader reader(bytes);
        auto next = reader.U64();
        if (next < revision) return;
        revision = next;
        auto count = reader.U32();
        fieldCount = count;
        std::vector<std::pair<uint32_t, Value>> changes;
        for (uint32_t i = 0; i < count; ++i) {
            auto field = reader.U32();
            if (field >= catalog->state.size()) return;
            bool keyed = field < catalog->stateKeyed.size() && catalog->stateKeyed[field];
            changes.emplace_back(
                field,
                Codec::DecodeStateField(catalog->state[field], keyed, engine[field].Peek(), catalog->types, reader)
            );
        }
        Reactive::Batch([&] {
            for (auto& [field, value] : changes) engine[field].Set(std::move(value));
        });
    } catch (...) {
        ReportCurrent("engine state");
    }
    if (onChange) onChange();
    if (traceStart != 0) {
        uint64_t traceEnd = bern::Trace::Now();
        if (traceEnd > traceStart + 500) bern::Trace::UiSpan("ui.receive_state", traceStart, traceEnd, fieldCount);
    }
}

static void ReceiveReply(uint64_t token, Bytes const& bytes) {
    auto found = replies.find(token);
    if (found == replies.end()) return;
    auto reply = std::move(found->second);
    replies.erase(found);
    std::optional<Failure> failure;
    try {
        Reader reader(bytes);
        auto status = reader.U8();
        reader.U64();
        if (status != 0) failure = Failure{reader.Text(), reader.Text()};
    } catch (...) {
        failure = Failure{"invalid_reply", "malformed reply"};
    }
    if (failure && reply.failed) reply.failed(*failure);
    if (reply.done) reply.done(failure);
    if (onChange) onChange();
}

static void OnState(void*, uint8_t const* bytes, size_t len) {
    Post([data = Copy(bytes, len)] { ReceiveState(data); });
}
static void OnReply(void*, uint64_t token, uint8_t const* bytes, size_t len) {
    Post([token, data = Copy(bytes, len)] { ReceiveReply(token, data); });
}
static void OnSessionRequest(void*, uint64_t request, uint8_t const* bytes, size_t len) {
    Post([request, data = Copy(bytes, len)]() mutable {
        if (onSessionRequest) onSessionRequest(request, std::move(data));
    });
}
static void OnMediaRequest(void*, uint8_t const* bytes, size_t len) {
    Post([data = Copy(bytes, len)] { Media::Request(data); });
}
static void OnMediaState(void*, uint8_t const* bytes, size_t len) {
    Post([data = Copy(bytes, len)] { Media::ReceiveState(data); });
}
static void OnQuery(void*, uint64_t subscription, uint8_t const* bytes, size_t len) {
    Post([subscription, data = Copy(bytes, len)] {
        auto found = queries.find(subscription);
        if (found != queries.end()) {
            auto receive = found->second;
            receive(data);
        }
    });
}

// ---------------------------------------------------------------------------
// Platform services (`bern_platform_install_with_reply`)

static std::string EncodeBase64(uint8_t const* bytes, size_t len) {
    QByteArray encoded = QByteArray::fromRawData(reinterpret_cast<char const*>(bytes), static_cast<qsizetype>(len)).toBase64();
    return std::string(encoded.constData(), static_cast<size_t>(encoded.size()));
}

static std::optional<std::vector<uint8_t>> DecodeBase64(std::string_view input) {
    QByteArray raw = QByteArray::fromBase64(QByteArray::fromRawData(input.data(), static_cast<qsizetype>(input.size())));
    if (raw.isEmpty() && !input.empty()) return std::nullopt;
    return std::vector<uint8_t>(reinterpret_cast<uint8_t const*>(raw.constData()),
                                reinterpret_cast<uint8_t const*>(raw.constData()) + raw.size());
}

static void AppendJsonString(std::string& out, std::string_view value) {
    out.push_back('"');
    for (unsigned char c : value) {
        switch (c) {
        case '"': out.append("\\\""); break;
        case '\\': out.append("\\\\"); break;
        case '\b': out.append("\\b"); break;
        case '\f': out.append("\\f"); break;
        case '\n': out.append("\\n"); break;
        case '\r': out.append("\\r"); break;
        case '\t': out.append("\\t"); break;
        default:
            if (c < 0x20) {
                char hex[7];
                std::snprintf(hex, sizeof(hex), "\\u%04x", static_cast<unsigned>(c));
                out.append(hex);
            } else {
                out.push_back(static_cast<char>(c));
            }
            break;
        }
    }
    out.push_back('"');
}

static std::atomic<bool> clipboardHasImage{false};
static std::atomic<bool> clipboardCacheInstalled{false};
static std::mutex clipboardImageMutex;
static std::shared_ptr<std::string const> clipboardImageBase64;

static bool ClipboardMimeHasImage(QMimeData const* mime) {
    return mime
        && (mime->hasImage()
            || mime->hasFormat(QStringLiteral("image/png"))
            || mime->hasFormat(QStringLiteral("image/jpeg"))
            || mime->hasFormat(QStringLiteral("image/webp"))
            || mime->hasFormat(QStringLiteral("image/bmp")));
}

static void RefreshClipboardImagePresence() {
    auto* clipboard = QGuiApplication::clipboard();
    if (!clipboard) return;
    QMimeData const* mime = clipboard->mimeData();
    bool has = ClipboardMimeHasImage(mime);
    std::shared_ptr<std::string const> encoded;
    if (has && mime) {
        QByteArray pngBytes;
        if (mime->hasFormat(QStringLiteral("image/png"))) {
            pngBytes = mime->data(QStringLiteral("image/png"));
        }
        if (pngBytes.isEmpty()) {
            QImage image = clipboard->image();
            if (!image.isNull()) {
                QBuffer buffer(&pngBytes);
                buffer.open(QIODevice::WriteOnly);
                image.save(&buffer, "PNG");
            }
        }
        if (!pngBytes.isEmpty()
            && static_cast<size_t>(pngBytes.size()) <= 64u * 1024u * 1024u) {
            encoded = std::make_shared<std::string>(EncodeBase64(
                reinterpret_cast<uint8_t const*>(pngBytes.constData()),
                static_cast<size_t>(pngBytes.size())));
        }
    }
    std::lock_guard guard(clipboardImageMutex);
    clipboardImageBase64 = std::move(encoded);
    clipboardHasImage.store(has, std::memory_order_release);
}

/// Keep clipboard image presence cached on the UI thread so engine threads can
/// poll it without a synchronous UI-thread round trip (and the lock-order
/// deadlock that can cause when the UI thread is inside an engine callback).
static void EnsureClipboardImageCache() {
    if (clipboardCacheInstalled.load(std::memory_order_acquire)) return;
    auto* app = QCoreApplication::instance();
    if (!app || QThread::currentThread() != app->thread()) return;
    auto* clipboard = QGuiApplication::clipboard();
    if (!clipboard) return;
    clipboardCacheInstalled.store(true, std::memory_order_release);
    QObject::connect(clipboard, &QClipboard::dataChanged, clipboard, [] {
        RefreshClipboardImagePresence();
    });
    RefreshClipboardImagePresence();
}

template <class Fn>
static auto RunOnUiThreadSync(Fn&& fn) -> std::invoke_result_t<Fn> {
    using Result = std::invoke_result_t<Fn>;
    auto* app = QCoreApplication::instance();
    if (!app || QThread::currentThread() == app->thread()) {
        return fn();
    }
    struct Sync {
        std::mutex mutex;
        std::condition_variable cv;
        bool done = false;
        std::optional<Result> value;
    };
    auto sync = std::make_shared<Sync>();
    Post([sync, fn = std::forward<Fn>(fn)]() mutable {
        Result res = fn();
        {
            std::lock_guard guard(sync->mutex);
            sync->value = std::move(res);
            sync->done = true;
        }
        sync->cv.notify_one();
    });
    std::unique_lock guard(sync->mutex);
    sync->cv.wait_for(guard, std::chrono::seconds(5), [&] { return sync->done; });
    if (sync->value) return std::move(*sync->value);
    return Result{};
}

struct RegisteredCustomFont {
    QString pathKey;
    int fontId = -1;
    QStringList families;
};

static std::mutex customFontLock;
static std::vector<RegisteredCustomFont> registeredCustomFonts;
static std::unordered_map<std::string, QString> customFontSources;

static void RebuildCustomFontSourcesLocked() {
    customFontSources.clear();
    for (auto const& entry : registeredCustomFonts) {
        for (QString const& fam : entry.families) {
            QString trimmed = fam.trimmed();
            if (!trimmed.isEmpty()) {
                customFontSources[Utf8(trimmed.toLower())] = trimmed;
            }
        }
    }
}

static QString NormalizeFontPath(QString const& raw) {
    QString trimmed = raw.trimmed();
    if (trimmed.isEmpty()) return {};
    QFileInfo info(trimmed);
    QString canonical = info.canonicalFilePath();
    return canonical.isEmpty() ? info.absoluteFilePath() : canonical;
}

QString ResolveFontSource(QString const& name) {
    QString trimmed = name.trimmed();
    if (trimmed.isEmpty()) return {};
    std::string key = Utf8(trimmed.toLower());
    std::lock_guard guard(customFontLock);
    if (auto it = customFontSources.find(key); it != customFontSources.end()) {
        return it->second;
    }
    return trimmed;
}

static std::optional<std::string> EnumerateSystemFontsJson() {
    return RunOnUiThreadSync([]() -> std::optional<std::string> {
        QStringList families = QFontDatabase::families();
        std::string json = "[";
        bool first = true;
        for (QString const& family : families) {
            if (family.isEmpty()) continue;
            if (!first) json.push_back(',');
            first = false;
            json.append("{\"family\":");
            AppendJsonString(json, Utf8(family));
            json.append(",\"path\":null}");
        }
        json.push_back(']');
        return json;
    });
}

static std::optional<std::string> RegisterFontFileJson(QString const& rawPath) {
    QString path = NormalizeFontPath(rawPath);
    if (path.isEmpty() || !QFileInfo(path).isFile()) return std::nullopt;
    return RunOnUiThreadSync([path]() -> std::optional<std::string> {
        int id = QFontDatabase::addApplicationFont(path);
        if (id < 0) return std::nullopt;
        QStringList families = QFontDatabase::applicationFontFamilies(id);
        if (families.isEmpty()) {
            QFontDatabase::removeApplicationFont(id);
            return std::nullopt;
        }
        {
            std::lock_guard guard(customFontLock);
            for (auto it = registeredCustomFonts.begin(); it != registeredCustomFonts.end();) {
                if (it->pathKey == path) {
                    if (it->fontId >= 0) QFontDatabase::removeApplicationFont(it->fontId);
                    it = registeredCustomFonts.erase(it);
                } else {
                    ++it;
                }
            }
            registeredCustomFonts.push_back(RegisteredCustomFont{path, id, families});
            RebuildCustomFontSourcesLocked();
        }
        std::string json = "[";
        for (qsizetype i = 0; i < families.size(); ++i) {
            if (i > 0) json.push_back(',');
            AppendJsonString(json, Utf8(families[i]));
        }
        json.push_back(']');
        return json;
    });
}

static bool UnregisterFontFile(QString const& rawPath) {
    QString path = NormalizeFontPath(rawPath);
    if (path.isEmpty()) return false;
    return RunOnUiThreadSync([path]() -> bool {
        std::lock_guard guard(customFontLock);
        for (auto it = registeredCustomFonts.begin(); it != registeredCustomFonts.end();) {
            if (it->pathKey == path) {
                if (it->fontId >= 0) QFontDatabase::removeApplicationFont(it->fontId);
                it = registeredCustomFonts.erase(it);
            } else {
                ++it;
            }
        }
        RebuildCustomFontSourcesLocked();
        return true;
    });
}

static bool IsLoopbackHttpUrl(std::string_view url) {
    for (char c : url) {
        unsigned char uc = static_cast<unsigned char>(c);
        if (uc <= 0x20 || uc == 0x7f || c == '\\') return false;
    }
    if (!url.starts_with("http://")) return false;
    auto rest = url.substr(7);
    auto end = rest.find_first_of("/?#");
    auto authority = (end == std::string_view::npos) ? rest : rest.substr(0, end);
    if (authority.empty() || authority.find('@') != std::string_view::npos) return false;
    std::string_view host;
    std::string_view port;
    if (authority.starts_with("[::1]")) {
        host = authority.substr(0, 5);
        port = authority.substr(5);
    } else {
        auto colon = authority.find(':');
        if (colon == std::string_view::npos) {
            host = authority;
        } else {
            host = authority.substr(0, colon);
            port = authority.substr(colon);
        }
    }
    auto isLocalhost = [](std::string_view h) {
        if (h.size() != 9) return false;
        constexpr std::string_view target = "localhost";
        for (size_t i = 0; i < 9; ++i) {
            unsigned char c = static_cast<unsigned char>(h[i]);
            if (c >= 'A' && c <= 'Z') c = static_cast<unsigned char>(c - 'A' + 'a');
            if (c != static_cast<unsigned char>(target[i])) return false;
        }
        return true;
    };
    if (host != "127.0.0.1" && host != "[::1]" && !isLocalhost(host)) return false;
    if (port.empty()) return true;
    if (port.size() < 2 || port[0] != ':') return false;
    uint32_t value = 0;
    for (size_t i = 1; i < port.size(); ++i) {
        unsigned char c = static_cast<unsigned char>(port[i]);
        if (c < '0' || c > '9') return false;
        value = value * 10 + (c - '0');
        if (value > 65535) return false;
    }
    return value >= 1;
}

static void RevealPathOnDesktop(QString const& path) {
    QFileInfo info(path);
    QString fileUrl = QUrl::fromLocalFile(info.absoluteFilePath()).toString(QUrl::FullyEncoded);
#ifdef QT_DBUS_LIB
    QDBusInterface fm(
        QStringLiteral("org.freedesktop.FileManager1"),
        QStringLiteral("/org/freedesktop/FileManager1"),
        QStringLiteral("org.freedesktop.FileManager1"),
        QDBusConnection::sessionBus());
    if (fm.isValid()) {
        QDBusReply<void> reply = fm.call(QStringLiteral("ShowItems"), QStringList{fileUrl}, QString());
        if (reply.isValid()) return;
    }
#endif
    // Fallback via gdbus to org.freedesktop.FileManager1, then parent directory.
    QString arg = QStringLiteral("['") + fileUrl + QStringLiteral("']");
    if (QProcess::startDetached(
            QStringLiteral("gdbus"),
            QStringList{
                QStringLiteral("call"),
                QStringLiteral("--session"),
                QStringLiteral("--dest"), QStringLiteral("org.freedesktop.FileManager1"),
                QStringLiteral("--object-path"), QStringLiteral("/org/freedesktop/FileManager1"),
                QStringLiteral("--method"), QStringLiteral("org.freedesktop.FileManager1.ShowItems"),
                arg,
                QStringLiteral(""),
            })) {
        return;
    }
    QString dirPath = info.isDir() ? info.absoluteFilePath() : info.absolutePath();
    QDesktopServices::openUrl(QUrl::fromLocalFile(dirPath));
}

static int32_t OnPlatformRequest(
    void*, uint8_t const* operation, size_t operationLen,
    uint8_t const* first, size_t firstLen, uint8_t const*, size_t,
    void* replyCtx, BernPlatformReply reply
) {
    auto writeReply = [&](std::string_view value) {
        if (reply && !value.empty()) {
            reply(replyCtx, reinterpret_cast<uint8_t const*>(value.data()), value.size());
        }
    };
    std::string_view name(reinterpret_cast<char const*>(operation), operationLen);

    if (name == "can_open_https" || name == "open_https") {
        std::string text(reinterpret_cast<char const*>(first), firstLen);
        if (!text.starts_with("https://") || text.find('\0') != std::string::npos) return 1;
        if (name == "can_open_https") return 0;
        Post([url = Wide(text)] { QDesktopServices::openUrl(QUrl(url)); });
        return 0;
    }
    if (name == "can_open_local_http" || name == "open_local_http") {
        std::string text(reinterpret_cast<char const*>(first), firstLen);
        if (!IsLoopbackHttpUrl(text)) return 1;
        if (name == "can_open_local_http") return 0;
        Post([url = Wide(text)] { QDesktopServices::openUrl(QUrl(url)); });
        return 0;
    }
    if (name == "make_default_opener") {
        Post([] {
            QByteArray desktop = qgetenv("XDG_CURRENT_DESKTOP").toUpper();
            if (desktop.contains("KDE")) {
                QProcess::startDetached(QStringLiteral("systemsettings"), QStringList{QStringLiteral("kcm_componentchooser")});
            }
        });
        return 0;
    }
    if (name == "open_path") {
        QString path = Wide(std::string_view(reinterpret_cast<char const*>(first), firstLen));
        if (path.isEmpty() || !QFileInfo::exists(path)) return 3;
        Post([path = std::move(path)] { QDesktopServices::openUrl(QUrl::fromLocalFile(path)); });
        return 0;
    }
    if (name == "reveal_path") {
        QString path = Wide(std::string_view(reinterpret_cast<char const*>(first), firstLen));
        if (path.isEmpty() || !QFileInfo::exists(path)) return 3;
        Post([path = std::move(path)] { RevealPathOnDesktop(path); });
        return 0;
    }
    if (name == "system_fonts") {
        auto json = EnumerateSystemFontsJson();
        if (!json) return 3;
        writeReply(*json);
        return 0;
    }
    if (name == "register_font") {
        QString path = Wide(std::string_view(reinterpret_cast<char const*>(first), firstLen));
        auto json = RegisterFontFileJson(path);
        if (!json) return 3;
        writeReply(*json);
        return 0;
    }
    if (name == "unregister_font") {
        QString path = Wide(std::string_view(reinterpret_cast<char const*>(first), firstLen));
        if (!UnregisterFontFile(path)) return 3;
        return 0;
    }
    if (name == "copy_image") {
        auto decoded = DecodeBase64(std::string_view(reinterpret_cast<char const*>(first), firstLen));
        if (!decoded || decoded->empty()) return 3;
        if (!QCoreApplication::instance()) return 3;
        std::vector<uint8_t> bytes = std::move(*decoded);
        std::shared_ptr<std::string const> cached;
        if (bytes.size() <= 64u * 1024u * 1024u) {
            cached = std::make_shared<std::string>(
                reinterpret_cast<char const*>(first),
                static_cast<size_t>(firstLen));
        }
        {
            std::lock_guard guard(clipboardImageMutex);
            clipboardImageBase64 = cached;
            clipboardHasImage.store(true, std::memory_order_release);
        }
        // Publish to the Qt clipboard on the UI thread without blocking the
        // caller. The cache above already serves immediate reads.
        Post([bytes = std::move(bytes)] {
            if (auto* clipboard = QGuiApplication::clipboard()) {
                QByteArray raw(reinterpret_cast<char const*>(bytes.data()), static_cast<qsizetype>(bytes.size()));
                QImage image;
                image.loadFromData(raw, "PNG");
                auto* mime = new QMimeData();
                mime->setData(QStringLiteral("image/png"), raw);
                if (!image.isNull()) mime->setImageData(image);
                clipboard->setMimeData(mime);
            }
        });
        return 0;
    }
    if (name == "has_clipboard_image") {
        EnsureClipboardImageCache();
        bool has = clipboardCacheInstalled.load(std::memory_order_acquire)
            ? clipboardHasImage.load(std::memory_order_acquire)
            : RunOnUiThreadSync([]() -> bool {
                EnsureClipboardImageCache();
                return clipboardHasImage.load(std::memory_order_acquire);
            });
        writeReply(has ? "1" : "0");
        return 0;
    }
    if (name == "read_clipboard_image") {
        EnsureClipboardImageCache();
        if (!clipboardCacheInstalled.load(std::memory_order_acquire)) {
            RunOnUiThreadSync([] {
                EnsureClipboardImageCache();
                return 0;
            });
        }
        std::shared_ptr<std::string const> cached;
        {
            std::lock_guard guard(clipboardImageMutex);
            cached = clipboardImageBase64;
        }
        if (cached && !cached->empty()) {
            writeReply(std::string_view(cached->data(), cached->size()));
        }
        return 0;
    }
    if (name == "copy_text") {
        {
            std::lock_guard guard(clipboardImageMutex);
            clipboardImageBase64.reset();
            clipboardHasImage.store(false, std::memory_order_release);
        }
        Post([text = Wide(std::string_view(reinterpret_cast<char const*>(first), firstLen))] {
            if (auto* clipboard = QGuiApplication::clipboard()) {
                clipboard->setText(text);
            }
        });
        return 0;
    }
    return 1;
}

bool Serves(std::string const& url) {
    return bern_files_served(reinterpret_cast<uint8_t const*>(url.data()), url.size()) != 0;
}

std::vector<uint8_t> ServedBytes(std::string const& url) {
    auto bytes = Take(bern_files_read(reinterpret_cast<uint8_t const*>(url.data()), url.size()));
    return {bytes.begin(), bytes.end()};
}

std::optional<std::string> Start(Catalog const& app, std::string const& resources) {
    EnsureSingleInstanceServer();
    catalog = &app;
    engine.clear();
    for (size_t i = 0; i < app.state.size(); ++i) engine.emplace_back(Value::Unit());
    BernCallbacks callbacks{nullptr, OnState, OnReply, OnSessionRequest, OnMediaRequest, OnMediaState, OnQuery};
    EnsureClipboardImageCache();
    bern_platform_install_with_reply(nullptr, OnPlatformRequest);
    BernBuffer error{};
    auto app_handle = bern_app_start(
        app.fingerprint,
        reinterpret_cast<uint8_t const*>(resources.data()),
        resources.size(),
        callbacks,
        &error);
    if (!app_handle) {
        auto bytes = Take(error);
        return std::string(bytes.begin(), bytes.end());
    }
    handle = app_handle;
    auto id = Take(bern_app_engine_id(handle));
    engineId.assign(id.begin(), id.end());
    ReceiveState(Take(bern_app_snapshot(handle)));
    DrainPending();
    return std::nullopt;
}

void Stop() {
    auto app = handle;
    handle = nullptr;
    if (app) bern_app_stop(app);
    if (localServer) {
        localServer->close();
        localServer.reset();
    }
    if (lockFileFd >= 0) {
        ::close(lockFileFd);
        lockFileFd = -1;
    }
}

Value const& EngineValue(int field) {
    static Value const unit;
    if (field < 0 || field >= static_cast<int>(engine.size())) return unit;
    return engine[static_cast<size_t>(field)].Get();
}

uint64_t Token(Done done, std::function<void(Failure const&)> failed) {
    auto token = nextToken++;
    replies[token] = Reply{std::move(done), std::move(failed)};
    return token;
}

void Dispatch(int command, Values const& args, Done done, std::function<void(Failure const&)> failed) {
    if (!handle || !catalog || command < 0 || command >= static_cast<int>(catalog->commands.size())) return;
    auto const& spec = catalog->commands[static_cast<size_t>(command)];
    Writer writer;
    for (size_t i = 0; i < args.size() && i < spec.params.size(); ++i)
        Codec::Encode(args[i], spec.params[i], catalog->types, writer);
    auto token = Token(std::move(done), std::move(failed));
    bern_app_dispatch(handle, static_cast<uint32_t>(command), writer.bytes.data(), writer.bytes.size(), token);
}

}  // namespace Host

// ---------------------------------------------------------------------------
// Media

std::string PlayerState::Describe() const {
    static char const* const names[] = {
        "Idle", "Loading", "Ready", "Playing", "Paused", "Buffering", "Ended", "Failed", "Unavailable"
    };
    std::string name = phase < 9 ? names[phase] : "Unavailable";
    return name + " " + Media::Time(positionMs) + " / " + (durationMs ? Media::Time(*durationMs) : std::string("--:--"));
}

namespace Media {

struct Screen {
    uint64_t token = 0;
    std::function<void(Frames const&)> changed;
    uint32_t width = 0, height = 0;
};

static std::unordered_map<std::string, std::vector<Screen>> screens;
static std::unordered_map<uint64_t, std::string> screenPlayers;
static uint64_t nextScreen = 1;

struct Stream : std::enable_shared_from_this<Stream> {
    std::string id;
    uint64_t version = 0;
    bool loaded = false, started = false, released = false;
    double volume = 1.0;
    bool muted = false;
    std::optional<std::string> error;
    std::chrono::steady_clock::time_point lastReport{};
    int64_t lastPositionMs = 0;
    Frames currentFrames;

#ifdef BERN_WITH_MULTIMEDIA
    std::unique_ptr<QMediaPlayer> player;
    std::unique_ptr<QAudioOutput> audioOutput;
    std::unique_ptr<QVideoSink> videoSink;
#endif

    explicit Stream(std::string name) : id(std::move(name)) {}

    ~Stream() { Stop(); }

    void Announce() {
        auto found = screens.find(id);
        if (found == screens.end()) return;
        auto list = found->second;
        for (auto const& screen : list) {
            if (screen.changed) screen.changed(currentFrames);
        }
    }

    void Stop() {
        currentFrames = Frames{};
        Announce();
#ifdef BERN_WITH_MULTIMEDIA
        if (player) {
            player->stop();
            player->setVideoSink(nullptr);
            player->setAudioOutput(nullptr);
            player.reset();
        }
        videoSink.reset();
        audioOutput.reset();
#endif
    }

    uint32_t CurrentPhase() const {
        if (!loaded) return Phase::Idle;
        if (error) return Phase::Failed;
#ifdef BERN_WITH_MULTIMEDIA
        if (!player) return Phase::Loading;
        auto status = player->mediaStatus();
        if (status == QMediaPlayer::InvalidMedia) return Phase::Failed;
        if (status == QMediaPlayer::LoadingMedia) return started ? Phase::Buffering : Phase::Loading;
        if (status == QMediaPlayer::StalledMedia || status == QMediaPlayer::BufferingMedia) return Phase::Buffering;
        if (status == QMediaPlayer::EndOfMedia) return Phase::Ended;
        auto state = player->playbackState();
        if (state == QMediaPlayer::PlayingState) return Phase::Playing;
        if (state == QMediaPlayer::PausedState) return Phase::Paused;
        return started ? Phase::Paused : Phase::Ready;
#else
        return Phase::Unavailable;
#endif
    }

    void Report() {
        if (!Host::handle || released) return;
        lastReport = std::chrono::steady_clock::now();
        int64_t positionMs = 0;
        int64_t durationMs = 0;
        bool knownDuration = false;
        bool seekable = false;
#ifdef BERN_WITH_MULTIMEDIA
        if (player) {
            positionMs = std::max<int64_t>(0, player->position());
            durationMs = player->duration();
            knownDuration = durationMs > 0;
            seekable = knownDuration && player->isSeekable();
        }
#endif
        lastPositionMs = positionMs;
        uint32_t phase = CurrentPhase();
        Writer w;
        w.Text(id);
        w.U64(version);
        w.U32(phase);
        w.I64(positionMs);
        if (knownDuration) {
            w.U8(1);
            w.I64(durationMs);
        } else {
            w.U8(0);
        }
        w.U8(seekable ? 1 : 0);
        w.F64(std::round(volume * 1000.0) / 1000.0);
        w.U8(muted ? 1 : 0);
        if (phase == Phase::Failed && error) {
            w.U8(1);
            w.Text(*error);
        } else {
            w.U8(0);
        }
        bern_media_event(Host::handle, w.bytes.data(), w.bytes.size());
    }

    void Load(std::string const& url, uint64_t next) {
        version = next;
        started = false;
        error.reset();
        loaded = true;
        Stop();
#ifdef BERN_WITH_MULTIMEDIA
        player = std::make_unique<QMediaPlayer>();
        audioOutput = std::make_unique<QAudioOutput>();
        videoSink = std::make_unique<QVideoSink>();
        audioOutput->setVolume(static_cast<float>(std::clamp(volume, 0.0, 1.0)));
        audioOutput->setMuted(muted);
        player->setAudioOutput(audioOutput.get());
        player->setVideoSink(videoSink.get());

        std::weak_ptr<Stream> weak = shared_from_this();
        QObject::connect(player.get(), &QMediaPlayer::mediaStatusChanged, player.get(), [weak](QMediaPlayer::MediaStatus) {
            if (auto self = weak.lock(); self && !self->released) self->Report();
        });
        QObject::connect(player.get(), &QMediaPlayer::playbackStateChanged, player.get(), [weak](QMediaPlayer::PlaybackState) {
            if (auto self = weak.lock(); self && !self->released) self->Report();
        });
        QObject::connect(player.get(), &QMediaPlayer::durationChanged, player.get(), [weak](qint64) {
            if (auto self = weak.lock(); self && !self->released) self->Report();
        });
        QObject::connect(player.get(), &QMediaPlayer::seekableChanged, player.get(), [weak](bool) {
            if (auto self = weak.lock(); self && !self->released) self->Report();
        });
        QObject::connect(player.get(), &QMediaPlayer::positionChanged, player.get(), [weak](qint64 pos) {
            auto self = weak.lock();
            if (!self || self->released) return;
            auto now = std::chrono::steady_clock::now();
            if (std::abs(pos - self->lastPositionMs) > 750 || now - self->lastReport >= std::chrono::milliseconds(500)) {
                self->Report();
            }
        });
        QObject::connect(player.get(), &QMediaPlayer::errorOccurred, player.get(), [weak](QMediaPlayer::Error, QString const& msg) {
            if (auto self = weak.lock(); self && !self->released) {
                self->error = msg.isEmpty() ? std::string("The media could not be played") : Utf8(msg);
                self->Report();
            }
        });
        QObject::connect(videoSink.get(), &QVideoSink::videoFrameChanged, videoSink.get(), [weak](QVideoFrame const& frame) {
            auto self = weak.lock();
            if (!self || self->released || !frame.isValid()) return;
            QImage image = frame.toImage();
            if (image.isNull()) return;
            self->currentFrames.frame = std::move(image);
            self->currentFrames.width = static_cast<uint32_t>(self->currentFrames.frame.width());
            self->currentFrames.height = static_cast<uint32_t>(self->currentFrames.frame.height());
            ++self->currentFrames.serial;
            self->Announce();
        });

        QUrl sourceUrl;
        if (auto local = Host::FilePath(url)) {
            sourceUrl = QUrl::fromLocalFile(*local);
        } else {
            sourceUrl = QUrl(Wide(url));
        }
        player->setSource(sourceUrl);
#else
        (void)url;
        error = "Qt Multimedia is not enabled in this build";
#endif
        Report();
    }

    void Unload(uint64_t next) {
        version = next;
        started = loaded = false;
        error.reset();
        Stop();
        Report();
    }

    void Play() {
        started = true;
#ifdef BERN_WITH_MULTIMEDIA
        if (player) {
            if (player->mediaStatus() == QMediaPlayer::EndOfMedia) player->setPosition(0);
            player->play();
        }
#endif
        Report();
    }

    void Pause() {
#ifdef BERN_WITH_MULTIMEDIA
        if (player) player->pause();
#endif
        Report();
    }

    void SetVolume(double next) {
        volume = next;
#ifdef BERN_WITH_MULTIMEDIA
        if (audioOutput) audioOutput->setVolume(static_cast<float>(std::clamp(next, 0.0, 1.0)));
#endif
        Report();
    }

    void SetMuted(bool next) {
        muted = next;
#ifdef BERN_WITH_MULTIMEDIA
        if (audioOutput) audioOutput->setMuted(next);
#endif
        Report();
    }

    void Seek(int64_t positionMs, std::function<void()> done) {
#ifdef BERN_WITH_MULTIMEDIA
        if (player) {
            player->setPosition(std::max<int64_t>(0, positionMs));
            Report();
        }
#else
        (void)positionMs;
#endif
        if (done) done();
    }

    void Release() {
        if (released) return;
        released = true;
        Stop();
    }
};

static std::unordered_map<std::string, std::shared_ptr<Stream>> streams;
static Cell<std::shared_ptr<std::map<std::string, PlayerState> const>> players{
    std::make_shared<std::map<std::string, PlayerState> const>()
};
static uint64_t revision = 0;
static uint64_t views = 0;

static std::shared_ptr<Stream> StreamOf(std::string const& id) {
    auto& slot = streams[id];
    if (!slot) slot = std::make_shared<Stream>(id);
    return slot;
}

uint64_t Show(std::string const& player, std::function<void(Frames const&)> changed) {
    auto token = nextScreen++;
    screenPlayers[token] = player;
    screens[player].push_back(Screen{token, std::move(changed), 0, 0});
    StreamOf(player)->Announce();
    return token;
}

void Hide(uint64_t screen) {
    auto found = screenPlayers.find(screen);
    if (found == screenPlayers.end()) return;
    auto player = found->second;
    screenPlayers.erase(found);
    auto& list = screens[player];
    std::erase_if(list, [screen](Screen const& s) { return s.token == screen; });
    if (list.empty()) screens.erase(player);
}

void Resize(uint64_t screen, uint32_t width, uint32_t height) {
    auto found = screenPlayers.find(screen);
    if (found == screenPlayers.end()) return;
    if (auto list = screens.find(found->second); list != screens.end()) {
        for (auto& s : list->second) {
            if (s.token == screen) {
                s.width = width;
                s.height = height;
            }
        }
    }
}

std::string Time(int64_t milliseconds) {
    auto seconds = std::max<int64_t>(0, milliseconds) / 1000;
    char text[32];
    if (seconds >= 3600)
        std::snprintf(text, sizeof text, "%lld:%02lld:%02lld",
            static_cast<long long>(seconds / 3600),
            static_cast<long long>(seconds % 3600 / 60),
            static_cast<long long>(seconds % 60));
    else
        std::snprintf(text, sizeof text, "%lld:%02lld",
            static_cast<long long>(seconds / 60),
            static_cast<long long>(seconds % 60));
    return text;
}

static Bytes Call(BernBuffer (*function)(BernApp*, uint8_t const*, size_t), Bytes const& bytes) {
    return Host::Take(function(Host::handle, bytes.data(), bytes.size()));
}

static std::optional<Failure> StatusOf(Bytes const& reply) {
    Reader reader(reply);
    return Host::Status(reply, reader);
}

static bool kernel = false;
static uint32_t kernelSurfaceKind = 2;

/// `SurfaceKind::FrameSink` = 2, `SurfaceKind::NativeWindow` = 3 in `bern-media`.
constexpr uint32_t kFrameSink = 2;
constexpr uint32_t kNativeWindow = 3;

bool Kernel() { return kernel; }
uint32_t KernelSurfaceKind() { return kernelSurfaceKind; }

namespace Clock {

static std::mutex lock;
static std::condition_variable wake;
static std::vector<std::string> surfaces;
static BernApp* app = nullptr;
static std::thread thread;
static bool stopping = false;
static std::atomic<double> refreshPeriod{1.0 / 60.0};

static double NowSeconds() {
    auto now = std::chrono::steady_clock::now().time_since_epoch();
    return std::chrono::duration<double>(now).count();
}

static void RefreshDisplayRate() {
    double hz = 60.0;
    if (auto* screen = QGuiApplication::primaryScreen()) {
        double r = screen->refreshRate();
        if (std::isfinite(r) && r >= 24.0 && r <= 480.0) hz = r;
    }
    refreshPeriod.store(1.0 / hz, std::memory_order_relaxed);
}

static void Run() {
    auto nextTick = std::chrono::steady_clock::now();
    for (;;) {
        {
            std::unique_lock guard(lock);
            wake.wait(guard, [] { return stopping || !surfaces.empty(); });
            if (stopping) return;
        }
        double period = refreshPeriod.load(std::memory_order_relaxed);
        auto step = std::chrono::duration_cast<std::chrono::steady_clock::duration>(std::chrono::duration<double>(period));
        auto nowPoint = std::chrono::steady_clock::now();
        if (nextTick < nowPoint) nextTick = nowPoint + step;
        else nextTick += step;
        std::this_thread::sleep_until(nextTick);

        double now = NowSeconds();
        std::lock_guard guard(lock);
        if (stopping || !app) continue;
        for (auto const& token : surfaces) {
            bern_media_surface_frame(app, reinterpret_cast<uint8_t const*>(token.data()), token.size(), now, now + period);
        }
    }
}

static void Start(std::string const& token) {
    RefreshDisplayRate();
    std::lock_guard guard(lock);
    if (stopping) return;
    app = Host::handle;
    surfaces.push_back(token);
    if (!thread.joinable()) thread = std::thread(Run);
    wake.notify_all();
}

static void Stop(std::string const& token) {
    std::lock_guard guard(lock);
    std::erase(surfaces, token);
}

void StopAll() {
    {
        std::lock_guard guard(lock);
        stopping = true;
        surfaces.clear();
        app = nullptr;
    }
    wake.notify_all();
    if (thread.joinable()) thread.join();
    {
        std::lock_guard guard(lock);
        stopping = false;
    }
}

}  // namespace Clock

void AttachExecutor() {
    Writer offer;
    offer.U32(2);
    offer.U32(kFrameSink);
    offer.U32(kNativeWindow);
    auto answer = Call(bern_media_kernel_attach, offer.bytes);
    try {
        Reader reader(answer);
        if (reader.U8() == 1) {
            uint32_t chosen = reader.U32();
            if (chosen == kFrameSink || chosen == kNativeWindow) {
                kernel = true;
                kernelSurfaceKind = chosen;
                ReceiveState(Host::Take(bern_media_snapshot(Host::handle)));
                return;
            }
        }
    } catch (DecodeError const&) {
    }
    Writer w;
    w.Text("qt-multimedia");
    w.Text("6");
    w.U8(1);  // keeps playing without a view
    w.U8(1);  // broadcasts decoded frames to all views
    if (auto failure = StatusOf(Call(bern_media_executor_attached, w.bytes)))
        Report("media executor: " + failure->message);
    ReceiveState(Host::Take(bern_media_snapshot(Host::handle)));
}

void DetachExecutor() {
    if (kernel) {
        Clock::StopAll();
        kernel = false;
        return;
    }
    if (Host::handle) bern_media_executor_detached(Host::handle);
    for (auto& [id, stream] : streams) stream->Release();
    streams.clear();
}

static std::optional<std::pair<std::string, PlayerState>> FromValue(Value const& value) {
    if (value.kind != Value::Kind::Record) return std::nullopt;
    auto const& fields = value.Items();
    auto field = [&](size_t index) -> Value const& {
        static Value const unit;
        return index < fields.size() ? fields[index] : unit;
    };
    PlayerState state;
    if (auto source = R::Some(field(3)); source && source->kind == Value::Kind::Record && !source->Items().empty())
        state.source = source->Items()[0].Str();
    state.phase = field(5).kind == Value::Kind::Enum ? field(5).variant : Phase::Unavailable;
    state.positionMs = field(6).i;
    if (auto duration = R::Some(field(7)); duration && duration->kind == Value::Kind::Int) state.durationMs = duration->i;
    state.seekable = R::Truthy(field(8));
    state.volume = (field(9).kind == Value::Kind::Float || field(9).kind == Value::Kind::Int) ? R::AsDouble(field(9)) : 1.0;
    state.muted = R::Truthy(field(10));
    if (auto error = R::Some(field(11)); error && error->kind == Value::Kind::Text) state.error = error->Str();
    return std::make_pair(field(0).Str(), state);
}

void ReceiveState(Bytes const& bytes) {
    try {
        Reader reader(bytes);
        auto next = reader.U64();
        auto count = reader.U32();
        if (next < revision) return;
        revision = next;
        auto states = std::make_shared<std::map<std::string, PlayerState>>();
        auto type = BType::Record("MediaPlayer");
        for (uint32_t i = 0; i < count; ++i)
            if (auto entry = FromValue(Codec::Decode(type, Host::catalog->types, reader)))
                (*states)[entry->first] = entry->second;
        players.Set(states);
    } catch (...) {
        ReportCurrent("media state");
    }
    if (Host::onChange) Host::onChange();
}

static void Complete(uint64_t request, std::optional<Failure> const& failure) {
    Writer w;
    w.U64(request);
    if (!failure) {
        w.U8(0);
    } else {
        w.U8(1);
        w.Text(failure->code);
        w.Text(failure->message);
    }
    if (Host::handle) bern_media_complete(Host::handle, w.bytes.data(), w.bytes.size());
}

void Request(Bytes const& bytes) {
    uint64_t request = 0, sourceVersion = 0;
    uint32_t op = 0;
    std::string player;
    Reader reader(bytes);
    try {
        request = reader.U64();
        player = reader.Text();
        sourceVersion = reader.U64();
        op = reader.U32();
        switch (op) {
        case 0:
            StreamOf(player)->Load(reader.Text(), sourceVersion);
            Complete(request, std::nullopt);
            return;
        case 1:
            StreamOf(player)->Unload(sourceVersion);
            Complete(request, std::nullopt);
            return;
        case 7:
            if (auto found = streams.find(player); found != streams.end()) {
                found->second->Release();
                streams.erase(found);
            }
            Complete(request, std::nullopt);
            return;
        }
        auto stream = StreamOf(player);
        if (stream->version != sourceVersion) {
            Complete(request, Failure{"stale_source", "a newer source is loaded"});
            return;
        }
        switch (op) {
        case 2: stream->Play(); Complete(request, std::nullopt); break;
        case 3: stream->Pause(); Complete(request, std::nullopt); break;
        case 4: stream->Seek(reader.I64(), [request] { Complete(request, std::nullopt); }); break;
        case 5: stream->SetVolume(std::clamp(reader.F64(), 0.0, 1.0)); Complete(request, std::nullopt); break;
        case 6: stream->SetMuted(reader.U8() != 0); Complete(request, std::nullopt); break;
        default: Complete(request, Failure{"unknown_command", "unknown media operation"}); break;
        }
    } catch (DecodeError const&) {
        return;
    } catch (...) {
        ReportCurrent("media request");
        Complete(request, Failure{"media_failed", "the media backend failed"});
    }
}

static std::vector<BType> const& Parameters(MediaOp op) {
    static std::vector<std::vector<BType>> const table = {
        {},
        {BType::Text()},
        {BType::Text(), BType::Record("MediaSource")},
        {BType::Text()},
        {BType::Text()},
        {BType::Text(), BType::Int()},
        {BType::Text(), BType::Float()},
        {BType::Text(), BType::Bool()},
    };
    return table[static_cast<size_t>(op)];
}

void Send(MediaOp op, std::string const& player, Values const& args, std::function<void(Failure const&)> failed) {
    if (!Host::handle || !Host::catalog) return;
    auto const& types = Parameters(op);
    Values values{Value::Text(player)};
    values.insert(values.end(), args.begin(), args.end());
    Writer w;
    for (size_t i = 0; i < values.size() && i < types.size(); ++i)
        Codec::Encode(values[i], types[i], Host::catalog->types, w);
    auto token = Host::Token(nullptr, std::move(failed));
    bern_media_dispatch(Host::handle, static_cast<uint32_t>(op), w.bytes.data(), w.bytes.size(), token);
}

std::optional<Failure> Create(std::string const& player, std::string const& owner) {
    Writer w;
    w.Text(player);
    w.Text(owner);
    return StatusOf(Call(bern_media_create, w.bytes));
}

std::optional<Failure> Bind(std::string const& player, std::optional<std::string> const& url) {
    Writer w;
    w.Text(player);
    if (!url) {
        w.U8(0);
    } else {
        w.U8(1);
        w.Text(*url);
    }
    return StatusOf(Call(bern_media_bind, w.bytes));
}

void Release(std::string const& player) {
    if (!Host::handle) return;
    Writer w;
    w.Text(player);
    bern_media_release(Host::handle, w.bytes.data(), w.bytes.size());
}

std::string AttachView(std::string const& player, std::string const& window) {
    auto token = "view-" + std::to_string(++views);
    if (Host::handle) {
        Writer w;
        w.Text(token);
        w.U8(1);
        w.Text(player);
        w.Text(window);
        bern_media_view(Host::handle, w.bytes.data(), w.bytes.size());
    }
    return token;
}

void DetachView(std::string const& token) {
    if (!Host::handle) return;
    Writer w;
    w.Text(token);
    w.U8(0);
    bern_media_view(Host::handle, w.bytes.data(), w.bytes.size());
}

static uint32_t FitCode(uint32_t fit) { return fit <= 2 ? fit : 0; }

static void WriteSize(Writer& w, SurfaceSize size) {
    w.U32(std::max(1u, size.width));
    w.U32(std::max(1u, size.height));
    w.F64(size.scale > 0 && std::isfinite(size.scale) ? size.scale : 1.0);
}

static std::string AttachSurfaceImpl(uint32_t kind, uint64_t handleVal, SurfaceSize size, uint32_t fit, std::string const& player, std::string const& window) {
    auto token = AttachView(player, window);
    if (!Host::handle) return token;
    Writer w;
    w.Text(token);
    w.Text(player);
    w.U32(kind);
    w.U64(handleVal);
    WriteSize(w, size);
    w.U32(FitCode(fit));
    bern_media_surface_attach(Host::handle, w.bytes.data(), w.bytes.size());
    Clock::Start(token);
    return token;
}

std::string AttachFrameSink(uint64_t sinkHandle, SurfaceSize size, uint32_t fit, std::string const& player, std::string const& window) {
    return AttachSurfaceImpl(kFrameSink, sinkHandle, size, fit, player, window);
}

std::string AttachNativeWindow(uint64_t windowHandle, SurfaceSize size, uint32_t fit, std::string const& player, std::string const& window) {
    return AttachSurfaceImpl(kNativeWindow, windowHandle, size, fit, player, window);
}

void Resize(std::string const& token, SurfaceSize size) {
    if (!Host::handle) return;
    Writer w;
    w.Text(token);
    WriteSize(w, size);
    bern_media_surface_resize(Host::handle, w.bytes.data(), w.bytes.size());
}

void Detach(std::string const& token) {
    Clock::Stop(token);
    if (Host::handle) {
        Writer w;
        w.Text(token);
        bern_media_surface_detach(Host::handle, w.bytes.data(), w.bytes.size());
    }
    DetachView(token);
}

std::optional<PlayerState> State(std::string const& player) {
    auto const& map = *players.Get();
    auto found = map.find(player);
    if (found == map.end()) return std::nullopt;
    return found->second;
}

std::optional<PlayerState> Peek(std::string const& player) {
    auto const& map = *players.Peek();
    auto found = map.find(player);
    if (found == map.end()) return std::nullopt;
    return found->second;
}

}  // namespace Media

// ---------------------------------------------------------------------------
// Development aids

namespace Dev {

std::optional<QString> SnapshotDirectory() {
    QByteArray value = qgetenv("BERN_SNAPSHOT_DIR");
    if (value.isEmpty()) return std::nullopt;
    return QString::fromUtf8(value);
}

std::string Appearance() {
    QByteArray value = qgetenv("BERN_APPEARANCE");
    return std::string(value.constData(), static_cast<size_t>(value.size()));
}

void SavePng(QImage const& image, QString const& path) {
    if (image.isNull() || path.isEmpty()) return;
    QImage copy = image;
    std::thread([copy = std::move(copy), path] {
        try {
            QDir().mkpath(QFileInfo(path).absolutePath());
            copy.save(path, "PNG");
        } catch (...) {
            ReportCurrent("snapshot");
        }
    }).detach();
}

}  // namespace Dev

QString ResolveFontSource(QString const& name) {
    return Host::ResolveFontSource(name);
}

}  // namespace bern
