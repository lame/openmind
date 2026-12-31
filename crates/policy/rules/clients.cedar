
// Clients act for themselves, and for those they look after.

@id("clients.own")
permit (principal is Person, action in Action::"of.owner", resource)
when { resource has owner && resource.owner == principal };

@id("clients.family")
permit (principal is Person, action in Action::"of.family", resource)
when { resource.guardians.contains(principal) };

// Whoever pays for a membership can also stop it.
@id("clients.payer")
permit (principal is Person, action in Action::"of.family", resource)
when { resource.payers.contains(principal) };

// Free times are for everyone to see, unless they are for someone.
@id("clients.free-times")
permit (principal, action == Action::"list_free_times", resource)
unless { principal is Agent || resource has owner };
