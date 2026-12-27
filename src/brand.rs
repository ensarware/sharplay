pub const NAME: &str = "Sharplay";
pub const SLOGAN: &str = "Play Music Lightly";
const LOGO: &[u8] = include_bytes!("../assets/sharplay.png");

/// Pencere ve tepsi simgesi için RGBA piksel verisi.
pub fn logo(size: u32) -> Option<(Vec<u8>, u32, u32)> {
    let image = image::load_from_memory(LOGO)
        .ok()?
        .resize(size, size, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let (width, height) = image.dimensions();
    Some((image.into_raw(), width, height))
}
