//! Bounded-memory, verified coordinate export. No AE calls or render-thread IO.
use crate::coordinate_export::{self, Export};
use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Copy)]
pub enum Format {
    Csv,
    Json,
    Jsx,
}

/// Returns false for cancellation. The destination is replaced only after the
/// pending file has been flushed and exactly compared to a second serialization.
pub fn save(
    path: &Path,
    format: Format,
    data: &Export,
    keep: &mut impl FnMut() -> bool,
) -> Result<bool, String> {
    write_verified(path, keep, |writer| match format {
        Format::Csv => coordinate_export::write_csv(data, writer).map_err(|e| e.to_string()),
        Format::Json => serde_json::to_writer_pretty(writer, data).map_err(|e| e.to_string()),
        Format::Jsx => coordinate_export::write_jsx(data, None, writer),
    })
}

struct CancelWriter<'a, W, F> {
    inner: W,
    keep: &'a mut F,
    cancelled: &'a mut bool,
    remaining: usize,
}
impl<W: Write, F: FnMut() -> bool> Write for CancelWriter<'_, W, F> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() >= self.remaining {
            if !(self.keep)() {
                *self.cancelled = true;
                // write_all retries Interrupted forever; cancellation is terminal.
                return Err(io::Error::other("Export cancelled"));
            }
            self.remaining = 65536;
        }
        self.remaining = self.remaining.saturating_sub(bytes.len());
        self.inner.write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
struct CompareWriter<R> {
    reader: R,
    buffer: Box<[u8; 65536]>,
}
impl<R: Read> Write for CompareWriter<R> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        for chunk in bytes.chunks(self.buffer.len()) {
            let actual = &mut self.buffer[..chunk.len()];
            self.reader.read_exact(actual)?;
            if actual != chunk {
                return Err(io::Error::other(
                    "Export verification failed; destination was not replaced",
                ));
            }
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn write_verified(
    path: &Path,
    keep: &mut impl FnMut() -> bool,
    encode: impl Fn(&mut dyn Write) -> Result<(), String>,
) -> Result<bool, String> {
    if !keep() {
        return Ok(false);
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let pending = parent.join(format!(
        ".GlitchTrace-export-{}-{stamp}-{}.pending",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&pending)
        .map_err(|e| format!("Create export: {e}"))?;
    let mut cancelled = false;
    let result = (|| {
        {
            let mut writer = CancelWriter {
                inner: BufWriter::with_capacity(65536, file),
                keep: &mut *keep,
                cancelled: &mut cancelled,
                remaining: 0,
            };
            encode(&mut writer)?;
            writer.flush().map_err(|e| format!("Flush export: {e}"))?;
            writer
                .inner
                .get_ref()
                .sync_all()
                .map_err(|e| format!("Sync export: {e}"))?;
        }
        {
            let file = File::open(&pending).map_err(|e| format!("Verify export: {e}"))?;
            let mut writer = CancelWriter {
                inner: CompareWriter {
                    reader: BufReader::with_capacity(65536, file),
                    buffer: Box::new([0; 65536]),
                },
                keep: &mut *keep,
                cancelled: &mut cancelled,
                remaining: 0,
            };
            encode(&mut writer)?;
            let mut extra = [0; 1];
            if writer
                .inner
                .reader
                .read(&mut extra)
                .map_err(|e| e.to_string())?
                != 0
            {
                return Err("Export verification found unexpected trailing bytes".into());
            }
        }
        if !keep() {
            cancelled = true;
            return Ok(false);
        }
        fs::rename(&pending, path).map_err(|e| format!("Replace export: {e}"))?;
        Ok(true)
    })();
    if !matches!(result, Ok(true)) {
        if let Err(cleanup) = fs::remove_file(&pending) {
            return Err(format!(
                "{}; pending export cleanup also failed: {cleanup}",
                result.err().unwrap_or_else(|| "Export cancelled".into())
            ));
        }
        if cancelled {
            return Ok(false);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[test]
    fn serializer_and_verification_errors_preserve_the_original_file() {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = (0..64)
            .find_map(|_| {
                let candidate = std::env::temp_dir().join(format!(
                    "GlitchTrace-verification-{}-{stamp}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match fs::create_dir(&candidate) {
                    Ok(()) => Some(candidate),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => None,
                    Err(e) => panic!("create temp dir {}: {e}", candidate.display()),
                }
            })
            .expect("exhausted unique temp directory attempts");
        let path = directory.join("export.csv");
        fs::write(&path, b"existing artist data").unwrap();
        let error = write_verified(&path, &mut || true, |writer| {
            writer.write_all(b"partial").unwrap();
            Err("Original encoder failure".into())
        })
        .unwrap_err();
        assert_eq!(error, "Original encoder failure");
        let calls = Cell::new(0);
        let error = write_verified(&path, &mut || true, |writer| {
            calls.set(calls.get() + 1);
            writer
                .write_all(if calls.get() == 1 { b"first" } else { b"other" })
                .map_err(|e| e.to_string())
        })
        .unwrap_err();
        assert!(error.contains("verification failed"));
        assert_eq!(fs::read(&path).unwrap(), b"existing artist data");
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
        fs::remove_dir_all(directory).unwrap();
    }
}
