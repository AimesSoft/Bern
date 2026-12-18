<div align="center">

<img src="Docs/Assets/logo/bern-logo.svg" width="128" alt="Bern のロゴ">

<h1>Bern</h1>

<p><b>本物の OS ネイティブ UI を生成する Rust クロスプラットフォームフレームワーク——自前描画でも WebView でもありません。</b></p>

<p>ビジネスロジックも宣言的な <code>ui!</code> 画面もすべて Rust で記述——ブラウザーの同梱も、GPU / Skia / Canvas による自前描画の擬似ネイティブも、プラットフォームごとの糊付けコードも不要です。<br>
ビルド時に各 OS の純正ファーストパーティ UI ツールキット（SwiftUI、WinUI 3 / システム XAML、GTK 4、Qt 6 Quick、Jetpack Compose）へ直接コンパイルし、デスクトップ・モバイル・タブレット・ウォッチ・テレビをカバーします（必要に応じて Web DOM/WASM やオプトインの GPUI バックエンドも選べます）。<br>
型付きプロトコルとコマンド設計により、ロジックは普通の Rust のまま保たれ、書き漏れはコンパイルエラーとなり、アプリ CLI と <code>SKILL.md</code> も自動で備わります。いつでも <code>bern eject</code> で Rust FFI 配線済みの独立ネイティブプロジェクトへ書き出せるため、ロックインもありません。</p>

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
<a href="https://bern.aimes-soft.com"><img alt="公式サイト" src="https://img.shields.io/badge/%E5%85%AC%E5%BC%8F%E3%82%B5%E3%82%A4%E3%83%88-bern.aimes--soft.com-111827?style=flat-square"></a>
<img alt="本物の OS ネイティブ UI：非自前描画 · WebView なし" src="https://img.shields.io/badge/UI-%E7%9C%9F%20OS%20%E3%83%8D%E3%82%A4%E3%83%86%E3%82%A3%E3%83%96%20%C2%B7%20%E9%9D%9E%E8%87%AA%E5%89%8D%E6%8F%8F%E7%94%BB%20%C2%B7%20WebView%20%E3%81%AA%E3%81%97-111827?style=flat-square">
<a href="#独立ネイティブプロジェクト書き出しロックインなしrust-ffi-雛形"><img alt="ロックインなし：bern eject" src="https://img.shields.io/badge/%E3%83%AD%E3%83%83%E3%82%AF%E3%82%A4%E3%83%B3-%E3%81%AA%E3%81%97%20%C2%B7%20bern%20eject-10B981?style=flat-square"></a>
<img alt="メモリ約 40 MB" src="https://img.shields.io/badge/%E3%83%A1%E3%83%A2%E3%83%AA-%E7%B4%84%2040%20MB-0EA5E9?style=flat-square">
<img alt="Skills + CLI" src="https://img.shields.io/badge/AI-Skills%20%2B%20CLI-8B5CF6?style=flat-square">
<img alt="Rust 1.100" src="https://img.shields.io/badge/Rust-1.100-B7410E?style=flat-square&logo=rust&logoColor=white">
<a href="LICENSE"><img alt="ライセンス：MIT" src="https://img.shields.io/badge/%E3%83%A9%E3%82%A4%E3%82%BB%E3%83%B3%E3%82%B9-MIT-22C55E?style=flat-square"></a>
<img alt="状態：早期プレビュー" src="https://img.shields.io/badge/%E7%8A%B6%E6%85%8B-%E6%97%A9%E6%9C%9F%E3%83%97%E3%83%AC%E3%83%93%E3%83%A5%E3%83%BC-F59E0B?style=flat-square">
</p>

<p>
<a href="README.md">English</a> ·
<a href="README.zh-CN.md">简体中文</a> ·
<a href="README.zh-Hant.md">繁體中文</a> ·
<b>日本語</b>
</p>

<p>
<a href="https://bern.aimes-soft.com">公式サイト</a> ·
<a href="https://bern.aimes-soft.com/docs">オンライン文書</a> ·
<a href="#bern-の特長">特長</a> ·
<a href="#rust-でアプリを書く流れ">Rust での開発</a> ·
<a href="#ai-のための設計">AI のための設計</a> ·
<a href="#独立ネイティブプロジェクト書き出しロックインなしrust-ffi-雛形">ネイティブ書き出し / FFI</a> ·
<a href="#実測値">実測値</a> ·
<a href="#他のフレームワークとの比較">比較</a> ·
<a href="#クイックスタート">クイックスタート</a>
</p>

</div>

<br>

<table>
<tr>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/macos-en.png" alt="macOS（SwiftUI）上のショーケース"><br><sub><b>macOS</b> · SwiftUI</sub></td>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/windows-en.png" alt="Windows（WinUI 3）上のショーケース"><br><sub><b>Windows</b> · WinUI 3</sub></td>
</tr>
<tr>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/linux-en.png" alt="Linux（GTK 4 と libadwaita）上のショーケース"><br><sub><b>Linux</b> · GTK 4 + libadwaita</sub></td>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/web-en.png" alt="ブラウザー上のショーケース"><br><sub><b>Web</b> · DOM + WebAssembly</sub></td>
</tr>
</table>

<table>
<tr>
<td width="25%" align="center"><img src="Docs/Assets/screenshots/ios-en.png" width="175" alt="iPhone（iOS SwiftUI）上のショーケース"><br><sub><b>iOS</b> · SwiftUI</sub></td>
<td width="25%" align="center"><img src="Docs/Assets/screenshots/android-en.png" width="175" alt="Android（Jetpack Compose）上のショーケース"><br><sub><b>Android</b> · Jetpack Compose</sub></td>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/gpui-zh.png" width="360" alt="macOS GPUI 上のネイティブコントロールデモ"><br><sub><b>デスクトップ · GPUI</b>（<code>ui = "gpui"</code> + 隣接 <code>NativeView</code>）</sub></td>
</tr>
</table>

<details>
<summary><b>その他のデバイス形態：</b>iPad、Android タブレット、Apple TV、Android TV、iPhone Duo、watchOS、Wear OS</summary>
<br>

<table>
<tr>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/ipad-en.png" alt="iPad（iPadOS SwiftUI）上のショーケース"><br><sub><b>iPad</b> · iPadOS SwiftUI</sub></td>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/android-tablet-en.png" alt="Android タブレット（Jetpack Compose）上のショーケース"><br><sub><b>Android タブレット</b> · Jetpack Compose</sub></td>
</tr>
<tr>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/tvos-en.png" alt="Apple TV（tvOS SwiftUI）上のショーケース"><br><sub><b>Apple TV</b> · tvOS SwiftUI</sub></td>
<td width="50%" align="center"><img src="Docs/Assets/screenshots/android-tv-en.png" alt="Android TV（Jetpack Compose）上のショーケース"><br><sub><b>Android TV</b> · Jetpack Compose</sub></td>
</tr>
</table>

