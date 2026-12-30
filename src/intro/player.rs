//! Plays an opening: its clock, the input it keeps from the interface, and its picture.
//!
//! It gets everything ready on another thread while the interface is already there, and starts
//! when that is done. Dropping it frees all of it. Any error ends it, and then the interface is
//! simply there.

use super::letters::{self, Field, Inks, PICTURE, Word};
use super::timeline::{self, Plan, SEEDS, Scene, Timeline, Uniforms};
use super::{Ending, Intro, OwnParticles, OwnShape, ParticleLook, ParticleSeed, Particles};
use crate::geom::Vec2;
use crate::input::{Event, Key, TouchPhase};
use crate::render::{Gpu, Renderer, checked};
use crate::ui::Ui;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::thread::JoinHandle;

/// Seconds to fade out after a click.
const SKIP: f64 = 0.3;
/// Seconds to wait for the graphics card before giving up.
const PATIENCE: f32 = 5.0;

pub(crate) struct Playing {
    intro: Intro,
    timeline: Timeline,
    word: Arc<Word>,
    calm: bool,
    now: f64,
    skipped: Option<f64>,
    /// The first picture has been drawn. Without a window the clock does not wait for it.
    started: bool,
    waited: f32,
    /// Frames since the start.
    frames: u32,
    /// The interface does not know where the pointer is.
    blocking: bool,
    pointer: Option<Vec2>,
    stage: Stage,
    /// The program is just starting: nobody has seen the interface yet, so it is behind the veil
    /// from the first frame, and does not light up only to get dark again.
    veiled: bool,
    curtain: Option<Curtain>,
}

enum Stage {
    Waiting(Inks, Vec<usize>),
    Loading(JoinHandle<Result<Picture, String>>),
    Ready(Box<Picture>),
    /// While it goes from one to the next.
    Between,
}

impl Playing {
    /// `None` if there is nothing to show. `real` is a window, and not a test. `veiled` is for the
    /// start of a program.
    pub fn new(intro: Intro, ui: &mut Ui, real: bool, veiled: bool) -> Option<Playing> {
        let inks = Inks::new(&intro, &mut ui.text)?;
        let (word, unique) = inks.word();
        let calm = ui.reduced_motion();
        Some(Playing {
            timeline: Timeline::new(word.letters.len(), &intro, calm),
            word: Arc::new(word),
            calm,
            now: 0.0,
            skipped: None,
            started: !real,
            waited: 0.0,
            frames: 0,
            blocking: false,
            pointer: ui.pointer(),
            stage: Stage::Waiting(inks, unique),
            veiled,
            curtain: None,
            intro,
        })
    }

    pub fn skip(&mut self) {
        // Nothing can be seen of it yet.
        let seen = self.veiled || self.started && self.now > 0.0;
        self.skipped.get_or_insert(if seen { 0.0 } else { SKIP });
    }

    /// Go on, and keep back the input that is not for the interface. Returns `false` when it is over.
    pub fn step(&mut self, elapsed: f32, hidden: bool, events: &mut Vec<Event>) -> bool {
        // Only a real hitch is left out. A slow computer sees everything in its time.
        let dt = if self.frames < 4 { elapsed.min(0.05) } else { elapsed.min(0.25) } as f64;
        if let Some(s) = &mut self.skipped {
            *s += dt;
        }
        if self.started {
            self.frames += 1;
            self.now += dt * self.intro.pace();
        } else if !hidden {
            self.waited += elapsed.min(0.25);
        }
        self.filter(events);
        if self.waited > PATIENCE && self.skipped.is_none() {
            log::warn!("the opening was not ready in time");
            self.skip();
        }
        // Nobody watches a window that was hidden, and later nobody expects it any more.
        let over = self.now >= self.timeline.end
            || self.skipped.is_some_and(|s| s >= SKIP)
            || hidden && self.started && self.frames > 1;
        if over {
            self.unblock(events);
        }
        !over
    }

    /// The interface cannot be used. After a click it stays so until the opening has gone, so that
    /// a second click does not hit anything either.
    fn blocks(&self) -> bool {
        self.now < self.timeline.release || self.skipped.is_some()
    }

