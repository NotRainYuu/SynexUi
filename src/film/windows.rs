//! Videos, read by the decoders of Windows (Media Foundation) and, where possible, by the
//! graphics card.
//!
//! Its libraries are loaded when the first video is opened: programs without one do not pay for
//! them, and start on editions of Windows that do not have them.
#![allow(non_upper_case_globals)] // Names from the system's headers.

use super::{Decoder, EDGE, Format, Layout, Yuv, is_over, nothing};
use crate::background::Source;
use crate::geom::vec2;
use crate::image_data::ImageError;
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::sync::OnceLock;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::core::{GUID, HRESULT, Interface, PCSTR, PCWSTR, Type, s, w};

/// 100 nanoseconds, the unit of Windows.
const TICKS: f64 = 1e7;
const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

type Raw = *mut c_void;

/// The few functions that are needed.
struct Library {
    startup: unsafe extern "system" fn(u32, u32) -> HRESULT,
    attributes: unsafe extern "system" fn(*mut Raw, u32) -> HRESULT,
    media_type: unsafe extern "system" fn(*mut Raw) -> HRESULT,
    manager: unsafe extern "system" fn(*mut u32, *mut Raw) -> HRESULT,
    stream: unsafe extern "system" fn(Raw, *mut Raw) -> HRESULT,
    from_url: unsafe extern "system" fn(PCWSTR, Raw, *mut Raw) -> HRESULT,
    from_stream: unsafe extern "system" fn(Raw, Raw, *mut Raw) -> HRESULT,
    memory: unsafe extern "system" fn(*const u8, u32) -> Raw,
}

/// Look up a function by its name.
fn function(library: PCWSTR, name: PCSTR) -> Option<*const c_void> {
    unsafe {
        let l = LoadLibraryExW(library, None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        GetProcAddress(l, name).map(|f| f as *const c_void)
    }
}

impl Library {
    fn load() -> Option<Library> {
        let (plat, read) = (w!("mfplat.dll"), w!("mfreadwrite.dll"));
        // SAFETY: these are the types from the documentation of each function.
        unsafe {
            use std::mem::transmute as t;
            Some(Library {
                startup: t::<_, unsafe extern "system" fn(u32, u32) -> HRESULT>(function(plat, s!("MFStartup"))?),
                attributes: t::<_, unsafe extern "system" fn(*mut Raw, u32) -> HRESULT>(function(plat, s!("MFCreateAttributes"))?),
                media_type: t::<_, unsafe extern "system" fn(*mut Raw) -> HRESULT>(function(plat, s!("MFCreateMediaType"))?),
                manager: t::<_, unsafe extern "system" fn(*mut u32, *mut Raw) -> HRESULT>(function(plat, s!("MFCreateDXGIDeviceManager"))?),
                stream: t::<_, unsafe extern "system" fn(Raw, *mut Raw) -> HRESULT>(function(plat, s!("MFCreateMFByteStreamOnStream"))?),
                from_url: t::<_, unsafe extern "system" fn(PCWSTR, Raw, *mut Raw) -> HRESULT>(function(read, s!("MFCreateSourceReaderFromURL"))?),
                from_stream: t::<_, unsafe extern "system" fn(Raw, Raw, *mut Raw) -> HRESULT>(function(read, s!("MFCreateSourceReaderFromByteStream"))?),
                memory: t::<_, unsafe extern "system" fn(*const u8, u32) -> Raw>(function(w!("shlwapi.dll"), s!("SHCreateMemStream"))?),
            })
        }
    }
    fn get() -> Result<&'static Library, ImageError> {
        static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
        let l = LIBRARY.get_or_init(|| Library::load().filter(|l| unsafe { (l.startup)(MF_VERSION, MFSTARTUP_LITE) }.is_ok()));
        l.as_ref().ok_or_else(|| ImageError::Decode("this edition of Windows has no media features; they can be added in its settings".into()))
    }
}