<table>
<tr>
<td width="40%" align="center"><img src="Docs/Assets/screenshots/iphone-duo-en.png" width="235" alt="iPhone Duo（iOS SwiftUI）上のショーケース"><br><sub><b>iPhone Duo</b> · SwiftUI</sub></td>
<td width="30%" align="center"><img src="Docs/Assets/screenshots/watchos-en.png" width="145" alt="watchOS（SwiftUI）上のウォッチデモ"><br><sub><b>watchOS</b> · SwiftUI</sub></td>
<td width="30%" align="center"><img src="Docs/Assets/screenshots/wearos-zh.png" width="145" alt="Wear OS（Compose）上のウォッチデモ"><br><sub><b>Wear OS</b> · Compose Material 3</sub></td>
</tr>
</table>

</details>

<p align="center"><sub>ひとつの Rust コードベースでデスクトップ・モバイル・タブレット・テレビ・ウォッチ・Web へ。システム目標では本物の OS コントロールを生成し、自前のピクセルを一切描きません。<br>統一された GPU 描画を明示的に選びたいときだけ、<code>ui = "gpui"</code>、Material 3 Expressive の <code>ui = "gpui-md3e"</code>、または差し替え可能な GPUI UI キットへ書き換えなしで切り替えられます。</sub></p>

## Bern の特長

> **「ネイティブバイナリにコンパイルされること」と「ネイティブ UI」は別物です。** 近年「ネイティブ」を謳うクロスプラットフォームフレームワークの多くは、実態としては GPU・Skia・Canvas 上にボタンやスクロールバーを自前描画してシステム外観を模倣しています。システム目標において Bern は自前描画を一切行わず、各 OS 純正の **SwiftUI**、**WinUI 3 / システム XAML**、**GTK 4**、**Qt 6 Quick**、**Jetpack Compose** へ直接コンパイルします。慣性スクロール、IME 変換、スクリーンリーダー、システムマテリアル、将来の OS デザイン刷新まで OS からそのまま受け取れます。その最大の証明が `bern eject` です——いつでも標準の Xcode、Visual Studio、Gradle、Qt 6 CMake プロジェクトを書き出し、Bern CLI・コンパイラ・独自描画エンジンなしでそのまま保守できます（統一 GPU 描画が本当に必要な場合のために、GPUI も明示的なオプトインバックエンドとして用意しています）。

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/why-ja-dark.svg">
<img alt="Bern の特長：本物のネイティブ UI へコンパイルし、Rust から SwiftUI、WinUI 3 / システム XAML、GTK 4、Qt 6 Quick、Compose、GPUI、Web のコードを生成、既定で WebView なし、さらに bern eject でロックインなし。すべて Rust でロジックと UI を分離し、普通の Rust エンジン、コンパイル時の漏れ検査、アプリ CLI と SKILL.md が自動で付属。クロスプラットフォームとは思えない軽さで、macOS は 39 MB・0.4 秒・2.7 MB、Windows は 35 MB・0.3 秒・4.2 MB、Web は 189 KB" src="Docs/Assets/tables/why-ja-light.svg" width="100%">
</picture>

## Rust でアプリを書く流れ

Bern では、データモデルから各プラットフォームの配布パッケージまで一貫して Rust だけで書きます。プラットフォーム固有のコントロールが必要な場面で `NativeView` を使う場合を除き、Swift・C++・Kotlin の糊付けコードを手書きする必要はありません。Rust での GUI 開発でよくある悩み（コールバックと借用チェッカーの衝突、UI スレッドと非同期 I/O の絡み合い、プラットフォーム別のビルド構成）を避けるため、すべての Bern アプリは明確な 3 層に分かれています。

```mermaid
flowchart LR
    subgraph app["あなたのアプリ（100% Rust）"]
        P["プロトコル<br/>型 · 状態 · コマンド"]
        U["UI 宣言<br/>#[component] + ui!"]
        E["エンジン<br/>普通の Rust"]
    end
    P --> C{{"bern build<br/>コンパイラー + IR"}}
    U --> C
    C --> S["SwiftUI<br/>macOS · iOS · watchOS · tvOS"]
    C --> W["WinUI 3 / XAML<br/>Windows"]
    C --> G["GTK 4<br/>Linux"]
    C --> Q["Qt 6 Quick<br/>Linux"]
    C --> A["Jetpack Compose<br/>Android · Wear OS"]
    C --> P2["GPUI / GPUI MD3E<br/>macOS · Windows · Linux"]
    C --> B["DOM + WASM<br/>Web"]
    E <--> K[["コマンドカタログ"]]
    K <--> N["ネイティブ UI"]
    K <--> L["アプリ CLI"]
    K <--> JS["JS · bern.cli"]
    K <--> J["JSON チャネル"]
    K --> SK["SKILL.md"]
```

1. **プロトコル（Protocol）**：`#[bern::protocol]` で値の型、読み取り専用の状態、コマンドとクエリのトレイトを宣言します。
2. **エンジン（Engine）**：それらのトレイトを普通の Rust で実装します。ウィンドウもコントロールも通信路も知らないため、`tokio`・`reqwest`・`rusqlite` など任意の Rust クレートをそのまま使え、通常の `cargo test` で単体テストできます。
3. **インターフェース（Interface）**：`.rs` ファイル内に `#[component]` と `ui!` で画面を宣言します。画面は状態を読み取り型付きコマンドを送るだけ。コンパイラーが共通 IR を経て各プラットフォーム自身のネイティブ UI コードを生成し、Rust エンジンへ直接リンクします。

### プロジェクト構成

`bern new tasks` を実行すると標準的な Cargo ワークスペースが生成され、ルートの `Bern.toml` で言語・テーマ・同梱リソース・ターゲットを宣言します。

```text
tasks/
├── Bern.toml           # アプリ情報、言語、リソース、ビルドターゲット
├── tasks-protocol/     # 1. 共通プロトコル：型、読み取り専用状態、コマンド
├── tasks-core/         # 2. 業務エンジン：普通の Rust（UI 非依存）
└── tasks-ui/           # 3. 宣言的 UI：#[component] + ui! + tr!
```

### ミニアプリ例：タスク管理

