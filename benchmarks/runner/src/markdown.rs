//! The Markdown report: the main tables of a run as a static page that code hosts such as
//! GitHub render.

use std::{
    fmt::{self, Write as _},
    path::Path,
};

use anyhow::{Context, Result};

use crate::{
    config::LatencyMode,
    results::{AppResult, AppStatus, Latency, Measurement, Results, Throughput, median},
    units,
};

/// Marks a measurement with failed requests.
const FAILED: &str = "ERR";
/// Marks a measurement that used more cores than the thread limit allows.
const OVER_LIMIT: &str = "LIMIT";

/// Writes the Markdown report for `results` to `path`.
pub fn write(results: &Results, path: &Path) -> Result<()> {
    std::fs::write(path, render(results))
        .with_context(|| format!("cannot write {}", path.display()))
}

/// Renders the Markdown report for `results`.
pub fn render(results: &Results) -> String {
    let mut report = Report {
        results,
        problems: problems(results),
        out: String::new(),
    };
    report.write().expect("writing to a String cannot fail");
    report.out
}

/// Builds the report section by section.
struct Report<'a> {
    results: &'a Results,
    /// One Markdown line per measurement or app that cannot be compared.
    problems: Vec<String>,
    out: String,
}

impl Report<'_> {
    fn write(&mut self) -> fmt::Result {
        self.header()?;
        self.throughput()?;
        self.latency()?;
        self.open_loop_latency()?;
        self.resources()?;
        self.payload()?;
        self.problems()?;
        self.scenarios()?;
        self.apps()?;
        self.setup()
    }

    /// The connection count used for single-value summaries.
    fn primary(&self) -> u32 {
        self.results
            .config
            .connections
            .first()
            .copied()
            .unwrap_or(0)
    }

    fn header(&mut self) -> fmt::Result {
        let results = self.results;
        let environment = &results.environment;
        writeln!(self.out, "# Web framework benchmark\n")?;
        write!(
            self.out,
            "Run with the {} profile, started {}",
            code(&results.config.profile),
            timestamp(&results.started_at)
        )?;
        if let Some(commit) = &environment.git_commit {
            write!(
                self.out,
                " at commit {}",
                code(commit.get(..12).unwrap_or(commit))
            )?;
            if environment.git_dirty == Some(true) {
                write!(self.out, " with uncommitted changes")?;
            }
        }
        writeln!(
            self.out,
            ". The machine is described under [Setup](#setup). Charts and every individual \
             measurement are in `report.html` next to this file, the raw data in \
             `results.json`. Compare numbers from the same run only.\n"
        )?;
        if results.interrupted {
            writeln!(
                self.out,
                "> [!WARNING]\n> The run was stopped before it finished, so some apps are \
                 incomplete or missing.\n"
            )?;
        }
        if !self.problems.is_empty() {
            writeln!(
                self.out,
                "> [!NOTE]\n> Some measurements cannot be compared. They are marked in the \
                 tables and explained under [Problems](#problems).\n"
            )?;
        }
        Ok(())
    }

    fn throughput(&mut self) -> fmt::Result {
        let results = self.results;
        let apps: Vec<&AppResult> = measured(results).collect();
        if apps.is_empty() {
            return Ok(());
        }
        let connections = &results.config.connections;
        writeln!(self.out, "## Requests per second\n")?;
        writeln!(
            self.out,
            "Successful requests per second of the median run. Higher is better; the best \
             value of each scenario is in bold. {} marks a measurement with failed requests, \
             {} one where the app used more cores than the thread limit allows.\n",
            code(FAILED),
            code(OVER_LIMIT)
        )?;
        for &count in connections {
            if connections.len() > 1 {
                writeln!(self.out, "### {count} connections\n")?;
            } else {
                writeln!(self.out, "At {count} connections.\n")?;
            }
            let mut table = Table::new(self.scenario_header(&["App", "Rendering"]), 2);
            let best: Vec<Option<&str>> = results
                .scenarios
                .iter()
                .map(|scenario| best_app(&apps, |app| comparable_rps(app, &scenario.id, count)))
                .collect();
            for app in &apps {
                let mut row = vec![escape(&app.name), app.rendering.to_string()];
                for (scenario, best) in results.scenarios.iter().zip(&best) {
                    row.push(measured_cell(app.throughput(&scenario.id, count), |m| {
                        let rps = units::count(m.rps);
                        if *best == Some(app.id.as_str()) {
                            format!("**{rps}**")
                        } else {
                            rps
                        }
                    }));
                }
                table.push(row);
            }
            table.write_to(&mut self.out)?;
        }
        Ok(())
    }

    fn latency(&mut self) -> fmt::Result {
        let results = self.results;
        let apps: Vec<&AppResult> = measured(results).collect();
        if apps.is_empty() {
            return Ok(());
        }
        let primary = self.primary();
        writeln!(self.out, "## Latency\n")?;
        writeln!(
            self.out,
            "p50 / p99 latency in milliseconds of the median run at {primary} connections. \
             Lower is better. Every connection sends its next request as soon as the previous \
             one is answered, so at full load these numbers mostly reflect queueing.\n"
        )?;
        let mut table = Table::new(self.scenario_header(&["App"]), 1);
        for app in &apps {
            let mut row = vec![escape(&app.name)];
            for scenario in &results.scenarios {
                row.push(measured_cell(app.throughput(&scenario.id, primary), |m| {
                    percentiles(&m.latency_ms)
                }));
            }
            table.push(row);
        }
        table.write_to(&mut self.out)
    }

    fn open_loop_latency(&mut self) -> fmt::Result {
        let results = self.results;
        let apps: Vec<&AppResult> = measured(results)
            .filter(|app| app.scenarios.iter().any(|s| s.latency.is_some()))
            .collect();
        if apps.is_empty() {
            return Ok(());
        }
        let config = &results.config.latency;
        let rate = match config.mode {
            LatencyMode::Relative => format!(
                "{:.0}% of the throughput each app reached in the same scenario",
                config.fraction * 100.0
            ),
            LatencyMode::Fixed => format!("{} requests per second", config.rate),
        };
        let overrides = if config.rates.is_empty() {
            ""
        } else {
            ", or the scenario's own rate where one is configured"
        };
        writeln!(self.out, "### Open-loop latency\n")?;
        writeln!(
            self.out,
            "p50 / p99 latency in milliseconds with requests sent at {rate}{overrides}, over \
             {} connections. Latency counts from when each request was scheduled. Lower is \
             better. \"saturated\" marks an app that fell short of the offered rate.\n",
            config.connections
        )?;
        let mut table = Table::new(self.scenario_header(&["App"]), 1);
        for app in &apps {
            let mut row = vec![escape(&app.name)];
            for scenario in &results.scenarios {
                let phase = app
                    .scenarios
                    .iter()
                    .find(|s| s.id == scenario.id)
                    .and_then(|s| s.latency.as_ref());
                row.push(match phase {
                    None => "-".to_owned(),
                    Some(phase) => match problem_marker(&phase.measurement) {
                        Some(marker) => marker.to_owned(),
                        None if phase.saturated => {
                            format!("{} saturated", percentiles(&phase.measurement.latency_ms))
                        }
                        None => percentiles(&phase.measurement.latency_ms),
                    },
                });
            }
            table.push(row);
        }
        table.write_to(&mut self.out)
    }

    fn resources(&mut self) -> fmt::Result {
        let results = self.results;
        let apps: Vec<&AppResult> = results
            .apps
            .iter()
            .filter(|app| app.startup_ms.is_some())
            .collect();
        if apps.is_empty() {
            return Ok(());
        }
        let primary = self.primary();
        let metric = match results.environment.memory_metric.as_str() {
            "pss" => "proportional set size (PSS)",
            "rss" => "resident set size (RSS)",
            other => other,
        };
        writeln!(self.out, "## Resources\n")?;
        writeln!(
            self.out,
            "Memory is the {metric} of the app's whole process tree. Peak memory is the \
             highest over the scenarios at {primary} connections; requests per CPU-second and \
             cores busy are the median over them. Measurements that cannot be compared are \
             left out.\n"
        )?;
        let mut table = Table::new(
            [
                "App",
                "Startup",
                "Idle memory",
                "Peak memory",
                "Requests per CPU-second",
                "Cores busy",
            ]
            .map(str::to_owned)
            .to_vec(),
            1,
        );
        for app in apps {
            let peak = app
                .comparable_medians(primary)
                .map(|m| m.resources.peak_memory_bytes)
                .max();
            let efficiency = median(
                app.comparable_medians(primary)
                    .filter_map(|m| m.resources.requests_per_cpu_second),
            );
            let cores = median(
                app.comparable_medians(primary)
                    .map(|m| m.resources.cpu_cores_used),
            );
            table.push(vec![
                escape(&app.name),
                app.startup_ms.map_or_else(dash, units::millis),
                app.idle_memory_bytes.map_or_else(dash, units::bytes),
                peak.map_or_else(dash, units::bytes),
                efficiency.map_or_else(dash, units::count),
                cores.map_or_else(dash, |cores| format!("{cores:.1}")),
            ]);
        }
        table.write_to(&mut self.out)
    }

    fn payload(&mut self) -> fmt::Result {
        let results = self.results;
        let apps: Vec<&AppResult> = results
            .apps
            .iter()
            .filter(|app| !app.payload.is_empty())
            .collect();
        if apps.is_empty() {
            return Ok(());
        }
        let mut pages: Vec<&str> = Vec::new();
        for page in apps.iter().flat_map(|app| &app.payload) {
            if !pages.contains(&page.page.as_str()) {
                pages.push(&page.page);
            }
        }
        writeln!(self.out, "## Client payload\n")?;
        writeln!(
            self.out,
            "What a browser downloads for each page, compressed with brotli. Scripts are the \
             JavaScript and WebAssembly part of the total. Lower is better, but read it \
             together with each app's rendering approach under [Apps](#apps).\n"
        )?;
        let mut header = vec!["App".to_owned()];
        for page in &pages {
            header.push(format!("{} page", escape(page)));
            header.push(format!("{} scripts", escape(page)));
        }
        let mut table = Table::new(header, 1);
        for app in apps {
            let mut row = vec![escape(&app.name)];
            for page in &pages {
                match app.payload(page) {
                    Some(payload) => {
                        let scripts: u64 = ["js", "wasm"]
                            .iter()
                            .filter_map(|category| payload.totals.get(*category))
                            .map(|sizes| sizes.brotli)
                            .sum();
                        row.push(units::bytes(payload.total.brotli));
                        row.push(units::bytes(scripts));
                    }
                    None => row.extend([dash(), dash()]),
                }
            }
            table.push(row);
        }
        table.write_to(&mut self.out)
    }

    fn problems(&mut self) -> fmt::Result {
        if self.problems.is_empty() {
            return Ok(());
        }
        writeln!(self.out, "## Problems\n")?;
        for problem in &self.problems {
            writeln!(self.out, "- {problem}")?;
        }
        writeln!(self.out)
    }

    fn scenarios(&mut self) -> fmt::Result {
        let results = self.results;
        if results.scenarios.is_empty() {
            return Ok(());
        }
        writeln!(self.out, "## Scenarios\n")?;
        let mut table = Table::new(
            ["Scenario", "Request", "Description"]
                .map(str::to_owned)
                .to_vec(),
            usize::MAX,
        );
        for scenario in &results.scenarios {
            let path = scenario.sample_paths.first().map_or("", String::as_str);
            let mut request = code(&format!("{} {path}", scenario.method));
            match scenario.path_count {
                0 | 1 => {}
                2 => request.push_str(" and 1 more path"),
                count => write!(request, " and {} more paths", count - 1)?,
            }
            table.push(vec![
                code(&scenario.id),
                request,
                escape(&scenario.description),
            ]);
        }
        table.write_to(&mut self.out)
    }

    fn apps(&mut self) -> fmt::Result {
        let results = self.results;
        if results.apps.is_empty() {
            return Ok(());
        }
        writeln!(self.out, "## Apps\n")?;
        let mut table = Table::new(
            [
                "App",
                "Language",
                "Rendering",
                "Version",
                "Build time",
                "Status",
            ]
            .map(str::to_owned)
            .to_vec(),
            usize::MAX,
        );
        for app in &results.apps {
            table.push(vec![
                escape(&app.name),
                escape(&app.language),
                app.rendering.to_string(),
                app.framework_version.as_deref().map_or_else(dash, escape),
                app.build_secs
                    .map_or_else(dash, |secs| format!("{secs:.1} s")),
                escape(&app.status_text()),
            ]);
        }
        table.write_to(&mut self.out)
    }

    fn setup(&mut self) -> fmt::Result {
        let results = self.results;
        let config = &results.config;
        let environment = &results.environment;
        writeln!(self.out, "## Setup\n")?;
        writeln!(self.out, "### Configuration\n")?;
        writeln!(self.out, "- Profile: {}", code(&config.profile))?;
        let runs = if config.runs == 1 {
            "1 measured run".to_owned()
        } else {
            format!("{} measured runs, median reported", config.runs)
        };
        writeln!(
            self.out,
            "- Each measurement: {} warmup, then {runs} of {}",
            config.warmup, config.duration
        )?;
        let connections: Vec<String> = config.connections.iter().map(u32::to_string).collect();
        writeln!(self.out, "- Connections: {}", connections.join(", "))?;
        if config.threads == 0 {
            writeln!(self.out, "- Threads per app: framework default")?;
        } else {
            writeln!(self.out, "- Threads per app: {}", config.threads)?;
        }
        writeln!(
            self.out,
            "- Compression: {}",
            if config.compression { "on" } else { "off" }
        )?;
        writeln!(self.out, "- Rust allocator: {}", config.allocator.name())?;
        if config.latency.enabled {
            writeln!(
                self.out,
                "- Open-loop latency phase: {} at {} connections",
                config.latency.duration, config.latency.connections
            )?;
        } else {
            writeln!(self.out, "- Open-loop latency phase: off")?;
        }
        writeln!(self.out, "- Request timeout: {}\n", config.request_timeout)?;

        writeln!(self.out, "### Environment\n")?;
        if let Some(os) = environment.os_version.as_ref().or(environment.os.as_ref()) {
            write!(
                self.out,
                "- Operating system: {} ({})",
                escape(os),
                environment.arch
            )?;
            if let Some(kernel) = &environment.kernel {
                write!(self.out, ", kernel {}", escape(kernel))?;
            }
            writeln!(self.out)?;
        }
        write!(
            self.out,
            "- CPU: {}",
            environment.cpu.as_deref().map_or_else(dash, escape)
        )?;
        if let Some(physical) = environment.physical_cores {
            write!(self.out, ", {physical} physical")?;
        }
        writeln!(self.out, ", {} logical cores", environment.logical_cores)?;
        writeln!(
            self.out,
            "- Memory: {}",
            units::bytes(environment.memory_bytes)
        )?;
        if let Some(commit) = &environment.git_commit {
            write!(self.out, "- Commit: {}", code(commit))?;
            if environment.git_dirty == Some(true) {
                write!(self.out, " with uncommitted changes")?;
            }
            writeln!(self.out)?;
        }
        if let Some(oha) = &environment.oha {
            writeln!(self.out, "- Load generator: {}", escape(oha))?;
        }
        writeln!(
            self.out,
            "- Nix shell: {}",
            if environment.nix_shell { "yes" } else { "no" }
        )?;
        writeln!(self.out, "- Runner: bench-web {}\n", results.runner_version)?;
        if !environment.toolchains.is_empty() {
            let mut table = Table::new(vec!["Tool".to_owned(), "Version".to_owned()], usize::MAX);
            for (tool, version) in &environment.toolchains {
                table.push(vec![code(tool), escape(version)]);
            }
            table.write_to(&mut self.out)?;
        }
        Ok(())
    }

    /// `leading` followed by one column per scenario.
    fn scenario_header(&self, leading: &[&str]) -> Vec<String> {
        leading
            .iter()
            .map(|&column| column.to_owned())
            .chain(self.results.scenarios.iter().map(|s| code(&s.id)))
            .collect()
    }
}

