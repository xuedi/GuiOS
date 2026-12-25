//! Shows how full the disk is.

use std::path::Path;

use super::{Command, Output, Session, Takes, failed};
use crate::listing::{GREEN, RED, short};
use crate::text::plain;

pub const COMMAND: Command =
    Command { name: "df", description: "show how full the disk is", takes: Takes::Nothing, run };

fn run(session: &mut Session, _: &[&str]) -> Output {
    match session.machine.space() {
        Ok(Some(space)) => {
            let total = space.used + space.free;
            let percent = (space.used * 100).div_ceil(total.max(1));
            let color = if percent < 90 { GREEN } else { RED };
            let mut line = plain("/data  ");
            line.push((format!("{percent}% used"), color));
            let [used, free, total] = [space.used, space.free, total].map(short);
            line.extend(plain(format!("  {used} of {total}, {free} free")));
            Output { lines: vec![line], ..Output::default() }
        }
        Ok(None) => Output::line("there is no disk: /data is lost when you turn GuiOS off"),
        Err(error) => failed(Path::new("/data"), &error),
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::tests::{run_line, text};

    #[test]
    fn shows_used_and_free_space() {
        assert_eq!(text(&run_line("df")), ["/data  25% used  300Mi of 1,2Gi, 900Mi free"]);
    }
}