**1 · プロトコル（`tasks-protocol/src/lib.rs`）**：値の型、読み取り専用状態、型付きコマンド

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
        /// タスクを追加して ID を返す。
        #[errors("empty_title")]
        fn add(&mut self, title: String) -> Result<i64, CommandError>;

        /// タスクの完了状態を切り替える。
        fn toggle(&mut self, id: i64) -> Result<(), CommandError>;
    }
}
```

**2 · エンジン（`tasks-core/src/lib.rs`）**：UI に依存しない普通の Rust ロジック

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

**3 · インターフェース（`tasks-ui/src/lib.rs`）**：Rust 内の宣言的 `ui!`、ローカル下書き、インライン多言語対応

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
                "ja" => "タスク（残り {n} 件）",
                "en" => "Tasks ({n} left)";
                n: app.remaining
            }) {
                Row(gap: 8) {
                    TextInput(
                        id: new_task,
                        label: tr! { "ja" => "新しいタスク", "en" => "New task" },
                        value: draft.title,
                        prompt: tr! { "ja" => "やることを入力…", "en" => "Add a task…" },
                        submit: clear
                    ) => app.add(draft.title)
                    Button(
                        id: add,
                        label: tr! { "ja" => "追加", "en" => "Add" },
                        prominence: prominent,
                        clears: draft.title
                    ) => app.add(draft.title)
                }
                Switch(
                    id: only_open,
                    label: tr! { "ja" => "未完了のみ表示", "en" => "Only open" },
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

### チェック・実行・配布の流れ

ひとつの `bern` ツールでコンパイル時検査、各環境での実行、リリース配布、さらに自動生成されたアプリ CLI まで完結します。

```sh
bern check                          # 型・翻訳漏れ・レイアウト入口の網羅性を検査
bern run                            # この OS のネイティブ UI を起動（SwiftUI / WinUI 3 & XAML / Linux 既定の GTK 4）
bern run --target web_app           # 同じ Rust コードで Android / iOS / Qt 6（ui = "qt"）/ GPUI / GPUI MD3E / Web へ
bern package                        # 各ターゲットの配布パッケージ（.dmg / インストーラー / .deb / .apk / .ipa / Web）
bern eject --target macos           # Rust FFI 配線済みの独立ネイティブ IDE プロジェクトへ書き出し

# 全操作がプロトコルコマンドのため、ビルドされたアプリはそのまま CLI も備えます：
tasks ui inspect
tasks tasks add --title "v1.0 をリリース"
```

より本格的な複数ページアプリの例はリポジトリ内のサンプルを参照してください：[ショーケース](examples/showcase)（全コントロール、非同期検索クエリ、リストから詳細への遷移、動画、閉じる確認付き設定ウィンドウ）、[プランナー](examples/planner)（モジュール化、スタイル上書き、モーション、`Canvas`）、[パターン集](examples/gallery)（ポスターウォール、比率タイムライン、4 段階レイアウト、動画ドロップ）、[ネイティブコントロール](examples/native-controls)（6 バックエンドの隣接 `NativeView`）、[ウォッチデモ](examples/wearos)（ウォッチターゲット）、[アニメーション SVG](examples/svg-animation)（純 Rust ベクターアニメーション）。

## AI のための設計

すべての UI 宣言がコンパイル時に検査され、すべての操作がコマンドカタログを経由する設計だからこそ、Bern は AI がコードを書く場面でもアプリを使う場面でも確実な結果を引き出します。

### コードを書く：AI が忘れたことは、コンパイラーが覚えている

AI が UI を書くときに多い問題は、書き間違いより書き漏れです。機能を足したのに狭い画面のレイアウトに入口を置き忘れる、新しい文言を一つの言語でしか書かない、コマンドを迂回してコールバックをぶら下げる。ほかのフレームワークではユーザーが見つけるまで残りますが、Bern ではどれもコンパイルを通りません。制約が厳しいほど、AI は中途半端な仕事を渡しにくくなります。

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/ai-ja-dark.svg">
<img alt="AI が漏らす 5 つのことと Bern の扱い：翻訳の不足は B102、あるレイアウトに機能の入口がないと B201、入口が機能に未登録なら B202、入口が条件分岐の中だけなら B203、ボタンへの任意のコードはそもそも書けない" src="Docs/Assets/tables/ai-ja-light.svg" width="100%">
</picture>

エラーは人のためでもあり、エージェントのためでもあります。番号、理由、位置がはっきりしているので、エージェントは自分で直して再ビルドできます。以下はショーケースで実際に出た 2 回分の出力です。1 回目は英語の翻訳を一つ消し、それを戻してから、2 回目は狭いレイアウトの「Change Clip」メニューを消しました。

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

ビルドのたびに、ターゲットごとの機能カバレッジの完全なレポート（`features.json`）も出力され、カバー済み、免除、人による保証のみが分けて記載されます。

### アプリを使う：ピクセルではなく意味を読む

制御チャネルを有効にすると、Bern はアプリのコマンドカタログから `SKILL.md` を生成します。たとえば下のスイッチを切り替えるには、エージェントは `skills/showcase/SKILL.md` で `ui set-bool` の引数を調べ、`showcase ui inspect` でウィンドウ内のスイッチの名前を取得します。その名前をアプリの CLI に渡すと、クリックしたときと同じコードが動きます。スクリーンショットや座標は不要です。

```sh
$ showcase ui inspect                 # エージェントが読むのはピクセルではなく意味
[{ "target": "controls_page.sync", "role": "switch", "label": "Sync", "value": "false", "enabled": true, … }, …]

$ showcase ui set-bool --target controls_page.sync --value true
$ showcase window screenshot --output shot.png

$ showcase window close --window settings#1
{ "outcome": "ConfirmationRequired", "message": "Do you want to save the display name?",
  "decisions": ["Save", "Discard", "Cancel"], "confirmation": "settings#1:c1", … }

