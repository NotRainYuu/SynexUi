//! The wgpu renderer. Draws the wallpaper, then the layers of a [`DrawList`] from
//! the bottom up. Before every layer that has glass, the picture so far is blurred
//! into a mip chain for that glass to sample.
//!
//! Glass is the expensive part, and most of it stands still while something small moves on
//! top. So the renderer compares every frame with the one before, keeps a copy of the picture
//! up to the first thing that changes, and starts there the next time. It also leaves alone
//! what lies too far away from a change to show it.

mod moving;

use crate::atlas::Atlas;
use crate::background::{Content, GpuScene, GpuWall, Picture};
use crate::image_data::Image;
use crate::paint::{Batch, DrawList, GpuClip, GpuGlass, GpuGlassShape, MeshVertex, Prim, kind};
use crate::text::TextSystem;
use bytemuck::{Pod, Zeroable};
use moving::{Moving, Shrink, Tools};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Ten bits per colour: finer than any window shows, at half the size of 16-bit floats.
/// `store` in the shaders leaves room for colours brighter than white.
const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;
/// The same for windows that others show through: how much of every pixel is covered matters.
const SHEER_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Copies of it below the glass once they are blurred, where wide soft gradients need every bit. They are small.
const BLUR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// What Windows wants to have.
const OVER_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
const IMAGE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Mips of the backdrop: enough for a blur radius of about 60 pixels.
const MAX_MIPS: u32 = 7;
/// Seconds a picture may go unused before its texture is freed.
const IMAGE_TTL: f32 = 5.0;
/// The same for copies as large as the window. One at rest gets another frame after this time.
const COPY_TTL: f32 = crate::ui::REST - 0.1;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct Globals {
    pub size: [f32; 2],
    pub sf: f32,
    pub time: f32,
    pub pointer: [f32; 2],
    pub pointer_on: f32,
    pub _pad: f32,
    pub light: [f32; 2],
    pub _pad2: [f32; 2],
}

/// Why the graphics card could not be used.
#[derive(Debug)]
pub enum GpuError {
    Adapter(wgpu::RequestAdapterError),
    Device(wgpu::RequestDeviceError),
}
impl std::fmt::Display for GpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GpuError::Adapter(e) => write!(f, "no usable graphics adapter: {e}"),
            GpuError::Device(e) => write!(f, "could not open the graphics device: {e}"),
        }
    }
}
impl std::error::Error for GpuError {}

/// Device and queue, shared by everything that draws.
#[derive(Clone)]
pub(crate) struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// Hold the result while a driver of the graphics card is loaded. When Vulkan for the window and
/// Direct3D for a video start at the same moment, those of NVIDIA can wait for each other for ever.
pub(crate) fn one_driver() -> MutexGuard<'static, ()> {
    static LOADS: Mutex<()> = Mutex::new(());
    LOADS.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Gpu {
    pub fn new(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
        power: wgpu::PowerPreference,
    ) -> Result<Gpu, GpuError> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: power,
            compatible_surface: surface,
            ..Default::default()
        }))
        .map_err(GpuError::Adapter)?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("synex-ui"),
            required_limits: wgpu::Limits { max_texture_dimension_2d: adapter.limits().max_texture_dimension_2d.min(16384), ..Default::default() },
            // What does not fit into a small block gets one of its own, of exactly its size. With
            // the large blocks of the presets half of the memory would never be used.
            memory_hints: wgpu::MemoryHints::Manual { suballocated_device_memory_block_size: 4 << 20..8 << 20 },
            ..Default::default()
        }))
        .map_err(GpuError::Device)?;
        Ok(Gpu { adapter, device, queue })
    }
}

/// A buffer that grows; the generation tells users to rebuild their bind groups.
struct GrowBuffer {
    buffer: wgpu::Buffer,
    usage: wgpu::BufferUsages,
    generation: u32,
    /// Its size at first.
    least: u64,
    /// Nothing was written into it so far.
    fresh: bool,
}

impl GrowBuffer {
    fn new(d: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> Self {
        let usage = usage | wgpu::BufferUsages::COPY_DST;
        GrowBuffer { buffer: make_buffer(d, size, usage), usage, generation: 0, least: size, fresh: true }
    }
    /// As small as at first, and without content.
    fn shrink(&mut self, d: &wgpu::Device) {
        if self.buffer.size() > self.least {
            self.buffer = make_buffer(d, self.least, self.usage);
            self.generation += 1;
            self.fresh = true;
        }
    }
    /// Write what is different from the data that was written last.
    fn write<T: Pod>(&mut self, gpu: &Gpu, data: &[T], last: &[T]) {
        let size = size_of_val(data) as u64;
        if self.buffer.size() < size {
            self.buffer = make_buffer(&gpu.device, size.next_power_of_two(), self.usage);
            self.generation += 1;
            self.fresh = true;
        }
        if self.fresh {
            return self.fill(gpu, bytemuck::cast_slice(data));
        }
        let some = news(data, last);
        if !some.is_empty() {
            gpu.queue.write_buffer(&self.buffer, (some.start * size_of::<T>()) as u64, bytemuck::cast_slice(&data[some]));
        }
    }
    /// Write all of a new buffer: the data, and zeros up to its end.
    ///
    /// wgpu clears by itself what was never written before a buffer is used. NVIDIA's Vulkan
    /// driver then also clears up to 12 bytes in front of that, unless they lie at a multiple of 16
    /// in the memory of the card: the last indices were gone, and a stray triangle stayed in the
    /// picture.
    fn fill(&mut self, gpu: &Gpu, data: &[u8]) {
        let all = wgpu::BufferSize::new(self.buffer.size()).expect("a buffer has a size");
        if let Some(mut to) = gpu.queue.write_buffer_with(&self.buffer, 0, all) {
            to.slice(..data.len()).copy_from_slice(data);
            to.slice(data.len()..).fill(0);
            self.fresh = false;
        }
    }
}

/// From about the first to about the last thing in `new` that is not the same in `old`.
fn news<T: Pod>(new: &[T], old: &[T]) -> Range<usize> {
    const STEP: usize = 16;
    let part = |i: usize| i * STEP..((i + 1) * STEP).min(new.len());
    let differs = |i: &usize| old.get(part(*i)).is_none_or(|o| !same(o, &new[part(*i)]));
    let mut parts = 0..new.len().div_ceil(STEP);
    match parts.find(differs) {
        Some(first) => part(first).start..part(parts.rfind(differs).unwrap_or(first)).end,
        None => 0..0,
    }
}

/// Run `f` and collect the first error of the graphics card, which would end the program otherwise.
pub(crate) fn checked<T>(d: &wgpu::Device, f: impl FnOnce() -> T) -> Result<T, String> {
    use wgpu::ErrorFilter::{Internal, OutOfMemory, Validation};
    let scopes = [Internal, OutOfMemory, Validation].map(|k| d.push_error_scope(k));
    let out = f();
    let mut error = None;
    // The last one that was opened has to be closed first.
    for s in scopes.into_iter().rev() {
        error = pollster::block_on(s.pop()).or(error);
    }
    error.map_or(Ok(out), |e| Err(e.to_string()))
}

fn make_buffer(d: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    d.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false })
}

/// Textures that depend on the window size.
struct Targets {
    width: u32,
    height: u32,
    scene: wgpu::Texture,
    scene_view: wgpu::TextureView,
    /// Reads the scene, for presenting it.
    scene_bind: wgpu::BindGroup,
    /// What lies below the glass, as it is. Only glass that hardly blurs asks for it.
    sharp: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// Blurred copies of it. Surfaces that are only a colour do without.
    pyramid: Option<Pyramid>,
    /// Something has been drawn into the scene.
    drawn: bool,
    /// The picture after so many stages, see [`Frame`]. None of them has changed since.
    base: Option<(wgpu::Texture, usize)>,
    /// How many stages were unchanged in each of the last frames.
    recent: [usize; 3],
    /// When `sharp` and `base` were of use.
    used: [f32; 2],
}

/// What lies below the glass at half the size, a quarter, ..., in linear light.
struct Pyramid {
    levels: Vec<wgpu::TextureView>,
    /// `sources[i]` reads what `levels[i]` is made from.
    sources: Vec<wgpu::BindGroup>,
    all: wgpu::TextureView,
}

/// Everything a picture is made of. It is drawn in stages: first the wallpaper, then for every
/// layer its glass, and then what is on top of that glass.
#[derive(Default)]
struct Frame {
    globals: Globals,
    wall: GpuScene,
    /// Which they are, and which picture of a film.
    pictures: [Option<(u64, u64)>; 2],
    /// Resets of the glyph atlases.
    epochs: [u32; 2],
    /// Which picture of the screen lies behind it.
    behind: u64,
    clips: Vec<GpuClip>,
    shapes: Vec<GpuGlassShape>,
    vertices: Vec<MeshVertex>,
    // Of all layers, one after another.
    prims: Vec<Prim>,
    glass: Vec<GpuGlass>,
    indices: Vec<u32>,
    layers: Vec<Part>,
}

/// Where a layer is in the lists of a [`Frame`].
#[derive(Clone, Debug, Default)]
struct Part {
    prims: Range<usize>,
    glass: Range<usize>,
    indices: Range<usize>,
    batches: Vec<Batch>,
}

fn same<T: Pod>(a: &[T], b: &[T]) -> bool {
    bytemuck::cast_slice::<T, u8>(a) == bytemuck::cast_slice::<T, u8>(b)
}

