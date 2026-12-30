//! Wallpapers that change: pictures of a film, and what an app's own shader draws. Each has one
//! texture with all its smaller copies, which is painted again and again.

use super::{Gpu, IMAGE_FORMAT, begin, bind, checked, mip_view, source_bind};
use crate::background::Drawn;
use crate::film::{Film, Format, Layout};
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use std::sync::Arc;

/// What does not depend on a single wallpaper. It is made when the first one needs it.
#[derive(Default)]
pub(super) struct Tools {
    film: Option<wgpu::RenderPipeline>,
    /// For the shaders of the wallpapers on show.
    own: HashMap<Arc<str>, wgpu::RenderPipeline>,
    /// What those can use: the numbers of `own.wgsl` and nothing else.
    own_layout: Option<(wgpu::BindGroupLayout, wgpu::PipelineLayout)>,
}

pub(super) struct Moving {
    texture: wgpu::Texture,
    mips: Vec<wgpu::TextureView>,
    /// Reads the copy before each one.
    binds: Vec<wgpu::BindGroup>,
    pub view: wgpu::TextureView,
    planes: Option<Planes>,
    uniforms: Option<(wgpu::Buffer, wgpu::BindGroup)>,
    /// The version that is on it.
    pub version: Option<u64>,
    /// How many of the smaller copies are of this version.
    made: usize,
}

