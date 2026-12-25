use super::*;
use rustyglide_core::combine::{Combine, TexCombine};
use rustyglide_core::command::texture_raster as tr;
use rustyglide_core::types::{CombineFactor as F, CombineFunction as C, CombineLocal as L, CombineOther as O};

fn state() -> ShaderState {
    let mut s = zeroed_state((8, 8));
    s.flags[0] = flag::TMU0 | flag::EXPLICIT_TEXTURE;
    s.combine[0] = Combine::new(C::ScaleOther, F::One, L::Iterated, O::Texture, false).pack();
    s.combine[1] = Combine::new(C::Local, F::Zero, L::Iterated, O::Iterated, false).pack();
    s.combine[2] = TexCombine::new(C::Local, F::Zero, C::Local, F::Zero, false, false).pack();
    s.texture_raster[2] = 0x1ff;
    s
}

fn draw(s: ShaderState, coord: [f32; 3], lod: f32, grad: [[f32; 3]; 2]) -> Command {
    Command::Draw(DrawBatch {
        buffer: Buffer::Back,
        pipeline: plain_key(false, true, true),
        state: s,
        textures: [
            Some(TextureBinding {
                texture: 1,
                sampler: SamplerKey {
                    min: FilterMode::PointSampled,
                    mag: FilterMode::PointSampled,
                    mipmap: MipMapMode::Nearest,
                    lod_blend: false,
                    clamp_s: ClampMode::Wrap,
                    clamp_t: ClampMode::Wrap,
                },
            }),
            None,
        ],
        scissor: Rect { x: 0, y: 0, width: 8, height: 8 },
        vertices: [[0.0, 0.0], [16.0, 0.0], [0.0, 16.0]]
            .map(|pos| DrawVertex {
                pos,
                color: [255.0; 4],
                tex0: coord,
                lod: [lod, 0.0],
                grad: [grad, [[0.0; 3]; 2]],
                ..Default::default()
            })
            .to_vec(),
    })
}

fn pixel(r: &Renderer) -> [u8; 4] {
    r.read_color(Buffer::Back)[36..40].try_into().unwrap()
}

#[test]
fn explicit_coordinates_distinguish_affine_perspective_and_negative_w() {
    let gpu = Gpu::headless().unwrap();
    let mut r = Renderer::new(&gpu, None, (8, 8), 1).unwrap();
    r.execute(vec![Command::CreateTexture {
        id: 1,
        levels: vec![(4, 1, vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255])],
    }]);
    let mut s = state();
    for (mode, coord, expected) in [
        (0, [1.25, 0.0, 0.5], [0, 255, 0, 255]),
        (tr::PERSPECTIVE, [1.25, 0.0, 0.5], [0, 0, 255, 255]),
        (tr::CLAMP_NEGATIVE_W, [1.25, 0.0, -0.5], [255, 0, 0, 255]),
    ] {
        s.texture_raster[0] = mode;
        r.execute(vec![draw(s, coord, 0.0, [[0.0; 3]; 2])]);
        assert_eq!(pixel(&r), expected, "mode {mode}");
    }
}

#[test]
fn explicit_lod_uses_affine_base_limits_gradients_and_missing_levels() {
    let gpu = Gpu::headless().unwrap();
    let mut r = Renderer::new(&gpu, None, (8, 8), 1).unwrap();
    let levels = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]]
        .into_iter()
        .enumerate()
        .map(|(i, c)| {
            let w = 4 >> i;
            (w, w, c.repeat((w * w) as usize))
        })
        .collect();
    r.execute(vec![Command::CreateTexture { id: 1, levels }]);
    let mut s = state();
    s.texture_lod[0] = [0.0, 512.0, 0.0, 0.0];
    for (mode, lod, minimum, maximum, mask, expected) in [
        (0, 256.0, 0.0, 512.0, 7, [0, 255, 0, 255]),
        (0, 0.0, 256.0, 512.0, 7, [0, 255, 0, 255]),
        (0, 512.0, 512.0, 256.0, 7, [0, 255, 0, 255]),
        (tr::PERSPECTIVE, 0.0, 0.0, 512.0, 7, [0, 255, 0, 255]),
    ] {
        s.texture_raster[0] = mode;
        s.texture_raster[2] = mask;
        s.texture_lod[0][0] = minimum;
        s.texture_lod[0][1] = maximum;
        r.execute(vec![draw(s, [0.0, 0.0, 1.0], lod, [[2.0, 0.0, 0.0], [0.0, 2.0, 0.0]])]);
        assert_eq!(pixel(&r), expected, "mode {mode}, LOD {lod}, min {minimum}, max {maximum}");
    }
    // A decoded split chain repeats the next available mip in the missing slot.
    r.execute(vec![Command::CreateTexture {
        id: 1,
        levels: vec![
            (4, 4, [255, 0, 0, 255].repeat(16)),
            (2, 2, [0, 0, 255, 255].repeat(4)),
            (1, 1, vec![0, 0, 255, 255]),
        ],
    }]);
    s.texture_raster[0] = 0;
    s.texture_raster[2] = 5;
    s.texture_lod[0] = [0.0, 512.0, 0.0, 0.0];
    r.execute(vec![draw(s, [0.0, 0.0, 1.0], 256.0, [[0.0; 3]; 2])]);
    assert_eq!(pixel(&r), [0, 0, 255, 255]);
}

