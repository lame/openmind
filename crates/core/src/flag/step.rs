//! What a person changes about a flag in one environment. Each step says what they mean, so two
//! people can change different things, and a change can be written down now and made later.

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Chosen, Gradual, Needed, Rule, Serve, Setting};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum FlagStep {
    TurnOn,
    TurnOff,
    /// What everyone gets while it is off.
    SetOff {
        variation: String,
    },
    /// What those get whom no rule fits.
    SetOtherwise {
        serve: Serve,
    },
    AddRule {
        rule: Rule,
        /// Its place, from 0. Without it, the last.
        #[serde(default)]
        place: Option<usize>,
    },
    /// Replaces the rule with the same id.
    ChangeRule {
        rule: Rule,
    },
    RemoveRule {
        rule_id: String,
    },
    MoveRule {
        rule_id: String,
        place: usize,
    },
    /// Gives a named visitor this variation, whatever they had before.
    Choose {
        chosen: Chosen,
    },
    /// Treats a named visitor like everyone else again.
    Unchoose {
        kind: String,
        key: String,
    },
    SetNeeds {
        needs: Vec<Needed>,
    },
    /// Draws everyone anew.
    DrawAgain,
    /// Ends a gradual change with everyone on the old variation. Without a rule, that of everyone else.
    GoBack {
        #[serde(default)]
        rule_id: Option<String>,
    },
    /// Holds a gradual change at the share it has now.
    Hold {
        #[serde(default)]
        rule_id: Option<String>,
    },
    /// Lets a gradual change that was held go on from the share it has.
    GoOn {
        #[serde(default)]
        rule_id: Option<String>,
    },
    /// Everything at once, such as what it was before or what it is in the other environment.
    Replace {
        setting: Box<Setting>,
    },
}

/// A step speaks of a rule that is not there, or of a gradual change where there is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoSuchRule;

/// All of them, one after the other, or none. What comes out may still be wrong, so it is checked
/// afterwards.
pub fn apply(setting: &Setting, steps: &[FlagStep], now: Timestamp) -> Result<Setting, NoSuchRule> {
    let mut setting = setting.clone();
    for step in steps {
        change(&mut setting, step.clone(), now)?;
    }
    Ok(setting)
}

fn change(setting: &mut Setting, step: FlagStep, now: Timestamp) -> Result<(), NoSuchRule> {
    match step {
        FlagStep::TurnOn => setting.is_on = true,
        FlagStep::TurnOff => setting.is_on = false,
        FlagStep::SetOff { variation } => setting.off = variation,
        FlagStep::SetOtherwise { serve } => {
            setting.otherwise = begun(serve, Some(&setting.otherwise), now);
        }
        FlagStep::SetNeeds { needs } => setting.needs = needs,
        FlagStep::DrawAgain => setting.draw = setting.draw.saturating_add(1),
        FlagStep::Replace { setting: other } => {
            // The draw goes on from here, so what was drawn anew does not come back.
            let draw = setting.draw.max(other.draw);
            *setting = Setting { draw, ..*other };
        }
        FlagStep::Choose { chosen } => {
            unchoose(setting, &chosen.kind, &chosen.key);
            setting.chosen.push(chosen);
        }
        FlagStep::Unchoose { kind, key } => unchoose(setting, &kind, &key),
        step @ (FlagStep::AddRule { .. }
        | FlagStep::ChangeRule { .. }
        | FlagStep::RemoveRule { .. }
        | FlagStep::MoveRule { .. }
        | FlagStep::GoBack { .. }
        | FlagStep::Hold { .. }
        | FlagStep::GoOn { .. }) => return change_rules(setting, step, now),
    }
    Ok(())
}

fn unchoose(setting: &mut Setting, kind: &str, key: &str) {
    setting
        .chosen
        .retain(|chosen| chosen.kind != kind || chosen.key != key);
}

fn change_rules(setting: &mut Setting, step: FlagStep, now: Timestamp) -> Result<(), NoSuchRule> {
    match step {
        FlagStep::AddRule { mut rule, place } => {
            rule.serve = begun(rule.serve, None, now);
            put(setting, rule, place.unwrap_or(usize::MAX));
        }
        FlagStep::ChangeRule { mut rule } => {
            let before = find(setting, &rule.id)?;
            rule.serve = begun(rule.serve, Some(&before.serve), now);
            *before = rule;
        }
        FlagStep::RemoveRule { rule_id } => {
            take(setting, &rule_id)?;
        }
        FlagStep::MoveRule { rule_id, place } => {
            let rule = take(setting, &rule_id)?;
            put(setting, rule, place);
        }
        FlagStep::GoBack { rule_id } => {
            let serve = serve(setting, rule_id.as_deref())?;
            let variation = gradual(serve)?.from.clone();
            *serve = Serve::One { variation };
        }
        FlagStep::Hold { rule_id } => {
            let gradual = gradual(serve(setting, rule_id.as_deref())?)?;
            gradual.held_at.get_or_insert(now);
        }
        FlagStep::GoOn { rule_id } => {
            let gradual = gradual(serve(setting, rule_id.as_deref())?)?;
            *gradual = gradual.gone_on(now);
        }
        FlagStep::TurnOn
        | FlagStep::TurnOff
        | FlagStep::SetOff { .. }
        | FlagStep::SetOtherwise { .. }
        | FlagStep::SetNeeds { .. }
        | FlagStep::DrawAgain
        | FlagStep::Replace { .. }
        | FlagStep::Choose { .. }
        | FlagStep::Unchoose { .. } => {}
    }
    Ok(())
}

/// A gradual change starts when it is made, at the earliest. One that waited for its hour or for a
/// second person would otherwise begin in the middle, or reach everyone at once. One that already
/// runs in this place, or that is held, keeps its start.
fn begun(serve: Serve, before: Option<&Serve>, now: Timestamp) -> Serve {
    let Serve::Gradual(mut gradual) = serve else {
        return serve;
    };
    let runs = matches!(before, Some(Serve::Gradual(old)) if old.starts_at == gradual.starts_at);
    if !runs && gradual.held_at.is_none() {
        gradual.starts_at = gradual.starts_at.max(now);
    }
    Serve::Gradual(gradual)
}

fn find<'a>(setting: &'a mut Setting, id: &str) -> Result<&'a mut Rule, NoSuchRule> {
    let mut rules = setting.rules.iter_mut();
    rules.find(|rule| rule.id == id).ok_or(NoSuchRule)
}

fn take(setting: &mut Setting, id: &str) -> Result<Rule, NoSuchRule> {
    let place = setting.rules.iter().position(|rule| rule.id == id);
    Ok(setting.rules.remove(place.ok_or(NoSuchRule)?))
}

fn put(setting: &mut Setting, rule: Rule, place: usize) {
    let place = place.min(setting.rules.len());
    setting.rules.insert(place, rule);
}

fn serve<'a>(setting: &'a mut Setting, rule: Option<&str>) -> Result<&'a mut Serve, NoSuchRule> {
    match rule {
        Some(id) => Ok(&mut find(setting, id)?.serve),
        None => Ok(&mut setting.otherwise),
    }
}

fn gradual(serve: &mut Serve) -> Result<&mut Gradual, NoSuchRule> {
    match serve {
        Serve::Gradual(gradual) => Ok(gradual),
        Serve::One { .. } | Serve::Split { .. } => Err(NoSuchRule),
    }
}
