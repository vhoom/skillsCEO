use eframe::egui;
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::mpsc,
    thread,
    time::Instant,
};

/// 后台计算结束或中断后唤醒界面。`name` 为任务名，`context` 为窗口，`work` 生成一次结果。
pub(super) fn run<T: Send + 'static>(
    name: &'static str,
    context: &egui::Context,
    work: impl FnOnce() -> T + Send + 'static,
) -> mpsc::Receiver<T> {
    let (sender, receiver) = mpsc::channel();
    let repaint = context.clone();
    let started = thread::Builder::new().name(name.into()).spawn(move || {
        let start = Instant::now();
        log::debug!("{name} started");
        if let Ok(value) = catch_unwind(AssertUnwindSafe(work)) {
            let _ = sender.send(value);
            log::debug!("{name} completed in {} ms", start.elapsed().as_millis());
        }
        drop(sender);
        repaint.request_repaint();
    });
    if let Err(error) = started {
        log::error!("Could not start {name}: {error}");
        context.request_repaint();
    }
    receiver
}