fn colored(mut s: ShaderState, color: [f32; 4], z: f32, pipeline: PipelineKey) -> Command {
    s.combine[0] = Combine::new(C::Local, F::Zero, L::Iterated, O::Iterated, false).pack();
    s.combine[1] = s.combine[0];
    let Command::Draw(mut d) = draw(s, [0.0, 0.0, 1.0], 0.0, [[0.0; 3]; 2]) else { unreachable!() };
    d.pipeline = pipeline;
    for v in &mut d.vertices {
        v.color = color;
        v.ooz = z;
        v.oow = 0.5;
    }
    Command::Draw(d)
}

#[test]
fn physical_targets_remain_independent_and_revisions_follow_visible_work() {
    let gpu = Gpu::headless().unwrap();
    for count in [1, 2, 3] {
        let mut r = Renderer::with_color_buffers(&gpu, None, (8, 8), 1, count).unwrap();
        for index in 0..count {
            let mut color = [0.0, 0.0, 0.0, 255.0];
            color[index as usize % 3] = 255.0;
            r.try_execute(vec![
                Command::SelectTarget { index: Some(index) },
                colored(state(), color, 0.0, plain_key(false, true, true)),
            ])
            .unwrap();
        }
        for index in 0..count {
            r.try_execute(vec![Command::SelectFront { index }]).unwrap();
            let revision = r.frame_revision();
            r.try_execute(vec![]).unwrap();
            assert_eq!(r.frame_revision(), revision);
            let mut expected = [0, 0, 0, 255];
            expected[index as usize % 3] = 255;
            assert_eq!(&r.try_read_color(Buffer::Front).unwrap()[36..40], &expected);
        }
        assert!(r.try_execute(vec![Command::SelectTarget { index: Some(count) }]).is_err());
    }
}

#[test]
fn depth_writes_do_not_require_a_depth_test_and_constant_tests_store_interpolated_depth() {
    let gpu = Gpu::headless().unwrap();
    let mut r = Renderer::new(&gpu, None, (8, 8), 1).unwrap();
    let mut s = state();
    s.flags[3] = 1 << 12;
    let mut key = plain_key(true, true, true);
    r.execute(vec![colored(s, [255.0, 0.0, 0.0, 255.0], 200.0, key)]);
    key.depth_compare = Some(CmpFnc::Less);
    r.execute(vec![colored(s, [0.0, 255.0, 0.0, 255.0], 300.0, key)]);
    assert_eq!(pixel(&r), [255, 0, 0, 255]);
    s.flags[0] |= flag::CONSTANT_DEPTH_TEST | (1 << 20);
    s.bias[3] = 100.0;
    key.depth_compare = None;
    r.execute(vec![colored(s, [0.0, 0.0, 255.0, 255.0], 1000.0, key)]);
    assert_eq!(pixel(&r), [0, 0, 255, 255]);
    assert!((r.read_depth()[9] * 65535.0 - 1000.0).abs() < 0.01);
    s.flags[0] &= !(flag::CONSTANT_DEPTH_TEST | (7 << 20));
    key.depth_compare = Some(CmpFnc::Less);
    r.execute(vec![colored(s, [0.0, 255.0, 0.0, 255.0], 500.0, key)]);
    assert_eq!(pixel(&r), [0, 255, 0, 255]);
}

#[test]
fn auxiliary_alpha_is_shared_across_color_targets() {
    let gpu = Gpu::headless().unwrap();
    let mut r = Renderer::new(&gpu, None, (8, 8), 1).unwrap();
    let mut s = state();
    s.flags[0] |= flag::AUX_ALPHA;
    r.execute(vec![
        Command::SelectTarget { index: Some(0) },
        colored(s, [255.0, 0.0, 0.0, 128.0], 0.0, plain_key(true, true, true)),
    ]);
    s.flags[0] |= 128;
    s.blend = [3, 0, 4, 0];
    r.execute(vec![
        Command::SelectTarget { index: Some(1) },
        colored(s, [0.0, 255.0, 0.0, 255.0], 0.0, plain_key(false, true, true)),
    ]);
    assert_eq!(pixel(&r), [0, 130, 0, 255]);
}

