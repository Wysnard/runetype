//! Exporting a replay as a video (desktop).
//!
//! Rune can render any app headless into a video, frame-exact on a virtual clock. So the app
//! exports a replay by running *itself* headless: it writes the result to a small job file,
//! starts a second copy of its own binary with `--video`, and that copy opens straight into
//! the replay (see [`job_from_env`]). The window stays responsive while the video renders,
//! and every effect in the video is the real one, not a re-implementation.
//!
//! It needs Rune's headless tooling in the binary (debug builds have it; release builds need
//! the `tooling` feature, which the published binaries are built with) and `ffmpeg` on PATH.

use runetype_core::{Record, SessionOptions, Settings};
use serde::{Deserialize, Serialize};

/// The environment variable that points a headless copy of the app at a job file.
pub const JOB_ENV: &str = "RUNETYPE_REPLAY_JOB";
/// Seconds the video runs before the first key and after the results return.
const LEAD_IN: f64 = 0.8;
const TAIL: f64 = 2.5;

/// What the headless copy needs to show the same replay the user is looking at.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    pub settings: Settings,
    pub record: Record,
    pub options: SessionOptions,
    /// Where the quote came from, so the results at the end of the video still say.
    #[serde(default)]
    pub source: Option<String>,
}

impl Job {
    /// How long the video should run: the lead-in, the test, and a look at the results.
    pub fn video_seconds(&self) -> f64 {
        LEAD_IN + self.record.result.duration + TAIL
    }

    /// `runetype-72wpm-time-30.mp4`: readable in a folder of them.
    pub fn file_name(&self) -> String {
        format!("runetype-{:.0}wpm-{}.mp4", self.record.result.wpm, self.record.result.mode.key())
    }
}

/// When the replay starts inside the video, in seconds on the headless clock.
pub fn lead_in() -> f64 {
    LEAD_IN
}

/// The job this process was started to render, if it is the headless copy.
pub fn job_from_env() -> Option<Job> {
    let path = std::env::var_os(JOB_ENV)?;
    let json = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&json).ok()
}

#[cfg(not(target_arch = "wasm32"))]
mod run {
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};

    use super::{JOB_ENV, Job};
    use crate::state::State;

    /// A video being rendered by a headless copy of the app.
    pub struct Export {
        child: Child,
        pub output: PathBuf,
        job_file: PathBuf,
    }

    /// Why this build or machine can't export, or `None` when it can.
    pub fn unavailable() -> Option<&'static str> {
        if rune::tooling::flags().is_empty() {
            return Some("this build has no headless renderer (it needs Rune's `tooling` feature)");
        }
        let ffmpeg = Command::new("ffmpeg").arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status();
        if !ffmpeg.is_ok_and(|status| status.success()) {
            return Some("ffmpeg was not found on PATH");
        }
        None
    }

    fn videos_dir() -> PathBuf {
        runetype_storage::data_dir().unwrap_or_else(std::env::temp_dir).join("replays")
    }

    /// Starts rendering the last result's replay to a video. Returns at once; [`poll`] reports
    /// the outcome.
    pub fn start(s: &mut State) {
        if s.export.is_some() {
            s.notify("A video is already being rendered");
            return;
        }
        let Some(outcome) = s.outcome.as_ref().filter(|o| !o.record.result.keystrokes.is_empty()) else { return };
        if let Some(reason) = unavailable() {
            s.notify(format!("Can't export a video: {reason}"));
            return;
        }
        let job =
            Job { settings: s.settings.clone(), record: outcome.record.clone(), options: outcome.options, source: outcome.source.clone() };
        let dir = videos_dir();
        let output = dir.join(job.file_name());
        let job_file = std::env::temp_dir().join(format!("runetype-replay-{}.json", job.record.id));
        let spawned = std::fs::create_dir_all(&dir)
            .and_then(|()| std::fs::write(&job_file, serde_json::to_string(&job).expect("a job is plain data")))
            .and_then(|()| std::env::current_exe())
            .and_then(|exe| {
                Command::new(exe)
                    .env(JOB_ENV, &job_file)
                    .arg("--video")
                    .arg(&output)
                    .args(["--fps", "60", "--scale", "2", "--size", "1100x720"])
                    .arg("--duration")
                    .arg(format!("{:.2}", job.video_seconds()))
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
            });
        match spawned {
            Ok(child) => {
                s.notify("Rendering the replay to a video…");
                s.export = Some(Export { child, output, job_file });
            }
            Err(error) => {
                let _ = std::fs::remove_file(&job_file);
                s.notify(format!("Could not start the video export: {error}"));
            }
        }
    }

    /// Checks on a running export. Returns the finished video's path when it has just been
    /// written, so the caller can reveal it.
    pub fn poll(s: &mut State) -> Option<PathBuf> {
        let export = s.export.as_mut()?;
        let status = match export.child.try_wait() {
            Ok(None) => return None,
            Ok(Some(status)) => Ok(status),
            Err(error) => Err(error),
        };
        let export = s.export.take()?;
        let _ = std::fs::remove_file(&export.job_file);
        match status {
            Ok(status) if status.success() && export.output.is_file() => {
                s.notify(format!("Replay saved to {}", export.output.display()));
                Some(export.output)
            }
            Ok(status) => {
                s.notify(format!("The video export failed ({status})"));
                None
            }
            Err(error) => {
                s.notify(format!("The video export failed: {error}"));
                None
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use run::{Export, poll, start, unavailable};

/// The browser has no process to spawn and no ffmpeg: there is nothing to export with.
#[cfg(target_arch = "wasm32")]
mod run {
    use crate::state::State;

    pub struct Export;

    pub fn unavailable() -> Option<&'static str> {
        Some("video export needs the desktop app")
    }

    pub fn start(s: &mut State) {
        s.notify("Video export needs the desktop app");
    }

    pub fn poll(_: &mut State) -> Option<std::path::PathBuf> {
        None
    }
}

#[cfg(target_arch = "wasm32")]
pub use run::{Export, poll, start, unavailable};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::{Typist, finish};
    use crate::state::State;

    fn job() -> Job {
        let mut s = State::ephemeral(4);
        s.update_settings(|x| x.set_mode(runetype_core::Mode::Words(10)));
        finish(&mut s, Typist::flawless(72.0));
        let outcome = s.outcome.unwrap();
        Job { settings: s.settings, record: outcome.record, options: outcome.options, source: None }
    }

    #[test]
    fn a_job_survives_its_file() {
        let job = job();
        let json = serde_json::to_string(&job).unwrap();
        let back: Job = serde_json::from_str(&json).unwrap();
        assert_eq!(back.record, job.record);
        assert_eq!(back.settings, job.settings);
        assert_eq!(back.options, job.options);
    }

    #[test]
    fn the_video_covers_the_test_with_room_either_side() {
        let job = job();
        let seconds = job.video_seconds();
        assert!(seconds > job.record.result.duration + 3.0 && seconds < job.record.result.duration + 4.0, "{seconds}");
        let name = job.file_name();
        assert!(name.starts_with("runetype-") && name.ends_with("wpm-words-10.mp4"), "{name}");
    }

    #[test]
    fn a_process_without_the_variable_is_not_an_export() {
        // Tests don't set it; the normal app must never mistake itself for the headless copy.
        assert!(std::env::var_os(JOB_ENV).is_none());
        assert!(job_from_env().is_none());
    }
}