/// Take what a function has made.
unsafe fn made<T: Interface>(f: impl FnOnce(*mut Raw) -> HRESULT) -> windows::core::Result<T> {
    let mut raw = std::ptr::null_mut();
    f(&mut raw).ok()?;
    unsafe { T::from_abi(raw) }
}

/// Windows' libraries for this thread, as long as something of them is used. False if they were
/// there already in another way, which is fine, but then they are not ours to close.
struct Com(bool);

impl Com {
    fn new() -> Com {
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

pub struct Video {
    reader: IMFSourceReader,
    source: Source,
    format: Format,
    /// Bytes from one row to the next, for buffers that do not know it themselves.
    pitch: u32,
    length: Option<f64>,
    /// How long a picture stays if it does not say so.
    usual: f64,
    /// The time of the first picture, which is not always 0.
    start: f64,
    /// The way out of the graphics card.
    bridge: Option<gpu::Bridge>,
    /// Decoded already, but not asked for yet.
    ready: Option<(f64, f64, Vec<u8>, Format)>,
    /// The last picture that was over before it was needed. After a gap in the file it still is.
    before: Option<(f64, IMFSample, Format, u32)>,
    /// The place it was sent to, if nothing was read from there yet.
    fresh: Option<f64>,
    /// Up to where it was read, and where the last trouble was.
    done: f64,
    trouble: Option<f64>,
    // Last, so that it goes last.
    _com: Option<Com>,
}

fn trouble(e: windows::core::Error) -> ImageError {
    ImageError::Decode(match e.code() {
        MF_E_UNSUPPORTED_BYTESTREAM_TYPE | MF_E_INVALIDSTREAMNUMBER | MF_E_INVALID_FILE_FORMAT => "this is no video that Windows knows".into(),
        MF_E_TOPO_CODEC_NOT_FOUND | MF_E_INVALIDMEDIATYPE | MF_E_UNSUPPORTED_FORMAT => {
            "Windows has no decoder for this video. H.264 always works; for HEVC and AV1 there are extensions in the Microsoft Store".into()
        }
        c => format!("the video cannot be read: {} ({:#010X})", e.message(), c.0),
    })
}

/// Two numbers in one attribute, such as width and height.
fn pair(t: &IMFMediaType, key: &GUID) -> Option<(u32, u32)> {
    let v = unsafe { t.GetUINT64(key) }.ok()?;
    Some(((v >> 32) as u32, v as u32))
}

impl Video {
    pub fn open(source: &Source) -> Result<Video, ImageError> {
        let com = Com::new();
        let mut video = Video::make(source)?;
        video._com = Some(com);
        Ok(video)
    }
    fn make(source: &Source) -> Result<Video, ImageError> {
        let l = Library::get()?;
        // Without the graphics card if that does not work.
        let hard = gpu::device(l).map_err(trouble).and_then(|m| Video::begin(l, source, Some(&m)));
        hard.or_else(|_| Video::begin(l, source, None))
    }

    /// Open the file and decode its first picture.
    fn begin(l: &Library, source: &Source, manager: Option<&IMFDXGIDeviceManager>) -> Result<Video, ImageError> {
        let (reader, format, pitch) = Video::read(l, source, manager).map_err(trouble)?;
        let length = unsafe { reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION) };
        let length = length.ok().and_then(|v| u64::try_from(&v).ok()).filter(|v| *v > 0).map(|v| v as f64 / TICKS);
        let rate = unsafe { reader.GetCurrentMediaType(VIDEO) }.ok().and_then(|t| pair(&t, &MF_MT_FRAME_RATE));
        let usual = rate.filter(|r| r.0 > 0 && r.1 > 0).map_or(1.0 / 30.0, |(n, d)| d as f64 / n as f64);
        let source = source.clone();
        let mut video =
            Video { reader, source, format, pitch, length, usual, start: 0.0, bridge: None, ready: None, before: None, fresh: None, done: 0.0, trouble: None, _com: None };
        let mut data = Vec::new();
        let (at, lasts) = video.pull(&mut data, 0.0)?.ok_or_else(nothing)?;
        (video.start, video.ready) = (at, Some((0.0, lasts, data, video.format)));
        Ok(video)
    }

    fn read(l: &Library, source: &Source, manager: Option<&IMFDXGIDeviceManager>) -> windows::core::Result<(IMFSourceReader, Format, u32)> {
        unsafe {
            let a: IMFAttributes = made(|p| (l.attributes)(p, 4))?;
            // For the rare formats that no decoder turns into NV12 itself.
            a.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
            if let Some(m) = manager {
                a.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, m)?;
                a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            }
            let reader: IMFSourceReader = match source {
                Source::Bytes(b) => {
                    let memory = windows::core::IUnknown::from_abi((l.memory)(b.as_ptr(), b.len() as u32))?;
                    let stream: IMFByteStream = made(|p| (l.stream)(memory.as_raw(), p))?;
                    made(|p| (l.from_stream)(stream.as_raw(), a.as_raw(), p))?
                }
                Source::File(path) => {
                    let path = std::path::absolute(path).unwrap_or_else(|_| path.clone());
                    let url: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
                    made(|p| (l.from_url)(PCWSTR(url.as_ptr()), a.as_raw(), p))?
                }
                _ => return Err(MF_E_UNSUPPORTED_BYTESTREAM_TYPE.into()),
            };
            reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            reader.SetStreamSelection(VIDEO, true)?;
            let t: IMFMediaType = made(|p| (l.media_type)(p))?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            reader.SetCurrentMediaType(VIDEO, None, &t)?;
            let (format, pitch) = format(&reader)?;
            Ok((reader, format, pitch))
        }
    }
}

