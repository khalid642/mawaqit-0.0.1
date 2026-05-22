use std::{thread, time::Duration};

use anyhow::{anyhow, Context};
use image::{Rgba, RgbaImage};
use x11rb::{
    connection::Connection,
    protocol::xproto::{
        AtomEnum, ConfigureWindowAux, ConnectionExt as XprotoConnectionExt, CreateWindowAux,
        EventMask, GrabMode, GrabStatus, ImageFormat, PropMode, StackMode, WindowClass,
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as WrapperConnectionExt,
    CURRENT_TIME, NONE,
};

#[allow(dead_code)]
pub struct OverlayWindow {
    conn: RustConnection,
    screen_num: usize,
    window: u32,
    width: u32,
    height: u32,
}

impl OverlayWindow {
    pub fn new() -> anyhow::Result<Self> {
        let (conn, screen_num) = RustConnection::connect(None)
            .context("Failed to connect to X11 display")?;

        let screen = &conn.setup().roots[screen_num];
        let root = screen.root;
        let width = screen.width_in_pixels as u32;
        let height = screen.height_in_pixels as u32;

        let window = conn.generate_id().context("generate window id")?;

        conn.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            0,
            0,
            width as u16,
            height as u16,
            0,
            WindowClass::INPUT_OUTPUT,
            screen.root_visual,
            &CreateWindowAux::new()
                .override_redirect(1u32)
                .event_mask(
                    EventMask::KEY_RELEASE
                        | EventMask::BUTTON_PRESS
                        | EventMask::BUTTON_RELEASE,
                ),
        )
        .context("create window")?;

        let net_wm_window_type = conn
            .intern_atom(false, b"_NET_WM_WINDOW_TYPE")
            .context("intern _NET_WM_WINDOW_TYPE")?
            .reply()
            .context("intern _NET_WM_WINDOW_TYPE reply")?
            .atom;

        let net_wm_window_type_splash = conn
            .intern_atom(false, b"_NET_WM_WINDOW_TYPE_SPLASH")
            .context("intern _NET_WM_WINDOW_TYPE_SPLASH")?
            .reply()
            .context("intern _NET_WM_WINDOW_TYPE_SPLASH reply")?
            .atom;

        conn.change_property32(
            PropMode::REPLACE,
            window,
            net_wm_window_type,
            AtomEnum::ATOM,
            &[net_wm_window_type_splash],
        )
        .context("change _NET_WM_WINDOW_TYPE property")?;

        conn.map_window(window).context("map window")?;
        conn.configure_window(
            window,
            &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
        )
        .context("raise window")?;
        conn.flush().context("flush after map")?;

        Ok(Self {
            conn,
            screen_num,
            window,
            width,
            height,
        })
    }

    pub fn grab_input(&self) -> anyhow::Result<()> {
        for attempt in 0..5 {
            if attempt > 0 {
                thread::sleep(Duration::from_millis(100));
            }

            let kb = self
                .conn
                .grab_keyboard(false, self.window, CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC)
                .context("grab_keyboard request")?
                .reply()
                .context("grab_keyboard reply")?;

            if kb.status != GrabStatus::SUCCESS {
                continue;
            }

            let ptr = self
                .conn
                .grab_pointer(
                    false,
                    self.window,
                    EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                    NONE,
                    NONE,
                    CURRENT_TIME,
                )
                .context("grab_pointer request")?
                .reply()
                .context("grab_pointer reply")?;

            if ptr.status == GrabStatus::SUCCESS {
                return Ok(());
            }

            self.conn
                .ungrab_keyboard(CURRENT_TIME)
                .context("ungrab keyboard after failed pointer grab")?;
        }

        Err(anyhow!("Failed to grab keyboard and pointer after 5 attempts"))
    }

    pub fn ungrab_input(&self) {
        let _ = self.conn.ungrab_keyboard(CURRENT_TIME);
        let _ = self.conn.ungrab_pointer(CURRENT_TIME);
        let _ = self.conn.flush();
    }

    #[allow(dead_code)]
    pub fn screenshot_root(&self) -> anyhow::Result<RgbaImage> {
        screenshot_via_conn(&self.conn, self.screen_num, self.width, self.height)
    }

    #[allow(dead_code)]
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
}

impl Drop for OverlayWindow {
    fn drop(&mut self) {
        self.ungrab_input();
        let _ = self.conn.unmap_window(self.window);
        let _ = self.conn.destroy_window(self.window);
        let _ = self.conn.flush();
    }
}

pub fn capture_desktop() -> anyhow::Result<RgbaImage> {
    let (conn, screen_num) = RustConnection::connect(None)
        .context("Failed to connect to X11 display for screenshot")?;
    let screen = &conn.setup().roots[screen_num];
    let width = screen.width_in_pixels as u32;
    let height = screen.height_in_pixels as u32;
    screenshot_via_conn(&conn, screen_num, width, height)
}

fn screenshot_via_conn(
    conn: &RustConnection,
    screen_num: usize,
    width: u32,
    height: u32,
) -> anyhow::Result<RgbaImage> {
    let root = conn.setup().roots[screen_num].root;

    let reply = conn
        .get_image(ImageFormat::Z_PIXMAP, root, 0, 0, width as u16, height as u16, !0u32)
        .context("get_image request")?
        .reply()
        .context("get_image reply")?;

    let data = &reply.data;
    let expected = (width * height * 4) as usize;
    if data.len() < expected {
        return Err(anyhow!(
            "Screenshot data too short: got {} bytes, expected {}",
            data.len(),
            expected
        ));
    }

    let mut img = RgbaImage::new(width, height);
    for (i, pixel) in img.pixels_mut().enumerate() {
        let off = i * 4;
        // ZPixmap on little-endian X11: byte order is B G R X
        *pixel = Rgba([data[off + 2], data[off + 1], data[off], 255]);
    }

    Ok(img)
}
