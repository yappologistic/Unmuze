//! Rune, with only the parts that Unmuze uses: the manifest beside this file says which, and why
//! this crate is there at all.

pub use real::*;

#[cfg(test)]
mod tests {
    use super::*;

    /// Without its part of Rune, asking for a folder compiles and always fails.
    #[test]
    fn the_dialogs_of_the_system_are_in_there() {
        let _ = FileDialogs::native();
    }

    /// A kind that is missing would leave its covers grey, with no word about it.
    #[test]
    fn the_pictures_that_sites_send_are_understood() {
        let cache = ImageCache::new(std::sync::Arc::new(|| ()));
        let size = |bytes: &'static [u8]| cache.load(bytes).wait().ok();
        assert_eq!(size(include_bytes!("red.jpg")), Some([3, 2]));
        assert_eq!(
            size(include_bytes!("../../../assets/icon/32.png")),
            Some([32, 32])
        );
        assert!(size(include_bytes!("../../../assets/hero.webp")).is_some());
        assert_eq!(size(b"<svg/>"), None);
    }

    /// Every other crate that got the real one would switch all of its parts on again.
    #[test]
    fn nobody_else_gets_the_real_one() {
        let lock = include_str!("../../../Cargo.lock");
        let real = |package: &&str| package.contains("\n \"rune 0.0.1\",\n");
        let askers: Vec<&str> = lock
            .split("[[package]]\nname = ")
            .filter(real)
            .filter_map(|package| package.lines().next())
            .collect();
        assert_eq!(askers, ["\"rune\""]);
    }
}
