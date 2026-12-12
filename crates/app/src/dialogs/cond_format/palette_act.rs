//! Adobe Color Table RGB swatches, public Photoshop File Formats Specification:
//! <https://www.adobe.com/devnet-apps/photoshop/fileformatashtml/#ColorTable>.
use sheaf_core::color::Color;

pub(super) fn parse(bytes: &[u8]) -> Result<Vec<Color>, String> {
    if !matches!(bytes.len(), 768 | 772) {
        return Err("Adobe ACT palettes must contain exactly 768 or 772 bytes.".into());
    }
    let count = if bytes.len() == 772 { usize::from(u16::from_be_bytes([bytes[768], bytes[769]])) } else { 256 };
    if !(1..=256).contains(&count) {
        return Err("Adobe ACT palettes must declare between 1 and 256 colors.".into());
    }
    // ACT swatch import installs RGB colors. Its transparent-image index does not
    // change the opacity of palette entries or preference wells.
    Ok(bytes[..count * 3].as_chunks::<3>().0.iter().map(|rgb| Color::rgb(rgb[0], rgb[1], rgb[2])).collect())
}