/// A Markdown table, padded so the source stays readable.
struct Table {
    header: Vec<String>,
    /// Columns from this index on hold numbers and are right-aligned.
    numeric_from: usize,
    rows: Vec<Vec<String>>,
}

impl Table {
    fn new(header: Vec<String>, numeric_from: usize) -> Self {
        Self {
            header,
            numeric_from,
            rows: Vec::new(),
        }
    }

    fn push(&mut self, row: Vec<String>) {
        self.rows.push(row);
    }

    fn write_to(&self, out: &mut String) -> fmt::Result {
        let mut widths: Vec<usize> = self
            .header
            .iter()
            .map(|cell| cell.chars().count().max(3))
            .collect();
        for row in &self.rows {
            for (width, cell) in widths.iter_mut().zip(row) {
                *width = (*width).max(cell.chars().count());
            }
        }
        self.line(out, &self.header, &widths)?;
        out.push('|');
        for (index, &width) in widths.iter().enumerate() {
            if index >= self.numeric_from {
                write!(out, " {:->width$}: |", "", width = width - 1)?;
            } else {
                write!(out, " {:->width$} |", "")?;
            }
        }
        out.push('\n');
        for row in &self.rows {
            self.line(out, row, &widths)?;
        }
        out.push('\n');
        Ok(())
    }

