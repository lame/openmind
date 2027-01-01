//! Reads the rules once, and answers each question with them.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;
use std::str::FromStr;
use std::sync::{Mutex, PoisonError};

use cedar_policy::{Authorizer, Decision, Entities, Entity, PolicyId, PolicySet, Request};
use openmind_core::access::{Actor, Strength};
use openmind_core::id::{Id, Person};
use openmind_core::role::RoleAt;
use openmind_ports::decide::{About, Broken, Decider, Question, Verdict};

use crate::facts::{Caller, Now, context, thing};
use crate::names::Names;

/// Every rule of this release.
pub const RULES: &str = concat!(
    include_str!("../rules/base.cedar"),
    include_str!("../rules/bookings.cedar"),
    include_str!("../rules/clients.cedar"),
    include_str!("../rules/people.cedar"),
    include_str!("../rules/takes.cedar"),
    include_str!("../rules/generated/permissions.cedar")
);
pub const ACTIONS: &str = include_str!("../rules/generated/actions.txt");

/// Every error of the engine means the same to us.
pub fn broken(error: impl fmt::Display) -> Broken {
    Broken(error.to_string())
}

#[derive(Debug)]
pub struct Rules {
    policies: PolicySet,
    /// What a rule that stops something says the caller can do about it, by the number the
    /// engine gave the rule.
    answers: BTreeMap<String, String>,
    /// Each action, with the groups it is in.
    actions: BTreeMap<String, Entity>,
    /// Those that hide what someone may not have.
    hidden: BTreeSet<String>,
    names: Names,
    engine: Authorizer,
    /// The rules that settled something since the last look. Only tests note them.
    noted: Option<Mutex<BTreeSet<String>>>,
}

/// What the rules said to one question.
struct Said {
    is_yes: bool,
    /// From the rules that stop it.
    answers: BTreeSet<String>,
}

impl Said {
    fn has(&self, answer: &str) -> bool {
        self.answers.contains(answer)
    }
}

fn read_actions(text: &str, names: &Names) -> Result<BTreeMap<String, Entity>, Broken> {
    let lines = text.lines().filter(|line| !line.starts_with('#'));
    let mut actions = BTreeMap::new();
    for line in lines {
        let (name, groups) = line.split_once(": ").ok_or_else(|| Broken(line.into()))?;
        let groups: HashSet<_> = groups.split(' ').map(|one| names.action(one)).collect();
        let action = Entity::new_no_attrs(names.action(name), groups);
        actions.insert(name.to_owned(), action);
    }
    Ok(actions)
}

/// The names of the actions in a group.
fn in_group(group: &str) -> impl Iterator<Item = &'static str> {
    let lines = ACTIONS.lines().filter_map(|line| line.split_once(": "));
    let inside = lines.filter(move |(_, groups)| groups.split(' ').any(|one| one == group));
    inside.map(|(name, _)| name)
}

impl Rules {
    /// The rules of this release.
    pub fn read() -> Result<Self, Broken> {
        Self::from_text(RULES)
    }

    /// Other rules, for the same actions. Only tests have some.
    pub fn from_text(rules: &str) -> Result<Self, Broken> {
        let policies = PolicySet::from_str(rules).map_err(broken)?;
        let answers = policies.policies().filter_map(|rule| {
            let answer = rule.annotation("answer")?;
            Some((rule.id().to_string(), answer.to_owned()))
        });
        let names = Names::read()?;
        Ok(Self {
            answers: answers.collect(),
            hidden: in_group("hidden").map(str::to_owned).collect(),
            actions: read_actions(ACTIONS, &names)?,
            policies,
            names,
            engine: Authorizer::new(),
            noted: None,
        })
    }

    /// Notes which rules settle a question. Without a rule that settled nothing of it, each answer
    /// to it stays as it is. Only tests ask for it.
    #[must_use]
    pub fn noting(self) -> Self {
        Self {
            noted: Some(Mutex::default()),
            ..self
        }
    }

    /// The `@id` of each rule that settled something since this was last asked.
    pub fn take_noted(&self) -> BTreeSet<String> {
        let noted = self.noted.as_ref().map(Mutex::lock);
        let noted = noted.map(|all| all.unwrap_or_else(PoisonError::into_inner));
        noted
            .map(|mut all| std::mem::take(&mut *all))
            .unwrap_or_default()
    }