impl Pyramid {
    fn new(d: &wgpu::Device, t: &Targets, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler) -> Pyramid {
        let (width, height) = ((t.width / 2).max(1), (t.height / 2).max(1));
        let count = (MAX_MIPS - 1).min(32 - width.max(height).leading_zeros());
        let texture = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("blurred backdrop"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: BLUR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let levels: Vec<_> = (0..count).map(|i| mip_view(&texture, i)).collect();
        // Each level is made from the one before it.
        let sources = std::iter::once(&t.scene_view).chain(&levels).map(|v| source_bind(d, layout, v, sampler)).collect();
        Pyramid { levels, sources, all: texture.create_view(&Default::default()) }
    }
}

impl Frame {
    fn fill(&mut self, globals: &Globals, wall: &(GpuScene, [Option<&Picture>; 2]), list: &DrawList, epochs: [u32; 2]) {
        // Nothing depends on the time itself, and nothing on a pointer that is not there.
        self.globals = Globals { time: 0.0, ..*globals };
        if globals.pointer_on == 0.0 {
            self.globals.pointer = [0.0; 2];
        }
        self.wall = wall.0.look();
        self.pictures = wall.1.map(|p| p.map(|p| (p.id(), p.version())));
        self.epochs = epochs;
        fn copy<T: Clone>(to: &mut Vec<T>, from: &[T]) {
            to.clear();
            to.extend_from_slice(from);
        }
        copy(&mut self.clips, &list.clips);
        copy(&mut self.shapes, &list.shapes);
        copy(&mut self.vertices, &list.vertices);
        self.prims.clear();
        self.glass.clear();
        self.indices.clear();
        self.layers.clear();
        fn add<T: Clone>(to: &mut Vec<T>, from: &[T]) -> Range<usize> {
            let start = to.len();
            to.extend_from_slice(from);
            start..to.len()
        }
        for (i, l) in list.layers.iter().enumerate() {
            self.layers.push(Part {
                prims: add(&mut self.prims, &list.prims[i]),
                glass: add(&mut self.glass, &l.glass),
                indices: add(&mut self.indices, &list.indices[i]),
                batches: l.batches.clone(),
            });
        }
    }

    fn stages(&self) -> usize {
        1 + 2 * self.layers.len()
    }
    /// Whether a stage draws anything.
    fn draws(&self, stage: usize) -> bool {
        match stage.checked_sub(1) {
            None => true,
            Some(s) if s % 2 == 0 => !self.layers[s / 2].glass.is_empty(),
            Some(s) => !self.layers[s / 2].batches.is_empty(),
        }
    }

    /// How many stages from the bottom up look exactly like those of another frame.
    fn unchanged(&self, old: &Frame) -> usize {
        let (g, o) = (&self.globals, &old.globals);
        if g.size != o.size || g.sf != o.sf || self.pictures != old.pictures || self.behind != old.behind || !same(&[self.wall], &[old.wall]) {
            return 0;
        }
        let light = Light::between(g, o);
        let clips: Vec<bool> = self.clips.iter().zip(&old.clips).map(|(a, b)| a == b).collect();
        let clip = |i: u32| clips.get(i as usize).copied().unwrap_or(false);
        let none = Part::default();
        for i in 0..self.layers.len().max(old.layers.len()) {
            let (a, b) = (self.layers.get(i).unwrap_or(&none), old.layers.get(i).unwrap_or(&none));
            let glass = &self.glass[a.glass.clone()];
            let shapes = |g: &GpuGlass| {
                let r = g.start as usize..(g.start + g.count) as usize;
                matches!((self.shapes.get(r.clone()), old.shapes.get(r)), (Some(a), Some(b)) if same(a, b))
            };
            let still = same(glass, &old.glass[b.glass.clone()]) && !glass.iter().any(|g| light.falls_on(g, g.bounds_area()).is_some());
            if !still || !glass.iter().all(|g| clip(g.clip) && shapes(g)) {
                return 1 + 2 * i;
            }
            let prims = &self.prims[a.prims.clone()];
            let indices = &self.indices[a.indices.clone()];
            let vertex = |i: u32| {
                let (a, b) = (self.vertices.get(i as usize), old.vertices.get(i as usize));
                matches!((a, b), (Some(a), Some(b)) if same(&[*a], &[*b]) && clip(a.clip))
            };
            let still = a.batches == b.batches
                && self.epochs == old.epochs
                && same(prims, &old.prims[b.prims.clone()])
                && same(indices, &old.indices[b.indices.clone()]);
            if !still || !prims.iter().all(|p| clip(p.clip)) || !indices.iter().all(|i| vertex(*i)) {
                return 2 + 2 * i;
            }
        }
        self.stages().max(old.stages())
    }

    /// The parts of the window that may look different from another frame, if the stages before
    /// number `from` do not. What is drawn there can be drawn alone: no glass in it shows
    /// anything outside. The parts do not overlap.
    fn changed(&self, old: &Frame, from: usize) -> Vec<Area> {
        let size = self.globals.size;
        let all = vec![[0.0, 0.0, size[0], size[1]]];
        let light = Light::between(&self.globals, &old.globals);
        if self.layers.len() != old.layers.len() || self.epochs != old.epochs {
            return all;
        }
        let clip = |f: &Frame, i: u32| f.clips[i as usize];
        let clips = same(&self.clips, &old.clips);
        let mut areas = Vec::new();
        for (i, (a, b)) in self.layers.iter().zip(&old.layers).enumerate() {
            if 1 + 2 * i >= from {
                let (new, before) = (&self.glass[a.glass.clone()], &old.glass[b.glass.clone()]);
                areas.extend(new.iter().filter_map(|g| light.falls_on(g, inside(g.bounds_area(), &clip(self, g.clip).bounds))));
                let shapes = |f: &Frame, g: &GpuGlass| f.shapes[g.start as usize..(g.start + g.count) as usize].to_vec();
                let equal = |a: &GpuGlass, b: &GpuGlass| {
                    same(&[GpuGlass { start: 0, clip: 0, ..*a }], &[GpuGlass { start: 0, clip: 0, ..*b }])
                        && clip(self, a.clip) == clip(old, b.clip)
                        && same(&shapes(self, a), &shapes(old, b))
                };
                let (x, y) = differ(new, before, equal);
                x.iter().for_each(|g| areas.push(covered(g, &clip(self, g.clip))));
                y.iter().for_each(|g| areas.push(covered(g, &clip(old, g.clip))));
            }
            if 2 + 2 * i >= from {
                let mesh = |b: &&Batch| matches!(b, Batch::Mesh { .. });
                // The same kinds of things one after another.
                if a.batches.len() != b.batches.len() || a.batches.iter().zip(&b.batches).any(|(a, b)| mesh(&a) != mesh(&b)) {
                    return all;
                }
                let equal = |a: &Prim, b: &Prim| {
                    same(&[Prim { clip: 0, ..*a }], &[Prim { clip: 0, ..*b }]) && clip(self, a.clip) == clip(old, b.clip)
                };
                let (mut new, mut before) = (&self.prims[a.prims.clone()], &old.prims[b.prims.clone()]);
                if clips && new.len() == before.len() {
                    // Of thousands of letters only a few change.
                    let some = news(new, before);
                    (new, before) = (&new[some.clone()], &before[some]);
                }
                let (x, y) = differ(new, before, equal);
                x.iter().for_each(|p| areas.push(reach_of(p, &clip(self, p.clip))));
                y.iter().for_each(|p| areas.push(reach_of(p, &clip(old, p.clip))));
                // Lines and charts are compared as a whole.
                let corners = |f: &Frame, l: &Part| -> Vec<MeshVertex> { f.indices[l.indices.clone()].iter().filter_map(|i| f.vertices.get(*i as usize)).copied().collect() };
                let (x, y) = (corners(self, a), corners(old, b));
                let equal = |(a, b): (&MeshVertex, &MeshVertex)| {
                    same(&[MeshVertex { clip: 0, ..*a }], &[MeshVertex { clip: 0, ..*b }]) && clip(self, a.clip) == clip(old, b.clip)
                };
                if x.len() != y.len() || !x.iter().zip(&y).all(equal) {
                    areas.push(x.iter().chain(&y).fold(NOWHERE, |a, v| around(a, [v.pos[0], v.pos[1], v.pos[0], v.pos[1]])));
                }
            }
        }
        // Whole pixels, and one more for soft edges.
        let whole = |a: Area| [(a[0].floor() - 1.0).max(0.0), (a[1].floor() - 1.0).max(0.0), (a[2].ceil() + 1.0).min(size[0]), (a[3].ceil() + 1.0).min(size[1])];
        let tidy = |all: Vec<Area>| {
            let all = join(all.into_iter().map(whole).filter(|a| a[2] > a[0] && a[3] > a[1]).collect());
            // Each of them costs a little as well.
            if all.len() > 4 { vec![all.into_iter().fold(NOWHERE, around)] } else { all }
        };
        let mut areas = tidy(areas);
        // Glass that shows a part of it changes as well, and so does what shows that glass.
        // To draw it again, everything it shows has to be drawn again first.
        let glass = || self.layers.iter().enumerate().filter(|(i, _)| 1 + 2 * i >= from).flat_map(|(_, l)| &self.glass[l.glass.clone()]);
        loop {
            let mut more = Vec::new();
            for g in glass() {
                let c = clip(self, g.clip);
                if let Some(seen) = seen_through(g, &c, size, self.globals.sf) {
                    let drawn = whole(around(covered(g, &c), seen));
                    if areas.iter().any(|a| overlap(a, &drawn)) && !areas.iter().any(|a| around(*a, drawn) == *a) {
                        more.push(drawn);
                    }
                }
            }
            if more.is_empty() {
                return areas;
            }
            more.append(&mut areas);
            areas = tidy(more);
        }
    }
}

/// What two lists do not have in common.
fn differ<'a, T: Pod>(a: &'a [T], b: &'a [T], equal: impl Fn(&T, &T) -> bool) -> (Vec<&'a T>, Vec<&'a T>) {
    if a.len() == b.len() {
        return a.iter().zip(b).filter(|(a, b)| !equal(a, b)).unzip();
    }
    let start = a.iter().zip(b).take_while(|(a, b)| equal(a, b)).count();
    let (a, b) = (&a[start..], &b[start..]);
    let end = a.iter().rev().zip(b.iter().rev()).take_while(|(a, b)| equal(a, b)).count();
    (a[..a.len() - end].iter().collect(), b[..b.len() - end].iter().collect())
}

