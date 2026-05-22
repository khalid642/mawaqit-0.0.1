use anyhow::Context;
use mawaqit_shared::types::OverlayMode;

slint::include_modules!();

pub struct SlintOverlay {
    window: OverlayRoot,
}

impl SlintOverlay {
    pub fn new(
        bg_image: image::RgbaImage,
        mode: OverlayMode,
        locked: bool,
    ) -> anyhow::Result<Self> {
        let window = OverlayRoot::new().context("create Slint OverlayRoot")?;

        let (width, height) = bg_image.dimensions();
        let mut pixel_buf =
            slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(width, height);
        pixel_buf
            .make_mut_bytes()
            .copy_from_slice(bg_image.as_raw());
        let slint_image = slint::Image::from_rgba8(pixel_buf);

        window.set_background_image(slint_image);
        window.set_locked(locked);

        let label: slint::SharedString = match mode {
            OverlayMode::Jamah => "Jamah".into(),
            OverlayMode::Eyecare => "Eye Care".into(),
            OverlayMode::Zikr => "Zikr".into(),
            OverlayMode::Reminder => "Reminder".into(),
        };
        window.set_mode_label(label);

        let weak = window.as_weak();
        window.on_dismiss(move || {
            if let Some(w) = weak.upgrade() {
                let _ = w.hide();
                slint::quit_event_loop().ok();
            }
        });

        Ok(Self { window })
    }

    pub fn dismiss_trigger(&self) -> impl Fn() + Send + Clone + 'static {
        let weak = self.window.as_weak();
        move || {
            let weak = weak.clone();
            slint::invoke_from_event_loop(move || {
                if let Some(w) = weak.upgrade() {
                    w.invoke_dismiss();
                }
            })
            .ok();
        }
    }

    pub fn run(self) -> anyhow::Result<()> {
        self.window.show().context("show Slint window")?;
        slint::run_event_loop().map_err(|e| anyhow::anyhow!("Slint event loop: {}", e))?;
        Ok(())
    }
}
