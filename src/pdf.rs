use crate::books::Result;
use std::path::Path;
use windows::{
    core::HSTRING,
    Data::Pdf::{PdfDocument, PdfPageRenderOptions},
    Graphics::Imaging::*,
    Media::Ocr::OcrEngine,
    Storage::{StorageFile, Streams::InMemoryRandomAccessStream},
};

#[link(name = "runtimeobject")]
extern "system" {
    fn RoInitialize(mode: u32) -> i32;
    fn RoUninitialize();
}
pub struct Runtime;
impl Runtime {
    pub fn init() -> Result<Self> {
        if unsafe { RoInitialize(1) } < 0 {
            return Err("无法初始化 Windows Runtime".into());
        }
        Ok(Self)
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}

pub struct Frame {
    pub pixels: Vec<u8>,
    pub width: i32,
    pub height: i32,
    pub total: u32,
    pub page: u32,
}
fn open(path: &Path) -> Result<PdfDocument> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.get()?;
    Ok(PdfDocument::LoadFromFileAsync(&file)?.get()?)
}
fn decode(doc: &PdfDocument, index: u32) -> Result<BitmapDecoder> {
    let page = doc.GetPage(index)?;
    let opts = PdfPageRenderOptions::new()?;
    let size = page.Size()?;
    let scale = 2400.0 / size.Width.max(size.Height);
    opts.SetDestinationWidth(((size.Width * scale) as u32).max(1))?;
    opts.SetDestinationHeight(((size.Height * scale) as u32).max(1))?;
    let stream = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&stream, &opts)?.get()?;
    page.Close()?;
    stream.Seek(0)?;
    Ok(BitmapDecoder::CreateAsync(&stream)?.get()?)
}
fn image_ext(ext: &str) -> bool {
    matches!(
        ext,
        "png" | "jpg" | "jpeg" | "bmp" | "gif" | "tif" | "tiff" | "webp"
    )
}
pub fn supported(path: &Path) -> bool {
    let e = crate::books::extension(path);
    matches!(e.as_str(), "pdf" | "cbz") || image_ext(&e)
}
enum Source {
    Pdf(PdfDocument),
    Image,
    Comic(zip::ZipArchive<std::fs::File>, Vec<String>),
}
fn page_key(name: &str) -> String {
    let mut key = String::new();
    let mut num = None;
    for c in name.to_lowercase().chars().chain(['\0']) {
        if let Some(n) = c.to_digit(10) {
            num = Some(
                num.unwrap_or(0u64)
                    .saturating_mul(10)
                    .saturating_add(n as u64),
            )
        } else {
            if let Some(i) = num.take() {
                key.push_str(&format!("{i:020}"))
            }
            key.push(c)
        }
    }
    key
}
fn source(path: &Path) -> Result<(Source, u32)> {
    match crate::books::extension(path).as_str() {
        "pdf" => {
            let doc = open(path)?;
            let count = doc.PageCount()?;
            Ok((Source::Pdf(doc), count))
        }
        "cbz" => {
            let zip = zip::ZipArchive::new(std::fs::File::open(path)?)?;
            if zip.len() > 10000 {
                return Err("漫画页数超过上限".into());
            }
            let mut names: Vec<_> = zip
                .file_names()
                .filter(|s| {
                    !s.starts_with("__MACOSX/") && image_ext(&crate::books::extension(Path::new(s)))
                })
                .map(str::to_owned)
                .collect();
            names.sort_by_cached_key(|n| page_key(n));
            let count = names.len() as u32;
            if count == 0 {
                return Err("CBZ 中没有图片".into());
            }
            Ok((Source::Comic(zip, names), count))
        }
        _ => Ok((Source::Image, 1)),
    }
}
fn page_decoder(src: &mut Source, path: &Path, i: u32) -> Result<BitmapDecoder> {
    use std::io::Read;
    const LIMIT: u64 = 64 * 1024 * 1024;
    let mut bytes = Vec::new();
    match src {
        Source::Pdf(doc) => return decode(doc, i),
        Source::Image => std::fs::File::open(path)?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)?,
        Source::Comic(zip, names) => zip
            .by_name(&names[i as usize])?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)?,
    };
    if bytes.len() as u64 > LIMIT {
        return Err("单张图片超过 64 MiB".into());
    }
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = windows::Storage::Streams::DataWriter::CreateDataWriter(&stream)?;
    writer.WriteBytes(&bytes)?;
    writer.StoreAsync()?.get()?;
    writer.DetachStream()?;
    stream.Seek(0)?;
    Ok(BitmapDecoder::CreateAsync(&stream)?.get()?)
}
fn transform(dec: &BitmapDecoder) -> Result<BitmapTransform> {
    let t = BitmapTransform::new()?;
    let (w, h) = (dec.PixelWidth()?, dec.PixelHeight()?);
    if w as u64 * h as u64 > 100_000_000 || w == 0 || h == 0 {
        return Err("图片尺寸无效".into());
    }
    let max = w.max(h).max(2400);
    t.SetScaledWidth(((w as u64 * 2400 / max as u64) as u32).max(1))?;
    t.SetScaledHeight(((h as u64 * 2400 / max as u64) as u32).max(1))?;
    Ok(t)
}