    fn filter(&mut self, events: &mut Vec<Event>) {
        if !self.blocks() {
            self.unblock(events);
            return;
        }
        let mut kept = Vec::new();
        if !self.blocking {
            self.blocking = true;
            kept.push(Event::PointerLeft);
        }
        for e in events.drain(..) {
            match e {
                Event::PointerMoved(p) => self.pointer = Some(p),
                Event::PointerLeft => self.pointer = None,
                Event::Touch { phase: TouchPhase::Started, .. } | Event::PointerButton { pressed: true, .. } => self.skip(),
                Event::Key { key: Key::Escape, pressed: true, .. } => self.skip(),
                // Letting go of something that was held before is still for the interface.
                Event::PointerButton { pressed: false, .. } | Event::Key { pressed: false, .. } => kept.push(e),
                Event::Modifiers(_) | Event::WindowFocus(_) | Event::FileHoverLeft => kept.push(e),
                _ => {}
            }
        }
        *events = kept;
    }
    fn unblock(&mut self, events: &mut Vec<Event>) {
        if std::mem::take(&mut self.blocking)
            && let Some(p) = self.pointer
        {
            events.insert(0, Event::PointerMoved(p));
        }
    }

    /// Everything that is needed for a picture, made on another thread the first time. `wait` for it, or
    /// return `None` as long as it is not there.
    fn picture(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, wait: bool) -> Result<Option<&mut Picture>, String> {
        if let Stage::Waiting(..) = &self.stage {
            let Stage::Waiting(inks, unique) = std::mem::replace(&mut self.stage, Stage::Between) else { unreachable!() };
            let (gpu, intro, word) = (gpu.clone(), self.intro.clone(), self.word.clone());
            let make = move || Picture::new(&gpu, format, &intro, inks.field(&word, &unique));
            let thread = std::thread::Builder::new().name("opening".into()).spawn(make);
            self.stage = Stage::Loading(thread.map_err(|e| e.to_string())?);
        }
        if let Stage::Loading(t) = &self.stage
            && (wait || t.is_finished())
        {
            let Stage::Loading(t) = std::mem::replace(&mut self.stage, Stage::Between) else { unreachable!() };
            self.stage = Stage::Ready(Box::new(t.join().map_err(|_| "it could not be prepared")??));
        }
        Ok(if let Stage::Ready(p) = &mut self.stage { Some(p) } else { None })
    }

    fn draw(&mut self, gpu: &Gpu, renderer: &Renderer, format: wgpu::TextureFormat, view: &wgpu::TextureView, size: (u32, u32), scale: f32, wait: bool) -> Result<(), String> {
        let srgb = format.remove_srgb_suffix() != format;
        let opacity = self.skipped.map_or(1.0, |s| (1.0 - s / SKIP).clamp(0.0, 1.0)) as f32;
        // Once it fades there is no point in starting.
        if self.now == 0.0 && self.skipped.is_some() || self.picture(gpu, format, wait)?.is_none() {
            if !self.veiled {
                return Ok(());
            }
            let (tint, dim) = timeline::veil(&self.intro);
            let numbers = [size.0 as f32, size.1 as f32, dim, opacity, tint[0], tint[1], tint[2], srgb as u32 as f32];
            return checked(&gpu.device, || self.curtain.get_or_insert_with(|| Curtain::new(gpu, format)).draw(gpu, view, &numbers));
        }
        self.curtain = None;
        let Stage::Ready(picture) = &mut self.stage else { return Ok(()) };
        self.started = true;
        let scene = Scene {
            intro: &self.intro,
            timeline: &self.timeline,
            word: &self.word,
            calm: self.calm,
            size,
            scale,
            opacity,
            srgb,
            veiled: self.veiled,
        };
        let (uniforms, plan) = timeline::at(self.now, &scene);
        checked(&gpu.device, || picture.draw(gpu, renderer, view, &uniforms, plan))?
    }
}

