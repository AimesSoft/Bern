<div align="center">

<img src="Docs/Assets/logo/bern-logo.svg" width="128" alt="Bern 的標誌">

<h1>Bern</h1>

<p><b>真正的 Rust 原生跨平台 UI 框架——編譯為系統第一方原生控制項，而非自繪引擎或 WebView。</b></p>

<p>商業邏輯與宣告式 <code>ui!</code> 介面全用 Rust 撰寫——不捆綁瀏覽器核心，不用 GPU / Skia / Canvas 自繪仿製系統外觀，也不必為各平台手寫膠水程式碼。<br>
建置時直接編譯成各作業系統真正的第一方原生介面：SwiftUI、WinUI 3 / 系統 XAML、GTK 4、Qt 6 Quick 與 Jetpack Compose，涵蓋桌面、手機、平板、手錶與電視（需要時也可按需開啟 Web DOM/WASM 或可選 GPUI 後端）。<br>
基於型別化協定與命令架構：邏輯留在純 Rust，漏寫在編譯期報錯，自動產生應用程式 CLI 與 <code>SKILL.md</code>，且隨時可用 <code>bern eject</code> 匯出配好 Rust FFI 的獨立原生專案（無框架鎖定）。</p>

<p>
<img alt="macOS · SwiftUI" src="https://img.shields.io/badge/macOS-SwiftUI-0A84FF?style=for-the-badge&logo=apple&logoColor=white">
<img alt="iOS · SwiftUI" src="https://img.shields.io/badge/iOS-SwiftUI-0A84FF?style=for-the-badge&logo=apple&logoColor=white">
<img alt="watchOS · SwiftUI" src="https://img.shields.io/badge/watchOS-SwiftUI-0A84FF?style=for-the-badge&logo=apple&logoColor=white">
<img alt="tvOS · SwiftUI" src="https://img.shields.io/badge/tvOS-SwiftUI-0A84FF?style=for-the-badge&logo=apple&logoColor=white">
<img alt="Windows · WinUI 3 / XAML" src="https://img.shields.io/badge/Windows-WinUI%203%20%2F%20XAML-0078D4?style=for-the-badge&logo=windows11&logoColor=white">
<img alt="Linux · GTK 4" src="https://img.shields.io/badge/Linux-GTK%204-4A86CF?style=for-the-badge&logo=gtk&logoColor=white">
<img alt="Linux · Qt 6" src="https://img.shields.io/badge/Linux-Qt%206-41CD52?style=for-the-badge&logo=qt&logoColor=white">
<img alt="Android · Jetpack Compose" src="https://img.shields.io/badge/Android-Jetpack%20Compose-3DDC84?style=for-the-badge&logo=android&logoColor=white">
<img alt="Wear OS · Compose" src="https://img.shields.io/badge/Wear%20OS-Compose-3DDC84?style=for-the-badge&logo=wearos&logoColor=white">
<img alt="Desktop · GPUI" src="https://img.shields.io/badge/Desktop-GPUI-084CCF?style=for-the-badge&logo=zedindustries&logoColor=white">
<img alt="Web · WebAssembly" src="https://img.shields.io/badge/Web-WebAssembly-654FF0?style=for-the-badge&logo=webassembly&logoColor=white">
</p>

<p>
<a href="https://bern.aimes-soft.com"><img alt="官網" src="https://img.shields.io/badge/%E5%AE%98%E7%B6%B2-bern.aimes--soft.com-111827?style=flat-square"></a>
<img alt="真系統原生介面：非自繪 · 無 WebView" src="https://img.shields.io/badge/%E4%BB%8B%E9%9D%A2-%E7%9C%9F%E7%B3%BB%E7%B5%B1%E5%8E%9F%E7%94%9F%20%C2%B7%20%E9%9D%9E%E8%87%AA%E7%B9%AA%20%C2%B7%20%E7%84%A1%20WebView-111827?style=flat-square">
<a href="#匯出獨立原生專案無鎖定與-rust-ffi-範本"><img alt="無鎖定：bern eject" src="https://img.shields.io/badge/%E9%8E%96%E5%AE%9A-%E7%84%A1%20%C2%B7%20bern%20eject-10B981?style=flat-square"></a>
<img alt="記憶體約 40 MB" src="https://img.shields.io/badge/%E8%A8%98%E6%86%B6%E9%AB%94-%E7%B4%84%2040%20MB-0EA5E9?style=flat-square">
<img alt="Skills + CLI" src="https://img.shields.io/badge/AI-Skills%20%2B%20CLI-8B5CF6?style=flat-square">
<img alt="Rust 1.100" src="https://img.shields.io/badge/Rust-1.100-B7410E?style=flat-square&logo=rust&logoColor=white">
<a href="LICENSE"><img alt="授權：MIT" src="https://img.shields.io/badge/%E6%8E%88%E6%AC%8A-MIT-22C55E?style=flat-square"></a>
<img alt="狀態：早期預覽" src="https://img.shields.io/badge/%E7%8B%80%E6%85%8B-%E6%97%A9%E6%9C%9F%E9%A0%90%E8%A6%BD-F59E0B?style=flat-square">
</p>

<p>
<a href="README.md">English</a> ·
<a href="README.zh-CN.md">简体中文</a> ·
<b>繁體中文</b> ·
<a href="README.ja.md">日本語</a>
</p>

<p>
<a href="https://bern.aimes-soft.com">官網</a> ·
<a href="https://bern.aimes-soft.com/docs/zh-CN">線上文件</a> ·
<a href="#核心特色">核心特色</a> ·
<a href="#用-rust-怎麼撰寫軟體">用 Rust 怎麼撰寫軟體</a> ·
<a href="#為-ai-而建">為 AI 而建</a> ·
<a href="#匯出獨立原生專案無鎖定與-rust-ffi-範本">原生匯出 / FFI 範本</a> ·
<a href="#實測數據">實測數據</a> ·
<a href="#與其他跨平台框架比較">比較</a> ·
<a href="#快速開始">快速開始</a>
</p>

</div>

<br>

<table>
<tr>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/macos-zh.png" alt="展示應用程式在 macOS（SwiftUI）上"><br><sub><b>macOS</b> · SwiftUI</sub></td>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/windows-zh.png" alt="展示應用程式在 Windows（WinUI 3）上"><br><sub><b>Windows</b> · WinUI 3</sub></td>
</tr>
<tr>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/linux-en.png" alt="展示應用程式在 Linux（GTK 4 與 libadwaita）上"><br><sub><b>Linux</b> · GTK 4 + libadwaita</sub></td>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/web-zh.png" alt="展示應用程式在瀏覽器中"><br><sub><b>Web</b> · DOM + WebAssembly</sub></td>
</tr>
</table>

<table>
<tr>
<td width="25%" align="center"><img src="Docs/Assets/screenshots/ios-zh.png" width="175" alt="展示應用程式在 iPhone（iOS SwiftUI）上"><br><sub><b>iOS</b> · SwiftUI</sub></td>
<td width="25%" align="center"><img src="Docs/Assets/screenshots/android-zh.png" width="175" alt="展示應用程式在 Android（Jetpack Compose）上"><br><sub><b>Android</b> · Jetpack Compose</sub></td>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/gpui-zh.png" width="360" alt="原生控制項範例在 macOS GPUI 上"><br><sub><b>桌面端 · GPUI</b>（<code>ui = "gpui"</code>，搭配緊鄰 <code>NativeView</code>）</sub></td>
</tr>
</table>

