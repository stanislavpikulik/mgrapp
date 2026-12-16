use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::os::fd::AsFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use wayland_client::{
    delegate_noop,
    protocol::{
        wl_buffer, wl_compositor, wl_keyboard, wl_registry, wl_seat, wl_shm, wl_shm_pool,
        wl_surface,
    },
    Connection, Dispatch, QueueHandle, WEnum,
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 480;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let connection = Connection::connect_to_env()?;
    let mut event_queue = connection.new_event_queue();
    let qh = event_queue.handle();
    let display = connection.display();

    let _registry = display.get_registry(&qh, ());

    let mut app = App {
        running: true,
        ..Default::default()
    };

    // First roundtrip: discover the globals advertised by the compositor.
    event_queue.roundtrip(&mut app)?;

    let compositor = app.compositor.clone().ok_or_else(|| missing_global("wl_compositor"))?;
    let shm = app.shm.clone().ok_or_else(|| missing_global("wl_shm"))?;
    let wm_base = app.wm_base.clone().ok_or_else(|| missing_global("xdg_wm_base"))?;

    let surface = compositor.create_surface(&qh, ());
    let xdg_surface = wm_base.get_xdg_surface(&surface, &qh, ());
    let toplevel = xdg_surface.get_toplevel(&qh, ());
    toplevel.set_title("mgrapp - Wayland triangle".to_string());

    let size = (WIDTH * HEIGHT * 4) as usize;
    let file = create_shm_file(size)?;
    draw_triangle(&file, WIDTH, HEIGHT)?;

    let pool = shm.create_pool(file.as_fd(), size as i32, &qh, ());
    let buffer = pool.create_buffer(
        0,
        WIDTH as i32,
        HEIGHT as i32,
        (WIDTH * 4) as i32,
        wl_shm::Format::Argb8888,
        &qh,
        (),
    );
    pool.destroy();
    drop(file);

    app.surface = Some(surface.clone());
    app.xdg_surface = Some(xdg_surface);
    app.toplevel = Some(toplevel);
    app.buffer = Some(buffer);
    app.width = WIDTH;
    app.height = HEIGHT;

    // Commit the empty surface so the compositor sends the initial configure.
    surface.commit();

    while app.running {
        event_queue.blocking_dispatch(&mut app)?;
    }

    Ok(())
}

fn missing_global(name: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        format!("Wayland compositor does not advertise {name}"),
    )
}

#[derive(Default)]
struct App {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    seat: Option<wl_seat::WlSeat>,
    surface: Option<wl_surface::WlSurface>,
    xdg_surface: Option<xdg_surface::XdgSurface>,
    toplevel: Option<xdg_toplevel::XdgToplevel>,
    buffer: Option<wl_buffer::WlBuffer>,
    width: u32,
    height: u32,
    running: bool,
}

impl Dispatch<wl_registry::WlRegistry, ()> for App {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                        name,
                        version.min(4),
                        qh,
                        (),
                    ));
                }
                "wl_shm" => {
                    state.shm =
                        Some(registry.bind::<wl_shm::WlShm, _, _>(name, version.min(1), qh, ()));
                }
                "xdg_wm_base" => {
                    state.wm_base = Some(registry.bind::<xdg_wm_base::XdgWmBase, _, _>(
                        name,
                        version.min(2),
                        qh,
                        (),
                    ));
                }
                "wl_seat" => {
                    if state.seat.is_none() {
                        state.seat = Some(registry.bind::<wl_seat::WlSeat, _, _>(
                            name,
                            version.min(5),
                            qh,
                            (),
                        ));
                    }
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for App {
    fn event(
        _: &mut Self,
        wm_base: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for App {
    fn event(
        state: &mut Self,
        xdg_surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial, .. } = event {
            xdg_surface.ack_configure(serial);

            if let (Some(surface), Some(buffer)) = (&state.surface, &state.buffer) {
                surface.attach(Some(buffer), 0, 0);
                surface.damage(0, 0, state.width as i32, state.height as i32);
                surface.commit();
            }
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for App {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_toplevel::Event::Close = event {
            state.running = false;
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for App {
    fn event(
        _: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            if capabilities.contains(wl_seat::Capability::Keyboard) {
                seat.get_keyboard(qh, ());
            }
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for App {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Key { key: 1, .. } = event {
            // Escape closes the window.
            state.running = false;
        }
    }
}

delegate_noop!(App: ignore wl_compositor::WlCompositor);
delegate_noop!(App: ignore wl_surface::WlSurface);
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: ignore wl_shm_pool::WlShmPool);
delegate_noop!(App: ignore wl_buffer::WlBuffer);

fn create_shm_file(size: usize) -> io::Result<File> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let name = format!("mgrapp-{}-{}.shm", std::process::id(), nonce);

    let mut dir = PathBuf::from("/dev/shm");
    if !dir.is_dir() {
        dir = std::env::temp_dir();
    }
    let path = dir.join(name);

    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    // Unlink immediately: the open descriptor keeps the shared memory alive.
    let _ = std::fs::remove_file(&path);

    file.set_len(size as u64)?;
    Ok(file)
}

fn draw_triangle(file: &File, width: u32, height: u32) -> io::Result<()> {
    let mut pixels = vec![0u8; (width * height * 4) as usize];

    // Dark background, format ARGB8888 (little-endian byte order B, G, R, A).
    for px in pixels.chunks_exact_mut(4) {
        px.copy_from_slice(&[36, 28, 26, 255]);
    }

    let v0 = (width as f32 * 0.50, height as f32 * 0.12);
    let v1 = (width as f32 * 0.14, height as f32 * 0.86);
    let v2 = (width as f32 * 0.86, height as f32 * 0.86);

    let colors = [
        [255.0f32, 80.0, 80.0],
        [80.0, 255.0, 140.0],
        [80.0, 140.0, 255.0],
    ];

    let area = edge(v0, v1, v2);

    for y in 0..height {
        for x in 0..width {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let w0 = edge(v1, v2, p) / area;
            let w1 = edge(v2, v0, p) / area;
            let w2 = edge(v0, v1, p) / area;

            if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                let r = colors[0][0] * w0 + colors[1][0] * w1 + colors[2][0] * w2;
                let g = colors[0][1] * w0 + colors[1][1] * w1 + colors[2][1] * w2;
                let b = colors[0][2] * w0 + colors[1][2] * w1 + colors[2][2] * w2;

                let offset = ((y * width + x) * 4) as usize;
                pixels[offset] = b as u8;
                pixels[offset + 1] = g as u8;
                pixels[offset + 2] = r as u8;
                pixels[offset + 3] = 255;
            }
        }
    }

    let mut writer = BufWriter::new(file);
    writer.write_all(&pixels)?;
    writer.flush()
}

fn edge(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    (p.0 - a.0) * (b.1 - a.1) - (p.1 - a.1) * (b.0 - a.0)
}
