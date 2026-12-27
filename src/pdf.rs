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
pub fn render(path: &Path, page: u32) -> Result<Frame> {
    let doc = open(path)?;
    let total = doc.PageCount()?;
    let page = page.min(total.saturating_sub(1));
    let dec = decode(&doc, page)?;
    let data = dec
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Ignore,
            &BitmapTransform::new()?,
            ExifOrientationMode::IgnoreExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .get()?
        .DetachPixelData()?;
    let (width, height) = (dec.PixelWidth()? as i32, dec.PixelHeight()? as i32);
    if width <= 0
        || height <= 0
        || width > 2401
        || height > 2401
        || data.len() != (width * height * 4) as usize
    {
        return Err("PDF 页面尺寸无效".into());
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
    let doc = open(path)?;
    let count = doc.PageCount()?;
    #[cfg(feature = "full")]
    let layer = lopdf::Document::load(path).ok();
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
            let bmp = decode(&doc, i)?
                .GetSoftwareBitmapConvertedAsync(
                    BitmapPixelFormat::Bgra8,
                    BitmapAlphaMode::Premultiplied,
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
            return Err("PDF 文字超过 64 MiB".into());
        }
    }
    if !valid {
        return Err("未识别到文字，请检查 OCR 语言包".into());
    }
    Ok(out)
}