<details>
<summary><b>更多裝置形態：</b>iPad、Android 平板、Apple TV、Android 電視、iPhone Duo、watchOS 與 Wear OS</summary>
<br>

<table>
<tr>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/ipad-zh.png" alt="展示應用程式在 iPad（iPadOS SwiftUI）上"><br><sub><b>iPad</b> · iPadOS SwiftUI</sub></td>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/android-tablet-zh.png" alt="展示應用程式在 Android 平板（Jetpack Compose）上"><br><sub><b>Android 平板</b> · Jetpack Compose</sub></td>
</tr>
<tr>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/tvos-zh.png" alt="展示應用程式在 Apple TV（tvOS SwiftUI）上"><br><sub><b>Apple TV</b> · tvOS SwiftUI</sub></td>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/android-tv-zh.png" alt="展示應用程式在 Android 電視（Jetpack Compose）上"><br><sub><b>Android 電視</b> · Jetpack Compose</sub></td>
</tr>
</table>

<table>
<tr>
<td width="40%" align="center"><img src="Docs/Assets/screenshots/iphone-duo-zh.png" width="235" alt="展示應用程式在 iPhone Duo（iOS SwiftUI）上"><br><sub><b>iPhone Duo</b> · SwiftUI</sub></td>
<td width="30%" align="center"><img src="Docs/Assets/screenshots/watchos-en.png" width="145" alt="手錶應用在 watchOS（SwiftUI）上"><br><sub><b>watchOS</b> · SwiftUI</sub></td>
<td width="30%" align="center"><img src="Docs/Assets/screenshots/wearos-zh.png" width="145" alt="手錶應用在 Wear OS（Compose）上"><br><sub><b>Wear OS</b> · Compose Material 3</sub></td>
</tr>
</table>

</details>

<p align="center"><sub>同一份 Rust 程式碼涵蓋桌面、手機、平板、電視、手錶與網頁。在系統原生目標上 Bern 直接產生作業系統原生控制項，不自行繪製任何像素，絕非自繪仿製；<br>當你明確需要統一 GPU 渲染時，也可顯式開啟 <code>ui = "gpui"</code>、Material 3 Expressive <code>ui = "gpui-md3e"</code> 或第三方 GPUI 視覺套件，無需重寫應用程式。</sub></p>

## 核心特色

> **「編譯成原生二進位檔」不等於「原生 UI」。** 如今不少跨平台框架雖然編譯為機器碼並主打「原生」，實質上卻是在 GPU、Skia 或 Canvas 畫布上自行繪製按鈕、捲軸與輸入框來模擬系統外觀。在系統原生目標上，Bern 完全不做自繪模擬，而是直接編譯為各平台第一方原生工具鏈——**SwiftUI**、**WinUI 3 / 系統 XAML**、**GTK 4**、**Qt 6 Quick** 與 **Jetpack Compose**，讓慣性捲動、輸入法組字、無障礙朗讀、系統材質與未來系統改版全部由作業系統原生提供。`bern eject` 就是最直接的證明：隨時可以匯出標準的 Xcode、Visual Studio、Gradle 或 Qt 6 CMake 專案，後續維護不再依賴 Bern CLI、編譯器或任何自繪渲染器。（若業務確實需要跨桌面統一 GPU 渲染，GPUI 始終作為顯式可選後端提供。）

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/why-zh-Hant-dark.svg">
<img alt="核心特色：編譯成真正的原生介面，用 Rust 產生 SwiftUI、WinUI 3 / 系統 XAML、GTK 4、Qt 6 Quick、Compose、GPUI 與 Web 程式碼，預設無 WebView，且隨時可用 bern eject 匯出配好 Rust FFI 的獨立原生專案；全 Rust 開發、邏輯與介面分離，協定定義狀態與命令、引擎純 Rust 可獨立單測、漏翻譯與漏入口編譯期報錯並自動產生 CLI 與 SKILL.md；輕到不像跨平台，macOS 記憶體 39 MB、0.4 秒出現視窗、應用程式套件 2.7 MB，Windows 35 MB、0.3 秒、4.2 MB，Web 189 KB" src="Docs/Assets/tables/why-zh-Hant-light.svg" width="100%">
</picture>

## 用 Rust 怎麼撰寫軟體

在 Bern 裡，從資料模型到各平台安裝套件全程只寫 Rust，不必手寫 Swift、C++ 或 Kotlin 膠水程式碼（只有在確實要呼叫某個平台特有控制項時，才可選用 `NativeView` 局部嵌入）。為了避開 Rust 寫 GUI 最常見的痛點——回呼與借用檢查衝突、非同步 IO 與介面執行緒糾纏、多端工程設定繁瑣——每個 Bern 應用程式都固定拆成三層：

```mermaid
flowchart LR
    subgraph app["你的應用程式（純 Rust）"]
        P["協定<br/>型別 · 狀態 · 命令"]
        U["介面宣告<br/>#[component] + ui!"]
        E["引擎<br/>一般 Rust"]
    end
    P --> C{{"bern build<br/>編譯器 + IR"}}
    U --> C
    C --> S["SwiftUI<br/>macOS · iOS · watchOS · tvOS"]
    C --> W["WinUI 3 / XAML<br/>Windows"]
    C --> G["GTK 4<br/>Linux"]
    C --> Q["Qt 6 Quick<br/>Linux"]
    C --> A["Jetpack Compose<br/>Android · Wear OS"]
    C --> P2["GPUI / GPUI MD3E<br/>macOS · Windows · Linux"]
    C --> B["DOM + WASM<br/>Web"]
    E <--> K[["命令目錄"]]
    K <--> N["原生介面"]
    K <--> L["應用程式 CLI"]
    K <--> JS["JS · bern.cli"]
    K <--> J["JSON 通道"]
    K --> SK["SKILL.md"]
```

1. **協定（Protocol）**：以 `#[bern::protocol]` 宣告資料結構、唯讀狀態快照，以及命令與查詢 trait。
2. **引擎（Engine）**：以最普通的 Rust 實作這些 trait。引擎看不到任何視窗、控制項或傳輸層，你可以照常使用 `tokio`、`reqwest`、`rusqlite` 等任意 Rust crate，並直接用 `cargo test` 撰寫單元測試。
3. **介面（Interface）**：在 `.rs` 檔案中撰寫帶 `#[component]` 與 `ui!` 的元件函式。介面只讀取狀態並派發型別化命令；編譯器在建置期將宣告讀入共用 IR，產生各平台自己的原生 UI 程式碼，並直接連結至你的 Rust 引擎。

### 專案結構

執行 `bern new tasks` 會產生標準 Cargo 工作區，根目錄的 `Bern.toml` 負責宣告語言、主題、隨附資源與目標平台：

```text
tasks/
├── Bern.toml           # 應用資訊、多語言、資源與目標平台設定
├── tasks-protocol/     # 1. 共用協定：值型別、唯讀狀態與命令簽章
├── tasks-core/         # 2. 商業引擎：純一般 Rust，零 UI 相依
└── tasks-ui/           # 3. 宣告式介面：#[component] + ui! + tr!
```

### 迷你軟體範例：待辦清單

**1 · 協定（`tasks-protocol/src/lib.rs`）**：值型別、唯讀狀態與型別化命令

```rust
#[bern::protocol(namespace = "tasks", version = 1)]
pub mod tasks {
    use bern::prelude::*;

    #[value]
    pub struct Task {
        pub id: i64,
        #[content]
        pub title: String,
        pub done: bool,
    }

    #[state]
    pub struct State {
        pub items: Vec<Task>,
        pub remaining: i64,
    }

    #[commands]
    pub trait Commands {
        /// 新增一筆待辦並回傳編號。
        #[errors("empty_title")]
        fn add(&mut self, title: String) -> Result<i64, CommandError>;

        /// 切換指定待辦的完成狀態。
        fn toggle(&mut self, id: i64) -> Result<(), CommandError>;
    }
}
```