/// Draw the opening, if there is one, on top of the finished picture. `wait` until it is ready.
pub(crate) fn draw(ui: &mut Ui, gpu: &Gpu, renderer: &Renderer, format: wgpu::TextureFormat, view: &wgpu::TextureView, size: (u32, u32), scale: f32, wait: bool) {
    let Some(p) = &mut ui.intro else { return };
    if let Err(e) = p.draw(gpu, renderer, format, view, size, scale, wait) {
        log::warn!("no opening, straight to the interface: {e}");
        // The veil still leaves softly, unless it is what does not work.
        let soft = p.veiled && !p.started && p.skipped.is_none();
        p.skipped = Some(if soft { 0.0 } else { SKIP });
    }
}

/// What is wrong in a shader, and in which line of the app's part of it.
fn mistake_in(module: &wgpu::ShaderModule, own_lines: Option<usize>) -> Option<String> {
    let info = pollster::block_on(module.get_compilation_info());
    let m = info.messages.into_iter().find(|m| m.message_type == wgpu::CompilationMessageType::Error)?;
    let line = m.location.map_or(0, |l| l.line_number as usize);
    Some(match own_lines {
        Some(before) if line > before => format!("mistake in line {} of the ending's shader: {}", line - before, m.message),
        _ => format!("mistake in the shader (line {line} with everything the library adds): {}", m.message),
    })
}

