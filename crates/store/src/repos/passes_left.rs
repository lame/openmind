//! Which passes people can still come with, and until when. For questions about many people at once.

/// Two tables of a `WITH`: `held` and `usable`, which has `person_id`, `entitlement_id`, `uses_left`,
/// `begins_on` and `ends_on`. `$merchant`: whose passes. `$from`: what ended before that day is over.
/// `$states`: those to look at. `$whose`: which people, by `person_id`.
///
/// A pass that begins with its first visit has no days of its own, so its end is worked out as
/// `Lasts::last_day` does: a month from January 31 is the last of February. It has no `ends_on` while
/// nobody can know its end, as before its first visit and while it is frozen.
macro_rules! usable_passes {
    ($merchant:literal, $from:literal, $states:literal, $whose:literal) => {
        concat!(
            "held AS MATERIALIZED (
               SELECT e.entitlement_id, e.person_id, e.state, e.starts_on, e.expires_on,
                 p.terms_json ->> '$.valid.lasts.type' AS unit,
                 p.terms_json ->> '$.valid.lasts.count' AS length,
                 e.uses_granted - (
                   SELECT coalesce(sum(u.uses), 0) FROM entitlement_uses AS u
                   WHERE u.entitlement_id = e.entitlement_id) AS uses_left,
                 CASE WHEN e.starts_on IS NULL THEN (
                   SELECT min(s.local_on) FROM bookings AS b JOIN sessions AS s USING (session_id)
                   WHERE b.booking_id IN (SELECT booking_id FROM entitlement_uses AS u
                     WHERE u.entitlement_id = e.entitlement_id
                     GROUP BY booking_id HAVING sum(u.uses) > 0)) END AS first_used
               FROM entitlements AS e JOIN products AS p USING (product_id)
               WHERE e.merchant_id = ",
            $merchant,
            " AND e.source <> 'membership' AND e.state IN ",
            $states,
            " AND ",
            $whose,
            "), usable AS MATERIALIZED (
               SELECT entitlement_id, person_id, uses_left, begins_on, ends_on FROM (
                 SELECT entitlement_id, person_id, uses_left,
                   coalesce(starts_on, first_used) AS begins_on, CASE
                   WHEN state = 'paused' THEN NULL
                   WHEN starts_on IS NOT NULL THEN expires_on
                   WHEN unit = 'days' THEN date(first_used, '+' || length || ' days')
                   WHEN unit = 'months' THEN min(date(first_used, '+' || length || ' months'),
                     date(first_used, 'start of month', '+' || (length + 1) || ' months', '-1 day'))
                   END AS ends_on
                 FROM held WHERE uses_left IS NULL OR uses_left > 0)
               WHERE ends_on IS NULL OR ends_on >= ",
            $from,
            ")"
        )
    };
}

pub(super) use usable_passes;