    fn line(&self, out: &mut String, cells: &[String], widths: &[usize]) -> fmt::Result {
        out.push('|');
        for (index, (cell, &width)) in cells.iter().zip(widths).enumerate() {
            if index >= self.numeric_from {
                write!(out, " {cell:>width$} |")?;
            } else {
                write!(out, " {cell:<width$} |")?;
            }
        }
        out.push('\n');
        Ok(())
    }
}

/// The apps with at least one measured scenario.
fn measured(results: &Results) -> impl Iterator<Item = &AppResult> {
    results.apps.iter().filter(|app| !app.scenarios.is_empty())
}

/// Every app or measurement that cannot be compared, with the reason, as Markdown lines.
fn problems(results: &Results) -> Vec<String> {
    let mut problems = Vec::new();
    for app in &results.apps {
        let name = escape(&app.name);
        if app.status != AppStatus::Ok {
            problems.push(format!("**{name}**: {}", escape(&app.status_text())));
        }
        for scenario in &app.scenarios {
            for throughput in scenario.throughput.iter().filter(|t| !t.comparable()) {
                problems.push(format!(
                    "**{name}**, {} at {} connections: {}",
                    code(&scenario.id),
                    throughput.connections,
                    describe(throughput.runs.iter().flat_map(|run| &run.problems))
                ));
            }
            if let Some(phase) = &scenario.latency
                && problem_marker(&phase.measurement).is_some()
            {
                problems.push(format!(
                    "**{name}**, {} open-loop latency: {}",
                    code(&scenario.id),
                    describe(&phase.measurement.problems)
                ));
            }
        }
        for page in app.payload.iter().filter(|page| !page.missing.is_empty()) {
            let missing: Vec<String> = page.missing.iter().map(|url| code(url)).collect();
            problems.push(format!(
                "**{name}**, {} page: could not fetch {}",
                escape(&page.page),
                missing.join(", ")
            ));
        }
    }
    for (tool, mismatch) in &results.environment.tool_version_mismatches {
        problems.push(format!("{}: {}", code(tool), escape(mismatch)));
    }
    problems
}

