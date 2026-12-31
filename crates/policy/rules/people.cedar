
// Notes about clients. Managers may change all of them, and whoever may read about health is one.
@id("notes.manager")
permit (
  principal is Person,
  action in [Action::"change_note", Action::"remove_note"],
  resource
)
when {
  resource has writing
  && principal.holds["bookings.edit"].containsAny(resource.places)
  && principal.holds["people.sensitive"].containsAny(resource.places)
};

// Others change what they wrote, as long as it is still for them to read.
@id("notes.author-desk")
permit (
  principal is Person,
  action in [Action::"change_note", Action::"remove_note"],
  resource
)
when {
  resource has writing
  && resource.writing has author
  && resource.writing.author == principal
  && resource.writing.audience == "all_staff"
  && !resource.writing.sensitive
  && principal.holds["bookings.edit"].containsAny(resource.places)
};

@id("notes.author-lead")
permit (
  principal is Person,
  action in [Action::"change_note", Action::"remove_note"],
  resource
)
when {
  resource has writing
  && resource.writing has author
  && resource.writing.author == principal
  && resource.writing.audience != "managers"
  && resource.leads.contains(principal)
  && (principal.holds["schedule.view"].containsAny(resource.places)
    || principal.holds["bookings.edit"].containsAny(resource.places))
};

// Never through an agent, whoever let it in. One that lacks the scope hears only that, or the answer
// would tell which notes are about health.
@id("notes.health") @answer("not_found")
forbid (
  principal is Agent,
  action in [Action::"change_note", Action::"remove_note"],
  resource
)
when {
  resource has writing
  && resource.writing.sensitive
  && principal.scopes.contains("edit_people")
};

// Time cards. Everyone who works in a studio has their own there.
@id("time-cards.own")
permit (
  principal is Person,
  action in [
    Action::"get_time_card",
    Action::"get_week_plan",
    Action::"remove_time_line",
    Action::"save_time_line",
    Action::"send_week"
  ],
  resource
)
when {
  resource has owner
  && resource.owner == principal
  && principal.holds["tasks.edit"].containsAny(resource.places)
};

@id("time-cards.see")
permit (
  principal is Person,
  action in [Action::"get_time_card", Action::"get_week_plan"],
  resource
)
when { principal.holds["team.view"].containsAny(resource.places) };

@id("time-cards.write")
permit (
  principal is Person,
  action in [Action::"remove_time_line", Action::"save_time_line", Action::"send_week"],
  resource
)
when { principal.holds["team.edit"].containsAny(resource.places) };

// The hours of others are about pay.
@id("time-cards.agent")
forbid (
  principal is Agent,
  action in [Action::"get_time_card", Action::"get_week_plan"],
  resource
)
unless {
  principal.scopes.contains("read_money")
  || resource has owner && resource.owner == principal.person
};

// Pay. Nobody but an owner or an admin says what they themselves are paid.
@id("pay.others")
permit (
  principal is Person,
  action in [
    Action::"add_pay_extra",
    Action::"agree_pay",
    Action::"end_pay_terms",
    Action::"hold_pay",
    Action::"mark_pay_paid",
    Action::"release_pay",
    Action::"remove_pay_extra"
  ],
  resource
)
when { principal.holds["pay.edit"].containsAny(resource.places) }
unless { resource has owner && resource.owner == principal };

@id("pay.own")
permit (
  principal is Person,
  action in [
    Action::"add_pay_extra",
    Action::"agree_pay",
    Action::"end_pay_terms",
    Action::"hold_pay",
    Action::"mark_pay_paid",
    Action::"release_pay",
    Action::"remove_pay_extra"
  ],
  resource
)
when {
  principal.holds["pay.edit"].containsAny(resource.places)
  && principal.holds["roles.edit"].contains(Place::"company")
};

// A discount code is there for whoever does marketing where its seller sells.
@id("codes.marketing")
permit (principal is Person, action == Action::"set_plan_of_code", resource)
when { principal.holds["marketing.edit"].containsAny(resource.places) };
