//! Stopping a send command's run when the server ends
//! (`docs/block-view-wire.md`, "When the server stops").
//!
//! The run has a process group of its own, so that Cancel can signal it, and
//! the signals a terminal sends to the server don't reach it. The standard
//! library has no way to catch a signal, and the workspace forbids unsafe
//! code. So the server catches none. For each run it starts a second shell, in
//! a group of its own, and holds the writing end of that shell's standard
//! input. The operating system closes it however the server ends.

use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, Command, Stdio};

/// The watchdog's script. It reads the run's process group, then waits for a
/// second line, which says that the run is over. If its input closes instead,
/// the server has ended during the run, which is stopped as Cancel stops it:
/// SIGTERM to the group, and SIGKILL ten seconds later if the group still has
/// a process in it.
const SCRIPT: &str = r#"
read -r group || exit 0
read -r over && exit 0
kill -s TERM -- "-$group" || exit 0
for second in 1 2 3 4 5 6 7 8 9 10; do
    sleep 1
    kill -s 0 -- "-$group" || exit 0
done
kill -s KILL -- "-$group"
"#;

/// What the run's first shell does, given the command and the file: wait to be
/// told to go ([`open`]), then become `sh -c COMMAND omega-send FILE`, with
/// nothing on standard input. If its input closes first, the command never
/// starts. So a server that ends before the watchdog knows the run's group
/// leaves nothing running.
pub const GATE: &str = r#"read -r omega_go || exit 1; exec sh -c "$1" omega-send "$2" < /dev/null"#;

/// Let the command start.
pub fn open(mut gate: ChildStdin) {
    // A failure means the shell has gone already, which `wait` reports.
    let _ = writeln!(gate, "go");
}

/// The watchdog of one run. Dropping it without [`Watchdog::dismiss`] closes
/// its input, which stops the run it was told to watch, if any.
pub struct Watchdog(Child);

impl Watchdog {
    pub fn start() -> io::Result<Self> {
        Command::new("sh")
            .args(["-c", SCRIPT, "omega-watchdog"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // Out of reach of the signals sent to the server's group.
            .process_group(0)
            .spawn()
            .map(Self)
    }

    /// Tell it which process group to stop if the server ends.
    pub fn watch(&mut self, group: u32) -> io::Result<()> {
        let input = self.0.stdin.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
        writeln!(input, "{group}")
    }

    /// The run it was watching is over: have it exit, and reap it.
    pub fn dismiss(mut self) {
        if let Some(input) = self.0.stdin.as_mut() {
            let _ = writeln!(input, "over");
        }
        self.close();
    }

    /// Close its input and reap it. Without [`Watchdog::dismiss`], this is for
    /// a run that never started.
    pub fn close(mut self) {
        drop(self.0.stdin.take());
        let _ = self.0.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the held command printed, once its input is dealt with by `then`.
    fn gated(then: impl FnOnce(ChildStdin)) -> String {
        let mut shell = Command::new("sh")
            .args(["-c", GATE, "omega-gate", "echo \"ran on $1\"", "FILE"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        then(shell.stdin.take().unwrap());
        let output = shell.wait_with_output().unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    #[test]
    fn the_command_starts_when_the_gate_is_opened_and_never_if_it_closes() {
        assert_eq!(gated(open), "ran on FILE\n");
        // What a server that ends before opening it does.
        assert_eq!(gated(drop), "");
    }
}