/// What the pictures look like now, and the bytes from one row to the next.
fn format(reader: &IMFSourceReader) -> windows::core::Result<(Format, u32)> {
    let t = unsafe { reader.GetCurrentMediaType(VIDEO) }?;
    let native = unsafe { reader.GetNativeMediaType(VIDEO, 0) }.ok();
    let (w, h) = pair(&t, &MF_MT_FRAME_SIZE).filter(|s| s.0 > 0 && s.1 > 0).ok_or(MF_E_INVALIDMEDIATYPE)?;
    // Decoders work in blocks, so there may be more in memory than there is to see.
    let mut area = MFVideoArea::default();
    let bytes = unsafe { std::slice::from_raw_parts_mut((&raw mut area).cast::<u8>(), size_of::<MFVideoArea>()) };
    let known = unsafe { t.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, bytes, None) }.is_ok();
    let (left, top, vw, vh) = (area.OffsetX.value as i32, area.OffsetY.value as i32, area.Area.cx, area.Area.cy);
    let sane = known && left >= 0 && top >= 0 && vw > 0 && vh > 0 && left + vw <= w as i32 && top + vh <= h as i32;
    let (left, top, vw, vh) = if sane { (left as u32, top as u32, vw as u32, vh as u32) } else { (0, 0, w, h) };
    if vw.max(vh) > 8192 {
        return Err(MF_E_UNSUPPORTED_FORMAT.into());
    }
    let number = |key: &GUID| unsafe { t.GetUINT32(key) }.ok().or_else(|| unsafe { native.as_ref()?.GetUINT32(key) }.ok()).filter(|v| *v > 0);
    let full = number(&MF_MT_VIDEO_NOMINAL_RANGE).is_some_and(|r| r == MFNominalRange_0_255.0 as u32);
    let colors = match number(&MF_MT_YUV_MATRIX).map(|m| MFVideoTransferMatrix(m as i32)) {
        Some(MFVideoTransferMatrix_BT601 | MFVideoTransferMatrix_SMPTE240M) => Yuv::bt601(full),
        Some(MFVideoTransferMatrix_BT2020_10 | MFVideoTransferMatrix_BT2020_12) => Yuv::bt2020(full),
        Some(_) => Yuv::bt709(full),
        // What all players take for granted.
        None if vh >= 720 || vw >= 1280 => Yuv::bt709(full),
        None => Yuv::bt601(full),
    };
    let turns = number(&MF_MT_VIDEO_ROTATION).map_or(0, |r| r / 90 % 4);
    let wide = pair(&t, &MF_MT_PIXEL_ASPECT_RATIO).filter(|p| p.0 > 0 && p.1 > 0).map_or(1.0, |p| p.0 as f32 / p.1 as f32);
    let (sw, sh) = (vw as f32 * wide, vh as f32);
    let ((width, height), shown) = if turns % 2 == 1 { ((vh, vw), vec2(sh, sw)) } else { ((vw, vh), vec2(sw, sh)) };
    let pitch = unsafe { t.GetUINT32(&MF_MT_DEFAULT_STRIDE) }.ok().filter(|p| (w..=4 * w).contains(p)).unwrap_or(w);
    Ok((Format { width, height, shown, layout: Layout::Nv12 { stride: w, rows: h, left, top, colors, turns } }, pitch))
}

