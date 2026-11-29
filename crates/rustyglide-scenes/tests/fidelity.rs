use rustyglide::{Blend, Glide, Settings, Target, capture::Replay, types::*};
use rustyglide_scenes::{SIZE, gpu_lock, rect, scenes, v};
use rustyglide_wgpu::{Gpu, Renderer};

fn open(hardware: bool) -> Glide {
    let mut settings = Settings::default();
    settings.core.hardware_pixels = hardware;
    let mut g = Glide::new(settings);
    g.sst_win_open(Target::Headless { size: SIZE }, Resolution::None, ColorFormat::Argb, Origin::UpperLeft).unwrap();
    g.gu_color_combine_function(ColorCombineFnc::Itrgb);
    g.gu_alpha_source(AlphaSource::IteratedAlpha);
    g
}

#[test]
fn hardware_blending_reads_quantized_results_of_previous_triangles() {
    let _lock = gpu_lock();
    let mut g = open(true);
    g.dither_mode(DitherMode::Disable);
    rect(&mut g, 0.0, 0.0, 160.0, 120.0, [80.0, 120.0, 160.0, 255.0]);
    g.alpha_blend_function(Blend {
        rgb_src: BlendFactor::SrcAlpha,
        rgb_dst: BlendFactor::OneMinusSrcAlpha,
        alpha_src: BlendFactor::One,
        alpha_dst: BlendFactor::Zero,
    });
    let p = |x, y| rustyglide::GrVertex { a: 128.0, ..v(x, y, [100.0, 80.0, 60.0]) };
    for _ in 0..2 {
        g.draw_triangle(&p(0.0, 0.0), &p(160.0, 0.0), &p(0.0, 120.0));
    }
    let pixels = g.read_pixels(Buffer::Back);
    assert_eq!(&pixels[(20 * 160 + 20) * 4..][..3], &[90, 89, 82]);
}

#[test]
fn rgb565_dither_changes_pixels_and_obeys_disable() {
    let _lock = gpu_lock();
    let mut g = open(true);
    g.dither_mode(DitherMode::D4x4);
    rect(&mut g, 0.0, 0.0, 160.0, 120.0, [127.0, 127.0, 127.0, 255.0]);
    let pixels = g.read_pixels(Buffer::Back);
    let at = |x: usize, y: usize| &pixels[(y * 160 + x) * 4..][..3];
    assert_ne!(at(20, 20), at(20, 21));
    g.dither_mode(DitherMode::Disable);
    rect(&mut g, 0.0, 0.0, 160.0, 120.0, [127.0, 127.0, 127.0, 255.0]);
    let pixels = g.read_pixels(Buffer::Back);
    assert_eq!(&pixels[(20 * 160 + 20) * 4..][..3], &[123, 125, 123]);
    assert_eq!(&pixels[(20 * 160 + 21) * 4..][..3], &[123, 125, 123]);
}

#[test]
fn captured_scene_commands_replay_to_identical_framebuffers() {
    let _lock = gpu_lock();
    for scene in scenes::ALL {
        let path = std::env::temp_dir().join(format!("rustyglide-{}-{}.rgcap", std::process::id(), scene.name));
        let mut g = Glide::new(Settings::default());
        g.start_capture(&path).unwrap();
        g.sst_win_open(Target::Headless { size: SIZE }, Resolution::None, ColorFormat::Argb, Origin::UpperLeft)
            .unwrap();
        (scene.draw)(&mut g);
        // Stop with pending work. Finalization must retain the last draw.
        g.stop_capture();
        let expected = g.read_pixels(Buffer::Back);
        let mut replay = Replay::new(std::fs::File::open(&path).unwrap()).unwrap();
        let gpu = Gpu::headless().unwrap();
        let mut renderer = Renderer::new(&gpu, None, SIZE, 1).unwrap();
        while let Some(chunk) = replay.next_chunk().unwrap() {
            assert_eq!(chunk.size, SIZE);
            renderer.execute(chunk.commands);
        }
        assert_eq!(renderer.read_color(Buffer::Back), expected, "{}", scene.name);
        std::fs::remove_file(path).unwrap();
    }
}

