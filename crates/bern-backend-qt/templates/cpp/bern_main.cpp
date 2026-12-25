// Bern runtime for Linux / Qt 6: application entry point.
// Configures Qt Quick Controls 2 native desktop style (Breeze / org.kde.desktop
// on KDE Plasma, Fusion inheriting system QPalette elsewhere), initializes
// QtWebEngineQuick when enabled, parses launch arguments, and enters the Qt UI
// runtime (`bern::qt::Run`).
// Generated build input; do not edit.

#include "bern_base.h"

#if __has_include("app_id.h")
#include "app_id.h"
#endif

#include <QByteArray>
#include <QDir>
#include <QFileInfo>
#include <QIcon>
#include <QLibraryInfo>
#include <QQuickStyle>
#include <QString>
#include <QStringList>

#ifdef BERN_WITH_WEBENGINE
#include <QtWebEngineQuick/QtWebEngineQuick>
#endif

namespace bern::qt {
int Run(int argc, char** argv);
bool HasRuntimePalette();
void ConfigureQuickControlsStyle();
}

namespace {

bool HasKdeDesktopStyle() {
    QStringList roots;
    auto addRoots = [&](QString const& envVal) {
        if (envVal.isEmpty()) return;
        for (QString const& part : envVal.split(QDir::listSeparator(), Qt::SkipEmptyParts)) {
            if (!roots.contains(part)) roots.append(part);
        }
    };
    addRoots(qEnvironmentVariable("QML_IMPORT_PATH"));
    addRoots(qEnvironmentVariable("QML2_IMPORT_PATH"));

    QString qtQml = QLibraryInfo::path(QLibraryInfo::QmlImportsPath);
    if (!qtQml.isEmpty() && !roots.contains(qtQml)) roots.append(qtQml);

    static constexpr char const* kFallbackRoots[] = {
        "/usr/lib/x86_64-linux-gnu/qt6/qml",
        "/usr/lib/aarch64-linux-gnu/qt6/qml",
        "/usr/lib64/qt6/qml",
        "/usr/lib/qt6/qml",
        "/usr/local/lib/qt6/qml",
    };
    for (char const* dir : kFallbackRoots) {
        QString path = QString::fromLatin1(dir);
        if (!roots.contains(path)) roots.append(path);
    }

    for (QString const& root : roots) {
        if (QFileInfo::exists(root + QStringLiteral("/org/kde/desktop/qmldir"))) {
            return true;
        }
    }
    return false;
}

void ConfigureQuickControlsStyleImpl() {
    QString explicitStyle = qEnvironmentVariable("BERN_QT_STYLE").trimmed();
    if (!explicitStyle.isEmpty()) {
        QQuickStyle::setStyle(explicitStyle);
        return;
    }

    QString envStyle = qEnvironmentVariable("QT_QUICK_CONTROLS_STYLE").trimmed();
    if (!envStyle.isEmpty()) {
        return;
    }

    // KDE's org.kde.desktop style paints switches, sliders and progress bars
    // from Kirigami.Theme/KColorScheme and ignores both the control palette and
    // WindowSet(palette:). Applications that drive their colors through a
    // runtime palette need Fusion, which follows QApplication::palette().
    if (bern::qt::HasRuntimePalette()) {
        QQuickStyle::setStyle(QStringLiteral("Fusion"));
        return;
    }

    QByteArray desktop = qgetenv("XDG_CURRENT_DESKTOP").toUpper();
    bool isKde = desktop.contains("KDE") || !qgetenv("KDE_FULL_SESSION").isEmpty();
    if (isKde && HasKdeDesktopStyle()) {
        QQuickStyle::setStyle(QStringLiteral("org.kde.desktop"));
        return;
    }

    // Fall back to Fusion so QApplication's platform QPalette (light/dark,
    // accent, system fonts) is inherited cleanly on non-KDE Linux desktops.
    QQuickStyle::setStyle(QStringLiteral("Fusion"));
}

void ConfigureIconThemeFallbacks() {
    if (QIcon::themeName().isEmpty()) {
        if (QFileInfo::exists(QStringLiteral("/usr/share/icons/breeze"))) {
            QIcon::setThemeName(QStringLiteral("breeze"));
        } else if (QFileInfo::exists(QStringLiteral("/usr/share/icons/Adwaita"))) {
            QIcon::setThemeName(QStringLiteral("Adwaita"));
        }
    }
    if (QIcon::fallbackThemeName().isEmpty()) {
        QString cur = QIcon::themeName();
        if (cur.compare(QStringLiteral("Adwaita"), Qt::CaseInsensitive) != 0 &&
            QFileInfo::exists(QStringLiteral("/usr/share/icons/Adwaita"))) {
            QIcon::setFallbackThemeName(QStringLiteral("Adwaita"));
        } else if (QFileInfo::exists(QStringLiteral("/usr/share/icons/breeze"))) {
            QIcon::setFallbackThemeName(QStringLiteral("breeze"));
        }
    }
}

}  // namespace

namespace bern::qt {
void ConfigureQuickControlsStyle() { ConfigureQuickControlsStyleImpl(); }
}

int main(int argc, char** argv) {
#ifdef BERN_WITH_WEBENGINE
    QtWebEngineQuick::initialize();
#endif
    bern::qt::ConfigureQuickControlsStyle();
    ConfigureIconThemeFallbacks();
    bern::Host::SetCommandLine(argc, argv);
    return bern::qt::Run(argc, argv);
}