/// The veil without anything else. It is small enough to be there in the first frame.
struct Curtain {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

impl Curtain {
    fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Curtain {
        let d = &gpu.device;
        let module = d.create_shader_module(wgpu::include_wgsl!("curtain.wgsl"));
        let pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("curtain"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: None, compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: None,
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let usage = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let uniforms = d.create_buffer(&wgpu::BufferDescriptor { label: Some("curtain"), size: 32, usage, mapped_at_creation: false });
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("curtain"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        Curtain { pipeline, uniforms, bind }
    }

    fn draw(&self, gpu: &Gpu, view: &wgpu::TextureView, numbers: &[f32; 8]) {
        gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::cast_slice(numbers));
        on_top(gpu, view, |pass| {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.draw(0..3, 0..1);
        });
    }
}

/// Draw on a picture that is there already.
fn on_top(gpu: &Gpu, view: &wgpu::TextureView, f: impl FnOnce(&mut wgpu::RenderPass<'_>)) {
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    f(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("opening"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    }));
    gpu.queue.submit([encoder.finish()]);
}

/// Numbers of one particle that the app moves, as the shader wants them.
type Own = [f32; 12];

struct Picture {
    uniforms: wgpu::Buffer,
    seeds: wgpu::Buffer,
    group: wgpu::BindGroupLayout,
    glyphs: wgpu::TextureView,
    mark_field: wgpu::TextureView,
    mark_color: wgpu::TextureView,
    sprite: wgpu::TextureView,
    smooth: wgpu::Sampler,
    /// For which picture of the interface it was made. Only waves need that.
    bind: Option<(u32, wgpu::BindGroup)>,
    waves: bool,
    veil: wgpu::RenderPipeline,
    far: wgpu::RenderPipeline,
    near: wgpu::RenderPipeline,
    mark: wgpu::RenderPipeline,
    bits: wgpu::RenderPipeline,
    water: Option<wgpu::RenderPipeline>,
    own: Option<OwnMotion>,
}

/// Particles that the app moves.
struct OwnMotion {
    particles: OwnParticles,
    seeds: Vec<f32>,
    data: Vec<Own>,
    buffer: wgpu::Buffer,
}

impl Picture {
    fn new(gpu: &Gpu, format: wgpu::TextureFormat, intro: &Intro, glyphs: Field) -> Result<Picture, String> {
        let d = &gpu.device;
        let shape = match &intro.ending {
            Ending::Own(o) => Some(&o.0),
            _ => None,
        };
        let nothing = || Field { width: 1, height: 1, data: vec![0] };
        const COLORS: u32 = 512;
        let (field, colors) = match shape {
            Some(OwnShape::Icon(i)) => (letters::field_of(&i.rasterize(PICTURE as u32)).ok_or("the icon is empty")?, None),
            Some(OwnShape::Image(i)) => {
                let small = letters::square(i, PICTURE as u32);
                let alpha: Vec<u8> = small.iter().skip(3).step_by(4).copied().collect();
                (letters::field_of(&alpha).ok_or("the picture is empty")?, Some(letters::square(i, COLORS)))
            }
            _ => (nothing(), None),
        };
        let sprite = match &intro.particles {
            Particles::Own(o) => match &o.look {
                ParticleLook::Dot => None,
                ParticleLook::Icon(i) => Some(i.rasterize(SPRITE).into_iter().flat_map(|a| [a; 4]).collect()),
                ParticleLook::Image(i) => Some(letters::square(i, SPRITE)),
            },
            _ => None,
        };
        let motion = match &intro.particles {
            Particles::Own(o) if o.motion.is_some() => Some(o.clone()),
            _ => None,
        };
        let by_app = motion.is_some();

        let (source, own_lines) = timeline::shader(intro);
        let mut mistake = None;
        let made = checked(d, || {
            let source = wgpu::ShaderSource::Wgsl(source.into());
            let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("opening"), source });
            mistake = mistake_in(&module, own_lines);
            let group = group_layout(d);
            let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("opening"), bind_group_layouts: &[Some(&group)], immediate_size: 0 });
            (module, group, layout)
        });
        let (module, group, layout) = made.map_err(|e| mistake.unwrap_or(e))?;
        let one = wgpu::vertex_attr_array![0 => Float32x4];
        let three = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let dots = [Some(wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Instance, attributes: &one })];
        let moved = [Some(wgpu::VertexBufferLayout { array_stride: size_of::<Own>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &three })];
        let pipeline = |vs: &str, fs: &str, buffers: &[Option<wgpu::VertexBufferLayout<'_>>]| {
            checked(d, || {
                d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(fs),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                    primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(fs),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            })
        };
        let waves = intro.ending == Ending::Ripple;
        // Compiling takes the longest, so do it side by side.
        let (veil, far, near, mark, bits, water) = std::thread::scope(|s| {
            let mark = s.spawn(|| pipeline("i_vs_mark", "i_fs_mark", &[]));
            let motes = s.spawn(|| {
                let (far, near, buffers) = if by_app { ("i_vs_own_far", "i_vs_own_near", &moved) } else { ("i_vs_far", "i_vs_near", &dots) };
                (pipeline(far, "i_fs_mote", buffers), pipeline(near, "i_fs_mote", buffers))
            });
            let veil = pipeline("i_vs_full", "i_fs_veil", &[]);
            let bits = pipeline("i_vs_bits", "i_fs_bits", &dots);
            let water = waves.then(|| pipeline("i_vs_full", "i_fs_water", &[])).transpose();
            let broken = |_| "a shader could not be compiled".to_string();
            let (far, near) = motes.join().map_err(broken)?;
            Ok::<_, String>((veil?, far?, near?, mark.join().map_err(broken)??, bits?, water?))
        })?;

        checked(d, || {
            let buffer = |label, size: usize, usage| {
                d.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
            };
            let numbers = timeline::seeds();
            let seeds = buffer("opening seeds", size_of_val(&numbers[..]), wgpu::BufferUsages::VERTEX);
            gpu.queue.write_buffer(&seeds, 0, bytemuck::cast_slice(&numbers));
            let own = motion.map(|particles| OwnMotion {
                particles,
                seeds: numbers,
                data: Vec::new(),
                buffer: buffer("opening particles", SEEDS * size_of::<Own>(), wgpu::BufferUsages::VERTEX),
            });
            let float = |f: &Field| texture(gpu, wgpu::TextureFormat::R16Float, (f.width, f.height), &[bytemuck::cast_slice(&f.data)]);
            let color = |side: u32, px: Option<Vec<u8>>| match px {
                Some(px) => texture(gpu, wgpu::TextureFormat::Rgba8Unorm, (side, side), &smaller(px, side).iter().map(|l| &l[..]).collect::<Vec<_>>()),
                None => texture(gpu, wgpu::TextureFormat::Rgba8Unorm, (1, 1), &[&[0; 4]]),
            };
            let linear = wgpu::FilterMode::Linear;
            Picture {
                uniforms: buffer("opening", size_of::<Uniforms>(), wgpu::BufferUsages::UNIFORM),
                seeds,
                glyphs: float(&glyphs),
                mark_field: float(&field),
                mark_color: color(COLORS, colors),
                sprite: color(SPRITE, sprite),
                smooth: d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: linear, min_filter: linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() }),
                bind: None,
                group,
                waves,
                veil,
                far,
                near,
                mark,
                bits,
                water,
                own,
            }
        })
    }

    fn draw(&mut self, gpu: &Gpu, renderer: &Renderer, view: &wgpu::TextureView, uniforms: &Uniforms, plan: Plan) -> Result<(), String> {
        gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(uniforms));
        if let (Some(own), true) = (&mut self.own, plan.motes > 0) {
            own.move_all(plan.motes as usize, uniforms)?;
            gpu.queue.write_buffer(&own.buffer, 0, bytemuck::cast_slice(&own.data));
        }
        let (below, made) = renderer.finished().ok_or("there is no picture yet")?;
        let made = if self.waves { made } else { 0 };
        if self.bind.as_ref().is_none_or(|(m, _)| *m != made) {
            let view = |binding, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
            let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("opening"),
                layout: &self.group,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.uniforms.as_entire_binding() },
                    view(1, &self.glyphs),
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.smooth) },
                    view(3, &self.mark_field),
                    view(4, &self.mark_color),
                    view(5, &self.sprite),
                    view(6, if self.waves { below } else { &self.sprite }),
                ],
            });
            self.bind = Some((made, bind));
        }
        on_top(gpu, view, |pass| {
            pass.set_bind_group(0, self.bind.as_ref().map(|b| &b.1), &[]);
            let moved = self.own.as_ref().map_or(&self.seeds, |o| &o.buffer);
            let mut go = |p: &wgpu::RenderPipeline, data: &wgpu::Buffer, vertices, instances| {
                if instances > 0 {
                    pass.set_pipeline(p);
                    pass.set_vertex_buffer(0, data.slice(..));
                    pass.draw(0..vertices, 0..instances);
                }
            };
            if let Some(w) = &self.water {
                go(w, &self.seeds, 3, plan.water as u32);
            }
            go(&self.veil, &self.seeds, 3, 1);
            go(&self.far, moved, 4, plan.motes);
            go(&self.mark, &self.seeds, 4, plan.mark as u32);
            go(&self.bits, &self.seeds, 4, plan.bits);
            go(&self.near, moved, 4, plan.motes);
        });
        Ok(())
    }
}

