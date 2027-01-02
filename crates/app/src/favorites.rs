//! What someone has on their own home page. Which actions and pages there are, and who may open them, is
//! known to the app that shows them: here they are only names. Each asks again what it needs.

use std::collections::BTreeSet;

use openmind_contract::favorites::{GetMyFavorites, MyFavorites, SetMyFavorites};
use openmind_contract::me::Done;
use openmind_core::access::Need;
use openmind_core::slug::Slug;
use openmind_ports::repos::Repos;

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::form::Form;

/// More than fit on one screen help nobody to find one.
const MOST: usize = 24;

impl Query for GetMyFavorites {
    type Answer = MyFavorites;
    const FACTS: Facts = Facts {
        name: "get_my_favorites",
        path: "/api/v1/me/favorites",
        title: "My favorites",
        description: "The actions and pages that the person who asks chose for their home page, in their order.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MyFavorites, Stop> {
        let keys = repos.favorites().favorites(ask.person()?)?;
        Ok(MyFavorites { keys })
    }
}

impl Command for SetMyFavorites {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_my_favorites",
        path: "/api/v1/me/favorites/set",
        title: "Choose my favorites",
        description: "Replaces the actions and pages on the home page of the person who asks, or goes back to the start for their role.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            keys: Some(vec!["today".into(), "sell".into()]),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?;
        let Some(typed) = &self.keys else {
            repos.favorites().forget_favorites(person)?;
            return Ok(Done {});
        };
        let mut form = Form::default();
        form.check("keys", typed.len() <= MOST);
        let read = typed.iter().map(|key| form.take("keys", key));
        let keys: Vec<_> = read.collect::<Result<_, _>>()?;
        let each: BTreeSet<_> = keys.iter().map(Slug::as_str).collect();
        form.check("keys", each.len() == keys.len());
        form.finish()?;
        repos.favorites().set_favorites(person, &keys, ask.now)?;
        Ok(Done {})
    }
}
