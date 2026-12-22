//! RheoPlay shell: load a procedural bundle, show a menu, render/record.
//!
//! All scene pixels come from `rheo-dzog-render`; Bevy is not in this path.

use std::path::PathBuf;
use std::process::ExitCode;

use dzog_play::play::{PlayOptions, run};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--sculpt-studio") {
        let out = args
            .get(1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("out/testing/sculpt_studio.png"));
        return match dzog_play::play::render_sculpt_studio(&out) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("dzog-play: {error}");
                ExitCode::FAILURE
            }
        };
    }
    match parse(&args).and_then(|options| run(&options)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("dzog-play: {error}");
            ExitCode::FAILURE
        }
    }
}

fn parse(args: &[String]) -> Result<PlayOptions, String> {
    let mut options = PlayOptions::default();
    let mut index = 0;
    while index < args.len() {
        match (args[index].as_str(), args.get(index + 1).cloned()) {
            ("--bundle", Some(value)) => options.bundle = PathBuf::from(value),
            ("--plan", Some(value)) => options.plan = Some(PathBuf::from(value)),
            ("--export-plan", Some(value)) => options.export_plan = Some(PathBuf::from(value)),
            ("--play", _) => {
                options.play = true;
                index += 1;
                continue;
            }
            ("--frames", Some(value)) => {
                options.frames = value.parse().map_err(|_| "--frames must be an integer")?
            }
            ("--width", Some(value)) => {
                options.width = value.parse().map_err(|_| "--width must be an integer")?
            }
            ("--height", Some(value)) => {
                options.height = value.parse().map_err(|_| "--height must be an integer")?
            }
            // Area sampling: render `N x` and box-filter to the recorded size.
            // Detail the pixel cannot resolve is averaged, not aliased, so a
            // moving shot keeps still surfaces still.
            ("--ssaa", Some(value)) => {
                options.ssaa = value
                    .parse::<u32>()
                    .map_err(|_| "--ssaa must be an integer")?
                    .clamp(1, 4)
            }
            ("--render-scale", Some(value)) => {
                options.render_scale = value.parse::<f32>()
                    .map_err(|_| "--render-scale must be a number")?
                    .clamp(0.25, 1.0)
            }
            ("--fps", Some(value)) => {
                options.fps = value.parse().map_err(|_| "--fps must be a number")?
            }
            ("--bundles", Some(value)) => options.bundles = Some(PathBuf::from(value)),
            ("--session", _) => {
                options.session = true;
                index += 1;
                continue;
            }
            ("--bot", _) => {
                options.session = true;
                options.bot = true;
                index += 1;
                continue;
            }
            ("--combat", _) => {
                options.session = true;
                options.combat = true;
                index += 1;
                continue;
            }
            ("--projectile", _) => {
                options.session = true;
                options.combat = true;
                options.projectile = true;
                index += 1;
                continue;
            }
            ("--analog", _) => {
                options.session = true;
                options.analog = true;
                index += 1;
                continue;
            }
            ("--first-person", _) => {
                options.session = true;
                options.first_person = true;
                index += 1;
                continue;
            }
            ("--walk", _) => {
                options.walk = true;
                options.cli_config.walk.enabled = Some(true);
                index += 1;
                continue;
            }
            ("--extent", _) => {
                options.extent = true;
                index += 1;
                continue;
            }
            ("--mission", _) => {
                options.session = true;
                options.mission = true;
                index += 1;
                continue;
            }
            ("--no-temporal-clamp", _) => {
                options.temporal_clamp = false;
                index += 1;
                continue;
            }
            ("--temporal", Some(value)) => {
                options.temporal = value.parse().map_err(|_| "--temporal must be a number")?;
                index += 2;
                continue;
            }
            ("--palette", Some(value)) => {
                options.palette = Some(PathBuf::from(value));
                index += 2;
                continue;
            }
            ("--weapon", Some(value)) => {
                options.weapon = value.parse().unwrap_or(0);
                index += 2;
                continue;
            }
            ("--sky-emitter", _) => {
                options.sky_emitter = true;
                index += 1;
                continue;
            }
            ("--no-armor", _) => {
                options.no_armor = true;
                index += 1;
                continue;
            }
            ("--learned", _) => {
                options.session = true;
                options.learned = true;
                index += 1;
                continue;
            }
            ("--record", Some(value)) => options.record = Some(PathBuf::from(value)),
            ("--record-video", Some(value)) => options.record_video = Some(PathBuf::from(value)),
            ("--preview", Some(value)) => options.preview = Some(PathBuf::from(value)),
            ("--preview-samples", Some(value)) => {
                options.preview_samples = Some(
                    value
                        .parse::<u32>()
                        .map_err(|_| "--preview-samples must be an integer")?,
                );
            }
            ("--appearance-overlay", Some(value)) => {
                options.appearance_overlay = Some(PathBuf::from(value));
            }
            ("--studio", _) => {
                options.studio = true;
                index += 1;
                continue;
            }
            ("--studio-control", Some(value)) => {
                options.studio = true;
                let path = PathBuf::from(value);
                options.studio_control = Some(path.clone());
                options.cli_config.control.path = Some(path);
            }
            ("--manifest", Some(value)) => options.manifest = Some(PathBuf::from(value)),
            ("--trace", Some(value)) => options.trace = Some(PathBuf::from(value)),
            ("--pose", Some(value)) => options.pose = Some(PathBuf::from(value)),
            ("--poses", Some(value)) => options.poses = Some(PathBuf::from(value)),
            ("--params", Some(value)) => options.params = Some(PathBuf::from(value)),
            ("--window", _) => {
                options.window = true;
                options.play = true;
                index += 1;
                continue;
            }
            ("--menu", _) => {
                options.play = false;
                index += 1;
                continue;
            }
            (key, _) => return Err(format!("unknown option {key}")),
        }
        index += 2;
    }
    Ok(options)
}
