// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Ground with pictures laid over it from above (roadmap O50): a way of
//! drawing of its own beside the scenes', used only where there is such a
//! ground to draw ([`crate::Renderer::render_draped`]).
//!
//! The ground comes in square **patches** of [`CELLS`] × [`CELLS`] cells
//! with a skirt down their edges ([`Patch`]), each drawn with one
//! [`Picture`] or a part of one. Where the picture has a gap, or there is
//! none, the patch's own colours are seen.
//!
//! What the graphics card can do is asked, not assumed ([`Limits::of`]);
//! what it cannot make is an error, never a crash.

use wgpu::util::DeviceExt;

use crate::{Bounds, COLOR_FORMAT, DEPTH_FORMAT, Renderer, SAMPLES, Vertex};

/// Cells along a patch.
pub const CELLS: usize = 32;

/// Points along a patch.
pub const SIDE: usize = CELLS + 1;

/// Points of a patch: the grid, then its four edges again, lower.
pub const POINTS: usize = SIDE * SIDE + 4 * SIDE;

/// The pictures' format.
const PICTURE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// What a graphics card holds of draped ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Pixels along a picture at most.
    pub side: u32,
    /// Bytes of pictures and patches at most.
    pub bytes: u64,
    /// Patches drawn at once at most.
    pub drawn: usize,
    /// Pictures sharper at a slant.
    pub slanting: bool,
}

impl Limits {
    /// Those of `device`, made from `adapter`; an error where it cannot
    /// draw pictures.
    ///
    /// No graphics interface says how much memory is free. A card with
    /// small limits otherwise is taken for a small one: half of
    /// everything.
    pub fn of(adapter: &wgpu::Adapter, device: &wgpu::Device) -> Result<Self, String> {
        let f = adapter.get_texture_format_features(PICTURE);
        let wanted = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        if !f.allowed_usages.contains(wanted)
            || !f
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE)
        {
            return Err("the graphics card draws no pictures of this format".into());
        }
        let flags = adapter.get_downlevel_capabilities().flags;
        let slanting = flags.contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING);
        Self::within(&device.limits(), slanting)
    }

    /// Those of a device of `limits`.
    pub fn within(limits: &wgpu::Limits, slanting: bool) -> Result<Self, String> {
        if limits.max_bind_groups < 2
            || limits.max_sampled_textures_per_shader_stage < 1
            || limits.max_samplers_per_shader_stage < 1
            || limits.max_vertex_buffers < 3
        {
            return Err("the graphics card has no room for pictures".into());
        }
        let small = limits.max_texture_dimension_2d < 8192;
        Ok(Self {
            side: limits.max_texture_dimension_2d,
            bytes: if small { 80 << 20 } else { 160 << 20 },
            drawn: if small { 160 } else { 320 },
            slanting,
        })
    }
}

/// A picture with its smaller copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    /// Pixels along it.
    pub side: u32,
    /// The picture, then each half the size of the one before: red, green,
    /// blue (sRGB) multiplied with alpha, alpha.
    pub levels: Vec<Vec<u8>>,
}

impl Pixels {
    /// Of `rgba` (sRGB, alpha 0 or 255), `side` × `side` pixels, with its
    /// smaller copies.
    pub fn new(side: u32, rgba: Vec<u8>) -> Result<Self, String> {
        let n = side as usize;
        if side == 0 || !side.is_power_of_two() || rgba.len() != 4 * n * n {
            return Err("a picture that is not square".into());
        }
        let mut levels = vec![rgba];
        // (A gap's colour is not to bleed into its neighbours.)
        for p in levels[0].as_chunks_mut::<4>().0 {
            if p[3] == 0 {
                *p = [0; 4];
            }
        }
        let mut wide = n;
        while wide > 1 {
            let from = levels.last().expect("one above");
            let half = wide / 2;
            let mut to = Vec::with_capacity(4 * half * half);
            for j in 0..half {
                let (a, b) = (4 * 2 * j * wide, 4 * (2 * j + 1) * wide);
                for i in 0..half {
                    let k = 8 * i;
                    for c in 0..4 {
                        let four = u16::from(from[a + k + c])
                            + u16::from(from[a + k + 4 + c])
                            + u16::from(from[b + k + c])
                            + u16::from(from[b + k + 4 + c]);
                        to.push(((four + 2) / 4) as u8);
                    }
                }
            }
            levels.push(to);
            wide = half;
        }
        Ok(Self { side, levels })
    }

    /// Its bytes.
    pub fn bytes(&self) -> u64 {
        self.levels.iter().map(|l| l.len() as u64).sum()
    }
}

/// A picture on the graphics card.
#[derive(Debug)]
pub struct Picture {
    group: wgpu::BindGroup,
    bytes: u64,
}

impl Picture {
    /// Bytes on the graphics card.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }
}