$ showcase window confirm-close --window settings#1 --confirmation settings#1:c1 --decision Save
{ "outcome": "Rejected", "reason": "save_failed: invalid_name: a display name has 1 to 40 characters …" }
```

`showcase showcase set-display-name --name Demo` のようなアプリ固有のコマンドや、組み込みのウィンドウ撮影（`window screenshot`）も含め、人も同じコマンドを実行できます。CLI はアプリと同じビルドのものを使います。リモートからは制御チャネルのあるマシンに SSH で接続し、接続先を所有するアカウントで実行します。コントロールが無効、ダイアログで操作できない、対象が存在しないといった場合、CLI はエラーコードを返します。

## 実測値

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/measured-ja-dark.svg">
<img alt="実測値：macOS（SwiftUI）は起動 0.41 秒、メモリ 39 MB、アプリバンドル 2.7 MB。Windows（WinUI 3）は 0.32 秒、35 MB、アプリフォルダー 4.2 MB。Web は全アセットを gzip して 189 KB" src="Docs/Assets/tables/measured-ja-light.svg" width="100%">
</picture>

<details>
<summary>測定方法</summary>
<br>

- 対象：release ビルドのショーケース（6 ページ、メインと設定のウィンドウ、ビデオプレーヤー）。2026-10-11 に測定し、各項目 3 回以上の中央値。
- macOS：Apple M4、メモリ 16 GB、macOS 27.0.1。メモリは `footprint` の物理フットプリントで、アクティビティモニタの「メモリ」列と同じ指標。
- Windows：Intel Core i5-13490F、メモリ 32 GB、Windows 11 25H2。メモリはプライベートワーキングセットで、タスクマネージャーの「メモリ」列と同じ指標。
- 起動時間：プロセスの起動から、コマンドラインが表示中のネイティブウィンドウを読めるまで。エンジンの起動とローカル制御チャネルの準備を含みます。
- Windows の値は WinUI 3 フロントエンド（測定時はシステムに Windows App Runtime 1.8。現在は 2.x でビルド）。ランタイムがないシステムでは、同じプログラムがシステムの XAML にフォールバックし、起動 0.54 秒、メモリ 19 MB です。どちらも .NET と VC++ ランタイムは不要で、アプリフォルダーには実行ファイルと 400 KB のブートストラップ DLL だけがあります。

</details>

## Bern を使っているアプリ

<table>
<tr>
<td width="50%" valign="top">
<a href="https://github.com/AimesSoft/RustSend"><img src="Docs/Assets/projects/rustsend.png" width="56" height="56" alt="RustSend"></a>
<h3><a href="https://github.com/AimesSoft/RustSend">RustSend</a></h3>
<p>LocalSend と互換性のある LAN ファイル転送ツール。ファイル、フォルダー、テキストをデバイス間で送受信できます。</p>
</td>
<td width="50%" valign="top">
<a href="https://github.com/zhaohuaxs/lambda"><img src="Docs/Assets/projects/lambda.png" width="56" height="56" alt="Lambda"></a>
<h3><a href="https://github.com/zhaohuaxs/lambda">Lambda</a></h3>
<p>7-Zip を内蔵した Windows / Android 向けアーカイブマネージャー。暗号化圧縮、展開、内容のプレビューに対応。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="https://github.com/MCDFsteve/Enji"><img src="Docs/Assets/projects/enji.png" width="56" height="56" alt="Enji Music"></a>
<h3><a href="https://github.com/MCDFsteve/Enji">Enji Music</a></h3>
<p>NetEase Cloud Music の非公式クライアント。オンライン・ローカル再生、同期歌詞、プレイリスト管理に対応。</p>
</td>
<td width="50%" valign="top">
<a href="https://github.com/AimesSoft/MisaRin2"><picture><source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/projects/misarin2-dark.png"><img src="Docs/Assets/projects/misarin2.png" width="56" height="56" alt="MisaRin2"></picture></a>
<h3><a href="https://github.com/AimesSoft/MisaRin2">MisaRin2</a></h3>
<p>クロスプラットフォーム対応の 2D セル画・イラスト制作スタジオ。ネイティブ GPU キャンバス、ペンタブ筆圧、レイヤー合成、PSD/SAI2 に対応。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="https://github.com/MCDFsteve/evihcra-bern"><img src="Docs/Assets/projects/evihcra.png" width="56" height="56" alt="Evihcra"></a>
<h3><a href="https://github.com/MCDFsteve/evihcra-bern">Evihcra</a></h3>
<p>標準ツールで展開可能なままファイルを大きく“逆圧縮”する Evihcra の 5 プラットフォーム対応ネイティブ移植版（macOS / Windows / Linux / Android / iOS）。上流の C/C++17 コアを無改変で再利用しています。</p>
</td>
<td width="50%" valign="top">
<a href="https://github.com/AimesSoft/Dlanor"><picture><source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/projects/dlanor-dark.png"><img src="Docs/Assets/projects/dlanor.png" width="56" height="56" alt="Dlanor"></picture></a>
<h3><a href="https://github.com/AimesSoft/Dlanor">Dlanor</a></h3>
<p>クロスプラットフォーム対応のネイティブディスク容量可視化・ステータスバーリング監視・ビルド成果物クリーナー（macOS / Windows / Linux / Android）。同心円リング・棒グラフ・ツリーマップ表示と高速スナップショットスキャンに対応。</p>
</td>
</tr>
</table>

## その他の機能と拡張性

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/more-ja-dark.svg">
<img alt="その他の機能：すべての操作はコマンド、コンパイル時にチェック、ロジックは Rust のまま、初日からローカライズ、ダークモードは設定不要、宣言的マルチウィンドウ" src="Docs/Assets/tables/more-ja-light.svg" width="100%">
</picture>

<details>
<summary><b>さらに：</b>標準コントロール一式、自動スケルトン、スタイルとモーション、メディア、システム統合、モジュール化、<code>NativeView</code>、選択式 JS…</summary>
<br>

- **アダプティブレイアウトとナビゲーション**：`compact`・`medium`・`expanded`・`large` の 4 段階に加え `watch`・`tv` 向けレイアウト。型付きプッシュナビゲーション、`SplitView` サイドバー、`Tabs` と `TabAccessory`、ツールバー、メニュー、`Grid`（メイソンリー対応）、`Stack`、`SplitPane`、`Accordion`、コンパイル時機能契約。
- **充実したネイティブコントロール**：`Table`、`TreeView`、`Reorderable`、`BottomSheet`、`Refreshable`、`DatePicker`、`TimePicker`、`NumberInput`、`ColorPicker`、`ShortcutInput`、`Tooltip`、`Banner`、`Disclosure`、`Alert`、`EmptyState`、`Badge`、`Avatar`、`Text(selectable:)` とインライン Markdown、動的検索対応 `Picker(style: combobox)`、複数ファイル `pick:` とネイティブ `save:` ダイアログ。
- **自動スケルトン、スタイルとモーション**：`Query` や `skeleton: <bool>` コンテナーからコンパイル時に実際の UI 構造を投影する自動スケルトン（120 ms ちらつき防止、時間差入場、視差効果低減対応）。`style!` による全体上書き、ばねモーション、共有要素 Hero、純 Rust アニメーション `Svg`（WebView 不要）、HDR `Image`、`Canvas` 描画、比率配置の `Rail`。
- **メディア、非同期クエリ、ファイル**：各プラットフォームのメディアスタックや独自 `MediaKernel` で動く `Video`、`players.<id>.<field>` の直接参照、読み込み・空・失敗・更新を扱う `Query`、`Bern.toml` の同梱リソース、ローカルパス / Android `content://` / Web `blob:` を統一する `MediaSource`、関連付け起動 `[[app.opens]]`、メモリ配信 `bern::files::serve`。
- **デスクトップとシステム統合**：トレイ常駐 `StatusItem`（単色 SVG アイコンとログイン時起動）、macOS `MenuBar`、アンカー付きフローティングウィンドウ、組み込み `window.screenshot`、ポインターイベント（`DoubleTap`、`ContextMenu`、`WheelUp`/`WheelDown`）、`Slider(hover:)`、埋め込み `WebPage`。
- **拡張性**：モジュール化アプリ（`bern new --module`）、Rust ファイルの隣に各プラットフォーム実装を並べる `NativeView`（型付き props、`tr!` 検査、必須 CLI エントリ、`Fallback` 付き。[Native Views](Docs/Topics/Native-Views.md)）、必要に応じて有効化するプロセス内 JavaScript と `bern.cli` の許可／拒否ポリシー（[JavaScript](Docs/Topics/JavaScript.md)）。

