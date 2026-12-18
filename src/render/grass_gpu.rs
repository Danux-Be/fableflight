//! The grass on the GPU (grass.rs has the plan): the grass map baked from the
//! terrain, the wind field and the light over it worked out in compute, and
//! the blades and tufts drawn into the G-buffer.

use super::{msaa, ALL_STAGES, AMB, DEPTH, HDR};
use crate::grass::{self, Draw, GrassU, Patch};

pub(super) const MAP_H: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
pub(super) const MAP_C: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const WIND: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub struct GrassGpu {
    ub: wgpu::Buffer,
    inst: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    pub(super) map_h: wgpu::TextureView,
    pub(super) map_c: wgpu::TextureView,
    bg_draw: [wgpu::BindGroup; 2],
    bg_cs: [wgpu::BindGroup; 2],
    pub(super) p_map: wgpu::RenderPipeline,
    pub(super) p_cut_road: wgpu::RenderPipeline,
    pub(super) p_cut_field: wgpu::RenderPipeline,
    p_wind: wgpu::ComputePipeline,
    p_light: wgpu::ComputePipeline,
    p_near: wgpu::RenderPipeline,
    p_far: wgpu::RenderPipeline,
    /// the wind field's corner last frame (None: start afresh)
    prev: Option<[i64; 2]>,
    frame_no: u32,
    /// which of the two wind textures this frame writes (and draws from)
    parity: usize,
    /// the runs of patches drawn alike (grass.rs `Frame::patches`)
    draws: Vec<Draw>,
    /// where in the index buffer the blades of each vertex count start
    /// (grass.rs BLADE_VERTS), then the tufts' (TUFT_VERTS)
    starts: [u32; 5],
    /// drawn this frame
    pub(super) on: bool,
    /// the grass map's projection this frame (render.rs GRASS_SLOT)
    pub(super) vp: [[f32; 4]; 4],
}

fn tex(d: &wgpu::Device, label: &str, n: u32, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::TextureView {
    d.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
    .create_view(&Default::default())
}

fn sampled(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: ALL_STAGES,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        count: None,
    }
}

fn storage(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: WIND, view_dimension: wgpu::TextureViewDimension::D2 },
        count: None,
    }
}

