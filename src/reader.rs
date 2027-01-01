//! The text reader that is part of Windows. Only the picture is read; windows and programs are not asked, and nothing leaves this computer. It
//! misreads some letters and overlooks some words, so nobody may rely on something not being there.
use anyhow::{Context, Result};
use std::sync::{Mutex, OnceLock};
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::core::HSTRING;

/// Words as they were found, with where they are on the picture: left, top, right, bottom.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub at: [f64; 4],
}

pub type Lines = Vec<Vec<Word>>;

/// Chinese letters that it takes for others.
pub fn meant(c: char) -> char {
    match c {
        '囗' => '口',
        '層' => '层',
        '庫' => '库',
        '晷' => '器',
        c => c,
    }
}

/// It reads one picture at a time. Whoever must not wait for somebody else has one of their own.
pub struct Reader(OnceLock<Option<Mutex<OcrEngine>>>);

impl Reader {
    pub const fn new() -> Self {
        Self(OnceLock::new())
    }

    /// The one for Chinese, which reads Latin letters as well, or else for a language of the user's. None: there is none.
    fn engine(&self) -> Option<&Mutex<OcrEngine>> {
        self.0
            .get_or_init(|| {
                let chinese = Language::CreateLanguage(&HSTRING::from("zh-Hans-CN")).and_then(|l| OcrEngine::TryCreateFromLanguage(&l));
                chinese.or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages()).ok().map(Mutex::new)
            })
            .as_ref()
    }

    /// Make it ready, so that the first time does not take longer. Whether there is one.
    pub fn ready(&self) -> bool {
        self.engine().is_some()
    }

    /// All words on a picture of this size.
    pub fn read(&self, px: &[u8], (w, h): (u32, u32)) -> Result<Lines> {
        let engine = self.engine().context("no text reader for this language")?;
        let store = DataWriter::new()?;
        store.WriteBytes(px)?;
        let picture = SoftwareBitmap::CreateCopyFromBuffer(&store.DetachBuffer()?, BitmapPixelFormat::Bgra8, w as i32, h as i32)?;
        let result = engine.lock().unwrap_or_else(|e| e.into_inner()).RecognizeAsync(&picture)?.join()?;
        let mut out = vec![];
        for line in result.Lines()? {
            let mut words = vec![];
            for word in line.Words()? {
                let (text, r) = (word.Text()?.to_string_lossy(), word.BoundingRect()?);
                let [x, y, w, h] = [r.X, r.Y, r.Width, r.Height].map(f64::from);
                words.push(Word { text, at: [x, y, x + w, y + h] });
            }
            out.push(words);
        }
        Ok(out)
    }
}