    fn note<'a>(&self, settled: impl Iterator<Item = &'a PolicyId>) {
        let Some(noted) = &self.noted else {
            return;
        };
        let names = settled.filter_map(|id| self.policies.policy(id)?.annotation("id"));
        let mut noted = noted.lock().unwrap_or_else(PoisonError::into_inner);
        noted.extend(names.map(str::to_owned));
    }

    fn ask(&self, caller: &Caller, it: &Question<'_>, now: Now) -> Result<Said, Broken> {
        let action = self.actions.get(it.action);
        let action = action.ok_or_else(|| Broken(it.action.to_owned()))?;
        let thing = thing(it.about, &self.names)?;
        let request = Request::new(
            caller.id.clone(),
            action.uid(),
            thing.uid(),
            context(now)?,
            None,
        );
        let request = request.map_err(broken)?;
        let mut known = vec![caller.facts.clone(), action.clone(), thing];
        known.extend(caller.person.clone());
        let known = Entities::from_entities(known, None).map_err(broken)?;
        let response = self.engine.is_authorized(&request, &self.policies, &known);
        let said = response.diagnostics();
        // The engine leaves a rule out that fails, also one that would have stopped it.
        if let Some(error) = said.errors().next() {
            return Err(broken(error));
        }
        self.note(said.reason());
        let answers = said.reason().filter_map(|id| {
            let id: &str = id.as_ref();
            self.answers.get(id).cloned()
        });
        Ok(Said {
            is_yes: response.decision() == Decision::Allow,
            answers: answers.collect(),
        })
    }

    fn caller(&self, actor: &Actor, about: &About) -> Result<Caller, Broken> {
        let names = &self.names;
        match actor {
            Actor::Visitor => Ok(Caller::without_facts(&names.visitor)),
            Actor::Job(_) => Ok(Caller::without_facts(&names.job)),
            Actor::Person {
                id,
                roles,
                held_back,
                ..
            } => Caller::person(id, roles, !held_back.is_empty(), about, names),
            // A client there, whatever roles they have.
            Actor::OnSite { person, .. } => Caller::person(person, &[], false, about, names),
            Actor::Agent {
                grant,
                person,
                roles,
                held_back,
                scopes,
                ..
            } => {
                let owner = Caller::person(person, roles, !held_back.is_empty(), about, names)?;
                Caller::agent(grant.as_str(), owner, scopes, names)
            }
        }
    }

    /// An agent does no more than its person could, signed in as well as they can.
    fn may_the_owner(&self, actor: &Actor, it: &Question<'_>) -> Result<bool, Broken> {
        let Some((owner, roles)) = owner_of(actor) else {
            return Ok(true);
        };
        let owner = Caller::person(owner, roles, false, it.about, &self.names)?;
        let now = Now {
            strength: Strength::Strong,
            is_agreed: true,
            from_elsewhere: it.from_elsewhere,
        };
        Ok(self.ask(&owner, it, now)?.is_yes)
    }

    fn answer(&self, it: &Question<'_>) -> Result<Verdict, Broken> {
        let caller = self.caller(it.actor, it.about)?;
        let now = Now {
            strength: strength_of(it.actor),
            is_agreed: false,
            from_elsewhere: it.from_elsewhere,
        };
        let verdict = self.answered(&caller, it, now)?;
        if !matches!(verdict, Verdict::NotAllowed | Verdict::NotFound) {
            return Ok(verdict);
        }
        let Some(held_back) = self.held_back_caller(it.actor, it.about)? else {
            return Ok(verdict);
        };
        self.second_factor(it, &held_back)
    }

    fn answered(&self, caller: &Caller, it: &Question<'_>, now: Now) -> Result<Verdict, Broken> {
        let said = self.ask(caller, it, now)?;
        if said.has("on_our_pages") {
            return Ok(Verdict::OnOurPages);
        }
        if *it.actor == Actor::Visitor && !said.is_yes {
            return Ok(Verdict::SignIn);
        }
        let may_the_owner = self.may_the_owner(it.actor, it)?;
        if said.is_yes && may_the_owner {
            return Ok(Verdict::Yes);
        }
        let best = Now {
            strength: best_of(it.actor),
            is_agreed: true,
            ..now
        };
        let best = self.ask(caller, it, best)?;
        if may_the_owner {
            let held_back = self.held_back_caller(it.actor, it.about)?;
            self.missing(it, &said, &best, held_back.as_ref())
        } else {
            Ok(self.refused(it, &best))
        }
    }

    /// The same person with the roles that this sign-in held back.
    fn held_back_caller(&self, actor: &Actor, about: &About) -> Result<Option<Caller>, Broken> {
        let (id, held_back) = match actor {
            Actor::Person { id, held_back, .. }
            | Actor::Agent {
                person: id,
                held_back,
                ..
            } => (id, held_back),
            Actor::Visitor | Actor::OnSite { .. } | Actor::Job(_) => return Ok(None),
        };
        if held_back.is_empty() {
            return Ok(None);
        }
        Ok(Some(Caller::person(
            id,
            held_back,
            false,
            about,
            &self.names,
        )?))
    }

    /// Whether the held-back roles would let this caller through, with two factors shown.
    fn held_back_yes(&self, it: &Question<'_>, caller: &Caller, now: Now) -> Result<bool, Broken> {
        if !self.ask(caller, it, now)?.is_yes {
            return Ok(false);
        }
        let Actor::Agent { person, .. } = it.actor else {
            return Ok(true);
        };
        let owns_own_work = it.about.owner.as_ref() == Some(person)
            && in_group("own").any(|name| name == it.action);
        if owns_own_work {
            return Ok(true);
        }
        let baseline = Caller::person(person, &[], false, it.about, &self.names)?;
        Ok(!self.ask(&baseline, it, now)?.is_yes)
    }

    /// What they could do if this sign-in showed a second factor.
    fn second_factor(&self, it: &Question<'_>, caller: &Caller) -> Result<Verdict, Broken> {
        let now = Now {
            strength: Strength::Strong,
            is_agreed: true,
            from_elsewhere: it.from_elsewhere,
        };
        let said = self.ask(caller, it, now)?;
        if said.is_yes && self.held_back_yes(it, caller, now)? {
            Ok(Verdict::SecondFactor)
        } else {
            Ok(self.refused(it, &said))
        }
    }

    /// What the caller can do about it, by what the rules said now and at best.
    fn missing(
        &self,
        it: &Question<'_>,
        now: &Said,
        best: &Said,
        held_back: Option<&Caller>,
    ) -> Result<Verdict, Broken> {
        if best.has("person_only") && !best.has("not_found") {
            return Ok(Verdict::PersonOnly);
        }
        if best.is_yes {
            return Ok(missing(now));
        }
        if best.has("second_factor")
            && let Some(caller) = held_back
        {
            let best_now = Now {
                strength: Strength::Strong,
                is_agreed: true,
                from_elsewhere: it.from_elsewhere,
            };
            if self.held_back_yes(it, caller, best_now)? {
                return Ok(second_factor_for(now));
            }
        }
        Ok(self.refused(it, best))
    }

    fn refused(&self, it: &Question<'_>, best: &Said) -> Verdict {
        if best.has("not_found") {
            Verdict::NotFound
        } else if best.has("person_only") && self.hidden.contains(it.action) {
            // An agent never does it, whatever is there.
            Verdict::PersonOnly
        } else if self.is_hidden_from(it, best.is_yes) {
            Verdict::NotFound
        } else {
            Verdict::NotAllowed
        }
    }

    /// Whoever has to do with it knows that it is there.
    /// An agent hears first that it lacks a scope: that says nothing about what is there.
    fn is_hidden_from(&self, it: &Question<'_>, may_the_agent: bool) -> bool {
        let is_told = match it.actor {
            Actor::Person { id, .. } => it.about.names(id),
            Actor::OnSite { person, .. } => it.about.names(person),
            Actor::Agent { person, .. } => !may_the_agent || it.about.names(person),
            Actor::Visitor | Actor::Job(_) => true,
        };
        !is_told && self.hidden.contains(it.action)
    }
}