impl GrassGpu {
    /// `l_tile`, `l_tileu`, `l_casc`: the terrain tile's, the road and
    /// airfield uniform's and the cascade matrix's layouts; the modules the
    /// grass map is baked with (terrain, roads, airfield) and the grass's own.
    #[allow(clippy::too_many_arguments)]
    pub fn new(d: &wgpu::Device, l0: &wgpu::BindGroupLayout, l_tile: &wgpu::BindGroupLayout, l_tileu: &wgpu::BindGroupLayout, l_casc: &wgpu::BindGroupLayout, m_terrain: &wgpu::ShaderModule, m_road: &wgpu::ShaderModule, m_field: &wgpu::ShaderModule, m_grass: &wgpu::ShaderModule) -> Self {
        use wgpu::util::DeviceExt;
        use wgpu::TextureUsages as T;
        let ub = d.create_buffer(&wgpu::BufferDescriptor { label: Some("grass"), size: std::mem::size_of::<GrassU>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let inst = d.create_buffer(&wgpu::BufferDescriptor { label: Some("grass patches"), size: (grass::MAX_PATCHES * std::mem::size_of::<Patch>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut idx = Vec::new();
        let mut starts = [0; 5];
        let runs = grass::BLADE_VERTS.iter().map(|&v| (grass::NEAR_BLADES, v)).chain(grass::TUFT_VERTS.iter().map(|&v| (grass::FAR_BLADES, v)));
        for (i, (blades, verts)) in runs.enumerate() {
            starts[i] = idx.len() as u32;
            idx.extend(grass::blade_indices(blades, verts));
        }
        let ibuf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("grass blades"), contents: bytemuck::cast_slice(&idx), usage: wgpu::BufferUsages::INDEX });
        let map_h = tex(d, "grass map height", grass::MAP_N, MAP_H, T::RENDER_ATTACHMENT | T::TEXTURE_BINDING);
        let map_c = tex(d, "grass map", grass::MAP_N, MAP_C, T::RENDER_ATTACHMENT | T::TEXTURE_BINDING);
        let wind = [0, 1].map(|_| tex(d, "grass wind", grass::WIND_N, WIND, T::STORAGE_BINDING | T::TEXTURE_BINDING));
        let lsun = tex(d, "grass sun", grass::LIGHT_N, WIND, T::STORAGE_BINDING | T::TEXTURE_BINDING);
        let lamb = tex(d, "grass sky", grass::LIGHT_N, WIND, T::STORAGE_BINDING | T::TEXTURE_BINDING);
        let ub_e = super::ub_entry(0, false, std::mem::size_of::<GrassU>() as u64);
        let l_draw = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("grass"), entries: &[ub_e, sampled(1, false), sampled(2, true), sampled(3, true), sampled(4, true), sampled(5, true)] });
        let l_cs = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("grass sim"), entries: &[ub_e, sampled(1, false), sampled(6, true), storage(7), storage(8), storage(9)] });
        let ubr = super::buf_res(0, &ub, std::mem::size_of::<GrassU>() as u64);
        let tr = super::tex_res;
        let bg_draw = [0, 1].map(|k| d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("grass"), layout: &l_draw, entries: &[ubr.clone(), tr(1, &map_h), tr(2, &map_c), tr(3, &wind[k]), tr(4, &lsun), tr(5, &lamb)] }));
        let bg_cs = [0, 1].map(|k| d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("grass sim"), layout: &l_cs, entries: &[ubr.clone(), tr(1, &map_h), tr(6, &wind[1 - k]), tr(7, &wind[k]), tr(8, &lsun), tr(9, &lamb)] }));

        let pl = |groups: &[Option<&wgpu::BindGroupLayout>]| d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, immediate_size: 0 });
        let vb = |stride: u64, step_mode, attributes| Some(wgpu::VertexBufferLayout { array_stride: stride, step_mode, attributes });
        const A_TERRAIN: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Float32, 4 => Float32x2];
        const A_ROAD: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32];
        const A_AIR: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32x4, 3 => Float32, 4 => Float32x2];
        const A_PATCH: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x2, 1 => Sint32x2, 2 => Uint32];
        let map_targets = |height: bool| [Some(wgpu::ColorTargetState { format: MAP_H, blend: None, write_mask: if height { wgpu::ColorWrites::ALL } else { wgpu::ColorWrites::empty() } }), Some(wgpu::ColorTargetState { format: MAP_C, blend: None, write_mask: wgpu::ColorWrites::ALL })];
        let top = |label: &str, l1: &wgpu::BindGroupLayout, m: &wgpu::ShaderModule, vs: &str, fs: &str, buffers: &[Option<wgpu::VertexBufferLayout>], height: bool| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl(&[Some(l0), Some(l1), Some(l_casc)])),
                vertex: wgpu::VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState { module: m, entry_point: Some(fs), compilation_options: Default::default(), targets: &map_targets(height) }),
                multiview_mask: None,
                cache: None,
            })
        };
        let vert = wgpu::VertexStepMode::Vertex;
        let p_map = top("grass map", l_tile, m_terrain, "vs_grass_map", "fs_grass_map", &[vb(40, vert, &A_TERRAIN[..])], true);
        let p_cut_road = top("grass map roads", l_tileu, m_road, "vs_top", "fs_grass_cut", &[vb(32, vert, &A_ROAD[..])], false);
        let p_cut_field = top("grass map pavement", l_tileu, m_field, "vs_top", "fs_grass_cut", &[vb(56, vert, &A_AIR[..])], false);
        let compute = |label: &str, ep: &str| d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(label), layout: Some(&pl(&[Some(l0), Some(&l_cs)])), module: m_grass, entry_point: Some(ep), compilation_options: Default::default(), cache: None });
        let p_wind = compute("grass wind", "cs_wind");
        let p_light = compute("grass light", "cs_light");
        let targets = [
            Some(wgpu::ColorTargetState { format: HDR, blend: None, write_mask: wgpu::ColorWrites::ALL }),
            Some(wgpu::ColorTargetState { format: HDR, blend: None, write_mask: wgpu::ColorWrites::ALL }),
            Some(wgpu::ColorTargetState { format: AMB, blend: None, write_mask: wgpu::ColorWrites::ALL }),
        ];
        let blades = |label: &str, vs: &str| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl(&[Some(l0), Some(&l_draw)])),
                vertex: wgpu::VertexState { module: m_grass, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[vb(std::mem::size_of::<Patch>() as u64, wgpu::VertexStepMode::Instance, &A_PATCH[..])] },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Greater), stencil: Default::default(), bias: Default::default() }),
                multisample: wgpu::MultisampleState { count: msaa(), mask: !0, alpha_to_coverage_enabled: false },
                fragment: Some(wgpu::FragmentState { module: m_grass, entry_point: Some("fs"), compilation_options: Default::default(), targets: &targets }),
                multiview_mask: None,
                cache: None,
            })
        };
        let p_near = blades("grass blades", "vs_near");
        let p_far = blades("grass tufts", "vs_far");
        GrassGpu { ub, inst, ibuf, map_h, map_c, bg_draw, bg_cs, p_map, p_cut_road, p_cut_field, p_wind, p_light, p_near, p_far, prev: None, frame_no: 0, parity: 0, draws: Vec::new(), starts, on: false, vp: [[0.0; 4]; 4] }
    }

    /// This frame's uniform and patches, from what the game sent (None: no
    /// grass). `cull`: leave out the patches out of `vp`'s view (not for VR,
    /// whose eyes share them).
    pub fn prepare(&mut self, q: &wgpu::Queue, f: Option<&grass::Frame>, g: &super::Globals, cull: bool) {
        let Some(f) = f else {
            (self.on, self.prev) = (false, None);
            return;
        };
        let v = |a: &[f32; 4]| glam::Vec3::new(a[0], a[1], a[2]);
        let (east, north, up) = (v(&g.east), v(&g.north), v(&g.up));
        let vp = if cull { g.view_proj } else { glam::Mat4::IDENTITY.to_cols_array_2d() };
        let (patches, draws) = f.patches(&vp, east, north, up, cull, g.misc[3]);
        if patches.is_empty() {
            (self.on, self.prev) = (false, None);
            return;
        }
        let (u, o) = f.uniform(self.prev, self.frame_no);
        self.prev = Some(o);
        self.frame_no = self.frame_no.wrapping_add(1);
        self.parity ^= 1;
        q.write_buffer(&self.ub, 0, bytemuck::bytes_of(&u));
        q.write_buffer(&self.inst, 0, bytemuck::cast_slice(&patches));
        self.draws = draws;
        self.vp = f.map_vp(east, north);
        self.on = true;
    }

    /// The wind field one step on, and the light over the map (after the map is baked).
    pub fn simulate(&self, enc: &mut wgpu::CommandEncoder, bg0: &wgpu::BindGroup) {
        let mut cp = enc.begin_compute_pass(&Default::default());
        cp.set_bind_group(0, bg0, &[]);
        cp.set_bind_group(1, &self.bg_cs[self.parity], &[]);
        cp.set_pipeline(&self.p_wind);
        cp.dispatch_workgroups(grass::WIND_N.div_ceil(8), grass::WIND_N.div_ceil(8), 1);
        cp.set_pipeline(&self.p_light);
        cp.dispatch_workgroups(grass::LIGHT_N.div_ceil(8), grass::LIGHT_N.div_ceil(8), 1);
    }

    /// The blades (`far` false) or the tufts, into the G-buffer pass (`bg0` bound).
    pub fn draw(&self, rp: &mut wgpu::RenderPass, far: bool) {
        if !self.on || !self.draws.iter().any(|d| d.far == far) {
            return;
        }
        rp.set_bind_group(1, &self.bg_draw[self.parity], &[]);
        rp.set_index_buffer(self.ibuf.slice(..), wgpu::IndexFormat::Uint32);
        rp.set_vertex_buffer(0, self.inst.slice(..));
        rp.set_pipeline(if far { &self.p_far } else { &self.p_near });
        // (the blades are laid out so that any first so many cover a patch
        // evenly: a patch further off draws fewer of them)
        let mut first = 0;
        for d in &self.draws {
            if d.far == far {
                let run = if far { 3 + grass::TUFT_VERTS.iter().position(|&v| v == d.verts).unwrap_or(0) } else { grass::BLADE_VERTS.iter().position(|&v| v == d.verts).unwrap_or(0) };
                let start = self.starts[run];
                rp.draw_indexed(start..start + d.blades * (d.verts - 2) * 3, 0, first..first + d.patches);
            }
            first += d.patches;
        }
    }
}
