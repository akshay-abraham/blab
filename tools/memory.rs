// SPDX-License-Identifier: GPL-3.0-only
//! Standalone Linux sampler. Build: rustc -O tools/memory.rs -o /tmp/blab-memory
//! No target process arguments, environment, credentials, audio, or transcript are read.
//! Usage: blab-memory SECONDS OUTPUT.csv PID[,PID...] [CGROUP_PROCS_FILE]
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    io::{self, Write},
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Sample {
    rss: u64,
    pss: u64,
    private: u64,
    threads: u64,
    ticks: u64,
    start: u64,
    name: String,
}
fn number(line: &str) -> u64 {
    line.split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}
fn process(pid: u32) -> io::Result<Sample> {
    let mut sample = Sample::default();
    let stat = fs::read_to_string(format!("/proc/{pid}/stat"))?;
    let close = stat
        .rfind(')')
        .ok_or_else(|| io::Error::other("Invalid proc stat"))?;
    let fields: Vec<_> = stat[close + 1..].split_whitespace().collect();
    let field = |index| {
        fields
            .get(index)
            .and_then(|value: &&str| value.parse::<u64>().ok())
            .unwrap_or(0)
    };
    sample.ticks = field(11) + field(12);
    sample.start = field(19);
    sample.name = fs::read_to_string(format!("/proc/{pid}/comm"))?
        .trim()
        .replace([',', ';', '\n', '\r'], "_");
    for line in fs::read_to_string(format!("/proc/{pid}/smaps_rollup"))?.lines() {
        if line.starts_with("Rss:") {
            sample.rss = number(line);
        } else if line.starts_with("Pss:") {
            sample.pss = number(line);
        } else if line.starts_with("Private_Clean:") || line.starts_with("Private_Dirty:") {
            sample.private += number(line);
        }
    }
    for line in fs::read_to_string(format!("/proc/{pid}/status"))?.lines() {
        if line.starts_with("Threads:") {
            sample.threads = number(line);
        }
    }
    Ok(sample)
}
fn descendants(pid: u32, found: &mut BTreeSet<u32>) {
    if !found.insert(pid) {
        return;
    }
    if let Ok(tasks) = fs::read_dir(format!("/proc/{pid}/task")) {
        for task in tasks.flatten() {
            if let Ok(children) = fs::read_to_string(task.path().join("children")) {
                for child in children.split_whitespace().filter_map(|s| s.parse().ok()) {
                    descendants(child, found);
                }
            }
        }
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(3..=4).contains(&args.len()) {
        return Err(
            "Usage: blab-memory SECONDS OUTPUT.csv PID[,PID...] [CGROUP_PROCS_FILE]".into(),
        );
    }
    let seconds: u64 = args[0].parse()?;
    if !(1..=600).contains(&seconds) {
        return Err("Choose 1–600 seconds".into());
    }
    let roots: Vec<u32> = args[2]
        .split(',')
        .map(str::parse)
        .collect::<Result<_, _>>()?;
    let group = args.get(3).map(PathBuf::from);
    let mut output = fs::File::create(&args[1])?;
    writeln!(
        output,
        "elapsed_ms,processes,rss_kib,pss_kib,private_kib,threads,cpu_ticks,names"
    )?;
    let start = Instant::now();
    let mut ticks = HashMap::new();
    let mut total_ticks = 0;
    let mut peak_rss = 0;
    let mut peak_pss = 0;
    let mut samples = 0;
    while start.elapsed() < Duration::from_secs(seconds) {
        if samples > 0 && group.as_ref().is_some_and(|path| !path.exists()) {
            break;
        }
        let tick = Instant::now();
        let mut pids = BTreeSet::new();
        for root in &roots {
            descendants(*root, &mut pids);
        }
        if let Some(group) = &group
            && let Ok(ids) = fs::read_to_string(group)
        {
            pids.extend(ids.split_whitespace().filter_map(|s| s.parse::<u32>().ok()));
        }
        pids.remove(&std::process::id());
        let mut total = Sample::default();
        let mut names = Vec::new();
        for pid in pids {
            if let Ok(sample) = process(pid) {
                let prior = ticks
                    .insert((pid, sample.start), sample.ticks)
                    .unwrap_or(sample.ticks);
                total_ticks += sample.ticks.saturating_sub(prior);
                total.rss += sample.rss;
                total.pss += sample.pss;
                total.private += sample.private;
                total.threads += sample.threads;
                names.push(sample.name);
            }
        }
        peak_rss = peak_rss.max(total.rss);
        peak_pss = peak_pss.max(total.pss);
        samples += 1;
        writeln!(
            output,
            "{},{},{},{},{},{},{},{}",
            start.elapsed().as_millis(),
            names.len(),
            total.rss,
            total.pss,
            total.private,
            total.threads,
            total_ticks,
            names.join(";")
        )?;
        thread::sleep(Duration::from_millis(100).saturating_sub(tick.elapsed()));
    }
    output.sync_all()?;
    println!(
        "{samples} samples; peak RSS {peak_rss} KiB; peak PSS {peak_pss} KiB; {total_ticks} CPU ticks"
    );
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