fn second_factor_for(now: &Said) -> Verdict {
    if now.has("fresh_sign_in") {
        Verdict::FreshSignIn
    } else {
        Verdict::SecondFactor
    }
}

/// What the caller can do about it, when they may in principle.
fn missing(said: &Said) -> Verdict {
    if said.has("person_agrees") {
        Verdict::PersonAgrees
    } else if said.has("strong_sign_in") {
        Verdict::StrongSignIn
    } else if said.has("fresh_sign_in") {
        Verdict::FreshSignIn
    } else {
        Verdict::NotAllowed
    }
}

fn owner_of(actor: &Actor) -> Option<(&Id<Person>, &[RoleAt])> {
    match actor {
        Actor::Agent { person, roles, .. } => Some((person, roles)),
        Actor::Visitor | Actor::Person { .. } | Actor::OnSite { .. } | Actor::Job(_) => None,
    }
}

fn strength_of(actor: &Actor) -> Strength {
    match actor {
        Actor::Person { strength, .. } => *strength,
        Actor::Visitor | Actor::Agent { .. } | Actor::OnSite { .. } | Actor::Job(_) => {
            Strength::Usual
        }
    }
}

/// The best sign-in this caller could show. On a website that is the code from their mailbox.
fn best_of(actor: &Actor) -> Strength {
    match actor {
        Actor::Person { .. } => Strength::Strong,
        Actor::Visitor | Actor::Agent { .. } | Actor::OnSite { .. } | Actor::Job(_) => {
            Strength::Usual
        }
    }
}

impl Decider for Rules {
    fn decide(&self, question: &Question<'_>) -> Result<Verdict, Broken> {
        let on_a_website = matches!(question.actor, Actor::OnSite { .. });
        self.answer(&Question {
            from_elsewhere: question.from_elsewhere || on_a_website,
            ..*question
        })
    }
}