/// Joins the distinct `problems` into one line.
fn describe<'a>(problems: impl IntoIterator<Item = &'a String>) -> String {
    let mut distinct: Vec<&str> = Vec::new();
    for problem in problems {
        if !distinct.contains(&problem.as_str()) {
            distinct.push(problem);
        }
    }
    if distinct.is_empty() {
        return "no details recorded".to_owned();
    }
    let escaped: Vec<String> = distinct.into_iter().map(escape).collect();
    escaped.join("; ")
}

/// The id of the app with the highest `value`, if at least two apps have one.
fn best_app<'a>(
    apps: &[&'a AppResult],
    value: impl Fn(&AppResult) -> Option<f64>,
) -> Option<&'a str> {
    let values: Vec<(&str, f64)> = apps
        .iter()
        .filter_map(|app| Some((app.id.as_str(), value(app)?)))
        .collect();
    if values.len() < 2 {
        return None;
    }
    values
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

fn comparable_rps(app: &AppResult, scenario: &str, connections: u32) -> Option<f64> {
    let throughput = app.throughput(scenario, connections)?;
    throughput
        .comparable()
        .then(|| throughput.median())
        .flatten()
        .map(|m| m.rps)
}

/// Formats the median of `throughput`, or marks why it cannot be compared.
fn measured_cell(
    throughput: Option<&Throughput>,
    format: impl FnOnce(&Measurement) -> String,
) -> String {
    match throughput {
        None => dash(),
        Some(t) if !t.valid => FAILED.to_owned(),
        Some(t) if t.exceeded_thread_limit => OVER_LIMIT.to_owned(),
        Some(t) => t.median().map_or_else(dash, format),
    }
}

