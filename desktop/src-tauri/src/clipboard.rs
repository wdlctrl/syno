//! Imagens entre o clipboard do PC, que guarda pixels, e os bytes que vão pela rede.

use image::{codecs::jpeg::JpegEncoder, DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};
use std::io::Cursor;
use syno_protocol::MAX_IMAGE_SIZE;
use tauri::image::Image;

/// PNG; JPEG quando o PNG não caberia em uma mensagem.
pub fn encode(image: &Image<'_>) -> anyhow::Result<(Vec<u8>, &'static str)> {
    let pixels = RgbaImage::from_raw(image.width(), image.height(), image.rgba().to_vec())
        .ok_or_else(|| anyhow::anyhow!("imagem incompleta"))?;
    let image = DynamicImage::ImageRgba8(pixels);
    let mut data = Vec::new();
    image.write_to(&mut Cursor::new(&mut data), ImageFormat::Png)?;
    if data.len() <= MAX_IMAGE_SIZE {
        return Ok((data, "image/png"));
    }
    data.clear();
    JpegEncoder::new_with_quality(&mut data, 90).encode_image(&image.to_rgb8())?;
    anyhow::ensure!(data.len() <= MAX_IMAGE_SIZE, "imagem grande demais");
    Ok((data, "image/jpeg"))
}

/// O formato vem do conteúdo: o que o outro lado declara não conta.
pub fn decode(data: &[u8]) -> anyhow::Result<Image<'static>> {
    let mut decoder = ImageReader::new(Cursor::new(data)).with_guessed_format()?.into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    // As fotos do telefone vêm deitadas, com a rotação anotada à parte.
    image.apply_orientation(orientation);
    let pixels = image.into_rgba8();
    let (width, height) = pixels.dimensions();
    Ok(Image::new_owned(pixels.into_raw(), width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_survives_the_trip() {
        let pixels: Vec<u8> = (0..40 * 30 * 4).map(|i| (i * 7 % 256) as u8).collect();
        let (data, mime) = encode(&Image::new(&pixels, 40, 30)).unwrap();
        let back = decode(&data).unwrap();
        assert_eq!((mime, back.width(), back.height(), back.rgba()), ("image/png", 40, 30, pixels.as_slice()));
        assert!(decode(b"nada").is_err());
    }

    #[test]
    fn sideways_photos_are_turned() {
        let mut jpeg = Vec::new();
        JpegEncoder::new(&mut jpeg).encode_image(&image::RgbImage::new(40, 30)).unwrap();
        // EXIF com orientação 6: girar 90 graus.
        let exif = b"\xff\xe1\x00\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        jpeg.splice(2..2, exif.iter().copied());
        let turned = decode(&jpeg).unwrap();
        assert_eq!((turned.width(), turned.height()), (30, 40));
    }

    /// Ruído não comprime: o PNG passa do limite e precisa virar JPEG.
    #[test]
    fn huge_images_still_fit() {
        let mut x = 1u32;
        let pixels: Vec<u8> = (0..2400 * 2000 * 4).map(|_| { x = x.wrapping_mul(1664525).wrapping_add(1013904223); (x >> 24) as u8 }).collect();
        let (data, mime) = encode(&Image::new(&pixels, 2400, 2000)).unwrap();
        assert!(mime == "image/jpeg" && data.len() <= MAX_IMAGE_SIZE);
    }
}
