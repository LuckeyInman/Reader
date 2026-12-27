# Reader · Rust for Windows

[下载最新版](https://github.com/LuckeyInman/Reader/releases/latest) · [阅读、分卷和 NotebookLM 导入](GUIDE.md) · [版本记录](CHANGELOG.md)

Reader 4.1 是用 Rust 和 Win32 编写的本地与在线电子书阅读器。解压后只需运行 Reader.exe，不用另装 .NET、浏览器内核或 PDF 阅读器。适用于 Windows 10 2004 及以上版本和 Windows 11。

| 选择 | 功能 |
| --- | --- |
| x64 Full | 推荐。优先提取 PDF 文字层，空白页尝试 Windows OCR |
| x64 Lite | 包更小。阅读 PDF 使用系统渲染，转为文字依赖 Windows OCR |
| x86 Full / Lite | 适合 32 位 Windows |

- 打开 EPUB、MOBI、AZW3、FB2、TXT、Markdown、PDF、CBZ、图片、HTML、DOCX、ODT、PPTX 等。具体限制见[格式列表](GUIDE.md#文件支持)。
- 使用目录、正文查找、书签、进度恢复、全屏、夜间纸色和自动翻页。工具栏随宽度换行，正文栏限制最大行宽，适配多显示器 DPI。
- Ctrl + E 导出 UTF-8 Markdown，每卷约 2、8 或 20 万字符。可在 Windows 上用命令行批量转换。
- 默认 300 × 500 逻辑像素。F2 编辑文本，Ctrl + S 保存。支持旧版书源规则、Legado 书架与双向进度同步。
- 配置一次目标笔记本后按 Ctrl + I 自动分卷并提交到 NotebookLM。个人账号需另装并登录第三方 notebooklm-py。企业账号可使用官方 API。详见 [使用指南](GUIDE.md)。

## 构建和测试

使用 Windows、Rust stable MSVC、Visual Studio 2022 C++ 桌面开发组件、Windows SDK。运行测试前用 Python 3 生成不含第三方内容的 PDF、CBZ 样例。

```powershell
$env:RUSTFLAGS = "-C target-feature=+crt-static"
python sample.py .
cargo test --locked
cargo test --locked --no-default-features
cargo build --locked --release
# Lite
cargo build --locked --release --no-default-features
```

也可运行 rebuild.bat 生成两种架构的四个便携版。CI 会验证窗口启动、文档打开、Markdown 导出和 PDF 渲染。可执行文件只在 Windows 上构建，Linux 上可用 cargo test 测试通用解析逻辑。

## 代码结构

| 路径 | 用途 |
| --- | --- |
| src/main.rs、src/ui.rs | Rust 入口、命令行工具、原生窗口和后台任务 |
| src/http.rs、src/online.rs、src/xpath.c | WinHTTP、Legado、网页书源与 libxml2 接口 |
| src/ui/ | 编辑、导入、书架操作和对话框 |
| src/books.rs | 编码、压缩文档、EPUB 书脊、Markdown 分卷 |
| src/pdf.rs | Windows PDF、位图、CBZ、OCR 与 Full 版文字提取 |
| src/kindle.rs、build.rs | 对接项目既有 libmobi、libxml2、miniz，嵌入应用图标和清单 |
| Reader、Study、Reader.sln | 保留的 3.x 源码。4.1 构建只沿用 Reader/res/book.ico，不依赖旧版程序 |
| README-v3.md、rebuild-v3.bat | 旧版说明与构建脚本 |

## 版本范围

可打开旧版 .ol / .web 中已经缓存的正文。3.x 与 Rust 版的本地阅读进度独立保存。新在线书籍通过「在线」菜单打开。

感谢上游 [binbyu/Reader](https://github.com/binbyu/Reader) 和原作者的工作。原项目版权声明与使用限制见 [3.x 说明](README-v3.md)。请仅处理和上传有权使用的内容。
