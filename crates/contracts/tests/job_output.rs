//! `applyJobOutput` as `packages/core/tests/job-output.test.ts` holds it to, and where a Rust string
//! can't follow a JavaScript one.

use kosmos_contracts::*;

fn job(output: &str, output_start: u64) -> AgentJob {
    AgentJob { id: "j".to_owned(), kind: AgentJobKind::Install, command: "x".to_owned(), phase: AgentJobPhase::Running, exit_code: None, output: output.to_owned(), output_start }
}

fn chunk(offset: u64, data: &str) -> AgentJobOutput {
    AgentJobOutput { agent_id: AgentId::Claude, job_id: "j".to_owned(), offset, data: data.to_owned() }
}

#[test]
fn appends_contiguous_chunks() {
    assert_eq!(apply_job_output(&job("abc", 0), &chunk(3, "de")).output, "abcde");
}

#[test]
fn skips_what_the_snapshot_already_holds() {
    assert_eq!(apply_job_output(&job("abc", 0), &chunk(1, "bcd")).output, "abcd");
    assert_eq!(apply_job_output(&job("abc", 0), &chunk(0, "ab")), job("abc", 0));
}

#[test]
fn ignores_gaps_and_other_jobs() {
    assert_eq!(apply_job_output(&job("abc", 0), &chunk(9, "z")), job("abc", 0));
    let other = AgentJobOutput { job_id: "other".to_owned(), ..chunk(3, "d") };
    assert_eq!(apply_job_output(&job("abc", 0), &other), job("abc", 0));
}

#[test]
fn offsets_count_utf16_code_units_as_the_server_does() {
    let held = job("a😀", 10);
    assert_eq!(apply_job_output(&held, &chunk(13, "b")).output, "a😀b");
    assert_eq!(apply_job_output(&held, &chunk(11, "😀b")).output, "a😀b");
    assert_eq!(apply_job_output(&held, &chunk(12, "b")), held);
}

#[test]
fn the_same_chunk_twice_is_the_chunk_once() {
    let once = apply_job_output(&job("", 0), &chunk(0, "é😀"));
    assert_eq!(apply_job_output(&once, &chunk(0, "é😀")), once);
}

// JavaScript would append the half character left; a Rust string can't hold one, so the job waits
// for its next snapshot as it does past a gap.
#[test]
fn a_chunk_cut_inside_a_character_is_left_out() {
    let held = job("ab", 0);
    assert_eq!(apply_job_output(&held, &chunk(1, "😀c")), held);
}

#[test]
fn offsets_past_what_a_u64_holds_leave_the_job_alone() {
    let held = job("abc", u64::MAX);
    assert_eq!(apply_job_output(&held, &chunk(u64::MAX, "abcd")), held);
}