**2 · 引擎（`tasks-core/src/lib.rs`）**：一般 Rust 商業邏輯，完全不碰 UI

```rust
use bern::CommandError;
use tasks_protocol::tasks::{self, State, Task};

pub struct TasksEngine {
    state: State,
    next_id: i64,
}

impl Default for TasksEngine {
    fn default() -> Self {
        Self { state: State { items: Vec::new(), remaining: 0 }, next_id: 0 }
    }
}

impl tasks::Commands for TasksEngine {
    fn add(&mut self, title: String) -> Result<i64, CommandError> {
        if title.trim().is_empty() {
            return Err(CommandError::new("empty_title", "title cannot be empty"));
        }
        self.next_id += 1;
        self.state.items.push(Task { id: self.next_id, title, done: false });
        self.state.remaining += 1;
        Ok(self.next_id)
    }

    fn toggle(&mut self, id: i64) -> Result<(), CommandError> {
        if let Some(task) = self.state.items.iter_mut().find(|t| t.id == id) {
            task.done = !task.done;
            self.state.remaining += if task.done { -1 } else { 1 };
        }
        Ok(())
    }
}

impl tasks::Engine for TasksEngine {
    fn state(&self) -> &State { &self.state }
}
```

**3 · 介面（`tasks-ui/src/lib.rs`）**：在 Rust 裡用 `ui!` 宣告介面、區域草稿與多語言文案

```rust
#[bern::session]
pub struct Draft {
    pub title: String,
    pub only_open: bool,
}

#[component]
pub fn tasks_view(app: tasks::Client, #[session] draft: Draft) -> impl View {
    ui! {
        Form {
            Section(title: tr! {
                "zh-Hant" => "待辦（剩餘 {n} 項）",
                "en" => "Tasks ({n} left)";
                n: app.remaining
            }) {
                Row(gap: 8) {
                    TextInput(
                        id: new_task,
                        label: tr! { "zh-Hant" => "新任務", "en" => "New task" },
                        value: draft.title,
                        prompt: tr! { "zh-Hant" => "寫點要做的事…", "en" => "Add a task…" },
                        submit: clear
                    ) => app.add(draft.title)
                    Button(
                        id: add,
                        label: tr! { "zh-Hant" => "新增", "en" => "Add" },
                        prominence: prominent,
                        clears: draft.title
                    ) => app.add(draft.title)
                }
                Switch(
                    id: only_open,
                    label: tr! { "zh-Hant" => "只看未完成", "en" => "Only open" },
                    value: draft.only_open
                )
                ForEach(items: app.items, key: id) |task| {
                    if !draft.only_open || !task.done {
                        Switch(
                            id: done,
                            label: task.title,
                            checked: task.done,
                            style: checkbox
                        ) => app.toggle(task.id)
                    }
                }
            }
        }
    }
}
```

### 檢查、執行與打包閉環

同一個 `bern` 工具貫通編譯期檢查、多端執行、發佈打包，並自動產出應用程式自己的 CLI：

```sh
bern check                          # 編譯期校驗型別、翻譯完整性與版面入口涵蓋
bern run                            # 直接執行本機原生介面（SwiftUI / WinUI 3 & XAML / Linux 預設 GTK 4）
bern run --target web_app           # 或同一份程式碼切到 Android、iOS、Qt 6（ui = "qt"）、GPUI / GPUI MD3E、Web
bern package                        # 打包各端 release 套件（.dmg / 安裝程式 / .deb / .apk / .ipa / Web）
bern eject --target macos           # 隨時匯出已配好 Rust FFI 的獨立原生 IDE 專案

# 因為每個介面操作都綁定了協定命令，編譯出來的應用天然附帶 CLI：
tasks ui inspect
tasks tasks add --title "發佈 v1.0"
```

更多完整的多頁應用程式見儲存庫範例：[控制項展示應用程式](examples/showcase)（全部標準控制項、引擎非同步搜尋、清單到詳細資料導覽、影片及帶關閉確認的設定視窗）、[計畫應用程式](examples/planner)（模組化應用、樣式覆寫、彈簧動效與 `Canvas`）、[圖案集](examples/gallery)（海報牆、比例時間軸、四檔自適應版面與檔案拖入）、[原生控制項範例](examples/native-controls)（六個後端緊鄰嵌入 `NativeView`）、[手錶端範例](examples/wearos)（手錶目標）與[動畫 SVG](examples/svg-animation)（純 Rust 向量動畫）。

## 為 AI 而建

正因為介面在編譯期受嚴格約束、所有互動又全數經由命令目錄派發，Bern 天生讓 AI 既寫不錯介面，也能直接操控執行中的應用程式。

### AI 寫程式：漏掉的，編譯器替它記著

AI 寫介面最常見的問題不是寫錯，而是寫漏：加了一個功能卻忘了在窄螢幕版面放入口，新增一段文案只寫了中文，順手掛一個回呼繞過命令。這些在別的框架裡要等到使用者發現，在 Bern 裡都過不了編譯。約束越嚴，AI 越不容易交出半成品：

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/ai-zh-Hant-dark.svg">
<img alt="AI 漏掉的五類問題與 Bern 的處理：少寫一種語言報 B102，某個版面缺功能入口報 B201，入口沒有登記到功能報 B202，入口只在條件分支裡報 B203，給按鈕掛任意程式碼則根本寫不出來" src="Docs/Assets/tables/ai-zh-Hant-light.svg" width="100%">
</picture>

錯誤訊息是給人看的，也是給 Agent 看的：編號、原因、位置都很明確，Agent 能自己改完再編譯。下面是展示應用程式的兩次真實輸出，第一次刻意刪掉一個英文翻譯，補上之後，第二次刪掉窄螢幕版面裡的「換片」選單：

```text
$ bern check
error[B102]: Missing translation
Missing language: en
Required languages: zh-Hans, en
  --> showcase-ui/src/pages.rs:13:31

$ bern check
error[B201]: Feature missing in adaptive layout
Contract: MediaFeature
Feature: Clip
compact: missing
  --> showcase-ui/src/media.rs:14:5
```

每次建置還會為每個目標輸出完整的功能涵蓋報告（`features.json`），哪些已涵蓋、哪些豁免、哪些只有人工保證，都分開列出。

### AI 使用應用程式：讀語意，不讀像素

啟用控制通道後，Bern 會從應用程式的命令目錄產生 `SKILL.md`。以下面的開關為例：Agent 在 `skills/showcase/SKILL.md` 查到 `ui set-bool` 的用法，再執行 `showcase ui inspect`，找出目前視窗中開關的名稱。把這個名稱傳給應用程式的 CLI，就能像使用者點按一樣切換開關，不需要截圖或座標。

```sh
$ showcase ui inspect                 # Agent 讀到的是語意，不是像素
[{ "target": "controls_page.sync", "role": "switch", "label": "同步", "value": "false", "enabled": true, … }, …]

$ showcase ui set-bool --target controls_page.sync --value true
$ showcase window screenshot --output shot.png

$ showcase window close --window settings#1
{ "outcome": "ConfirmationRequired", "message": "要儲存對顯示名稱的變更嗎？",
  "decisions": ["Save", "Discard", "Cancel"], "confirmation": "settings#1:c1", … }

$ showcase window confirm-close --window settings#1 --confirmation settings#1:c1 --decision Save
{ "outcome": "Rejected", "reason": "save_failed: invalid_name: a display name has 1 to 40 characters …" }
```