pub fn render(path: &Path, page: u32) -> Result<Frame> {
    let (mut doc, total) = source(path)?;
    let page = page.min(total.saturating_sub(1));
    let dec = page_decoder(&mut doc, path, page)?;
    let t = transform(&dec)?;
    let data = dec
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Ignore,
            &t,
            ExifOrientationMode::IgnoreExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .get()?
        .DetachPixelData()?;
    let (width, height) = (t.ScaledWidth()? as i32, t.ScaledHeight()? as i32);
    if width <= 0
        || height <= 0
        || width > 2401
        || height > 2401
        || data.len() != (width * height * 4) as usize
    {
        return Err("页面尺寸无效".into());
    }
    Ok(Frame {
        pixels: data.to_vec(),
        width,
        height,
        total,
        page,
    })
}
pub fn extract(path: &Path, mut progress: impl FnMut(u32, u32) -> bool) -> Result<String> {
    let (mut doc, count) = source(path)?;
    #[cfg(feature = "full")]
    let layer = if matches!(doc, Source::Pdf(_)) {
        lopdf::Document::load(path).ok()
    } else {
        None
    };
    let mut out = String::new();
    let mut valid = false;
    let mut engine = None;
    for i in 0..count {
        if !progress(i + 1, count) {
            return Err("导出已取消".into());
        }
        #[cfg(feature = "full")]
        let mut text = layer
            .as_ref()
            .and_then(|d| d.extract_text(&[i + 1]).ok())
            .unwrap_or_default();
        #[cfg(not(feature = "full"))]
        let mut text = String::new();
        if text.trim().is_empty() {
            if engine.is_none() {
                engine = Some(
                    OcrEngine::TryCreateFromUserProfileLanguages()
                        .map_err(|_| "请在 Windows 语言选项中安装 OCR 组件")?,
                )
            }
            let dec = page_decoder(&mut doc, path, i)?;
            let bmp = dec
                .GetSoftwareBitmapTransformedAsync(
                    BitmapPixelFormat::Bgra8,
                    BitmapAlphaMode::Premultiplied,
                    &transform(&dec)?,
                    ExifOrientationMode::IgnoreExifOrientation,
                    ColorManagementMode::DoNotColorManage,
                )?
                .get()?;
            text = engine
                .as_ref()
                .unwrap()
                .RecognizeAsync(&bmp)?
                .get()?
                .Text()?
                .to_string();
            bmp.Close()?;
        }
        if !text.trim().is_empty() {
            valid = true
        } else {
            text = "（本页未识别到文字）".into()
        }
        out.push_str(&format!("## 第 {} 页\n\n{}\n\n", i + 1, text.trim()));
        if out.len() > 64 * 1024 * 1024 {
            return Err("识别文字超过 64 MiB".into());
        }
    }
    if !valid {
        return Err("未识别到文字，请检查 OCR 语言包".into());
    }
    Ok(out)
}
