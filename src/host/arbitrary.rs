//! Own the PF_ArbParamsExtra boundary. The 0.4.0 generic dispatch scans a C
//! string without the host byte limit and reads the wrong union arm on FLATTEN.
//! Each raw handle holds initialized bytes only and can be moved by AE.
use super::{Params, ae};
use crate::host_value::{FontData, HEADER, LIMIT, LabelData, TemplateData, Value};
use ae::{Error, suites::Handle as Suite, sys};
use std::marker::PhantomData;

type Handle = sys::PF_Handle;
const BAD: Error = Error::BadCallbackParameter;

struct Lock<'a> {
    suite: &'a Suite,
    handle: Handle,
    ptr: *mut u8,
}
impl<'a> Lock<'a> {
    fn new(suite: &'a Suite, handle: Handle) -> Result<Self, Error> {
        if handle.is_null() {
            return Err(BAD);
        }
        let ptr = suite.lock_handle(handle).cast::<u8>();
        if ptr.is_null() {
            return Err(Error::OutOfMemory);
        }
        Ok(Self { suite, handle, ptr })
    }
}
impl Drop for Lock<'_> {
    fn drop(&mut self) {
        self.suite.unlock_handle(self.handle);
    }
}

/// New handles stay owned until the host accepts the parameter or output slot.
/// Transfer only the handle, never forget the acquired suite.
pub(super) struct Pending<T> {
    suite: Suite,
    handle: Handle,
    marker: PhantomData<T>,
}
impl<T: Value> Pending<T> {
    pub(super) fn new(value: T) -> Result<Self, Error> {
        let bytes = value.envelope().ok_or(Error::InvalidParms)?;
        let suite = Suite::new()?;
        let handle = suite.new_handle(bytes.len() as _);
        if handle.is_null() {
            return Err(Error::OutOfMemory);
        }
        let pending = Self {
            suite,
            handle,
            marker: PhantomData,
        };
        {
            let lock = Lock::new(&pending.suite, handle)?;
            // SAFETY: fresh AE allocation of exactly bytes.len(), locked and
            // disjoint from the temporary encoded vector.
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), lock.ptr, bytes.len());
            }
        }
        Ok(pending)
    }
    fn take(&mut self) -> Handle {
        std::mem::replace(&mut self.handle, std::ptr::null_mut())
    }

    pub(super) fn apply(mut self, params: &mut ae::Parameters<Params>) -> Result<(), Error> {
        if params.raw_params().is_empty() {
            return Err(BAD);
        }
        let mut param = params.get_mut(T::PARAM)?;
        let raw = param.as_mut();
        if raw.param_type != sys::PF_Param_ARBITRARY_DATA {
            return Err(Error::InvalidParms);
        }
        // SAFETY: verified union discriminant and writable USER_CHANGED_PARAM.
        let arb = unsafe { &mut raw.u.arb_d };
        let old = std::mem::replace(&mut arb.value, self.take());
        let release = !old.is_null() && old != arb.dephault;
        param.set_value_changed();
        if release {
            self.suite.dispose_handle(old);
        }
        Ok(())
    }
}
impl<T> Drop for Pending<T> {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            self.suite.dispose_handle(self.handle);
        }
    }
}

pub(super) fn register<T: Value>(
    params: &mut ae::Parameters<Params>,
    name: &str,
) -> Result<(), Error> {
    let mut default = Pending::new(T::default())?;
    // AE creates each live value via COPY/NEW. No second default is needed.
    let def = ae::ArbitraryDef::from_owned(sys::PF_ArbitraryDef {
        id: T::id(),
        pad: 0,
        dephault: default.handle,
        value: std::ptr::null_mut(),
        refconPV: std::ptr::null_mut(),
    });
    params.add_with_flags(
        T::PARAM,
        name,
        def,
        ae::ParamFlag::CANNOT_TIME_VARY,
        ae::ParamUIFlags::INVISIBLE,
    )?;
    default.take();
    Ok(())
}

pub(super) fn get<T: Value>(params: &ae::Parameters<Params>) -> Result<T, Error> {
    let param = params.get(T::PARAM)?;
    let raw = param.as_ref();
    if raw.param_type != sys::PF_Param_ARBITRARY_DATA {
        return Err(Error::InvalidParms);
    }
    // SAFETY: the checkout guards the active arbitrary arm through the read.
    read(unsafe { raw.u.arb_d.value })
}

fn read<T: Value>(handle: Handle) -> Result<T, Error> {
    if handle.is_null() {
        return Err(BAD);
    }
    let suite = Suite::new()?;
    let size = suite.handle_size(handle) as usize;
    if size < HEADER {
        return Err(BAD);
    }
    let lock = Lock::new(&suite, handle)?;
    // SAFETY: native handle size covers the initialized byte header. Ignore
    // allocator padding. Never interpret host data as a Rust object.
    let header = unsafe { lock.ptr.cast::<[u8; HEADER]>().read_unaligned() };
    let n = T::payload_size(&header)
        .filter(|n| *n <= size - HEADER)
        .ok_or(BAD)?;
    let bytes = unsafe { std::slice::from_raw_parts(lock.ptr.add(HEADER), n) };
    T::unflatten(bytes).ok_or(Error::InternalStructDamaged)
}

