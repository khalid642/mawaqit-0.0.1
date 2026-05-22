#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use crate::blur::box_blur;

    #[test]
    fn box_blur_preserves_dimensions() {
        let img = RgbaImage::new(100, 100);
        let blurred = box_blur(&img, 5);
        assert_eq!(blurred.dimensions(), (100, 100));
    }

    #[test]
    fn box_blur_darkens_white() {
        let mut img = RgbaImage::new(50, 50);

        for (x, y, pixel) in img.enumerate_pixels_mut() {
            if x == 0 || x == 49 || y == 0 || y == 49 {
                *pixel = Rgba([0, 0, 0, 255]);
            } else {
                *pixel = Rgba([255, 255, 255, 255]);
            }
        }

        let blurred = box_blur(&img, 3);
        let center = blurred.get_pixel(25, 25);
        assert!(
            center[0] > 200,
            "Center pixel R should be near white (>200), got {}",
            center[0]
        );
    }

    #[test]
    fn overlay_window_creates_without_panic() {
        if std::env::var("DISPLAY").is_err() {
            eprintln!("DISPLAY not set — skipping overlay_window_creates_without_panic");
            return;
        }
        let win = crate::x11::OverlayWindow::new()
            .expect("OverlayWindow::new() should not fail with DISPLAY set");
        let (w, h) = win.dimensions();
        assert!(w > 0, "width should be > 0");
        assert!(h > 0, "height should be > 0");
    }

    #[test]
    fn grab_and_ungrab() {
        if std::env::var("DISPLAY").is_err() {
            eprintln!("DISPLAY not set — skipping grab_and_ungrab");
            return;
        }
        let win = crate::x11::OverlayWindow::new().expect("OverlayWindow::new()");
        win.grab_input().expect("grab_input() should succeed");
        win.ungrab_input();
    }
}
