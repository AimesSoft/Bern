// Bern Windows Installer builder: creates a standard per-user `.msi` database
// from `msi_spec.h`, an already-built MakeCAB archive (`app.cab`), and the
// application icon (`app.ico`), using only the Windows Installer API (`msi.lib`).
//
//   msi_pack.exe <output.msi> <app.cab> <app.ico>
//
// Runs on the build machine only; never shipped to end users.
// Generated build input; do not edit.

#include <windows.h>
#include <wtypes.h>
#include <msi.h>
#include <msiquery.h>

#include <cstdint>
#include <cstdio>
#include <string>

#include "msi_spec.h"

namespace {

bool Check(UINT result, wchar_t const* step) {
    if (result == ERROR_SUCCESS) return true;
    std::fwprintf(stderr, L"bern: MSI step failed (%ls): error %u\n", step, result);
    return false;
}

bool Exec(MSIHANDLE db, wchar_t const* sql) {
    MSIHANDLE view = 0;
    if (!Check(MsiDatabaseOpenViewW(db, sql, &view), sql)) return false;
    UINT rc = MsiViewExecute(view, 0);
    MsiCloseHandle(view);
    return Check(rc, sql);
}

bool InsertRow(MSIHANDLE db, wchar_t const* sql, MSIHANDLE rec) {
    MSIHANDLE view = 0;
    if (!Check(MsiDatabaseOpenViewW(db, sql, &view), sql)) return false;
    UINT rc = MsiViewExecute(view, rec);
    MsiCloseHandle(view);
    return Check(rc, sql);
}

bool AddProperty(MSIHANDLE db, wchar_t const* name, wchar_t const* value) {
    MSIHANDLE rec = MsiCreateRecord(2);
    MsiRecordSetStringW(rec, 1, name);
    MsiRecordSetStringW(rec, 2, value);
    bool ok = InsertRow(db, L"INSERT INTO `Property` (`Property`, `Value`) VALUES (?, ?)", rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddDirectory(MSIHANDLE db, wchar_t const* id, wchar_t const* parent, wchar_t const* default_dir) {
    MSIHANDLE rec = MsiCreateRecord(3);
    MsiRecordSetStringW(rec, 1, id);
    if (parent) MsiRecordSetStringW(rec, 2, parent);
    MsiRecordSetStringW(rec, 3, default_dir);
    bool ok = InsertRow(db, L"INSERT INTO `Directory` (`Directory`, `Directory_Parent`, `DefaultDir`) VALUES (?, ?, ?)", rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddComponent(MSIHANDLE db, wchar_t const* id, wchar_t const* guid, wchar_t const* dir, int attributes, wchar_t const* key_path) {
    MSIHANDLE rec = MsiCreateRecord(6);
    MsiRecordSetStringW(rec, 1, id);
    MsiRecordSetStringW(rec, 2, guid);
    MsiRecordSetStringW(rec, 3, dir);
    MsiRecordSetInteger(rec, 4, attributes);
    MsiRecordSetStringW(rec, 6, key_path);
    bool ok = InsertRow(
        db,
        L"INSERT INTO `Component` (`Component`, `ComponentId`, `Directory_`, `Attributes`, `Condition`, `KeyPath`) VALUES (?, ?, ?, ?, ?, ?)",
        rec);
    MsiCloseHandle(rec);
    if (!ok) return false;

    MSIHANDLE fc = MsiCreateRecord(2);
    MsiRecordSetStringW(fc, 1, L"MainFeature");
    MsiRecordSetStringW(fc, 2, id);
    ok = InsertRow(db, L"INSERT INTO `FeatureComponents` (`Feature_`, `Component_`) VALUES (?, ?)", fc);
    MsiCloseHandle(fc);
    return ok;
}

bool AddRegistry(MSIHANDLE db, wchar_t const* id, int root, wchar_t const* key, wchar_t const* name, wchar_t const* value,
                 wchar_t const* component) {
    MSIHANDLE rec = MsiCreateRecord(6);
    MsiRecordSetStringW(rec, 1, id);
    MsiRecordSetInteger(rec, 2, root);
    MsiRecordSetStringW(rec, 3, key);
    if (name) MsiRecordSetStringW(rec, 4, name);
    if (value) MsiRecordSetStringW(rec, 5, value);
    MsiRecordSetStringW(rec, 6, component);
    bool ok = InsertRow(
        db,
        L"INSERT INTO `Registry` (`Registry`, `Root`, `Key`, `Name`, `Value`, `Component_`) VALUES (?, ?, ?, ?, ?, ?)",
        rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddRemoveFolder(MSIHANDLE db, wchar_t const* key, wchar_t const* component, wchar_t const* dir_prop) {
    MSIHANDLE rec = MsiCreateRecord(5);
    MsiRecordSetStringW(rec, 1, key);
    MsiRecordSetStringW(rec, 2, component);
    MsiRecordSetStringW(rec, 4, dir_prop);
    MsiRecordSetInteger(rec, 5, 2);  // msidbRemoveFileInstallModeOnRemove
    bool ok = InsertRow(
        db,
        L"INSERT INTO `RemoveFile` (`FileKey`, `Component_`, `FileName`, `DirProperty`, `InstallMode`) VALUES (?, ?, ?, ?, ?)",
        rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddSequence(MSIHANDLE db, wchar_t const* table, wchar_t const* action, wchar_t const* condition, int seq) {
    MSIHANDLE rec = MsiCreateRecord(3);
    MsiRecordSetStringW(rec, 1, action);
    if (condition) MsiRecordSetStringW(rec, 2, condition);
    MsiRecordSetInteger(rec, 3, seq);
    std::wstring sql = std::wstring(L"INSERT INTO `") + table + L"` (`Action`, `Condition`, `Sequence`) VALUES (?, ?, ?)";
    bool ok = InsertRow(db, sql.c_str(), rec);
    MsiCloseHandle(rec);
    return ok;
}

bool SetDatabaseUtf8(MSIHANDLE db, wchar_t const* msi_path) {
    std::wstring path(msi_path);
    size_t slash = path.find_last_of(L"\\/");
    std::wstring dir = (slash == std::wstring::npos) ? L"." : path.substr(0, slash);
    std::wstring idt_path = dir + L"\\_ForceCodepage.idt";
    HANDLE file = CreateFileW(
        idt_path.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (file == INVALID_HANDLE_VALUE) {
        std::fwprintf(stderr, L"bern: failed to write _ForceCodepage.idt\n");
        return false;
    }
    char const content[] = "\r\n\r\n65001\t_ForceCodepage\r\n";
    DWORD written = 0;
    BOOL wrote = WriteFile(file, content, static_cast<DWORD>(sizeof(content) - 1), &written, nullptr);
    CloseHandle(file);
    bool ok = wrote && Check(MsiDatabaseImportW(db, dir.c_str(), L"_ForceCodepage.idt"), L"MsiDatabaseImportW(_ForceCodepage)");
    DeleteFileW(idt_path.c_str());
    return ok;
}

bool WriteSummaryInfo(MSIHANDLE db) {
    MSIHANDLE summary = 0;
    if (!Check(MsiGetSummaryInformationW(db, nullptr, 16, &summary), L"MsiGetSummaryInformationW")) return false;
    bool ok = true;
    // Summary Information uses ANSI codepage 1252 (PID_CODEPAGE is signed VT_I2;
    // database tables use UTF-8 65001 via _ForceCodepage above).
    ok = ok && Check(MsiSummaryInfoSetPropertyW(summary, 1, VT_I2, 1252, nullptr, nullptr), L"PID_CODEPAGE");
    ok = ok && Check(MsiSummaryInfoSetPropertyW(summary, 2, VT_LPSTR, 0, nullptr, L"Installation Database"), L"PID_TITLE");
    ok = ok && Check(MsiSummaryInfoSetPropertyW(summary, 3, VT_LPSTR, 0, nullptr, kDisplayName), L"PID_SUBJECT");
    ok = ok && Check(MsiSummaryInfoSetPropertyW(summary, 4, VT_LPSTR, 0, nullptr, kPublisher), L"PID_AUTHOR");
    ok = ok && Check(MsiSummaryInfoSetPropertyW(summary, 5, VT_LPSTR, 0, nullptr, L"Installer"), L"PID_KEYWORDS");
    ok = ok && Check(MsiSummaryInfoSetPropertyW(summary, 6, VT_LPSTR, 0, nullptr, kDisplayName), L"PID_COMMENTS");
    ok = ok && Check(MsiSummaryInfoSetPropertyW(summary, 7, VT_LPSTR, 0, nullptr, kMsiTemplate), L"PID_TEMPLATE");
    ok = ok && Check(MsiSummaryInfoSetPropertyW(summary, 9, VT_LPSTR, 0, nullptr, kPackageCode), L"PID_REVNUMBER");
    ok = ok && Check(MsiSummaryInfoSetPropertyW(summary, 14, VT_I4, 500, nullptr, nullptr), L"PID_PAGECOUNT");
    // 2 (compressed source files) | 8 (UAC-compliant per-user install without elevation).
    ok = ok && Check(MsiSummaryInfoSetPropertyW(summary, 15, VT_I4, 10, nullptr, nullptr), L"PID_WORDCOUNT");
    ok = ok && Check(MsiSummaryInfoSetPropertyW(summary, 18, VT_LPSTR, 0, nullptr, L"Bern"), L"PID_APPNAME");
    ok = ok && Check(MsiSummaryInfoSetPropertyW(summary, 19, VT_I4, 2, nullptr, nullptr), L"PID_SECURITY");
    ok = ok && Check(MsiSummaryInfoPersist(summary), L"MsiSummaryInfoPersist");
    MsiCloseHandle(summary);
    return ok;
}

}  // namespace

int wmain(int count, wchar_t** arguments) {
    if (count != 4) {
        std::fwprintf(stderr, L"usage: msi_pack <output.msi> <app.cab> <app.ico>\n");
        return 2;
    }
    wchar_t const* msi_path = arguments[1];
    wchar_t const* cab_path = arguments[2];
    wchar_t const* icon_path = arguments[3];

    DeleteFileW(msi_path);
    MSIHANDLE db = 0;
    if (!Check(MsiOpenDatabaseW(msi_path, MSIDBOPEN_CREATE, &db), L"MsiOpenDatabaseW")) return 1;
    if (!SetDatabaseUtf8(db, msi_path)) {
        MsiCloseHandle(db);
        return 1;
    }

    // 1. Create standard Windows Installer tables.
    wchar_t const* const kTables[] = {
        L"CREATE TABLE `Property` (`Property` CHAR(72) NOT NULL, `Value` LONGCHAR NOT NULL LOCALIZABLE PRIMARY KEY `Property`)",
        L"CREATE TABLE `Directory` (`Directory` CHAR(72) NOT NULL, `Directory_Parent` CHAR(72), `DefaultDir` CHAR(255) NOT NULL LOCALIZABLE PRIMARY KEY `Directory`)",
        L"CREATE TABLE `Feature` (`Feature` CHAR(38) NOT NULL, `Feature_Parent` CHAR(38), `Title` CHAR(64) LOCALIZABLE, `Description` CHAR(255) LOCALIZABLE, `Display` SHORT, `Level` SHORT NOT NULL, `Directory_` CHAR(72), `Attributes` SHORT NOT NULL PRIMARY KEY `Feature`)",
        L"CREATE TABLE `Component` (`Component` CHAR(72) NOT NULL, `ComponentId` CHAR(38), `Directory_` CHAR(72) NOT NULL, `Attributes` SHORT NOT NULL, `Condition` CHAR(255), `KeyPath` CHAR(72) PRIMARY KEY `Component`)",
        L"CREATE TABLE `FeatureComponents` (`Feature_` CHAR(38) NOT NULL, `Component_` CHAR(72) NOT NULL PRIMARY KEY `Feature_`, `Component_`)",
        L"CREATE TABLE `File` (`File` CHAR(72) NOT NULL, `Component_` CHAR(72) NOT NULL, `FileName` CHAR(255) NOT NULL LOCALIZABLE, `FileSize` LONG NOT NULL, `Version` CHAR(72), `Language` CHAR(20), `Attributes` SHORT, `Sequence` LONG NOT NULL PRIMARY KEY `File`)",
        L"CREATE TABLE `Media` (`DiskId` SHORT NOT NULL, `LastSequence` LONG NOT NULL, `DiskPrompt` CHAR(64) LOCALIZABLE, `Cabinet` CHAR(255), `VolumeLabel` CHAR(32), `Source` CHAR(72) PRIMARY KEY `DiskId`)",
        L"CREATE TABLE `RemoveFile` (`FileKey` CHAR(72) NOT NULL, `Component_` CHAR(72) NOT NULL, `FileName` CHAR(255) LOCALIZABLE, `DirProperty` CHAR(72) NOT NULL, `InstallMode` SHORT NOT NULL PRIMARY KEY `FileKey`)",
        L"CREATE TABLE `Shortcut` (`Shortcut` CHAR(72) NOT NULL, `Directory_` CHAR(72) NOT NULL, `Name` CHAR(128) NOT NULL LOCALIZABLE, `Component_` CHAR(72) NOT NULL, `Target` CHAR(255) NOT NULL, `Arguments` CHAR(255), `Description` CHAR(255) LOCALIZABLE, `Hotkey` SHORT, `Icon_` CHAR(72), `IconIndex` SHORT, `ShowCmd` SHORT, `WkDir` CHAR(72) PRIMARY KEY `Shortcut`)",
        L"CREATE TABLE `Icon` (`Name` CHAR(72) NOT NULL, `Data` OBJECT NOT NULL PRIMARY KEY `Name`)",
        L"CREATE TABLE `Registry` (`Registry` CHAR(72) NOT NULL, `Root` SHORT NOT NULL, `Key` CHAR(255) NOT NULL LOCALIZABLE, `Name` CHAR(255) LOCALIZABLE, `Value` LONGCHAR LOCALIZABLE, `Component_` CHAR(72) NOT NULL PRIMARY KEY `Registry`)",
        L"CREATE TABLE `CustomAction` (`Action` CHAR(72) NOT NULL, `Type` SHORT NOT NULL, `Source` CHAR(72), `Target` CHAR(255) PRIMARY KEY `Action`)",
        L"CREATE TABLE `Upgrade` (`UpgradeCode` CHAR(38) NOT NULL, `VersionMin` CHAR(20), `VersionMax` CHAR(20), `Language` CHAR(255), `Attributes` LONG NOT NULL, `Remove` CHAR(255), `ActionProperty` CHAR(72) NOT NULL PRIMARY KEY `UpgradeCode`, `VersionMin`, `VersionMax`, `Language`, `Attributes`)",
        L"CREATE TABLE `InstallExecuteSequence` (`Action` CHAR(72) NOT NULL, `Condition` CHAR(255), `Sequence` SHORT PRIMARY KEY `Action`)",
        L"CREATE TABLE `InstallUISequence` (`Action` CHAR(72) NOT NULL, `Condition` CHAR(255), `Sequence` SHORT PRIMARY KEY `Action`)",
    };
    for (wchar_t const* sql : kTables) {
        if (!Exec(db, sql)) {
            MsiCloseHandle(db);
            return 1;
        }
    }

    // 2. Properties (per-user without elevation; native Restart Manager enabled).
    bool ok = true;
    ok = ok && AddProperty(db, L"ProductCode", kProductCode);
    ok = ok && AddProperty(db, L"ProductLanguage", L"1033");
    ok = ok && AddProperty(db, L"ProductName", kDisplayName);
    ok = ok && AddProperty(db, L"ProductVersion", kMsiVersion);
    ok = ok && AddProperty(db, L"Manufacturer", kPublisher);
    ok = ok && AddProperty(db, L"UpgradeCode", kUpgradeCode);
    ok = ok && AddProperty(db, L"MSIINSTALLPERUSER", L"1");
    ok = ok && AddProperty(db, L"ARPPRODUCTICON", L"AppIcon.ico");
    ok = ok && AddProperty(db, L"ARPNOMODIFY", L"1");
    ok = ok && AddProperty(db, L"ARPNOREPAIR", L"1");
    ok = ok && AddProperty(db, L"MSIRESTARTMANAGERCONTROL", L"Enable");
    ok = ok && AddProperty(db, L"SecureCustomProperties", L"OLDPRODUCTS");

    // 3. Feature.
    {
        MSIHANDLE rec = MsiCreateRecord(8);
        MsiRecordSetStringW(rec, 1, L"MainFeature");
        MsiRecordSetStringW(rec, 3, kDisplayName);
        MsiRecordSetStringW(rec, 4, kDisplayName);
        MsiRecordSetInteger(rec, 5, 1);
        MsiRecordSetInteger(rec, 6, 1);
        MsiRecordSetStringW(rec, 7, L"INSTALLDIR");
        MsiRecordSetInteger(rec, 8, 0);
        ok = ok && InsertRow(
            db,
            L"INSERT INTO `Feature` (`Feature`, `Feature_Parent`, `Title`, `Description`, `Display`, `Level`, `Directory_`, `Attributes`) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            rec);
        MsiCloseHandle(rec);
    }

    // 4. Directories.
    ok = ok && AddDirectory(db, L"TARGETDIR", nullptr, L"SourceDir");
    ok = ok && AddDirectory(db, L"LocalAppDataFolder", L"TARGETDIR", L".:LocalAppData");
    ok = ok && AddDirectory(db, L"UserProgramsFolder", L"LocalAppDataFolder", L"Programs");
    ok = ok && AddDirectory(db, L"INSTALLDIR", L"UserProgramsFolder", kInstallDirDefault);
    ok = ok && AddDirectory(db, L"ProgramMenuFolder", L"TARGETDIR", L".:Programs");
    for (size_t i = 0; i < kMsiDirCount; ++i) {
        ok = ok && AddDirectory(db, kMsiDirs[i].id, kMsiDirs[i].parent, kMsiDirs[i].default_dir);
    }

    // 5. Components, Registry KeyPaths (per-user ICE38 compliance), and RemoveFolders.
    // Attributes: 4 (msidbComponentAttributesRegistryKeyPath) | optional 256 (64-bit component)
    constexpr int kCompAttrs = 4 | (kIs64Bit ? 256 : 0);
    for (size_t i = 0; i < kMsiCompCount; ++i) {
        auto const& c = kMsiComps[i];
        ok = ok && AddComponent(db, c.id, c.guid, c.dir, kCompAttrs, c.key_reg);
        ok = ok && AddRegistry(db, c.key_reg, 1, c.reg_key, c.reg_name, c.reg_value, c.id);
        if (c.remove_dir_key) {
            ok = ok && AddRemoveFolder(db, c.remove_dir_key, c.id, c.dir);
        }
    }

    // 6. Files and Media.
    for (size_t i = 0; i < kMsiFileCount; ++i) {
        auto const& f = kMsiFiles[i];
        MSIHANDLE rec = MsiCreateRecord(8);
        MsiRecordSetStringW(rec, 1, f.id);
        MsiRecordSetStringW(rec, 2, f.component);
        MsiRecordSetStringW(rec, 3, f.msi_name);
        MsiRecordSetInteger(rec, 4, static_cast<int>(f.size));
        // 512 (Vital) | 16384 (Compressed inside CAB)
        MsiRecordSetInteger(rec, 7, 16896);
        MsiRecordSetInteger(rec, 8, static_cast<int>(i + 1));
        ok = ok && InsertRow(
            db,
            L"INSERT INTO `File` (`File`, `Component_`, `FileName`, `FileSize`, `Version`, `Language`, `Attributes`, `Sequence`) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            rec);
        MsiCloseHandle(rec);
    }
    {
        MSIHANDLE rec = MsiCreateRecord(6);
        MsiRecordSetInteger(rec, 1, 1);
        MsiRecordSetInteger(rec, 2, static_cast<int>(kMsiFileCount));
        MsiRecordSetStringW(rec, 4, L"#app.cab");
        ok = ok && InsertRow(
            db,
            L"INSERT INTO `Media` (`DiskId`, `LastSequence`, `DiskPrompt`, `Cabinet`, `VolumeLabel`, `Source`) VALUES (?, ?, ?, ?, ?, ?)",
            rec);
        MsiCloseHandle(rec);
    }

    // 7. Start Menu shortcut and application icon.
    {
        MSIHANDLE rec = MsiCreateRecord(2);
        MsiRecordSetStringW(rec, 1, L"AppIcon.ico");
        ok = ok && Check(MsiRecordSetStreamW(rec, 2, icon_path), L"MsiRecordSetStreamW(icon)");
        ok = ok && InsertRow(db, L"INSERT INTO `Icon` (`Name`, `Data`) VALUES (?, ?)", rec);
        MsiCloseHandle(rec);
    }
    {
        std::wstring target = std::wstring(L"[INSTALLDIR]") + kExecutable;
        MSIHANDLE rec = MsiCreateRecord(12);
        MsiRecordSetStringW(rec, 1, L"StartMenuShortcut");
        MsiRecordSetStringW(rec, 2, L"ProgramMenuFolder");
        MsiRecordSetStringW(rec, 3, kShortcutMsiName);
        MsiRecordSetStringW(rec, 4, L"Comp_Shortcut");
        MsiRecordSetStringW(rec, 5, target.c_str());
        MsiRecordSetStringW(rec, 7, kDisplayName);
        MsiRecordSetStringW(rec, 9, L"AppIcon.ico");
        MsiRecordSetInteger(rec, 10, 0);
        MsiRecordSetInteger(rec, 11, 1);
        MsiRecordSetStringW(rec, 12, L"INSTALLDIR");
        ok = ok && InsertRow(
            db,
            L"INSERT INTO `Shortcut` (`Shortcut`, `Directory_`, `Name`, `Component_`, `Target`, `Arguments`, `Description`, `Hotkey`, `Icon_`, `IconIndex`, `ShowCmd`, `WkDir`) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            rec);
        MsiCloseHandle(rec);
    }

    // 8. Additional registry values (InstallLocation, file associations, context menus).
    // Keep the MSI strictly declarative (no native CustomAction DLLs or RemoveRegistry
    // rows that would wipe user-enabled Run keys on upgrade).
    for (size_t i = 0; i < kMsiRegCount; ++i) {
        auto const& r = kMsiRegs[i];
        ok = ok && AddRegistry(db, r.id, 1, r.key, r.name, r.value, r.component);
    }

    // 9. Major upgrade (same UpgradeCode, removes prior installed versions cleanly).
    {
        MSIHANDLE rec = MsiCreateRecord(7);
        MsiRecordSetStringW(rec, 1, kUpgradeCode);
        MsiRecordSetStringW(rec, 2, L"0.0.0");
        MsiRecordSetStringW(rec, 3, kMsiVersion);
        // 1 (MigrateFeatures) | 256 (VersionMinInclusive) | 512 (VersionMaxInclusive) = 769
        MsiRecordSetInteger(rec, 5, 769);
        MsiRecordSetStringW(rec, 7, L"OLDPRODUCTS");
        ok = ok && InsertRow(
            db,
            L"INSERT INTO `Upgrade` (`UpgradeCode`, `VersionMin`, `VersionMax`, `Language`, `Attributes`, `Remove`, `ActionProperty`) VALUES (?, ?, ?, ?, ?, ?, ?)",
            rec);
        MsiCloseHandle(rec);
    }

    // 9b. Record InstallLocation in Settings > Apps (Type 51 property assignment).
    {
        MSIHANDLE rec = MsiCreateRecord(4);
        MsiRecordSetStringW(rec, 1, L"SetARPInstallLocation");
        MsiRecordSetInteger(rec, 2, 51);
        MsiRecordSetStringW(rec, 3, L"ARPINSTALLLOCATION");
        MsiRecordSetStringW(rec, 4, L"[INSTALLDIR]");
        ok = ok && InsertRow(db, L"INSERT INTO `CustomAction` (`Action`, `Type`, `Source`, `Target`) VALUES (?, ?, ?, ?)", rec);
        MsiCloseHandle(rec);
    }

    // 10. Standard execute and minimal UI sequences.
    struct Seq {
        wchar_t const* action;
        int sequence;
    };
    constexpr Seq kExecSeq[] = {
        {L"FindRelatedProducts", 25},
        {L"ValidateProductID", 700},
        {L"CostInitialize", 800},
        {L"FileCost", 900},
        {L"CostFinalize", 1000},
        {L"SetARPInstallLocation", 1050},
        {L"InstallValidate", 1400},
        {L"InstallInitialize", 1500},
        {L"RemoveExistingProducts", 1525},
        {L"ProcessComponents", 1600},
        {L"UnpublishFeatures", 1800},
        {L"UnpublishProduct", 1900},
        {L"RemoveRegistryValues", 2600},
        {L"RemoveShortcuts", 3200},
        {L"RemoveFiles", 3500},
        {L"RemoveFolders", 3600},
        {L"CreateFolders", 3700},
        {L"InstallFiles", 4000},
        {L"CreateShortcuts", 4500},
        {L"WriteRegistryValues", 5000},
        {L"RegisterUser", 6000},
        {L"RegisterProduct", 6100},
        {L"PublishFeatures", 6300},
        {L"PublishProduct", 6400},
        {L"InstallFinalize", 6600},
    };
    for (auto const& s : kExecSeq) {
        ok = ok && AddSequence(db, L"InstallExecuteSequence", s.action, nullptr, s.sequence);
    }
    constexpr Seq kUiSeq[] = {
        {L"FindRelatedProducts", 25},
        {L"CostInitialize", 800},
        {L"FileCost", 900},
        {L"CostFinalize", 1000},
        {L"ExecuteAction", 1300},
    };
    for (auto const& s : kUiSeq) {
        ok = ok && AddSequence(db, L"InstallUISequence", s.action, nullptr, s.sequence);
    }

    // 11. Embed the MakeCAB archive into `_Streams`.
    {
        MSIHANDLE rec = MsiCreateRecord(2);
        MsiRecordSetStringW(rec, 1, L"app.cab");
        ok = ok && Check(MsiRecordSetStreamW(rec, 2, cab_path), L"MsiRecordSetStreamW(cab)");
        ok = ok && InsertRow(db, L"INSERT INTO `_Streams` (`Name`, `Data`) VALUES (?, ?)", rec);
        MsiCloseHandle(rec);
    }

    // 12. Summary Information & commit.
    ok = ok && WriteSummaryInfo(db);
    ok = ok && Check(MsiDatabaseCommit(db), L"MsiDatabaseCommit");
    MsiCloseHandle(db);
    return ok ? 0 : 1;
}