/// Why `measurement` cannot be compared, if it cannot.
fn problem_marker(measurement: &Measurement) -> Option<&'static str> {
    if !measurement.valid {
        Some(FAILED)
    } else if measurement.exceeded_thread_limit {
        Some(OVER_LIMIT)
    } else {
        None
    }
}

/// p50 and p99 in milliseconds, as `p50 / p99`.
fn percentiles(latency: &Latency) -> String {
    let number = |value: Option<f64>| value.map_or_else(dash, units::millis_number);
    format!("{} / {}", number(latency.p50), number(latency.p99))
}

/// An RFC 3339 timestamp as `YYYY-MM-DD HH:MM UTC`, or the text itself if it does not parse.
fn timestamp(text: &str) -> String {
    text.parse::<jiff::Timestamp>().map_or_else(
        |_| escape(text),
        |time| time.strftime("%Y-%m-%d %H:%M UTC").to_string(),
    )
}

/// The placeholder for a missing value.
fn dash() -> String {
    "-".to_owned()
}

/// Escapes `text` so Markdown shows it literally, on one line and inside a table cell.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '|' => {
                out.push('\\');
                out.push(c);
            }
            '\r' | '\n' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// `text` as inline code that is safe inside a table cell.
fn code(text: &str) -> String {
    let text = text.replace(['\r', '\n'], " ").replace('|', "\\|");
    if text.contains('`') {
        format!("`` {text} ``")
    } else {
        format!("`{text}`")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        environment::Environment,
        manifest::Rendering,
        results::{SCHEMA_VERSION, ScenarioInfo, ScenarioResult},
    };

    fn results(apps: Vec<AppResult>) -> Results {
        let config = serde_json::json!({
            "profile": "standard", "apps": [], "skip": [], "scenarios": [], "skip_scenarios": [],
            "warmup": "5s", "duration": "10s", "runs": 1, "connections": [64], "threads": 0,
            "compression": false, "allocator": "jemalloc", "cooldown": "2s", "build": true,
            "payload": true, "output_dir": "results", "open": false, "sample_interval": "250ms",
            "request_timeout": "10s", "idle_settle": "2s", "cart_count": 3,
            "thread_limit_margin": 0.5, "expected_tools": {},
            "latency": {
                "enabled": false, "mode": "relative", "fraction": 0.5, "rate": 1000,
                "rates": {}, "duration": "10s", "connections": 64
            }
        });
        Results {
            schema_version: SCHEMA_VERSION,
            runner_version: "0.0.0".to_owned(),
            started_at: "2026-01-01T00:00:00Z".to_owned(),
            finished_at: None,
            interrupted: false,
            config: serde_json::from_value(config).unwrap(),
            environment: Environment::default(),
            scenarios: vec![ScenarioInfo {
                id: "home".to_owned(),
                title: "Home".to_owned(),
                description: "The home page".to_owned(),
                method: "GET".to_owned(),
                response: "html".to_owned(),
                sample_paths: vec!["/".to_owned()],
                path_count: 1,
                body_count: 0,
            }],
            apps,
        }
    }

    fn app(name: &str, rps: f64, valid: bool) -> AppResult {
        let run = Measurement {
            valid,
            rps,
            problems: if valid {
                Vec::new()
            } else {
                vec!["503 Service Unavailable | 12 responses".to_owned()]
            },
            ..Measurement::default()
        };
        AppResult {
            id: name.to_lowercase(),
            name: name.to_owned(),
            language: "Rust".to_owned(),
            kind: "framework".to_owned(),
            rendering: Rendering::Ssr,
            description: String::new(),
            framework_version: None,
            status: AppStatus::Ok,
            error: None,
            build_secs: None,
            artifact_bytes: None,
            startup_ms: Some(5.0),
            idle_memory_bytes: Some(1 << 20),
            cpu_affinity: None,
            scenarios: vec![ScenarioResult {
                id: "home".to_owned(),
                throughput: vec![Throughput {
                    connections: 64,
                    valid,
                    warmup_problems: Vec::new(),
                    runs: vec![run],
                    exceeded_thread_limit: false,
                    median_index: Some(0),
                    rps_min: Some(rps),
                    rps_max: Some(rps),
                }],
                latency: None,
                content_encoding: None,
            }],
            payload: Vec::new(),
        }
    }

    /// Counts the `|` that separate cells, skipping escaped ones.
    fn separators(line: &str) -> usize {
        let mut count = 0;
        let mut escaped = false;
        for c in line.chars() {
            match c {
                '\\' if !escaped => escaped = true,
                '|' if !escaped => count += 1,
                _ => escaped = false,
            }
        }
        count
    }

    #[test]
    fn failed_measurements_are_neither_shown_nor_ranked() {
        let report = render(&results(vec![
            app("Fast but failing", 9000.0, false),
            app("Slow", 1000.0, true),
            app("Medium", 2000.0, true),
        ]));
        assert!(!report.contains(&units::count(9000.0)));
        assert!(report.contains(&format!("**{}**", units::count(2000.0))));
        assert!(!report.contains(&format!("**{}**", units::count(1000.0))));
    }

    #[test]
    fn text_from_the_results_cannot_break_a_table() {
        let mut crashed = app("Pipe | Name", 1000.0, false);
        crashed.status = AppStatus::Crashed;
        crashed.error = Some("exited | status 1\nsecond line".to_owned());
        crashed.framework_version = Some("v1 | `beta`".to_owned());
        let report = render(&results(vec![crashed, app("Other", 500.0, true)]));

        let mut table: Option<usize> = None;
        for line in report.lines() {
            if line.starts_with('|') {
                let count = separators(line);
                assert_eq!(*table.get_or_insert(count), count, "malformed row: {line}");
            } else {
                table = None;
            }
        }
    }
}
