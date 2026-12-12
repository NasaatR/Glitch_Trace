use glitchtrace::deferred_action::{Jobs, SubmitError};
#[test]
fn click_only_enqueues_and_each_job_runs_once() {
    let mut jobs = Jobs::default();
    jobs.submit("create first".into()).unwrap();
    assert_eq!(
        jobs.submit("duplicate click".into()),
        Err(SubmitError::Busy)
    );
    assert_eq!(jobs.begin().as_deref(), Some("create first"));
    assert!(jobs.begin().is_none());
    assert_eq!(
        jobs.submit("nested callback".into()),
        Err(SubmitError::Busy)
    );
    jobs.finish();
    assert!(jobs.begin().is_none());
    jobs.submit("new explicit click".into()).unwrap();
    assert_eq!(jobs.begin().as_deref(), Some("new explicit click"));
    jobs.finish();
    assert!(jobs.begin().is_none());
}
#[test]
fn script_failure_consumes_the_job_without_automatic_retry() {
    let mut jobs = Jobs::default();
    jobs.submit("failing script".into()).unwrap();
    let _failed = jobs.begin().unwrap();
    jobs.finish();
    for _ in 0..100 {
        assert!(jobs.begin().is_none());
    }
    jobs.submit("explicit retry".into()).unwrap();
    assert!(jobs.begin().is_some());
}
#[test]
fn global_shutdown_discards_pending_and_prevents_future_execution() {
    let mut jobs = Jobs::default();
    jobs.submit("pending".into()).unwrap();
    jobs.stop();
    assert!(jobs.stopped());
    assert!(jobs.begin().is_none());
    assert_eq!(jobs.submit("later".into()), Err(SubmitError::Stopped));
}
#[test]
fn shutdown_during_callback_cannot_reenable_job_execution() {
    let mut jobs = Jobs::default();
    jobs.submit("running".into()).unwrap();
    assert!(jobs.begin().is_some());
    jobs.stop();
    jobs.finish();
    assert!(jobs.begin().is_none());
    assert_eq!(jobs.submit("later".into()), Err(SubmitError::Stopped));
}
#[test]
fn job_owns_text_and_rejects_invalid_or_unbounded_scripts() {
    let mut jobs = Jobs::default();
    for s in [String::new(), "bad\0script".into(), "x".repeat(4_000_001)] {
        assert_eq!(jobs.submit(s), Err(SubmitError::Invalid));
        assert!(jobs.begin().is_none());
    }
    let mut source = "owned".to_owned();
    jobs.submit(source.clone()).unwrap();
    source.clear();
    assert_eq!(jobs.begin().as_deref(), Some("owned"));
}