你也可以執行相同的指令，包括 `showcase showcase set-display-name --name Demo` 這類應用程式自訂的命令，或透過內建的 `window screenshot` 直接截取視窗畫面。請使用與應用程式一同建置的 CLI；從遠端操作時，透過 SSH 登入控制通道所在的主機，以擁有該端點的帳號執行。控制項遭停用、被對話框擋住或不存在時，CLI 會傳回明確的錯誤碼。

## 實測數據

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/measured-zh-Hant-dark.svg">
<img alt="實測數據：macOS（SwiftUI）啟動 0.41 秒、記憶體 39 MB、應用程式套件 2.7 MB；Windows（WinUI 3）0.32 秒、35 MB、應用程式目錄 4.2 MB；Web 全部資源 gzip 後 189 KB" src="Docs/Assets/tables/measured-zh-Hant-light.svg" width="100%">
</picture>

<details>
<summary>測量方法</summary>
<br>

- 對象：release 建置的展示應用程式（6 個頁面、主視窗與設定視窗、影片播放器），2026-10-11 測量，每項至少 3 次取中位數。
- macOS：Apple M4、16 GB 記憶體、macOS 27.0.1。記憶體為 `footprint` 的實體占用，即活動監視器「記憶體」欄位的口徑。
- Windows：Intel Core i5-13490F、32 GB 記憶體、Windows 11 25H2。記憶體為私人工作集，即工作管理員「記憶體」欄位的口徑。
- 啟動時間：從啟動行程到命令列讀到可見的原生視窗為止，包含引擎啟動與本機控制通道就緒。
- Windows 表中為 WinUI 3 前端（測量時系統中有 Windows App Runtime 1.8，現在按 2.x 建置）。沒有執行環境的系統上，同一個程式退回系統 XAML：啟動 0.54 秒，記憶體 19 MB。兩種情況都不需要 .NET 與 VC++ 執行環境，應用程式目錄只有執行檔與 400 KB 的啟動程式 DLL。

</details>

## 誰使用了 Bern

<table>
<tr>
<td width="50%" valign="top">
<a href="https://github.com/AimesSoft/RustSend"><img src="Docs/Assets/projects/rustsend.png" width="56" height="56" alt="RustSend"></a>
<h3><a href="https://github.com/AimesSoft/RustSend">RustSend</a></h3>
<p>相容 LocalSend 的區域網路檔案傳輸工具，支援檔案、資料夾與文字互傳。</p>
</td>
<td width="50%" valign="top">
<a href="https://github.com/zhaohuaxs/lambda"><img src="Docs/Assets/projects/lambda.png" width="56" height="56" alt="Lambda"></a>
<h3><a href="https://github.com/zhaohuaxs/lambda">Lambda</a></h3>
<p>內建 7-Zip 的 Windows / Android 壓縮檔管理器，支援加密壓縮、解壓縮與內容預覽。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="https://github.com/MCDFsteve/Enji"><img src="Docs/Assets/projects/enji.png" width="56" height="56" alt="Enji Music"></a>
<h3><a href="https://github.com/MCDFsteve/Enji">Enji Music</a></h3>
<p>網易雲音樂第三方用戶端，支援線上與本機音樂、同步歌詞及歌單管理。</p>
</td>
<td width="50%" valign="top">
<a href="https://github.com/AimesSoft/MisaRin2"><picture><source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/projects/misarin2-dark.png"><img src="Docs/Assets/projects/misarin2.png" width="56" height="56" alt="MisaRin2"></picture></a>
<h3><a href="https://github.com/AimesSoft/MisaRin2">MisaRin2</a></h3>
<p>跨平台 2D 賽璐璐插畫與繪圖工作室，支援原生 GPU 畫布、繪圖板壓感、圖層合成與 PSD/SAI2 格式。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="https://github.com/MCDFsteve/evihcra-bern"><img src="Docs/Assets/projects/evihcra.png" width="56" height="56" alt="不壓縮包 Evihcra"></a>
<h3><a href="https://github.com/MCDFsteve/evihcra-bern">不壓縮包 Evihcra</a></h3>
<p>Evihcra 的五端跨平台原生移植版（macOS、Windows、Linux、Android、iOS），把檔案「壓」得更大且可由常見解壓軟體還原，零改動重用上游 C/C++17 核心。</p>
</td>
<td width="50%" valign="top">
<a href="https://github.com/AimesSoft/Dlanor"><picture><source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/projects/dlanor-dark.png"><img src="Docs/Assets/projects/dlanor.png" width="56" height="56" alt="Dlanor"></picture></a>
<h3><a href="https://github.com/AimesSoft/Dlanor">Dlanor</a></h3>
<p>跨平台原生磁碟空間透視、工作列圓環監控與建置產物清理工具（macOS、Windows、Linux、Android），支援同心環、長條圖與樹狀圖檢視以及快照秒開。</p>
</td>
</tr>
</table>

## 更多能力與擴充

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/more-zh-Hant-dark.svg">
<img alt="更多能力：每個操作都是命令、編譯期就做檢查、商業邏輯留在 Rust、從第一天起就在地化、深淺色零設定、宣告式多視窗" src="Docs/Assets/tables/more-zh-Hant-light.svg" width="100%">
</picture>

<details>
<summary><b>還有：</b>完整標準控制項、預設骨架圖、樣式與動效、媒體與檔案、系統整合、模組化應用程式、<code>NativeView</code> 與可選 JS…</summary>
<br>

- **自適應版面與導覽**：`compact`、`medium`、`expanded`、`large` 四檔尺寸與 `watch`、`tv` 版面；型別化推入式導覽、`SplitView` 側邊欄、`Tabs` 與 `TabAccessory`、工具列、選單、`Grid`（含瀑布流）、`Stack`、`SplitPane`、`Accordion` 與編譯期功能契約。
- **完整原生控制項體系**：`Table`、`TreeView`、`Reorderable`、`BottomSheet`、`Refreshable`、`DatePicker`、`TimePicker`、`NumberInput`、`ColorPicker`、`ShortcutInput`、`Tooltip`、`Banner`、`Disclosure`、`Alert`、`EmptyState`、`Badge`、`Avatar`、`Text(selectable:)` 與行內 Markdown、動態可搜尋 `Picker(style: combobox)`、多檔案 `pick:` 與原生 `save:` 對話框。
- **預設骨架圖、樣式與動效**：`Query` 與 `skeleton: <bool>` 容器於編譯期直接從真實介面樹投影骨架圖（120 ms 防閃爍、錯峰輕浮進場、自動遵循減少動態效果）；`style!` 全域覆寫、彈簧動效與共享元素 Hero、純 Rust 動畫 `Svg`（零 WebView）、HDR `Image`、`Canvas` 自繪與比例軌道 `Rail`。
- **媒體、非同步查詢與檔案**：`Video` 串接各平台原生媒體堆疊或應用自備 `MediaKernel`，支援直讀 `players.<id>.<field>`；`Query` 訂閱管理載入、空狀態、失敗與重新整理；`Bern.toml` 隨附資源；跨本機路徑 / Android `content://` / Web `blob:` 統一的 `MediaSource`、系統開啟方式 `[[app.opens]]` 與記憶體供圖 `bern::files::serve`。
- **桌面與系統整合**：系統匣 `StatusItem`（單色 SVG 圖示與登入時啟動）、macOS `MenuBar`、浮層錨定工具窗、內建 `window.screenshot`、指標事件（`DoubleTap`、`ContextMenu`、`WheelUp`/`WheelDown`）、`Slider(hover:)` 與內嵌 `WebPage`。
- **擴充能力**：模組化應用程式（`bern new --module`）、緊鄰嵌入各平台原生程式碼的 `NativeView`（含強型別 props、`tr!` 檢查、強制 CLI 入口與 `Fallback`，見[緊鄰原生視圖](Docs/zh-CN/Topics/Native-Views.md)），以及按需啟用的行程內 JavaScript 與 `bern.cli` 黑白名單（見[JavaScript 與目標能力](Docs/zh-CN/Topics/JavaScript.md)）。

