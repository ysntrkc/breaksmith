//! Breaks wait while, or until, chosen apps are running.

use crate::settings::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Rule {
    #[default]
    Pause,
    Resume,
}

#[derive(Default)]
pub struct Exclusions {
    /// The first active rule; only that one counts.
    active: Option<(Rule, Vec<String>)>,
    pub is_on: bool,
    pub next_check: Option<i64>,
}

impl Exclusions {
    pub fn configure(&mut self, settings: &Settings, now: i64) {
        self.active = settings.get("appExclusions").as_array().and_then(|rules| {
            let rule = rules.iter().find(|rule| rule["active"].as_bool() == Some(true))?;
            let commands = rule["commands"].as_array()?;
            let commands = commands.iter().filter_map(|command| command.as_str().map(String::from));
            let kind = if rule["rule"] == "resume" { Rule::Resume } else { Rule::Pause };
            Some((kind, commands.collect()))
        });
        self.next_check = self.active.is_some().then_some(now);
        self.reset();
    }

    pub fn stop(&mut self) {
        self.next_check = None;
    }

    pub fn reset(&mut self) {
        self.is_on = self.active.is_some() && self.rule() == Rule::Resume;
    }

    pub fn rule(&self) -> Rule {
        self.active.as_ref().map(|(rule, _)| *rule).unwrap_or_default()
    }

    pub fn commands(&self) -> &[String] {
        self.active.as_ref().map(|(_, commands)| commands.as_slice()).unwrap_or_default()
    }

    /// Tells whether an app of the rule just started or the last one just ended.
    pub fn check(&mut self, settings: &Settings, now: i64, is_running: bool) -> Option<bool> {
        self.next_check = Some(now + settings.ms("appExclusionsCheckInterval").max(500));
        let changed = is_running != self.is_on;
        self.is_on = is_running;
        changed.then_some(is_running)
    }

    pub fn is_blocking(&self) -> bool {
        self.active.is_some() && self.is_on == (self.rule() == Rule::Pause)
    }
}
