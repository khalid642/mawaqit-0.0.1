use image::RgbaImage;

pub fn box_blur(img: &RgbaImage, radius: u32) -> RgbaImage {
    let horiz = blur_horizontal(img, radius);
    blur_vertical(&horiz, radius)
}

fn blur_horizontal(img: &RgbaImage, radius: u32) -> RgbaImage {
    let (width, height) = img.dimensions();
    let mut out = RgbaImage::new(width, height);

    for y in 0..height {
        for x in 0..width {
            let x_start = x.saturating_sub(radius);
            let x_end = (x + radius).min(width - 1);
            let count = (x_end - x_start + 1) as u32;

            let mut sum = [0u32; 4];
            for kx in x_start..=x_end {
                let p = img.get_pixel(kx, y);
                for c in 0..4 {
                    sum[c] += p[c] as u32;
                }
            }

            out.put_pixel(
                x,
                y,
                image::Rgba([
                    (sum[0] / count) as u8,
                    (sum[1] / count) as u8,
                    (sum[2] / count) as u8,
                    (sum[3] / count) as u8,
                ]),
            );
        }
    }
    out
}

fn blur_vertical(img: &RgbaImage, radius: u32) -> RgbaImage {
    let (width, height) = img.dimensions();
    let mut out = RgbaImage::new(width, height);

    for x in 0..width {
        for y in 0..height {
            let y_start = y.saturating_sub(radius);
            let y_end = (y + radius).min(height - 1);
            let count = (y_end - y_start + 1) as u32;

            let mut sum = [0u32; 4];
            for ky in y_start..=y_end {
                let p = img.get_pixel(x, ky);
                for c in 0..4 {
                    sum[c] += p[c] as u32;
                }
            }

            out.put_pixel(
                x,
                y,
                image::Rgba([
                    (sum[0] / count) as u8,
                    (sum[1] / count) as u8,
                    (sum[2] / count) as u8,
                    (sum[3] / count) as u8,
                ]),
            );
        }
    }
    out
}
