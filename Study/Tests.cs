using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Threading.Tasks;
using Windows.Storage.Streams;

static class Tests
{
    internal static async Task Run(string dir)
    {
        try
        {
            string text = "第1章\r\n" + new string('界',19993) + "😀\r\n## Part 2\n" + new string('a',40000);
            foreach (int size in new [] {2,17,19999,20000})
            {
                var parts = Documents.Split(text,size).ToArray();
                if (string.Concat(parts) != text || parts.Any(x => x.Length > size || char.IsHighSurrogate(x.Last()) || x.Last()=='\r'))
                    throw new Exception("Split failure");
            }
            string output = Documents.Export(dir,"测试",text,20000);
            if (Directory.GetFiles(output,"*.md").Length < 3) throw new Exception("Export failure");
            string html = Path.Combine(dir,"test.html");
            File.WriteAllText(html,"<h1>Title</h1><script>hidden</script><p>A &amp; B</p>");
            string md = Documents.Read(html);
            if (!md.Contains("# Title") || md.Contains("hidden") || !md.Contains("A & B")) throw new Exception("HTML failure");
            foreach (var kind in new [] {"docx","pptx","odt","fbz"})
            {
                string path = Path.Combine(dir,"book."+kind);
                using (var zip = ZipFile.Open(path,ZipArchiveMode.Create))
                using (var writer = new StreamWriter(zip.CreateEntry(kind=="docx" ? "word/document.xml" :
                    kind=="pptx" ? "ppt/slides/slide1.xml" : kind=="odt" ? "content.xml" : "book.fb2").Open()))
                    writer.Write("<body><p>正文</p></body>");
                if (!Documents.Read(path).Contains("正文")) throw new Exception(kind);
            }
            string source = Path.Combine(dir,"sample.pdf");
            var pdf = await StudyWindow.OpenPdf(source);
            using (var stream = new InMemoryRandomAccessStream())
            {
                await StudyWindow.Render(pdf,0,stream);
                if (stream.Size == 0) throw new Exception("PDF render failure");
            }
#if PDFTEXT
            using (var doc = UglyToad.PdfPig.PdfDocument.Open(source))
                if (!doc.GetPage(1).Text.Contains("Hello")) throw new Exception("PDF text failure");
#endif
        }
        catch (Exception ex) { File.WriteAllText(Path.Combine(dir,"error.txt"),ex.ToString()); Environment.Exit(1); }
    }
}