/// A rectangle by its corners, in pixels.
type Area = [f32; 4];

/// Where the light on glass is not the same as in another frame.
enum Light {
    Same,
    /// The pointer has moved, and its glow with it.
    Moved(Area),
    /// Everything looks different.
    Other,
}

impl Light {
    fn between(a: &Globals, b: &Globals) -> Light {
        if same(&[*a], &[*b]) {
            return Light::Same;
        }
        let rest = |g: &Globals| Globals { pointer: [0.0; 2], pointer_on: 0.0, ..*g };
        if !same(&[rest(a)], &[rest(b)]) {
            return Light::Other;
        }
        // Its glow falls off like a bell curve that is 150 px wide, see `glass.wgsl`. Beyond this
        // it is less than half a step of the colours that the picture is made of.
        let reach = 2.8 * 150.0 * a.sf;
        let lit = |g: &Globals| if g.pointer_on > 0.0 { [g.pointer[0] - reach, g.pointer[1] - reach, g.pointer[0] + reach, g.pointer[1] + reach] } else { NOWHERE };
        Light::Moved(around(lit(a), lit(b)))
    }
    /// The part of a glass surface that it changes, of the part that is to be seen.
    fn falls_on(&self, g: &GpuGlass, seen: Area) -> Option<Area> {
        // A flat edge and a surface without sheen have nothing to reflect it with.
        if !g.sees() || g.light[2] == 0.0 && g.light[3] == 0.0 {
            return None;
        }
        match self {
            Light::Same => None,
            Light::Moved(m) => overlap(&seen, m).then(|| [seen[0].max(m[0]), seen[1].max(m[1]), seen[2].min(m[2]), seen[3].min(m[3])]),
            Light::Other => Some(seen).filter(|a| *a != NOWHERE),
        }
    }
}

impl GpuGlass {
    /// The surface with its soft edge, without its shadow.
    fn bounds_area(&self) -> Area {
        let [x, y, w, h] = self.bounds;
        let pad = self.merge * 0.5 + 2.0;
        [x - pad, y - pad, x + w + pad, y + h + pad]
    }
}

const NOWHERE: Area = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];

fn area(a: &Area) -> f32 {
    (a[2] - a[0]) * (a[3] - a[1])
}
/// The smallest rectangle around two.
fn around(a: Area, b: Area) -> Area {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}
fn overlap(a: &Area, b: &Area) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}
fn inside(a: Area, clip: &[f32; 4]) -> Area {
    let a = [a[0].max(clip[0] - 1.0), a[1].max(clip[1] - 1.0), a[2].min(clip[2] + 1.0), a[3].min(clip[3] + 1.0)];
    if a[2] <= a[0] || a[3] <= a[1] { NOWHERE } else { a }
}

/// The pixels that a shape can touch, as in `prim.wgsl`.
fn reach_of(p: &Prim, clip: &GpuClip) -> Area {
    let shadow = p.kind == kind::SHADOW;
    let pad = if shadow { p.params[2] * 3.0 + 1.0 } else { 2.0 };
    let [x, y, w, h] = p.rect;
    let (cx, cy) = (x + w * 0.5, y + h * 0.5);
    let (mut rx, mut ry) = (w * 0.5 + pad, h * 0.5 + pad);
    if p.rotation != 0.0 {
        (rx, ry) = (rx.hypot(ry), rx.hypot(ry));
    }
    inside([cx - rx, cy - ry, cx + rx, cy + ry], if shadow { &clip.soft } else { &clip.bounds })
}

/// The pixels that a glass surface and its shadow can touch.
fn covered(g: &GpuGlass, clip: &GpuClip) -> Area {
    let shadow = if g.shadow[0] > 0.0 { g.shadow[1] * 1.6 + g.shadow[2].abs() } else { 0.0 };
    let pad = shadow + g.merge * 0.5 + 3.0;
    let [x, y, w, h] = g.bounds;
    let b = &clip.bounds;
    let s = &clip.soft;
    inside([x - pad, y - pad, x + w + pad, y + h + pad], &around(*b, *s))
}

/// The pixels that a list can touch: left, top, right, bottom. `None` if it draws nothing.
pub(crate) fn bounds(list: &DrawList) -> Option<[f32; 4]> {
    let clip = |i: u32| &list.clips[i as usize];
    let mut all = NOWHERE;
    for (l, prims) in list.layers.iter().zip(&list.prims) {
        all = l.glass.iter().fold(all, |a, g| around(a, covered(g, clip(g.clip))));
        all = prims.iter().fold(all, |a, p| around(a, reach_of(p, clip(p.clip))));
    }
    all = list.vertices.iter().fold(all, |a, v| around(a, inside([v.pos[0] - 1.0, v.pos[1] - 1.0, v.pos[0] + 1.0, v.pos[1] + 1.0], &clip(v.clip).bounds)));
    (all[0] < all[2] && all[1] < all[3]).then_some(all)
}

/// Whether a list has glass in it that shows what is behind.
pub(crate) fn looks_through(list: &DrawList) -> bool {
    list.layers.iter().any(|l| l.glass.iter().any(GpuGlass::sees))
}

/// Join rectangles that overlap, and others where that does not make more pixels of them.
fn join(mut all: Vec<Area>) -> Vec<Area> {
    let mut done: Vec<Area> = Vec::new();
    while let Some(mut a) = all.pop() {
        while let Some((i, u)) = done.iter().enumerate().find_map(|(i, b)| {
            let u = around(a, *b);
            (overlap(&a, b) || area(&u) <= area(&a) + area(b)).then_some((i, u))
        }) {
            done.swap_remove(i);
            a = u;
        }
        done.push(a);
    }
    done
}

/// The part of the picture that a glass surface can show, bent and blurred.
fn seen_through(g: &GpuGlass, clip: &GpuClip, size: [f32; 2], sf: f32) -> Option<Area> {
    if !g.sees() {
        return None;
    }
    // A pixel of a level gathers light from around it, falling off like a bell curve that is
    // 0.84 pixels of that level wide. Beyond three and a half times that nothing is left.
    let gathers = |level: f32| 3.0 * level.ceil().max(1.0).exp2();
    let below = g.lens[1].abs() * 1.6 + g.touch[3] * 0.1 * g.touch[2] + gathers(blur_level(g));
    let mirrored = if mirrors(g) { 18.0 * sf + g.lens[2] + gathers(MIRROR_LEVEL) } else { 0.0 };
    let reach = below.max(mirrored);
    // Of a surface that is partly scrolled away only the rest counts, with its soft edge.
    let edge = 2.0 + g.merge * 0.5;
    let b = [g.bounds[0] - edge, g.bounds[1] - edge, g.bounds[0] + g.bounds[2] + edge, g.bounds[1] + g.bounds[3] + edge];
    let b = inside(b, &clip.bounds);
    if b == NOWHERE {
        return None;
    }
    // Near an edge the lookup is mirrored, so include the whole side.
    let a = [(b[0] - reach).clamp(0.0, size[0]), (b[1] - reach).clamp(0.0, size[1]), (b[2] + reach).clamp(0.0, size[0]), (b[3] + reach).clamp(0.0, size[1])];
    (a[2] > a[0] && a[3] > a[1]).then_some(a)
}

/// How blurred the surroundings are that the rim mirrors, as in `glass.wgsl`.
const MIRROR_LEVEL: f32 = 4.5;

/// Whether the rim of a surface is bright enough to show them, as in `glass.wgsl`.
fn mirrors(g: &GpuGlass) -> bool {
    g.light[2] * 0.30 > 0.01
}

/// Mip level of the backdrop in the middle of a surface, as in `glass.wgsl`.
fn blur_level(g: &GpuGlass) -> f32 {
    (1.0 + g.lens[0] * g.mix[0].min(1.0)).log2()
}
/// Whether its rim, which is clearer, shows the backdrop in full sharpness.
fn needs_sharp(g: &GpuGlass) -> bool {
    g.sees() && blur_level(g) * 0.42 < 1.01
}

struct GpuImage {
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
    used: f32,
    /// It is the wallpaper. Those are large, so an old one goes at once.
    wall: bool,
}

struct AtlasTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    generation: u32,
}

pub(crate) struct Renderer {
    globals: wgpu::Buffer,
    scene_uniform: wgpu::Buffer,
    clips: GrowBuffer,
    prims: GrowBuffer,
    glass: GrowBuffer,
    shapes: GrowBuffer,
    vertices: GrowBuffer,
    indices: GrowBuffer,

    global_layout: wgpu::BindGroupLayout,
    wall_layout: wgpu::BindGroupLayout,
    prim_layout: wgpu::BindGroupLayout,
    glass_layout: wgpu::BindGroupLayout,
    image_layout: wgpu::BindGroupLayout,
    source_layout: wgpu::BindGroupLayout,

    linear: wgpu::Sampler,
    repeat: wgpu::Sampler,

    wall_pipeline: wgpu::RenderPipeline,
    prim_pipeline: wgpu::RenderPipeline,
    mesh_pipeline: wgpu::RenderPipeline,
    glass_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    half_pipeline: wgpu::RenderPipeline,
    down_pipeline: wgpu::RenderPipeline,
    mip_pipeline: wgpu::RenderPipeline,
    present_pipeline: wgpu::RenderPipeline,

    mask: AtlasTexture,
    color: AtlasTexture,
    targets: Option<Targets>,
    /// Bumped whenever `targets` is rebuilt.
    target_gen: u32,
    /// What the scene shows at the moment.
    last: Frame,
    /// Room for the next one.
    next: Frame,
    /// When the last frame was, whether it drew anything or not.
    time: f32,
    /// Only while a window is drawn that others show through.
    over: Option<Over>,
    /// What draws those, as soon as there is one.
    sheer: Option<Sheer>,
    sheer_soon: Option<SheerSoon>,
    images: HashMap<u64, GpuImage>,
    /// Wallpapers that change.
    moving: HashMap<u64, Moving>,
    tools: Tools,
    /// Wallpapers that cannot be shown, and why.
    broken: Vec<(u64, String)>,
    blank: GpuImage,
    global_bind: Option<(u32, wgpu::BindGroup)>,
    prim_bind: Option<((u32, u32, u32), wgpu::BindGroup)>,
    glass_bind: Option<((u32, u32, u32), wgpu::BindGroup)>,
    pub max_side: u32,
}