#[test]
fn split_even_odd_chains_blend_the_actual_adjacent_levels() {
    use rustyglide::{
        combine::{Combine, TexCombine},
        texture::{TexInfo, level_host_bytes},
    };
    let _lock = gpu_lock();
    let mut settings = Settings::default();
    settings.core.tmus = 2;
    let mut g = Glide::new(settings);
    g.sst_win_open(Target::Headless { size: SIZE }, Resolution::None, ColorFormat::Argb, Origin::UpperLeft).unwrap();
    let info = TexInfo { large_lod: Lod::L8, small_lod: Lod::L1, aspect: Aspect::A1x1, format: TextureFormat::Rgb565 };
    let colors = [0xf800u16, 0x07e0, 0x001f, 0xffff];
    let mut data = Vec::new();
    for (lod, color) in info.lods().zip(colors) {
        for _ in 0..level_host_bytes(lod, info.aspect, info.format) / 2 {
            data.extend_from_slice(&color.to_le_bytes());
        }
    }
    for (tmu, mask) in [(Tmu::Tmu0, level_mask::ODD), (Tmu::Tmu1, level_mask::EVEN)] {
        g.tex_download_mipmap(tmu, 0, mask, info, &data);
        g.tex_source(tmu, 0, mask, info);
        g.tex_mipmap_mode(tmu, MipMapMode::Nearest, true);
    }
    g.tex_combine(
        Tmu::Tmu1,
        TexCombine::new(
            CombineFunction::Local,
            CombineFactor::One,
            CombineFunction::Local,
            CombineFactor::One,
            false,
            false,
        ),
    );
    // TMU0 holds the odd absolute LODs (L8 and L2), TMU1 the even ones.
    // SCALE_OTHER_MINUS_LOCAL_ADD_LOCAL yields local*(1-f)+other*f.
    g.tex_combine(
        Tmu::Tmu0,
        TexCombine::new(
            CombineFunction::ScaleOtherMinusLocalAddLocal,
            CombineFactor::OneMinusLodFraction,
            CombineFunction::Local,
            CombineFactor::One,
            false,
            false,
        ),
    );
    g.color_combine(Combine::new(
        CombineFunction::ScaleOther,
        CombineFactor::One,
        CombineLocal::Iterated,
        CombineOther::Texture,
        false,
    ));
    for (lod, expected) in [(0.25f32, [191, 64, 0]), (0.75, [64, 191, 0]), (1.25, [0, 191, 64]), (1.75, [0, 64, 191])] {
        let slope = 32.0 * 2.0f32.powf(lod);
        let p = |x, y| {
            let mut p = rustyglide_scenes::vt(x, y, x * slope, y * slope, 1.0);
            p.tmuvtx[1] = p.tmuvtx[0];
            p
        };
        g.draw_triangle(&p(0.0, 0.0), &p(160.0, 0.0), &p(0.0, 120.0));
        let pixels = g.read_pixels(Buffer::Back);
        let got = &pixels[(20 * 160 + 20) * 4..][..3];
        assert!(
            got.iter().zip(expected).all(|(&a, b)| (i32::from(a) - b).abs() <= 2),
            "LOD {lod}: {got:?} versus {expected:?}"
        );
    }
}

#[test]
fn raw_lfb_writes_still_store_rgb565_in_hardware_mode() {
    let _lock = gpu_lock();
    let mut g = open(true);
    let pixels = [127u8, 127, 127, 255].repeat((SIZE.0 * SIZE.1) as usize);
    assert!(g.lfb_write_region(
        Buffer::Back,
        0,
        0,
        LfbWriteMode::W8888 as u32,
        SIZE.0,
        SIZE.1,
        SIZE.0 as i32 * 4,
        &pixels
    ));
    let actual = g.read_pixels(Buffer::Back);
    assert_eq!(&actual[..3], &[123, 125, 123]);
}