// Only the command adapter constructs this wrapper. The SDK guarantees that
// the selector's active union arm and each non-null in/out pointer are valid
// for the supplied byte count, for this synchronous invocation only.
pub(super) fn dispatch(extra: ae::ArbParamsExtra) -> Result<(), Error> {
    let raw = extra.as_ref();
    match raw.id {
        id if id == LabelData::id() => respond::<LabelData>(raw),
        id if id == TemplateData::id() => respond::<TemplateData>(raw),
        id if id == FontData::id() => respond::<FontData>(raw),
        _ => Err(Error::InvalidIndex),
    }
}

fn respond<T: Value>(raw: &sys::PF_ArbParamsExtra) -> Result<(), Error> {
    let store = |dst: *mut Handle, value: T| -> Result<(), Error> {
        if dst.is_null() {
            return Err(BAD);
        }
        let mut new = Pending::new(value)?;
        // SAFETY: checked output slot, no reference to prior contents.
        unsafe {
            dst.write_unaligned(new.take());
        }
        Ok(())
    };
    let copy_out = |dst: *mut u8, capacity: u32, bytes: &[u8]| -> Result<(), Error> {
        if dst.is_null() || bytes.len() > capacity as usize {
            return Err(BAD);
        }
        // SAFETY: capacity validated, source is an independent owned Vec.
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
        }
        Ok(())
    };
    let decode = |ptr: *const u8, n: u32, parse: fn(&[u8]) -> Option<T>| {
        if ptr.is_null() || !(1..=LIMIT).contains(&(n as usize)) {
            return Err(BAD);
        }
        // SAFETY: bounded by AE's specific input length, no C-string scan.
        parse(unsafe { std::slice::from_raw_parts(ptr, n as usize) }).ok_or(Error::InvalidParms)
    };
    // SAFETY: select the corresponding SDK union member only after inspecting
    // which_function. All output slots are checked before writing.
    unsafe {
        match raw.which_function {
            sys::PF_Arbitrary_NEW_FUNC => store(raw.u.new_func_params.arbPH, T::default()),
            sys::PF_Arbitrary_DISPOSE_FUNC => {
                let h = raw.u.dispose_func_params.arbH;
                if !h.is_null() {
                    Suite::new()?.dispose_handle(h);
                }
                Ok(())
            }
            sys::PF_Arbitrary_COPY_FUNC => {
                let p = raw.u.copy_func_params;
                store(
                    p.dst_arbPH,
                    if p.src_arbH.is_null() {
                        T::default()
                    } else {
                        read(p.src_arbH)?
                    },
                )
            }
            sys::PF_Arbitrary_FLAT_SIZE_FUNC => {
                let p = raw.u.flat_size_func_params;
                if p.flat_data_sizePLu.is_null() {
                    return Err(BAD);
                }
                p.flat_data_sizePLu
                    .write_unaligned(read::<T>(p.arbH)?.flat().ok_or(BAD)?.len() as _);
                Ok(())
            }
            sys::PF_Arbitrary_FLATTEN_FUNC => {
                let p = raw.u.flatten_func_params;
                copy_out(
                    p.flat_dataPV.cast(),
                    p.buf_sizeLu,
                    &read::<T>(p.arbH)?.flat().ok_or(BAD)?,
                )
            }
            sys::PF_Arbitrary_UNFLATTEN_FUNC => {
                let p = raw.u.unflatten_func_params;
                store(
                    p.arbPH,
                    decode(p.flat_dataPV.cast(), p.buf_sizeLu, T::unflatten)?,
                )
            }
            sys::PF_Arbitrary_INTERP_FUNC => {
                let p = raw.u.interp_func_params;
                store(
                    p.interpPH,
                    read(if p.tF >= 1. {
                        p.right_arbH
                    } else {
                        p.left_arbH
                    })?,
                )
            }
            sys::PF_Arbitrary_COMPARE_FUNC => {
                use std::cmp::Ordering::*;
                let p = raw.u.compare_func_params;
                if p.compareP.is_null() {
                    return Err(BAD);
                }
                p.compareP
                    .write_unaligned(match read::<T>(p.a_arbH)?.cmp(&read(p.b_arbH)?) {
                        Equal => sys::PF_ArbCompare_EQUAL,
                        Less => sys::PF_ArbCompare_LESS,
                        Greater => sys::PF_ArbCompare_MORE,
                    });
                Ok(())
            }
            sys::PF_Arbitrary_PRINT_SIZE_FUNC => {
                let p = raw.u.print_size_func_params;
                if p.print_sizePLu.is_null() {
                    return Err(BAD);
                }
                p.print_sizePLu
                    .write_unaligned(read::<T>(p.arbH)?.print().ok_or(BAD)?.len() as _);
                Ok(())
            }
            sys::PF_Arbitrary_PRINT_FUNC => {
                let p = raw.u.print_func_params;
                let data = read::<T>(p.arbH)?.print().ok_or(BAD)?;
                if p.print_flags == sys::PF_ArbPrint_ABBREVIATED
                    && data.len() > p.print_sizeLu as usize
                {
                    return copy_out(p.print_bufferPC.cast(), p.print_sizeLu, &[0]);
                }
                copy_out(p.print_bufferPC.cast(), p.print_sizeLu, &data)
            }
            sys::PF_Arbitrary_SCAN_FUNC => {
                let p = raw.u.scan_func_params;
                store(p.arbPH, decode(p.bufPC.cast(), p.bytes_to_scanLu, T::scan)?)
            }
            _ => Err(Error::InvalidCallback),
        }
    }
}