</details>

### 独立ネイティブプロジェクト書き出し：ロックインなし・Rust FFI 雛形

Bern はビルド時に各プラットフォーム本来の UI コードを生成するため、フレームワークに縛られることはありません。いつでも `bern eject` を実行するだけで、元の Bern プロジェクトに一切触れずに、コンポーネントやウィンドウごとに分割され `Do not edit` 警告を取り除いた標準の独立ネイティブ IDE プロジェクトを書き出せます。

さらに**「ネイティブ UI から Rust を呼ぶ」ための即戦力 FFI 雛形ジェネレーター**としても使えます。最初から SwiftUI・Kotlin Compose・WinUI 3 / XAML C++・GTK・Qt 6 QML・Web の画面を手書きする予定でも、`bern new` + `bern eject` だけで Rust エンジン、C ABI / FFI ブリッジ、状態スナップショット連携、そして各 IDE のビルド連携（Xcode Run Script、Gradle NDK/JNI、Visual Studio MSBuild、CMake、WASM ビルドスクリプト）が配線済みのテンプレートを一瞬で用意できます。

```sh
bern eject --target macos --out ./native-macos                   # オフライン Rust ソース + Xcode プロジェクト
bern eject --target ios --engine prebuilt --release --out ./ios  # ビルド済み XCFramework（Rust 不要）

# 書き出された macOS プロジェクト例（Gradle / Visual Studio .sln / CMake / Cargo / Web ES モジュールも同様）：
# native-macos/
# ├── MyApp.xcodeproj/           # Build Rust Engine フェーズ配線済み（または XCFramework 同梱）
# ├── Sources/{App,Models,Styles,Views,Windows,Native,Runtime}/
# └── rust/                      # 完全オフラインの自己完結 Rust ワークスペース + C FFI ブリッジ
```

| プラットフォーム | 独立ネイティブプロジェクト | 配線済み Rust FFI（`--engine source` / `--engine prebuilt`） |
| --- | --- | --- |
| **macOS / iOS / tvOS / watchOS** | `<Product>.xcodeproj` + `.xcscheme` | `rust/` + Xcode `build-rust.sh` / `BernEngine.xcframework` |
| **Android / Wear OS** | Gradle プロジェクト（`app/build.gradle.kts`） | `rust/` + Gradle NDK タスク / `jniLibs/<abi>/libbern_app.so` |
| **Windows（WinUI 3 / XAML Islands）** | Visual Studio `.sln` + `.vcxproj` | `rust/` + MSBuild `build-rust.cmd` / `lib\<arch>\bern_app.lib` |
| **Linux（GTK 4）** | 独立 Cargo ワークスペース | 自己完結 `Cargo.toml`（`--engine source`） |
| **Linux（Qt 6）** | 独立 CMake + Qt 6 Quick / QML プロジェクト（`CMakeLists.txt` + `qml/`） | `rust/` + CMake `scripts/build-rust.sh` / `lib/<arch>/libbern_app.a` |
| **デスクトップ（GPUI / `ui = "gpui-md3e"`）** | 独立 Cargo ワークスペース | 自己完結 `Cargo.toml`（`--engine source`） |
| **Web（DOM + WASM）** | バンドラー不要の `index.html` + ES モジュール | `rust/` + `build-wasm.{sh,cmd}` / ビルド済み `app.wasm` |

既定の `--engine source`（任意のホスト OS から全ターゲットを書き出し可能）はネイティブ UI と Rust エンジンを並行開発したい場合に最適で、`--engine prebuilt` はコンパイル済みエンジンバイナリを埋め込むため、**Rust や Bern を入れていないネイティブ開発者**でもそのまま IDE で開いてビルドできます。詳しくは [Ejecting to standalone native projects](Docs/Topics/Eject.md) を参照してください。

### JavaScript で拡張する：プロセス内 `bern.cli`

スクリプトを有効にしないアプリには JS ランタイムが一切リンクされません。ターゲットに `javascript = true` を設定すると、すべての `bern::script::Context`（ネイティブではプロセス内 Boa、Web ではブラウザー Worker）に `globalThis.bern.cli(...)` が公開され、Rust 側の許可／拒否リスト（既定は `CliPolicy::allow_all()`）のもとでコマンドカタログへ直接アクセスできます。

```rust
let js = bern::script::Context::with_policy(
    bern::script::CliPolicy::allow_only(["media.*", "@queries", "state", "catalog"])
        .deny("media.bind")
        .with_label("example.plugin"),
)?;
js.eval(r#"await bern.cli("media seek --player-id main --position-ms 90000")"#).await?;
```

呼び出し形式、ポリシーパターン、動的フィルターの詳細は [JavaScript とターゲット機能](Docs/Topics/JavaScript.md) を参照してください。

## 対応プラットフォーム

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/platforms-ja-dark.svg">
<img alt="対応プラットフォーム：macOS、iOS / iPadOS、watchOS、tvOS、Windows、Linux（GTK 4・Qt 6）、Android（スマホ・タブレット・TV）、Wear OS、GPUI、Web アプリ、WebUI がすべて利用可能。次は flutter + macos と HarmonyOS" src="Docs/Assets/tables/platforms-ja-light.svg" width="100%">
</picture>

プラットフォームガイド：[macOS](Docs/Platforms/macOS.md) · [iOS](Docs/Platforms/iOS.md) · [watchOS](Docs/Platforms/watchOS.md) · [tvOS](Docs/Platforms/tvOS.md) · [Windows](Docs/Platforms/Windows.md) · [Linux](Docs/Platforms/Linux.md) · [Android と Wear OS](Docs/Platforms/Android.md) · [GPUI](Docs/Platforms/GPUI.md) · [Web と WebUI](Docs/Platforms/Web.md)。

UI 技術を省略するとプラットフォームの既定が選ばれます。既定が使えないときは、別の技術へ黙って切り替えずにエラーになります。

### Bern を GPUI の UI フレームワークとして使う

GPUI は高速な GPU 描画をもたらしますが、標準のコントロールライブラリは付属しません。macOS・Windows・Linux で `ui = "gpui"`（Bern 独自の `bern-surface` ビジュアル）または `ui = "gpui-md3e"`（`gpui-kit-material` と `gpui-component` による **Material 3 Expressive** デスクトップバックエンド、Material HCT `Spec2025` 動的カラー、Rounded Material Symbols、`WindowSet(palette:)` 実行時上書き対応）を指定すると、Bern をそのまま GPUI 上の宣言的 UI フレームワークとして使えます。ひとつの `ui!` 宣言にデスクトップ標準コントロール、ライト／ダークのセマンティックテーマ、ばねモーション、ネイティブシステム統合、メディア／`WebPage` ホスト、コンパイル時チェック、Skills + CLI がすべて揃います。既定の `ui = "gpui"` ビルドには Material 依存が入らず、両バリアントとも隣接する `NativeView(gpui: "...")` の共用および `.dmg` / `.zip` / `.deb` / `.tar.gz` パッケージ出力に対応し、ロジックを書き換えずにシステムネイティブ UI やモバイル・ウォッチ・Web へ広げることもできます。詳しくは [GPUI プラットフォームガイド](Docs/Platforms/GPUI.md) を参照してください。

