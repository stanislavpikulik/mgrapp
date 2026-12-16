# mgrapp

Minimal graphical Rust application for experiments with a Rust project in a
Yocto-based distribution.

It opens a native Wayland window (via `xdg-shell`) and renders a colored
triangle into a shared-memory (`wl_shm`) buffer with a small software
rasterizer. No OpenGL/EGL stack is required, only a Wayland compositor such as
Weston.

## Requirements

- CMake 3.16 or newer
- Cargo/rustc, version 1.98 or newer (enforced by both CMake and Cargo)
- A running Wayland compositor (`WAYLAND_DISPLAY` set, e.g. Weston)

The build uses the pure-Rust Wayland backend, so `libwayland-client` is not
required at build or run time.

## Build

```sh
cmake -S . -B build
cmake --build build
```

The executable is produced at `build/cargo-target/release/mgrapp`.

For cross-compilation, pass the Rust target triple explicitly:

```sh
cmake -S . -B build -DMGRAP_RUST_TARGET=aarch64-unknown-linux-gnu
cmake --build build
```

(`CARGO_BUILD_TARGET` is honoured as well.)

Install:

```sh
cmake --install build --prefix /usr
```

## Run

Inside a Weston session:

```sh
./build/cargo-target/release/mgrapp
```

Press `Escape` or close the window to exit.