const PREMULTIPLIED: wgpu::BlendState = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;

/// What a pipeline is made of.
struct Pipe<'a> {
    label: &'a str,
    module: &'a wgpu::ShaderModule,
    vs: &'a str,
    fs: &'a str,
    layouts: &'a [&'a wgpu::BindGroupLayout],
    format: wgpu::TextureFormat,
    blend: bool,
    strip: bool,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
}

impl<'a> Pipe<'a> {
    /// One triangle over the whole target.
    fn full(label: &'a str, module: &'a wgpu::ShaderModule, fs: &'a str, layouts: &'a [&'a wgpu::BindGroupLayout], format: wgpu::TextureFormat) -> Pipe<'a> {
        Pipe { label, module, vs: "vs", fs, layouts, format, blend: false, strip: false, buffers: &[] }
    }
    fn make(self, d: &wgpu::Device) -> wgpu::RenderPipeline {
        let groups: Vec<_> = self.layouts.iter().map(|l| Some(*l)).collect();
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(self.label), bind_group_layouts: &groups, immediate_size: 0 });
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.label),
            layout: Some(&layout),
            vertex: wgpu::VertexState { module: self.module, entry_point: Some(self.vs), compilation_options: Default::default(), buffers: self.buffers },
            primitive: wgpu::PrimitiveState {
                topology: if self.strip { wgpu::PrimitiveTopology::TriangleStrip } else { wgpu::PrimitiveTopology::TriangleList },
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: self.module,
                entry_point: Some(self.fs),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: self.format, blend: self.blend.then_some(PREMULTIPLIED), write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

const STORE: &str = include_str!("store.wgsl");
const COMMON: &str = include_str!("common.wgsl");

fn shader(d: &wgpu::Device, label: &str, parts: &[&str]) -> wgpu::ShaderModule {
    d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(parts.join("\n").into()) })
}

/// For shapes, meshes and glass.
fn scene_shaders(d: &wgpu::Device) -> [wgpu::ShaderModule; 3] {
    [("prim.wgsl", include_str!("prim.wgsl")), ("mesh.wgsl", include_str!("mesh.wgsl")), ("glass.wgsl", include_str!("glass.wgsl"))].map(|(n, s)| shader(d, n, &[STORE, COMMON, s]))
}

/// What draws shapes, meshes, glass and its shadow into the scene, by number.
fn scene_pipeline(d: &wgpu::Device, i: usize, [prim, mesh, glass]: &[wgpu::ShaderModule; 3], [g, pr, im, gl]: [&wgpu::BindGroupLayout; 4], format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4, 2 => Uint32];
    let buffers = [Some(wgpu::VertexBufferLayout { array_stride: size_of::<MeshVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attributes })];
    // Quads, blended.
    let quad = |label, module, vs, fs, layouts: &[&wgpu::BindGroupLayout]| Pipe { label, module, vs, fs, layouts, format, blend: true, strip: true, buffers: &[] }.make(d);
    match i {
        0 => quad("prims", prim, "vs", "fs", &[g, pr, im]),
        1 => Pipe { label: "mesh", module: mesh, vs: "vs", fs: "fs", layouts: &[g], format, blend: true, strip: false, buffers: &buffers }.make(d),
        2 => quad("glass", glass, "vs", "fs", &[g, gl]),
        _ => quad("glass shadow", glass, "vs_shadow", "fs_shadow", &[g, gl]),
    }
}

