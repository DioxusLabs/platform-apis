//! Main-thread dispatch helpers for macOS and iOS, replacing Tauri's
//! `run_on_main_thread`.

use dispatch2::DispatchQueue;
use objc2::MainThreadMarker;

/// Whether the current thread is the main thread.
pub fn is_main_thread() -> bool {
    MainThreadMarker::new().is_some()
}

/// Run the given closure on the main thread, asynchronously.
///
/// If already on the main thread the closure runs immediately.
pub fn run_on_main<F: FnOnce() + Send + 'static>(f: F) {
    if is_main_thread() {
        f();
    } else {
        DispatchQueue::main().exec_async(f);
    }
}

/// Run the given closure on the main thread, blocking until it completes and
/// returning its result.
pub fn run_on_main_sync<F, R>(f: F) -> R
where
    F: FnOnce(MainThreadMarker) -> R + Send,
    R: Send,
{
    if let Some(mtm) = MainThreadMarker::new() {
        return f(mtm);
    }
    let mut result = None;
    DispatchQueue::main().exec_sync(|| {
        let mtm = MainThreadMarker::new().expect("main queue runs on the main thread");
        result = Some(f(mtm));
    });
    result.expect("main-thread closure did not run")
}