</details>

### 匯出獨立原生專案：無鎖定與 Rust FFI 範本

因為 Bern 在建置期產生的本來就是各平台自己的原生 UI 程式碼，你永遠不會被框架鎖定。隨時執行 `bern eject`，即可在不改動原 Bern 專案的前提下，匯出依元件與視窗拆好檔案、清除 `Do not edit` 標記的獨立標準 IDE 專案，直接交由原生流程繼續演進。

它同時也是一款**開箱即用的「原生介面呼叫 Rust」專案範本產生器**：即便你從第一天起就打算手寫 SwiftUI、Kotlin Compose、WinUI 3 / XAML C++、GTK、Qt 6 QML 或 Web 介面，用 `bern new` + `bern eject` 也能立刻拿到已搭好 Rust 核心、C ABI / FFI 橋接、狀態快照綁定與原生 IDE 建置腳本的全平台起步範本——省去手配 Xcode Run Script、Android NDK/JNI、Visual Studio MSBuild、CMake 或 WASM 橋接的繁瑣工作。

```sh
bern eject --target macos --out ./native-macos                   # 離線 Rust 後端原始碼 + Xcode 專案
bern eject --target ios --engine prebuilt --release --out ./ios  # 預編譯 XCFramework，無需安裝 Rust

# 匯出的 macOS 專案範例（Android Gradle / Visual Studio .sln / CMake / Cargo / Web ES 模組結構類似）：
# native-macos/
# ├── MyApp.xcodeproj/           # 已聯動 Build Rust Engine 階段（或直接嵌入 XCFramework）
# ├── Sources/{App,Models,Styles,Views,Windows,Native,Runtime}/
# └── rust/                      # 離線自包含的 Rust 工作區 + C FFI 橋接層
```

| 平台 | 獨立原生專案入口 | 已配好的 Rust FFI 交付（`--engine source` / `--engine prebuilt`） |
| --- | --- | --- |
| **macOS / iOS / tvOS / watchOS** | `<Product>.xcodeproj` + `.xcscheme` | `rust/` + Xcode `build-rust.sh` / `BernEngine.xcframework` |
| **Android / Wear OS** | Gradle 專案（`app/build.gradle.kts`） | `rust/` + Gradle NDK 任務 / `jniLibs/<abi>/libbern_app.so` |
| **Windows（WinUI 3 / XAML Islands）** | Visual Studio `.sln` + `.vcxproj` | `rust/` + MSBuild `build-rust.cmd` / `lib\<arch>\bern_app.lib` |
| **Linux（GTK 4）** | 獨立 Cargo 工作區 | 自包含 `Cargo.toml`（`--engine source`） |
| **Linux（Qt 6）** | 獨立 CMake + Qt 6 Quick / QML 專案（`CMakeLists.txt` + `qml/`） | `rust/` + CMake `scripts/build-rust.sh` / `lib/<arch>/libbern_app.a` |
| **桌面（GPUI / `ui = "gpui-md3e"`）** | 獨立 Cargo 工作區 | 自包含 `Cargo.toml`（`--engine source`） |
| **Web（DOM + WASM）** | 零打包器 `index.html` + ES 模組 | `rust/` + `build-wasm.{sh,cmd}` / 預編譯 `app.wasm` |

預設 `--engine source`（支援跨宿主系統匯出全平台專案）便於繼續同步開發 Rust 引擎與原生介面；`--engine prebuilt` 則直接預編譯並嵌入引擎二進位，讓接手的原生開發者**無需安裝 Rust 或 Bern** 即可直接開啟建置。詳見[匯出為獨立純原生專案](Docs/zh-CN/Topics/Eject.md)。

### 以 JavaScript 擴充：行程內 `bern.cli`

未啟用腳本的應用程式不會連結任何 JS 執行環境。當目標設定 `javascript = true` 後，每個 `bern::script::Context`（原生目標統一採行程內 Boa，Web 目標為瀏覽器 Worker）預設注入 `globalThis.bern.cli(...)`，直通應用程式命令目錄，並由 Rust 側黑白名單把關權限（預設 `CliPolicy::allow_all()`）：

```rust
let js = bern::script::Context::with_policy(
    bern::script::CliPolicy::allow_only(["media.*", "@queries", "state", "catalog"])
        .deny("media.bind")
        .with_label("example.plugin"),
)?;
js.eval(r#"await bern.cli("media seek --player-id main --position-ms 90000")"#).await?;
```

完整的呼叫形式、規則模式與動態攔截器見[JavaScript 與目標能力](Docs/zh-CN/Topics/JavaScript.md)。

## 支援的平台

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/platforms-zh-Hant-dark.svg">
<img alt="支援的平台：macOS、iOS / iPadOS、watchOS、tvOS、Windows、Linux（GTK 4 與 Qt 6）、Android（手機、平板、電視）、Wear OS、GPUI、Web 應用程式與 WebUI 均已可用；下一步是 flutter + macos 與 HarmonyOS" src="Docs/Assets/tables/platforms-zh-Hant-light.svg" width="100%">
</picture>

平台操作手冊：[macOS](Docs/zh-CN/Platforms/macOS.md) · [iOS](Docs/zh-CN/Platforms/iOS.md) · [watchOS](Docs/zh-CN/Platforms/watchOS.md) · [tvOS](Docs/zh-CN/Platforms/tvOS.md) · [Windows](Docs/zh-CN/Platforms/Windows.md) · [Linux](Docs/zh-CN/Platforms/Linux.md) · [Android 與 Wear OS](Docs/zh-CN/Platforms/Android.md) · [GPUI](Docs/zh-CN/Platforms/GPUI.md) · [Web 與 WebUI](Docs/zh-CN/Platforms/Web.md)。

未指定 UI 技術時採用平台的預設技術；預設技術無法使用時直接回報錯誤，不會悄悄換成另一套技術。

### 把 Bern 當作 GPUI 的 UI 框架

GPUI 提供高效能 GPU 繪製，但本身不帶標準控制項函式庫。在 macOS、Windows 或 Linux 目標裡加上 `ui = "gpui"`（Bern 自有 `bern-surface` 視覺體系）或 `ui = "gpui-md3e"`（基於 `gpui-kit-material` 與 `gpui-component` 的 **Material 3 Expressive** 桌面後端，內建 Material HCT `Spec2025` 動態取色、Rounded Material Symbols 與 `WindowSet(palette:)` 執行期覆寫），就能直接把 Bern 當作 GPUI 的宣告式 UI 框架使用：一份 `ui!` 開箱自帶全套桌面控制項、語意深淺色主題、彈簧動效、原生系統整合、媒體/`WebPage` 宿主、編譯期多語言與功能契約檢查，以及 Skills + CLI。預設 `ui = "gpui"` 零 Material 依賴，兩種變體共同沿用緊鄰宣告的 `NativeView(gpui: "...")` 並支援打包為 `.dmg` / `.zip` / `.deb` / `.tar.gz`；未來想切回系統原生控制項，或擴展到 iOS、Android、watchOS、Wear OS 與 Web，商業邏輯與宣告都不必重寫。詳見 [GPUI 平台手冊](Docs/zh-CN/Platforms/GPUI.md)。

