//! The metrics of the API (E19-4, D65), in the memory of this process and
//! published in the Prometheus text format by `routes::metrics`.
//!
//! `http_server_request_duration_seconds` is OpenTelemetry's
//! `http.server.request.duration`: one histogram per method, route template
//! and status, so it gives the number of requests, of errors and the
//! response times. The route is the template, never the real path, as in
//! the logs (D64); a request that matched no route has no route label.
//! `http_server_active_requests` counts the requests being answered now.
//! Each instance publishes its own, and they start from zero after a
//! restart, as Prometheus expects. Written by hand: the format is a few
//! lines, and a crate would add weight (D65).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

/// Explicit bucket boundaries recommended by OpenTelemetry for
/// `http.server.request.duration`.
const BUCKETS: [f64; 14] = [
    0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
];

/// One series: the labels of a histogram. `BTreeMap` keeps them in a stable
/// order, so two reads of the same counts give the same text.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SeriesKey {
    method: &'static str,
    route: Option<String>,
    status: u16,
}

/// The observations of one series. Each bucket counts those that took at
/// most its bound, already cumulative, as the format writes them.
#[derive(Default)]
struct Histogram {
    buckets: [u64; BUCKETS.len()],
    sum: f64,
    count: u64,
}

/// The metrics of every request of this process. Shared by the outermost
/// layer, which records, and the route, which publishes.
pub(crate) struct HttpMetrics {
    active: AtomicU64,
    series: Mutex<BTreeMap<SeriesKey, Histogram>>,
}

impl HttpMetrics {
    pub(crate) fn new() -> Self {
        Self {
            active: AtomicU64::new(0),
            series: Mutex::new(BTreeMap::new()),
        }
    }

    pub(crate) fn start(&self) -> ActiveRequest<'_> {
        // This is a standalone gauge; no other memory depends on its ordering.
        self.active.fetch_add(1, Ordering::Relaxed);
        ActiveRequest { metrics: self }
    }

    pub(crate) fn record(
        &self,
        method: &'static str,
        route: Option<&str>,
        status: u16,
        seconds: f64,
    ) {
        let key = SeriesKey {
            method,
            route: route.map(str::to_owned),
            status,
        };
        let mut series = self.series.lock().unwrap_or_else(PoisonError::into_inner);
        let histogram = series.entry(key).or_default();
        histogram.count += 1;
        histogram.sum += seconds;
        // Store cumulative bucket counts so rendering can emit each bucket directly.
        for (index, bound) in BUCKETS.iter().enumerate() {
            if seconds <= *bound {
                histogram.buckets[index] += 1;
            }
        }
    }

    pub(crate) fn render(&self) -> String {
        let mut output = String::new();
        output.push_str(
            "# HELP http_server_request_duration_seconds Duration of HTTP server requests.\n\
             # TYPE http_server_request_duration_seconds histogram\n",
        );

        let series = self.series.lock().unwrap_or_else(PoisonError::into_inner);
        for (key, histogram) in series.iter() {
            let labels = labels(key);
            for (index, bound) in BUCKETS.iter().enumerate() {
                output.push_str(&format!(
                    "http_server_request_duration_seconds_bucket{{{labels},le=\"{bound}\"}} {}\n",
                    histogram.buckets[index]
                ));
            }
            output.push_str(&format!(
                "http_server_request_duration_seconds_bucket{{{labels},le=\"+Inf\"}} {}\n",
                histogram.count
            ));
            output.push_str(&format!(
                "http_server_request_duration_seconds_sum{{{labels}}} {}\n",
                histogram.sum
            ));
            output.push_str(&format!(
                "http_server_request_duration_seconds_count{{{labels}}} {}\n",
                histogram.count
            ));
        }

        output.push_str(
            "# HELP http_server_active_requests Number of active HTTP server requests.\n\
             # TYPE http_server_active_requests gauge\n",
        );
        output.push_str(&format!(
            "http_server_active_requests {}\n",
            self.active.load(Ordering::Relaxed)
        ));
        output
    }
}

/// A request being answered. Dropping it, also when the request is
/// cancelled or panics, takes it out of the gauge.
pub(crate) struct ActiveRequest<'a> {
    metrics: &'a HttpMetrics,
}

impl Drop for ActiveRequest<'_> {
    fn drop(&mut self) {
        self.metrics.active.fetch_sub(1, Ordering::Relaxed);
    }
}

fn labels(key: &SeriesKey) -> String {
    let mut labels = format!("http_request_method=\"{}\"", escape_label_value(key.method));
    if let Some(route) = &key.route {
        labels.push_str(&format!(",http_route=\"{}\"", escape_label_value(route)));
    }
    labels.push_str(&format!(",http_response_status_code=\"{}\"", key.status));
    labels
}

