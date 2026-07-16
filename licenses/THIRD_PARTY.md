# 第三方许可证清单

本项目自身使用 MIT 许可证，具体以仓库许可证文件为准。

## Rust 依赖

Cargo 依赖的许可证和版本以 `Cargo.lock`、各依赖 crate 的发布元数据及其源码许可证为准。发布前应使用固定的许可证审计工具生成完整清单，并将审计结果与发布包一起归档。

当前直接依赖的主要许可证范围：

- `serde`、`serde_json`、`clap`、`anyhow`、`thiserror`、`csv`、`sha2`：以各 crate 发布包中的 MIT/Apache-2.0 等许可证文件为准。
- `unicode-normalization`、`unicode-segmentation`：以各 crate 发布包中的许可证文件为准。
- `eframe` 及其图形依赖：以各 crate 发布包中的许可证文件为准。

## COMETKiwi 模型

`Unbabel/wmt22-cometkiwi-da-marian` 的模型许可证为 `CC BY-NC-SA 4.0`，包含非商业用途限制。模型权重不随本项目发布包分发。使用者必须自行取得模型，将其放入程序目录下的 `wmt22-cometkiwi-da-marian`，并确认许可条件。

## Marian 运行时

Marian 运行时由发布包提供 `marian.exe`、`marian-scorer.exe` 和 `libopenblas.dll`。发布前必须补充其版本、动态库、依赖和可分发许可证原文。
