[English](../../Topics/Backend-Audit.md) · **简体中文**

# 后端与 GPUI 套件全量合规审计（`bern audit`）

`scripts/bern-watchdog.mjs` 面向日常 Git 增量 diff 防回归；而 `bern audit`（底层为 `bern-audit` crate）对任意内置后端或第三方 GPUI 套件 crate 执行**全量合规扫描**，直接指出未适配项与契约缺陷，并精准定位到 `file:line`。

## 四层审计管线（L0–L3）

| 层级 | 覆盖范围 | 检测内容 |
| --- | --- | --- |
| **L0 — 权威规范真相源** | `bern-ir::spec::COMPONENTS` + `bern-target-api::feature::ALL` | 统一导出全部内置组件、属性、关键字变体、动作规则、动效/定位属性、特性标记以及 15 个 GPUI 套件域 |
| **L1 — 静态覆盖与 AST 诚实度** | `TargetDescriptor`、后端源码、`bern-kit.toml`、`syn` AST | 缺失组件与特性、GPUI 套件 15 域实现/委托/缺失状态、`bern-kit.toml` 与 `delegate_gpui_kit!` 一致性、`todo!()` / 空壳占位、未消费或被丢弃的 `*Props` 字段、交互控件漏注册 `Control`、硬编码十六进制颜色、原生边界高危信号与本机路径泄露 |
| **L2 — 自动合成压力 IR** | 自动生成的 `ir::Application` | 对宣称支持子集跑正向 `Target::check`、对未支持组件跑反向探针（防止静默放过）、`Target::generate_with` 产物校验与可选 `--compile`（`cargo check`）编译检查 |
| **L3 — 离屏运行期契约探针** | GPUI 目标与第三方 GPUI 套件（`--runtime`） | 以 `BERN_WINDOW_OFFSCREEN=1` 与 `BERN_MOTION=reduce` 分别在 `BERN_APPEARANCE=light` 和 `dark` 下启动离屏窗口，经 IPC 校验 `window.list` / `ui.inspect`、读取 `BERN_LAYOUT_DUMP` 检测 0×0 布局塌陷、执行 `ui.activate` / `ui.set_bool` / `ui.edit` 交互状态闭环，并比对浅深色 PNG 截图明暗对比度 |

## CLI 用法

```bash
# 全量扫描所有已注册的内置后端（L0-L2 汇总表）
bern audit

# 扫描单个指定内置目标（支持 text / json / markdown）
bern audit --target qt-linux --format markdown --out audit-qt.md

# 扫描任意 GPUI 套件 crate 目录（内置 MD3E 或第三方套件）
bern audit --kit crates/bern-gpui-md3e

# 叠加 L2 真编译检查与 L3 离屏运行期探针
bern audit --kit crates/bern-gpui-md3e --compile --runtime

# 保存基线快照并在 CI 中拦截覆盖率回退或新增 Defect
bern audit --kit crates/bern-gpui-md3e --write-baseline audit-baseline.json
bern audit --kit crates/bern-gpui-md3e --baseline audit-baseline.json
```

## 在第三方套件的 `cargo test` 中直接接入 `bern-audit`

第三方 GPUI 套件可将 `bern-audit` 加为 dev-dependency，在单元测试中直接卡死契约合规：

```rust
use bern_audit::{ConformancePolicy, assert_kit_conformance};
use std::path::Path;

#[test]
fn kit_conforms_to_bern_contract() {
    assert_kit_conformance(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        ConformancePolicy::allow_delegated(),
    );
}
```

`ConformancePolicy::strict()` 禁止委托域与告警；`ConformancePolicy::allow_delegated()` 允许显式 `delegate_gpui_kit!` 委托，同时继续拦截空壳实现、未消费的 `*Props` 字段、漏注册 `Control`、清单不一致与本机路径泄露。
