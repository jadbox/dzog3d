//! Optional CPU sampling for hot-function work. Linux only; on other targets
//! the guard is a no-op so the demo still builds.

/// A sampling profiler over the calling thread. Drop `finish` to write a
/// flamegraph SVG.
#[cfg(target_os = "linux")]
pub struct Profiler {
    guard: Option<pprof::ProfilerGuard<'static>>,
}

#[cfg(target_os = "linux")]
impl Profiler {
    pub fn start() -> Result<Self, String> {
        let guard = pprof::ProfilerGuardBuilder::default()
            .frequency(997)
            .blocklist(&["libc", "libgcc", "pthread", "vdso"])
            .build()
            .map_err(|error| format!("profiler: {error}"))?;
        Ok(Self { guard: Some(guard) })
    }

    /// Write the flamegraph and return its path.
    pub fn finish(mut self, path: &str) -> Result<String, String> {
        let guard = self.guard.take().ok_or("profiler already finished")?;
        let report = guard
            .report()
            .build()
            .map_err(|error| format!("profile report: {error}"))?;
        let file = std::fs::File::create(path).map_err(|error| format!("profile file: {error}"))?;
        report
            .flamegraph(file)
            .map_err(|error| format!("flamegraph: {error}"))?;
        Ok(path.to_string())
    }
}

#[cfg(not(target_os = "linux"))]
pub struct Profiler;

#[cfg(not(target_os = "linux"))]
impl Profiler {
    pub fn start() -> Result<Self, String> {
        Ok(Self)
    }

    pub fn finish(self, _path: &str) -> Result<String, String> {
        Ok(String::new())
    }
}

/// Per-phase line for the profile run.
pub fn report(phases: &[(&str, f64, usize)]) {
    for (name, total, count) in phases {
        if *count > 0 {
            println!(
                "profile {name}: {:.3} ms/frame over {count} frames",
                total / *count as f64
            );
        }
    }
}