/// The points of a patch, to be put on the graphics card.
#[derive(Debug, Clone, Default)]
pub struct PatchMesh {
    /// Its points: the grid row by row from its north-west corner, then
    /// the edges north, south, west, east, lower.
    pub points: Vec<Vertex>,
    /// Its triangles where some points are missing (none: all of them).
    pub triangles: Option<Vec<u16>>,
}

/// A patch of ground on the graphics card.
#[derive(Debug)]
pub struct Patch {
    points: wgpu::Buffer,
    triangles: Option<(wgpu::Buffer, u32)>,
    bytes: u64,
}

impl Patch {
    /// Puts `mesh` on the graphics card.
    pub fn new(device: &wgpu::Device, mesh: &PatchMesh) -> Self {
        debug_assert_eq!(mesh.points.len(), POINTS);
        let buffer = |bytes: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("draped ground"),
                contents: bytes,
                usage,
            })
        };
        let points = buffer(
            bytemuck::cast_slice(&mesh.points),
            wgpu::BufferUsages::VERTEX,
        );
        let triangles = mesh.triangles.as_ref().map(|t| {
            // (Whole words: a buffer's size is a multiple of four bytes.)
            let mut t = t.clone();
            let n = t.len() as u32;
            t.resize(t.len().next_multiple_of(2).max(2), 0);
            let b = buffer(bytemuck::cast_slice(&t), wgpu::BufferUsages::INDEX);
            (b, n)
        });
        let bytes = points.size() + triangles.as_ref().map_or(0, |t| t.0.size());
        Self {
            points,
            triangles,
            bytes,
        }
    }

    /// Bytes on the graphics card.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }
}

/// The triangles of a patch: two a cell, split from north-east to
/// south-west as everywhere, and the skirts; those at a point `missing`
/// left out.
pub fn triangles(missing: impl Fn(usize) -> bool) -> Vec<u16> {
    let mut out = Vec::with_capacity(6 * CELLS * (CELLS + 4));
    let mut add = |t: [usize; 3]| {
        if !t.iter().any(|&k| missing(k)) {
            out.extend(t.map(|k| k as u16));
        }
    };
    for j in 0..CELLS {
        for i in 0..CELLS {
            let a = j * SIDE + i;
            let (b, c, d) = (a + 1, a + SIDE, a + SIDE + 1);
            add([a, c, b]);
            add([b, c, d]);
        }
    }
    for e in 0..4 {
        for i in 0..CELLS {
            let (a, b) = (edge(e, i), edge(e, i + 1));
            let low = SIDE * SIDE + e * SIDE + i;
            add([a, low, b]);
            add([b, low, low + 1]);
        }
    }
    out
}

/// Point `i` of edge `e` (north, south, west, east) in the grid.
pub fn edge(e: usize, i: usize) -> usize {
    match e {
        0 => i,
        1 => CELLS * SIDE + i,
        2 => i * SIDE,
        _ => i * SIDE + CELLS,
    }
}

/// A patch to draw, with its picture.
#[derive(Debug, Clone, Copy)]
pub struct Draped<'a> {
    /// The ground.
    pub patch: &'a Patch,
    /// The picture over it (none: its own colours), the part of the
    /// picture: its left upper corner and its width, of the whole
    /// picture's width 1.
    pub picture: Option<(&'a Picture, [f32; 2], f32)>,
}

/// What draws draped ground.
#[derive(Debug)]
pub struct Drape {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// A patch whole.
    triangles: (wgpu::Buffer, u32),
    /// Where the points lie in the patch, 0 to 1.
    places: wgpu::Buffer,
    /// Of what is drawn in one frame: which part of its picture.
    parts: wgpu::Buffer,
    /// A picture of one clear pixel.
    none: Picture,
    limits: Limits,
    /// The scenes' origin the patches' points are relative to.
    pub origin: [f64; 3],
}

/// What a step gave, or what the graphics card said against it.
fn checked<T>(device: &wgpu::Device, make: impl FnOnce() -> T) -> Result<T, String> {
    let valid = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let made = make();
    let errors = [memory.pop(), valid.pop()].map(pollster::block_on);
    match errors.into_iter().flatten().next() {
        Some(e) => Err(e.to_string()),
        None => Ok(made),
    }
}