struct Memory {
    buffers: std::collections::HashMap<usize, Vec<u8>>,
    log: std::cell::RefCell<Vec<(&'static str, usize)>>,
    fail: bool,
}
impl glitchtrace::deferred_action::ResultMemory for Memory {
    fn len(&self, h: usize) -> Result<usize, String> {
        self.log.borrow_mut().push(("len", h));
        Ok(self.buffers.get(&h).unwrap().len())
    }
    fn copy_locked(&self, h: usize, _: usize) -> Result<Vec<u8>, String> {
        self.log.borrow_mut().push(("copy_owned_while_locked", h));
        if self.fail {
            Err("Injected lock/read failure".into())
        } else {
            Ok(self.buffers.get(&h).unwrap().clone())
        }
    }
    fn free(&self, h: usize) {
        self.log.borrow_mut().push(("free", h));
    }
}
fn memory(result: &[u8], error: &[u8]) -> Memory {
    Memory {
        buffers: [(1, result.to_vec()), (2, error.to_vec())].into(),
        log: Default::default(),
        fail: false,
    }
}
#[test]
fn script_result_copies_owned_bytes_and_never_locks_an_empty_error_buffer() {
    let m = memory(b"Created 9 GlitchTrace Nulls.\0", b"");
    assert_eq!(
        glitchtrace::deferred_action::collect_results(&m, 0, 1, 2).unwrap(),
        "Created 9 GlitchTrace Nulls."
    );
    let log = m.log.borrow();
    assert!(log.contains(&("copy_owned_while_locked", 1)));
    assert!(!log.contains(&("copy_owned_while_locked", 2)));
    assert_eq!(log.iter().filter(|(op, _)| *op == "free").count(), 2);
}
#[test]
fn script_result_allows_null_error_and_frees_every_buffer_on_failure() {
    let m = memory(b"Created 9\0", b"");
    assert!(glitchtrace::deferred_action::collect_results(&m, 0, 1, 0).is_ok());
    assert!(!m.log.borrow().iter().any(|(_, h)| *h == 0));
    let mut m = memory(b"Created 9", b"");
    m.fail = true;
    assert!(glitchtrace::deferred_action::collect_results(&m, 0, 1, 2).is_err());
    assert_eq!(
        m.log
            .borrow()
            .iter()
            .filter(|(op, _)| *op == "free")
            .count(),
        2
    );
}
#[test]
fn native_script_error_takes_priority_and_consumed_job_is_not_retried() {
    let m = memory(b"Created 9", b"Import stopped; created layers removed.\0");
    assert_eq!(
        glitchtrace::deferred_action::collect_results(&m, 4, 1, 2).unwrap_err(),
        "Import stopped; created layers removed."
    );
    assert_eq!(
        m.log
            .borrow()
            .iter()
            .filter(|(op, _)| *op == "free")
            .count(),
        2
    );
}
#[test]
fn malformed_or_shared_script_handles_are_bounded_and_disposed_once() {
    let m = memory(&vec![b'x'; 65537], b"");
    assert!(glitchtrace::deferred_action::collect_results(&m, 0, 1, 2).is_err());
    assert!(!m.log.borrow().contains(&("copy_owned_while_locked", 1)));
    let m = memory(b"\xff", b"");
    assert!(glitchtrace::deferred_action::collect_results(&m, 0, 1, 0).is_err());
    let m = memory(b"script error", b"");
    assert!(glitchtrace::deferred_action::collect_results(&m, 1, 1, 1).is_err());
    assert_eq!(
        m.log
            .borrow()
            .iter()
            .filter(|(op, _)| *op == "free")
            .count(),
        1
    );
}

#[test]
fn owned_resources_are_disposed_outside_queue_lock() {
    use std::sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicUsize, Ordering},
    };
    struct Resource {
        queue: Weak<Mutex<Jobs<Resource>>>,
        drops: Arc<AtomicUsize>,
    }
    impl Drop for Resource {
        fn drop(&mut self) {
            let q = self.queue.upgrade().unwrap();
            assert!(q.try_lock().is_ok());
            self.drops.fetch_add(1, Ordering::SeqCst);
        }
    }
    let q = Arc::new(Mutex::new(Jobs::default()));
    let drops = Arc::new(AtomicUsize::new(0));
    let make = || Resource {
        queue: Arc::downgrade(&q),
        drops: Arc::clone(&drops),
    };
    assert!(q.lock().unwrap().offer(make()).is_ok());
    let rejected = { q.lock().unwrap().offer(make()) };
    assert!(matches!(&rejected, Err((SubmitError::Busy, _))));
    drop(rejected);
    let pending = { q.lock().unwrap().take_and_stop() };
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    drop(pending);
    assert_eq!(drops.load(Ordering::SeqCst), 2);
}

#[test]
fn unexpected_response_panic_still_disposes_each_distinct_handle_once() {
    use glitchtrace::deferred_action::collect_results;
    for (result, error, expected) in [(1, 3, 2), (3, 3, 1), (3, 0, 1)] {
        let m = memory(b"ok", b"");
        // Handle 3 is absent, simulating a panic in the test backend.
        let unwind = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            collect_results(&m, 0, result, error)
        }));
        assert!(unwind.is_err());
        assert_eq!(
            m.log
                .borrow()
                .iter()
                .filter(|(op, _)| *op == "free")
                .count(),
            expected
        );
    }
}

#[test]
fn unreadable_native_error_keeps_code_and_skips_reading_unused_success_result() {
    let mut m = memory(b"Created 9", b"failed");
    m.fail = true;
    let message = glitchtrace::deferred_action::collect_results(&m, 72, 1, 2).unwrap_err();
    assert!(message.contains("72") && message.contains("Injected"));
    assert!(!m.log.borrow().contains(&("len", 1)));
}
