// A rule that stops something says in @answer what the caller can do about it.

@id("anyone")
permit (principal, action in Action::"open.anyone", resource)
unless { principal is Agent };

@id("signed-in")
permit (principal is Person, action in Action::"open.signed_in", resource);

@id("own")
permit (principal is Person, action in Action::"own", resource)
when { resource has owner && resource.owner == principal };

@id("own-held-back") @answer("second_factor")
forbid (
  principal,
  action in Action::"own",
  resource
)
when {
  (principal is Person && principal.held_back)
  || (principal is Agent && principal.person.held_back)
};

@id("work-held-back") @answer("second_factor")
forbid (
  principal,
  action in [
    Action::"get_change_set",
    Action::"apply_changes",
    Action::"refuse_changes",
    Action::"start_my_email",
    Action::"finish_my_email",
    Action::"make_my_main_email",
    Action::"remove_my_email",
    Action::"get_access_asked",
    Action::"allow_agent",
    Action::"create_api_key"
  ],
  resource
)
when {
  (principal is Person && principal.held_back)
  || (principal is Agent && principal.person.held_back)
};

@id("our-pages") @answer("on_our_pages")
forbid (principal, action in Action::"pages.ours", resource)
when { context.elsewhere };

@id("fresh") @answer("fresh_sign_in")
forbid (principal, action in Action::"step.fresh", resource)
unless { context.strength >= 1 };

@id("strong") @answer("strong_sign_in")
forbid (principal, action in Action::"step.strong", resource)
unless { context.strength >= 2 };

@id("people-only") @answer("person_only")
forbid (principal is Agent, action in Action::"people.only", resource);

@id("serious") @answer("person_agrees")
forbid (principal is Agent, action in Action::"risk.serious", resource)
unless { context.agreed };