impl Drape {
    /// What `renderer` needs to draw draped ground, its points relative to
    /// `origin`.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        renderer: &Renderer,
        limits: Limits,
        origin: [f64; 3],
    ) -> Result<Self, String> {
        checked(device, || {
            Self::made(device, queue, renderer, limits, origin)
        })?
    }

    fn made(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        renderer: &Renderer,
        limits: Limits,
        origin: [f64; 3],
    ) -> Result<Self, String> {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("draped ground"),
            source: wgpu::ShaderSource::Wgsl(include_str!("drape.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("draped picture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("draped picture"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: if limits.slanting { 4 } else { 1 },
            ..Default::default()
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("draped ground"),
            bind_group_layouts: &[Some(&renderer.layout), Some(&layout)],
            immediate_size: 0,
        });
        let buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: 16,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![2 => Float32x4],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: 8,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![3 => Float32x2],
            }),
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("draped ground"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_drape"),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_drape"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                // As the scenes' surfaces: lines on it stay visible.
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 1.0,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let whole = triangles(|_| false);
        let index = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("draped ground"),
            contents: bytemuck::cast_slice(&whole),
            usage: wgpu::BufferUsages::INDEX,
        });
        let places: Vec<[f32; 2]> = (0..POINTS)
            .map(|k| {
                let k = match k.checked_sub(SIDE * SIDE) {
                    Some(low) => edge(low / SIDE, low % SIDE),
                    None => k,
                };
                [k % SIDE, k / SIDE].map(|v| v as f32 / CELLS as f32)
            })
            .collect();
        let places = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("draped ground"),
            contents: bytemuck::cast_slice(&places),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let parts = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("draped ground"),
            size: 16 * limits.drawn as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let clear = Pixels::new(1, vec![0; 4])?;
        let none = picture(device, queue, &layout, &sampler, &clear);
        Ok(Self {
            pipeline,
            layout,
            sampler,
            triangles: (index, whole.len() as u32),
            places,
            parts,
            none,
            limits,
            origin,
        })
    }

    /// What it may hold.
    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Puts `pictures` and `patches` on the graphics card; an error (no
    /// memory left) where it does not take them.
    pub fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pictures: &[&Pixels],
        patches: &[&PatchMesh],
    ) -> Result<(Vec<Picture>, Vec<Patch>), String> {
        if pictures.is_empty() && patches.is_empty() {
            return Ok((Vec::new(), Vec::new()));
        }
        if pictures.iter().any(|p| p.side > self.limits.side) {
            return Err("a picture larger than the graphics card takes".into());
        }
        checked(device, || {
            let pictures = pictures
                .iter()
                .map(|p| picture(device, queue, &self.layout, &self.sampler, p))
                .collect();
            let patches = patches.iter().map(|m| Patch::new(device, m)).collect();
            (pictures, patches)
        })
    }

    /// Says which part of its picture each of `ground` shows.
    pub(crate) fn prepare(&self, queue: &wgpu::Queue, ground: &[Draped<'_>]) {
        let parts: Vec<[f32; 4]> = ground
            .iter()
            .take(self.limits.drawn)
            .map(|d| match d.picture {
                Some((_, at, wide)) => [at[0], at[1], wide, 1.0],
                None => [0.0; 4],
            })
            .collect();
        if !parts.is_empty() {
            queue.write_buffer(&self.parts, 0, bytemuck::cast_slice(&parts));
        }
    }

    /// Draws `ground` (as many as [`Limits::drawn`]) in `pass`, whose
    /// first bind group are the renderer's uniforms.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, ground: &[Draped<'_>]) {
        if ground.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(2, self.places.slice(..));
        for (k, d) in ground.iter().take(self.limits.drawn).enumerate() {
            let picture = d.picture.map_or(&self.none, |p| p.0);
            pass.set_bind_group(1, &picture.group, &[]);
            pass.set_vertex_buffer(0, d.patch.points.slice(..));
            // (From its own place in the buffer: not every graphics
            // interface starts at another instance than the first.)
            let at = 16 * k as u64;
            pass.set_vertex_buffer(1, self.parts.slice(at..at + 16));
            let (index, n) = d.patch.triangles.as_ref().unwrap_or(&self.triangles);
            pass.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..*n, 0, 0..1);
        }
    }
}

fn picture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    pixels: &Pixels,
) -> Picture {
    let size = |level: usize| {
        let side = (pixels.side >> level).max(1);
        wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        }
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("draped picture"),
        size: size(0),
        mip_level_count: pixels.levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: PICTURE,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (level, data) in pixels.levels.iter().enumerate() {
        let to = size(level);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                mip_level: level as u32,
                ..texture.as_image_copy()
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * to.width),
                rows_per_image: Some(to.height),
            },
            to,
        );
    }
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("draped picture"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &texture.create_view(&Default::default()),
                ),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    Picture {
        group,
        bytes: pixels.bytes(),
    }
}

/// The lowest and highest place of `points`, relative to `origin`.
pub fn bounds(points: &[Vertex], origin: [f64; 3]) -> Option<Bounds> {
    let mut all = points
        .iter()
        .filter(|p| p.position.iter().all(|v| v.is_finite()));
    let at = |p: &Vertex| [0, 1, 2].map(|k| f64::from(p.position[k]) + origin[k]);
    let first = at(all.next()?);
    let mut b = Bounds {
        min: first,
        max: first,
    };
    all.for_each(|p| b.add(at(p)));
    Some(b)
}
