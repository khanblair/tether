//! Quality gate runs after a turn's file edits and their reports in the transcript.

use std::sync::Arc;

use tether_types::{CoreEvent, MessagePart};

use super::{ToolLoop, ToolLoopContext};
use crate::quality::{self, GateReport, PendingChange};

impl ToolLoop {
    pub(super) async fn finish_quality(
        &self,
        context: &mut ToolLoopContext<'_>,
        request: &mut tether_providers::ChatRequest,
        changes: Vec<PendingChange>,
        last_call_id: &tether_types::ToolCallId,
    ) {
        let result = Arc::clone(&self.quality).run(changes).await;
        let Ok(report) = result else {
            return;
        };
        if !report.report.findings.is_empty() {
            append_quality_text(context, request, &report);
        }
        emit_quality_event(context, last_call_id, &report);
    }
}

fn append_quality_text(
    context: &mut ToolLoopContext<'_>,
    request: &mut tether_providers::ChatRequest,
    report: &GateReport,
) {
    let Some(message) = request.messages.last_mut() else {
        return;
    };
    let text = format!(
        "Quality report ({}):\n{}\nFix block findings before you commit.",
        report.report.render_summary(),
        report.report.render_for_model(20)
    );
    message.parts.push(MessagePart::Text { text });
    // Ignoring a failed save is safe: the report is already in this exchange's
    // request, and only its stored copy is lost.
    drop(
        context
            .store
            .replace_message_parts(&message.id, &message.parts),
    );
}

fn emit_quality_event(
    context: &ToolLoopContext<'_>,
    tool_call_id: &tether_types::ToolCallId,
    report: &GateReport,
) {
    let Some(sink) = context.sink else {
        return;
    };
    sink.on_event(CoreEvent::QualityReport {
        session_id: context.session_id.clone(),
        tool_call_id: tool_call_id.clone(),
        counts: tether_types::QualityCounts {
            info: count_u32(report.report.counts.info),
            warn: count_u32(report.report.counts.warn),
            block: count_u32(report.report.counts.block),
        },
        findings: quality::findings_to_records(&report.report.findings),
        skipped: report.skipped,
    });
}

fn count_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}
