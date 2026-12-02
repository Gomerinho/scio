use thiserror::Error;

#[derive(Debug, Error)]
#[error("reconnaissance de texte Windows indisponible : {0}")]
pub struct OcrError(pub String);

#[cfg(windows)]
mod imp {
    use scio_core::augment_vision::GrayImage;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;

    use super::OcrError;

    #[derive(Debug)]
    pub struct TitleReader {
        engine: OcrEngine,
    }

    impl TitleReader {
        pub fn new() -> Result<Self, OcrError> {
            OcrEngine::TryCreateFromUserProfileLanguages()
                .map(|engine| Self { engine })
                .map_err(|err| OcrError(err.to_string()))
        }

        pub fn read(&self, image: &GrayImage) -> Result<Vec<String>, OcrError> {
            self.recognize(image)
                .map_err(|err| OcrError(err.to_string()))
        }

        fn recognize(&self, image: &GrayImage) -> windows::core::Result<Vec<String>> {
            let writer = DataWriter::new()?;
            writer.WriteBytes(&image.pixels)?;
            let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
                &writer.DetachBuffer()?,
                BitmapPixelFormat::Gray8,
                i32::try_from(image.width).unwrap_or(i32::MAX),
                i32::try_from(image.height).unwrap_or(i32::MAX),
            )?;
            let result = self.engine.RecognizeAsync(&bitmap)?.join()?;
            result
                .Lines()?
                .into_iter()
                .map(|line| Ok(line.Text()?.to_string_lossy()))
                .collect()
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use scio_core::augment_vision::GrayImage;

    use super::OcrError;

    #[derive(Debug)]
    pub struct TitleReader;

    impl TitleReader {
        pub fn new() -> Result<Self, OcrError> {
            Err(OcrError(String::from("plateforme non Windows")))
        }

        pub fn read(&self, _image: &GrayImage) -> Result<Vec<String>, OcrError> {
            Err(OcrError(String::from("plateforme non Windows")))
        }
    }
}

pub use imp::TitleReader;

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use scio_core::augment_vision::GrayImage;
    use scio_core::augment_vision::lexicon::AugmentLexicon;
    use scio_core::augment_vision::title::ocr_image;
    use scio_core::data::builtin::builtin_fallback_db;
    use scio_core::data::types::{AugmentEntry, AugmentPool, AugmentRarity};

    use super::TitleReader;

    const CLIENT_HEIGHT: u32 = 1080;

    fn parse_pgm(bytes: &[u8]) -> Option<GrayImage> {
        let mut parts = bytes.splitn(4, |byte| *byte == b'\n');
        let (_, size, _, pixels) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        let mut dims = std::str::from_utf8(size).ok()?.split(' ');
        Some(GrayImage {
            width: dims.next()?.parse().ok()?,
            height: dims.next()?.parse().ok()?,
            pixels: pixels.to_vec(),
        })
    }

    #[test]
    fn windows_ocr_reads_real_card_titles() {
        let reader = match TitleReader::new() {
            Ok(reader) => reader,
            Err(err) => {
                let required = cfg!(windows) && std::env::var_os("CI").is_some();
                assert!(!required, "{err}");
                return;
            }
        };
        let titles = [
            (
                &include_bytes!("../tests/fixtures/soul_siphon.pgm")[..],
                "Soul Siphon",
            ),
            (
                &include_bytes!("../tests/fixtures/searing_dawn.pgm")[..],
                "Searing Dawn",
            ),
            (
                &include_bytes!("../tests/fixtures/from_beginning_to_end.pgm")[..],
                "From Beginning To End",
            ),
        ];
        let mut db = builtin_fallback_db();
        db.augments.clear();
        let mut english = BTreeMap::new();
        for (id, (_, name)) in (1..).zip(titles) {
            let _ = db.augments.insert(
                id,
                AugmentEntry {
                    id,
                    api_name: format!("fixture_{id}"),
                    name: format!("Nom {id}"),
                    rarity: AugmentRarity::Gold,
                    description: String::new(),
                    tags: Vec::new(),
                    is_aram_mayhem: true,
                    icon: String::new(),
                },
            );
            let _ = english.insert(id, String::from(name));
        }
        let lexicon = AugmentLexicon::new(&db, &english, AugmentPool::Mayhem);
        for (id, (bytes, name)) in (1..).zip(titles) {
            let lines = parse_pgm(bytes)
                .map(|crop| reader.read(&ocr_image(&crop, CLIENT_HEIGHT)))
                .and_then(Result::ok)
                .unwrap_or_default();
            assert_eq!(lexicon.identify(&lines), Some(id), "{name}: {lines:?}");
        }
    }
}