impl Decoder for Video {
    fn format(&self) -> Format {
        self.format
    }
    fn length(&self) -> Option<f64> {
        self.length
    }
    fn seek(&mut self, to: f64) -> Result<(), ImageError> {
        (self.done, self.fresh) = (to, Some(to));
        match self.go(to) {
            Err(_) if self.revive() => self.go(to),
            r => r,
        }
    }
    fn next(&mut self, data: &mut Vec<u8>, from: f64) -> Result<Option<(f64, f64)>, ImageError> {
        let mut found = self.pull(data, from);
        if found.is_err() && self.revive() {
            // Up to where it was before.
            let from = from.max(self.done);
            self.go(from)?;
            found = self.pull(data, from);
            while matches!(found, Ok(Some((at, lasts))) if is_over(at, lasts, from)) {
                found = self.pull(data, from);
            }
        }
        // The readers of some kinds of files go too far.
        if let Some(to) = self.fresh.take() {
            for back in [2.0, 10.0] {
                if !matches!(found, Ok(Some((at, _))) if at > to + EDGE) {
                    break;
                }
                if back < to {
                    self.go(to - back)?;
                } else if !self.reopen() {
                    break;
                }
                found = self.pull(data, from);
            }
        }
        if let Ok(Some((at, lasts))) = found {
            self.done = at + lasts;
        }
        found
    }
}

impl Video {
    fn go(&mut self, to: f64) -> Result<(), ImageError> {
        (self.ready, self.before) = (None, None);
        // Windows takes a place after the end for a mistake. What is there turns out while reading.
        let end = self.length.unwrap_or(f64::MAX);
        let at = PROPVARIANT::from(((to.max(0.0) + self.start).min(end - 0.001).max(0.0) * TICKS) as i64);
        unsafe { self.reader.SetCurrentPosition(&GUID::zeroed(), &at) }.map_err(trouble)
    }

    /// Open the file again: when the driver of the graphics card is reset or replaced, whatever
    /// used it before is dead. Once for each place, because a damaged file fails there again.
    fn revive(&mut self) -> bool {
        if self.trouble.is_some_and(|t| (t - self.done).abs() < EDGE) {
            return false;
        }
        self.trouble = Some(self.done);
        log::info!("the video is opened again at {:.2} seconds", self.done);
        self.reopen()
    }
    /// Start from the beginning with another reader.
    fn reopen(&mut self) -> bool {
        let Ok(new) = Video::make(&self.source) else { return false };
        *self = Video { done: self.done, trouble: self.trouble, _com: self._com.take(), ..new };
        true
    }