impl Renderer {
    pub fn new(gpu: &Gpu, output: wgpu::TextureFormat) -> Self {
        let d = &gpu.device;
        use wgpu::ShaderStages as S;
        let uniform = |b, vis| entry(b, vis, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None });
        let storage = |b, vis| entry(b, vis, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None });
        let texture = |b| entry(b, S::FRAGMENT, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false });
        let sampler = |b| entry(b, S::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering));
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries })
        };
        let global_layout = layout("globals", &[uniform(0, S::VERTEX_FRAGMENT), storage(1, S::FRAGMENT), sampler(2)]);
        let wall_layout = layout("wallpaper", &[uniform(0, S::FRAGMENT), texture(1), texture(2), sampler(3)]);
        let prim_layout = layout("prims", &[storage(0, S::VERTEX_FRAGMENT), texture(1), texture(2)]);
        let glass_layout = layout("glass", &[storage(0, S::VERTEX_FRAGMENT), storage(1, S::VERTEX_FRAGMENT), texture(2), texture(3)]);
        let image_layout = layout("image", &[texture(0)]);
        let source_layout = layout("source", &[texture(0), sampler(1)]);

        let wall_sh = shader(d, "background.wgsl", &[STORE, COMMON, include_str!("noise.wgsl"), include_str!("background.wgsl")]);
        let shaders = scene_shaders(d);
        let blur_sh = shader(d, "blur.wgsl", &[STORE, include_str!("blur.wgsl")]);

        let (g, w, so) = (&global_layout, &wall_layout, &source_layout);
        let scene = [g, &prim_layout, &image_layout, &glass_layout];
        let full = |label, module, fs, layouts: &[&wgpu::BindGroupLayout], format| Pipe::full(label, module, fs, layouts, format).make(d);
        // Compiling shaders is most of the start-up time with some drivers, so do it in parallel.
        let [prim_pipeline, mesh_pipeline, glass_pipeline, shadow_pipeline, wall_pipeline, half_pipeline, down_pipeline, mip_pipeline, present_pipeline] =
            std::thread::scope(|s| {
                [
                    s.spawn(|| scene_pipeline(d, 0, &shaders, scene, SCENE_FORMAT)),
                    s.spawn(|| scene_pipeline(d, 1, &shaders, scene, SCENE_FORMAT)),
                    s.spawn(|| scene_pipeline(d, 2, &shaders, scene, SCENE_FORMAT)),
                    s.spawn(|| scene_pipeline(d, 3, &shaders, scene, SCENE_FORMAT)),
                    s.spawn(|| full("wallpaper", &wall_sh, "fs", &[g, w], SCENE_FORMAT)),
                    s.spawn(|| full("backdrop half", &blur_sh, "fs_half", &[so], BLUR_FORMAT)),
                    s.spawn(|| full("backdrop blur", &blur_sh, "fs_down", &[so], BLUR_FORMAT)),
                    s.spawn(|| full("image mips", &blur_sh, "fs_mip", &[so], IMAGE_FORMAT)),
                    s.spawn(|| full("present", &blur_sh, "fs_present", &[so], output)),
                ]
                .map(|t| t.join().expect("the built-in shaders compile"))
            });

        let make_sampler = |mode| {
            d.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        let linear = make_sampler(wgpu::AddressMode::ClampToEdge);
        let repeat = make_sampler(wgpu::AddressMode::Repeat);
        let max_side = d.limits().max_texture_dimension_2d;

        let blank = {
            let img = Image::from_rgba(1, 1, vec![255; 4]).expect("one pixel");
            upload_image(gpu, &img, &image_layout, &source_layout, &linear, &mip_pipeline, max_side)
        };
        let View { globals, scene_uniform, clips, prims, glass, shapes, vertices, indices, .. } = View::new(d, 4096);
        Renderer {
            globals,
            scene_uniform,
            clips,
            prims,
            glass,
            shapes,
            vertices,
            indices,
            mask: AtlasTexture::new(d, 1, 1, wgpu::TextureFormat::R8Unorm),
            color: AtlasTexture::new(d, 1, 1, IMAGE_FORMAT),
            global_layout,
            wall_layout,
            prim_layout,
            glass_layout,
            image_layout,
            source_layout,
            linear,
            repeat,
            wall_pipeline,
            prim_pipeline,
            mesh_pipeline,
            glass_pipeline,
            shadow_pipeline,
            half_pipeline,
            down_pipeline,
            mip_pipeline,
            present_pipeline,
            targets: None,
            target_gen: 0,
            last: Frame::default(),
            next: Frame::default(),
            time: 0.0,
            over: None,
            sheer: None,
            sheer_soon: None,
            images: HashMap::new(),
            moving: HashMap::new(),
            tools: Tools::default(),
            broken: Vec::new(),
            blank,
            global_bind: None,
            prim_bind: None,
            glass_bind: None,
            max_side,
        }
    }

    fn resize(&mut self, d: &wgpu::Device, width: u32, height: u32) {
        if self.targets.as_ref().is_some_and(|t| t.width == width && t.height == height) {
            return;
        }
        use wgpu::TextureUsages as U;
        let tex = |label, format, width, height, mips, usage| {
            d.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: mips,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | U::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let format = if self.over.is_some() { SHEER_FORMAT } else { SCENE_FORMAT };
        let scene = tex("scene", format, width, height, 1, U::RENDER_ATTACHMENT | U::COPY_SRC | U::COPY_DST);
        let scene_view = scene.create_view(&Default::default());
        self.targets = Some(Targets {
            width,
            height,
            scene_bind: source_bind(d, &self.source_layout, &scene_view, &self.linear),
            scene_view,
            scene,
            sharp: None,
            pyramid: None,
            drawn: false,
            base: None,
            recent: [0; 3],
            used: [0.0; 2],
        });
        self.target_gen += 1;
    }

    /// Give back what is as large as the window and what the next picture brings along again. Pictures
    /// that `keep` says stay. The pipelines do as well: they are what takes long to make.
    pub fn release_targets(&mut self, gpu: &Gpu, keep: impl Fn(u64) -> bool) {
        self.targets = None;
        self.images.retain(|id, _| keep(*id));
        self.moving.retain(|id, _| keep(*id));
        // These hold on to what they read.
        (self.global_bind, self.prim_bind, self.glass_bind) = (None, None, None);
        for a in [&mut self.mask, &mut self.color] {
            *a = AtlasTexture { generation: a.generation + 1, ..AtlasTexture::new(&gpu.device, 1, 1, a.texture.format()) };
        }
        for b in [&mut self.clips, &mut self.prims, &mut self.glass, &mut self.shapes, &mut self.vertices, &mut self.indices] {
            b.shrink(&gpu.device);
        }
        (self.last, self.next) = (Frame::default(), Frame::default());
        // Memory is only free once the graphics card is done with it. It may also be gone.
        let _ = gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(std::time::Duration::from_secs(1)) });
    }

    /// The finished picture, and a number that changes when it is another texture.
    pub fn finished(&self) -> Option<(&wgpu::TextureView, u32)> {
        self.targets.as_ref().map(|t| (&t.scene_view, self.target_gen))
    }

    /// Which copies as large as the window there are: what lies below the glass, and the still part.
    #[cfg(test)]
    pub fn copies(&self) -> [bool; 2] {
        self.targets.as_ref().map_or([false; 2], |t| [t.sharp.is_some(), t.base.is_some()])
    }
    /// How many stages of the picture are on the copy.
    #[cfg(test)]
    pub fn kept(&self) -> usize {
        self.targets.as_ref().and_then(|t| t.base.as_ref()).map_or(0, |b| b.1)
    }
    #[cfg(test)]
    pub fn has_blurred(&self) -> bool {
        self.targets.as_ref().is_some_and(|t| t.pyramid.is_some())
    }
    #[cfg(test)]
    pub fn picture_count(&self) -> usize {
        self.images.len()
    }

    /// Make sure a picture is on the graphics card.
    fn prepare_image(&mut self, gpu: &Gpu, id: u64, img: &Image, time: f32, wall: bool) {
        let (il, sl, smp, mp, max) = (&self.image_layout, &self.source_layout, &self.linear, &self.mip_pipeline, self.max_side);
        let i = self.images.entry(id).or_insert_with(|| upload_image(gpu, img, il, sl, smp, mp, max));
        (i.used, i.wall) = (time, wall);
    }

    /// The same for one that changes: paint its next picture, if there is one. `look` is how it
    /// is shown.
    fn prepare_moving(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, p: &Picture, look: &GpuWall, globals: &Globals) {
        let shrink = Shrink { layout: &self.source_layout, sampler: &self.linear, pipeline: &self.mip_pipeline };
        let (w, h) = match p.content() {
            Content::Film(f) => (f.format.width, f.format.height),
            _ => (p.size().x as u32, p.size().y as u32),
        };
        let max = self.max_side;
        if matches!(p.content(), Content::Film(_)) && w.max(h) > max {
            self.broken.push((p.id(), format!("the graphics card can show no more than {max} pixels, and the pictures have {w} x {h}")));
            return;
        }
        // Something else may have stood in for it.
        self.images.remove(&p.id());
        let (w, h) = (w.clamp(1, max), h.clamp(1, max));
        if self.moving.get(&p.id()).is_none_or(|m| m.size() != (w, h)) {
            self.moving.insert(p.id(), Moving::new(&gpu.device, w, h, &shrink));
        }
        let m = self.moving.get_mut(&p.id()).expect("just made");
        if m.version != Some(p.version()) {
            match p.content() {
                Content::Film(f) => m.show(gpu, enc, &mut self.tools, f, &shrink),
                Content::Shader(s) => {
                    let at = |i: usize| if globals.pointer_on > 0.0 { globals.pointer[i] / globals.size[i].max(1.0) } else { -1.0 };
                    if let Err(e) = m.paint(gpu, enc, &mut self.tools, s, [at(0), at(1)]) {
                        self.broken.push((p.id(), e));
                    }
                }
                _ => {}
            }
            m.version = Some(p.version());
        }
        // The look can change without the picture.
        m.shrink(enc, &shrink, look.smallest_copy(globals.size, globals.sf, m.top()));
    }
    /// A wallpaper that turned out not to work.
    pub fn take_broken(&mut self) -> Option<(u64, String)> {
        self.broken.pop()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        gpu: &Gpu,
        globals: &Globals,
        wall: (GpuScene, [Option<&Picture>; 2]),
        list: &DrawList,
        text: &mut TextSystem,
        output: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        self.compose(gpu, &mut enc, globals, wall, list, text, size);
        let t = self.targets.as_ref().expect("created by resize");
        {
            let mut pass = begin(&mut enc, "present", output, wgpu::LoadOp::Clear(wgpu::Color::BLACK));
            pass.set_pipeline(&self.present_pipeline);
            pass.set_bind_group(0, &t.scene_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([enc.finish()]);
    }

    /// Bring the picture of a window up to date. Returns whether anything in it has changed.
    #[allow(clippy::too_many_arguments)]
    fn compose(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, globals: &Globals, wall: (GpuScene, [Option<&Picture>; 2]), list: &DrawList, text: &mut TextSystem, size: (u32, u32)) -> bool {
        let d = &gpu.device;
        self.resize(d, size.0, size.1);
        let now = globals.time;
        for (p, look) in wall.1.into_iter().zip(&wall.0.walls).filter_map(|(p, look)| Some((p?, look))) {
            match p.content() {
                Content::Still(img) => self.prepare_image(gpu, p.id(), img, now, true),
                _ => self.prepare_moving(gpu, enc, p, look, globals),
            }
        }
        // The wallpaper belongs to the main window.
        let main = self.over.is_none();
        if main && !self.moving.is_empty() {
            self.moving.retain(|id, _| wall.1.iter().flatten().any(|p| p.id() == *id));
            self.tools.keep(&wall.1.map(|p| match p?.content() {
                Content::Shader(s) => Some(s.code.clone()),
                _ => None,
            }));
        }
        for img in &list.images {
            self.prepare_image(gpu, img.id(), img, now, false);
        }
        self.images.retain(|_, i| i.used == now || if i.wall { !main } else { (now - i.used).abs() < IMAGE_TTL });

        self.next.fill(globals, &wall, list, [text.mask.epoch, text.color.epoch]);
        self.next.behind = self.over.as_ref().map_or(0, |o| o.version);
        let t = self.targets.as_mut().expect("created by resize");
        let still = if t.drawn { self.next.unchanged(&self.last) } else { 0 };
        let stages = self.next.stages();
        if still < stages {
            // Start with what is on the copy, if that is still right.
            let from = t.base.as_ref().map_or(0, |b| b.1);
            let from = if from <= still { from } else { 0 };
            t.recent = [still, t.recent[0], t.recent[1]];
            // Keep more on it if more has been still for some frames.
            let mut keep = t.recent.into_iter().min().unwrap_or(0);
            while keep > from && !self.next.draws(keep - 1) {
                keep -= 1;
            }
            // Pictures and shapes alone are drawn as fast as they are copied.
            let glass = (1..keep).any(|s| s % 2 == 1 && self.next.draws(s));
            // After a while without a frame nobody knows when the next one comes.
            let keep = (keep > from && glass && (now - self.time).abs() < COPY_TTL).then_some(keep);
            if let (Some(_), None) = (keep, &t.base) {
                let copy = wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
                t.base = Some((texture(d, "still part", t.scene.format(), size, copy), 0));
            }
            if let Some(b) = &mut t.base {
                b.1 = keep.unwrap_or(from);
            }
            if from > 0 || keep.is_some() {
                t.used[1] = now;
            }
            let sharp = self.next.glass.iter().any(needs_sharp);
            if sharp {
                t.used[0] = now;
            }
            if t.sharp.is_none() && sharp {
                let tex = texture(d, "backdrop", t.scene.format(), size, wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING);
                let view = tex.create_view(&Default::default());
                t.sharp = Some((tex, view));
                self.target_gen += 1;
            }
            if t.pyramid.is_none() && self.next.glass.iter().any(GpuGlass::sees) {
                t.pyramid = Some(Pyramid::new(d, t, &self.source_layout, &self.linear));
                self.target_gen += 1;
            }
            // The copy has to be right everywhere, not only where something changed.
            let whole = vec![[0.0, 0.0, size.0 as f32, size.1 as f32]];
            let areas = if t.drawn && still > 0 && keep.is_none() { self.next.changed(&self.last, from) } else { whole };
            t.drawn = true;
            std::mem::swap(&mut self.last, &mut self.next);
            self.upload(gpu, globals, &wall.0, text);
            if !areas.is_empty() {
                self.draw(d, enc, wall.1, from, keep, &areas);
            }
        }
        self.tidy(now);
        still < stages
    }

    /// Give back what the last frames had no use for, see [`COPY_TTL`].
    fn tidy(&mut self, now: f32) {
        let t = self.targets.as_mut().expect("created by resize");
        let recent = |at: f32| (now - at).abs() < COPY_TTL;
        // After a while without a frame nobody knows when the next one comes.
        let rests = !recent(self.time);
        let [sharp, base] = t.used.map(|at| recent(at) && !rests);
        self.time = now;
        if rests {
            self.next = Frame::default();
        }
        if !base {
            t.base = None;
        }
        if !sharp && t.sharp.take().is_some() {
            self.target_gen += 1;
            self.glass_bind = None;
        }
    }

    /// Send the frame in `last` to the graphics card, which has the one that is in `next` now.
    fn upload(&mut self, gpu: &Gpu, globals: &Globals, wall: &GpuScene, text: &mut TextSystem) {
        let (f, old) = (&self.last, &self.next);
        // Without one before nobody knows what is there.
        let first = old.layers.is_empty();
        if first || !same(&[f.globals], &[old.globals]) {
            gpu.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(globals));
        }
        if first || !same(&[f.wall], &[old.wall]) {
            gpu.queue.write_buffer(&self.scene_uniform, 0, bytemuck::bytes_of(wall));
        }
        self.clips.write(gpu, &f.clips, &old.clips);
        self.shapes.write(gpu, &f.shapes, &old.shapes);
        self.vertices.write(gpu, &f.vertices, &old.vertices);
        self.prims.write(gpu, &f.prims, &old.prims);
        self.glass.write(gpu, &f.glass, &old.glass);
        self.indices.write(gpu, &f.indices, &old.indices);
        self.mask.upload(gpu, &mut text.mask);
        self.color.upload(gpu, &mut text.color);
        self.rebuild_binds(&gpu.device);
    }

    /// Draw the stages of `last` from number `from` on, in some parts of the window. The picture after `keep` stages goes to
    /// the copy, for the next frames.
    fn draw(&self, d: &wgpu::Device, enc: &mut wgpu::CommandEncoder, pictures: [Option<&Picture>; 2], from: usize, keep: Option<usize>, areas: &[Area]) {
        let t = self.targets.as_ref().expect("created by resize");
        let (_, global_bind) = self.global_bind.as_ref().expect("just built");
        let everything = t.scene.size();
        let base = t.base.as_ref().map(|b| &b.0);
        let parts: Vec<[u32; 4]> = areas.iter().map(|a| [a[0] as u32, a[1] as u32, (a[2] - a[0]) as u32, (a[3] - a[1]) as u32]).collect();
        let begin_part = |enc: &mut wgpu::CommandEncoder, label: &str| {
            let mut pass = begin(enc, label, &t.scene_view, wgpu::LoadOp::Load).forget_lifetime();
            pass.set_bind_group(0, global_bind, &[]);
            pass
        };
        // They do not overlap, so nothing is blended twice.
        let in_parts = |pass: &mut wgpu::RenderPass<'_>, draw: &dyn Fn(&mut wgpu::RenderPass<'_>)| {
            for [x, y, w, h] in &parts {
                pass.set_scissor_rect(*x, *y, *w, *h);
                draw(pass);
            }
        };
        if let (1.., Some(b)) = (from, base) {
            for [x, y, width, height] in parts.iter().copied() {
                copy_part(enc, b, &t.scene, [x, y, width, height]);
            }
        } else if let (Some(o), Some(sheer)) = (&self.over, &self.sheer) {
            // The screen as it is, but as if nothing were there.
            let mut pass = begin(enc, "behind", &t.scene_view, wgpu::LoadOp::Load);
            pass.set_pipeline(&sheer.behind);
            pass.set_bind_group(0, &o.behind, &[]);
            in_parts(&mut pass, &|pass| pass.draw(0..3, 0..1));
        } else {
            let view_of = |p: Option<&Picture>| {
                let still = |id| self.images.get(&id).map(|i| &i.view);
                p.and_then(|p| still(p.id()).or_else(|| self.moving.get(&p.id()).map(|m| &m.view))).unwrap_or(&self.blank.view)
            };
            let wall_bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("wallpaper"),
                layout: &self.wall_layout,
                entries: &[
                    bind(0, self.scene_uniform.as_entire_binding()),
                    bind(1, wgpu::BindingResource::TextureView(view_of(pictures[0]))),
                    bind(2, wgpu::BindingResource::TextureView(view_of(pictures[1]))),
                    bind(3, wgpu::BindingResource::Sampler(&self.repeat)),
                ],
            });
            let mut pass = begin_part(enc, "wallpaper");
            pass.set_pipeline(&self.wall_pipeline);
            pass.set_bind_group(1, &wall_bind, &[]);
            in_parts(&mut pass, &|pass| pass.draw(0..3, 0..1));
        }
        let keep_here = |enc: &mut wgpu::CommandEncoder, done: usize| {
            if let (true, Some(b)) = (keep == Some(done), base) {
                enc.copy_texture_to_texture(t.scene.as_image_copy(), b.as_image_copy(), everything);
            }
        };
        for (i, layer) in self.last.layers.iter().enumerate() {
            let (glass, rest) = (1 + 2 * i, 2 + 2 * i);
            let draws = |stage| stage >= from && self.last.draws(stage);
            let clip = |i: u32| &self.last.clips[i as usize];
            let touched = |g: &&GpuGlass| {
                let drawn = covered(g, clip(g.clip));
                areas.iter().any(|a| overlap(a, &drawn))
            };
            let seen: Vec<&GpuGlass> = self.last.glass[layer.glass.clone()].iter().filter(touched).collect();
            if draws(glass) && !seen.is_empty() {
                self.capture(enc, t, &seen.iter().copied().filter(|g| g.sees()).collect::<Vec<_>>());
                let mut pass = begin_part(enc, "glass");
                in_parts(&mut pass, &|pass| self.draw_glass(pass, layer));
                if draws(rest) && keep != Some(glass + 1) {
                    in_parts(&mut pass, &|pass| self.draw_batches(pass, layer));
                    drop(pass);
                    keep_here(enc, rest + 1);
                    continue;
                }
            }
            keep_here(enc, glass + 1);
            if draws(rest) {
                let mut pass = begin_part(enc, "layer");
                in_parts(&mut pass, &|pass| self.draw_batches(pass, layer));
            }
            keep_here(enc, rest + 1);
        }
    }

    /// See [`scene_pipeline`].
    fn scene_pipe(&self, i: usize) -> &wgpu::RenderPipeline {
        match (&self.over, &self.sheer) {
            (Some(_), Some(s)) => &s.scene[i],
            _ => [&self.prim_pipeline, &self.mesh_pipeline, &self.glass_pipeline, &self.shadow_pipeline][i],
        }
    }

    fn draw_glass(&self, pass: &mut wgpu::RenderPass<'_>, layer: &Part) {
        let (_, glass_bind) = self.glass_bind.as_ref().expect("just built");
        let range = layer.glass.start as u32..layer.glass.end as u32;
        pass.set_bind_group(1, glass_bind, &[]);
        // All shadows first, so no surface casts one onto its neighbour.
        pass.set_pipeline(self.scene_pipe(3));
        pass.draw(0..10, range.clone());
        pass.set_pipeline(self.scene_pipe(2));
        pass.draw(0..4, range);
    }

    fn draw_batches(&self, pass: &mut wgpu::RenderPass<'_>, layer: &Part) {
        let (_, prim_bind) = self.prim_bind.as_ref().expect("just built");
        let (prim0, index0) = (layer.prims.start as u32, layer.indices.start as u32);
        for batch in &layer.batches {
            match *batch {
                Batch::Prims { start, end, image } => {
                    let img = image.and_then(|id| self.images.get(&id)).unwrap_or(&self.blank);
                    pass.set_pipeline(self.scene_pipe(0));
                    pass.set_bind_group(1, prim_bind, &[]);
                    pass.set_bind_group(2, &img.bind, &[]);
                    pass.draw(0..4, prim0 + start..prim0 + end);
                }
                Batch::Mesh { start, end } => {
                    pass.set_pipeline(self.scene_pipe(1));
                    pass.set_vertex_buffer(0, self.vertices.buffer.slice(..));
                    pass.set_index_buffer(self.indices.buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(index0 + start..index0 + end, 0, 0..1);
                }
            }
        }
    }

    /// Blur what lies below a layer's glass, only there and only as far as it is needed.
    fn capture(&self, enc: &mut wgpu::CommandEncoder, t: &Targets, glass: &[&GpuGlass]) {
        let size = [t.width as f32, t.height as f32];
        let part = |g: &&GpuGlass| seen_through(g, &self.last.clips[g.clip as usize], size, self.last.globals.sf);
        // Pixels of a level, with some more for the filter kernels.
        let pixels = |a: &Area, level: usize| {
            let k = (1u32 << level) as f32;
            let (mw, mh) = ((t.width >> level).max(1), (t.height >> level).max(1));
            let x0 = (((a[0] / k).floor() - 3.0).max(0.0) as u32).min(mw - 1);
            let y0 = (((a[1] / k).floor() - 3.0).max(0.0) as u32).min(mh - 1);
            let x1 = (((a[2] / k).ceil() + 3.0) as u32).clamp(x0 + 1, mw);
            let y1 = (((a[3] / k).ceil() + 3.0) as u32).clamp(y0 + 1, mh);
            [x0, y0, x1 - x0, y1 - y0]
        };
        if let Some((sharp, _)) = &t.sharp {
            for a in join(glass.iter().filter(|g| needs_sharp(g)).filter_map(part).collect()) {
                copy_part(enc, &t.scene, sharp, pixels(&a, 0));
            }
        }
        let areas = join(glass.iter().filter_map(part).collect());
        let Some(pyramid) = t.pyramid.as_ref().filter(|_| !areas.is_empty()) else { return };
        let level = |g: &&GpuGlass| if mirrors(g) { blur_level(g).max(MIRROR_LEVEL) } else { blur_level(g) };
        let levels = glass.iter().map(level).fold(1.0, f32::max).ceil() as usize;
        for (i, view) in pyramid.levels.iter().enumerate().take(levels) {
            let mut pass = begin(enc, "backdrop", view, wgpu::LoadOp::Load);
            pass.set_pipeline(if i == 0 { &self.half_pipeline } else { &self.down_pipeline });
            pass.set_bind_group(0, &pyramid.sources[i], &[]);
            for a in &areas {
                let [x, y, w, h] = pixels(a, i + 1);
                pass.set_scissor_rect(x, y, w, h);
                pass.draw(0..3, 0..1);
            }
        }
    }

    fn rebuild_binds(&mut self, d: &wgpu::Device) {
        let key = self.clips.generation;
        if self.global_bind.as_ref().is_none_or(|(k, _)| *k != key) {
            let b = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("globals"),
                layout: &self.global_layout,
                entries: &[
                    bind(0, self.globals.as_entire_binding()),
                    bind(1, self.clips.buffer.as_entire_binding()),
                    bind(2, wgpu::BindingResource::Sampler(&self.linear)),
                ],
            });
            self.global_bind = Some((key, b));
        }
        let key = (self.prims.generation, self.mask.generation, self.color.generation);
        if self.prim_bind.as_ref().is_none_or(|(k, _)| *k != key) {
            let b = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("prims"),
                layout: &self.prim_layout,
                entries: &[
                    bind(0, self.prims.buffer.as_entire_binding()),
                    bind(1, wgpu::BindingResource::TextureView(&self.mask.view)),
                    bind(2, wgpu::BindingResource::TextureView(&self.color.view)),
                ],
            });
            self.prim_bind = Some((key, b));
        }
        let key = (self.glass.generation, self.shapes.generation, self.target_gen);
        if self.glass_bind.as_ref().is_none_or(|(k, _)| *k != key) {
            let t = self.targets.as_ref().expect("created by resize");
            let b = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("glass"),
                layout: &self.glass_layout,
                entries: &[
                    bind(0, self.glass.buffer.as_entire_binding()),
                    bind(1, self.shapes.buffer.as_entire_binding()),
                    bind(2, wgpu::BindingResource::TextureView(t.sharp.as_ref().map_or(&self.blank.view, |s| &s.1))),
                    bind(3, wgpu::BindingResource::TextureView(t.pyramid.as_ref().map_or(&self.blank.view, |p| &p.all))),
                ],
            });
            self.glass_bind = Some((key, b));
        }
    }
}

