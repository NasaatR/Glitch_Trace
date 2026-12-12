//! AE Null creation from an AEGP idle hook, outside effect parameter callbacks.
//! Owns script bytes or native analysis resources; never borrowed PF data.
use crate::deferred_action::Jobs;
use ae::sys;
use after_effects as ae;
use std::{
    ffi::{CString, c_char},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex},
};
pub(crate) struct Lease<T> {
    basic: *const sys::SPBasicSuite,
    pub(crate) ptr: *const T,
    name: *const c_char,
    version: i32,
}
impl<T> Lease<T> {
    /// # Safety
    /// The caller supplies an application-owned SPBasicSuite valid through
    /// Drop and the SDK name and version for the precise table type T.
    pub(crate) unsafe fn new(
        basic: *const sys::SPBasicSuite,
        name: &'static [u8],
        version: i32,
    ) -> Result<Self, String> {
        unsafe {
            if std::ffi::CStr::from_bytes_with_nul(name).is_err() || !basic.is_aligned() {
                return Err("Invalid AE suite descriptor".into());
            }
            let name = name.as_ptr();
            let b = basic.as_ref().ok_or("AE suite context is unavailable")?;
            let mut ptr = std::ptr::null();
            let release = b.ReleaseSuite.ok_or("AE ReleaseSuite is unavailable")?;
            let call = b.AcquireSuite.ok_or("AE AcquireSuite is unavailable")?;
            let code = call(name.cast(), version, &mut ptr);
            if code != 0 {
                return Err(format!("AE suite acquisition failed ({code})"));
            }
            if ptr.is_null() || !ptr.cast::<T>().is_aligned() {
                release(name.cast(), version);
                return Err("Invalid AE suite pointer".into());
            }
            Ok(Self {
                basic,
                ptr: ptr.cast(),
                name: name.cast(),
                version,
            })
        }
    }
}
impl<T> Drop for Lease<T> {
    fn drop(&mut self) {
        unsafe {
            if let Some(b) = self.basic.as_ref()
                && let Some(release) = b.ReleaseSuite
            {
                release(self.name, self.version);
            }
        }
    }
}
/// Native hooks keep one Arc until application death. GlobalSetdown first stops it.
/// Basic suite pointer is application-owned, used only by main-thread callbacks.
enum Task {
    Script(String),
    Scan(Box<crate::win_tracking::ScanJob>),
}
pub(crate) struct Runner {
    basic: usize,
    id: i32,
    jobs: Mutex<Jobs<Task>>,
    status: Mutex<String>,
}
impl Runner {
    pub fn register(basic: *const sys::SPBasicSuite, id: i32) -> Result<Arc<Self>, String> {
        // Registered callbacks can outlive effect global data. Keep their code
        // mapped until process exit; the updater already requires AE to be closed.
        let mut module = std::ptr::null_mut();
        use windows_sys::Win32::System::LibraryLoader::{
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN,
            GetModuleHandleExW,
        };
        if unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                idle as *const () as *const u16,
                &mut module,
            )
        } == 0
        {
            return Err("Could not retain the native Null callback module".into());
        }
        let context = Arc::new(Self {
            basic: basic as usize,
            id,
            jobs: Mutex::new(Jobs::default()),
            status: Mutex::new("No Null creation requested".into()),
        });
        let suite = unsafe {
            // SAFETY: the live AE context owns the basic suite and the SDK
            // name/version below match the requested table for this scope.
            Lease::<sys::AEGP_RegisterSuite5>::new(
                basic,
                sys::kAEGPRegisterSuite,
                sys::kAEGPRegisterSuiteVersion5 as i32,
            )
        }?;
        let register = unsafe { (*suite.ptr).AEGP_RegisterIdleHook }
            .ok_or("AE idle registration is unavailable")?;
        let raw = Arc::into_raw(Arc::clone(&context));
        let result = unsafe { register(id, Some(idle), raw as *mut _) };
        if result != 0 {
            unsafe {
                drop(Arc::from_raw(raw));
            }
            return Err(format!("AE idle registration failed ({result})"));
        }
        // If death registration is unavailable, retain the tiny stopped context for
        // the application lifetime rather than leave AE a dangling idle refcon.
        unsafe {
            if let Some(death) = (*suite.ptr).AEGP_RegisterDeathHook {
                let _ = death(id, Some(shutdown), raw as *mut _);
            }
        }
        Ok(context)
    }
    pub fn plugin_id(&self) -> i32 {
        self.id
    }
    pub fn submit(&self, script: String) -> Result<(), String> {
        if script.is_empty() || script.len() > 4_000_000 || script.contains('\0') {
            return Err("Invalid Null script".into());
        }
        self.queue(Task::Script(script))
    }
    pub fn submit_scan(&self, job: crate::win_tracking::ScanJob) -> Result<(), String> {
        self.queue(Task::Scan(Box::new(job)))
    }
    fn queue(&self, task: Task) -> Result<(), String> {
        let result = {
            self.jobs
                .lock()
                .map_err(|_| "Null job lock unavailable")?
                .offer(task)
        };
        if let Err((e, task)) = result {
            drop(task);
            return Err(format!("Null creation was not queued: {e:?}"));
        }
        self.record("Tracking action queued; waiting for AE idle".into());
        if let Ok(_pica) = self.context()
            && let Ok(u) = ae::aegp::suites::Utility::new()
        {
            let _ = u.cause_idle_routines_to_be_called();
        }
        Ok(())
    }
    fn context(&self) -> Result<ae::PicaBasicSuite, String> {
        if self.basic == 0 {
            return Err("AE suite context is unavailable".into());
        }
        Ok(ae::PicaBasicSuite::from_sp_basic_suite_raw(
            self.basic as *const sys::SPBasicSuite,
        ))
    }
    fn record(&self, message: String) {
        if let Ok(mut status) = self.status.lock() {
            *status = message;
        }
    }
    pub fn status(&self) -> String {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| "Null action status unavailable".into())
    }
    pub fn stop(&self) {
        let pending = self
            .jobs
            .lock()
            .ok()
            .and_then(|mut jobs| jobs.take_and_stop());
        drop(pending);
    }
    fn run_idle(&self) -> Result<(), String> {
        let script = {
            let mut jobs = self.jobs.lock().map_err(|_| "Null job lock unavailable")?;
            jobs.begin()
        };
        let Some(script) = script else {
            return Ok(());
        };
        // No queue/global-effect lock is held across ExecuteScript, render or modal callbacks.
        let result = catch_unwind(AssertUnwindSafe(|| {
            let _pica = self.context()?;
            let output = match script {
                Task::Script(s) => Some(crate::win_tracking::Output::Script(s)),
                Task::Scan(job) => (*job).run()?,
            };
            if self.jobs.lock().map_err(|_| "Null job lock unavailable")?.stopped() {
                return Ok("Tracking cancelled during shutdown".into());
            }
            match output {
                Some(crate::win_tracking::Output::Script(s)) => execute(self.basic as *const _, self.id, &s),
                Some(crate::win_tracking::Output::File(data)) => {
                    let owner = ae::aegp::suites::Utility::new()
                        .map_err(|e| format!("Export owner: {e:?}"))?
                        .main_hwnd()
                        .map_err(|e| format!("Export owner: {e:?}"))?;
                    match crate::win_export::choose_animation_with_owner(owner.cast())? {
                        Some((path, format)) => {
                            let progress = crate::win_progress::Progress::new(owner.cast())?;
                            if !progress.saving(data.regions.len()) || !crate::coordinate_file::save(&path, format, &data, &mut ||progress.pump())? {
                                return Ok("Animation export cancelled; destination and layers unchanged".into());
                            }
                            let samples: usize = data.regions.iter().map(|r| r.samples.len()).sum();
                            Ok(format!("Saved tracked animation: {} tracks, {samples} samples. {}", data.regions.len(), path.display()))
                        }
                        None => Ok("Animation export cancelled; no file or layers created".into()),
                    }
                }
                None => Ok("Tracking cancelled; no file or layers created".into()),
            }
        })).unwrap_or_else(|_| Err("Tracking stopped after an internal error. Inspect the composition before retrying.".into()));
        if let Ok(mut jobs) = self.jobs.lock() {
            jobs.finish();
        }
        match result {
            Ok(message) => self.record(message),
            Err(message) => {
                self.record(format!("Tracking action error: {message}"));
                if let Ok(_pica) = self.context()
                    && let Ok(u) = ae::aegp::suites::Utility::new()
                {
                    let _ = u.report_info_unicode(self.id, &format!("GlitchTrace: {message}"));
                }
            }
        }
        Ok(())
    }
}
unsafe extern "C" fn idle(
    _: sys::AEGP_GlobalRefcon,
    refcon: sys::AEGP_IdleRefcon,
    _sleep: *mut sys::A_long,
) -> sys::A_Err {
    // Shared immutable context plus short-lived locks permits reentrant callbacks.
    let result = catch_unwind(AssertUnwindSafe(|| {
        if refcon.is_null() {
            return Err("Missing Null action context".into());
        }
        // A local strong reference also survives nested application shutdown.
        let ptr = refcon.cast::<Runner>() as *const Runner;
        let runner = unsafe {
            Arc::increment_strong_count(ptr);
            Arc::from_raw(ptr)
        };
        runner.run_idle()
    }));
    match result {
        Ok(Ok(())) => 0,
        _ => 1,
    }
}
unsafe extern "C" fn shutdown(
    _: sys::AEGP_GlobalRefcon,
    refcon: sys::AEGP_DeathRefcon,
) -> sys::A_Err {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !refcon.is_null() {
            let runner = unsafe { Arc::from_raw(refcon as *const Runner) };
            runner.stop();
        }
    }));
    0
}
struct ResponseMemory(ae::aegp::suites::Memory);
impl crate::deferred_action::ResultMemory for ResponseMemory {
    fn len(&self, handle: usize) -> Result<usize, String> {
        self.0
            .mem_handle_size(handle as _)
            .map_err(|e| format!("Read script result: {e:?}"))
    }
    fn copy_locked(&self, handle: usize, len: usize) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(len)
            .map_err(|_| "Cannot allocate script response")?;
        let ptr = self
            .0
            .lock_mem_handle(handle as _)
            .map_err(|e| format!("Lock script result: {e:?}"))?;
        let copy = if ptr.is_null() {
            Err("AE returned an empty script-result pointer".into())
        } else {
            // Copy at most the checked handle length and stop before any
            // unused allocator slack that follows the terminating NUL.
            for index in 0..len {
                let byte = unsafe { ptr.cast::<u8>().add(index).read() };
                if byte == 0 {
                    break;
                }
                bytes.push(byte);
            }
            Ok(bytes)
        };
        let unlock = self
            .0
            .unlock_mem_handle(handle as _)
            .map_err(|e| format!("Unlock script result: {e:?}"));
        copy.and_then(|bytes| unlock.map(|_| bytes))
    }
    fn free(&self, handle: usize) {
        let _ = self.0.free_mem_handle(handle as _);
    }
}
fn execute(basic: *const sys::SPBasicSuite, id: i32, script: &str) -> Result<String, String> {
    let utility = unsafe {
        // SAFETY: the live AE context owns the basic suite and the SDK
        // name/version below match the requested table for this scope.
        Lease::<sys::AEGP_UtilitySuite6>::new(
            basic,
            sys::kAEGPUtilitySuite,
            sys::kAEGPUtilitySuiteVersion6 as i32,
        )
    }?;
    let memory = ae::aegp::suites::Memory::new().map_err(|e| format!("AE result memory: {e:?}"))?;
    let script = CString::new(script).map_err(|_| "Invalid script text")?;
    let mut result = std::ptr::null_mut();
    let mut error = std::ptr::null_mut();
    let code = unsafe {
        (*utility.ptr)
            .AEGP_ExecuteScript
            .ok_or("AE scripting is unavailable")?(
            id, script.as_ptr(), 0, &mut result, &mut error
        )
    };
    // Copy while locked, allow absent/empty handles, free raw byte buffers without
    // the pinned binding's MemHandle<u8> destructor or borrowed unlocked slices.
    crate::deferred_action::collect_results(
        &ResponseMemory(memory),
        code,
        result as usize,
        error as usize,
    )
}
