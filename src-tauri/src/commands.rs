//! The command line: `breaksmith mini` and so on, sent to the running app.

const HELP: &str = include_str!("help.txt");

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Command {
    pub name: String,
    pub title: Option<String>,
    pub text: Option<String>,
    pub wait: Option<String>,
    pub duration: Option<String>,
    pub noskip: bool,
}

const NAMES: [&str; 14] = [
    "help", "version", "logs", "reset", "pause", "resume", "toggle", "postpone", "skip", "finish",
    "mini", "long", "last", "preferences",
];

impl Command {
    /// Reads the arguments after the program name. No command means help.
    pub fn parse(arguments: &[String]) -> Option<Self> {
        let mut arguments = arguments.iter().skip_while(|argument| argument.starts_with("--"));
        let name = arguments.next().cloned().unwrap_or_else(|| "help".into());
        if !NAMES.contains(&name.as_str()) {
            crate::error!("command '{name}' is not supported");
            return None;
        }
        let mut command = Self { name: name.clone(), ..Self::default() };
        while let Some(option) = arguments.next() {
            match (option.as_str(), name.as_str()) {
                ("--title" | "-T", "mini" | "long") => command.title = arguments.next().cloned(),
                ("--text" | "-t", "long") => command.text = arguments.next().cloned(),
                ("--wait" | "-w", "mini" | "long") => command.wait = arguments.next().cloned(),
                ("--noskip" | "-n", "mini" | "long") => command.noskip = true,
                ("--duration" | "-d", "pause") => command.duration = arguments.next().cloned(),
                _ => crate::error!("option '{option}' is not valid for command '{name}'"),
            }
        }
        Some(command)
    }

    /// The answer of commands that need no running app.
    pub fn answer(&self) -> Option<String> {
        match self.name.as_str() {
            "help" => Some(HELP.trim_end().into()),
            "version" => Some(format!("Breaksmith version {}", env!("CARGO_PKG_VERSION"))),
            "logs" => Some(crate::paths::log_file().display().to_string()),
            _ => None,
        }
    }
}

/// Reads 90, 1h30m, 2h or 45m as milliseconds.
pub fn parse_duration(text: &str) -> Option<i64> {
    let text = text.to_ascii_lowercase();
    let number = |digits: &str| -> Option<i64> {
        let is_number = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
        is_number.then(|| digits.parse().ok()).flatten()
    };
    let minutes = if let Some(minutes) = number(&text) {
        minutes
    } else {
        let (hours, rest) = match text.split_once('h') {
            Some((hours, rest)) => (number(hours)?, rest),
            None => (0, text.as_str()),
        };
        let minutes = if rest.is_empty() { 0 } else { number(rest.strip_suffix('m')?)? };
        hours.checked_mul(60)?.checked_add(minutes)?
    };
    minutes.checked_mul(60_000).filter(|duration| *duration > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &[&str]) -> Option<Command> {
        Command::parse(&line.iter().map(|part| part.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn reads_commands_and_their_options() {
        assert_eq!(parse(&[]).unwrap().name, "help");
        assert_eq!(parse(&["foo"]), None);
        assert_eq!(parse(&["pause", "-d", "until-morning"]).unwrap().duration.unwrap(), "until-morning");
        let command = parse(&["--flag=value", "mini", "-T", "test", "--noskip", "-t", "no"]).unwrap();
        assert_eq!(command, Command {
            name: "mini".into(), title: Some("test".into()), noskip: true, ..Command::default()
        });
    }

    #[test]
    fn reads_durations() {
        for (text, minutes) in [("60", 60), ("4h39m", 279), ("4H39M", 279), ("60m", 60), ("184h", 11040)] {
            assert_eq!(parse_duration(text), Some(minutes * 60_000), "{text}");
        }
        for text in ["", "0", "0h", "0m", "0h0m", "h", "m", "foo4h39mbar", "4h39mbar", "10i20k", "-5", "4h5"] {
            assert_eq!(parse_duration(text), None, "{text}");
        }
    }

    #[test]
    fn helps_with_every_command() {
        for name in NAMES {
            assert!(HELP.contains(&format!("breaksmith {name}")), "{name}");
        }
    }
}