fn escape_label_value(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            character => escaped.push(character),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::HttpMetrics;

    #[test]
    fn empty_registry_renders_help_types_and_zero_active_requests() {
        let metrics = HttpMetrics::new();
        let rendered = metrics.render();
        assert!(rendered.contains(
            "# HELP http_server_request_duration_seconds Duration of HTTP server requests.\n"
        ));
        assert!(rendered.contains("# TYPE http_server_request_duration_seconds histogram\n"));
        assert!(rendered.contains(
            "# HELP http_server_active_requests Number of active HTTP server requests.\n"
        ));
        assert!(rendered.contains("# TYPE http_server_active_requests gauge\n"));
        assert!(rendered.ends_with("http_server_active_requests 0\n"));
    }

    #[test]
    fn one_short_request_is_cumulative_in_each_bucket() {
        let metrics = HttpMetrics::new();
        metrics.record("GET", Some("/api/v1/me"), 200, 0.003);
        let rendered = metrics.render();
        for bound in [
            "0.005", "0.01", "0.025", "0.05", "0.075", "0.1", "0.25", "0.5", "0.75", "1", "2.5",
            "5", "7.5", "10", "+Inf",
        ] {
            assert!(
                rendered.contains(&format!(
                    "http_server_request_duration_seconds_bucket{{http_request_method=\"GET\",http_route=\"/api/v1/me\",http_response_status_code=\"200\",le=\"{bound}\"}} 1\n"
                )),
                "missing bucket {bound}:\n{rendered}"
            );
        }
        assert!(rendered.contains(
            "http_server_request_duration_seconds_sum{http_request_method=\"GET\",http_route=\"/api/v1/me\",http_response_status_code=\"200\"} 0.003\n"
        ));
        assert!(rendered.contains(
            "http_server_request_duration_seconds_count{http_request_method=\"GET\",http_route=\"/api/v1/me\",http_response_status_code=\"200\"} 1\n"
        ));
    }

    #[test]
    fn duration_is_counted_only_in_buckets_it_does_not_exceed() {
        let metrics = HttpMetrics::new();
        metrics.record("GET", Some("/api/v1/me"), 200, 0.3);
        let rendered = metrics.render();
        assert!(rendered.contains("le=\"0.25\"} 0\n"));
        assert!(rendered.contains("le=\"0.5\"} 1\n"));
    }

    #[test]
    fn routes_and_statuses_form_separate_stably_ordered_series() {
        let metrics = HttpMetrics::new();
        for (route, status) in [("/z", 500), ("/b", 500), ("/z", 200), ("/b", 200)] {
            metrics.record("GET", Some(route), status, 0.01);
        }
        let rendered = metrics.render();
        let count_lines: Vec<_> = rendered
            .lines()
            .filter(|line| line.starts_with("http_server_request_duration_seconds_count{"))
            .collect();
        assert_eq!(
            count_lines,
            [
                "http_server_request_duration_seconds_count{http_request_method=\"GET\",http_route=\"/b\",http_response_status_code=\"200\"} 1",
                "http_server_request_duration_seconds_count{http_request_method=\"GET\",http_route=\"/b\",http_response_status_code=\"500\"} 1",
                "http_server_request_duration_seconds_count{http_request_method=\"GET\",http_route=\"/z\",http_response_status_code=\"200\"} 1",
                "http_server_request_duration_seconds_count{http_request_method=\"GET\",http_route=\"/z\",http_response_status_code=\"500\"} 1",
            ]
        );
    }

    #[test]
    fn route_label_values_escape_quotes_and_backslashes() {
        let metrics = HttpMetrics::new();
        metrics.record("GET", Some(r#"/api/"quoted"\path"#), 200, 0.01);
        assert!(
            metrics
                .render()
                .contains(r#"http_route="/api/\"quoted\"\\path""#)
        );
    }

    #[test]
    fn missing_route_omits_the_route_label() {
        let metrics = HttpMetrics::new();
        metrics.record("GET", None, 404, 0.01);
        let rendered = metrics.render();
        assert!(rendered.contains(
            "http_server_request_duration_seconds_count{http_request_method=\"GET\",http_response_status_code=\"404\"} 1\n"
        ));
        assert!(!rendered.contains("http_route"));
    }

    #[test]
    fn active_request_guard_decrements_on_drop() {
        let metrics = HttpMetrics::new();
        {
            let _active = metrics.start();
            assert!(
                metrics
                    .render()
                    .ends_with("http_server_active_requests 1\n")
            );
        }
        assert!(
            metrics
                .render()
                .ends_with("http_server_active_requests 0\n")
        );
    }
}
