
// Actions that take more for one thing, or for one input, than for another. Each says what it takes.
@id("takes.there")
permit (principal is Person, action in Action::"takes.there", resource)
when { resource has takes && principal.there.containsAll(resource.takes) };

@id("takes.anywhere")
permit (principal is Person, action in Action::"takes.anywhere", resource)
when { resource has takes && principal.anywhere.containsAll(resource.takes) };

@id("takes.scopes")
forbid (principal is Agent, action in Action::"by.about", resource)
unless { principal.scopes.containsAll(resource.scopes) };

// Nobody gives a role that is above their own, takes one away, or touches how an owner signs in
// without being one.
@id("takes.role")
forbid (principal is Person, action in Action::"by.about", resource)
unless { principal.gives_it };

// Some of it only counts when it is held for the whole company, not for one studio.
@id("takes.company")
forbid (principal is Person, action in Action::"by.about", resource)
unless { principal.company.containsAll(resource.takes_company) };

// For what gives a lot of power, such as how a colleague is reached: with that, one can soon sign in as
// them.

@id("takes.strong") @answer("strong_sign_in")
forbid (principal is Person, action in Action::"by.about", resource)
when { resource.needs_strong }
unless { context.strength >= 2 };

@id("takes.person") @answer("person_only")
forbid (principal is Agent, action in Action::"by.about", resource)
when { resource.needs_person }
unless { resource has proposed_by && resource.proposed_by != principal };

@id("takes.serious") @answer("person_agrees")
forbid (principal is Agent, action in Action::"by.about", resource)
when { resource.serious }
unless { context.agreed };

// The only owner could never come in again.
@id("accounts.oneself")
forbid (
  principal is Person,
  action in [Action::"block_sign_in", Action::"reset_second_factor"],
  resource
)
when { resource has owner && resource.owner == principal };

// What someone proposed, or let a program do, is for them and for who runs the company.
@id("agents.see")
permit (
  principal is Person,
  action in [
    Action::"apply_changes",
    Action::"end_grant",
    Action::"get_change_set",
    Action::"refuse_changes"
  ],
  resource
)
when {
  resource has owner
  && (resource.owner == principal
    || principal.holds["company.edit"].contains(Place::"company"))
};

// An agent sees only what it proposed itself. What people propose can hold more than it may read.
// One that lacks the scope hears only that.
@id("agents.own") @answer("not_found")
forbid (
  principal is Agent,
  action in [Action::"apply_changes", Action::"get_change_set", Action::"refuse_changes"],
  resource
)
when { principal.scopes.contains("draft") }
unless { resource has proposed_by && resource.proposed_by == principal };

// Nobody but an owner or an admin gives money or credit to themselves, or to someone they book for.
@id("money.others")
forbid (
  principal is Person,
  action in [Action::"change_credit", Action::"refund_order", Action::"settle_dispute"],
  resource
)
when { resource.gains.contains(principal) }
unless { principal.holds["roles.edit"].contains(Place::"company") };

// The code of a gift card is money. Only the buyer sees it, and the desk that sold it.
@id("gift-cards.buyer")
permit (principal is Person, action == Action::"get_gift_card_code", resource)
when { resource has owner && resource.owner == principal };

@id("gift-cards.desk")
permit (principal is Person, action == Action::"get_gift_card_code", resource)
when { principal.holds["sales.create"].containsAny(resource.places) };

// Your own calendar is yours to disconnect. An app of the company takes who connects them.
@id("connections.own")
permit (principal is Person, action == Action::"disconnect_app", resource)
when {
  resource has owner
  && resource.owner == principal
  && (principal.anywhere.contains("tasks.edit")
    || principal.company.contains("connections.edit") && context.strength >= 2)
};

@id("connections.company")
permit (principal is Person, action == Action::"disconnect_app", resource)
when { principal.holds["connections.edit"].containsAny(resource.places) };
