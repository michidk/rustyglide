//! Replay a local recording and export the raw front or back framebuffer.
use rustyglide::{capture::Replay, types::Buffer};
use rustyglide_wgpu::{Gpu, Renderer};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().collect();
    let input = args.get(1).ok_or("usage: replay INPUT.rgcap OUTPUT.png [front]")?;
    let output = args.get(2).ok_or("missing OUTPUT.png")?;
    let buffer = if args.get(3).is_some_and(|s| s == "front") { Buffer::Front } else { Buffer::Back };
    let mut replay = Replay::new(std::fs::File::open(input)?)?;
    let first = replay.next_chunk()?.ok_or("recording has no commands")?;
    let size = first.size;
    let gpu = Gpu::headless()?;
    let mut renderer = Renderer::new(&gpu, None, size, 1)?;
    renderer.execute(first.commands);
    while let Some(chunk) = replay.next_chunk()? {
        if chunk.size != size {
            return Err("recording changes context size".into());
        }
        renderer.execute(chunk.commands);
    }
    rustyglide_scenes::write_png(std::path::Path::new(output), size, &renderer.read_color(buffer))?;
    Ok(())
}
