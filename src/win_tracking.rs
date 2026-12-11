//! Upstream-only analysis from idle; owns AEGP resources, never PF pointers.
use crate::{
    core::{self, Pixel},
    presets::Preset,
    tracking::{Range, Tracker},
    win_nulls::Lease,
    win_progress::Progress,
};
use ae::{
    AsPtr,
    aegp::{self, suites},
    sys,
};
use after_effects as ae;
use std::{
    ffi::c_void,
    sync::atomic::{AtomicBool, Ordering},
};
fn error(e: ae::Error) -> String {
    format!("AE tracking: {e:?}")
}
fn seconds(t: ae::Time) -> Result<f64, String> {
    if t.scale == 0 {
        Err("AE returned an invalid time scale".into())
    } else {
        Ok(f64::from(t.value) / f64::from(t.scale))
    }
}
// Integer handles preserve Send; use/disposal occurs only on AE main thread.
struct Source {
    basic: usize,
    options: usize,
    effect: usize,
    streams: Vec<(usize, usize)>,
}
impl Drop for Source {
    fn drop(&mut self) {
        let _context = ae::PicaBasicSuite::from_sp_basic_suite_raw(self.basic as *const _);
        if let Ok(s) = Lease::<sys::AEGP_StreamSuite6>::new(
            self.basic as *const _,
            sys::kAEGPStreamSuite.as_ptr(),
            sys::kAEGPStreamSuiteVersion6 as i32,
        ) {
            unsafe {
                if let Some(dispose) = (*s.ptr).AEGP_DisposeStream {
                    for (_, h) in self.streams.drain(..) {
                        let _ = dispose(h as _);
                    }
                }
            }
        }
        if self.options != 0
            && let Ok(s) = suites::LayerRenderOptions::new()
        {
            let _ = s.dispose(self.options as sys::AEGP_LayerRenderOptionsH);
        }
        // Effect streams remain checked out from their originating EffectRef.
        // Dispose that parent only after all streams and render options.
        if self.effect != 0
            && let Ok(s) = suites::Effect::new()
        {
            let _ = s.dispose_effect(self.effect as sys::AEGP_EffectRefH);
        }
    }
}
struct Effect(sys::AEGP_EffectRefH);
impl Drop for Effect {
    fn drop(&mut self) {
        if let Ok(s) = suites::Effect::new() {
            let _ = s.dispose_effect(self.0);
        }
    }
}
pub(crate) struct ScanJob {
    source: Source,
    id: i32,
    preset: Preset,
    range: Range,
    comp: i32,
    layer: u32,
    project: usize,
    timestamp: sys::AEGP_TimeStamp,
    destination: Destination,
}
#[derive(Clone, Copy)]
pub(crate) enum Destination {
    Nulls,
    File,
}
pub(crate) enum Output {
    Script(String),
    File(crate::coordinate_export::Export),
}
pub(crate) fn capture(
    input: ae::InData,
    id: i32,
    preset: Preset,
    indices: [i32; 5],
    destination: Destination,
) -> Result<ScanJob, String> {
    preset.validate()?;
    let pf = suites::PFInterface::new().map_err(error)?;
    let ls = suites::Layer::new().map_err(error)?;
    let cs = suites::Comp::new().map_err(error)?;
    let items = suites::Item::new().map_err(error)?;
    let layer = pf.effect_layer(input.effect_ref()).map_err(error)?;
    let comp = ls.layer_parent_comp(layer).map_err(error)?;
    let item = cs.item_from_comp(comp).map_err(error)?;
    let dt = cs.comp_frame_duration(comp).map_err(error)?;
    let start = seconds(
        ls.layer_in_point(layer, aegp::TimeMode::CompTime)
            .map_err(error)?,
    )?;
    let end = start
        + seconds(
            ls.layer_duration(layer, aegp::TimeMode::CompTime)
                .map_err(error)?,
        )?;
    let (a, b) = if preset.settings.export.bake_range == 0 {
        let a = seconds(cs.comp_work_area_start(comp).map_err(error)?)?;
        let b = a + seconds(cs.comp_work_area_duration(comp).map_err(error)?)?;
        (start.max(a), end.min(b))
    } else {
        (start, end)
    };
    let range = Range::new(
        a.max(0.),
        b.min(seconds(items.item_duration(item).map_err(error)?)?),
        dt.value,
        dt.scale,
    )?;
    let effect = Effect(
        pf.new_effect_for_effect(input.effect_ref(), id)
            .map_err(error)?
            .as_ptr(),
    );
    let options = suites::LayerRenderOptions::new().map_err(error)?;
    let h = options
        .new_from_upstream_of_effect(effect.0, id)
        .map_err(error)?;
    let raw = h.as_ptr();
    std::mem::forget(h);
    let mut source = Source {
        basic: input.pica_basic_suite_ptr() as usize,
        options: raw as usize,
        effect: effect.0 as usize,
        streams: vec![],
    };
    std::mem::forget(effect); // Source owns the parent until all child streams are gone.
    options
        .set_world_type(raw, aegp::WorldType::F32)
        .map_err(error)?;
    options.set_downsample_factor(raw, 1, 1).map_err(error)?;
    options.set_time_step(raw, dt).map_err(error)?;
    options
        .set_matte_mode(raw, aegp::MatteMode::PremulBlack)
        .map_err(error)?;
    let streams = suites::Stream::new().map_err(error)?;
    for (key, index) in indices.into_iter().enumerate() {
        let h = streams
            .new_effect_stream_by_index(source.effect as sys::AEGP_EffectRefH, id, index)
            .map_err(error)?;
        let raw = h.as_ptr();
        std::mem::forget(h);
        source.streams.push((key, raw as usize));
    }
    Ok(ScanJob {
        destination,
        source,
        id,
        preset,
        range,
        comp: items.item_id(item).map_err(error)?,
        layer: ls.layer_id(layer).map_err(error)?,
        project: suites::Project::new()
            .map_err(error)?
            .project_by_index(0)
            .map_err(error)?
            .as_ptr() as usize,
        timestamp: suites::Render::new()
            .map_err(error)?
            .current_timestamp()
            .map_err(error)?,
    })
}
// Repeated native callback borrows a stable atomic; never reconstructs/frees a Box.
unsafe extern "C" fn cancel(p: *mut c_void, out: *mut sys::A_Boolean) -> sys::A_Err {
    unsafe {
        if let (Some(flag), Some(out)) = ((p as *const AtomicBool).as_ref(), out.as_mut()) {
            if windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x1b) < 0 {
                flag.store(true, Ordering::Relaxed);
            }
            *out = flag.load(Ordering::Relaxed) as _;
            0
        } else {
            1
        }
    }
}
impl ScanJob {
    fn resolve_item(&self) -> Result<aegp::ItemHandle, String> {
        let project = suites::Project::new()
            .map_err(error)?
            .project_by_index(0)
            .map_err(error)?;
        if project.as_ptr() as usize != self.project {
            return Err("The source project changed; tracking was cancelled".into());
        }
        let items = suites::Item::new().map_err(error)?;
        let mut item = Some(items.first_proj_item(&project).map_err(error)?);
        while let Some(v) = item {
            if items.item_id(v).map_err(error)? == self.comp {
                let comp = suites::Comp::new()
                    .map_err(error)?
                    .comp_from_item(v)
                    .map_err(error)?
                    .ok_or("Source composition is unavailable")?;
                let layer = suites::Layer::new()
                    .map_err(error)?
                    .layer_from_layer_id(&comp, self.layer)
                    .map_err(error)?;
                if layer.as_ptr().is_null() {
                    return Err("Source layer is unavailable".into());
                }
                return Ok(v);
            }
            item = items.next_proj_item(&project, v).map_err(error)?;
        }
        Err("Source composition is no longer available".into())
    }
    fn unchanged(&self, item: &aegp::ItemHandle) -> Result<(), String> {
        let (_, tick, _) = self.range.stamp(0);
        let end = (self.range.end * f64::from(self.range.scale))
            .ceil()
            .min(f64::from(i32::MAX)) as i32;
        if suites::Render::new()
            .map_err(error)?
            .has_item_changed_since_timestamp(
                item,
                ae::Time {
                    value: tick,
                    scale: self.range.scale,
                },
                ae::Time {
                    value: end.saturating_sub(tick).max(1),
                    scale: self.range.scale,
                },
                &self.timestamp,
            )
            .map_err(error)?
        {
            return Err("The composition changed during analysis. No Nulls were created; run tracking again.".into());
        }
        Ok(())
    }
    pub fn run(mut self) -> Result<Option<Output>, String> {
        self.unchanged(&self.resolve_item()?)?;
        let progress = Progress::new(
            suites::Utility::new()
                .map_err(error)?
                .main_hwnd()
                .map_err(error)?
                .cast(),
        )?;
        let mut tracker = Tracker::new(self.preset.settings.export.clone())?;
        let mut pixels = vec![];
        let options = suites::LayerRenderOptions::new().map_err(error)?;
        let render = suites::Render::new().map_err(error)?;
        let worlds = suites::World::new().map_err(error)?;
        let streams = suites::Stream::new().map_err(error)?;
        let raw = Lease::<sys::AEGP_RenderSuite5>::new(
            self.source.basic as *const _,
            sys::kAEGPRenderSuite.as_ptr(),
            sys::kAEGPRenderSuiteVersion5 as i32,
        )?;
        let checkout = unsafe { (*raw.ptr).AEGP_RenderAndCheckoutLayerFrame }
            .ok_or("AE upstream render is unavailable")?;
        for n in 0..self.range.count {
            if !progress.update(n, self.range.count, tracker.track_count()) {
                return Ok(None);
            }
            let (frame, tick, time) = self.range.stamp(n);
            let stamp = ae::Time {
                value: tick,
                scale: self.range.scale,
            };
            for &(key, h) in &self.source.streams {
                let v = streams
                    .new_stream_value(
                        h as sys::AEGP_StreamRefH,
                        self.id,
                        aegp::TimeMode::CompTime,
                        stamp,
                        false,
                    )
                    .map_err(error)?;
                use aegp::StreamValue::*;
                match (key, v) {
                    (
                        0,
                        Color {
                            red, green, blue, ..
                        },
                    ) => self.preset.settings.key = [red as f32, green as f32, blue as f32, 1.],
                    (1, OneD(v)) if v.is_finite() => {
                        self.preset.settings.threshold = (v as f32).clamp(0., 100.)
                    }
                    (2, OneD(v)) if v.is_finite() => {
                        self.preset.settings.blur = (v as f32).clamp(0., 100.)
                    }
                    (3, OneD(v)) if v.is_finite() && (1. ..=6.).contains(&v) => {
                        self.preset.settings.quality = v.round() as usize - 1
                    }
                    (4, OneD(v)) if v.is_finite() => {
                        self.preset.settings.min_region_area = (v as f32).clamp(0., 1_000_000.)
                    }
                    _ => {
                        return Err(
                            "An animated detection parameter has an unsupported value".into()
                        );
                    }
                }
            }
            self.preset.settings.validate().map_err(|e| e.to_string())?;
            options
                .set_time(self.source.options as sys::AEGP_LayerRenderOptionsH, stamp)
                .map_err(error)?;
            let mut h = std::ptr::null_mut();
            let code = unsafe {
                checkout(
                    self.source.options as _,
                    Some(cancel),
                    std::sync::Arc::as_ptr(&progress.cancel) as sys::AEGP_CancelRefcon,
                    &mut h,
                )
            };
            let mut receipt = Receipt {
                render: &render,
                handle: h,
            };
            if !progress.pump() {
                return Ok(None);
            }
            if code != 0 {
                return Err(format!(
                    "AE could not render analysis frame {} ({code}); no Nulls were created",
                    n + 1
                ));
            }
            if h.is_null() {
                return Err("AE returned no upstream frame".into());
            }
            let detected: Result<Vec<core::Box2>, String> = (|| {
                let world = render.receipt_world(h).map_err(error)?;
                let mut w: sys::PF_EffectWorld = unsafe { std::mem::zeroed() };
                worlds
                    .fill_out_pf_effect_world(world, &mut w)
                    .map_err(error)?;
                let region = render.rendered_region(h).map_err(error)?;
                if w.width == 0 || w.height == 0 {
                    return Ok(vec![]);
                }
                copy_pixels(
                    &w,
                    worlds.world_type(world).map_err(error)?,
                    region,
                    &mut pixels,
                    &mut || progress.pump(),
                )?;
                let mut keep = || progress.pump();
                let mask = core::mask(
                    &pixels,
                    w.width as usize,
                    w.height as usize,
                    &self.preset.settings,
                    &mut keep,
                )
                .map_err(|e| e.to_string())?;
                let mut boxes = core::detect_min_area(
                    &mask,
                    w.width as usize,
                    w.height as usize,
                    self.preset.settings.quality,
                    self.preset.settings.min_region_area,
                    &mut keep,
                )
                .map_err(|e| e.to_string())?;
                for b in &mut boxes {
                    b.x0 += w.origin_x as f32;
                    b.x1 += w.origin_x as f32;
                    b.y0 += w.origin_y as f32;
                    b.y1 += w.origin_y as f32;
                }
                Ok(boxes)
            })();
            let checked = receipt.checkin();
            if progress.cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let boxes = detected?;
            checked?;
            tracker.push(frame, time, &boxes, &mut || progress.pump())?;
        }
        if !progress.update(self.range.count, self.range.count, tracker.track_count()) {
            return Ok(None);
        }
        self.unchanged(&self.resolve_item()?)?;
        let data = crate::tracking::export(tracker.finish(), &self.range, &self.preset.settings)?;
        if data.regions.is_empty() {
            return Err(
                "No objects met the detection and minimum track length settings in this range"
                    .into(),
            );
        }
        if !progress.pump() {
            return Ok(None);
        }
        self.unchanged(&self.resolve_item()?)?;
        // Native analysis resources drop before the caller executes the script.
        Ok(Some(match self.destination {
            Destination::File => Output::File(data),
            Destination::Nulls => {
                let script = crate::coordinate_export::jsx_for_layer(&data, self.comp, self.layer)?;
                if script.len() > 128 * 1024 * 1024 {
                    return Err("Baked animation exceeds 128 MiB. Increase Keyframe Step or shorten the range.".into());
                }
                Output::Script(script)
            }
        }))
    }
}
struct Receipt<'a> {
    render: &'a suites::Render,
    handle: sys::AEGP_FrameReceiptH,
}
impl Receipt<'_> {
    fn checkin(&mut self) -> Result<(), String> {
        let h = std::mem::replace(&mut self.handle, std::ptr::null_mut());
        if h.is_null() {
            Ok(())
        } else {
            self.render.checkin_frame(h).map_err(error)
        }
    }
}
impl Drop for Receipt<'_> {
    fn drop(&mut self) {
        let _ = self.checkin();
    }
}
fn copy_pixels(
    w: &sys::PF_EffectWorld,
    kind: aegp::WorldType,
    r: ae::Rect,
    pixels: &mut Vec<Pixel>,
    keep: &mut impl FnMut() -> bool,
) -> Result<(), String> {
    let width = usize::try_from(w.width).map_err(|_| "Invalid upstream width")?;
    let height = usize::try_from(w.height).map_err(|_| "Invalid upstream height")?;
    let count = width
        .checked_mul(height)
        .filter(|n| *n > 0 && *n <= 32000000)
        .ok_or("Upstream frame exceeds 32 million pixels")?;
    let size = match kind {
        aegp::WorldType::U8 => 4,
        aegp::WorldType::U15 => 8,
        aegp::WorldType::F32 => 16,
        _ => return Err("Unsupported upstream pixel format".into()),
    };
    if r.left > r.right || r.top > r.bottom {
        return Err("Invalid upstream rendered region".into());
    }
    let l = r.left.max(0).min(w.width) as usize;
    let right = r.right.max(0).min(w.width) as usize;
    let top = r.top.max(0).min(w.height) as usize;
    let bottom = r.bottom.max(0).min(w.height) as usize;
    pixels
        .try_reserve(count.saturating_sub(pixels.len()))
        .map_err(|_| "Not enough memory for upstream frame")?;
    pixels.resize(count, [0.; 4]);
    if l != 0 || top != 0 || right != width || bottom != height {
        pixels.fill([0.; 4]);
    }
    if l >= right || top >= bottom {
        return Ok(());
    }
    let layout = crate::frame::checked_world_layout(
        w.width,
        w.height,
        w.rowbytes as isize,
        size as usize,
        w.data.is_null(),
    )
    .ok_or("Invalid upstream frame stride/data")?;
    let stride = layout.stride;
    match kind {
        aegp::WorldType::U8 => {
            const INV_255: f32 = 1.0 / 255.0;
            for y in top..bottom {
                if y % 32 == 0 && !keep() {
                    return Err("Cancelled".into());
                }
                let offset = crate::frame::row_byte_offset(y, stride)
                    .ok_or("Invalid upstream frame stride/data")?;
                let row = unsafe { w.data.cast::<u8>().offset(offset) };
                let dst = &mut pixels[y * width + l..y * width + right];
                for (i, out) in dst.iter_mut().enumerate() {
                    let p = unsafe {
                        std::ptr::read_unaligned(row.cast::<sys::PF_Pixel8>().add(l + i))
                    };
                    *out = [
                        p.red as f32 * INV_255,
                        p.green as f32 * INV_255,
                        p.blue as f32 * INV_255,
                        p.alpha as f32 * INV_255,
                    ];
                }
            }
        }
        aegp::WorldType::U15 => {
            const INV_32768: f32 = 1.0 / 32768.0;
            for y in top..bottom {
                if y % 32 == 0 && !keep() {
                    return Err("Cancelled".into());
                }
                let offset = crate::frame::row_byte_offset(y, stride)
                    .ok_or("Invalid upstream frame stride/data")?;
                let row = unsafe { w.data.cast::<u8>().offset(offset) };
                let dst = &mut pixels[y * width + l..y * width + right];
                for (i, out) in dst.iter_mut().enumerate() {
                    let p = unsafe {
                        std::ptr::read_unaligned(row.cast::<sys::PF_Pixel16>().add(l + i))
                    };
                    *out = [
                        p.red as f32 * INV_32768,
                        p.green as f32 * INV_32768,
                        p.blue as f32 * INV_32768,
                        p.alpha as f32 * INV_32768,
                    ];
                }
            }
        }
        _ => {
            for y in top..bottom {
                if y % 32 == 0 && !keep() {
                    return Err("Cancelled".into());
                }
                let offset = crate::frame::row_byte_offset(y, stride)
                    .ok_or("Invalid upstream frame stride/data")?;
                let row = unsafe { w.data.cast::<u8>().offset(offset) };
                let dst = &mut pixels[y * width + l..y * width + right];
                for (i, out) in dst.iter_mut().enumerate() {
                    let p = unsafe {
                        std::ptr::read_unaligned(row.cast::<sys::PF_PixelFloat>().add(l + i))
                    };
                    *out = [p.red, p.green, p.blue, p.alpha];
                }
            }
        }
    }
    Ok(())
}
