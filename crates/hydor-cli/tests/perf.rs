//! Time of the most common command. It only means something in release.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::time::{Duration, Instant};

use support::Sandbox;

const RESOURCES: usize = 200;
const LIMIT: Duration = Duration::from_millis(500);

#[test]
#[ignore = "it measures the release binary"]
fn perf_plan() {
    let sandbox = Sandbox::new();
    let body = "Texto de ejemplo.\n".repeat(100);
    for number in 0..RESOURCES {
        let (folder, end) = match number % 4 {
            0 => ("rules", ".md"),
            1 => ("commands", ".md"),
            2 => ("agents", ".md"),
            _ => ("skills", "/SKILL.md"),
        };
        let text = format!("---\ndescription: Recurso {number}\n---\n{body}");
        sandbox.write(&format!("pack/{folder}/r{number}{end}"), text);
    }
    let url = sandbox.repository("pack");
    sandbox.git("project", &["init", "--quiet"]);
    let source = format!("{{ git = \"{url}\", tag = \"v1\" }}");
    let manifest = support::MANIFEST.replace("{ path = \"../pack\" }", &source);
    sandbox.write("project/hydor.toml", manifest);
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    let mut times: Vec<Duration> = (0..11)
        .map(|_| {
            let start = Instant::now();
            assert_eq!(sandbox.run(&["plan", "--check"]).code, 0);
            start.elapsed()
        })
        .skip(1)
        .collect();
    times.sort();
    let median = times[times.len() / 2];
    eprintln!("mediana de `plan` con {RESOURCES} recursos: {median:?}");
    assert!(median < LIMIT, "{median:?} of {times:?}");
}