#[test]
fn explicit_fog_supports_add_multiply_and_constant_equations() {
    let gpu = Gpu::headless().unwrap();
    let mut r = Renderer::new(&gpu, None, (8, 8), 1).unwrap();
    let mut s = state();
    s.flags[0] = flag::EXPLICIT_FOG_DELTA;
    s.fog_table = [0x40404040; 16];
    s.fog_color = [64.0 / 255.0; 4];
    for (mode, expected) in
        [(2, 111), (2 | 256, 16), (2 | 512, 95), (2 | 256 | 512, 0), (2 | 1024, 192), (2 | 1024 | 256, 64)]
    {
        s.flags[3] = mode;
        r.execute(vec![colored(s, [128.0; 4], 0.0, plain_key(false, true, true))]);
        assert_eq!(&pixel(&r)[..3], &[expected; 3], "fog mode {mode}");
    }
    s.flags[3] = 3;
    s.fog_color = [0.0; 4];
    for (clamp, expected) in [(0, 254), (flag::CLAMP_ITERANTS, 0)] {
        s.flags[0] = flag::EXPLICIT_FOG_DELTA | flag::EXPLICIT_TEXTURE | clamp;
        r.execute(vec![colored(s, [255.0; 4], 65537.0, plain_key(false, true, true))]);
        assert_eq!(&pixel(&r)[..3], &[expected; 3], "iterated Z clamp {clamp}");
    }
}

#[test]
fn trilinear_reverse_factors_follow_absolute_odd_level_boundaries() {
    let gpu = Gpu::headless().unwrap();
    let mut r = Renderer::new(&gpu, None, (8, 8), 1).unwrap();
    r.execute(vec![Command::CreateTexture {
        id: 1,
        levels: vec![(2, 2, [255, 0, 0, 255].repeat(4)), (1, 1, vec![255, 0, 0, 255])],
    }]);
    let mut s = state();
    s.texture_raster[0] = tr::REVERSE_ODD;
    s.texture_lod[0] = [0.0, 511.0, 0.0, 0.0];
    s.combine[2] =
        TexCombine::new(C::ScaleOtherMinusLocalAddLocal, F::OneMinusLodFraction, C::Local, F::Zero, false, false)
            .pack();
    for (lod, expected) in [(0.0, 0), (255.0, 254), (256.0, 254), (511.0, 0)] {
        r.execute(vec![draw(s, [0.0, 0.0, 1.0], lod, [[0.0; 3]; 2])]);
        assert_eq!(pixel(&r)[0], expected, "absolute LOD {lod}");
    }
}

#[test]
fn pattern_stipple_and_chroma_ranges_reject_the_expected_pixels() {
    let gpu = Gpu::headless().unwrap();
    let mut r = Renderer::new(&gpu, None, (8, 8), 1).unwrap();
    let mut s = state();
    s.flags[0] |= flag::PATTERN_STIPPLE;
    s.raster[2] = !(1 << 14); // pixel (1,1) is bit 14; pixel (2,1) is bit 13.
    r.execute(vec![colored(s, [255.0; 4], 0.0, plain_key(false, true, true))]);
    let p = r.read_color(Buffer::Back);
    assert_eq!(&p[36..40], &[0, 0, 0, 255]);
    assert_eq!(&p[40..44], &[255; 4]);
    s.flags[0] = flag::EXPLICIT_TEXTURE | flag::CHROMA | flag::CHROMA_RANGE;
    s.flags[2] = 0x202020;
    s.raster[0] = 0xa0a0a0;
    r.execute(vec![colored(s, [128.0; 4], 0.0, plain_key(false, true, true))]);
    assert_eq!(pixel(&r), [0, 0, 0, 255]);
    s.raster[1] = 8 | 7; // Union of exclusive ranges: every component is inside, so accept.
    r.execute(vec![colored(s, [128.0; 4], 0.0, plain_key(false, true, true))]);
    assert_eq!(pixel(&r), [128; 4]);
}