### Windows と iOS にはフロントエンドが 2 つある

この 2 つのプラットフォームは対応するシステムの幅が広く、1 つの UI フレームワークでは覆いきれないため、同じ宣言からフロントエンドを 2 つ生成します。既定では両方を同じパッケージに含め、アプリの起動時にシステムに応じて自動で選びます。利用者もアプリのコードも意識する必要はありません。

| プラットフォーム | フロントエンド | `frontends` での名前 | 動作環境 |
| --- | --- | --- | --- |
| Windows | WinUI 3 | `winui3` | Windows App Runtime 2 があるシステム。Mica 背景と Windows 11 の外観 |
| Windows | システムの XAML（XAML Islands 経由） | `xaml-islands` | それ以外の Windows 10 と 11。ランタイムのインストールは不要 |
| iOS | SwiftUI | `swiftui` | iOS 17 以降。すべての Apple ターゲットで共通のフロントエンド |
| iOS | SwiftUI の iOS 16 版 | `swiftui-16` | iOS 16。同じ生成コードを書き換えたもの |

1 つだけ使うときは明記します。

```toml
[targets.windows]
frontends = ["winui3"]   # ランタイムのないシステムではインストールを促す

[targets.ios]
frontends = ["swiftui"]  # iOS 17 以降
```

iOS で両方を残したまま `packages = "separate"` と書くと、`.ipa` を 2 つに分けられます。選択の規則と iOS 16 での機能制限は [Windows](Docs/Platforms/Windows.md) と [iOS](Docs/Platforms/iOS.md) のプラットフォームガイドを参照してください。

## 他のフレームワークとの比較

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

