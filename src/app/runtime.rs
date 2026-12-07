use std::sync::atomic::{AtomicBool, Ordering};

/// Global shutdown flag for signal handling.
static SHUTDOWN: AtomicBool = AtomicBool::new(false);

pub fn is_shutdown_requested() -> bool {
    SHUTDOWN.load(Ordering::Relaxed)
}

pub fn request_shutdown() {
    SHUTDOWN.store(true, Ordering::Relaxed);
}

pub fn setup_signal_handlers() {
    ctrlc::set_handler(|| {
        request_shutdown();
    })
    .expect("Failed to set signal handler");
}