#[test]
fn explicit_alpha_sources_use_low_depth_byte_integer_w_and_zero() {
    let gpu = Gpu::headless().unwrap();
    let mut r = Renderer::new(&gpu, None, (8, 8), 1).unwrap();
    for (source, expected) in [(2, 52), (3, 3)] {
        let Command::Draw(mut d) = colored(state(), [255.0; 4], 4660.0, plain_key(false, true, true)) else {
            unreachable!()
        };
        d.state.combine[1] = 1 | (source << 9);
        for v in &mut d.vertices {
            v.oow = 3.75;
        }
        r.execute(vec![Command::Draw(d)]);
        assert_eq!(pixel(&r)[3], expected);
    }
    let Command::Draw(mut d) = colored(state(), [255.0; 4], 0.0, plain_key(false, true, true)) else { unreachable!() };
    // Scale other by one, with the hardware's zero other source.
    d.state.combine[0] = 3 | (8 << 5) | (3 << 11);
    d.state.combine[1] = d.state.combine[0];
    r.execute(vec![Command::Draw(d)]);
    assert_eq!(pixel(&r), [0; 4]);
}

#[test]
fn split_mip_wrapping_keeps_rectangular_dimensions_at_least_one() {
    let gpu = Gpu::headless().unwrap();
    let mut r = Renderer::new(&gpu, None, (8, 8), 1).unwrap();
    r.execute(vec![Command::CreateTexture {
        id: 1,
        levels: vec![
            (4, 1, [255, 0, 0, 255].repeat(4)),
            (2, 1, [0, 0, 255, 255].repeat(2)),
            (1, 1, vec![0, 0, 255, 255]),
        ],
    }]);
    let mut s = state();
    s.texture_raster[2] = 5;
    s.texture_lod[0] = [0.0, 512.0, 0.0, 0.0];
    r.execute(vec![draw(s, [0.0, 4.0, 1.0], 256.0, [[0.0; 3]; 2])]);
    assert_eq!(pixel(&r), [0, 0, 255, 255]);
}

#[test]
fn destination_reconstruction_preserves_dithered_rgb565_when_blending() {
    let gpu = Gpu::headless().unwrap();
    for scale in [1, 2] {
        for mode in [1, 2] {
            let mut r = Renderer::new(&gpu, None, (8, 8), scale).unwrap();
            let key = plain_key(false, true, true);
            let mut initial = state();
            initial.flags[0] = 0;
            let mut blend = initial;
            blend.flags[0] = 128 | (mode << 8) | flag::DESTINATION_DITHER;
            blend.blend = [0, 4, 0, 4];
            let mut without = blend;
            without.flags[0] &= !flag::DESTINATION_DITHER;
            r.try_execute(vec![
                colored(initial, [132.0, 130.0, 132.0, 255.0], 0.0, key),
                colored(without, [0.0; 4], 0.0, key),
            ])
            .unwrap();
            let (_, pixels) = r.try_read_scaled_color(Buffer::Back).unwrap();
            assert!(pixels.as_chunks::<4>().0.iter().any(|p| *p != [132, 130, 132, 255]));
            r.try_execute(vec![
                colored(initial, [132.0, 130.0, 132.0, 255.0], 0.0, key),
                colored(blend, [0.0; 4], 0.0, key),
            ])
            .unwrap();
            let (_, pixels) = r.try_read_scaled_color(Buffer::Back).unwrap();
            assert!(
                pixels.as_chunks::<4>().0.iter().all(|p| *p == [132, 130, 132, 255]),
                "destination RGB565 changed at scale {scale}, dither mode {mode}"
            );
        }
    }
}

#[test]
fn feedback_preserves_order_for_small_scissored_overlapping_triangles() {
    let gpu = Gpu::headless().unwrap();
    for scale in [1, 2] {
        let mut r = Renderer::new(&gpu, None, (8, 8), scale).unwrap();
        let key = plain_key(false, true, true);
        let mut initial = state();
        initial.flags[0] = 0;
        let mut blend = initial;
        blend.flags[0] = 128;
        blend.blend = [0, 5, 4, 0];
        let Command::Draw(mut small) = colored(blend, [0.0, 0.0, 0.0, 128.0], 0.0, key) else { unreachable!() };
        for (v, pos) in small.vertices.iter_mut().zip([[1.0, 1.0], [5.0, 1.0], [1.0, 5.0]]) {
            v.pos = pos;
        }
        small.scissor = Rect { x: 2, y: 2, width: 1, height: 1 };
        r.try_execute(vec![
            colored(initial, [132.0, 130.0, 132.0, 255.0], 0.0, key),
            Command::Draw(small.clone()),
            Command::Draw(small),
        ])
        .unwrap();
        let pixels = r.read_color(Buffer::Back);
        assert_eq!(&pixels[(2 * 8 + 2) * 4..(2 * 8 + 2) * 4 + 3], &[33, 32, 33]);
        assert_eq!(&pixels[..3], &[132, 130, 132]);
    }
}
