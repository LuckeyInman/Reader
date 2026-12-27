using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml;
using System.Xml.Linq;
using HtmlAgilityPack;

static class Documents
{
    const int Limit = 64 * 1024 * 1024;
    public static string Read(string path)
    {
        string ext = Path.GetExtension(path).ToLowerInvariant();
        if (ext == ".docx" || ext == ".odt" || ext == ".pptx" || ext == ".fb2z" || ext == ".fbz")
        {
            using (var zip = ZipFile.OpenRead(path))
            {
                var parts = zip.Entries.Where(e =>
                    ext == ".docx" ? e.FullName == "word/document.xml" :
                    ext == ".odt" ? e.FullName == "content.xml" :
                    ext == ".pptx" ? Regex.IsMatch(e.FullName, @"^ppt/slides/slide\d+\.xml$") :
                    e.Name.EndsWith(".fb2", StringComparison.OrdinalIgnoreCase))
                    .OrderBy(e => e.Name.Length).ThenBy(e => e.Name, StringComparer.Ordinal).ToList();
                if (parts.Count == 0 || parts.Count > 3000 || parts.Sum(e => e.Length) > Limit)
                    throw new InvalidDataException("未找到正文，或解压后的正文超过 64 MiB。");
                var output = new StringBuilder();
                foreach (var part in parts)
                using (var stream = part.Open())
                {
                    if (ext == ".pptx") output.AppendLine("## " + Path.GetFileNameWithoutExtension(part.Name));
                    output.AppendLine(XmlText(stream));
                }
                return output.ToString();
            }
        }
        if (new FileInfo(path).Length > Limit) throw new IOException("正文文件超过 64 MiB。");
        if (ext == ".fb2" || ext == ".fodt")
            using (var stream = File.OpenRead(path)) return XmlText(stream);
        string text;
        try { text = File.ReadAllText(path, new UTF8Encoding(false, true)); }
        catch (DecoderFallbackException) { text = File.ReadAllText(path, Encoding.GetEncoding(54936)); }
        if (ext == ".html" || ext == ".htm" || ext == ".xhtml")
        {
            var doc = new HtmlDocument { OptionMaxNestedChildNodes = 256 };
            doc.LoadHtml(text);
            var output = new StringBuilder();
            Html(doc.DocumentNode.SelectSingleNode("//body") ?? doc.DocumentNode, output);
            return output.ToString();
        }
        return text;
    }

    static string XmlText(Stream input)
    {
        using (var reader = XmlReader.Create(input, new XmlReaderSettings {
            DtdProcessing = DtdProcessing.Prohibit, XmlResolver = null, MaxCharactersInDocument = Limit }))
        {
            var doc = XDocument.Load(reader);
            var output = new StringBuilder();
            foreach (var p in doc.Descendants().Where(x => x.Name.LocalName == "p" || x.Name.LocalName == "h"))
            {
                bool heading = p.Name.LocalName == "h" || p.Parent?.Name.LocalName == "title" ||
                    p.Descendants().Any(x => x.Name.LocalName == "pStyle" &&
                        x.Attributes().Any(a => a.Value.StartsWith("Heading", StringComparison.OrdinalIgnoreCase)));
                if (heading) output.Append("## ");
                output.AppendLine(p.Value).AppendLine();
            }
            return output.ToString();
        }
    }

    static void Html(HtmlNode node, StringBuilder output)
    {
        if (node.NodeType == HtmlNodeType.Text)
        {
            output.Append(HtmlEntity.DeEntitize(node.InnerText));
            return;
        }
        if (new [] {"style","script","head","noscript","svg"}.Contains(node.Name)) return;
        bool title = Regex.IsMatch(node.Name, "^h[1-6]$");
        if (title) output.AppendLine().Append(new string('#', node.Name[1]-'0')).Append(' ');
        if (node.Name == "li") output.AppendLine().Append("- ");
        foreach (var child in node.ChildNodes) Html(child, output);
        if (title || node.Name == "br" || node.Name == "p" || node.Name == "div" || node.Name == "tr")
            output.AppendLine();
    }

    // Preserve every UTF-16 unit, preferring headings and paragraph boundaries.
    public static IEnumerable<string> Split(string text, int limit)
    {
        if (limit < 2) throw new ArgumentOutOfRangeException();
        for (int start = 0; start < text.Length;)
        {
            int end = start + Math.Min(limit, text.Length-start);
            if (end < text.Length)
            {
                int line = -1;
                for (int i = end; i > start + limit/2; --i)
                {
                    if (text[i-1] != '\n') continue;
                    if (line < 0) line = i;
                    if (text[i] == '#' || text[i] == '第') { line = i; break; }
                }
                if (line > start) end = line;
                if (char.IsHighSurrogate(text[end-1]) || (text[end-1] == '\r' && text[end] == '\n')) end--;
            }
            yield return text.Substring(start, end-start);
            start = end;
        }
    }

    public static string Export(string folder, string name, string text, int limit)
    {
        if (String.IsNullOrWhiteSpace(text)) throw new InvalidDataException("没有可导出的正文。");
        string dir = Path.Combine(folder, "Reader-" + Guid.NewGuid().ToString("N").Substring(0,12));
        Directory.CreateDirectory(dir);
        int n = 0;
        string prefix = name.Length > 48 ? name.Substring(0,char.IsHighSurrogate(name[47]) ? 47 : 48).TrimEnd() : name;
        foreach (var part in Split(text,limit))
        {
            string label = (++n).ToString("D4");
            using (var file = new FileStream(Path.Combine(dir, "R-" + prefix + "-" + label + ".md"), FileMode.CreateNew))
            using (var writer = new StreamWriter(file, new UTF8Encoding(false)))
            {
                writer.WriteLine("# " + name + " · " + label + "\n");
                writer.Write(part);
            }
        }
        return dir;
    }
}
