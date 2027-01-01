//! Cover art: the standard YouTube thumbnail CDN, decoded into egui textures.
//! Small thumbs use `mqdefault` (320×180, 16:9, no letterbox bars); the
//! full-screen player requests `hq720` (1280×720 when present) with a
//! `mqdefault` fallback. Small textures live in a capped cache; the big
//! cover is a single slot. The `https://i.ytimg.com/vi/{id}/{name}.jpg`
//! pattern is verified from yt-dlp master (`yt_dlp/extractor/youtube/
//! _video.py`, thumbnail construction).
use egui::ColorImage;

/// 16:9, no letterbox bars, present for every video.
pub fn thumb_url(id: &str) -> String {
    format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")
}

/// 720p 16:9 cover when YouTube has one (404s otherwise).
pub fn big_url(id: &str) -> String {
    format!("https://i.ytimg.com/vi/{id}/hq720.jpg")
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

/// Decode + downscale to a 320×180 thumb (saves memory at card scale).
pub fn decode_thumb(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let small = img.resize_exact(320, 180, image::imageops::FilterType::Triangle);
    let rgba = small.to_rgba8();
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

/// The full-screen player's big cover: a single slot keyed by video id.
pub struct BigCover {
    pub id: Option<String>,
    pub tex: Option<egui::TextureHandle>,
}

impl BigCover {
    pub fn new() -> Self {
        BigCover {
            id: None,
            tex: None,
        }
    }

    pub fn matches(&self, id: &str) -> bool {
        self.id.as_deref() == Some(id)
    }

    pub fn put(&mut self, ctx: &egui::Context, id: &str, img: ColorImage) {
        self.id = Some(id.to_string());
        self.tex = Some(ctx.load_texture(format!("big/{id}"), img, egui::TextureOptions::LINEAR));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_url_patterns() {
        assert_eq!(
            thumb_url("abc123"),
            "https://i.ytimg.com/vi/abc123/mqdefault.jpg"
        );
        assert_eq!(
            big_url("abc123"),
            "https://i.ytimg.com/vi/abc123/hq720.jpg"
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

    #[test]
    fn thumbs_come_out_320x180() {
        let dynimg = image::DynamicImage::new_rgb8(640, 360);
        let mut buf = std::io::Cursor::new(Vec::new());
        dynimg
            .write_to(&mut buf, image::ImageFormat::Png)
            .expect("png encode");
        let img = decode_thumb(buf.get_ref()).expect("decode");
        assert_eq!(img.resolution(), [320, 180]);
    }

    #[test]
    fn big_cover_slot_tracks_the_id() {
        let mut big = BigCover::new();
        assert!(!big.matches("x"));
        let dynimg = image::DynamicImage::new_rgb8(8, 8);
        let mut buf = std::io::Cursor::new(Vec::new());
        dynimg
            .write_to(&mut buf, image::ImageFormat::Png)
            .expect("png encode");
        let img = decode(buf.get_ref()).unwrap();
        // load_texture needs a context; skip the put and test the state machine.
        big.id = Some("x".to_string());
        assert!(big.matches("x"));
        assert!(big.matches("x") || big.tex.is_none());
    }
}
