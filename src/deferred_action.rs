//! Owned single-shot jobs; queue logic performs no host IO or disposal under a lock.
#[derive(Debug, PartialEq, Eq)]
pub enum SubmitError {
    Busy,
    Stopped,
    Invalid,
}
pub struct Jobs<T = String> {
    pending: Option<T>,
    running: bool,
    stopped: bool,
}
impl<T> Default for Jobs<T> {
    fn default() -> Self {
        Self {
            pending: None,
            running: false,
            stopped: false,
        }
    }
}
impl<T> Jobs<T> {
    pub fn offer(&mut self, value: T) -> Result<(), (SubmitError, T)> {
        if self.stopped {
            return Err((SubmitError::Stopped, value));
        }
        if self.running || self.pending.is_some() {
            return Err((SubmitError::Busy, value));
        }
        self.pending = Some(value);
        Ok(())
    }
    pub fn begin(&mut self) -> Option<T> {
        if self.stopped || self.running {
            return None;
        }
        let value = self.pending.take()?;
        self.running = true;
        Some(value)
    }
    pub fn finish(&mut self) {
        self.running = false;
    }
    pub fn take_and_stop(&mut self) -> Option<T> {
        self.stopped = true;
        self.pending.take()
    }
    pub fn stopped(&self) -> bool {
        self.stopped
    }
}
impl Jobs<String> {
    pub fn submit(&mut self, script: String) -> Result<(), SubmitError> {
        if script.is_empty() || script.len() > 4_000_000 || script.contains('\0') {
            return Err(SubmitError::Invalid);
        }
        self.offer(script).map_err(|(error, _)| error)
    }
    pub fn stop(&mut self) {
        let _ = self.take_and_stop();
    }
}

/// Script response buffers are native byte handles, never Rust-owned `u8` values.
/// Implementations must return an owned copy before unlocking native memory.
pub trait ResultMemory {
    fn len(&self, handle: usize) -> Result<usize, String>;
    fn copy_locked(&self, handle: usize, len: usize) -> Result<Vec<u8>, String>;
    fn free(&self, handle: usize);
}
fn read(memory: &impl ResultMemory, handle: usize) -> Result<String, String> {
    if handle == 0 {
        return Ok(String::new());
    }
    let len = memory.len(handle)?;
    if len == 0 {
        return Ok(String::new());
    }
    if len > 65536 {
        return Err("AE returned an oversized script result".into());
    }
    String::from_utf8(memory.copy_locked(handle, len)?)
        .map(|s| s.trim_end_matches('\0').to_owned())
        .map_err(|_| "AE returned invalid UTF-8".into())
}
pub fn collect_results(
    memory: &impl ResultMemory,
    code: i32,
    result: usize,
    error: usize,
) -> Result<String, String> {
    // Script results can be absent, aliased or returned even on native
    // failure. Install the guard before attempting to lock either buffer.
    struct Handles<'a, M: ResultMemory>(&'a M, usize, usize);
    impl<M: ResultMemory> Drop for Handles<'_, M> {
        fn drop(&mut self) {
            if self.1 != 0 {
                self.0.free(self.1);
            }
            if self.2 != 0 && self.2 != self.1 {
                self.0.free(self.2);
            }
        }
    }
    let _handles = Handles(memory, result, error);
    let message = read(memory, error).map_err(|reason| {
        if code == 0 {
            reason
        } else {
            format!("AE script failed ({code}): {reason}")
        }
    })?;
    if code != 0 || !message.is_empty() {
        return Err(if message.is_empty() {
            format!("AE script failed ({code})")
        } else {
            message
        });
    }
    let value = read(memory, result)?;
    if !value.starts_with("Created ") {
        return Err(
            "AE did not confirm Null creation. Inspect the composition before retrying.".into(),
        );
    }
    Ok(value)
}
