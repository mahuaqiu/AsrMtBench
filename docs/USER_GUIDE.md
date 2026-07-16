# AsrMtBench 用户手册

## 功能范围

AsrMtBench 是本地 ASR/MT 文本评测工具。它评测已有的识别文本和翻译文本，不执行音频转写或机器翻译生成。纯 Rust 的 ASR、BLEU、chrF 和 chrF++ 指标不需要 Python。

ASR 固定输出：

- 字错率 CER（中文）/ 词错率 WER（英文）
- 句错率 SER
- 专有名词 Entity Precision / Recall / F1（可选实体词典）

COMETKiwi 当前是实验性 Marian 适配器。发布包会在程序目录放置 `marian.exe`、`marian-scorer.exe` 和 `libopenblas.dll`；模型权重不随包分发，用户需要将模型目录放在程序目录下的 `wmt22-cometkiwi-da-marian` 中，并确认 `CC BY-NC-SA 4.0` 许可。

## 输入输出

- **输入**：仅 UTF-8 TXT。ASR 为标准/识别双文件（可选实体词典，一行一词）；MT 按指标动态提供 source/reference/hypothesis。
- **输出**：HTML / JSON。GUI 只自动写 HTML 到文件夹（默认 `reports/`，自动文件名）。不再提供 CSV/JSONL。

## CLI 示例

评测中文 ASR（CER + SER + 可选 Entity）并生成 HTML：

```powershell
.\asrmtbench.exe asr --reference .\samples\asr-reference.txt --hypothesis .\samples\asr-hypothesis.txt --language chinese --entities .\samples\entities.txt --output .\reports\asr-report.html
```

评测英文 ASR：

```powershell
.\asrmtbench.exe asr --reference .\ref.txt --hypothesis .\hyp.txt --language english --format json
```

评测 MT 字面指标：

```powershell
.\asrmtbench.exe mt --source .\samples\mt-source.txt --reference .\samples\mt-reference.txt --hypothesis .\samples\mt-hypothesis.txt --metrics bleu,chrfpp --bleu-tokenizer zh --output .\reports\mt-report.json
```

MT 规则：

- 产品面指标为 **BLEU / chrF++ / COMETKiwi**（不再提供 chrF）
- 启用 BLEU/chrF++ 时必须提供 `--reference`
- 启用 COMETKiwi 时必须提供 `--source`
- `--hypothesis` 始终必填
- GUI 用「评测语言」代替 tokenizer 术语：中文→BLEU `zh`，英文→BLEU `13a`
- 中文样例若用 `none` tokenizer，无空格的「你好世界」会与「你好 世界」整词对不上，BLEU 会变成 0

## GUI 使用

1. 启动 `asrmtbench-gui.exe`（默认窗口约 1280×800，浅色靛蓝主题）。
2. ASR：选择语言（中文/英文）→ 标准 TXT → 识别 TXT → 可选实体词典 → 输出文件夹（可不选，默认 `reports/`）。
3. MT：选评测语言（中文/英文，对应 BLEU 切分）→ 勾选指标 → 按提示选择 TXT → 输出文件夹。
4. 点击运行。结果区显示五张指标卡（CER/WER、SER、Entity F1、总字/词数、总句数）与整段对照（只标替换/漏识/多识）。
5. 报告自动写入所选文件夹（或默认 `reports/`），状态栏显示绝对路径。

Windows 版本启动时会优先加载系统中的微软雅黑、黑体或宋体；GUI 使用 Windows GUI 子系统，不应额外出现 CMD 黑框。

## ASR 指标说明

- **语言**：中文按 Unicode 字符算字错率 CER；英文按空白分词算词错率 WER。界面不再暴露字符/单词/字素三选一。
- **SER**：该句错误率 `> 0` 或不可算（如空参考）计为错误句；`SER = 错误句数 / 总句数`。
- **实体 F1**：整份语料统计；中文连续子串、英文整词。界面显示 **精**（精确率）、**召**（召回率）与 F1。未提供词典时显示 `—`（中性灰色，不使用强调色）。
- 错误率公式：`(替换 + 漏识 + 多识) / 参考单位数`，标准文本为空时显示 `N/A`。
- CER/WER 卡片副文案使用中文：
  - **替换**：识别结果把某个字/词认错了
  - **漏识**：标准文本有、识别结果没有
  - **多识**：识别结果多出来了标准里没有的内容

## 报告说明

- BLEU 与 chrF++ 以 0 到 100 的分数输出。
- COMETKiwi 以 0 到 1 的逐句分数输出。
- HTML 报告为单文件，可离线打开；用户文本会进行 HTML 转义。
- ASR 汇总卡含总字/词数与总句数，不含独立“样本数”卡；对照区只标错误。
- MT 报告与 ASR 同风格：三卡（BLEU / chrF++ / COMETKiwi）+ 整段对照（参考/待评）。

## 隐私与发布包

程序默认只读取本机输入文件，不上传文本、不读取 Hugging Face token，也不自动下载模型。启用 COMETKiwi 时，程序固定从自身目录查找 `marian.exe`、`libopenblas.dll` 和 `wmt22-cometkiwi-da-marian`；缺失时会在运行时提示具体缺失路径。发布包同时携带 `marian-scorer.exe` 作为 Marian 便携运行时组件，但 COMETKiwi 推理使用 `marian.exe evaluate`。发布包不包含模型权重。第三方依赖和许可证说明见 `licenses/THIRD_PARTY.md`。
