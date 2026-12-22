//! Run P0 benchmark cases.

use std::path::PathBuf;

use rheo_bench::{Case, Report, run_case};

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rheo-bench: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args
        .first()
        .is_some_and(|arg| arg == "--help" || arg == "-h")
        || args.is_empty()
    {
        eprintln!(
            "usage: rheo-bench synthetic --out <dir> [--count 20]\n       rheo-bench run --cases <cases.json> [--out <report.json>]"
        );
        return Ok(());
    }
    if args.first().is_some_and(|arg| arg == "synthetic") {
        let mut dir = None;
        let mut count = 20usize;
        let mut index = 1;
        while index < args.len() {
            match args[index].as_str() {
                "--out" => {
                    dir = args.get(index + 1).map(PathBuf::from);
                    index += 2;
                }
                "--count" => {
                    count = args
                        .get(index + 1)
                        .ok_or("--count needs a value")?
                        .parse()
                        .map_err(|_| "--count must be an integer")?;
                    index += 2;
                }
                key => return Err(format!("unknown synthetic option {key}")),
            }
        }
        let dir = dir.ok_or("synthetic needs --out")?;
        let cases = rheo_bench::synthetic::write_suite(&dir, count)?;
        println!(
            "wrote {} synthetic scenes to {}",
            cases.len(),
            dir.display()
        );
        return Ok(());
    }
    if args.first().is_none_or(|arg| arg != "run") {
        return Err("unknown command; use rheo-bench synthetic|run".into());
    }
    let mut cases = None;
    let mut out = None;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--cases" => {
                cases = args.get(index + 1).map(PathBuf::from);
                index += 2;
            }
            "--out" => {
                out = args.get(index + 1).map(PathBuf::from);
                index += 2;
            }
            key => return Err(format!("unknown option {key}")),
        }
    }
    let cases = cases.ok_or("run needs --cases")?;
    let text =
        std::fs::read_to_string(&cases).map_err(|error| format!("{}: {error}", cases.display()))?;
    let cases: Vec<Case> =
        serde_json::from_str(&text).map_err(|error| format!("cases: {error}"))?;
    let mut results = Vec::new();
    for case in &cases {
        let result = run_case(case)?;
        println!(
            "{}: {} mean {:.3} px, shuffled {:.3} px => {}",
            result.name,
            match case.split {
                rheo_evidence::Split::Fit => "fit",
                rheo_evidence::Split::Holdout => "holdout",
            },
            result.true_stats.mean_px,
            result.shuffled_stats.mean_px,
            if result.passed { "PASS" } else { "FAIL" }
        );
        results.push(result);
    }
    let report = Report { cases: results };
    let json = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?;
    if let Some(path) = out {
        std::fs::write(&path, &json).map_err(|error| format!("{}: {error}", path.display()))?;
    } else {
        println!("{json}");
    }
    if report.passed() {
        Ok(())
    } else {
        Err("benchmark failed".into())
    }
}
