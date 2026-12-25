//! Pictures from the network: fetched and decoded off the window's thread, kept within a bound.
//!
//! Rune fetches at most four at once, newest first, and drops one that nobody holds any more. This
//! adds who may be asked, what counts as a picture, and how many are held.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rune::{Image, ImageCache, ImageError, ImageLimits, Waker};
use unmuze_host::net::Client;

const MAX_DOWNLOAD: u64 = 4 * 1024 * 1024;
const MAX_KEPT: usize = 256;
/// Decoded. About three hundred rows, or fifty large ones.
const MAX_KEPT_BYTES: usize = 48 * 1024 * 1024;
/// A picture that failed is asked for again after this, because the network may be back.
const FORGIVEN_AFTER: Duration = Duration::from_secs(120);
/// Sizes are rounded up to this many pixels, so a window that grows does not fetch at every step.
const STEP: f32 = 64.0;

/// The pictures that were drawn last.
pub(crate) struct Thumbs {
    cache: ImageCache,
    client: Client,
    kept: HashMap<[u8; 32], Kept>,
    /// Counts the calls, to know which picture was drawn longest ago.
    calls: u64,
}

struct Kept {
    image: Image,
    used: u64,
    asked: Instant,
    /// The page was drawn without it, and has to be drawn again when it is there.
    awaited: bool,
}

impl Thumbs {
    pub(crate) fn new(client: Client, wake: Waker) -> Self {
        let limits = ImageLimits::new()
            .with_max_side(4096)
            .with_max_pixels(4096 * 4096)
            .with_max_encoded_bytes(MAX_DOWNLOAD)
            .with_first_frame_only(true);
        let cache = ImageCache::new(wake).with_default_limits(limits);
        Self {
            cache,
            client,
            kept: HashMap::new(),
            calls: 0,
        }
    }

    pub(crate) fn get(&mut self, url: &str, size: f32, scale: f32) -> Option<Image> {
        if !url.starts_with("https://") {
            return None;
        }
        let client = self.client.clone();
        let address = url.to_owned();
        self.get_with(url, size * scale, move || {
            client.fetch_bytes(&address, MAX_DOWNLOAD)
        })
    }

    fn get_with(
        &mut self,
        url: &str,
        pixels: f32,
        fetch: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static,
    ) -> Option<Image> {
        let pixels = (pixels / STEP).ceil().max(1.0) * STEP;
        let key = unmuze_host::sha256(format!("{pixels} {url}").as_bytes());
        self.calls += 1;
        if let Some(kept) = self.kept.get_mut(&key) {
            kept.used = self.calls;
            if kept.image.error().is_none() {
                return Some(kept.image.clone());
            }
            if kept.asked.elapsed() < FORGIVEN_AFTER {
                return None;
            }
            // The cache would find the failed one again as long as it is held.
            self.kept.remove(&key);
        }
        let image = self.cache.fetch_keyed_scaled(key, pixels, 1.0, move |_| {
            let bytes = fetch().map_err(ImageError)?;
            if is_picture(&bytes) {
                Ok(Arc::from(bytes))
            } else {
                Err(ImageError("not a JPEG, PNG or WebP picture".to_owned()))
            }
        });
        self.kept.insert(
            key,
            Kept {
                image: image.clone(),
                used: self.calls,
                asked: Instant::now(),
                awaited: true,
            },
        );
        self.tidy();
        Some(image)
    }

    /// Whether a picture came since the last call that a page was drawn without.
    pub(crate) fn arrived(&mut self) -> bool {
        let mut any = false;
        for kept in self.kept.values_mut().filter(|kept| kept.awaited) {
            // Also true for one that failed, which leaves the page as it is.
            kept.awaited = !kept.image.is_ready();
            any |= !kept.awaited && kept.image.error().is_none();
        }
        any
    }

    /// Lets go of the pictures drawn longest ago.
    fn tidy(&mut self) {
        let mut bytes: usize = self
            .kept
            .values()
            .map(|kept| kept.image.decoded_bytes())
            .sum();
        while self.kept.len() > MAX_KEPT || (bytes > MAX_KEPT_BYTES && self.kept.len() > 1) {
            let oldest = self
                .kept
                .iter()
                .min_by_key(|(_, kept)| kept.used)
                .map(|(key, _)| *key);
            let Some(gone) = oldest.and_then(|key| self.kept.remove(&key)) else {
                return;
            };
            bytes = bytes.saturating_sub(gone.image.decoded_bytes());
        }
    }
}

