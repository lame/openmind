// Made by `npm run gen`. Do not edit.

@id("at.company.edit")
permit (principal is Person, action in Action::"at.company.edit", resource)
when { principal.holds["company.edit"].containsAny(resource.places) };

@id("at.connections.edit")
permit (principal is Person, action in Action::"at.connections.edit", resource)
when { principal.holds["connections.edit"].containsAny(resource.places) };

@id("at.roles.edit")
permit (principal is Person, action in Action::"at.roles.edit", resource)
when { principal.holds["roles.edit"].containsAny(resource.places) };

@id("at.upkeep.act")
permit (principal is Person, action in Action::"at.upkeep.act", resource)
when { principal.holds["upkeep.act"].containsAny(resource.places) };

@id("at.schedule.view")
permit (principal is Person, action in Action::"at.schedule.view", resource)
when { principal.holds["schedule.view"].containsAny(resource.places) };

@id("any.schedule.view")
permit (principal is Person, action in Action::"any.schedule.view", resource)
when { !principal.holds["schedule.view"].isEmpty() };

@id("at.schedule.edit")
permit (principal is Person, action in Action::"at.schedule.edit", resource)
when { principal.holds["schedule.edit"].containsAny(resource.places) };

@id("at.offer.edit")
permit (principal is Person, action in Action::"at.offer.edit", resource)
when { principal.holds["offer.edit"].containsAny(resource.places) };

@id("at.people.view")
permit (principal is Person, action in Action::"at.people.view", resource)
when { principal.holds["people.view"].containsAny(resource.places) };

@id("any.people.view")
permit (principal is Person, action in Action::"any.people.view", resource)
when { !principal.holds["people.view"].isEmpty() };

@id("any.people.edit")
permit (principal is Person, action in Action::"any.people.edit", resource)
when { !principal.holds["people.edit"].isEmpty() };

@id("at.bookings.edit")
permit (principal is Person, action in Action::"at.bookings.edit", resource)
when { principal.holds["bookings.edit"].containsAny(resource.places) };

@id("any.bookings.edit")
permit (principal is Person, action in Action::"any.bookings.edit", resource)
when { !principal.holds["bookings.edit"].isEmpty() };

@id("at.passes.adjust")
permit (principal is Person, action in Action::"at.passes.adjust", resource)
when { principal.holds["passes.adjust"].containsAny(resource.places) };

@id("at.sales.create")
permit (principal is Person, action in Action::"at.sales.create", resource)
when { principal.holds["sales.create"].containsAny(resource.places) };

@id("any.sales.create")
permit (principal is Person, action in Action::"any.sales.create", resource)
when { !principal.holds["sales.create"].isEmpty() };

@id("at.money.refund")
permit (principal is Person, action in Action::"at.money.refund", resource)
when { principal.holds["money.refund"].containsAny(resource.places) };

@id("any.money.refund")
permit (principal is Person, action in Action::"any.money.refund", resource)
when { !principal.holds["money.refund"].isEmpty() };

@id("at.money.view")
permit (principal is Person, action in Action::"at.money.view", resource)
when { principal.holds["money.view"].containsAny(resource.places) };

@id("any.money.view")
permit (principal is Person, action in Action::"any.money.view", resource)
when { !principal.holds["money.view"].isEmpty() };

@id("at.money.edit")
permit (principal is Person, action in Action::"at.money.edit", resource)
when { principal.holds["money.edit"].containsAny(resource.places) };

@id("any.reports.view")
permit (principal is Person, action in Action::"any.reports.view", resource)
when { !principal.holds["reports.view"].isEmpty() };

@id("at.marketing.edit")
permit (principal is Person, action in Action::"at.marketing.edit", resource)
when { principal.holds["marketing.edit"].containsAny(resource.places) };

@id("any.marketing.edit")
permit (principal is Person, action in Action::"any.marketing.edit", resource)
when { !principal.holds["marketing.edit"].isEmpty() };

@id("at.marketing.approve")
permit (principal is Person, action in Action::"at.marketing.approve", resource)
when { principal.holds["marketing.approve"].containsAny(resource.places) };

@id("any.marketing.approve")
permit (principal is Person, action in Action::"any.marketing.approve", resource)
when { !principal.holds["marketing.approve"].isEmpty() };

@id("at.tasks.edit")
permit (principal is Person, action in Action::"at.tasks.edit", resource)
when { principal.holds["tasks.edit"].containsAny(resource.places) };

@id("any.tasks.edit")
permit (principal is Person, action in Action::"any.tasks.edit", resource)
when { !principal.holds["tasks.edit"].isEmpty() };

@id("at.tasks.approve")
permit (principal is Person, action in Action::"at.tasks.approve", resource)
when { principal.holds["tasks.approve"].containsAny(resource.places) };

@id("at.team.view")
permit (principal is Person, action in Action::"at.team.view", resource)
when { principal.holds["team.view"].containsAny(resource.places) };

@id("at.team.edit")
permit (principal is Person, action in Action::"at.team.edit", resource)
when { principal.holds["team.edit"].containsAny(resource.places) };

@id("at.pay.view")
permit (principal is Person, action in Action::"at.pay.view", resource)
when { principal.holds["pay.view"].containsAny(resource.places) };

@id("scope.read_public")
permit (principal is Agent, action in Action::"scope.read_public", resource)
when { principal.scopes.contains("read_public") };

@id("scope.read_studio")
permit (principal is Agent, action in Action::"scope.read_studio", resource)
when { principal.scopes.contains("read_studio") };

@id("scope.read_people")
permit (principal is Agent, action in Action::"scope.read_people", resource)
when { principal.scopes.contains("read_people") };

@id("scope.read_money")
permit (principal is Agent, action in Action::"scope.read_money", resource)
when { principal.scopes.contains("read_money") };

@id("scope.draft")
permit (principal is Agent, action in Action::"scope.draft", resource)
when { principal.scopes.contains("draft") };

@id("scope.edit_site")
permit (principal is Agent, action in Action::"scope.edit_site", resource)
when { principal.scopes.contains("edit_site") };

@id("scope.edit_offer")
permit (principal is Agent, action in Action::"scope.edit_offer", resource)
when { principal.scopes.contains("edit_offer") };

@id("scope.edit_schedule")
permit (principal is Agent, action in Action::"scope.edit_schedule", resource)
when { principal.scopes.contains("edit_schedule") };

@id("scope.edit_people")
permit (principal is Agent, action in Action::"scope.edit_people", resource)
when { principal.scopes.contains("edit_people") };

@id("scope.book_for_people")
permit (principal is Agent, action in Action::"scope.book_for_people", resource)
when { principal.scopes.contains("book_for_people") };

@id("scope.publish")
permit (principal is Agent, action in Action::"scope.publish", resource)
when { principal.scopes.contains("publish") };

@id("scope.send_messages")
permit (principal is Agent, action in Action::"scope.send_messages", resource)
when { principal.scopes.contains("send_messages") };

@id("scope.my_schedule")
permit (principal is Agent, action in Action::"scope.my_schedule", resource)
when { principal.scopes.contains("my_schedule") };

@id("scope.book_for_me")
permit (principal is Agent, action in Action::"scope.book_for_me", resource)
when { principal.scopes.contains("book_for_me") };
