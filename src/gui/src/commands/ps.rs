//! Lists what is running.

use std::path::Path;

use super::{Command, Output, Session, Takes, failed};
use crate::listing::{GREEN, GREY, short};
use crate::text::plain;

pub const COMMAND: Command =
    Command { name: "ps", description: "list what is running", takes: Takes::Nothing, run };

fn run(session: &mut Session, _: &[&str]) -> Output {
    let processes = match session.machine.processes() {
        Ok(processes) => processes,
        Err(error) => return failed(Path::new("/proc"), &error),
    };
    let mut lines = vec![vec![("  ID  MEMORY    TIME  NAME".into(), GREY)]];
    // Programs first; the rest are parts of the kernel.
    let (kernel, programs): (Vec<_>, Vec<_>) = processes.iter().partition(|process| process.kernel);
    for process in programs.into_iter().chain(kernel) {
        let memory = if process.kernel { "-".into() } else { short(process.memory) };
        let time = format!("{}:{:02}", process.time / 60, process.time % 60);
        let color = if process.kernel { GREY } else { GREEN };
        let mut line = plain(format!("{:>4}  {memory:>6}  {time:>6}  ", process.id));
        line.push((process.name.clone(), color));
        lines.push(line);
    }
    Output { lines, ..Output::default() }
}

#[cfg(test)]
mod tests {
    use crate::commands::tests::{run_line, text};

    #[test]
    fn programs_come_before_the_kernel() {
        let lines = text(&run_line("ps"));
        assert_eq!(lines[0], "  ID  MEMORY    TIME  NAME");
        assert_eq!(lines[1], "   1   5,0Mi    1:15  gui");
        assert_eq!(lines[2], "  12       -    0:00  kworker/0");
    }
}