/// What the renderer keeps for one window. Shaders, glyphs and pictures are there for all.
pub(crate) struct View {
    globals: wgpu::Buffer,
    scene_uniform: wgpu::Buffer,
    clips: GrowBuffer,
    prims: GrowBuffer,
    glass: GrowBuffer,
    shapes: GrowBuffer,
    vertices: GrowBuffer,
    indices: GrowBuffer,
    targets: Option<Targets>,
    target_gen: u32,
    last: Frame,
    next: Frame,
    time: f32,
    global_bind: Option<(u32, wgpu::BindGroup)>,
    prim_bind: Option<((u32, u32, u32), wgpu::BindGroup)>,
    glass_bind: Option<((u32, u32, u32), wgpu::BindGroup)>,
    over: Option<Over>,
}

impl View {
    /// Draw everything the next time.
    pub fn forget(&mut self) {
        self.last = Frame::default();
    }
    /// With room for so many shapes at first.
    fn new(d: &wgpu::Device, prims: u64) -> View {
        let storage = |n| GrowBuffer::new(d, n, wgpu::BufferUsages::STORAGE);
        let uniform = |n: usize| make_buffer(d, n as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        View {
            globals: uniform(size_of::<Globals>()),
            scene_uniform: uniform(size_of::<GpuScene>()),
            clips: storage(64 * size_of::<GpuClip>() as u64),
            prims: storage(prims * size_of::<Prim>() as u64),
            glass: storage(64 * size_of::<GpuGlass>() as u64),
            shapes: storage(64 * size_of::<GpuGlassShape>() as u64),
            vertices: GrowBuffer::new(d, 4096, wgpu::BufferUsages::VERTEX),
            indices: GrowBuffer::new(d, 4096, wgpu::BufferUsages::INDEX),
            targets: None,
            target_gen: 0,
            last: Frame::default(),
            next: Frame::default(),
            time: 0.0,
            global_bind: None,
            prim_bind: None,
            glass_bind: None,
            over: None,
        }
    }
}

/// What a window has that others show through.
struct Over {
    size: (u32, u32),
    /// The screen behind it, or a black pixel.
    screen: wgpu::Texture,
    behind: wgpu::BindGroup,
    /// Counts the pictures of the screen.
    version: u64,
    /// The finished picture, and where the program can read it.
    out: wgpu::Texture,
    out_view: wgpu::TextureView,
    buffer: wgpu::Buffer,
}

/// The pipelines for windows that others show through.
struct Sheer {
    scene: [wgpu::RenderPipeline; 4],
    behind: wgpu::RenderPipeline,
    present: wgpu::RenderPipeline,
}

impl Sheer {
    fn new(d: &wgpu::Device, scene: &[wgpu::BindGroupLayout; 4], so: &wgpu::BindGroupLayout) -> Sheer {
        let shaders = scene_shaders(d);
        let blur = shader(d, "blur.wgsl", &[STORE, include_str!("blur.wgsl")]);
        let over = shader(d, "over.wgsl", &[STORE, include_str!("over.wgsl")]);
        let [a, b, c, e, behind, present] = std::thread::scope(|s| {
            let scene_pipe = |i| scene_pipeline(d, i, &shaders, scene.each_ref(), SHEER_FORMAT);
            [
                s.spawn(move || scene_pipe(0)),
                s.spawn(move || scene_pipe(1)),
                s.spawn(move || scene_pipe(2)),
                s.spawn(move || scene_pipe(3)),
                s.spawn(|| Pipe::full("behind", &blur, "fs_behind", &[so], SHEER_FORMAT).make(d)),
                s.spawn(|| Pipe::full("present over", &over, "fs_over", &[so, so], OVER_FORMAT).make(d)),
            ]
            .map(|t| t.join().expect("the built-in shaders compile"))
        });
        Sheer { scene: [a, b, c, e], behind, present }
    }
}

/// They are made on another thread. It ends before the graphics card is let go.
struct SheerSoon(Option<std::thread::JoinHandle<Sheer>>);

impl SheerSoon {
    fn wait(&mut self) -> Option<Sheer> {
        self.0.take().and_then(|t| t.join().ok())
    }
}
impl Drop for SheerSoon {
    fn drop(&mut self) {
        self.wait();
    }
}

impl Renderer {
    /// A window of its own, drawn with [`Renderer::render_over`].
    pub fn new_view(&mut self, gpu: &Gpu) -> View {
        let d = &gpu.device;
        if self.sheer.is_none() {
            let (scene, source) = self.sheer_layouts();
            let soon = self.sheer_soon.as_mut().and_then(SheerSoon::wait);
            self.sheer = Some(soon.unwrap_or_else(|| Sheer::new(d, &scene, &source)));
        }
        View::new(d, 256)
    }
    fn sheer_layouts(&self) -> ([wgpu::BindGroupLayout; 4], wgpu::BindGroupLayout) {
        ([&self.global_layout, &self.prim_layout, &self.image_layout, &self.glass_layout].map(Clone::clone), self.source_layout.clone())
    }
    /// Get ready for the first [`Renderer::new_view`] without waiting, so that it is there at once.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn prepare_views(&mut self, gpu: &Gpu) {
        if self.sheer.is_some() || self.sheer_soon.is_some() {
            return;
        }
        let (d, (scene, source)) = (gpu.device.clone(), self.sheer_layouts());
        let make = move || Sheer::new(&d, &scene, &source);
        self.sheer_soon = Some(SheerSoon(std::thread::Builder::new().name("layers".into()).spawn(make).ok()));
    }

