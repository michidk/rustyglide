//! Plain-data commands the core produces and the renderer consumes.

use crate::types::{Buffer, ClampMode, CmpFnc, FilterMode, MipMapMode};
use crate::vertex::DrawVertex;
use bytemuck::{Pod, Zeroable};

/// Identifies a decoded texture the renderer holds.
pub type TextureId = u32;

/// Per-draw state for the fixed-function shader. Layout is shared with
/// `shader.wgsl`; every field is a 16-byte vector so it matches WGSL's
/// uniform layout without padding rules.
#[repr(C)]
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ShaderState {
    /// Packed color combine, alpha combine, TMU0 combine, TMU1 combine.
    pub combine: [u32; 4],
    /// Flag bits, alpha test (function | ref << 8), chroma key RGB, fog mode | depth mode << 12.
    pub flags: [u32; 4],
    /// Constant color, 0..=1.
    pub constant: [f32; 4],
    /// Fog color, 0..=1.
    pub fog_color: [f32; 4],
    /// 1/s range and 1/t range of TMU0 then TMU1 (Glide's 0..256 space to 0..1).
    pub tex_scale: [f32; 4],
    /// LOD bias of TMU0 and TMU1, depth bias, and the depth of clears and LFB writes.
    pub bias: [f32; 4],
    /// Detail bias, scale and max of TMU0; unused.
    pub detail0: [f32; 4],
    /// Detail bias, scale and max of TMU1; unused.
    pub detail1: [f32; 4],
    /// Glide screen width, height and internal scale; w unused.
    pub screen: [f32; 4],
    /// The 64-entry fog table, four entries per word.
    pub fog_table: [u32; 16],
    /// Signed hardware fog deltas, two i16 values per word. Used only
    /// with EXPLICIT_FOG_DELTA; slopes are independent of adjacent entries.
    #[serde(default)]
    pub fog_delta: [u32; 32],
    /// Per TMU: level mask, first absolute LOD, last LOD, mip mode and blend.
    pub mipmap: [u32; 4],
    /// RGB and alpha source/destination factors, for hardware pixel blending.
    pub blend: [u32; 4],
    /// Explicit texture flags and available absolute mip-level masks, per TMU.
    pub texture_raster: [u32; 4],
    /// Absolute minimum LOD, maximum LOD, bias and first stored level (8.8).
    pub texture_lod: [[f32; 4]; 2],
    /// Independent other-color source for explicit raster clients.
    pub other_constant: [f32; 4],
    /// Chroma upper bound, range controls, stipple pattern and Y origin.
    pub raster: [u32; 4],
}

/// Bits of `ShaderState::flags[0]`.
pub mod flag {
    pub const TMU0: u32 = 1 << 0;
    pub const TMU1: u32 = 1 << 1;
    pub const CHROMA: u32 = 1 << 2;
    pub const ALPHA_CONTROLS_ITRGB: u32 = 1 << 3;
    /// Use programmed signed fog slopes and the hardware integer equation.
    pub const EXPLICIT_FOG_DELTA: u32 = 1 << 4;
    /// LFB write through the pixel pipeline (fog, alpha test, chroma key).
    pub const LFB_PIPELINE: u32 = 1 << 5;
    /// LFB write carries its own depth.
    pub const LFB_DEPTH: u32 = 1 << 6;
    /// Sample textures from explicit affine LOD and screen-space gradients.
    pub const EXPLICIT_TEXTURE: u32 = 1 << 10;
    pub const PATTERN_STIPPLE: u32 = 1 << 11;
    pub const ALPHA_MASK: u32 = 1 << 12;
    pub const CHROMA_RANGE: u32 = 1 << 13;
    pub const CLAMP_ITERANTS: u32 = 1 << 14;
    /// Auxiliary storage contains 8-bit alpha in a 16-bit word.
    pub const AUX_ALPHA: u32 = 1 << 15;
    /// Compare bias.w against auxiliary storage, writing interpolated depth.
    /// Comparison function occupies bits 20..22.
    pub const CONSTANT_DEPTH_TEST: u32 = 1 << 16;
    /// With CONSTANT_DEPTH_TEST, compare interpolated depth instead of bias.w.
    /// Auxiliary alpha writes can then store alpha after the depth comparison.
    pub const INTERPOLATED_DEPTH_TEST: u32 = 1 << 17;
    /// Reconstruct RGB565 destination components using the ordered threshold
    /// before integer blending. Requires the integer pixel pipeline (bit 7).
    pub const DESTINATION_DITHER: u32 = 1 << 18;
}