/// Brightness and colour of a video.
struct Planes {
    format: Format,
    light: wgpu::Texture,
    color: wgpu::Texture,
    bind: wgpu::BindGroup,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FilmUniform {
    size: [f32; 2],
    first: [f32; 2],
    colors: crate::film::Yuv,
    turns: u32,
    _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct OwnUniform {
    size: [f32; 2],
    pointer: [f32; 2],
    colors: [[f32; 4]; 4],
    time: f32,
    _pad: [f32; 7],
}

/// The pipeline that makes a smaller copy, and what it reads with.
pub(super) struct Shrink<'a> {
    pub layout: &'a wgpu::BindGroupLayout,
    pub sampler: &'a wgpu::Sampler,
    pub pipeline: &'a wgpu::RenderPipeline,
}

fn texture(d: &wgpu::Device, label: &str, w: u32, h: u32, mips: u32, format: wgpu::TextureFormat, paint: bool) -> wgpu::Texture {
    use wgpu::TextureUsages as U;
    d.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: U::TEXTURE_BINDING | U::COPY_DST | if paint { U::RENDER_ATTACHMENT } else { U::empty() },
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn pipeline(d: &wgpu::Device, label: &str, layout: Option<&wgpu::PipelineLayout>, module: &wgpu::ShaderModule, vs: &str, fs: &str) -> wgpu::RenderPipeline {
    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout,
        vertex: wgpu::VertexState { module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &[Some(IMAGE_FORMAT.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn uniform(d: &wgpu::Device, size: usize) -> wgpu::Buffer {
    super::make_buffer(d, size as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST)
}

fn write(gpu: &Gpu, to: &wgpu::Texture, data: &[u8], offset: usize, row: u32) {
    gpu.queue.write_texture(
        to.as_image_copy(),
        data,
        wgpu::TexelCopyBufferLayout { offset: offset as u64, bytes_per_row: Some(row), rows_per_image: None },
        to.size(),
    );
}

impl Moving {
    pub fn new(d: &wgpu::Device, w: u32, h: u32, s: &Shrink) -> Moving {
        let levels = 32 - w.max(h).leading_zeros();
        let texture = texture(d, "moving wallpaper", w, h, levels, IMAGE_FORMAT, true);
        let mips: Vec<_> = (0..levels).map(|i| mip_view(&texture, i)).collect();
        let binds = mips.iter().take(levels as usize - 1).map(|v| source_bind(d, s.layout, v, s.sampler)).collect();
        Moving { view: texture.create_view(&Default::default()), texture, mips, binds, planes: None, uniforms: None, version: None, made: 0 }
    }
    pub fn size(&self) -> (u32, u32) {
        (self.texture.width(), self.texture.height())
    }

    /// The smallest copy there can be.
    pub fn top(&self) -> usize {
        self.binds.len()
    }
    /// Make the smaller copies up to number `to`, as far as they are not there yet.
    pub fn shrink(&mut self, enc: &mut wgpu::CommandEncoder, s: &Shrink, to: usize) {
        let from = self.made;
        self.made = from.max(to);
        for (bind, to) in self.binds.iter().zip(&self.mips[1..]).take(to).skip(from) {
            let mut pass = begin(enc, "moving wallpaper, smaller", to, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
            pass.set_pipeline(s.pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Put the next picture of a film on it.
    pub fn show(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, tools: &mut Tools, film: &Film, s: &Shrink) {
        let Some(data) = film.data() else { return };
        let (d, format) = (&gpu.device, film.format);
        match format.layout {
            Layout::Rgba => write(gpu, &self.texture, data, 0, format.width * 4),
            Layout::Nv12 { stride, rows, .. } => {
                let pipeline = tools.film.get_or_insert_with(|| {
                    let module = d.create_shader_module(wgpu::include_wgsl!("film.wgsl"));
                    pipeline(d, "video", None, &module, "vs", "fs")
                });
                if self.planes.as_ref().is_none_or(|p| p.format != format) {
                    self.planes = Some(Planes::new(gpu, pipeline, format, s.sampler));
                }
                let planes = self.planes.as_ref().expect("just made");
                write(gpu, &planes.light, data, 0, stride);
                write(gpu, &planes.color, data, stride as usize * rows as usize, stride);
                let mut pass = begin(enc, "video", &self.mips[0], wgpu::LoadOp::Clear(wgpu::Color::BLACK));
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &planes.bind, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        self.made = 0;
    }

    /// Let the shader of an app paint it.
    pub fn paint(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, tools: &mut Tools, own: &Drawn, pointer: [f32; 2]) -> Result<(), String> {
        let d = &gpu.device;
        let (group, layout) = tools.own_layout.get_or_insert_with(|| own_layout(d));
        if !tools.own.contains_key(&own.code) {
            let made = compile(d, layout, &own.code)?;
            tools.own.insert(own.code.clone(), made);
        }
        let pipeline = &tools.own[&own.code];
        let (buffer, bind) = self.uniforms.get_or_insert_with(|| {
            let b = uniform(d, size_of::<OwnUniform>());
            let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("own wallpaper"),
                layout: group,
                entries: &[bind(0, b.as_entire_binding())],
            });
            (b, bind)
        });
        let (w, h) = (self.texture.width() as f32, self.texture.height() as f32);
        let numbers = OwnUniform { size: [w, h], pointer, colors: own.colors.map(|c| c.to_array()), time: own.time, _pad: [0.0; 7] };
        gpu.queue.write_buffer(buffer, 0, bytemuck::bytes_of(&numbers));
        let mut pass = begin(enc, "own wallpaper", &self.mips[0], wgpu::LoadOp::Clear(wgpu::Color::BLACK));
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &*bind, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.made = 0;
        Ok(())
    }
}

impl Tools {
    /// Forget the shaders that are not on show any more.
    pub fn keep(&mut self, shown: &[Option<Arc<str>>]) {
        self.own.retain(|code, _| shown.iter().flatten().any(|c| c == code));
    }
}

impl Planes {
    fn new(gpu: &Gpu, pipeline: &wgpu::RenderPipeline, format: Format, sampler: &wgpu::Sampler) -> Planes {
        let Layout::Nv12 { stride, rows, left, top, colors, turns } = format.layout else { unreachable!("only videos have planes") };
        let d = &gpu.device;
        let light = texture(d, "brightness", stride, rows, 1, wgpu::TextureFormat::R8Unorm, false);
        let color = texture(d, "colour", stride / 2, rows.div_ceil(2), 1, wgpu::TextureFormat::Rg8Unorm, false);
        let (w, h) = if turns % 2 == 1 { (format.height, format.width) } else { (format.width, format.height) };
        let numbers = FilmUniform { size: [w as f32, h as f32], first: [left as f32, top as f32], colors, turns, _pad: 0 };
        let buffer = uniform(d, size_of::<FilmUniform>());
        gpu.queue.write_buffer(&buffer, 0, bytemuck::bytes_of(&numbers));
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("video"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                bind(0, buffer.as_entire_binding()),
                bind(1, wgpu::BindingResource::TextureView(&light.create_view(&Default::default()))),
                bind(2, wgpu::BindingResource::TextureView(&color.create_view(&Default::default()))),
                bind(3, wgpu::BindingResource::Sampler(sampler)),
            ],
        });
        Planes { format, light, color, bind }
    }
}

/// With this written down, a shader that wants more is a mistake that can be reported. Otherwise
/// it would only show while drawing, and end the program.
fn own_layout(d: &wgpu::Device) -> (wgpu::BindGroupLayout, wgpu::PipelineLayout) {
    let size = std::num::NonZeroU64::new(size_of::<OwnUniform>() as u64);
    let numbers = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: size };
    let entries = [super::entry(0, wgpu::ShaderStages::FRAGMENT, numbers)];
    let group = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("own wallpaper"), entries: &entries });
    let all = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("own wallpaper"), bind_group_layouts: &[Some(&group)], immediate_size: 0 });
    (group, all)
}

/// Around the app's code, which comes first so that its lines keep their numbers.
fn compile(d: &wgpu::Device, layout: &wgpu::PipelineLayout, code: &str) -> Result<wgpu::RenderPipeline, String> {
    let all = format!("{code}\n{}\n{}", include_str!("own.wgsl"), include_str!("noise.wgsl"));
    let own_lines = code.lines().count();
    let mut mistake = None;
    let made = checked(d, || {
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("own wallpaper"), source: wgpu::ShaderSource::Wgsl(all.into()) });
        let info = pollster::block_on(module.get_compilation_info());
        if let Some(m) = info.messages.into_iter().find(|m| m.message_type == wgpu::CompilationMessageType::Error) {
            let line = m.location.map_or(0, |l| l.line_number as usize);
            mistake = Some(if (1..=own_lines).contains(&line) { format!("line {line}: {}", m.message) } else { m.message });
            return None;
        }
        Some(pipeline(d, "own wallpaper", Some(layout), &module, "own_vertex", "own_fragment"))
    });
    match (mistake, made) {
        (Some(m), _) => Err(m),
        (None, Ok(Some(p))) => Ok(p),
        (None, Ok(None)) => Err("the shader does not compile".into()),
        (None, Err(e)) => Err(e),
    }
}
