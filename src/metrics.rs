//! The seven counters of what went wrong, and what each tool call came to. Every series exists from
//! startup at 0, so the first failure is an `increase()` the alert rules can see, not a series that
//! appears already at 1.

use std::time::Duration;

use prometheus::{
    Encoder, HistogramOpts, HistogramVec, IntCounterVec, Opts, Registry, TextEncoder,
};

pub const SEERR_FAILURES: &str = "seerr_mcp_seerr_failures_total";
pub const REQUEST_FAILURES: &str = "seerr_mcp_request_failures_total";
pub const AUTH_FAILURES: &str = "seerr_mcp_auth_failures_total";
pub const NOTIFY_FAILURES: &str = "seerr_mcp_notify_failures_total";
pub const REQUEST_SKIPPED: &str = "seerr_mcp_request_skipped_total";
pub const NOTIFY_SKIPPED: &str = "seerr_mcp_notify_skipped_total";
pub const LANGUAGE_SKIPPED: &str = "seerr_mcp_language_skipped_total";
pub const TOOL_CALLS: &str = "seerr_mcp_tool_calls_total";
pub const TOOL_SECONDS: &str = "seerr_mcp_tool_duration_seconds";
pub const TOOL_BYTES: &str = "seerr_mcp_tool_answer_bytes";

/// Each tool and what a call to it can come to. No alert reads these: `failed` is counted again, by
/// cause, in the counters below, which have the rules. `found_more` and `listed_more` are answers
/// that say matches or older requests were left out, and `no_more` a search past the last one.
const TOOLS: [(&str, &[&str]); 3] = [
    (
        "search_media",
        &["found", "found_more", "no_more", "not_found", "failed"],
    ),
    (
        "request_media",
        &[
            "requested",
            "duplicate",
            "already_available",
            "declined",
            "unanswered",
            "quota",
            "blocklisted",
            "bad_seasons",
            "cannot_ask",
            "failed",
        ],
    ),
    ("my_requests", &["listed", "listed_more", "none", "failed"]),
];

/// Every counter and its kinds. The `_failures_total` four are faults worth an alert; the request and
/// notify `_skipped_total` two are user outcomes, worth a dashboard at most. `language_skipped` is a
/// person answered in their profile language instead of the one the model named: rare, and each one
/// is a language this build could add.
const COUNTERS: [(&str, &str, &[&str]); 7] = [
    (
        SEERR_FAILURES,
        "Seerr calls that failed",
        // `unexpected` catches the rest: a status or body the client does not know would
        // otherwise be a failure no counter sees.
        &["unreachable", "http_5xx", "permission_denied", "unexpected"],
    ),
    (
        REQUEST_FAILURES,
        "request_media calls that could not ask or answer",
        &["elicitation_unsupported", "timeout"],
    ),
    (
        AUTH_FAILURES,
        "Refused credentials on /mcp or /notify",
        &["mcp_token", "notify_secret"],
    ),
    (
        NOTIFY_FAILURES,
        "Ready notifications not delivered",
        &["hermes_rejected", "hermes_unreachable", "bad_payload"],
    ),
    (
        REQUEST_SKIPPED,
        "request_media calls that filed nothing, by user outcome",
        &[
            "declined",
            "unanswered",
            "quota",
            "duplicate",
            "already_available",
        ],
    ),
    (
        NOTIFY_SKIPPED,
        "Ready notifications for a user with no chat",
        &["unmapped_user"],
    ),
    (
        LANGUAGE_SKIPPED,
        "Tool calls whose named language this build has no locale for, so the profile's was used",
        &["unsupported_language"],
    ),
];

pub struct Metrics {
    registry: Registry,
    counters: Vec<(&'static str, IntCounterVec)>,
    calls: IntCounterVec,
    seconds: HistogramVec,
    bytes: HistogramVec,
}

/// The three series of the tools, each of them at 0 from the start.
fn tool_series(registry: &Registry) -> (IntCounterVec, HistogramVec, HistogramVec) {
    let calls = IntCounterVec::new(
        Opts::new(TOOL_CALLS, "Tool calls answered, by what they came to"),
        &["tool", "outcome"],
    )
    .expect("static counter definition is valid");
    let histogram = |name: &str, help: &str, buckets: &[f64]| {
        let opts = HistogramOpts::new(name, help).buckets(buckets.to_vec());
        HistogramVec::new(opts, &["tool"]).expect("static histogram definition is valid")
    };
    let seconds = histogram(
        TOOL_SECONDS,
        "Time a tool call took, without the wait for the person's confirmation",
        &[0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0, 60.0],
    );
    let bytes = histogram(
        TOOL_BYTES,
        "Size of the text a tool call answered",
        &[256.0, 1024.0, 4096.0, 16384.0, 65536.0],
    );
    for (tool, outcomes) in TOOLS {
        for outcome in outcomes {
            calls.with_label_values(&[tool, *outcome]);
        }
        seconds.with_label_values(&[tool]);
        bytes.with_label_values(&[tool]);
    }
    for collector in [&seconds, &bytes] {
        registry
            .register(Box::new(collector.clone()))
            .expect("each histogram is registered once");
    }
    registry
        .register(Box::new(calls.clone()))
        .expect("each counter is registered once");
    (calls, seconds, bytes)
}

impl Metrics {
    #[must_use]
    pub fn new() -> Self {
        let registry = Registry::new();
        let counters = COUNTERS
            .iter()
            .map(|(name, help, kinds)| {
                let vec = IntCounterVec::new(Opts::new(*name, *help), &["kind"])
                    .expect("static counter definition is valid");
                registry
                    .register(Box::new(vec.clone()))
                    .expect("each counter is registered once");
                for kind in *kinds {
                    vec.with_label_values(&[*kind]);
                }
                (*name, vec)
            })
            .collect();
        let (calls, seconds, bytes) = tool_series(&registry);
        Self {
            registry,
            counters,
            calls,
            seconds,
            bytes,
        }
    }

