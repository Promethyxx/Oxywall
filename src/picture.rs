//! What a downloaded file really holds.

use anyhow::Result;

const JXL_SIGNATURES: [&[u8]; 2] = [&[0xFF, 0x0A], b"\0\0\0\x0cJXL \r\n\x87\n"];

/// The extension and the size of the picture held in `bytes`.
pub fn inspect(bytes: &[u8], announced: (u32, u32)) -> Result<(&'static str, (u32, u32))> {
    // JPEG XL cannot be decoded here, so the size given by the source is trusted.
    if JXL_SIGNATURES.iter().any(|s| bytes.starts_with(s)) {
        return Ok(("jxl", announced));
    }
    let extension = match image::guess_format(bytes)? {
        image::ImageFormat::Jpeg => "jpg",
        image::ImageFormat::Png => "png",
        other => anyhow::bail!("unsupported format: {:?}", other),
    };
    let size = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()?
        .into_dimensions()?;
    Ok((extension, size))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(width: u32, height: u32, format: image::ImageFormat) -> Result<Vec<u8>> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(width, height).write_to(&mut bytes, format)?;
        Ok(bytes.into_inner())
    }

    #[test]
    fn inspect_follows_the_content() -> Result<()> {
        let jpeg = encode(16, 8, image::ImageFormat::Jpeg)?;
        assert_eq!(inspect(&jpeg, (0, 0))?, ("jpg", (16, 8)));
        let png = encode(8, 16, image::ImageFormat::Png)?;
        assert_eq!(inspect(&png, (1, 1))?, ("png", (8, 16)));
        for signature in JXL_SIGNATURES {
            assert_eq!(inspect(signature, (64, 36))?, ("jxl", (64, 36)));
        }
        assert!(inspect(b"not an image", (0, 0)).is_err());
        Ok(())
    }
}
