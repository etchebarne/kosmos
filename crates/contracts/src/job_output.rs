use crate::agents::{AgentJob, AgentJobOutput};

/// Folds a streamed chunk into a job snapshot. Offsets make it idempotent: a chunk the
/// snapshot already holds is skipped, and a gap leaves the job untouched until the next snapshot.
pub fn apply_job_output(job: &AgentJob, chunk: &AgentJobOutput) -> AgentJob {
    match fresh_output(job, chunk) {
        Some(fresh) if !fresh.is_empty() => AgentJob { output: format!("{}{fresh}", job.output), ..job.clone() },
        _ => job.clone(),
    }
}

/// The part of the chunk the job doesn't hold yet; none for another job's chunk or one past a gap.
fn fresh_output<'a>(job: &AgentJob, chunk: &'a AgentJobOutput) -> Option<&'a str> {
    if chunk.job_id != job.id {
        return None;
    }
    let end = job.output_start.checked_add(utf16_len(&job.output))?;
    let held = end.checked_sub(chunk.offset)?;
    Some(after_utf16(&chunk.data, held))
}

/// The server counts offsets as JavaScript does, in UTF-16 code units, not bytes or chars.
pub fn utf16_len(text: &str) -> u64 {
    text.chars().map(|char| char.len_utf16() as u64).sum()
}

/// The byte index `units` UTF-16 code units into `text`; the end when that falls beyond it, and
/// none inside a character, which only a stream out of step with the job's could ask for.
pub fn byte_at_utf16(text: &str, units: u64) -> Option<usize> {
    let mut passed = 0;
    for (index, char) in text.char_indices() {
        if passed >= units {
            return (passed == units).then_some(index);
        }
        passed += char.len_utf16() as u64;
    }
    Some(text.len())
}

fn after_utf16(text: &str, units: u64) -> &str {
    byte_at_utf16(text, units).map_or("", |index| &text[index..])
}