impl OwnMotion {
    /// Ask the app where each of them is. It must not take the program with it.
    fn move_all(&mut self, count: usize, uniforms: &Uniforms) -> Result<(), String> {
        let Some(motion) = &self.particles.motion else { return Ok(()) };
        let time = uniforms.motes[0];
        let usual = uniforms.mote;
        self.data.clear();
        let (seeds, data) = (&self.seeds, &mut self.data);
        catch_unwind(AssertUnwindSafe(|| {
            data.extend(seeds.chunks_exact(4).take(count).map(|s| {
                let p = motion(ParticleSeed { x: s[0], y: s[1], depth: s[2], random: s[3] }, time);
                let c = p.color.map_or(usual, |c| [c.r, c.g, c.b, c.a]);
                [p.x, p.y, p.size, p.stretch, p.angle, p.alpha.clamp(0.0, 1.0), 1.0 - p.soft.clamp(0.02, 1.0), s[2], c[0], c[1], c[2], c[3]]
            }));
        }))
        .map_err(|_| "the motion of the particles panicked".to_string())
    }
}

/// Side of the texture of a particle.
const SPRITE: u32 = 128;

/// A square picture and the same at half the size, a quarter, and so on.
fn smaller(px: Vec<u8>, side: u32) -> Vec<Vec<u8>> {
    let (mut all, mut n) = (vec![px], side as usize);
    while n > 8 {
        let big = &all[all.len() - 1];
        let at = |x: usize, y: usize, c: usize| big[(y * n + x) * 4 + c] as u32;
        let half = n / 2;
        let next = (0..half * half * 4)
            .map(|i| {
                let (x, y, c) = (i / 4 % half * 2, i / 4 / half * 2, i % 4);
                ((at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c) + 2) / 4) as u8
            })
            .collect();
        all.push(next);
        n = half;
    }
    all
}