    /// The next picture. It is only copied if it is not over at `from`.
    fn pull(&mut self, data: &mut Vec<u8>, from: f64) -> Result<Option<(f64, f64)>, ImageError> {
        if let Some((at, lasts, pixels, format)) = self.ready.take() {
            (*data, self.format) = (pixels, format);
            return Ok(Some((at, lasts)));
        }
        loop {
            let (mut flags, mut at, mut sample) = (0u32, 0i64, None);
            unsafe { self.reader.ReadSample(VIDEO, 0, None, Some(&mut flags), Some(&mut at), Some(&mut sample)) }.map_err(trouble)?;
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                (self.format, self.pitch) = format(&self.reader).map_err(trouble)?;
            }
            if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32 != 0 {
                return Ok(None);
            }
            let Some(sample) = sample else { continue };
            let lasts = unsafe { sample.GetSampleDuration() }.ok().filter(|d| *d > 0).map_or(self.usual, |d| d as f64 / TICKS).max(0.001);
            let at = (at as f64 / TICKS - self.start).max(0.0);
            if is_over(at, lasts, from) {
                self.before = Some((at, sample, self.format, self.pitch));
                return Ok(Some((at, lasts)));
            }
            if let Some((since, old, format, pitch)) = self.before.take()
                && at > from + EDGE
            {
                // Nothing begins there, so the picture before it stays, as in all players.
                let mut pixels = Vec::new();
                copy(&sample, &self.format, self.pitch, &mut self.bridge, &mut pixels).map_err(trouble)?;
                self.ready = Some((at, lasts, pixels, self.format));
                copy(&old, &format, pitch, &mut self.bridge, data).map_err(trouble)?;
                self.format = format;
                return Ok(Some((since, at - since)));
            }
            copy(&sample, &self.format, self.pitch, &mut self.bridge, data).map_err(trouble)?;
            return Ok(Some((at, lasts)));
        }
    }
}

/// Copy the pixels out of a sample, wherever they are.
fn copy(sample: &IMFSample, format: &Format, pitch: u32, bridge: &mut Option<gpu::Bridge>, data: &mut Vec<u8>) -> windows::core::Result<()> {
    let Layout::Nv12 { stride, rows: height, .. } = format.layout else { return Ok(()) };
    data.resize(format.bytes(), 0);
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer()?;
        if gpu::copy(&buffer, (stride, height), bridge, data).is_ok() {
            return Ok(());
        }
        // Pictures leave out what is between the rows by themselves, plain memory does not.
        let pitch = if buffer.cast::<IMF2DBuffer>().is_ok() { stride } else { pitch };
        let (mut from, mut len) = (std::ptr::null_mut(), 0u32);
        buffer.Lock(&mut from, None, Some(&mut len))?;
        let fits = rows(std::slice::from_raw_parts(from, len as usize), pitch as usize, stride as usize, data);
        buffer.Unlock()?;
        if fits { Ok(()) } else { Err(MF_E_BUFFERTOOSMALL.into()) }
    }
}

/// Copy rows of `row` bytes that are `pitch` bytes apart. False if there are not enough.
fn rows(from: &[u8], pitch: usize, row: usize, to: &mut [u8]) -> bool {
    if pitch == row {
        return from.get(..to.len()).map(|f| to.copy_from_slice(f)).is_some();
    }
    to.chunks_exact_mut(row).enumerate().all(|(i, to)| from.get(i * pitch..i * pitch + row).map(|f| to.copy_from_slice(f)).is_some())
}