/// The three kinds that sites send. The decoder knows more, and each one more is more to attack.
fn is_picture(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\xff\xd8\xff")
        || bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn thumbs() -> Thumbs {
        Thumbs::new(Client::new(), Arc::new(|| ()))
    }

    /// One pixel, wide enough for the decoder.
    const PNG: &[u8] =
        b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\
        \0\0\0\rIDATx\x9cc\xf8\xcf\xc0\xf0\x1f\0\x05\0\x01\xff\x89\x99=\x1d\0\0\0\0IEND\xaeB`\x82";

    #[test]
    fn a_picture_is_fetched_once_and_then_shared() {
        let mut thumbs = thumbs();
        let fetched = Arc::new(AtomicUsize::new(0));
        let mut get = |pixels: f32| {
            let fetched = Arc::clone(&fetched);
            thumbs.get_with("https://a/b", pixels, move || {
                fetched.fetch_add(1, Ordering::SeqCst);
                Ok(PNG.to_vec())
            })
        };
        let first = get(100.0).unwrap();
        assert_eq!(first.wait(), Ok([1, 1]));
        // 100 and 120 pixels are both drawn from the 128 pixel copy.
        assert_eq!(get(120.0).unwrap().id(), first.id());
        assert_eq!(fetched.load(Ordering::SeqCst), 1);
        assert_ne!(get(129.0).unwrap().id(), first.id());
    }

    #[test]
    fn each_picture_that_comes_is_told_of_once() {
        let mut thumbs = thumbs();
        assert!(!thumbs.arrived());
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let slow = thumbs
            .get_with("https://slow", 64.0, move || {
                wait.recv().map_err(|error| error.to_string())?;
                Ok(PNG.to_vec())
            })
            .unwrap();
        let bad = thumbs
            .get_with("https://bad", 64.0, || Err("no".into()))
            .unwrap();
        assert!(bad.wait().is_err());
        // One that failed changes nothing, and the other one is still on its way.
        assert!(!thumbs.arrived());
        go.send(()).unwrap();
        assert_eq!(slow.wait(), Ok([1, 1]));
        assert!(thumbs.arrived() && !thumbs.arrived());
    }

    /// The head of a picture 5000 pixels a side, which Rune alone would allow. It is refused
    /// before any of it is unpacked.
    #[test]
    fn a_huge_picture_is_not_decoded() {
        let head = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x13\x88\0\0\x13\x88\x08\x06\0\0\0]\x98\x87\xcb\0\0\0\0IDAT";
        let mut thumbs = thumbs();
        let huge = thumbs
            .get_with("https://a", 64.0, || Ok(head.to_vec()))
            .unwrap();
        let error = huge.wait().unwrap_err();
        assert!(error.0.contains("budget"), "{error:?}");
    }

    #[test]
    fn a_failure_is_remembered_for_a_while() {
        let mut thumbs = thumbs();
        let page = || Ok(b"<html>".to_vec());
        let refused = thumbs.get_with("https://a", 64.0, page).unwrap();
        assert!(refused.wait().unwrap_err().0.contains("not a JPEG"));
        drop(refused);
        let again = || -> Result<Vec<u8>, String> { panic!("asked too soon") };
        assert!(thumbs.get_with("https://a", 64.0, again).is_none());
        let kept = thumbs.kept.values_mut().next().unwrap();
        kept.asked = Instant::now().checked_sub(FORGIVEN_AFTER).unwrap();
        let later = thumbs
            .get_with("https://a", 64.0, || Ok(PNG.to_vec()))
            .unwrap();
        assert_eq!(later.wait(), Ok([1, 1]));
    }

    #[test]
    fn the_ones_drawn_longest_ago_go_first() {
        let mut thumbs = thumbs();
        let mut get = |n: usize| {
            thumbs.get_with(&format!("https://{n}"), 64.0, || Err("no".into()));
            thumbs.kept.len()
        };
        for n in 0..MAX_KEPT {
            assert_eq!(get(n), n + 1);
        }
        get(0);
        assert_eq!(get(MAX_KEPT), MAX_KEPT);
        let has = |n: usize| {
            thumbs
                .kept
                .contains_key(&unmuze_host::sha256(format!("64 https://{n}").as_bytes()))
        };
        assert!(has(0) && !has(1) && has(2) && has(MAX_KEPT));
    }

    #[test]
    fn large_pictures_leave_before_there_are_many() {
        let mut thumbs = thumbs();
        let side = 2048_u32;
        for used in 1..=5_u8 {
            let pixels = vec![0; side as usize * side as usize * 4];
            let image = thumbs.cache.rgba(side, side, pixels);
            assert_eq!(image.wait(), Ok([side, side]));
            // With a smaller copy of itself, which Rune keeps beside it.
            assert!(image.decoded_bytes() > MAX_KEPT_BYTES / 3);
            let asked = Instant::now();
            let kept = Kept {
                image,
                used: used.into(),
                asked,
                awaited: false,
            };
            thumbs.kept.insert([used; 32], kept);
        }
        thumbs.calls = 5;
        thumbs.get_with("https://a", 64.0, || Err("no".into()));
        let bytes: usize = thumbs.kept.values().map(|k| k.image.decoded_bytes()).sum();
        // The one that was just asked for has not come yet.
        assert!(bytes <= MAX_KEPT_BYTES, "{bytes}");
        let has = |used: u8| thumbs.kept.contains_key(&[used; 32]);
        assert!(!has(3) && has(4) && has(5));
        assert_eq!(thumbs.kept.len(), 3);
    }

    #[test]
    fn only_https_and_only_pictures() {
        let mut thumbs = thumbs();
        for url in [
            "",
            "http://a/b.png",
            "file:///a.png",
            "/a.png",
            "data:image/png;base64,",
        ] {
            assert!(thumbs.get(url, 64.0, 1.0).is_none(), "{url}");
        }
        assert!(is_picture(PNG));
        assert!(is_picture(b"\xff\xd8\xff\xe0") && is_picture(b"RIFF\0\0\0\0WEBPVP8 "));
        for other in [&b""[..], b"<svg/>", b"GIF89a", b"RIFF\0\0\0\0WAVE", b"%PDF"] {
            assert!(!is_picture(other));
        }
    }
}
