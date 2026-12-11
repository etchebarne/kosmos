use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};

/// Starts the command leading a process session of its own, as Node's `detached: true` does. The
/// server finds what a dead server left running by that session (`core/src/host/leftover-processes.ts`).
pub(crate) fn spawn_leading_session(command: &mut Command) -> io::Result<Child> {
    // SAFETY: the closure runs in the forked child before it execs, and makes one system call,
    // `setsid`, which is async-signal-safe; it allocates nothing and takes no lock.
    unsafe { command.pre_exec(|| rustix::process::setsid().map(drop).map_err(io::Error::from)) };
    command.spawn()
}