/// A device with which the graphics card decodes.
mod gpu {
    use super::*;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_NV12, DXGI_SAMPLE_DESC};

    type Create = unsafe extern "system" fn(Raw, i32, Raw, u32, *const i32, u32, u32, *mut Raw, *mut i32, *mut Raw) -> HRESULT;

    /// Each video has its own. With one for all of them, what a closed video had needed stayed in
    /// the graphics memory for as long as another one was open: over 200 MB after a few in 4K.
    pub fn device(l: &Library) -> windows::core::Result<IMFDXGIDeviceManager> {
        let _one = crate::render::one_driver();
        let create = function(w!("d3d11.dll"), s!("D3D11CreateDevice")).ok_or(MF_E_NOT_FOUND)?;
        unsafe {
            // SAFETY: the type from the documentation.
            let create = std::mem::transmute::<*const c_void, Create>(create);
            let flags = (D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT).0;
            let (none, nowhere) = (std::ptr::null_mut(), std::ptr::null_mut());
            let device: ID3D11Device = made(|p| {
                create(none, D3D_DRIVER_TYPE_HARDWARE.0, none, flags, std::ptr::null(), 0, D3D11_SDK_VERSION, p, nowhere, std::ptr::null_mut())
            })?;
            // Windows uses it from several threads.
            _ = device.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
            let mut token = 0;
            let manager: IMFDXGIDeviceManager = made(|p| (l.manager)(&mut token, p))?;
            manager.ResetDevice(&device, token)?;
            Ok(manager)
        }
    }

    /// Pictures come out of the graphics card through here, one after the other. Windows would
    /// also bring them, but keep two more copies of each one that the decoder works with.
    pub struct Bridge {
        context: ID3D11DeviceContext,
        texture: ID3D11Texture2D,
        size: (u32, u32),
    }

    impl Bridge {
        fn new(device: &ID3D11Device, size: (u32, u32)) -> windows::core::Result<Bridge> {
            let looks = D3D11_TEXTURE2D_DESC {
                Width: size.0,
                Height: size.1,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_NV12,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            };
            let mut texture = None;
            unsafe { device.CreateTexture2D(&looks, None, Some(&mut texture)) }?;
            Ok(Bridge { context: unsafe { device.GetImmediateContext() }?, texture: texture.ok_or(MF_E_NOT_FOUND)?, size })
        }
    }

    /// Copy a picture of this size. An error if it is not on the graphics card, or not like that.
    pub fn copy(buffer: &IMFMediaBuffer, size: (u32, u32), bridge: &mut Option<Bridge>, data: &mut [u8]) -> windows::core::Result<()> {
        let buffer = buffer.cast::<IMFDXGIBuffer>()?;
        unsafe {
            let from: ID3D11Texture2D = made(|p| buffer.GetResource(&ID3D11Texture2D::IID, p).map_or_else(|e| e.code(), |()| HRESULT(0)))?;
            let mut looks = D3D11_TEXTURE2D_DESC::default();
            from.GetDesc(&mut looks);
            let (w, h) = size;
            // The colors have half the size, so the borders have to be even.
            if looks.Format != DXGI_FORMAT_NV12 || w > looks.Width || h > looks.Height || (w | h) % 2 == 1 {
                return Err(MF_E_UNSUPPORTED_FORMAT.into());
            }
            if bridge.as_ref().is_none_or(|b| b.size != size) {
                *bridge = Some(Bridge::new(&from.GetDevice()?, size)?);
            }
            let Some(Bridge { context, texture, .. }) = bridge else { return Err(MF_E_NOT_FOUND.into()) };
            let all = D3D11_BOX { right: w, bottom: h, back: 1, ..Default::default() };
            context.CopySubresourceRegion(&*texture, 0, 0, 0, 0, &from, buffer.GetSubresourceIndex()?, Some(&all));
            let mut there = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&*texture, 0, D3D11_MAP_READ, 0, Some(&mut there))?;
            // SAFETY: the brightness has `h` rows, the colors after them half as many.
            let pixels = std::slice::from_raw_parts(there.pData.cast::<u8>(), there.RowPitch as usize * (h + h / 2) as usize);
            let fits = rows(pixels, there.RowPitch as usize, w as usize, data);
            context.Unmap(&*texture, 0);
            if fits { Ok(()) } else { Err(MF_E_BUFFERTOOSMALL.into()) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::alone;
    use windows::Win32::System::Com::COINIT_APARTMENTTHREADED;

    fn three() -> Source {
        Source::Bytes(include_bytes!("../../tests/media/three.mp4").as_slice().into())
    }

    /// Something else on the thread may need them as well.
    #[test]
    fn the_libraries_are_only_closed_by_who_opened_them() {
        std::thread::spawn(|| unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap();
            drop(Com::new());
            // 1 says that they are still there.
            assert_eq!(CoInitializeEx(None, COINIT_APARTMENTTHREADED), HRESULT(1));
            CoUninitialize();
            CoUninitialize();
        })
        .join()
        .unwrap();
    }

    #[test]
    fn a_decoder_that_dies_is_replaced() {
        let _one = alone();
        let mut v = Video::open(&three()).unwrap();
        let mut data = Vec::new();
        let pictures: Vec<_> = std::iter::from_fn(|| v.next(&mut data, 0.0).unwrap().map(|p| (p, data.clone()))).collect();
        assert_eq!(pictures.len(), 12);
        let dies = |v: &Video| unsafe { v.reader.SetStreamSelection(VIDEO, false) }.unwrap();
        v.seek(0.0).unwrap();
        for (i, (place, picture)) in pictures.iter().enumerate() {
            if i % 4 == 2 {
                dies(&v);
            }
            assert_eq!(v.next(&mut data, 0.0).unwrap(), Some(*place), "picture {i}");
            assert!(data == *picture, "picture {i}");
        }
        assert_eq!(v.next(&mut data, 0.0).unwrap(), None);
        // The same trouble at the same place is that of the file.
        v.seek(0.5).unwrap();
        dies(&v);
        assert!(v.next(&mut data, 0.5).is_ok());
        v.done = 0.5;
        dies(&v);
        assert!(v.next(&mut data, 0.5).is_err());
    }

    /// Many videos begin with black, so their previews show something from later on.
    #[test]
    fn a_preview_is_not_the_first_picture() {
        let _one = alone();
        let source = Source::File(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/media/dark.mp4").into());
        let i = crate::film::still(&source, 32, 18).unwrap().unwrap();
        assert!(i.pixels()[0] > 240 && i.pixels()[1] < 15, "{:?}", &i.pixels()[..3]);
    }

    /// Transport streams have no list of their pictures.
    #[test]
    fn a_reader_that_goes_too_far() {
        let _one = alone();
        let source = Source::File(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/media/grows.ts").into());
        let mut v = Video::open(&source).unwrap();
        for to in [0.0, 0.3, 0.6, 0.0] {
            v.seek(to).unwrap();
            let mut last = None;
            while let Some((at, lasts)) = v.next(&mut Vec::new(), to).unwrap() {
                last = Some((at, v.format().width));
                if !is_over(at, lasts, to) {
                    break;
                }
            }
            let (at, width) = last.unwrap();
            assert!(at <= to + EDGE && to < at + 0.035, "{at} instead of {to}");
            assert_eq!(width, if to < 0.5 { 160 } else { 320 });
        }
    }

    #[test]
    fn what_is_over_is_not_copied() {
        let _one = alone();
        let mut v = Video::open(&three()).unwrap();
        let mut data = Vec::new();
        // The first one is there already.
        v.next(&mut data, 0.0).unwrap();
        data.clear();
        let from = 1.1;
        while let Some((at, lasts)) = v.next(&mut data, from).unwrap() {
            assert_eq!(data.is_empty(), is_over(at, lasts, from), "at {at}");
            if !data.is_empty() {
                return;
            }
        }
        panic!("there is no picture at {from}");
    }

    /// The short way out of the graphics card brings the same as the one of Windows.
    #[test]
    fn both_ways_bring_the_same_picture() {
        let _one = alone();
        let _com = Com::new();
        let l = Library::get().unwrap();
        for name in ["three.mp4", "bars601.mp4", "bars709.mp4", "sound.mp4"] {
            let source = Source::File(format!("{}/tests/media/{name}", env!("CARGO_MANIFEST_DIR")).into());
            // Without a graphics card that decodes there is only one way.
            let Ok(manager) = gpu::device(l) else { return };
            let Ok((reader, mut looks, _)) = Video::read(l, &source, Some(&manager)) else { return };
            let (mut bridge, mut n) = (None, 0);
            loop {
                let (mut flags, mut sample) = (0u32, None);
                unsafe { reader.ReadSample(VIDEO, 0, None, Some(&mut flags), None, Some(&mut sample)) }.unwrap();
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    break;
                }
                if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                    looks = format(&reader).unwrap().0;
                }
                let Layout::Nv12 { stride, rows, .. } = looks.layout else { panic!() };
                let Some(sample) = sample else { continue };
                let buffer = unsafe { sample.ConvertToContiguousBuffer() }.unwrap();
                let mut short = vec![7; looks.bytes()];
                if gpu::copy(&buffer, (stride, rows), &mut bridge, &mut short).is_err() {
                    assert!(buffer.cast::<IMFDXGIBuffer>().is_err(), "{name}: it was on the graphics card");
                    continue;
                }
                let (mut from, mut len, mut long) = (std::ptr::null_mut(), 0u32, vec![0; looks.bytes()]);
                unsafe {
                    buffer.Lock(&mut from, None, Some(&mut len)).unwrap();
                    long.copy_from_slice(&std::slice::from_raw_parts(from, len as usize)[..looks.bytes()]);
                    buffer.Unlock().unwrap();
                }
                assert!(short == long, "{name}: picture {n}");
                n += 1;
            }
            println!("{name}: {n} pictures");
        }
    }

    /// NV12 with something else at the end of each row.
    #[test]
    fn rows_that_are_longer_than_the_picture() {
        Library::get().unwrap();
        let _com = Com::new();
        let (w, h, pitch) = (48usize, 32usize, 64usize);
        let row = |y: usize| (0..w).map(move |x| (x * 3 + y * 5) as u8);
        let want: Vec<u8> = (0..h * 3 / 2).flat_map(row).collect();
        let padded: Vec<u8> = (0..h * 3 / 2).flat_map(|y| row(y).chain(std::iter::repeat_n(255, pitch - w))).collect();
        let colors = Yuv::bt709(false);
        let layout = Layout::Nv12 { stride: w as u32, rows: h as u32, left: 0, top: 0, colors, turns: 0 };
        let format = Format { width: w as u32, height: h as u32, shown: vec2(w as f32, h as f32), layout };
        let copied = |buffer: IMFMediaBuffer| unsafe {
            let sample = MFCreateSample().unwrap();
            sample.AddBuffer(&buffer).unwrap();
            let mut data = Vec::new();
            copy(&sample, &format, pitch as u32, &mut None, &mut data).map(|_| data)
        };
        let memory = |from: &[u8]| unsafe {
            let buffer = MFCreateMemoryBuffer(from.len() as u32).unwrap();
            let mut to = std::ptr::null_mut();
            buffer.Lock(&mut to, None, None).unwrap();
            std::ptr::copy_nonoverlapping(from.as_ptr(), to, from.len());
            buffer.Unlock().unwrap();
            buffer.SetCurrentLength(from.len() as u32).unwrap();
            buffer
        };
        assert!(copied(memory(&padded)).unwrap() == want);
        // Too short is a mistake, and not what happens to be behind it.
        assert!(copied(memory(&padded[..padded.len() / 2])).is_err());
        // Those that know their rows give them without the rest.
        let flat = unsafe {
            let buffer = MFCreate2DMediaBuffer(w as u32, h as u32, u32::from_le_bytes(*b"NV12"), false).unwrap();
            let flat: IMF2DBuffer = buffer.cast().unwrap();
            let (mut to, mut stride) = (std::ptr::null_mut(), 0);
            flat.Lock2D(&mut to, &mut stride).unwrap();
            for y in 0..h * 3 / 2 {
                std::ptr::copy_nonoverlapping(want[y * w..].as_ptr(), to.offset(y as isize * stride as isize), w);
            }
            flat.Unlock2D().unwrap();
            buffer
        };
        assert!(copied(flat).unwrap() == want);
    }
}
