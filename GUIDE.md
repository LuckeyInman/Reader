# Reader 3.2.0 · Windows 阅读和 NotebookLM

完整解压 ZIP 到可写目录，运行 Reader.exe。建议使用 Windows 10 2004 或更新版本、Windows 11 和 .NET Framework 4.8。Study.exe 使用系统的 WPF 和 Windows PDF 组件，只有打开扩展格式或拆分时才会启动。

| 选择 | 适合场景 |
|---|---|
| Lite | 本地阅读、文档转换、PDF 查看。PDF 转文字使用 Windows OCR。 |
| Full | 经常处理 PDF。先从文字层提取，再对无文字的页面尝试 Windows OCR。 |

## 阅读和整理

- 从“文件 → 打开”或拖放载入。TXT、TEXT、LOG、MD、Markdown 按纯文本显示。EPUB、MOBI、AZW、AZW3 和兼容的 PRC 使用原生解析器，仅限无 DRM 且内部格式受支持的书。
- PDF 在独立窗口打开，支持前后翻页、输入页码跳转和缩放。显示比例 100% 时适应窗口宽度。扫描件需在 Windows 语言选项安装对应文字识别组件。OCR 使用系统首选语言，识别结果需校对。
- HTML、HTM、XHTML、FB2、FB2Z、FBZ、DOCX、PPTX、ODT、FODT 在独立窗口显示正文。保留部分标题和段落，图片、表格、公式、演示文稿布局及复杂分栏可能丢失。正文或压缩包内选中的 XML 合计上限为 64 MiB。
- 原生阅读器打开书后，选择“文件 → 拆分为 Markdown / NotebookLM”，先用新文件名保存正文副本。在线书仅导出已缓存内容。独立窗口可直接选择分卷大小并点击“拆分导出 Markdown”。
- 可选每卷约 2、8 或 20 万个 UTF-16 单元，优先在后半段的标题或换行处切分。长段落按长度拆分，卷首另加书名和序号。导出会创建独立子目录，按编号排序，避免覆盖已有文件。超长代码块和表格可能跨卷。

## 导入 NotebookLM

1. 阅读导出内容，确认有权上传。若需要保持原始页面和插图，可直接使用原 PDF。
2. 点击窗口中的“NotebookLM 使用与导入”，确认打开 [NotebookLM](https://notebooklm.google.com/) 并登录 Google 账号。
3. 创建或打开笔记本，选择“添加来源 → 上传文件”，在刚才打开的目录里多选 .md 文件。若界面不接受该格式，可复制正文并选择粘贴文本。文件多时按主题分批添加，实际额度以账号提示为准。
4. 等待处理完成，勾选相关卷。试问“按章节列出关键论点并附来源引用”，点开引用核对。也可以在工作室生成学习资料。
5. 本地文件修改后重新导入相应卷，移除过期来源。Reader 不保存 Google 凭据，也不会自动上传。

[Google 来源帮助](https://support.google.com/notebooklm/answer/16215270?hl=zh-Hans) · [项目发布页](https://github.com/LuckeyInman/Reader/releases)