    fn swap(&mut self, v: &mut View) {
        use std::mem::swap;
        swap(&mut self.globals, &mut v.globals);
        swap(&mut self.scene_uniform, &mut v.scene_uniform);
        swap(&mut self.clips, &mut v.clips);
        swap(&mut self.prims, &mut v.prims);
        swap(&mut self.glass, &mut v.glass);
        swap(&mut self.shapes, &mut v.shapes);
        swap(&mut self.vertices, &mut v.vertices);
        swap(&mut self.indices, &mut v.indices);
        swap(&mut self.targets, &mut v.targets);
        swap(&mut self.target_gen, &mut v.target_gen);
        swap(&mut self.last, &mut v.last);
        swap(&mut self.next, &mut v.next);
        swap(&mut self.time, &mut v.time);
        swap(&mut self.global_bind, &mut v.global_bind);
        swap(&mut self.prim_bind, &mut v.prim_bind);
        swap(&mut self.glass_bind, &mut v.glass_bind);
        swap(&mut self.over, &mut v.over);
    }

    /// Draw a window that others show through. `screen` is what is behind it now, 4 bytes per
    /// pixel in the order blue, green, red, unused; `None` if that is not known or has not changed.
    /// `read` gets the picture, line by line without gaps and with colours multiplied by their
    /// opacity, but only if it is another one than before.
    #[allow(clippy::too_many_arguments)]
    pub fn render_over(&mut self, gpu: &Gpu, view: &mut View, globals: &Globals, list: &DrawList, text: &mut TextSystem, screen: Option<&[u8]>, size: (u32, u32), read: &mut dyn FnMut(&[u8])) {
        let d = &gpu.device;
        let (w, h) = size;
        self.swap(view);
        if self.over.as_ref().is_none_or(|o| o.size != size) {
            self.over = Some(Over::new(d, &self.source_layout, &self.linear, size));
            self.targets = None;
        }
        if let (Some(pixels), Some(o)) = (screen.filter(|p| p.len() == (w * h * 4) as usize), &mut self.over) {
            if o.screen.size() != o.out.size() {
                o.see(d, &self.source_layout, &self.linear, size);
            }
            let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) };
            gpu.queue.write_texture(o.screen.as_image_copy(), pixels, layout, o.screen.size());
            o.version += 1;
        }
        let mut enc = d.create_command_encoder(&Default::default());
        let changed = self.compose(gpu, &mut enc, globals, (GpuScene::default(), [None, None]), list, text, size);
        let (o, sheer, t) = (self.over.as_ref().expect("just made"), self.sheer.as_ref().expect("made for the view"), self.targets.as_ref().expect("created by resize"));
        if changed {
            {
                let mut pass = begin(&mut enc, "present over", &o.out_view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
                pass.set_pipeline(&sheer.present);
                pass.set_bind_group(0, &t.scene_bind, &[]);
                pass.set_bind_group(1, &o.behind, &[]);
                pass.draw(0..3, 0..1);
            }
            let stride = (w * 4).next_multiple_of(256);
            let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(h) };
            enc.copy_texture_to_buffer(o.out.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &o.buffer, layout }, o.out.size());
        }
        gpu.queue.submit([enc.finish()]);
        if changed {
            let ready = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let done = ready.clone();
            o.buffer.map_async(wgpu::MapMode::Read, .., move |r| done.store(r.is_ok(), std::sync::atomic::Ordering::Release));
            let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            if ready.load(std::sync::atomic::Ordering::Acquire) {
                if let Ok(data) = o.buffer.get_mapped_range(..) {
                    let stride = (w * 4).next_multiple_of(256) as usize;
                    if stride == w as usize * 4 {
                        read(&data);
                    } else {
                        let tight: Vec<u8> = data.chunks(stride).flat_map(|r| &r[..w as usize * 4]).copied().collect();
                        read(&tight);
                    }
                }
                o.buffer.unmap();
            }
        }
        self.swap(view);
    }
}

