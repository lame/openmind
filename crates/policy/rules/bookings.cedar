
// The desk of a studio sees who comes and checks them in, and looks after the private sessions.
@id("bookings.desk")
permit (
  principal is Person,
  action in [
    Action::"answer_request",
    Action::"ask_for_substitute",
    Action::"check_in",
    Action::"end_standing_time",
    Action::"get_client_form",
    Action::"get_roster",
    Action::"get_visit_address",
    Action::"list_client_forms",
    Action::"list_client_places",
    Action::"list_notes",
    Action::"mark_no_show",
    Action::"move_appointment_for_client",
    Action::"set_travel_time",
    Action::"stop_substitute",
    Action::"undo_check_in",
    Action::"write_note"
  ],
  resource
)
when { principal.holds["bookings.edit"].containsAny(resource.places) };

// So does whoever leads the class or teaches the client, and still works there. Being on a class
// alone gives nothing.
@id("bookings.lead")
permit (
  principal is Person,
  action in [
    Action::"answer_substitute",
    Action::"ask_for_substitute",
    Action::"check_in",
    Action::"end_standing_time",
    Action::"get_client_form",
    Action::"get_roster",
    Action::"get_visit_address",
    Action::"list_client_forms",
    Action::"list_client_places",
    Action::"list_notes",
    Action::"mark_no_show",
    Action::"set_travel_time",
    Action::"stop_substitute",
    Action::"undo_check_in",
    Action::"write_note"
  ],
  resource
)
when {
  resource.leads.contains(principal)
  && principal.holds["schedule.view"].containsAny(resource.places)
};

// The scan of a signed form goes only by someone who may read about health.
@id("bookings.form-scans")
permit (principal is Person, action == Action::"remove_form_scan", resource)
when {
  principal.holds["people.sensitive"].containsAny(resource.places)
  && (principal.holds["bookings.edit"].containsAny(resource.places)
    || resource.leads.contains(principal)
    && principal.holds["schedule.view"].containsAny(resource.places))
};

// An instructor gives away only their own time.
@id("bookings.own-calendar")
permit (
  principal is Person,
  action in [Action::"answer_request", Action::"move_appointment_for_client"],
  resource
)
when {
  resource.leads.contains(principal)
  && principal.holds["schedule.view"].containsAny(resource.places)
  && resource has calendar
  && resource.calendar == principal
};

// Whoever sees and plans the classes also looks for someone to give one.
@id("bookings.planner")
permit (
  principal is Person,
  action in [Action::"ask_for_substitute", Action::"stop_substitute"],
  resource
)
when {
  principal.holds["schedule.edit"].containsAny(resource.places)
  && principal.holds["schedule.view"].containsAny(resource.places)
};
