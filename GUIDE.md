# Reader 4.1 · Windows 阅读指南

解压 ZIP，双击 Reader.exe。运行时只需这个文件。支持 Windows 10 2004 及以上版本和 Windows 11。推荐 64 位系统使用 x64。32 位系统请用 x86。

| 版本 | PDF 阅读 | PDF 转 Markdown |
| --- | --- | --- |
| Lite | Windows 原生渲染 | 所有页面使用 Windows OCR |
| Full | Windows 原生渲染 | 优先提取文字层，提取不到文字时尝试 OCR |

两个版本都能阅读 CBZ 和单张图片，转文字依赖 Windows OCR。请在 Windows 设置的语言选项中安装对应语言的文字识别组件。系统根据用户首选语言选择 OCR 引擎。多语言、竖排、分栏和扫描件请先核对结果。

## 打开和阅读

初始窗口为 300 × 500 逻辑像素，随系统 DPI 缩放。窄窗口下可通过菜单和快捷键使用收起的功能。按 Ctrl + O、拖放文件或将文件路径传给 Reader.exe。进入「文件 → 上次阅读」可重新打开上次的书。最近路径、阅读位置和每本书的一个书签保存在本机 %LOCALAPPDATA%\ReaderRust 中。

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

## 在线书源与旧缓存

在「在线 → 选择书源并搜索」中选择站点，输入书名或作者，双击搜索结果。使用顶部下拉框、Ctrl + PgUp 和 Ctrl + PgDn 切换章节。在一章末尾继续按 PgDn 可进入下一章。F5 更新目录，Ctrl + F5 重新获取本章。

「在线 → 导入书源 JSON」接受旧版 Reader 的单个规则对象或规则数组。它会替换自定义列表。可参考 [JSON 示例](https://github.com/LuckeyInman/Reader/blob/v4.1.0/misc/bs.json) 和 [旧版规则说明](https://github.com/LuckeyInman/Reader/blob/v4.1.0/doc/bs.md)。只导入可信的规则。搜索词将发给所选站点。

- 支持 GET、表单 POST、UTF-8 或 GBK 关键词、HTML XPath、常用 JSON 路径和前缀拼接。提供目录及正文翻页、关键词和轻量正则过滤。每次最多处理 50 页目录或 30 页正文。
- 「从目录网址打开」会列出页面链接，尝试从 article、#content 或 .content 读取正文。复杂网站建议使用专用规则。站点改版、登录、验证码或 JavaScript 动态页面可能导致解析失败。
- 在线正文按章缓存到本机。刷新失败时可回退到缓存。打开旧版 .ol 或 .web 文件仅显示已经下载的正文，不会自动恢复旧版网络会话。导出与一键导入按当前已打开内容处理，不会抓取整本连载。

## Legado 手机书架

1. 在手机「阅读」中打开 Web 服务，让电脑和手机接入同一个可信局域网。使用手机上显示的地址。
2. 选择「在线 → Legado 书架」，输入完整地址，例如 `http://192.168.1.100:1122`。双击书名，Reader 会读取目录、当前章和手机端进度。
3. F5 拉取手机进度。F9 把当前章和位置写回手机。位置基于正文首个可见行，排版不同可能产生偏差。
4. 可在「在线」中勾选「本书自动同步进度」。每 10 秒检查一次。两端都更新而位置不同会暂停，此时使用 F5 或 F9 选择要保留的进度。切换书籍、断网或关闭程序后需要重新开启。关闭前若要立即保存，请按 F9 并等到同步完成。

## 编辑文字

打开 TXT、Markdown 或其他纯文本，按 F2 开始编辑。Ctrl + S 保存并回到阅读模式，Ctrl + Shift + S 另存为新的 UTF-8 文件。修改后再次按 F2、打开其他文件或退出，程序会询问是否保存。

保存前检查磁盘内容；如果其他程序已改动原文，请另存为新文件。原地保存尽量保留 UTF-8、UTF-16 BOM、GB18030 与原有换行方式。混合换行会统一。PDF、EPUB、办公文档及在线章节请先导出 Markdown，再编辑副本。

## 拆分与导入 NotebookLM

「导出」菜单提供每卷 2 万、8 万或 20 万字符，默认 8 万。优先在标题或换行处切开，长段落按 Unicode 字符切分。每卷包含书名和序号，PDF 和图片带页码。表格及代码块可能跨卷。

### 个人账号一次性配置

一键导入使用可选的第三方 [notebooklm-py](https://github.com/teng-lin/notebooklm-py)。它不是 Google 官方客户端，可能受网页或接口调整影响。登录状态由该工具在本机管理。请在信任该工具后安装。它的 Python 环境与首次登录需要的浏览器不计入 Reader 压缩包，单独阅读和导出不需要它们。

1. 安装好 uv 后，在 PowerShell 中运行以下命令。如果已安装兼容 CLI，直接登录并查找路径即可。

```powershell
uv tool install "notebooklm-py[browser]"
notebooklm login
(Get-Command notebooklm.exe).Source
```

2. 在 [NotebookLM](https://notebooklm.google.com/) 中创建或打开一个笔记本，复制该笔记本的完整网址。
3. 在 Reader 选择「导出 → 配置目标笔记本」，粘贴网址，选择上面查到的 notebooklm.exe 并确认。使用不同账号时先核对 CLI 登录的账号。

### 一键上传

打开书籍后，点击「导入笔记本」或按 Ctrl + I。配置后该操作会直接上传当前文件的正文或当前在线章节。仅上传有权分享的内容。Reader 自动拆分、依次提交并尝试清理临时分卷。可通过「导出 → 停止提取或导入」在当前页或当前卷完成后停止。

提交成功后到目标笔记本查看来源，等待 Google 完成解析。可勾选相应卷，提问“按章节列出关键论点并标注引用”，点击引用核对。重复导入可能产生重复来源。部分失败时，请先核对已提交卷数和笔记本中实际存在的来源。

### 企业账号

具有 [NotebookLM Enterprise 来源 API](https://docs.cloud.google.com/gemini/enterprise/notebooklm-enterprise/docs/api-notebooks-sources) 权限的用户可直接通过 Google API 导入，不需要第三方 CLI。配置目标时填写 `projects/项目编号/locations/global/notebooks/笔记本ID`，也支持 us 和 eu。用已授权的进程环境变量 `READER_GOOGLE_TOKEN` 向 Reader 提供有效的短期访问令牌。不要把令牌填进网址或笔记本设置。令牌过期后重新授权并重启 Reader。

### 只在本地导出

Ctrl + E 只生成本地 Markdown，不上传。也可以手动在 NotebookLM 的「添加来源 → 上传文件」中多选 .md 或上传原 PDF。[Google 来源帮助](https://support.google.com/notebooklm/answer/16215270?hl=zh-Hans)


## 命令行批量处理

以下 PowerShell 示例把每本书导出到单独子目录。第四个参数为每卷字符数，可选范围 1000 到 500000。命令不会打开浏览器。

```powershell
$dest = New-Item -ItemType Directory -Force ".\Markdown"
Get-ChildItem ".\Books" -File | ForEach-Object {
    $reader = Start-Process ".\Reader.exe" -ArgumentList ('--export "{0}" "{1}" 80000' -f $_.FullName, $dest.FullName) -PassThru -Wait
    if ($reader.ExitCode -ne 0) { Write-Warning $_.Name }
}
```
