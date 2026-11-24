//! Linux: keep the web view away from the GPU driver (2026-11-23).
//!
//! The defect: the window froze and did not come back. The core dump of the web process showed
//! its main thread in a loop in the NVIDIA EGL library (driver 580, WebKitGTK 2.52, X11), and
//! its compositor thread in a wait for a lock of that library. The page code did not run.
//!
//! The repair: WebKitGTK paints and composites on the CPU. Then the web process makes no call
//! into the GPU driver. The page is HTML, SVG and text, so the CPU does this work with ease.
//!
//! The switches are environment variables of WebKitGTK. They must be set before the first web
//! view starts, because the web process gets the environment of the app.
//! - A variable that the operator set already keeps its value.
//! - `AGENT_TOWER_GPU=1` sets nothing: the web view uses the GPU as WebKitGTK decides.

/// The variable that gives the GPU back to the web view.
pub const KEEP_GPU: &str = "AGENT_TOWER_GPU";

/// The switches and their values.
const SWITCHES: [(&str, &str); 3] = [
    // No accelerated compositing: no GL context in the compositor.
    ("WEBKIT_DISABLE_COMPOSITING_MODE", "1"),
    // Skia paints on the CPU: no GL context for painting.
    ("WEBKIT_SKIA_ENABLE_CPU_RENDERING", "1"),
    // No DMA-BUF renderer: no GPU buffers between the web process and the window.
    ("WEBKIT_DISABLE_DMABUF_RENDERER", "1"),
];

/// The variables to set, given a reader of the environment. Pure, so a test needs no process
/// environment.
pub fn to_set(get: impl Fn(&str) -> Option<String>) -> Vec<(&'static str, &'static str)> {
    if !cfg!(target_os = "linux") {
        return Vec::new();
    }
    if get(KEEP_GPU).is_some_and(|value| !value.is_empty() && value != "0") {
        return Vec::new();
    }
    SWITCHES
        .into_iter()
        .filter(|(name, _)| get(name).is_none())
        .collect()
}

/// Set the switches in the environment of this process. Call it first in `run`, before any
/// other thread starts.
pub fn apply() {
    for (name, value) in to_set(|name| std::env::var(name).ok()) {
        // SAFETY: `run` calls this before it starts a thread, so no other thread reads or
        // writes the environment at this time.
        unsafe { std::env::set_var(name, value) };
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    fn names(env: &[(&str, &str)]) -> Vec<&'static str> {
        to_set(|name| {
            env.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
        .into_iter()
        .map(|(name, _)| name)
        .collect()
    }

    #[test]
    fn an_empty_environment_gets_all_the_switches() {
        assert_eq!(
            names(&[]),
            [
                "WEBKIT_DISABLE_COMPOSITING_MODE",
                "WEBKIT_SKIA_ENABLE_CPU_RENDERING",
                "WEBKIT_DISABLE_DMABUF_RENDERER"
            ]
        );
    }

    #[test]
    fn a_variable_of_the_operator_keeps_its_value() {
        assert_eq!(
            names(&[("WEBKIT_SKIA_ENABLE_CPU_RENDERING", "0")]),
            [
                "WEBKIT_DISABLE_COMPOSITING_MODE",
                "WEBKIT_DISABLE_DMABUF_RENDERER"
            ]
        );
    }

    #[test]
    fn keep_gpu_sets_nothing() {
        assert!(names(&[(KEEP_GPU, "1")]).is_empty());
        assert_eq!(names(&[(KEEP_GPU, "0")]).len(), 3);
        assert_eq!(names(&[(KEEP_GPU, "")]).len(), 3);
    }
}