fn texture(gpu: &Gpu, format: wgpu::TextureFormat, (width, height): (u32, u32), levels: &[&[u8]]) -> wgpu::TextureView {
    let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("opening"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let bytes = format.block_copy_size(None).unwrap_or(4);
    for (i, data) in levels.iter().enumerate() {
        let (w, h) = (width >> i, height >> i);
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &t, mip_level: i as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bytes), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
    t.create_view(&Default::default())
}

fn group_layout(d: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let picture = |binding| {
        let sample_type = wgpu::TextureSampleType::Float { filterable: true };
        entry(binding, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false })
    };
    let uniform = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
    d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("opening"),
        entries: &[
            entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, uniform),
            picture(1),
            entry(2, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            picture(3),
            picture(4),
            picture(5),
            picture(6),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons;
    use crate::image_data::Image;
    use crate::testing::{Harness, shared_gpu};
    use std::sync::{Mutex, MutexGuard, PoisonError};

    /// All tests use the same graphics card, and one of them counts what is on it.
    fn alone() -> MutexGuard<'static, ()> {
        static ONE: Mutex<()> = Mutex::new(());
        ONE.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Every ending goes with all particles, and nobody uses a name of the other.
    #[test]
    fn all_shaders_are_right() {
        let gpu = shared_gpu();
        let mut endings = Ending::ALL.to_vec();
        endings.push(Ending::icon(icons::HEART));
        endings.push(Ending::shader("fn shape(p: vec2f, grow: f32, time: f32) -> f32 { return length(p); }"));
        let mut kinds = Particles::ALL.to_vec();
        kinds.push(Particles::icon(icons::HEART));
        kinds.push(Particles::custom(|p, _| super::super::Particle::at(p.x, p.y)));
        for e in &endings {
            for p in &kinds {
                let (source, _) = timeline::shader(&Intro::new("A").ending(e.clone()).particles(p.clone()));
                let made = checked(&gpu.device, || {
                    gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(source.into()) })
                });
                assert!(made.is_ok(), "{} with {}: {:?}", e.name(), p.name(), made.err());
            }
        }
    }

    #[test]
    fn all_of_them_can_be_drawn() {
        let _alone = alone();
        for (e, p) in Ending::ALL.into_iter().zip(Particles::ALL.into_iter().cycle()) {
            let mut t = Harness::new(200.0, 120.0);
            let intro = Intro::new("Ab").ending(e.clone()).particles(p);
            let (usable, end) = intro.duration(2);
            t.ui.play_intro(intro);
            for secs in [1.0, usable - 1.1, 0.3] {
                t.run(secs, &mut |_| ());
                t.draw();
                assert!(t.ui.intro.as_ref().is_some_and(|i| i.skipped.is_none()), "{}", e.name());
            }
            t.run(end - usable, &mut |_| ());
            assert!(t.ui.intro.is_none());
        }
    }

    #[test]
    fn a_mistake_of_the_app_is_found_in_its_own_line() {
        let _alone = alone();
        let gpu = shared_gpu();
        let intro = Intro::new("A").ending(Ending::shader("fn shape(p: vec2f, grow: f32, time: f32) -> f32 {\n    return\n        oops;\n}"));
        let nothing = Field { width: 1, height: 1, data: vec![0] };
        let e = Picture::new(&gpu, wgpu::TextureFormat::Rgba8Unorm, &intro, nothing).err().expect("it is wrong");
        assert!(e.starts_with("mistake in line 3 of the ending's shader") && e.contains("oops"), "{e}");
    }

    /// In a window it waits for the graphics card, but not for ever, and a hidden window has time.
    #[test]
    fn it_waits_for_the_window() {
        let mut t = Harness::new(200.0, 120.0);
        let mut p = Playing::new(Intro::new("Ab"), &mut t.ui, true, false).expect("two letters");
        for _ in 0..1000 {
            assert!(p.step(0.1, true, &mut Vec::new()));
        }
        for _ in 0..45 {
            assert!(p.step(0.1, false, &mut Vec::new()));
        }
        assert_eq!(p.now, 0.0);
        assert!((0..20).any(|_| !p.step(0.1, false, &mut Vec::new())));
        // Hidden while it plays: over.
        let mut p = Playing::new(Intro::new("Ab"), &mut t.ui, false, false).expect("two letters");
        assert!(p.step(0.1, false, &mut Vec::new()) && p.step(0.1, false, &mut Vec::new()));
        assert!(!p.step(0.1, true, &mut Vec::new()));
        // Skipped before anything could be seen.
        let mut p = Playing::new(Intro::new("Ab"), &mut t.ui, true, false).expect("two letters");
        assert!(!p.step(0.0, false, &mut vec![Event::Key { key: Key::Escape, pressed: true, repeat: false }]));
    }

    /// When a program starts the veil is there at once, and nobody sees when the rest joins it.
    #[test]
    fn a_program_starts_behind_the_veil() {
        let _alone = alone();
        let mut t = Harness::new(300.0, 200.0);
        let mut build = |ui: &mut Ui| _ = ui.button("Below");
        let bright = |t: &mut Harness| t.snapshot().pixels().iter().map(|v| *v as u64).sum::<u64>();
        t.settle(&mut build);
        let before = bright(&mut t);
        t.ui.intro = Playing::new(Intro::new("Ab"), &mut t.ui, true, true).map(Box::new);
        t.wait = false;
        t.step(0.01, &mut build);
        let curtain = t.snapshot();
        assert!(matches!(t.ui.intro.as_ref().expect("it plays").stage, Stage::Loading(_)));
        assert!(bright(&mut t) < before * 3 / 4);
        t.wait = true;
        let first = t.snapshot();
        assert!(t.ui.intro.as_ref().is_some_and(|i| i.started && i.curtain.is_none()));
        let most = curtain.pixels().iter().zip(first.pixels()).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(most <= Some(1), "{most:?}");

        // A mistake: the veil fades instead of vanishing.
        t.ui.intro = Playing::new(Intro::new("Ab").ending(Ending::shader("oops")), &mut t.ui, true, true).map(Box::new);
        t.step(0.01, &mut build);
        t.draw();
        for _ in 0..4 {
            t.step(0.05, &mut build);
        }
        let half = bright(&mut t);
        assert!(half > before * 3 / 4 && half < before, "{half} of {before}");
        t.run(0.3, &mut build);
        assert!(t.ui.intro.is_none());
        assert_eq!(bright(&mut t), before);
    }

    #[test]
    fn it_gives_all_memory_of_the_graphics_card_back() {
        let _alone = alone();
        let mut t = Harness::new(300.0, 200.0);
        let used = |t: &mut Harness| {
            t.draw();
            t.draw();
            let report = t.device().generate_allocator_report().expect("this card tells");
            report.allocations.iter().filter(|a| a.name.starts_with("opening")).map(|a| a.size).sum::<u64>()
        };
        t.settle(&mut |_| ());
        assert_eq!(used(&mut t), 0);
        let photo = Image::from_rgba(600, 400, vec![200; 600 * 400 * 4]).expect("a picture");
        t.ui.play_intro(Intro::new("Memory").ending(Ending::image(photo.clone())).particles(Particles::image(photo)));
        t.run(1.0, &mut |_| ());
        let most = used(&mut t);
        assert!(most > 1_000_000, "{most}");
        t.ui.skip_intro();
        t.run(0.5, &mut |_| ());
        assert!(t.ui.intro.is_none());
        assert_eq!(used(&mut t), 0, "it was {most}");
    }
}
