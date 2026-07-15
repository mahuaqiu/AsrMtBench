# 发布验收记录

## 已完成的自动化验收

- `cargo fmt --all` 通过。
- `cargo test --workspace` 通过。
- `cargo check --workspace` 通过。
- 发布脚本使用 `--locked` 构建，不下载模型，不包含 Marian 运行时。
- 示例输入、用户手册、配置模板和许可证说明已纳入发布包清单。

## Windows 实机验收

以下项目需要在干净的 Windows 10/11 x64 虚拟机或实体机执行，当前仓库环境未完成该外部验收：

1. 解压 ZIP 后在未安装 Rust、Python 的环境启动 CLI 和 GUI。
2. 使用 `samples/asr-reference.txt`、`samples/asr-hypothesis.txt` 和 `samples/mt.jsonl` 完成评测并导出 JSON、CSV、HTML。
3. 检查 GUI 运行、取消、失败提示和窗口尺寸下的布局。
4. 检查 Windows 长路径、中文路径和 UTF-8 BOM 输入。
5. 记录二进制版本、Git 提交、启动时间和基本内存占用。

COMETKiwi 还需要独立完成 `docs/COMETKIWI_VALIDATION.md` 中的模型兼容性、官方分数比对和运行时许可证验收。完成前，不能将其标记为正式发布指标。
