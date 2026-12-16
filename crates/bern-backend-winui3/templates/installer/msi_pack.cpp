// Bern Windows Installer builder: creates a standard per-user `.msi` database
// from `msi_spec.h`, an already-built MakeCAB archive (`app.cab`), the
// application icon (`app.ico`), and the staged payload directory (used after
// signing to record exact PE file versions, file hashes, and file sizes),
// using only the Windows Installer API (`msi.lib`) and `version.lib`.
//
//   msi_pack.exe <output.msi> <app.cab> <app.ico> <staged_dir>
//
// Runs on the build machine only; never shipped to end users.
// Generated build input; do not edit.

#include <windows.h>
#include <wtypes.h>
#include <msi.h>
#include <msiquery.h>

#include <cstdint>
#include <cstdio>
#include <iterator>
#include <string>
#include <vector>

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

bool AddRemoveRegistry(MSIHANDLE db, wchar_t const* id, int root, wchar_t const* key, wchar_t const* name,
                       wchar_t const* component) {
    MSIHANDLE rec = MsiCreateRecord(5);
    MsiRecordSetStringW(rec, 1, id);
    MsiRecordSetInteger(rec, 2, root);
    MsiRecordSetStringW(rec, 3, key);
    if (name) MsiRecordSetStringW(rec, 4, name);
    MsiRecordSetStringW(rec, 5, component);
    bool ok = InsertRow(
        db,
        L"INSERT INTO `RemoveRegistry` (`RemoveRegistry`, `Root`, `Key`, `Name`, `Component_`) VALUES (?, ?, ?, ?, ?)",
        rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddRemoveFile(MSIHANDLE db, wchar_t const* key, wchar_t const* component, wchar_t const* file_name,
                   wchar_t const* dir_prop, int install_mode) {
    MSIHANDLE rec = MsiCreateRecord(5);
    MsiRecordSetStringW(rec, 1, key);
    MsiRecordSetStringW(rec, 2, component);
    if (file_name) MsiRecordSetStringW(rec, 3, file_name);
    MsiRecordSetStringW(rec, 4, dir_prop);
    MsiRecordSetInteger(rec, 5, install_mode);
    bool ok = InsertRow(
        db,
        L"INSERT INTO `RemoveFile` (`FileKey`, `Component_`, `FileName`, `DirProperty`, `InstallMode`) VALUES (?, ?, ?, ?, ?)",
        rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddRemoveFolder(MSIHANDLE db, wchar_t const* key, wchar_t const* component, wchar_t const* dir_prop) {
    return AddRemoveFile(db, key, component, nullptr, dir_prop, 2);  // msidbRemoveFileInstallModeOnRemove
}

bool AddError(MSIHANDLE db, int code, wchar_t const* message) {
    MSIHANDLE rec = MsiCreateRecord(2);
    MsiRecordSetInteger(rec, 1, code);
    MsiRecordSetStringW(rec, 2, message);
    bool ok = InsertRow(db, L"INSERT INTO `Error` (`Error`, `Message`) VALUES (?, ?)", rec);
    MsiCloseHandle(rec);
    return ok;
}

bool PopulateErrorTable(MSIHANDLE db) {
    struct ErrRow {
        int code;
        wchar_t const* message;
    };
    constexpr ErrRow kErrors[] = {
        {0, L"{{Fatal error: }}"},
        {1, L"{{Error [1]. }}"},
        {2, L"Warning [1]. "},
        {4, L"Info [1]. "},
        {5, L"The installer has encountered an unexpected error installing this package. This may indicate a problem with this package. The error code is [1]. {{The arguments are: [2], [3], [4]}}"},
        {7, L"{{Disk full: }}"},
        {8, L"Action [Time]: [1]. [2]"},
        {9, L"[ProductName]"},
        {10, L"{[2]}{, [3]}{, [4]}"},
        {11, L"Message type: [1], Argument: [2]"},
        {12, L"=== Logging started: [Date]  [Time] ==="},
        {13, L"=== Logging stopped: [Date]  [Time] ==="},
        {14, L"Action start [Time]: [1]."},
        {15, L"Action ended [Time]: [1]. Return value [2]."},
        {16, L"Time remaining: {[1] minutes }{[2] seconds}"},
        {17, L"Out of memory. Shut down other applications before retrying."},
        {18, L"Installer is no longer responding."},
        {19, L"Installer stopped prematurely."},
        {20, L"Please wait while Windows configures [ProductName]"},
        {21, L"Gathering required information..."},
        {22, L"Removing older versions of this application..."},
        {23, L"Preparing to remove older versions of this application..."},
        {32, L"{[ProductName] }Setup completed successfully."},
        {33, L"{[ProductName] }Setup failed."},
        {1101, L"Error reading from file: [2]. {{ System error [3].}} Verify that the file exists and that you can access it."},
        {1259, L"This error code only occurs when using Windows Installer version 2.0 and Windows XP or later."},
        {1301, L"Cannot create the file '[2]'. A directory with this name already exists. Cancel the install and try installing to a different location."},
        {1302, L"Please insert the disk: [2]"},
        {1303, L"The installer has insufficient privileges to access this directory: [2]. The installation cannot continue."},
        {1304, L"Error writing to file: [2]. Verify that you have access to that directory."},
        {1305, L"Error reading from file [2]. {{ System error [3].}} Verify that the file exists and that you can access it."},
        {1306, L"Another application has exclusive access to the file '[2]'. Please shut down all other applications, then click Retry."},
        {1307, L"There is not enough disk space to install this file: [2]. Free some disk space and click Retry, or click Cancel to exit."},
        {1308, L"Source file not found: [2]. Verify that the file exists and that you can access it."},
        {1309, L"Error reading from file: [3]. {{ System error [2].}} Verify that the file exists and that you can access it."},
        {1310, L"Error writing to file: [3]. {{ System error [2].}} Verify that you have access to that directory."},
        {1311, L"Source file not found{{(cabinet)}}: [2]. Verify that the file exists and that you can access it."},
        {1312, L"Cannot create the directory '[2]'. A file with this name already exists. Please rename or remove the file and click Retry, or click Cancel to exit."},
        {1314, L"The specified path '[2]' is unavailable."},
        {1316, L"A network error occurred while attempting to read from the file: [2]"},
        {1317, L"An error occurred while attempting to create the directory: [2]"},
        {1321, L"The installer has insufficient privileges to modify this file: [2]."},
        {1324, L"The folder path '[2]' contains an invalid character."},
        {1325, L"'[2]' is not a valid short file name."},
        {1327, L"Invalid Drive: [2]"},
        {1328, L"Error applying patch to file [2]."},
        {1334, L"The file '[2]' cannot be installed because the file cannot be found in cabinet file '[3]'."},
        {1335, L"The cabinet file '[2]' required for this installation is corrupt and cannot be used."},
        {1336, L"There was an error creating a temporary file that is needed to complete this installation.{{ Folder: [3]. System error code: [2]}}"},
        {1401, L"Could not create key: [2]. {{ System error [3].}} Verify that you have sufficient access to that key."},
        {1402, L"Could not open key: [2]. {{ System error [3].}} Verify that you have sufficient access to that key."},
        {1403, L"Could not delete value [2] from key [3]. {{ System error [4].}}"},
        {1404, L"Could not delete key [2]. {{ System error [3].}}"},
        {1405, L"Could not read value [2] from key [3]. {{ System error [4].}}"},
        {1406, L"Could not write value [2] to key [3]. {{ System error [4].}}"},
        {1407, L"Could not get value names for key [2]. {{ System error [3].}}"},
        {1408, L"Could not get sub key names for key [2]. {{ System error [3].}}"},
        {1409, L"Could not read security information for key [2]. {{ System error [3].}}"},
        {1601, L"Out of disk space -- Volume: '[2]'; required space: [3] KB; available space: [4] KB. Free some disk space and retry."},
        {1602, L"Are you sure you want to cancel?"},
        {1603, L"The file [2][3] is being held in use{ by the following process: Name: [4], Id: [5], Window Title: '[6]'}. Close that application and retry."},
        {1604, L"The product '[2]' is already installed, preventing the installation of this product."},
        {1605, L"There is not enough disk space on the volume '[2]' to continue the install with recovery enabled."},
        {1606, L"Could not access network location [2]."},
        {1607, L"The following applications should be closed before continuing the install:"},
        {1608, L"Could not find any previously installed compliant products on the machine for installing this product."},
        {1609, L"An error occurred while applying security settings. [2] is not a valid user or group."},
        {1702, L"Configuring [ProductName] cannot continue until you restart your system."},
        {1703, L"You must restart your system for the configuration changes made to [ProductName] to take effect."},
        {1706, L"An installation package for the product [ProductName] cannot be found."},
        {1707, L"Installation completed successfully."},
        {1708, L"Installation failed."},
        {1709, L"Product: [ProductName] -- [2]"},
        {1714, L"The older version of [ProductName] cannot be removed."},
        {1715, L"Installed [ProductName]"},
        {1716, L"Configured [ProductName]"},
        {1717, L"Removed [ProductName]"},
        {1724, L"Removal completed successfully."},
        {1725, L"Removal failed."},
        {1902, L"Scheduling reboot operation: Renaming file [2] to [3]. Must reboot to complete operation."},
        {1903, L"Scheduling reboot operation: Deleting file [2]. Must reboot to complete operation."},
        {1909, L"Could not create Shortcut [2]. Verify that the destination folder exists and that you can access it."},
        {1910, L"Could not remove Shortcut [2]. Verify that the shortcut file exists and that you can access it."},
        {1925, L"You do not have sufficient privileges to complete this installation for all users of the machine."},
    };
    for (auto const& e : kErrors) {
        if (!AddError(db, e.code, e.message)) return false;
    }
    return true;
}

uint64_t ReadFileSizeOnDisk(std::wstring const& path, uint64_t fallback) {
    WIN32_FILE_ATTRIBUTE_DATA data{};
    if (!GetFileAttributesExW(path.c_str(), GetFileExInfoStandard, &data)) return fallback;
    return (static_cast<uint64_t>(data.nFileSizeHigh) << 32) | static_cast<uint64_t>(data.nFileSizeLow);
}

std::wstring ReadPeFileVersion(std::wstring const& path) {
    DWORD handle = 0;
    DWORD size = GetFileVersionInfoSizeW(path.c_str(), &handle);
    if (size == 0) return {};
    std::vector<BYTE> buf(size);
    if (!GetFileVersionInfoW(path.c_str(), 0, size, buf.data())) return {};
    VS_FIXEDFILEINFO* info = nullptr;
    UINT len = 0;
    if (!VerQueryValueW(buf.data(), L"\\", reinterpret_cast<LPVOID*>(&info), &len) || !info ||
        len < sizeof(VS_FIXEDFILEINFO))
        return {};
    wchar_t ver[64];
    std::swprintf(
        ver, std::size(ver), L"%u.%u.%u.%u",
        static_cast<unsigned>(HIWORD(info->dwFileVersionMS)),
        static_cast<unsigned>(LOWORD(info->dwFileVersionMS)),
        static_cast<unsigned>(HIWORD(info->dwFileVersionLS)),
        static_cast<unsigned>(LOWORD(info->dwFileVersionLS)));
    return ver;
}

bool AddFileHash(MSIHANDLE db, wchar_t const* file_id, std::wstring const& path) {
    MSIFILEHASHINFO hash{};
    hash.dwFileHashInfoSize = sizeof(hash);
    if (MsiGetFileHashW(path.c_str(), 0, &hash) != ERROR_SUCCESS) return true;
    MSIHANDLE rec = MsiCreateRecord(6);
    MsiRecordSetStringW(rec, 1, file_id);
    MsiRecordSetInteger(rec, 2, 0);
    MsiRecordSetInteger(rec, 3, static_cast<int>(hash.dwData[0]));
    MsiRecordSetInteger(rec, 4, static_cast<int>(hash.dwData[1]));
    MsiRecordSetInteger(rec, 5, static_cast<int>(hash.dwData[2]));
    MsiRecordSetInteger(rec, 6, static_cast<int>(hash.dwData[3]));
    bool ok = InsertRow(
        db,
        L"INSERT INTO `MsiFileHash` (`File_`, `Options`, `HashPart1`, `HashPart2`, `HashPart3`, `HashPart4`) VALUES (?, ?, ?, ?, ?, ?)",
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

bool AddCustomAction(MSIHANDLE db, wchar_t const* action, int type, wchar_t const* source, wchar_t const* target) {
    MSIHANDLE rec = MsiCreateRecord(4);
    MsiRecordSetStringW(rec, 1, action);
    MsiRecordSetInteger(rec, 2, type);
    if (source) MsiRecordSetStringW(rec, 3, source);
    if (target) MsiRecordSetStringW(rec, 4, target);
    bool ok = InsertRow(db, L"INSERT INTO `CustomAction` (`Action`, `Type`, `Source`, `Target`) VALUES (?, ?, ?, ?)", rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddAppSearch(MSIHANDLE db, wchar_t const* property, wchar_t const* signature) {
    MSIHANDLE rec = MsiCreateRecord(2);
    MsiRecordSetStringW(rec, 1, property);
    MsiRecordSetStringW(rec, 2, signature);
    bool ok = InsertRow(db, L"INSERT INTO `AppSearch` (`Property`, `Signature_`) VALUES (?, ?)", rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddRegLocator(MSIHANDLE db, wchar_t const* signature, int root, wchar_t const* key, wchar_t const* name, int type) {
    MSIHANDLE rec = MsiCreateRecord(5);
    MsiRecordSetStringW(rec, 1, signature);
    MsiRecordSetInteger(rec, 2, root);
    MsiRecordSetStringW(rec, 3, key);
    if (name) MsiRecordSetStringW(rec, 4, name);
    MsiRecordSetInteger(rec, 5, type);
    bool ok = InsertRow(
        db,
        L"INSERT INTO `RegLocator` (`Signature_`, `Root`, `Key`, `Name`, `Type`) VALUES (?, ?, ?, ?, ?)",
        rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddTextStyle(MSIHANDLE db, wchar_t const* name, wchar_t const* face, int size, int color, int style_bits) {
    MSIHANDLE rec = MsiCreateRecord(5);
    MsiRecordSetStringW(rec, 1, name);
    MsiRecordSetStringW(rec, 2, face);
    MsiRecordSetInteger(rec, 3, size);
    MsiRecordSetInteger(rec, 4, color);
    MsiRecordSetInteger(rec, 5, style_bits);
    bool ok = InsertRow(
        db,
        L"INSERT INTO `TextStyle` (`TextStyle`, `FaceName`, `Size`, `Color`, `StyleBits`) VALUES (?, ?, ?, ?, ?)",
        rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddUiText(MSIHANDLE db, wchar_t const* key, wchar_t const* text) {
    MSIHANDLE rec = MsiCreateRecord(2);
    MsiRecordSetStringW(rec, 1, key);
    MsiRecordSetStringW(rec, 2, text);
    bool ok = InsertRow(db, L"INSERT INTO `UIText` (`Key`, `Text`) VALUES (?, ?)", rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddActionText(MSIHANDLE db, wchar_t const* action, wchar_t const* desc, wchar_t const* tmpl) {
    MSIHANDLE rec = MsiCreateRecord(3);
    MsiRecordSetStringW(rec, 1, action);
    if (desc) MsiRecordSetStringW(rec, 2, desc);
    if (tmpl) MsiRecordSetStringW(rec, 3, tmpl);
    bool ok = InsertRow(db, L"INSERT INTO `ActionText` (`Action`, `Description`, `Template`) VALUES (?, ?, ?)", rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddDialog(MSIHANDLE db, wchar_t const* name, int w, int h, int attrs, wchar_t const* title,
               wchar_t const* first, wchar_t const* def_ctrl, wchar_t const* cancel_ctrl) {
    MSIHANDLE rec = MsiCreateRecord(10);
    MsiRecordSetStringW(rec, 1, name);
    MsiRecordSetInteger(rec, 2, 50);
    MsiRecordSetInteger(rec, 3, 50);
    MsiRecordSetInteger(rec, 4, w);
    MsiRecordSetInteger(rec, 5, h);
    MsiRecordSetInteger(rec, 6, attrs);
    MsiRecordSetStringW(rec, 7, title);
    MsiRecordSetStringW(rec, 8, first);
    if (def_ctrl) MsiRecordSetStringW(rec, 9, def_ctrl);
    if (cancel_ctrl) MsiRecordSetStringW(rec, 10, cancel_ctrl);
    bool ok = InsertRow(
        db,
        L"INSERT INTO `Dialog` (`Dialog`, `HCentering`, `VCentering`, `Width`, `Height`, `Attributes`, `Title`, `Control_First`, `Control_Default`, `Control_Cancel`) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddControl(MSIHANDLE db, wchar_t const* dlg, wchar_t const* ctrl, wchar_t const* type,
                int x, int y, int w, int h, int attrs, wchar_t const* prop, wchar_t const* text,
                wchar_t const* next) {
    MSIHANDLE rec = MsiCreateRecord(12);
    MsiRecordSetStringW(rec, 1, dlg);
    MsiRecordSetStringW(rec, 2, ctrl);
    MsiRecordSetStringW(rec, 3, type);
    MsiRecordSetInteger(rec, 4, x);
    MsiRecordSetInteger(rec, 5, y);
    MsiRecordSetInteger(rec, 6, w);
    MsiRecordSetInteger(rec, 7, h);
    MsiRecordSetInteger(rec, 8, attrs);
    if (prop) MsiRecordSetStringW(rec, 9, prop);
    if (text) MsiRecordSetStringW(rec, 10, text);
    if (next) MsiRecordSetStringW(rec, 11, next);
    bool ok = InsertRow(
        db,
        L"INSERT INTO `Control` (`Dialog_`, `Control`, `Type`, `X`, `Y`, `Width`, `Height`, `Attributes`, `Property`, `Text`, `Control_Next`, `Help`) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddControlEvent(MSIHANDLE db, wchar_t const* dlg, wchar_t const* ctrl, wchar_t const* event_name,
                     wchar_t const* arg, wchar_t const* cond, int ordering) {
    MSIHANDLE rec = MsiCreateRecord(6);
    MsiRecordSetStringW(rec, 1, dlg);
    MsiRecordSetStringW(rec, 2, ctrl);
    MsiRecordSetStringW(rec, 3, event_name);
    MsiRecordSetStringW(rec, 4, arg);
    MsiRecordSetStringW(rec, 5, cond);
    MsiRecordSetInteger(rec, 6, ordering);
    bool ok = InsertRow(
        db,
        L"INSERT INTO `ControlEvent` (`Dialog_`, `Control_`, `Event`, `Argument`, `Condition`, `Ordering`) VALUES (?, ?, ?, ?, ?, ?)",
        rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddControlCondition(MSIHANDLE db, wchar_t const* dlg, wchar_t const* ctrl, wchar_t const* action,
                         wchar_t const* cond) {
    MSIHANDLE rec = MsiCreateRecord(4);
    MsiRecordSetStringW(rec, 1, dlg);
    MsiRecordSetStringW(rec, 2, ctrl);
    MsiRecordSetStringW(rec, 3, action);
    MsiRecordSetStringW(rec, 4, cond);
    bool ok = InsertRow(
        db,
        L"INSERT INTO `ControlCondition` (`Dialog_`, `Control_`, `Action`, `Condition`) VALUES (?, ?, ?, ?)",
        rec);
    MsiCloseHandle(rec);
    return ok;
}

bool AddEventMapping(MSIHANDLE db, wchar_t const* dlg, wchar_t const* ctrl, wchar_t const* event_name,
                     wchar_t const* attr) {
    MSIHANDLE rec = MsiCreateRecord(4);
    MsiRecordSetStringW(rec, 1, dlg);
    MsiRecordSetStringW(rec, 2, ctrl);
    MsiRecordSetStringW(rec, 3, event_name);
    MsiRecordSetStringW(rec, 4, attr);
    bool ok = InsertRow(
        db,
        L"INSERT INTO `EventMapping` (`Dialog_`, `Control_`, `Event`, `Attribute`) VALUES (?, ?, ?, ?)",
        rec);
    MsiCloseHandle(rec);
    return ok;
}

std::wstring TitleStyled(wchar_t const* text) {
    return std::wstring(L"{\\DlgTitleFont}") + text;
}

bool PopulateUiTables(MSIHANDLE db, wchar_t const* icon_path) {
    bool ok = true;

    // Stream application icon into Binary table for wizard header Icon controls.
    {
        MSIHANDLE rec = MsiCreateRecord(2);
        MsiRecordSetStringW(rec, 1, L"AppIconBin");
        ok = ok && Check(MsiRecordSetStreamW(rec, 2, icon_path), L"MsiRecordSetStreamW(binary icon)");
        ok = ok && InsertRow(db, L"INSERT INTO `Binary` (`Name`, `Data`) VALUES (?, ?)", rec);
        MsiCloseHandle(rec);
    }

    // Text styles (native Segoe UI with automatic system CJK fallback).
    ok = ok && AddTextStyle(db, L"DlgFont8", L"Segoe UI", 9, 0, 0);
    ok = ok && AddTextStyle(db, L"DlgFontBold8", L"Segoe UI", 9, 0, 1);
    ok = ok && AddTextStyle(db, L"DlgTitleFont", L"Segoe UI", 12, 0, 1);

    // UIText entries used by native DirectoryListNew and cost controls.
    ok = ok && AddUiText(db, L"NewFolder", kMsiUi.new_folder_default);
    ok = ok && AddUiText(db, L"bytes", L"bytes");
    ok = ok && AddUiText(db, L"KB", L"KB");
    ok = ok && AddUiText(db, L"MB", L"MB");
    ok = ok && AddUiText(db, L"GB", L"GB");
    ok = ok && AddUiText(db, L"MenuAbsent", L"Unavailable");
    ok = ok && AddUiText(db, L"MenuLocal", L"Local");
    ok = ok && AddUiText(db, L"MenuAllLocal", L"Local");
    ok = ok && AddUiText(db, L"MenuAdvertise", L"On demand");
    ok = ok && AddUiText(db, L"MenuCD", L"CD");
    ok = ok && AddUiText(db, L"MenuAllCD", L"CD");
    ok = ok && AddUiText(db, L"MenuNetwork", L"Network");
    ok = ok && AddUiText(db, L"MenuAllNetwork", L"Network");
    ok = ok && AddUiText(db, L"SelLocalLocal", L"Installed locally");
    ok = ok && AddUiText(db, L"SelAbsentLocal", L"Will be installed locally");
    ok = ok && AddUiText(db, L"SelLocalAbsent", L"Will be removed");

    // Live progress descriptions for ProgressDlg.
    ok = ok && AddActionText(db, L"InstallFiles", kMsiUi.act_copy, L"[1]");
    ok = ok && AddActionText(db, L"RemoveExistingProducts", kMsiUi.act_remove_old, nullptr);
    ok = ok && AddActionText(db, L"CreateShortcuts", kMsiUi.act_shortcuts, nullptr);
    ok = ok && AddActionText(db, L"WriteRegistryValues", kMsiUi.act_registry, nullptr);
    ok = ok && AddActionText(db, L"RemoveFiles", kMsiUi.act_remove_files, L"[1]");
    ok = ok && AddActionText(db, L"RemoveShortcuts", kMsiUi.act_remove_files, nullptr);
    ok = ok && AddActionText(db, L"RemoveRegistryValues", kMsiUi.act_registry, nullptr);

    // Control attribute constants from the Windows Installer schema.
    constexpr int kVisible = 1;
    constexpr int kEnabled = 2;
    constexpr int kSunken = 4;
    constexpr int kIndirect = 8;
    constexpr int kTransparent = 65536;
    constexpr int kNoPrefix = 131072;
    constexpr int kProgress95 = 65536;
    constexpr int kIconAttrs = kVisible | 1048576 | 4194304;  // Visible | FixedSize | IconSize32
    constexpr int kTextAttrs = kVisible | kEnabled | kTransparent | kNoPrefix;
    constexpr int kBtnAttrs = kVisible | kEnabled;
    constexpr int kDirComboAttrs = kVisible | kEnabled | kIndirect | 65536 | 131072 | 262144;
    constexpr int kDirListAttrs = kVisible | kEnabled | kSunken | kIndirect;

    auto add_header = [&](wchar_t const* dlg, wchar_t const* heading) {
        std::wstring styled = TitleStyled(heading);
        bool h_ok = true;
        h_ok = h_ok && AddControl(db, dlg, L"Heading", L"Text", 20, 15, 272, 22, kTextAttrs, nullptr, styled.c_str(), nullptr);
        h_ok = h_ok && AddControl(db, dlg, L"AppIcon", L"Icon", 304, 12, 24, 24, kIconAttrs, nullptr, L"AppIconBin", nullptr);
        h_ok = h_ok && AddControl(db, dlg, L"TopLine", L"Line", 0, 48, 350, 1, kVisible, nullptr, nullptr, nullptr);
        h_ok = h_ok && AddControl(db, dlg, L"BottomLine", L"Line", 0, 162, 350, 1, kVisible, nullptr, nullptr, nullptr);
        return h_ok;
    };

    // 1. InstallDirDlg: choose installation folder (pre-filled with remembered or default path).
    ok = ok && AddDialog(db, L"InstallDirDlg", 350, 200, 3, kMsiUi.setup_title, L"FolderEdit", L"Install", L"Cancel");
    ok = ok && add_header(L"InstallDirDlg", kMsiUi.install_heading);
    ok = ok && AddControl(db, L"InstallDirDlg", L"FolderLabel", L"Text", 20, 68, 310, 14, kTextAttrs, nullptr, kMsiUi.folder_label, nullptr);
    ok = ok && AddControl(db, L"InstallDirDlg", L"FolderEdit", L"PathEdit", 20, 86, 244, 18, kVisible | kEnabled | kSunken, L"INSTALLDIR", nullptr, L"Browse");
    ok = ok && AddControl(db, L"InstallDirDlg", L"Browse", L"PushButton", 270, 86, 60, 18, kBtnAttrs, nullptr, kMsiUi.browse_btn, L"Install");
    ok = ok && AddControl(db, L"InstallDirDlg", L"Install", L"PushButton", 202, 172, 62, 18, kBtnAttrs, nullptr, kMsiUi.install_btn, L"Cancel");
    ok = ok && AddControl(db, L"InstallDirDlg", L"Cancel", L"PushButton", 270, 172, 60, 18, kBtnAttrs, nullptr, kMsiUi.cancel_btn, L"FolderEdit");
    ok = ok && AddControlEvent(db, L"InstallDirDlg", L"Browse", L"[_BrowseProperty]", L"INSTALLDIR", L"1", 1);
    ok = ok && AddControlEvent(db, L"InstallDirDlg", L"Browse", L"SpawnDialog", L"BrowseDlg", L"1", 2);
    ok = ok && AddControlEvent(db, L"InstallDirDlg", L"Install", L"SetTargetPath", L"INSTALLDIR", L"1", 1);
    ok = ok && AddControlEvent(db, L"InstallDirDlg", L"Install", L"EndDialog", L"Return", L"1", 2);
    ok = ok && AddControlEvent(db, L"InstallDirDlg", L"Cancel", L"SpawnDialog", L"CancelDlg", L"1", 1);

    // 2. BrowseDlg: native Windows Installer folder browser.
    ok = ok && AddDialog(db, L"BrowseDlg", 370, 246, 3, kMsiUi.browse_title, L"PathEdit", L"OK", L"Cancel");
    ok = ok && AddControl(db, L"BrowseDlg", L"LookInLabel", L"Text", 16, 15, 58, 14, kTextAttrs, nullptr, kMsiUi.look_in, nullptr);
    ok = ok && AddControl(db, L"BrowseDlg", L"DirectoryCombo", L"DirectoryCombo", 76, 12, 146, 80, kDirComboAttrs, L"_BrowseProperty", nullptr, L"Up");
    ok = ok && AddControl(db, L"BrowseDlg", L"Up", L"PushButton", 228, 12, 48, 18, kBtnAttrs, nullptr, kMsiUi.up_btn, L"NewFolder");
    ok = ok && AddControl(db, L"BrowseDlg", L"NewFolder", L"PushButton", 282, 12, 72, 18, kBtnAttrs, nullptr, kMsiUi.new_folder_btn, L"DirectoryList");
    ok = ok && AddControl(db, L"BrowseDlg", L"DirectoryList", L"DirectoryList", 16, 38, 338, 130, kDirListAttrs, L"_BrowseProperty", nullptr, L"PathEdit");
    ok = ok && AddControl(db, L"BrowseDlg", L"FolderLabel", L"Text", 16, 179, 58, 14, kTextAttrs, nullptr, kMsiUi.folder_name, nullptr);
    ok = ok && AddControl(db, L"BrowseDlg", L"PathEdit", L"PathEdit", 76, 176, 278, 18, kDirListAttrs, L"_BrowseProperty", nullptr, L"OK");
    ok = ok && AddControl(db, L"BrowseDlg", L"BottomLine", L"Line", 0, 206, 370, 1, kVisible, nullptr, nullptr, nullptr);
    ok = ok && AddControl(db, L"BrowseDlg", L"OK", L"PushButton", 226, 216, 60, 18, kBtnAttrs, nullptr, kMsiUi.ok_btn, L"Cancel");
    ok = ok && AddControl(db, L"BrowseDlg", L"Cancel", L"PushButton", 294, 216, 60, 18, kBtnAttrs, nullptr, kMsiUi.cancel_btn, L"DirectoryCombo");
    ok = ok && AddControlEvent(db, L"BrowseDlg", L"Up", L"DirectoryListUp", L"0", L"1", 1);
    ok = ok && AddControlEvent(db, L"BrowseDlg", L"NewFolder", L"DirectoryListNew", L"0", L"1", 1);
    ok = ok && AddControlEvent(db, L"BrowseDlg", L"OK", L"SetTargetPath", L"[_BrowseProperty]", L"1", 1);
    ok = ok && AddControlEvent(db, L"BrowseDlg", L"OK", L"EndDialog", L"Return", L"1", 2);
    ok = ok && AddControlEvent(db, L"BrowseDlg", L"Cancel", L"Reset", L"0", L"1", 1);
    ok = ok && AddControlEvent(db, L"BrowseDlg", L"Cancel", L"EndDialog", L"Return", L"1", 2);

    // 3. ProgressDlg: modeless native progress dialog during ExecuteAction.
    ok = ok && AddDialog(db, L"ProgressDlg", 350, 200, 1, kMsiUi.setup_title, L"Cancel", L"Cancel", L"Cancel");
    {
        std::wstring prog_inst = TitleStyled(kMsiUi.progress_install);
        std::wstring prog_rm = TitleStyled(kMsiUi.progress_remove);
        ok = ok && AddControl(db, L"ProgressDlg", L"HeadingInstall", L"Text", 20, 15, 272, 22, kTextAttrs, nullptr, prog_inst.c_str(), nullptr);
        ok = ok && AddControl(db, L"ProgressDlg", L"HeadingRemove", L"Text", 20, 15, 272, 22, kTextAttrs, nullptr, prog_rm.c_str(), nullptr);
    }
    ok = ok && AddControl(db, L"ProgressDlg", L"AppIcon", L"Icon", 304, 12, 24, 24, kIconAttrs, nullptr, L"AppIconBin", nullptr);
    ok = ok && AddControl(db, L"ProgressDlg", L"TopLine", L"Line", 0, 48, 350, 1, kVisible, nullptr, nullptr, nullptr);
    ok = ok && AddControl(db, L"ProgressDlg", L"ActionText", L"Text", 20, 72, 310, 16, kTextAttrs, nullptr, L"", nullptr);
    ok = ok && AddControl(db, L"ProgressDlg", L"ProgressBar", L"ProgressBar", 20, 94, 310, 14, kVisible | kProgress95, nullptr, nullptr, nullptr);
    ok = ok && AddControl(db, L"ProgressDlg", L"BottomLine", L"Line", 0, 162, 350, 1, kVisible, nullptr, nullptr, nullptr);
    ok = ok && AddControl(db, L"ProgressDlg", L"Cancel", L"PushButton", 270, 172, 60, 18, kBtnAttrs, nullptr, kMsiUi.cancel_btn, L"Cancel");
    ok = ok && AddControlCondition(db, L"ProgressDlg", L"HeadingInstall", L"Hide", L"REMOVE");
    ok = ok && AddControlCondition(db, L"ProgressDlg", L"HeadingRemove", L"Hide", L"NOT REMOVE");
    ok = ok && AddEventMapping(db, L"ProgressDlg", L"ActionText", L"ActionText", L"Text");
    ok = ok && AddEventMapping(db, L"ProgressDlg", L"ProgressBar", L"SetProgress", L"Progress");
    ok = ok && AddControlEvent(db, L"ProgressDlg", L"Cancel", L"SpawnDialog", L"CancelDlg", L"1", 1);

    // 4. MaintenanceDlg: shown if the exact same MSI version is already installed.
    ok = ok && AddDialog(db, L"MaintenanceDlg", 350, 200, 3, kMsiUi.setup_title, L"Close", L"Close", L"Close");
    ok = ok && add_header(L"MaintenanceDlg", L"[ProductName]");
    ok = ok && AddControl(db, L"MaintenanceDlg", L"BodyText", L"Text", 20, 68, 310, 18, kTextAttrs, nullptr, kMsiUi.already_installed, nullptr);
    ok = ok && AddControl(db, L"MaintenanceDlg", L"PathText", L"Text", 20, 92, 310, 28, kTextAttrs, nullptr, L"[INSTALLDIR]", nullptr);
    ok = ok && AddControl(db, L"MaintenanceDlg", L"Remove", L"PushButton", 202, 172, 62, 18, kBtnAttrs, nullptr, kMsiUi.remove_btn, L"Close");
    ok = ok && AddControl(db, L"MaintenanceDlg", L"Close", L"PushButton", 270, 172, 60, 18, kBtnAttrs, nullptr, kMsiUi.close_btn, L"Remove");
    ok = ok && AddControlEvent(db, L"MaintenanceDlg", L"Remove", L"[REMOVE]", L"ALL", L"1", 1);
    ok = ok && AddControlEvent(db, L"MaintenanceDlg", L"Remove", L"EndDialog", L"Return", L"1", 2);
    ok = ok && AddControlEvent(db, L"MaintenanceDlg", L"Close", L"[MAINT_CLOSE]", L"1", L"1", 1);
    ok = ok && AddControlEvent(db, L"MaintenanceDlg", L"Close", L"EndDialog", L"Return", L"1", 2);

    // 5. ExitDialog, UserExit, FatalError (standard MSI completion sequences -1, -2, -3).
    ok = ok && AddDialog(db, L"ExitDialog", 350, 200, 3, kMsiUi.setup_title, L"Finish", L"Finish", L"Finish");
    {
        std::wstring done_inst = TitleStyled(kMsiUi.done_install);
        std::wstring done_rm = TitleStyled(kMsiUi.done_remove);
        ok = ok && AddControl(db, L"ExitDialog", L"HeadingInstall", L"Text", 20, 15, 272, 22, kTextAttrs, nullptr, done_inst.c_str(), nullptr);
        ok = ok && AddControl(db, L"ExitDialog", L"HeadingRemove", L"Text", 20, 15, 272, 22, kTextAttrs, nullptr, done_rm.c_str(), nullptr);
    }
    ok = ok && AddControl(db, L"ExitDialog", L"AppIcon", L"Icon", 304, 12, 24, 24, kIconAttrs, nullptr, L"AppIconBin", nullptr);
    ok = ok && AddControl(db, L"ExitDialog", L"TopLine", L"Line", 0, 48, 350, 1, kVisible, nullptr, nullptr, nullptr);
    ok = ok && AddControl(db, L"ExitDialog", L"DonePath", L"Text", 20, 74, 310, 32, kTextAttrs, nullptr, L"[INSTALLDIR]", nullptr);
    ok = ok && AddControl(db, L"ExitDialog", L"BottomLine", L"Line", 0, 162, 350, 1, kVisible, nullptr, nullptr, nullptr);
    ok = ok && AddControl(db, L"ExitDialog", L"Finish", L"PushButton", 270, 172, 60, 18, kBtnAttrs, nullptr, kMsiUi.finish_btn, L"Finish");
    ok = ok && AddControlCondition(db, L"ExitDialog", L"HeadingInstall", L"Hide", L"REMOVE");
    ok = ok && AddControlCondition(db, L"ExitDialog", L"HeadingRemove", L"Hide", L"NOT REMOVE");
    ok = ok && AddControlCondition(db, L"ExitDialog", L"DonePath", L"Hide", L"REMOVE");
    ok = ok && AddControlEvent(db, L"ExitDialog", L"Finish", L"EndDialog", L"Return", L"1", 1);

    ok = ok && AddDialog(db, L"UserExit", 350, 200, 3, kMsiUi.setup_title, L"Finish", L"Finish", L"Finish");
    ok = ok && add_header(L"UserExit", kMsiUi.interrupted_heading);
    ok = ok && AddControl(db, L"UserExit", L"Finish", L"PushButton", 270, 172, 60, 18, kBtnAttrs, nullptr, kMsiUi.finish_btn, L"Finish");
    ok = ok && AddControlEvent(db, L"UserExit", L"Finish", L"EndDialog", L"Exit", L"1", 1);

    ok = ok && AddDialog(db, L"FatalError", 350, 200, 3, kMsiUi.setup_title, L"Finish", L"Finish", L"Finish");
    ok = ok && add_header(L"FatalError", kMsiUi.failed_heading);
    ok = ok && AddControl(db, L"FatalError", L"Finish", L"PushButton", 270, 172, 60, 18, kBtnAttrs, nullptr, kMsiUi.finish_btn, L"Finish");
    ok = ok && AddControlEvent(db, L"FatalError", L"Finish", L"EndDialog", L"Exit", L"1", 1);

    // 6. CancelDlg: modal cancel confirmation.
    ok = ok && AddDialog(db, L"CancelDlg", 260, 92, 3, kMsiUi.setup_title, L"No", L"No", L"No");
    ok = ok && AddControl(db, L"CancelDlg", L"Text", L"Text", 18, 18, 224, 30, kTextAttrs, nullptr, kMsiUi.cancel_confirm, nullptr);
    ok = ok && AddControl(db, L"CancelDlg", L"Yes", L"PushButton", 116, 62, 60, 18, kBtnAttrs, nullptr, kMsiUi.yes_btn, L"No");
    ok = ok && AddControl(db, L"CancelDlg", L"No", L"PushButton", 184, 62, 60, 18, kBtnAttrs, nullptr, kMsiUi.no_btn, L"Yes");
    ok = ok && AddControlEvent(db, L"CancelDlg", L"Yes", L"EndDialog", L"Exit", L"1", 1);
    ok = ok && AddControlEvent(db, L"CancelDlg", L"No", L"EndDialog", L"Return", L"1", 1);

    // 7. ErrorDlg: standard MSI error dialog (ErrorDialog property) so file
    // permission, lock, and path validation errors show actionable prompts.
    ok = ok && AddDialog(db, L"ErrorDlg", 280, 110, 65539, kMsiUi.setup_title, L"ErrorText", nullptr, nullptr);
    ok = ok && AddControl(db, L"ErrorDlg", L"ErrorText", L"Text", 18, 14, 244, 56, kTextAttrs, nullptr, L"", nullptr);
    struct ErrBtn {
        wchar_t const* id;
        wchar_t const* text;
        wchar_t const* arg;
    };
    ErrBtn const err_btns[] = {
        {L"Y", kMsiUi.yes_btn, L"ErrorYes"},
        {L"N", kMsiUi.no_btn, L"ErrorNo"},
        {L"O", kMsiUi.ok_btn, L"ErrorOk"},
        {L"C", kMsiUi.cancel_btn, L"ErrorCancel"},
        {L"R", kMsiUi.retry_btn, L"ErrorRetry"},
        {L"I", kMsiUi.ignore_btn, L"ErrorIgnore"},
        {L"A", kMsiUi.abort_btn, L"ErrorAbort"},
    };
    for (auto const& b : err_btns) {
        ok = ok && AddControl(db, L"ErrorDlg", b.id, L"PushButton", 100, 80, 56, 18, kBtnAttrs, nullptr, b.text, nullptr);
        ok = ok && AddControlEvent(db, L"ErrorDlg", b.id, L"EndDialog", b.arg, L"1", 1);
    }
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
    if (count != 5) {
        std::fwprintf(stderr, L"usage: msi_pack <output.msi> <app.cab> <app.ico> <staged_dir>\n");
        return 2;
    }
    wchar_t const* msi_path = arguments[1];
    wchar_t const* cab_path = arguments[2];
    wchar_t const* icon_path = arguments[3];
    std::wstring staged_dir(arguments[4]);
    while (!staged_dir.empty() && (staged_dir.back() == L'\\' || staged_dir.back() == L'/')) {
        staged_dir.pop_back();
    }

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
        L"CREATE TABLE `MsiFileHash` (`File_` CHAR(72) NOT NULL, `Options` SHORT NOT NULL, `HashPart1` LONG NOT NULL, `HashPart2` LONG NOT NULL, `HashPart3` LONG NOT NULL, `HashPart4` LONG NOT NULL PRIMARY KEY `File_`)",
        L"CREATE TABLE `Media` (`DiskId` SHORT NOT NULL, `LastSequence` LONG NOT NULL, `DiskPrompt` CHAR(64) LOCALIZABLE, `Cabinet` CHAR(255), `VolumeLabel` CHAR(32), `Source` CHAR(72) PRIMARY KEY `DiskId`)",
        L"CREATE TABLE `RemoveFile` (`FileKey` CHAR(72) NOT NULL, `Component_` CHAR(72) NOT NULL, `FileName` CHAR(255) LOCALIZABLE, `DirProperty` CHAR(72) NOT NULL, `InstallMode` SHORT NOT NULL PRIMARY KEY `FileKey`)",
        L"CREATE TABLE `Shortcut` (`Shortcut` CHAR(72) NOT NULL, `Directory_` CHAR(72) NOT NULL, `Name` CHAR(128) NOT NULL LOCALIZABLE, `Component_` CHAR(72) NOT NULL, `Target` CHAR(255) NOT NULL, `Arguments` CHAR(255), `Description` CHAR(255) LOCALIZABLE, `Hotkey` SHORT, `Icon_` CHAR(72), `IconIndex` SHORT, `ShowCmd` SHORT, `WkDir` CHAR(72) PRIMARY KEY `Shortcut`)",
        L"CREATE TABLE `Icon` (`Name` CHAR(72) NOT NULL, `Data` OBJECT NOT NULL PRIMARY KEY `Name`)",
        L"CREATE TABLE `Registry` (`Registry` CHAR(72) NOT NULL, `Root` SHORT NOT NULL, `Key` CHAR(255) NOT NULL LOCALIZABLE, `Name` CHAR(255) LOCALIZABLE, `Value` LONGCHAR LOCALIZABLE, `Component_` CHAR(72) NOT NULL PRIMARY KEY `Registry`)",
        L"CREATE TABLE `RemoveRegistry` (`RemoveRegistry` CHAR(72) NOT NULL, `Root` SHORT NOT NULL, `Key` CHAR(255) NOT NULL LOCALIZABLE, `Name` CHAR(255) LOCALIZABLE, `Component_` CHAR(72) NOT NULL PRIMARY KEY `RemoveRegistry`)",
        L"CREATE TABLE `AppSearch` (`Property` CHAR(72) NOT NULL, `Signature_` CHAR(72) NOT NULL PRIMARY KEY `Property`, `Signature_`)",
        L"CREATE TABLE `RegLocator` (`Signature_` CHAR(72) NOT NULL, `Root` SHORT NOT NULL, `Key` CHAR(255) NOT NULL, `Name` CHAR(255), `Type` SHORT PRIMARY KEY `Signature_`)",
        L"CREATE TABLE `Signature` (`Signature` CHAR(72) NOT NULL, `FileName` CHAR(255) NOT NULL, `MinVersion` CHAR(20), `MaxVersion` CHAR(20), `MinSize` LONG, `MaxSize` LONG, `MinDate` LONG, `MaxDate` LONG, `Languages` CHAR(255) PRIMARY KEY `Signature`)",
        L"CREATE TABLE `Binary` (`Name` CHAR(72) NOT NULL, `Data` OBJECT NOT NULL PRIMARY KEY `Name`)",
        L"CREATE TABLE `TextStyle` (`TextStyle` CHAR(72) NOT NULL, `FaceName` CHAR(32) NOT NULL, `Size` SHORT NOT NULL, `Color` LONG, `StyleBits` SHORT PRIMARY KEY `TextStyle`)",
        L"CREATE TABLE `UIText` (`Key` CHAR(72) NOT NULL, `Text` CHAR(255) LOCALIZABLE PRIMARY KEY `Key`)",
        L"CREATE TABLE `ActionText` (`Action` CHAR(72) NOT NULL, `Description` LONGCHAR LOCALIZABLE, `Template` LONGCHAR LOCALIZABLE PRIMARY KEY `Action`)",
        L"CREATE TABLE `Dialog` (`Dialog` CHAR(72) NOT NULL, `HCentering` SHORT NOT NULL, `VCentering` SHORT NOT NULL, `Width` SHORT NOT NULL, `Height` SHORT NOT NULL, `Attributes` LONG, `Title` CHAR(128) LOCALIZABLE, `Control_First` CHAR(50) NOT NULL, `Control_Default` CHAR(50), `Control_Cancel` CHAR(50) PRIMARY KEY `Dialog`)",
        L"CREATE TABLE `Control` (`Dialog_` CHAR(72) NOT NULL, `Control` CHAR(50) NOT NULL, `Type` CHAR(20) NOT NULL, `X` SHORT NOT NULL, `Y` SHORT NOT NULL, `Width` SHORT NOT NULL, `Height` SHORT NOT NULL, `Attributes` LONG, `Property` CHAR(50), `Text` LONGCHAR LOCALIZABLE, `Control_Next` CHAR(50), `Help` CHAR(50) LOCALIZABLE PRIMARY KEY `Dialog_`, `Control`)",
        L"CREATE TABLE `ControlEvent` (`Dialog_` CHAR(72) NOT NULL, `Control_` CHAR(50) NOT NULL, `Event` CHAR(50) NOT NULL, `Argument` CHAR(255) NOT NULL, `Condition` CHAR(255) NOT NULL, `Ordering` SHORT PRIMARY KEY `Dialog_`, `Control_`, `Event`, `Argument`, `Condition`)",
        L"CREATE TABLE `ControlCondition` (`Dialog_` CHAR(72) NOT NULL, `Control_` CHAR(50) NOT NULL, `Action` CHAR(50) NOT NULL, `Condition` CHAR(255) NOT NULL PRIMARY KEY `Dialog_`, `Control_`, `Action`, `Condition`)",
        L"CREATE TABLE `EventMapping` (`Dialog_` CHAR(72) NOT NULL, `Control_` CHAR(50) NOT NULL, `Event` CHAR(50) NOT NULL, `Attribute` CHAR(50) NOT NULL PRIMARY KEY `Dialog_`, `Control_`, `Event`)",
        L"CREATE TABLE `Error` (`Error` SHORT NOT NULL, `Message` LONGCHAR LOCALIZABLE PRIMARY KEY `Error`)",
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

    // 2. Properties (pure per-user without elevation; native directory picker UI
    // with ErrorDialog; fast install skips the System Restore point while keeping rollback).
    bool ok = true;
    ok = ok && PopulateErrorTable(db);
    ok = ok && PopulateUiTables(db, icon_path);
    ok = ok && AddProperty(db, L"ProductCode", kProductCode);
    ok = ok && AddProperty(db, L"ProductLanguage", L"1033");
    ok = ok && AddProperty(db, L"ProductName", kDisplayName);
    ok = ok && AddProperty(db, L"ProductVersion", kMsiVersion);
    ok = ok && AddProperty(db, L"Manufacturer", kPublisher);
    ok = ok && AddProperty(db, L"UpgradeCode", kUpgradeCode);
    ok = ok && AddProperty(db, L"DefaultUIFont", L"DlgFont8");
    ok = ok && AddProperty(db, L"ErrorDialog", L"ErrorDlg");
    ok = ok && AddProperty(db, L"MSIFASTINSTALL", L"1");
    ok = ok && AddProperty(db, L"ARPPRODUCTICON", L"AppIcon.ico");
    ok = ok && AddProperty(db, L"ARPNOMODIFY", L"1");
    ok = ok && AddProperty(db, L"ARPNOREPAIR", L"1");
    ok = ok && AddProperty(db, L"MSIRESTARTMANAGERCONTROL", L"Enable");
    ok = ok && AddProperty(db, L"SecureCustomProperties", L"OLDPRODUCTS;INSTALLDIR");

    // 2b. Remember previous install location from an earlier MSI or legacy setup.exe.
    constexpr int kRegLocatorType = 2 | (kIs64Bit ? 16 : 0);  // RawValue | optional 64-bit
    ok = ok && AddRegLocator(db, L"Sig_MsiInstallDir", 1, kInstallRegKey, L"InstallLocation", kRegLocatorType);
    ok = ok && AddRegLocator(db, L"Sig_LegacyInstallDir", 1, kLegacyUninstallKey, L"InstallLocation", kRegLocatorType);
    ok = ok && AddAppSearch(db, L"SAVED_MSI_DIR", L"Sig_MsiInstallDir");
    ok = ok && AddAppSearch(db, L"SAVED_LEGACY_DIR", L"Sig_LegacyInstallDir");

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

    // 6. Files, PE versions / file hashes, legacy single-exe cleanup, and Media.
    // Remove legacy single-exe uninstaller and its Settings > Apps entry on
    // install so upgrading from an older setup.exe leaves one clean MSI entry.
    ok = ok && AddRemoveFile(db, L"RmLegacyUninstaller", L"Comp_Root", L"UNINST~1.EXE|uninstall.exe", L"INSTALLDIR", 3);
    ok = ok && AddRemoveRegistry(db, L"RmLegacyUninstall", 1, kLegacyUninstallKey, L"-", L"Comp_Root");

    for (size_t i = 0; i < kMsiFileCount; ++i) {
        auto const& f = kMsiFiles[i];
        std::wstring full_path = staged_dir + L"\\" + f.rel_path;
        uint64_t disk_size = ReadFileSizeOnDisk(full_path, f.size);
        std::wstring version = ReadPeFileVersion(full_path);

        MSIHANDLE rec = MsiCreateRecord(8);
        MsiRecordSetStringW(rec, 1, f.id);
        MsiRecordSetStringW(rec, 2, f.component);
        MsiRecordSetStringW(rec, 3, f.msi_name);
        MsiRecordSetInteger(rec, 4, static_cast<int>(disk_size));
        if (!version.empty()) {
            MsiRecordSetStringW(rec, 5, version.c_str());
        }
        // 512 (Vital) | 16384 (Compressed inside CAB)
        MsiRecordSetInteger(rec, 7, 16896);
        MsiRecordSetInteger(rec, 8, static_cast<int>(i + 1));
        ok = ok && InsertRow(
            db,
            L"INSERT INTO `File` (`File`, `Component_`, `FileName`, `FileSize`, `Version`, `Language`, `Attributes`, `Sequence`) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            rec);
        MsiCloseHandle(rec);
        if (version.empty()) {
            ok = ok && AddFileHash(db, f.id, full_path);
        }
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
    // Keep the MSI strictly declarative (no native CustomAction DLLs; RemoveRegistry
    // above only clears the legacy single-exe Uninstall key and never touches
    // user-enabled login/autostart Run keys).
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

    // 9b. Declarative Type 51 property assignments (no native code execution):
    // restore remembered install directory when not overridden on the command line,
    // and record ARPINSTALLLOCATION for Settings > Apps.
    ok = ok && AddCustomAction(db, L"SetSavedMsiDir", 51, L"INSTALLDIR", L"[SAVED_MSI_DIR]");
    ok = ok && AddCustomAction(db, L"SetSavedLegacyDir", 51, L"INSTALLDIR", L"[SAVED_LEGACY_DIR]");
    ok = ok && AddCustomAction(db, L"SetARPInstallLocation", 51, L"ARPINSTALLLOCATION", L"[INSTALLDIR]");

    // 10. Standard execute and native directory-picker UI sequences.
    struct Seq {
        wchar_t const* action;
        wchar_t const* condition;
        int sequence;
    };
    constexpr Seq kExecSeq[] = {
        {L"FindRelatedProducts", nullptr, 25},
        {L"AppSearch", nullptr, 50},
        {L"SetSavedMsiDir", L"NOT INSTALLDIR AND SAVED_MSI_DIR", 55},
        {L"SetSavedLegacyDir", L"NOT Installed AND NOT INSTALLDIR AND SAVED_LEGACY_DIR", 60},
        {L"ValidateProductID", nullptr, 700},
        {L"CostInitialize", nullptr, 800},
        {L"FileCost", nullptr, 900},
        {L"CostFinalize", nullptr, 1000},
        {L"SetARPInstallLocation", nullptr, 1050},
        {L"InstallValidate", nullptr, 1400},
        {L"InstallInitialize", nullptr, 1500},
        {L"RemoveExistingProducts", nullptr, 1525},
        {L"ProcessComponents", nullptr, 1600},
        {L"UnpublishFeatures", nullptr, 1800},
        {L"UnpublishProduct", nullptr, 1900},
        {L"RemoveRegistryValues", nullptr, 2600},
        {L"RemoveShortcuts", nullptr, 3200},
        {L"RemoveFiles", nullptr, 3500},
        {L"RemoveFolders", nullptr, 3600},
        {L"CreateFolders", nullptr, 3700},
        {L"InstallFiles", nullptr, 4000},
        {L"CreateShortcuts", nullptr, 4500},
        {L"WriteRegistryValues", nullptr, 5000},
        {L"RegisterUser", nullptr, 6000},
        {L"RegisterProduct", nullptr, 6100},
        {L"PublishFeatures", nullptr, 6300},
        {L"PublishProduct", nullptr, 6400},
        {L"InstallFinalize", nullptr, 6600},
    };
    for (auto const& s : kExecSeq) {
        ok = ok && AddSequence(db, L"InstallExecuteSequence", s.action, s.condition, s.sequence);
    }
    constexpr Seq kUiSeq[] = {
        {L"FindRelatedProducts", nullptr, 25},
        {L"AppSearch", nullptr, 50},
        {L"SetSavedMsiDir", L"NOT INSTALLDIR AND SAVED_MSI_DIR", 55},
        {L"SetSavedLegacyDir", L"NOT Installed AND NOT INSTALLDIR AND SAVED_LEGACY_DIR", 60},
        {L"ValidateProductID", nullptr, 700},
        {L"CostInitialize", nullptr, 800},
        {L"FileCost", nullptr, 900},
        {L"CostFinalize", nullptr, 1000},
        {L"InstallDirDlg", L"NOT Installed", 1200},
        {L"MaintenanceDlg", L"Installed AND NOT REMOVE", 1201},
        {L"ProgressDlg", L"NOT MAINT_CLOSE", 1250},
        {L"ExecuteAction", L"NOT MAINT_CLOSE", 1300},
        {L"ExitDialog", L"NOT MAINT_CLOSE", -1},
        {L"UserExit", nullptr, -2},
        {L"FatalError", nullptr, -3},
    };
    for (auto const& s : kUiSeq) {
        ok = ok && AddSequence(db, L"InstallUISequence", s.action, s.condition, s.sequence);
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
