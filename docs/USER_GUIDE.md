# AsrMtBench 用户手册

## 功能范围

AsrMtBench 是本地 ASR/MT 文本评测工具。它评测已有的识别文本和翻译文本，不执行音频转写或机器翻译生成。纯 Rust 的 ASR、BLEU、chrF 和 chrF++ 指标不需要 Python。

COMETKiwi 当前是实验性 Marian 适配器。使用它前，需要用户自行取得模型、运行时并确认 `CC BY-NC-SA 4.0` 许可；模型权重和运行时不包含在默认发布包中。

## CLI 示例

评测中文 CER 并生成 HTML：

```powershell
.\asrmtbench.exe asr --reference .\samples\asr-reference.txt --hypothesis .\samples\asr-hypothesis.txt --unit char --output .\report.html
```

评测 MT 字面指标并生成 JSON：

```powershell
.\asrmtbench.exe mt --input .\samples\mt.jsonl --metrics bleu,chrf,chrfpp --bleu-tokenizer zh --output .\mt-report.json
```

ASR 推荐使用两个 UTF-8 TXT 文件：标准文本和识别文本逐行对应，行数必须一致；也兼容包含 `id`、`reference`、`hypothesis` 的 CSV 或 JSONL。MT 输入文件支持 CSV 和 JSONL。MT CSV 至少包含 `id`、`hypothesis`，需要 BLEU/chrF 时还要包含 `reference` 或 `reference_2` 等列；JSONL 可以使用 `references` 数组。启用 COMETKiwi 时必须提供 `source`。

## GUI 使用

启动 `asrmtbench-gui.exe`，在 ASR 页面分别点击“浏览”选择标准文本 TXT 和识别文本 TXT；也可以展开高级选项选择 CSV/JSONL。MT 页面使用“浏览”选择输入文件。选择指标后点击运行。结果可以按扩展名导出为 JSON、CSV 或 HTML。运行任务在后台执行，停止操作会保留已经完成的结果。 Windows 版本启动时会优先加载系统中的微软雅黑、黑体或宋体作为中文字体；GUI 版本使用 Windows GUI 子系统，不应额外出现 CMD 黑框。


## ASR 评测单位

- 字符 CER：按 Unicode 字符计数，适合中文等常见文本。
- 单词 WER：按空白分隔的词计数，适合英文等空格分词语言。
- 字素 CER：按用户感知的最小字符单元计数，例如带组合音标的字母或完整 emoji；中文通常与字符相同。

## 报告说明

- ASR 错误率为 `(S + D + I) / reference_units`，标准文本为空时显示 `N/A`。
- BLEU、chrF 和 chrF++ 以 0 到 100 的分数输出。
- COMETKiwi 以 0 到 1 的逐句分数输出，并在配置中保留模型目录、运行时和许可确认状态。
- HTML 报告为单文件，可以离线打开；用户文本会进行 HTML 转义。

## 隐私与发布包

程序默认只读取本机输入文件，不上传文本、不读取 Hugging Face token，也不自动下载模型。发布包不包含模型权重。第三方依赖和许可证说明见 `licenses/THIRD_PARTY.md`。