どのフレームワークも同じ問いに答えています。一つのコードが、各プラットフォームの UI にどうやってなるのか。答えが違えば、トレードオフも違います。以下は各プロジェクトの公式ドキュメントに基づきます。サイズやメモリはバージョンや設定で大きく変わるため、ここでは構造の違いだけを比べます。Bern 自身の数値は[実測値](#実測値)を参照してください。

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/compare/routes-ja-dark.svg">
<img alt="四つの技術ルート：ビルド時にネイティブ UI コードを生成（Bern）、実行時にネイティブビューを駆動（React Native、uni-app x、NSH、Exact）、独自の描画エンジン（Flutter、GPUI、Avalonia、Qt）、Web 技術（Electron、Tauri、Dioxus、uni-app）" src="Docs/Assets/compare/routes-ja-light.svg" width="100%">
</picture>

前の二つのルートでは**本物のシステムコントロール**が手に入ります。外観、アクセシビリティ、IME 変換、テキスト描画、スクロール挙動、ダークモードは OS が直接受け持ち、代わりにコントロールは各プラットフォームの流儀に従います。後の二つは GPU / Skia / Canvas 上に独自のウィジェットを描画する（ネイティブバイナリであっても UI 自体は自前描画です）か、ブラウザーを同梱するアプローチであり、見た目を揃える代わりに OS のデザインと挙動を自力で追い続ける必要があります。詳しくは [Framework comparison](Docs/Compare.md#what-true-native-means-os-controls-vs-self-drawn-renderers) を参照してください。

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/compare/landscape-ja-dark.svg">
<img alt="UI の出どころと同梱するランタイム：Bern はシステムのコントロールで、ランタイムが最も少ない隅にあります" src="Docs/Assets/compare/landscape-ja-light.svg" width="100%">
</picture>

この図はアーキテクチャの模式図で、優劣ではありません。横軸は UI 要素がシステムのコントロールか、フレームワークの自前描画や Web ページか。縦軸はアプリが同梱するランタイムの量（ブラウザーエンジン、JS エンジン、描画エンジン、言語ランタイム）です。

### 技術

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/technology-ja-dark.svg">
<img alt="12 のフレームワークの技術：UI とロジックの言語、UI の描き方、アプリに同梱するもの、ライセンス" src="Docs/Assets/tables/technology-ja-light.svg" width="100%">
</picture>

### プラットフォームと機能

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/capabilities-ja-dark.svg">
<img alt="プラットフォームと機能：macOS、Windows、Linux、モバイル、Web への対応と、ネイティブの外観、Skills + CLI、コンパイル時チェック。Bern は全プラットフォームに対応し、3 つの機能をすべて備える" src="Docs/Assets/tables/capabilities-ja-light.svg" width="100%">
</picture>

- **モバイル**：iOS / iPadOS と Android（さらに watchOS、Wear OS、tvOS、Android TV にも対応）。React Native のデスクトップ版は Microsoft が保守し、uni-app はミニプログラムと HarmonyOS にも対応します。Bern はデスクトップ・スマートフォン・タブレット・ウォッチ・テレビの全ターゲットで実機検証済みで、`.ipa` と `.apk` パッケージを生成できます。
- **ネイティブの外観**：コントロールがプラットフォーム自身のもので、外観、アクセシビリティ、入力メソッドをシステムが提供します。Qt Widgets、uni-app x、NSH（無スタイルの `nsh/base` コントロールと Windows の Direct2D 自前描画）、Exact（Apple と Web はネイティブ、Android は大半が自前描画、Linux / Windows は完全自前描画）は一部対応としました。
- **Skills + CLI**：Bern はひとつのコマンドカタログからアプリ固有の領域コマンド CLI と `SKILL.md` を生成し、人もエージェントも同じコマンドを使います。Exact は AI エージェント向けの決定論的な UI 駆動 API（`tree` / `tap` / `screenshot` / `clock`）を内蔵するため一部対応としました。ほかのフレームワークは、アクセシビリティ API や Playwright、Flutter Driver などのテストツールで外から自動化できます。
- **コンパイル時チェック**：翻訳漏れ、あるレイアウトで機能に入口がない、入口が機能に登録されていない、といった問題をコンパイラーが直接エラーにします（[AI のための設計](#ai-のための設計)を参照）。ほかのフレームワークでは多くの場合、リンター、翻訳ツール、テストで見つけます。
- **成熟度**：Electron と Qt は非常に成熟しています。Flutter、React Native、uni-app、Tauri、Avalonia は成熟、Dioxus は発展中、GPUI は Zed エディターを支えていますが汎用コンポーネントはまだ初期段階、NSH は継続的に公開リリースしながら進化中、Exact は pre-1.0 の実験段階（日々変化）、Bern は早期プレビューです。

### 性能とリソース

UI 層とロジック層がどの言語で、どう実行されるかが、実行時のオーバーヘッドの上限を決めます。ネイティブコンパイルで GC のない言語が最も軽く、JIT やバイトコード解釈の言語はエンジンを同梱し、メモリも多く使います。

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/compare/languages-ja-dark.svg">
<img alt="言語と実行方式：Bern の UI 層は各プラットフォームのネイティブ UI コード（Swift、C++、Rust）、ロジック層は Rust で、同一プロセス内で C ABI 経由で呼び出し、GC はありません" src="Docs/Assets/compare/languages-ja-light.svg" width="100%">
</picture>

一行の文字を表示するだけの同じウィンドウでも、パッケージサイズ、起動時間、メモリはフレームワークによって大きく違います。図は同じ CI 仮想マシン（GitHub ホストの Apple M1）での実測です。各フレームワーク自身のツールで release パッケージを作り、交互に 10 回ずつ起動した中央値を示します。スクリプトは [benchmarks/](benchmarks/) にあり、Actions の Benchmarks ワークフローで再実行できます。

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/compare/resources-ja-dark.svg">
<img alt="Hello World のリソース（11 フレームワーク同一マシン実測）：Bern は 6.1 MB、起動 0.46 秒、メモリ 19 MB。Exact は 16 MB、0.58 秒、19 MB。NSH は 21 MB、0.45 秒、19 MB。GPUI は 4.3 MB、0.36 秒、27 MB。Electron は 301 MB、1.22 秒、78 MB" src="Docs/Assets/compare/resources-ja-light.svg" width="100%">
</picture>

### どれを選ぶか

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/choose-ja-dark.svg">
<img alt="どれを選ぶか：Electron、Tauri、Flutter、React Native、Avalonia、Qt、GPUI、Dioxus、uni-app、NSH、Exact、Bern それぞれに向いている用途と代償" src="Docs/Assets/tables/choose-ja-light.svg" width="100%">
</picture>

## クイックスタート

Rust 1.100（`rustup` が `rust-toolchain.toml` に従って自動でインストール）と、ビルドするターゲットのツールチェーンが必要です。まずビルドツール `bern` をインストールします。

```sh
cargo binstall bern-cli
```

[cargo-binstall](https://github.com/cargo-bins/cargo-binstall) は [Releases](https://github.com/AimesSoft/Bern/releases) からビルド済みの `bern` をダウンロードします。Releases から直接ダウンロードしてもよく、`cargo install bern-cli` ならソースからコンパイルします。こうして入れた `bern` で作ったアプリは、crates.io から同じバージョンの Bern を使います。Bern 自体を変更するときは、クローンしたリポジトリで `cargo install --path crates/bern-cli` を実行して `bern` をインストールします。それで作ったアプリはそのクローンの Bern を使います。

### アプリを作る

任意のディレクトリで：

```sh
bern new my_app
cd my_app
bern run
```

新しいアプリはカウンター付きのウィンドウで、プロトコル、エンジン、UI がそれぞれ一つの crate になり、6 つのターゲットすべてが `Bern.toml` に宣言されています。`bern run` はこのコンピューターのターゲットをビルドして起動します。macOS では SwiftUI、Windows では WinUI 3 / システム XAML、Linux では既定で GTK 4（`ui = "qt"` で Qt 6 も選択可能）です。`bern run --target web_app` はブラウザーで開き、`bern run --target ios` は起動中の iOS シミュレータに、`bern run --target android` は USB デバッグで接続した Android スマートフォン（またはエミュレータ）にインストールして起動します。ターゲットに `channels = ["ipc"]` がある場合、アプリの CLI は `target/bern/<ターゲット>/bin/` に、`SKILL.md` は隣の `skills/` ディレクトリに生成されます。

`bern doctor` は、このコンピューターで各ターゲットをビルドするのに足りないものと、そのインストール方法を示します。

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
<summary><b>プラットフォームごとに必要なツール</b></summary>
<br>

- **macOS**：Xcode 26 以降。App Store からインストールしたあと `sudo xcode-select --switch /Applications/Xcode.app` を実行します。
- **iOS / iPadOS / tvOS / watchOS**：Xcode の各 Apple プラットフォーム SDK と対応する Rust ターゲット（`aarch64-apple-ios` / `aarch64-apple-ios-sim`、`aarch64-apple-tvos` / `aarch64-apple-tvos-sim`、`aarch64-apple-watchos` / `aarch64-apple-watchos-sim`）。`bern run` でシミュレータ起動、`bern package` で実機向け `.ipa` を作成できます。
- **Windows**：Visual Studio 2022 以降の「C++ によるデスクトップ開発」（Build Tools だけでも可）と Windows 11 SDK。Rust は MSVC ツールチェーンを使います。初回のビルドで Windows SDK の `cppwinrt` が C++/WinRT ヘッダーを生成し、ランタイムと一緒にプリコンパイルします（構成ごとに約 2.4 GB、`target` 内）。以降のビルドはアプリ自身のコードだけをコンパイルし、新しいアプリで約 5 秒、ショーケースで約 9 秒です。アプリのフォルダーには実行ファイル、400 KB のブートストラップ DLL、リソースだけがあり、.NET は不要で、Windows App SDK も同梱しません。
- **Linux**：既定の GTK バックエンド（`ui = "gtk"`）には GTK 4.14 と libadwaita 1.5 の開発パッケージ（例：`sudo apt install libgtk-4-dev libadwaita-1-dev libsoup-3.0-dev gstreamer1.0-libav`）が必要です。Qt 6 バックエンド（`ui = "qt"`）を選ぶ場合のみ、CMake・Ninja・C++20 コンパイラーと Qt 6.4+ Quick / QML 開発パッケージ（例：`sudo apt install cmake ninja-build g++ qt6-base-dev qt6-declarative-dev qt6-svg-dev qt6-wayland-dev qt6-multimedia-dev qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-layouts qml6-module-qtquick-templates qml6-module-qtquick-window`）が必要です。
- **Android**：SDK と NDK を入れた Android Studio（SDK Manager → SDK Tools → NDK）、Gradle 9.4 以降、`rustup target add aarch64-linux-android`。初回のビルドで Gradle が Android プラグインと Compose ライブラリをダウンロードします。
- **デスクトップ GPUI（`ui = "gpui"` / `ui = "gpui-md3e"`）**：各 OS 上でネイティブビルドします。macOS は Xcode Command Line Tools（シェーダーは実行時コンパイル）、Windows は Visual Studio C++ Build Tools + Windows 11 SDK + `stable-msvc`、Linux は X11/Wayland・フォント・GPU 開発ヘッダー（例：`libxkbcommon-dev libwayland-dev libxcb1-dev libfontconfig1-dev libfreetype6-dev libssl-dev`）が必要です。詳しくは [GPUI プラットフォームガイド](Docs/Platforms/GPUI.md) を参照してください。
- **Web**：`rustup target add wasm32-unknown-unknown`。`web_app` ビルドはエンジンを WebAssembly にコンパイルしてページ内で動かし、`web_ui` ビルドはページを独立したエンジンホストの UI にします。`bern run` はホストを起動してそのアドレスを開きます。

</details>

### アプリを配布する

```sh
bern package
```

このコンピューターでビルドできるターゲットを release でビルドし、`target/bern/dist/` にパッケージを書き出します。macOS は `.dmg`、Windows はインストーラー（ユーザーごと、管理者権限不要）と `.zip`、Linux は `.deb` と `.tar.gz`、Android は `.apk` とストア向けの `.aab`、Web は静的サイトのアーカイブです。デスクトップと WebUI のパッケージにはアプリの CLI が入り、IPC が有効ならスキルも入ります。静的 Web パッケージにはサイトのファイルだけが入り、Android の CLI は APK の中ではなく開発用コンピューターで動作します。署名は環境変数で設定し、証明書はリポジトリに入れません：`BERN_MACOS_SIGNING_IDENTITY` と `BERN_MACOS_NOTARY_PROFILE`（署名と公証）、`BERN_WINDOWS_CERTIFICATE`（証明書の拇印または `.pfx`）、`BERN_ANDROID_KEYSTORE`・`BERN_ANDROID_KEYSTORE_PASSWORD`・`BERN_ANDROID_KEY_ALIAS`（リリース鍵）。設定がなくてもパッケージは作られ、未署名の影響を知らせます。Rust FFI が配線された独立ネイティブ IDE プロジェクトとして書き出したい場合は `bern eject` を実行してください（[独立ネイティブプロジェクト書き出し](#独立ネイティブプロジェクト書き出しロックインなしrust-ffi-雛形)を参照）。

### ショーケースを動かす

Bern リポジトリのショーケースは、すべてのコンポーネント、2 つのウィンドウ、ビデオプレーヤーを使います。リポジトリのディレクトリで：

```sh
cd examples/showcase
bern run
```

### 動いているアプリを外から操作する

```sh
showcase ui inspect                                          # マウントされたコントロールの一覧
showcase ui select --target main_window.pages --option Controls
showcase ui set-bool --target controls_page.sync --value true
showcase showcase search-library --text mo                   # エンジンへのクエリ
showcase window open --kind settings
showcase window list                                         # ウィンドウの実際の状態
showcase window screenshot --output shot.png                 # ウィンドウを PNG 撮影
ssh HOST /path/to/showcase state
```

ターゲットの `channels = ["ipc"]` で外部からの操作が有効になります。Android の CLI は端末上ではなく、`bern run` が `adb forward` を設定した開発用コンピューターで実行します。スタンドアロンの Web `app` で IPC を有効にすると、`bern run` がローカルのブリッジを起動し、開いているブラウザーのタブに接続します。配布用の静的サイトのアーカイブには、この CLI も `SKILL.md` も含まれません。

## ロードマップ

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/roadmap-ja-dark.svg">
<img alt="ロードマップ：フェーズ 1〜4、フェーズ 6 標準コントロールとツール、フェーズ 7 スタイル・モーション・モジュール化アプリが完了。フェーズ 5 は残りの選択式フロントエンドを継続中" src="Docs/Assets/tables/roadmap-ja-light.svg" width="100%">
</picture>

## リポジトリ構成

<details>
<summary>クレートとディレクトリ</summary>
<br>

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Docs/Assets/tables/repository-ja-dark.svg">
<img alt="リポジトリ構成：コア、ランタイム、ターゲット、入口とツール、サンプルと文書に含まれるクレートとディレクトリ" src="Docs/Assets/tables/repository-ja-light.svg" width="100%">
</picture>

</details>

## 開発

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

テストには、コンパイルに失敗しなければならない宣言や各バックエンド（`bern-backend-qt` を含む）のコード生成検証が含まれます。また、ツールキットがある環境では生成されたアプリを型検査します。Xcode で Swift 6、開発パッケージで GTK、CMake と Qt 6 開発パッケージで Qt 6 Quick、Windows では生成された 2 つのフロントエンドを MSVC でコンパイルします。Android の Kotlin は `bern build --target android` の中で Gradle がコンパイルします。

## ドキュメント

検索可能なオンラインドキュメントは **[bern.aimes-soft.com/docs](https://bern.aimes-soft.com/docs)**、またはこのリポジトリから閲覧できます：

- **ガイド**：[クイックスタート](Docs/Guides/Quick-Start.md) · [プロトコルとエンジン](Docs/Guides/Protocol-and-Engine.md) · [レイアウトとナビゲーション](Docs/Guides/Layouts-and-Navigation.md) · [多言語化とスタイル](Docs/Guides/Localization-and-Styling.md) · [ウィンドウ・リソース・ファイル](Docs/Guides/Windows-Resources-and-Files.md) · [アプリ CLI と Skill](Docs/Guides/App-CLI-and-Skills.md)
- **プラットフォーム**：[macOS](Docs/Platforms/macOS.md) · [iOS](Docs/Platforms/iOS.md) · [watchOS](Docs/Platforms/watchOS.md) · [tvOS](Docs/Platforms/tvOS.md) · [Windows](Docs/Platforms/Windows.md) · [Linux](Docs/Platforms/Linux.md) · [Android と Wear OS](Docs/Platforms/Android.md) · [GPUI](Docs/Platforms/GPUI.md) · [Web と WebUI](Docs/Platforms/Web.md)
- **トピック**：[独立ネイティブプロジェクト書き出し](Docs/Topics/Eject.md) · [隣接ネイティブビュー](Docs/Topics/Native-Views.md) · [JavaScript と `bern.cli`](Docs/Topics/JavaScript.md) · [アニメーション SVG](Docs/Topics/Animated-SVG.md) · [モジュール別ビルド](Docs/Topics/Module-Builds.md) · [ブラウザー拡張](Docs/Topics/Web-Extensions.md)
- **リファレンスとアーキテクチャ**：[ドキュメント索引](Docs/README.md) · [アーキテクチャ概要](Docs/Architecture.md) · [フレームワーク比較](Docs/Compare.md) · [現在のコンポーネントガイド](Docs/Reference/UI.md) · [プロパティ一覧](Docs/Reference/Component-Properties.md) · [プラットフォーム対応と検証範囲](Docs/Reference/Platforms.md) · [パフォーマンストレース](Docs/Reference/Tracing.md)

ドキュメントは英語で書かれています。[簡体字中国語版](Docs/zh-CN/README.md)（[オンライン](https://bern.aimes-soft.com/docs/zh-CN)）もあります。

## コミュニティ

QQ グループ **961207150**（AimesSoft交流群）でも議論できます。

## ライセンス

[MIT](LICENSE) © 2026 MCDFSteve

<div align="center">
<br>
<sub>Bern は開発の初期段階です。API と宣言構文はまだ変わる可能性があります。</sub>
</div>
