//! One tool call as its metrics see it: what was said, what came of it, how large it was and how long
//! the server took. Every tool returns a [`Told`], so an answer without an outcome does not compile.

use std::future::Future;
use std::ops::Deref;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rmcp::model::{CallToolResult, ContentBlock};

use crate::metrics::Metrics;

/// Text for the model, with what came of the call. `outcome` is one the tool declares in
/// `metrics::TOOLS`; it never names a title or a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub outcome: &'static str,
    pub text: String,
}

impl Told {
    #[must_use]
    pub fn new(outcome: &'static str, text: impl Into<String>) -> Self {
        Self {
            outcome,
            text: text.into(),
        }
    }
}

impl Deref for Told {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

/// A call from its arrival to its answer. Arguments the schema refuses never get this far: rmcp
/// answers them itself, uncounted.
pub struct Call {
    tool: &'static str,
    started: Instant,
    asked_ms: AtomicU64,
}

impl Call {
    #[must_use]
    pub fn start(tool: &'static str) -> Self {
        Self {
            tool,
            started: Instant::now(),
            asked_ms: AtomicU64::new(0),
        }
    }

    /// Waits for the person. That time is theirs, not the server's, and would hide a slow backend.
    pub async fn asking<T>(&self, answer: impl Future<Output = T>) -> T {
        let since = Instant::now();
        let answer = answer.await;
        let ms = u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.asked_ms.fetch_add(ms, Ordering::Relaxed);
        answer
    }

    /// Counts the call and hands its answer to rmcp. `Err` becomes a tool error.
    #[must_use]
    pub fn done(self, metrics: &Metrics, out: Result<Told, Told>) -> CallToolResult {
        let asked = Duration::from_millis(self.asked_ms.into_inner());
        let took = self.started.elapsed().saturating_sub(asked);
        let (Ok(told) | Err(told)) = &out;
        metrics.answered(self.tool, told.outcome, told.text.len(), took);
        match out {
            Ok(told) => CallToolResult::success(vec![ContentBlock::text(told.text)]),
            Err(told) => CallToolResult::error(vec![ContentBlock::text(told.text)]),
        }
    }
}