impl Over {
    fn new(d: &wgpu::Device, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, (width, height): (u32, u32)) -> Over {
        use wgpu::TextureUsages as U;
        let out = texture(d, "window", OVER_FORMAT, (width, height), U::RENDER_ATTACHMENT | U::COPY_SRC);
        let screen = texture(d, "nothing", OVER_FORMAT, (1, 1), U::TEXTURE_BINDING | U::COPY_DST);
        Over {
            size: (width, height),
            behind: source_bind(d, layout, &screen.create_view(&Default::default()), sampler),
            screen,
            version: 1,
            out_view: out.create_view(&Default::default()),
            out,
            buffer: make_buffer(d, ((width * 4).next_multiple_of(256) * height) as u64, wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
        }
    }
    fn see(&mut self, d: &wgpu::Device, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, size: (u32, u32)) {
        self.screen = texture(d, "screen", OVER_FORMAT, size, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        self.behind = source_bind(d, layout, &self.screen.create_view(&Default::default()), sampler);
    }
}

/// A texture without smaller copies of itself.
fn texture(d: &wgpu::Device, label: &str, format: wgpu::TextureFormat, (width, height): (u32, u32), usage: wgpu::TextureUsages) -> wgpu::Texture {
    d.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn entry(binding: u32, visibility: wgpu::ShaderStages, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None }
}

fn bind(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

fn begin<'e>(enc: &'e mut wgpu::CommandEncoder, label: &str, view: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>) -> wgpu::RenderPass<'e> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    })
}

/// Copy a rectangle, given as x, y, width and height, to the same place in another texture.
fn copy_part(enc: &mut wgpu::CommandEncoder, from: &wgpu::Texture, to: &wgpu::Texture, [x, y, width, height]: [u32; 4]) {
    let at = |texture| wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All };
    enc.copy_texture_to_texture(at(from), at(to), wgpu::Extent3d { width, height, depth_or_array_layers: 1 });
}

fn mip_view(t: &wgpu::Texture, level: u32) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor { base_mip_level: level, mip_level_count: Some(1), ..Default::default() })
}

fn source_bind(d: &wgpu::Device, layout: &wgpu::BindGroupLayout, v: &wgpu::TextureView, s: &wgpu::Sampler) -> wgpu::BindGroup {
    d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("source"),
        layout,
        entries: &[bind(0, wgpu::BindingResource::TextureView(v)), bind(1, wgpu::BindingResource::Sampler(s))],
    })
}

fn upload_image(
    gpu: &Gpu,
    img: &Image,
    image_layout: &wgpu::BindGroupLayout,
    source_layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    mip_pipeline: &wgpu::RenderPipeline,
    max_side: u32,
) -> GpuImage {
    let d = &gpu.device;
    // `Image::from_rgba` accepts any size, so clamp here as a last resort.
    let (w, h) = (img.width().min(max_side), img.height().min(max_side));
    let levels = 32 - w.max(h).leading_zeros();
    let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    let tex = d.create_texture(&wgpu::TextureDescriptor {
        label: Some("image"),
        size,
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: IMAGE_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    gpu.queue.write_texture(
        tex.as_image_copy(),
        img.pixels(),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(img.width() * 4), rows_per_image: Some(img.height()) },
        size,
    );
    let mut enc = d.create_command_encoder(&Default::default());
    for i in 1..levels {
        let src = source_bind(d, source_layout, &mip_view(&tex, i - 1), sampler);
        let dst = mip_view(&tex, i);
        let mut pass = begin(&mut enc, "image mips", &dst, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
        pass.set_pipeline(mip_pipeline);
        pass.set_bind_group(0, &src, &[]);
        pass.draw(0..3, 0..1);
    }
    gpu.queue.submit([enc.finish()]);
    let view = tex.create_view(&Default::default());
    let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("image"),
        layout: image_layout,
        entries: &[bind(0, wgpu::BindingResource::TextureView(&view))],
    });
    GpuImage { view, bind, used: 0.0, wall: false }
}

impl AtlasTexture {
    fn new(d: &wgpu::Device, width: u32, height: u32, format: wgpu::TextureFormat) -> Self {
        let texture = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        AtlasTexture { view: texture.create_view(&Default::default()), texture, generation: 0 }
    }

    fn upload(&mut self, gpu: &Gpu, atlas: &mut Atlas) {
        let Some((mut y0, mut y1)) = atlas.take_dirty() else { return };
        if self.texture.width() != atlas.width || self.texture.height() != atlas.height {
            let generation = self.generation + 1;
            *self = AtlasTexture::new(&gpu.device, atlas.width, atlas.height, self.texture.format());
            self.generation = generation;
            (y0, y1) = (0, atlas.height);
        }
        let row = atlas.width * atlas.bpp;
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y: y0, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &atlas.data[(y0 * row) as usize..(y1 * row) as usize],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(y1 - y0) },
            wgpu::Extent3d { width: atlas.width, height: y1 - y0, depth_or_array_layers: 1 },
        );
    }
}

#[cfg(test)]
mod tests {
    use crate::background::{Background, Transition};
    use crate::color::Color;
    use crate::testing::Harness;

    #[test]
    fn a_buffer_keeps_all_that_was_written() {
        use super::{GrowBuffer, make_buffer};
        use wgpu::BufferUsages;
        let gpu = crate::testing::shared_gpu();
        let _turn = crate::testing::turn();
        // An index buffer takes 4 bytes more than its size, so that they do not all start at a
        // multiple of 16 in the memory of the card.
        let mut all: Vec<_> = (0..8).map(|_| GrowBuffer::new(&gpu.device, 4096, BufferUsages::INDEX | BufferUsages::COPY_SRC)).collect();
        for n in [100, 5556, 5552, 9000] {
            let data: Vec<u32> = (1..=n).collect();
            for (i, b) in all.iter_mut().enumerate() {
                b.write(&gpu, &data, &[]);
                // Copying all of it uses all of it, as binding it does.
                let size = b.buffer.size();
                let copy = make_buffer(&gpu.device, size, BufferUsages::COPY_DST | BufferUsages::MAP_READ);
                let mut enc = gpu.device.create_command_encoder(&Default::default());
                enc.copy_buffer_to_buffer(&b.buffer, 0, &copy, 0, size);
                gpu.queue.submit([enc.finish()]);
                copy.map_async(wgpu::MapMode::Read, .., |r| r.expect("a copy that can be read"));
                gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the card is done");
                let bytes = copy.get_mapped_range(..).expect("a mapped copy");
                let got: Vec<u32> = bytes.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().expect("four bytes"))).collect();
                assert!(got[..data.len()] == data[..], "buffer {i} with {n} numbers: wrong from {:?}", (0..data.len()).find(|k| got[*k] != data[*k]));
            }
        }
    }

    #[test]
    fn an_old_wallpaper_leaves_the_graphics_card() {
        let mut t = Harness::new(200.0, 100.0);
        let file = |n: &str| Background::file(format!("{}/assets/wallpapers/{n}", env!("CARGO_MANIFEST_DIR")));
        t.background(file("dunes.jpg"));
        t.step(1.0 / 60.0, &mut |_| ());
        t.draw();
        assert_eq!(t.pictures_on_card(), 1);
        t.background(file("petals.jpg"));
        t.step(1.0 / 60.0, &mut |_| ());
        t.draw();
        assert_eq!(t.pictures_on_card(), 1, "only the new one");
        t.ui.set_background_with(Background::color(Color::WHITE), Transition::Fade);
        t.step(1.0 / 60.0, &mut |_| ());
        t.draw();
        assert_eq!(t.pictures_on_card(), 1, "still fading");
        while t.animating {
            t.step(1.0 / 60.0, &mut |_| ());
        }
        t.draw();
        assert_eq!(t.pictures_on_card(), 0);
    }

    #[test]
    fn plain_surfaces_need_no_blurring() {
        use crate::prelude::*;
        for (m, blurs) in [(Material::LIQUID, true), (Material::FROSTED, true), (Material::CLEAN, false), (Color::hex(0x202226).into(), false)] {
            let mut t = Harness::new(420.0, 460.0);
            t.ui.set_material(m);
            let (mut on, mut open, mut v, mut i) = (true, true, 0.4, 0);
            for _ in 0..40 {
                t.step(1.0 / 60.0, &mut |ui| {
                    ui.panel(|ui| {
                        ui.primary_button("Main");
                        ui.switch("On", &mut on);
                        ui.checkbox("On", &mut on);
                        ui.slider("V", &mut v, 0.0..=1.0);
                        Segmented::new(["One", "Two"]).show(ui, &mut i);
                        BottomBar::new([(icons::HOME, "Home"), (icons::USER, "Me")]).show(ui, &mut i);
                        TimePicker::new().show(ui, &mut TimeOfDay::new(9, 30));
                    });
                    Dialog::new("Sure?").show(ui, &mut open, |ui| ui.button("Yes"));
                });
                t.draw();
            }
            assert_eq!(t.has_blurred(), blurs, "{m:?}");
        }
    }

    #[test]
    fn other_pictures_stay_for_some_seconds() {
        let mut t = Harness::new(200.0, 100.0);
        let image = crate::image_data::Image::from_rgba(8, 8, vec![200; 256]).unwrap();
        t.settle(&mut |ui| _ = ui.image(&image));
        t.draw();
        for (secs, left) in [(3.0, 1), (4.0, 0)] {
            t.step(secs, &mut |_| ());
            t.draw();
            assert_eq!(t.pictures_on_card(), left);
        }
    }
}
