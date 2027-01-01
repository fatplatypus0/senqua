//! Cover art: the standard YouTube thumbnail CDN, decoded into egui textures,
//! with a small capped cache.
use egui::ColorImage;

/// Cover art URL for a video id. The `https://i.ytimg.com/vi/{id}/{name}.jpg`
/// pattern and the `hqdefault` variant are verified from yt-dlp master
/// (`yt_dlp/extractor/youtube/_video.py`, thumbnail construction).
pub fn cover_url(id: &str) -> String {
    format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")
}

/// Decode jpg/png bytes into an RGBA image egui can upload as a texture.
pub fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

/// Small texture cache keyed by video id; evicts the oldest entry past `cap`.
pub struct TextureCache {
    entries: Vec<(String, egui::TextureHandle)>,
    cap: usize,
}

impl TextureCache {
    pub fn new(cap: usize) -> Self {
        TextureCache {
            entries: Vec::new(),
            cap,
        }
    }

    pub fn get(&self, id: &str) -> Option<&egui::TextureHandle> {
        self.entries
            .iter()
            .find(|(k, _)| k == id)
            .map(|(_, t)| t)
    }

    pub fn put(&mut self, ctx: &egui::Context, id: &str, img: ColorImage) {
        if self.get(id).is_some() {
            return;
        }
        let t = ctx.load_texture(format!("cover/{id}"), img, egui::TextureOptions::LINEAR);
        self.entries.insert(0, (id.to_string(), t));
        while self.entries.len() > self.cap {
            self.entries.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_url_pattern() {
        assert_eq!(
            cover_url("abc123"),
            "https://i.ytimg.com/vi/abc123/hqdefault.jpg"
        );
    }

    #[test]
    fn decode_round_trips_a_png() {
        // Encode a small image with the same decoder crate, then decode it.
        let dynimg = image::DynamicImage::new_rgb8(4, 3);
        let mut buf = std::io::Cursor::new(Vec::new());
        dynimg
            .write_to(&mut buf, image::ImageFormat::Png)
            .expect("png encode");
        let img = decode(buf.get_ref()).expect("decode");
        assert_eq!(img.resolution(), [4, 3]);
        assert_eq!(decode(b"not an image"), None);
    }
}