### Windows 與 iOS 各有兩個前端

這兩個平台的系統跨度大，一個 UI 框架涵蓋不全，所以同一份宣告各產生兩個前端。預設兩個都編譯進同一個套件，應用啟動時依系統自動選擇，使用者和應用程式碼都不用管。

| 平台 | 前端 | `frontends` 裡的名稱 | 執行於 |
| --- | --- | --- | --- |
| Windows | WinUI 3 | `winui3` | 有 Windows App Runtime 2 的系統，Mica 背景與 Windows 11 外觀 |
| Windows | 系統 XAML，經 XAML Islands | `xaml-islands` | 其餘的 Windows 10 與 11，不需要安裝執行階段 |
| iOS | SwiftUI | `swiftui` | iOS 17 起，所有 Apple 目標共用這個前端 |
| iOS | SwiftUI 的 iOS 16 版 | `swiftui-16` | iOS 16，由同一份產生的程式碼改寫而成 |

只要一個前端時寫明：

```toml
[targets.windows]
frontends = ["winui3"]   # 沒有執行階段的系統上會提示安裝

[targets.ios]
frontends = ["swiftui"]  # 最低 iOS 17
```

iOS 兩個前端都保留時，寫 `packages = "separate"` 可以打成兩個 `.ipa`。選擇規則與 iOS 16 上的降級項詳見 [Windows](Docs/zh-CN/Platforms/Windows.md) 與 [iOS](Docs/zh-CN/Platforms/iOS.md) 平台手冊。

## 與其他跨平台框架比較

<p align="center">
<a href="https://github.com/zed-industries/zed/tree/main/crates/gpui"><img alt="GPUI" src="https://img.shields.io/badge/GPUI-084CCF?style=for-the-badge&logo=zedindustries&logoColor=white"></a>
<a href="https://dioxuslabs.com"><img alt="Dioxus" src="https://img.shields.io/badge/Dioxus-4A5568?style=for-the-badge"></a>
<a href="https://flutter.dev"><img alt="Flutter" src="https://img.shields.io/badge/Flutter-02569B?style=for-the-badge&logo=flutter&logoColor=white"></a>
<a href="https://reactnative.dev"><img alt="React Native" src="https://img.shields.io/badge/React%20Native-20232A?style=for-the-badge&logo=react&logoColor=61DAFB"></a>
<a href="https://uniapp.dcloud.net.cn"><img alt="uni-app" src="https://img.shields.io/badge/uni--app-4A5568?style=for-the-badge"></a>
<br>
<a href="https://nsh.dev"><img alt="NSH" src="https://img.shields.io/badge/NSH-0D9488?style=for-the-badge"></a>
<a href="https://exact.expo.dev"><img alt="Exact" src="https://img.shields.io/badge/Exact-4630EB?style=for-the-badge"></a>
<a href="https://www.electronjs.org"><img alt="Electron" src="https://img.shields.io/badge/Electron-47848F?style=for-the-badge&logo=electron&logoColor=white"></a>
<a href="https://tauri.app"><img alt="Tauri" src="https://img.shields.io/badge/Tauri-24C8D8?style=for-the-badge&logo=tauri&logoColor=white"></a>
<a href="https://avaloniaui.net"><img alt="Avalonia" src="https://img.shields.io/badge/Avalonia-8B44AC?style=for-the-badge&logo=avaloniaui&logoColor=white"></a>
<a href="https://www.qt.io"><img alt="Qt" src="https://img.shields.io/badge/Qt-41CD52?style=for-the-badge&logo=qt&logoColor=white"></a>
</p>

