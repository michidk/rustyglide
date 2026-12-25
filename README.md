<h1 align="center">rustyglide</h1>

<p align="center">
  The 3dfx Glide API in Rust, rendered with wgpu on Vulkan, Metal, DirectX 12 or OpenGL.
</p>

<p align="center">
  <a href="#use">Use the library</a> ·
  <a href="#development">Development</a> ·
  <a href="docs/design.md">Design</a>
</p>

<p align="center">
  <a href="#licence"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="MIT or Apache-2.0 license"></a>
</p>

<p align="center">
  <a href="docs/images/redguard-temple.png"><img src="docs/images/redguard-temple.png" width="640" alt="Redguard temple rendered by rustyglide in Maiko, showing Cyrus, the altar, textured stonework and the game HUD"></a><br>
  <sub><em>The Elder Scrolls Adventures: Redguard</em> in <a href="https://github.com/michidk/maiko">Maiko</a>, rendered by rustyglide 0.2.1 on Mesa lavapipe. Game imagery © Bethesda Softworks.</sub>
</p>

rustyglide implements the 3dfx Glide API in Rust on [wgpu](https://wgpu.rs),
choosing the graphics backend at runtime. It aims to match
[OpenGLide-ng](https://github.com/eugenenuke/openglide-ng) feature for
feature and to be reusable by any game that used a Voodoo card.

- **A Rust library.** A program links `rustyglide` and calls Glide in process,
  drawing into its own window (SDL2, winit or anything with a raw window
  handle). [Maiko](https://github.com/michidk/maiko), which runs Redguard
  natively, is the first user.
- **Drop-in libraries.** `glide2x` builds `glide2x.dll` / `libglide2x.so`
  with all 127 Glide 2.4x exports, and `glide3x` builds `glide3x.dll` /
  `libglide3x.so` with the 94 Glide 3.x exports, both with the decorated
  32-bit Windows names.

The screenshot is shown to illustrate renderer output; game content is not
covered by this repository's license.

## Scenes

Rendered headless by the test suite on lavapipe; each is a golden image CI
compares against (`crates/rustyglide-scenes`).

<table align="center">
  <tr><td align="center"><img src="crates/rustyglide-scenes/golden/gouraud.png" width="200" alt="Gouraud shading"><br>Gouraud shading</td><td align="center"><img src="crates/rustyglide-scenes/golden/zbuffer.png" width="200" alt="Z-buffer"><br>Z-buffer</td><td align="center"><img src="crates/rustyglide-scenes/golden/blend.png" width="200" alt="Alpha blending"><br>Alpha blending</td><td align="center"><img src="crates/rustyglide-scenes/golden/fog_table.png" width="200" alt="Table fog"><br>Table fog</td></tr>
  <tr><td align="center"><img src="crates/rustyglide-scenes/golden/texture_decal.png" width="200" alt="Perspective-correct texture"><br>Perspective-correct texture</td><td align="center"><img src="crates/rustyglide-scenes/golden/mipmap.png" width="200" alt="Mipmaps"><br>Mipmaps</td><td align="center"><img src="crates/rustyglide-scenes/golden/chroma_key.png" width="200" alt="Chroma key"><br>Chroma key</td><td align="center"><img src="crates/rustyglide-scenes/golden/texture_formats.png" width="200" alt="Every texture format"><br>Every texture format</td></tr>
</table>

## Status

Glide 2.4x is implemented: combiners, blending, chroma key, alpha test, Z and
W buffers, table and iterated fog, every texture format with palettes and NCC
tables, mipmaps, multibase, the LFB, the `gu*` texture manager and `.3df`
loader, state save and restore, and clipped drawing.

Glide 3 (`glide3x`) follows OpenGLide-ng's Glide 3 wrapper: vertex layouts,
window and clip coordinates, array draws with strip and fan continuation,
`grGet`/`grGetString`/`grQueryResolutions`, and the same stubs (contexts,
`grGetProcAddress`, pipeline configuration). It has only a smoke test so far,
no game.

Not yet: the 2.1x (`glide.dll`) front end, a window of its
own for the drop-in on Linux and macOS (it renders off screen there), edge
antialiasing, dithering to 16 bits, and the 3dfx splash screen. Only Redguard
is targeted for testing so far. See [docs/design.md](docs/design.md).

## Use

```rust
use rustyglide::{Glide, Settings, Target, types::*};

let mut glide = Glide::new(Settings::from_env());
// SAFETY: the window outlives `glide`.
let target = unsafe { Target::window(&window, (1280, 960))? };
glide.sst_win_open(target, Resolution::R640x480, ColorFormat::Argb, Origin::UpperLeft)?;
glide.gu_color_combine_function(ColorCombineFnc::Itrgb);
glide.draw_triangle(&a, &b, &c);
glide.buffer_swap(1);
```

State and drawing calls are methods of `rustyglide_core::Context`, reached
through `Glide`. `set_present_hook` runs after each presented frame with the
wgpu device and the window's frame, for overlays.

Settings come from the environment:

| Variable | Effect |
|---|---|
| `RUSTYGLIDE_SCALE` | Render at this multiple of the game's resolution (1 to 8). |
| `RUSTYGLIDE_INTEGER_SCALE` | `1` shows the frame at the largest whole multiple that fits the window, with sharp square pixels and black borders, instead of stretching it. Use with `RUSTYGLIDE_SCALE=1` for the original resolution. |
| `RUSTYGLIDE_TMUS` | Texture units reported to the game (1 or 2, default 1). |
| `RUSTYGLIDE_TEXTURE_MEMORY_MB` | Texture memory per unit (default 4). |
| `RUSTYGLIDE_FILTER` | `point` or `bilinear` overrides the game's texture filter. |
| `RUSTYGLIDE_NO_MIPMAPS` | `1` ignores mipmapping. |
| `RUSTYGLIDE_HARDWARE_PIXELS` | `1` enables integer combiner arithmetic, RGB565 storage and dithering. Blending copies the destination per triangle, so this mode favors fidelity over speed. |
| `RUSTYGLIDE_LOG` | Write rustyglide's and wgpu's messages to this file (or `stderr`); `RUSTYGLIDE_LOG_LEVEL` sets `error` to `trace`. |
| `WGPU_BACKEND` | `vulkan`, `metal`, `dx12` or `gl`. |

## Layout

| Crate | Responsibility |
|---|---|
| `rustyglide-core` | Glide state, texture memory and formats, fog, LFB pixels. No GPU types. |
| `rustyglide-wgpu` | Runs the core's commands with wgpu; the Voodoo pixel pipeline in WGSL. |
| `rustyglide` | The public API: core plus renderer plus a window. |
| `glide-abi` | C ABI plumbing and the exports Glide 2 and 3 share. |
| `glide2x` | The Glide 2.4x C ABI as a drop-in library. |
| `glide3x` | The Glide 3.x C ABI as a drop-in library. |
| `rustyglide-scenes` | Feature scenes, golden images and the combiner check. |

## Rust GPU integrations

The default `wgpu31` feature exposes wgpu 31 through `rustyglide::wgpu`.
Hosts that share GPU resources with egui-wgpu 0.38 can select wgpu 30:

```toml
rustyglide = { version = "0.7", default-features = false, features = ["wgpu30"] }
```

The `wgpu30` feature takes precedence if Cargo unifies both features. Keep the
host's overlay and rustyglide on the same wgpu version. Both integrations use
the same renderer and presentation fix and run through the GPU test suite.

## Development

`just gates` runs what CI runs: formatting, clippy, `cargo deny`, the core
boundary check, unit tests and the GPU tests. GPU tests run on lavapipe
(software Vulkan); without a local Vulkan driver `bash dev/scripts/gpu-test.sh`
runs them in Docker. They skip on machines without a GPU unless
`RUSTYGLIDE_REQUIRE_GPU=1`.

Scenes render headless and compare with `crates/rustyglide-scenes/golden/`.
After an intended change, `just bless` rewrites the images and `just sheet`
shows them side by side for review.

## Releases

Run **Bump Version & Tag** (`bump-version.yml`) on `main`: git-cliff picks
the next version from the Conventional Commits, the workflow commits it and
pushes the tag. The tag starts `release.yml`, which verifies the tag, builds
`glide2x` for Linux, Windows (32 and 64-bit) and macOS, publishes the GitHub
release with `SHA256SUMS`, then publishes `rustyglide-core`,
`rustyglide-wgpu` and `rustyglide` to crates.io with trusted publishing.

One-time setup:

- Repository secrets `RELEASER_APP_ID` and `RELEASER_APP_PRIVATE_KEY` (the
  release App, as in Cyrus) and an environment named `crates-io`.
- Trusted publishing works only for crates that already exist: publish 0.1.0
  of the three crates once by hand, then add a trusted publisher to each on
  crates.io (repository `michidk/rustyglide`, workflow `release.yml`,
  environment `crates-io`).

## Redguard projects

rustyglide grew out of work on *The Elder Scrolls Adventures: Redguard* (1998):

- [Maiko](https://github.com/michidk/maiko): runs the original game natively
  on Windows, Linux and macOS, without DOSBox; rustyglide is its renderer.
- [Cyrus](https://github.com/michidk/cyrus): Redguard rebuilt in Rust and Bevy.
- [Redguard Preservation](https://github.com/michidk/redguard-preservation):
  file format specifications, engine documentation and a Rust CLI for the
  game's assets.

## Licence

MIT OR Apache-2.0. See [THIRD_PARTY.md](THIRD_PARTY.md) for the sources that
informed it.

### Fidelity and command recordings

Glide 3 clip vertices distinguish W from reciprocal Q, preserve packed ARGB
colors, and scale normalized texture coordinates for each texture aspect.
Opaque state snapshots include the vertex layout, viewport, depth range and
multibase texture addresses. Gamma tables retain independent RGB ramps and
apply during presentation; framebuffer reads remain before gamma correction.

Split even/odd mipmap chains select their stored levels explicitly. The optional
hardware pixel mode quantizes after blending, so overlapping triangles read the
previous triangle's RGB565 result. The default renderer keeps RGBA8 precision.
This is a compatibility option, not a claim of bit-exact Voodoo emulation.

Native callers can record a context from its first command:

```rust,ignore
let mut glide = Glide::new(Settings::default());
glide.start_capture("scene.rgcap")?; // Before sst_win_open and texture uploads.
// Open the context, upload textures and draw.
glide.stop_capture(); // Flushes pending commands before finalizing.
```

A recording owns texture uploads and per-draw state, without guest pointers or
game executable code. Each chunk is limited to 64 MiB. Keep recordings from
commercial games local, as their textures may be included. The versioned format
is for regression testing, not a stable interchange protocol. Capture one
context per file. Closing the context finalizes its recording.

Export a recording's raw back buffer, or add `front` after the output path for
the front buffer:

```sh
cargo run -p rustyglide-scenes --example replay -- scene.rgcap scene.png
```

The GPU regression suite records all feature scenes and replays them on fresh
renderers, comparing the resulting framebuffer bytes. These comparisons exclude
the presentation gamma table and window scaling.
