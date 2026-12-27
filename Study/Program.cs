using System;
using System.IO;
using System.Diagnostics;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Windows.Data.Pdf;
using Windows.Graphics.Imaging;
using Windows.Media.Ocr;
using Windows.Storage;
using Windows.Storage.Streams;

class StudyWindow : Window
{
    readonly WrapPanel tools = new WrapPanel { Margin = new Thickness(10) };
    readonly TextBlock status = new TextBlock { Margin = new Thickness(16,8,16,12), TextWrapping = TextWrapping.Wrap };
    readonly TextBox content = new TextBox { IsReadOnly = true, TextWrapping = TextWrapping.Wrap,
        VerticalScrollBarVisibility = ScrollBarVisibility.Auto, MaxWidth = 900, Padding = new Thickness(24),
        FontSize = 18, BorderThickness = new Thickness(0), Background = Brushes.FloralWhite };
    readonly Image image = new Image { Stretch = Stretch.Uniform, VerticalAlignment = VerticalAlignment.Top };
    readonly ScrollViewer view = new ScrollViewer { VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
    readonly ComboBox sizes = new ComboBox { ItemsSource = new [] {"2 万字符","8 万字符","20 万字符"}, SelectedIndex = 1,
        Margin = new Thickness(3), VerticalContentAlignment = VerticalAlignment.Center };
    readonly TextBox number = new TextBox { Width = 54, Margin = new Thickness(3), VerticalContentAlignment = VerticalAlignment.Center };
    readonly string path;
    PdfDocument pdf;
    int page;
    double zoom = 1;
    bool busy;

    [STAThread]
    static int Main(string[] args)
    {
        if (args.Length == 2 && args[0] == "--test") { Tests.Run(args[1]).GetAwaiter().GetResult(); return 0; }
        if (args.Length != 1 || !File.Exists(args[0])) return 1;
        return new Application().Run(new StudyWindow(Path.GetFullPath(args[0])));
    }

    StudyWindow(string source)
    {
        path = source;
        Title = Path.GetFileName(path) + "   ·   Reader";
        Width = Math.Min(1020,SystemParameters.WorkArea.Width);
        Height = Math.Min(840,SystemParameters.WorkArea.Height);
        MinWidth = 360; MinHeight = 340;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        Background = new SolidColorBrush(Color.FromRgb(235,240,244));
        FontSize = 14;
        var root = new DockPanel();
        DockPanel.SetDock(tools,Dock.Top);
        DockPanel.SetDock(status,Dock.Bottom);
        root.Children.Add(tools); root.Children.Add(status);
        bool isPdf = Path.GetExtension(path).Equals(".pdf",StringComparison.OrdinalIgnoreCase);
        if (isPdf)
        {
            view.Content = image;
            root.Children.Add(view);
            Button("上一页", () => ShowPage(page-1));
            tools.Children.Add(number);
            Button("跳转", () => ShowPage(int.TryParse(number.Text,out int n) ? n-1 : page));
            Button("下一页", () => ShowPage(page+1));
        }
        else root.Children.Add(content);
        Button("缩小", () => Zoom(-1));
        Button("放大", () => Zoom(1));
        tools.Children.Add(sizes);
        Button("拆分导出 Markdown", Export);
        Button("NotebookLM 使用与导入", Guide);
        Content = root;
        Loaded += async (s,e) => await Run(async () => {
            if (isPdf)
            {
                pdf = await OpenPdf(path);
                await ShowPage(0);
            }
            else
            {
                content.Text = await Task.Run(() => Documents.Read(path));
                status.Text = content.Text.Length.ToString("N0") + " 字符  ·  可选中复制正文";
            }
        });
    }

    void Button(string title, Func<Task> action)
    {
        var button = new Button { Content = title, Margin = new Thickness(3), Padding = new Thickness(10,6,10,6) };
        button.Click += async (s,e) => await Run(action);
        tools.Children.Add(button);
    }

    async Task Run(Func<Task> action)
    {
        if (busy) return;
        busy = true; tools.IsEnabled = false;
        try { await action(); }
        catch (Exception ex) { status.Text = "操作失败  ·  " + ex.Message; }
        finally { tools.IsEnabled = true; busy = false; }
    }

    async Task Zoom(int direction)
    {
        if (pdf == null) content.FontSize = Math.Max(12,Math.Min(48,content.FontSize+direction*2));
        else { zoom = Math.Max(.5,Math.Min(3,zoom+direction*.25)); await ShowPage(page); }
    }

    internal static async Task<PdfDocument> OpenPdf(string path) =>
        await PdfDocument.LoadFromFileAsync(await StorageFile.GetFileFromPathAsync(path));

    internal static async Task Render(PdfDocument pdf, int index, InMemoryRandomAccessStream stream)
    {
        using (var p = pdf.GetPage((uint)index))
        {
            double scale = 2400 / Math.Max(p.Size.Width,p.Size.Height);
            await p.RenderToStreamAsync(stream,new PdfPageRenderOptions {
                DestinationWidth = (uint)Math.Max(1,p.Size.Width*scale),
                DestinationHeight = (uint)Math.Max(1,p.Size.Height*scale) });
            stream.Seek(0);
        }
    }

    async Task ShowPage(int target)
    {
        if (pdf == null) return;
        int index = Math.Max(0,Math.Min((int)pdf.PageCount-1,target));
        using (var stream = new InMemoryRandomAccessStream())
        {
            await Render(pdf,index,stream);
            using (var data = stream.AsStreamForRead())
            {
                var bitmap = new BitmapImage();
                bitmap.BeginInit(); bitmap.CacheOption = BitmapCacheOption.OnLoad;
                bitmap.StreamSource = data; bitmap.EndInit();
                image.Source = bitmap;
            }
        }
        page = index;
        number.Text = (page+1).ToString();
        view.HorizontalScrollBarVisibility = zoom > 1 ? ScrollBarVisibility.Auto : ScrollBarVisibility.Disabled;
        image.Width = zoom == 1 ? double.NaN : Math.Max(100,view.ActualWidth-22)*zoom;
        view.ScrollToHome();
        status.Text = $"第 {page+1} / {pdf.PageCount} 页   ·   {zoom:P0}   ·   100% 适应窗口宽度";
    }

    async Task<string> Recognize(int index, OcrEngine engine)
    {
        if (engine == null) throw new InvalidOperationException("请在 Windows 语言设置中安装对应的 OCR 语言包。");
        using (var stream = new InMemoryRandomAccessStream())
        {
            await Render(pdf,index,stream);
            var decoder = await Windows.Graphics.Imaging.BitmapDecoder.CreateAsync(stream);
            using (var bitmap = await decoder.GetSoftwareBitmapAsync(BitmapPixelFormat.Bgra8,BitmapAlphaMode.Premultiplied))
                return (await engine.RecognizeAsync(bitmap)).Text;
        }
    }

    async Task<string> PdfText()
    {
        var engine = OcrEngine.TryCreateFromUserProfileLanguages();
        var output = new StringBuilder();
        int empty = 0;
#if PDFTEXT
        using (var document = await Task.Run(() => UglyToad.PdfPig.PdfDocument.Open(path)))
#endif
        for (int i=0; i<pdf.PageCount; i++)
        {
            status.Text = $"正在提取第 {i+1} / {pdf.PageCount} 页";
            string text = "";
#if PDFTEXT
            int n = i+1;
            text = await Task.Run(() => UglyToad.PdfPig.DocumentLayoutAnalysis.TextExtractor.ContentOrderTextExtractor.GetText(document.GetPage(n)));
#endif
            if (String.IsNullOrWhiteSpace(text)) text = await Recognize(i,engine);
            if (String.IsNullOrWhiteSpace(text)) empty++;
            output.AppendLine($"## 第 {i+1} 页").AppendLine().AppendLine(text).AppendLine();
        }
        if (empty == pdf.PageCount) throw new InvalidDataException("没有识别到文字。请检查 PDF 与 OCR 语言包。");
        if (empty > 0) MessageBox.Show($"有 {empty} 页未识别到文字。请按页码核对原文。");
        return output.ToString();
    }

    async Task Export()
    {
        using (var picker = new System.Windows.Forms.FolderBrowserDialog { Description = "选择 Markdown 分卷的保存位置" })
        {
            if (picker.ShowDialog() != System.Windows.Forms.DialogResult.OK) return;
            string text = pdf == null ? content.Text : await PdfText();
            int limit = new [] {20000,80000,200000}[sizes.SelectedIndex];
            string parent = picker.SelectedPath;
            var dir = await Task.Run(() => Documents.Export(parent,Path.GetFileNameWithoutExtension(path),text,limit));
            status.Text = "已保存到 " + dir;
            Process.Start("explorer.exe","\"" + dir + "\"");
            await Guide();
        }
    }

    Task Guide()
    {
        if (MessageBox.Show(this,"1. 先拆分导出，核对 Markdown 内容。\n2. 登录 NotebookLM，创建或打开笔记本。\n3. 点击添加来源，上传文件，多选导出的 .md。也可直接上传 PDF。\n4. 选中来源，提问“按章节总结并引用原文”，或在工作室生成学习资料。\n\n仅上传有权分享的内容。Reader 不会自动上传。现在打开网站吗？",
            "NotebookLM",MessageBoxButton.YesNo) == MessageBoxResult.Yes)
            Process.Start("https://notebooklm.google.com/");
        return Task.CompletedTask;
    }
}