    /// `kind` must be one of the counter's declared kinds: an undeclared one would make a series that
    /// no alert and no pre-registration knows about. Debug builds and tests panic on it.
    pub fn inc(&self, counter: &str, kind: &str) {
        debug_assert!(
            COUNTERS
                .iter()
                .any(|(n, _, kinds)| *n == counter && kinds.contains(&kind)),
            "undeclared counter kind {counter}{{{kind}}}"
        );
        if let Some((_, vec)) = self.counters.iter().find(|(n, _)| *n == counter) {
            vec.with_label_values(&[kind]).inc();
        }
    }

    /// One answered call. Like `inc`, only for a tool and an outcome declared above.
    pub fn answered(&self, tool: &str, outcome: &str, bytes: usize, took: Duration) {
        debug_assert!(
            TOOLS
                .iter()
                .any(|(t, outcomes)| *t == tool && outcomes.contains(&outcome)),
            "undeclared outcome {tool}{{{outcome}}}"
        );
        self.calls.with_label_values(&[tool, outcome]).inc();
        self.seconds
            .with_label_values(&[tool])
            .observe(took.as_secs_f64());
        #[allow(clippy::cast_precision_loss)] // an answer is far below 2^52 bytes
        self.bytes.with_label_values(&[tool]).observe(bytes as f64);
    }

    #[must_use]
    pub fn render(&self) -> String {
        let mut out = Vec::new();
        TextEncoder::new()
            .encode(&self.registry.gather(), &mut out)
            .expect("text encoding of counters cannot fail");
        String::from_utf8(out).expect("the text format is UTF-8")
    }
}

impl Default for Metrics {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(render: &str, name: &str, kind: &str) -> Option<String> {
        let prefix = format!("{name}{{kind=\"{kind}\"}} ");
        render
            .lines()
            .find(|l| l.starts_with(&prefix))
            .map(|l| l[prefix.len()..].to_string())
    }

    #[test]
    fn exactly_the_spec_counters_and_kinds_start_at_zero() {
        let expected: [(&str, &[&str]); 7] = [
            (
                "seerr_mcp_seerr_failures_total",
                &["unreachable", "http_5xx", "permission_denied", "unexpected"],
            ),
            (
                "seerr_mcp_request_failures_total",
                &["elicitation_unsupported", "timeout"],
            ),
            (
                "seerr_mcp_auth_failures_total",
                &["mcp_token", "notify_secret"],
            ),
            (
                "seerr_mcp_notify_failures_total",
                &["hermes_rejected", "hermes_unreachable", "bad_payload"],
            ),
            (
                "seerr_mcp_request_skipped_total",
                &[
                    "declined",
                    "unanswered",
                    "quota",
                    "duplicate",
                    "already_available",
                ],
            ),
            ("seerr_mcp_notify_skipped_total", &["unmapped_user"]),
            (
                "seerr_mcp_language_skipped_total",
                &["unsupported_language"],
            ),
        ];
        let render = Metrics::new().render();
        let mut series = 0;
        for (name, kinds) in expected {
            for kind in kinds {
                assert_eq!(
                    line(&render, name, kind).as_deref(),
                    Some("0"),
                    "{name}{{{kind}}}"
                );
                series += 1;
            }
        }
        let samples = render
            .lines()
            .filter(|l| !l.starts_with('#') && !l.contains("_mcp_tool_"))
            .count();
        assert_eq!(samples, series, "no series beyond the table:\n{render}");
    }

    #[test]
    fn every_outcome_of_every_tool_starts_at_zero() {
        let render = Metrics::new().render();
        for (tool, outcomes) in TOOLS {
            for outcome in outcomes {
                let series = format!("{TOOL_CALLS}{{outcome=\"{outcome}\",tool=\"{tool}\"}} 0");
                assert!(render.contains(&series), "{series}");
            }
            for name in [TOOL_SECONDS, TOOL_BYTES] {
                let series = format!("{name}_count{{tool=\"{tool}\"}} 0");
                assert!(render.contains(&series), "{series}");
            }
        }
    }

    #[test]
    fn inc_counts_its_own_kind_only() {
        let metrics = Metrics::new();
        metrics.inc(SEERR_FAILURES, "http_5xx");
        let render = metrics.render();
        assert_eq!(
            line(&render, SEERR_FAILURES, "http_5xx").as_deref(),
            Some("1")
        );
        assert_eq!(
            line(&render, SEERR_FAILURES, "unreachable").as_deref(),
            Some("0")
        );
    }
}
