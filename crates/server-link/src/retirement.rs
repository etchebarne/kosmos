use rustix::process::{Pid, Signal, kill_process, test_kill_process};
use std::thread;
use std::time::{Duration, Instant};

const RETIRE: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(50);

/// Asks the server to stop and waits until it has, insisting if it takes too long.
pub(crate) fn retire(server: Pid) {
    signal(server, Signal::TERM);
    if gone(server, RETIRE) {
        return;
    }
    signal(server, Signal::KILL);
    gone(server, RETIRE);
}

fn signal(process: Pid, signal: Signal) {
    // A process that can't be signalled has already gone, which is all that was wanted of it.
    let _ = kill_process(process, signal);
}

fn gone(process: Pid, within: Duration) -> bool {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if test_kill_process(process).is_err() {
            return true;
        }
        thread::sleep(POLL);
    }
    false
}