每個框架都在回答同一個問題：一份程式碼，怎樣變成各平台上的介面。回答不同，取捨也不同。以下依據各專案的官方文件整理；大小與記憶體隨版本與設定變化很大，這裡只比較結構上的差別，Bern 自己的數字見[實測數據](#實測數據)。

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/compare/routes-zh-Hant-dark.svg">
<img alt="四條技術路線：建置時產生原生介面程式碼（Bern）、執行時協調原生視圖（React Native、uni-app x、NSH、Exact）、自帶繪製引擎（Flutter、GPUI、Avalonia、Qt）、網頁技術（Electron、Tauri、Dioxus、uni-app）" src="Docs/Assets/compare/routes-zh-Hant-light.svg" width="100%">
</picture>

前兩條路線得到的是**真正的作業系統原生控制項**：外觀、無障礙、輸入法、字形渲染、捲動手感與深淺色全部由系統直接負責，代價是各平台控制項遵循各自系統規範而不完全相同。後兩條路線則是在 GPU / Skia / Canvas 上自行繪製控制項（即使產物是原生機器碼，介面本身仍屬於自繪而非系統原生）或隨應用程式攜帶瀏覽器核心——為了多端像素一致，必須自行追趕各平台的互動細節與系統改版。詳見[跨平台框架對比](Docs/zh-CN/Compare.md#什么是真原生系统原生控件-vs-自绘渲染引擎)。

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/compare/landscape-zh-Hant-dark.svg">
<img alt="介面來源與隨應用程式攜帶的執行環境：Bern 位於系統原生控制項、攜帶最少的一角" src="Docs/Assets/compare/landscape-zh-Hant-light.svg" width="100%">
</picture>

上圖依架構示意，不代表優劣：橫軸是介面元素來自系統控制項，還是框架自繪或網頁；縱軸是應用程式要隨身攜帶多少執行環境（瀏覽器核心、JS 引擎、繪製引擎、語言執行環境）。

### 技術路線

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/technology-zh-Hant-dark.svg">
<img alt="十二個框架的技術路線：寫介面與商業邏輯的語言、介面怎麼畫、隨應用程式攜帶什麼、授權" src="Docs/Assets/tables/technology-zh-Hant-light.svg" width="100%">
</picture>

### 平台與能力

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/capabilities-zh-Hant-dark.svg">
<img alt="平台與能力：各框架對 macOS、Windows、Linux、行動端、Web 的支援，以及原生外觀、Skills + CLI 與編譯期檢查；Bern 全平台支援且三項能力都具備" src="Docs/Assets/tables/capabilities-zh-Hant-light.svg" width="100%">
</picture>

- **行動端**：iOS / iPadOS 與 Android（並涵蓋 watchOS、Wear OS、tvOS 與 Android 電視）。React Native 的桌面版本由微軟維護，uni-app 另涵蓋小程式與鴻蒙；Bern 涵蓋的桌面、手機、平板、手錶與電視目標均已通過實機測試，並支援打包 `.ipa` 與 `.apk`。
- **原生外觀**：控制項就是平台自己的控制項，外觀、無障礙與輸入法由系統提供。Qt Widgets、uni-app x、NSH（`nsh/base` 無樣式基礎控制項與 Windows Direct2D 自繪）以及 Exact（Apple 與 Web 為原生，Android 主體自繪、Linux / Windows 全自繪）記為部分。
- **Skills + CLI**：Bern 從同一份命令目錄產生應用程式的領域命令 CLI 和 `SKILL.md`，使用者與 Agent 使用相同的指令。Exact 內建面向 AI 代理的確定性介面驅動介面（`tree` / `tap` / `screenshot` / `clock`），記為部分。其他框架可以透過無障礙介面，或 Playwright、Flutter Driver 等測試工具從外部自動化。
- **編譯期檢查**：翻譯缺漏、功能在某個版面沒有入口、入口沒有登記功能，都由編譯器直接報錯（見[為 AI 而建](#為-ai-而建)）。其他框架多藉助 lint、翻譯工具或測試發現這類問題。
- **成熟度**：Electron 與 Qt 非常成熟；Flutter、React Native、uni-app、Tauri 與 Avalonia 成熟；Dioxus 發展中；GPUI 支撐著 Zed 編輯器，通用元件仍在早期；NSH 持續公開發佈、仍在演進；Exact 處於 pre-1.0 實驗階段（每日變更）；Bern 是早期預覽。

### 效能與資源

介面層與邏輯層用什麼語言、怎樣執行，決定了執行時開銷的上限：原生編譯且沒有垃圾回收的語言最省，JIT 與位元組碼直譯的語言需要攜帶引擎、占用更多記憶體。

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/compare/languages-zh-Hant-dark.svg">
<img alt="前後端語言與執行方式：Bern 的介面層是各平台原生 UI 程式碼（Swift、C++、Rust），邏輯層是 Rust，同行程經 C ABI 呼叫，沒有垃圾回收" src="Docs/Assets/compare/languages-zh-Hant-light.svg" width="100%">
</picture>

同樣一個只顯示一行字的視窗，各框架的套件大小、啟動時間與記憶體差別很大。下圖在同一台 CI 虛擬機（GitHub 託管的 Apple M1）上實測：各框架用自己的工具建置 release 套件，測量時輪流啟動，每個 10 次取中位數。腳本在 [benchmarks/](benchmarks/) 中，可以在 Actions 裡重新執行 Benchmarks 工作流程。

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/compare/resources-zh-Hant-dark.svg">
<img alt="Hello World 的資源占用（11 框架同機實測）：Bern 套件 6.1 MB、啟動 0.46 秒、記憶體 19 MB；Exact 16 MB、0.58 秒、19 MB；NSH 21 MB、0.45 秒、19 MB；GPUI 4.3 MB、0.36 秒、27 MB；Electron 301 MB、1.22 秒、78 MB" src="Docs/Assets/compare/resources-zh-Hant-light.svg" width="100%">
</picture>

### 怎麼選

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/choose-zh-Hant-dark.svg">
<img alt="怎麼選：Electron、Tauri、Flutter、React Native、Avalonia、Qt、GPUI、Dioxus、uni-app、NSH、Exact 與 Bern 各自適合的情境與代價" src="Docs/Assets/tables/choose-zh-Hant-light.svg" width="100%">
</picture>

## 快速開始

需要 Rust 1.100（`rustup` 依 `rust-toolchain.toml` 自動安裝），以及所建置目標的工具鏈。先安裝建置工具 `bern`：

```sh
cargo binstall bern-cli
```

[cargo-binstall](https://github.com/cargo-bins/cargo-binstall) 從 [Releases](https://github.com/AimesSoft/Bern/releases) 下載編譯好的 `bern`，也可以自己到那裡下載；`cargo install bern-cli` 則從原始碼編譯。這樣安裝的 `bern` 建立的應用程式從 crates.io 取得同一版本的 Bern。要修改 Bern 本身，在複製下來的儲存庫裡用 `cargo install --path crates/bern-cli` 安裝 `bern`，它建立的應用程式從這份複製取得 Bern。

### 建立應用程式

在任意目錄中：

```sh
bern new my_app
cd my_app
bern run
```

新的應用程式是一個帶計數的視窗，協定、引擎與介面各一個 crate，六個目標都已在 `Bern.toml` 中宣告。`bern run` 建置本機的目標並啟動它：macOS 上是 SwiftUI，Windows 上是 WinUI 3 / 系統 XAML，Linux 上預設是 GTK 4（也可選 `ui = "qt"` 使用 Qt 6）；`bern run --target web_app` 在瀏覽器中開啟，`bern run --target ios` 安裝到正在執行的 iOS 模擬器，`bern run --target android` 安裝到以 USB 偵錯連接的 Android 手機（或模擬器）並啟動。目標宣告 `channels = ["ipc"]` 時，可在 `target/bern/<目標>/bin/` 找到應用程式 CLI，並在同層的 `skills/` 目錄找到 `SKILL.md`。

`bern doctor` 列出本機建置每個目標還缺什麼、怎麼安裝：

```text
$ bern doctor
bern 0.2.2 on macOS (aarch64)

[✓] Rust: rustc 1.100.1, cargo 1.100.1
[✓] macOS · SwiftUI: macOS SDK 26.5, Swift 6.3.2
[✓] iOS · SwiftUI: iOS simulator SDK 26.5, the aarch64-apple-ios-sim target
[-] Windows · WinUI 3: builds on Windows
[-] Linux · GTK 4: builds on Linux
[-] Linux · Qt 6: builds on Linux
[✓] Android · Compose: Android SDK, NDK 29.0.14206865, gradle-9.5.1, the aarch64-linux-android target
[✓] Web · WebAssembly: the wasm32-unknown-unknown target
```

<details>
<summary><b>各平台需要的工具</b></summary>
<br>

- **macOS**：Xcode 26 或更新版本。從 App Store 安裝後執行 `sudo xcode-select --switch /Applications/Xcode.app`。
- **iOS / iPadOS / tvOS / watchOS**：Xcode 對應的 Apple 平台 SDK 與 Rust 目標（`aarch64-apple-ios` / `aarch64-apple-ios-sim`、`aarch64-apple-tvos` / `aarch64-apple-tvos-sim`、`aarch64-apple-watchos` / `aarch64-apple-watchos-sim`）。`bern run` 可在模擬器除錯，`bern package` 產生可供實機安裝執行的 `.ipa`。
- **Windows**：Visual Studio 2022 或更新版本的「使用 C++ 的桌面開發」（只裝建置工具也可以），含 Windows 11 SDK；Rust 使用 MSVC 工具鏈。首次建置時以 Windows SDK 的 `cppwinrt` 產生 C++/WinRT 標頭檔，並把它們與執行階段預先編譯（每個設定約 2.4 GB，放在 `target` 中）；之後的建置只編譯應用程式自己的程式碼，新專案約 5 秒，展示應用程式約 9 秒。應用程式目錄只有執行檔、400 KB 的啟動程式 DLL 與資源，不需要 .NET，也不隨附 Windows App SDK。
- **Linux**：預設 GTK 後端（`ui = "gtk"`）需要 GTK 4.14 與 libadwaita 1.5 的開發套件，例如 `sudo apt install libgtk-4-dev libadwaita-1-dev libsoup-3.0-dev gstreamer1.0-libav`。僅在選用 Qt 6 後端（`ui = "qt"`）時，需要 CMake、Ninja、C++20 編譯器與 Qt 6.4+ Quick / QML 開發套件，例如 `sudo apt install cmake ninja-build g++ qt6-base-dev qt6-declarative-dev qt6-svg-dev qt6-wayland-dev qt6-multimedia-dev qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-layouts qml6-module-qtquick-templates qml6-module-qtquick-window`。
- **Android**：Android Studio（帶 SDK 與 NDK，在 SDK Manager 的 SDK Tools 中勾選 NDK）、Gradle 9.4 或更新版本，以及 `rustup target add aarch64-linux-android`。第一次建置時 Gradle 會下載 Android 外掛與 Compose 程式庫。
- **桌面端 GPUI（`ui = "gpui"` / `ui = "gpui-md3e"`）**：分別在對應系統原生建置：macOS 需 Xcode Command Line Tools（著色器於執行期編譯），Windows 需 Visual Studio C++ 建置工具 + Windows 11 SDK + `stable-msvc`，Linux 需 X11/Wayland、字型與圖形開發標頭檔（如 `libxkbcommon-dev libwayland-dev libxcb1-dev libfontconfig1-dev libfreetype6-dev libssl-dev`）。詳見 [GPUI 平台手冊](Docs/zh-CN/Platforms/GPUI.md)。
- **Web**：`rustup target add wasm32-unknown-unknown`。`web_app` 建置把引擎編譯為 WebAssembly 在頁面內執行；`web_ui` 建置讓頁面作為獨立引擎宿主的介面，`bern run` 啟動宿主並開啟它的位址。

</details>

### 發佈應用程式

```sh
bern package
```

以 release 建置本機能建置的目標，在 `target/bern/dist/` 中產生安裝套件：macOS 的 `.dmg`，Windows 的安裝程式（依目前使用者安裝，不需要系統管理員權限）與免安裝的 `.zip`，Linux 的 `.deb` 與 `.tar.gz`，Android 的 `.apk` 與上架用的 `.aab`，Web 的靜態網站壓縮檔。桌面和 WebUI 套件含有應用程式 CLI，啟用 IPC 時也包含 Skill。靜態 Web 套件只含網站檔案；Android CLI 在開發電腦上執行，不會包進 APK。簽署以環境變數設定，憑證不進儲存庫：`BERN_MACOS_SIGNING_IDENTITY` 與 `BERN_MACOS_NOTARY_PROFILE`（簽署並公證），`BERN_WINDOWS_CERTIFICATE`（憑證指紋或 `.pfx`），`BERN_ANDROID_KEYSTORE`、`BERN_ANDROID_KEYSTORE_PASSWORD` 與 `BERN_ANDROID_KEY_ALIAS`（發布金鑰）。沒有設定時照樣產生，並提示未簽署的後果。如果需要匯出已配好 Rust FFI 的獨立原生 IDE 專案，執行 `bern eject`（見[匯出獨立原生專案](#匯出獨立原生專案無鎖定與-rust-ffi-範本)）。

### 執行展示應用程式

Bern 儲存庫中的展示應用程式用到全部元件、兩個視窗與影片播放器。在儲存庫目錄中：

```sh
cd examples/showcase
bern run
```

### 從外部驅動執行中的應用程式

```sh
showcase ui inspect                                          # 列出已掛載的控制項
showcase ui select --target main_window.pages --option Controls
showcase ui set-bool --target controls_page.sync --value true
showcase showcase search-library --text mo                   # 引擎查詢
showcase window open --kind settings
showcase window list                                         # 視窗的實際狀態
showcase window screenshot --output shot.png                 # 截取視窗 PNG
ssh HOST /path/to/showcase state
```

目標的 `channels = ["ipc"]` 會啟用外部控制。Android 的 CLI 在開發電腦上執行，連線至 `bern run` 透過 `adb forward` 轉送的端點，而非在手機上執行。獨立 Web `app` 啟用 IPC 後，`bern run` 會啟動本機橋接程式，連線至已開啟的瀏覽器分頁；發佈的靜態網站套件不含本機 CLI 或 `SKILL.md`。

## 路線圖

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/roadmap-zh-Hant-dark.svg">
<img alt="路線圖：階段 1 到 4、階段 6 標準控制項體系與工具鏈、階段 7 樣式動效與模組化應用程式均已完成；階段 5 持續推進其他可選前端" src="Docs/Assets/tables/roadmap-zh-Hant-light.svg" width="100%">
</picture>

## 儲存庫結構

<details>
<summary>crate 與目錄</summary>
<br>

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/repository-zh-Hant-dark.svg">
<img alt="儲存庫結構：核心、執行環境、目標模組、入口與工具、範例與文件各自包含的 crate 與目錄" src="Docs/Assets/tables/repository-zh-Hant-light.svg" width="100%">
</picture>

</details>

## 開發

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

測試包含必須編譯失敗的宣告、各後端（含 `bern-backend-qt`）的程式碼產生校驗，並在安裝了相應工具包的環境中對產生的應用程式做型別檢查：以 Xcode 檢查 Swift 6，以開發套件檢查 GTK，以 CMake 與 Qt 6 開發套件檢查 Qt 6 Quick，在 Windows 上以 MSVC 編譯產生的兩套前端。Android 的 Kotlin 由 `bern build --target android` 經 Gradle 編譯。

## 文件

線上瀏覽可檢索文件：**[bern.aimes-soft.com/docs/zh-CN](https://bern.aimes-soft.com/docs/zh-CN)**，或在儲存庫中直接閱讀：

- **開發指南**：[快速上手](Docs/zh-CN/Guides/Quick-Start.md) · [協議與引擎](Docs/zh-CN/Guides/Protocol-and-Engine.md) · [佈局與導覽](Docs/zh-CN/Guides/Layouts-and-Navigation.md) · [在地化與樣式](Docs/zh-CN/Guides/Localization-and-Styling.md) · [視窗、資源與檔案](Docs/zh-CN/Guides/Windows-Resources-and-Files.md) · [應用 CLI 與 Skill](Docs/zh-CN/Guides/App-CLI-and-Skills.md)（簡體中文）
- **平台手冊**：[macOS](Docs/zh-CN/Platforms/macOS.md) · [iOS](Docs/zh-CN/Platforms/iOS.md) · [watchOS](Docs/zh-CN/Platforms/watchOS.md) · [tvOS](Docs/zh-CN/Platforms/tvOS.md) · [Windows](Docs/zh-CN/Platforms/Windows.md) · [Linux](Docs/zh-CN/Platforms/Linux.md) · [Android 與 Wear OS](Docs/zh-CN/Platforms/Android.md) · [GPUI](Docs/zh-CN/Platforms/GPUI.md) · [Web 與 WebUI](Docs/zh-CN/Platforms/Web.md)
- **專題擴充**：[匯出獨立純原生專案](Docs/zh-CN/Topics/Eject.md) · [緊鄰原生視圖](Docs/zh-CN/Topics/Native-Views.md) · [JavaScript 與 `bern.cli`](Docs/zh-CN/Topics/JavaScript.md) · [動畫 SVG](Docs/zh-CN/Topics/Animated-SVG.md) · [依模組編譯](Docs/zh-CN/Topics/Module-Builds.md) · [應用瀏覽器擴充](Docs/zh-CN/Topics/Web-Extensions.md)
- **介面參考與架構**：[文件目錄](Docs/zh-CN/README.md) · [架構總覽](Docs/zh-CN/Architecture.md) · [框架比較](Docs/zh-CN/Compare.md) · [目前元件用法](Docs/zh-CN/Reference/UI.md) · [完整屬性表](Docs/zh-CN/Reference/Component-Properties.md) · [平台能力與驗證範圍](Docs/zh-CN/Reference/Platforms.md) · [效能追蹤](Docs/zh-CN/Reference/Tracing.md)

設計與實作文件以簡體中文撰寫，另有[英文版](Docs/README.md)（[線上版](https://bern.aimes-soft.com/docs)）。

## 交流

歡迎加入 QQ 群 **961207150**（AimesSoft 交流群）討論。

## 授權

[MIT](LICENSE) © 2026 MCDFSteve

<div align="center">
<br>
<sub>Bern 仍處於早期開發階段，API 與宣告語法可能還會變動。</sub>
</div>
