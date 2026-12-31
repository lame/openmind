
// Clients book for themselves, and for those they look after.

@id("bookings.own")
permit (
  principal is Person,
  action in [
    Action::"book_session",
    Action::"cancel_booking",
    Action::"get_booking_options",
    Action::"list_my_bookings"
  ],
  resource
)
when { resource has owner && resource.owner == principal };

@id("bookings.family")
permit (
  principal is Person,
  action in [
    Action::"book_session",
    Action::"cancel_booking",
    Action::"get_booking_options",
    Action::"list_my_bookings"
  ],
  resource
)
when { resource.guardians.contains(principal) };

// The desk of a studio sees who comes and checks them in.
@id("bookings.desk")
permit (
  principal is Person,
  action in [
    Action::"check_in",
    Action::"get_roster",
    Action::"mark_no_show",
    Action::"undo_check_in"
  ],
  resource
)
when { principal.holds["bookings.edit"].containsAny(resource.places) };

// So does whoever leads the class and still works there. Being on a class alone gives nothing.
@id("bookings.lead")
permit (
  principal is Person,
  action in [
    Action::"check_in",
    Action::"get_roster",
    Action::"mark_no_show",
    Action::"undo_check_in"
  ],
  resource
)
when {
  resource.leads.contains(principal)
  && principal.holds["schedule.view"].containsAny(resource.places)
};
