# Reader 4.0 · Windows 阅读指南

解压 ZIP，双击 Reader.exe。运行时只需这个文件。支持 Windows 10 2004 及以上版本和 Windows 11。推荐 64 位系统使用 x64。32 位系统请用 x86。

| 版本 | PDF 阅读 | PDF 转 Markdown |
| --- | --- | --- |
| Lite | Windows 原生渲染 | 所有页面使用 Windows OCR |
| Full | Windows 原生渲染 | 优先提取文字层，提取不到文字时尝试 OCR |

两个版本都能阅读 CBZ 和单张图片，转文字依赖 Windows OCR。请在 Windows 设置的语言选项中安装对应语言的文字识别组件。系统根据用户首选语言选择 OCR 引擎。多语言、竖排、分栏和扫描件请先核对结果。

## 打开和阅读

按 Ctrl + O、拖放文件或将文件路径传给 Reader.exe。进入「文件 → 上次阅读」可重新打开上次的书。最近路径、阅读位置和每本书的一个书签保存在本机 %LOCALAPPDATA%\ReaderRust 中。

| 操作 | 快捷键或方法 |
| --- | --- |
| 翻页 | PgUp / PgDn 或顶部按钮 |
| 查找文字 | Ctrl + F，输入关键词后按 Enter，重复按可继续查找。区分大小写 |
| 按章节跳转 | 通过顶部下拉框选择标题，可列出前 5000 个标题 |
| PDF 和漫画跳页 | 在输入框填入页码，按 Enter |
| 字号或缩放 | Ctrl + 加号 / 减号，在「显示」菜单恢复默认 |
| 查看放大页面 | 滚轮上下移动，Shift + 滚轮左右移动。整页模式用滚轮翻页 |
| 书签 | Ctrl + D 设置或覆盖本书书签，Ctrl + B 返回 |
| 纸色 / 全屏 | F6 / F11，Esc 退出全屏。纸色仅影响文字阅读区域和窗口背景 |
| 无边框与透明度 | F12 切换无边框，拖动边缘空白可移动窗口，Esc 退出。F7 循环切换窗口透明度 |
| 自动翻页 | F8 开始或暂停，每 15 秒一页 |
| 导出分卷 | Ctrl + E，在「导出」菜单选择分卷大小 |

## 文件支持

- **电子书** — EPUB 按书脊顺序读取正文。MOBI、AZW、AZW3、PRC 通过 libmobi 提取可读正文，仅适用于兼容格式且未加密的文件。FB2、FBZ、FB2Z 支持 XML 及压缩正文。
- **原版页面** — PDF、CBZ、PNG、JPG、JPEG、BMP、GIF、TIF、TIFF、WebP。CBZ 按文件名自然排序。图片格式取决于系统解码器，动图和多帧图片只显示第一帧。
- **文档** — HTML、HTM、XHTML、XHT、XML、DOCX、PPTX、ODT、ODS、ODP、FODT、SXW。以提取正文为主，演示文稿按幻灯片文件编号读取，不保留原始版式、表格、图片、脚注或公式的完整结构。
- **纯文本** — TXT、TEXT、LOG、MD、MDOWN、Markdown、CSV、TSV、RST、ORG、ADOC、SRT、VTT。按文本阅读，支持 UTF-8、带 BOM 的 UTF-16 和 GB18030 回退。

正文、解压选中的 XML 或单张图片分别有 64 MiB 的处理限制。大型文件在 32 位系统上可能更早触及可用内存上限。

## 拆分与导入 NotebookLM

1. 选择「导出」中的每卷 2 万、8 万或 20 万字符。默认 8 万。按 Ctrl + E 选择现有目录，Reader 会创建独立子目录并打开。原文件不变。
2. 导出文件使用 UTF-8，按编号排列，每卷增加书名和序号。程序优先在分卷后半段的标题或换行处断开。超长段落会按 Unicode 字符切开，代码块和表格可能跨卷。PDF、漫画及图片输出按页标注。若仅需原始版面，可直接上传 PDF。
3. 核对正文，点击 NotebookLM 按钮并确认打开 [NotebookLM](https://notebooklm.google.com/)。登录 Google 账号，创建或打开一个笔记本。
4. 选择「添加来源 → 上传文件」，多选刚才生成的 .md。来源较多时可按主题分批上传，实际配额以账号显示为准。Reader 不读取 Google 凭据，也不会自动上传文件。
5. 选中相关来源，试问「按时间顺序列出关键事件，并引述来源和页码」或「列出各章观点和相互矛盾的证据」。点击引用核查，也可以在工作室生成学习资料。修改本地分卷后需重新导入相应文件。

请只上传有权分享的内容。[Google 来源帮助](https://support.google.com/notebooklm/answer/16215270?hl=zh-Hans)

## 命令行批量处理

以下 PowerShell 示例把每本书导出到单独子目录。第四个参数为每卷字符数，可选范围 1000 到 500000。命令不会打开浏览器。

```powershell
$dest = New-Item -ItemType Directory -Force ".\Markdown"
Get-ChildItem ".\Books" -File | ForEach-Object {
    $reader = Start-Process ".\Reader.exe" -ArgumentList ('--export "{0}" "{1}" 80000' -f $_.FullName, $dest.FullName) -PassThru -Wait
    if ($reader.ExitCode -ne 0) { Write-Warning $_.Name }
}
```

## 从 3.2 升级

4.0 聚焦本地阅读和资料整理，独立保存阅读进度。旧版的在线书源、Legado、.ol / .web 缓存和文字编辑没有移植。需要这些功能时可并行使用 [3.2.0](https://github.com/LuckeyInman/Reader/releases/tag/v3.2.0)。