/// Per-TMU bits in `ShaderState::texture_raster[0..2]`.
pub mod texture_raster {
    pub const PERSPECTIVE: u32 = 1;
    pub const CLAMP_NEGATIVE_W: u32 = 1 << 1;
    pub const DITHER_LOD: u32 = 1 << 2;
    pub const REVERSE_ODD: u32 = 1 << 3;
    pub const BILINEAR_MIN: u32 = 1 << 4;
    pub const BILINEAR_MAG: u32 = 1 << 5;
    pub const CLAMP_S: u32 = 1 << 6;
    pub const CLAMP_T: u32 = 1 << 7;
    /// Bilinear fraction mask occupies bits 8..15.
    pub const FRACTION_SHIFT: u32 = 8;
}

/// Source and destination blend factors for color and alpha, Glide values.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Blend {
    pub rgb_src: crate::types::BlendFactor,
    pub rgb_dst: crate::types::BlendFactor,
    pub alpha_src: crate::types::BlendFactor,
    pub alpha_dst: crate::types::BlendFactor,
}

/// The fixed state a GPU pipeline is built for.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PipelineKey {
    /// `None` when blending is off (ONE, ZERO).
    pub blend: Option<Blend>,
    /// `None` when the depth test is off.
    pub depth_compare: Option<CmpFnc>,
    pub depth_write: bool,
    pub write_rgb: bool,
    pub write_alpha: bool,
}

/// How a TMU's texture is sampled.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SamplerKey {
    pub min: FilterMode,
    pub mag: FilterMode,
    pub mipmap: MipMapMode,
    /// Linear blending between mipmap levels.
    pub lod_blend: bool,
    pub clamp_s: ClampMode,
    pub clamp_t: ClampMode,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureBinding {
    pub texture: TextureId,
    pub sampler: SamplerKey,
}

/// A pixel rectangle with an upper-left origin.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Triangles sharing one state, drawn into `buffer`.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct DrawBatch {
    pub buffer: Buffer,
    pub pipeline: PipelineKey,
    pub state: ShaderState,
    pub textures: [Option<TextureBinding>; 2],
    pub scissor: Rect,
    pub vertices: Vec<DrawVertex>,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub enum Command {
    /// Select a physical color target for following drawing operations.
    /// `None` restores Glide's logical front/back buffer selection.
    SelectTarget {
        index: Option<u32>,
    },
    /// Select the physical color target displayed by the renderer.
    SelectFront {
        index: u32,
    },
    Draw(DrawBatch),
    /// Clears `rect` of `buffer`; each part only when its write flag is set.
    Clear {
        buffer: Buffer,
        rect: Rect,
        color: [f32; 4],
        depth: f32,
        write_rgb: bool,
        write_alpha: bool,
        write_depth: bool,
        /// Hardware pixel flag and dither mode, zero for RGBA8 clears.
        pixel_mode: u32,
    },
    /// Adds a texture: RGBA8 levels, largest first.
    CreateTexture {
        id: TextureId,
        levels: Vec<(u32, u32, Vec<u8>)>,
    },
    DestroyTexture(TextureId),
    /// Pixels written through the LFB: RGBA8 rows (top first) of `rect`,
    /// a mask of written pixels and optional 16-bit depth values. With
    /// `pipeline` set the pixels are blended and depth tested like a draw
    /// using `pipeline_key` and `state`.
    LfbWrite {
        buffer: Buffer,
        rect: Rect,
        rgba: Vec<u8>,
        mask: Vec<u8>,
        depth: Option<Vec<u16>>,
        pipeline: Option<(PipelineKey, ShaderState)>,
        scissor: Rect,
    },
    /// Shows the back buffer: buffers are exchanged.
    Swap {
        interval: u32,
    },
}
